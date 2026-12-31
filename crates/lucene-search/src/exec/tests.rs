#![allow(clippy::arithmetic_side_effects)]
//! Every composite scorer against a brute-force evaluation of the same tree.
//!
//! The leaves are synthetic ([`Fake`]): a set of matching documents with
//! scores, optionally behind a two-phase approximation that also stops on
//! documents that do not match, and with block maxima over blocks of eight
//! documents so the pruning paths have real bounds to skip on. Scores are
//! multiples of 1/8, so every sum is exact in `f32` and `f64` alike and the
//! comparison can be exact.
//!
//! Real postings run through the same composites in
//! `tests/mixed_boolean_fixtures.rs`, against Lucene; what this adds is what
//! that corpus cannot reach -- two-phase clauses (no leaf in this crate is
//! two-phase yet) and thousands of random tree shapes.

// Turns the batched scoring paths off (`super::batches_on`), for a test
// comparing them with the document-at-a-time ones.
thread_local! {
    pub(crate) static BATCHES_OFF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Has `minimum_should_match` enumerate candidates from its cheapest
    /// clauses only, whatever the clauses' costs.
    pub(crate) static FORCE_SPARSE_MSM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Picks the dense conjunction for every non-scoring term conjunction,
    /// whatever the segment size and lead cost.
    pub(crate) static FORCE_DENSE_CONJUNCTION: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

use super::build::{compose, Child};
use super::disjunction::{Combine, DisjunctionScorer};
use super::leaf::{AllDocs, ConstantScorer, DocList};
use super::{score_segment, BoxScorer, Bulk, Mode, Scorer, NO_MORE_DOCS};
use crate::collector::{ScoreDoc, ScoringCollector, TopDocsCollector};
use crate::Result;

#[test]
fn asserting_dyn_collector_preserves_all_optional_collector_hooks() {
    use super::bulk::AsDyn;
    use crate::collector::ScoreMode;

    #[derive(Debug, PartialEq)]
    enum Call {
        Collect(i32, u32),
        Losing(u64, u32),
        Add(u64),
        Many(Vec<i32>, Vec<u32>, i32),
        Range(i32, i32, u32),
    }
    #[derive(Default)]
    struct Collector(Vec<Call>);
    impl ScoringCollector for Collector {
        fn collect(&mut self, doc: i32, score: f32) {
            self.0.push(Call::Collect(doc, score.to_bits()));
        }
        fn score_mode(&self) -> ScoreMode {
            ScoreMode::TopDocsWithScores
        }
        fn min_competitive_score(&self) -> Option<f32> {
            Some(1.25)
        }
        fn pruning_threshold(&self) -> Option<f32> {
            Some(2.5)
        }
        fn constant_score_hits_needed(&self) -> Option<u64> {
            Some(17)
        }
        fn count_losing_hits(&mut self, n: u64, score: f32) -> bool {
            self.0.push(Call::Losing(n, score.to_bits()));
            n == 5 && score == 6.0
        }
        fn add_hits(&mut self, n: u64) -> bool {
            self.0.push(Call::Add(n));
            n == 7
        }
        fn collect_many(&mut self, docs: &[i32], scores: &[f32], doc_base: i32) -> usize {
            self.0.push(Call::Many(
                docs.to_vec(),
                scores.iter().map(|score| score.to_bits()).collect(),
                doc_base,
            ));
            2
        }
        fn collect_range(&mut self, min: i32, max: i32, score: f32) {
            self.0.push(Call::Range(min, max, score.to_bits()));
        }
    }

    let mut inner = Collector::default();
    {
        // The production adapter must also preserve hooks for an unsized collector.
        let collector: &mut dyn ScoringCollector = &mut inner;
        let mut adapter = AsDyn(collector);
        assert_eq!(adapter.score_mode(), ScoreMode::TopDocsWithScores);
        assert_eq!(adapter.min_competitive_score(), Some(1.25));
        assert_eq!(adapter.pruning_threshold(), Some(2.5));
        assert_eq!(adapter.constant_score_hits_needed(), Some(17));
        adapter.collect(3, 4.0);
        assert!(adapter.count_losing_hits(5, 6.0));
        assert!(!adapter.count_losing_hits(8, 6.0));
        assert!(adapter.add_hits(7));
        assert!(!adapter.add_hits(9));
        assert_eq!(adapter.collect_many(&[2, 4, 8], &[0.25, 0.5, 0.75], 32), 2);
        adapter.collect_range(11, 14, 1.5);
    }
    assert_eq!(
        inner.0,
        [
            Call::Collect(3, 4.0_f32.to_bits()),
            Call::Losing(5, 6.0_f32.to_bits()),
            Call::Losing(8, 6.0_f32.to_bits()),
            Call::Add(7),
            Call::Add(9),
            Call::Many(
                vec![2, 4, 8],
                vec![0.25_f32.to_bits(), 0.5_f32.to_bits(), 0.75_f32.to_bits()],
                32,
            ),
            Call::Range(11, 14, 1.5_f32.to_bits()),
        ]
    );
}

/// Exercise the native text term leg through the existing scorer builder.
/// The other query families read the segment's binary forms
/// (`directory_reader/simpletext_search.rs`).
#[test]
fn simpletext_term_legs_score_java_postings_in_scalar_and_bulk_modes() {
    use super::build::{term_leg, LeafContext, TermForm};
    use crate::bulk_scorer::DocScores;
    use crate::directory_reader::DirectoryReader;
    use crate::similarities::ClassicSimilarity;
    use lucene_codecs::blocktree::BlockTreeFields;
    use lucene_store::FsDirectory;
    use std::{fs, path::PathBuf};

    fn unhex(value: &str) -> Vec<u8> {
        value
            .as_bytes()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect()
    }
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/data");
    let empty = BlockTreeFields::empty();
    let classic = ClassicSimilarity::default();
    let mut compared = 0;
    for variant in ["flush", "merged"] {
        let reader = DirectoryReader::open(&FsDirectory::open(
            base.join("codecs_simpletext/codec")
                .join(variant)
                .join("index"),
        ))
        .unwrap();
        let fields: Vec<_> = reader
            .segment_readers()
            .iter()
            .flat_map(|seg| seg.field_infos().fields.iter().map(|f| f.name.clone()))
            .collect();
        let norms = reader.field_norms_by_field(&fields).unwrap();
        for (index, segment) in reader.segment_readers().iter().enumerate() {
            let manifest = fs::read_to_string(
                base.join("simpletext_directory_reader")
                    .join(variant)
                    .join(format!("scores.{}.tsv", segment.segment_name)),
            )
            .unwrap();
            let rows: Vec<Vec<_>> = manifest
                .lines()
                .map(|line| line.split('\t').collect())
                .collect();
            let mut at = 0;
            while at < rows.len() {
                let field = String::from_utf8(unhex(rows[at][1])).unwrap();
                let collection = rows[at].clone();
                at += 1;
                while rows[at][0] == "term" {
                    let term = unhex(rows[at][1]);
                    let mut global = crate::GlobalStats::new();
                    global.insert_term(
                        &field,
                        term.clone(),
                        crate::CollectionStats {
                            doc_freq: rows[at][2].parse().unwrap(),
                            total_term_freq: rows[at][3].parse().unwrap(),
                            max_doc: collection[2].parse().unwrap(),
                            doc_count: collection[3].parse().unwrap(),
                            sum_total_term_freq: collection[4].parse().unwrap(),
                            sum_doc_freq: collection[5].parse().unwrap(),
                        },
                    );
                    at += 1;
                    let mut expected = Vec::new();
                    while rows[at][0] == "doc" {
                        expected.push((
                            rows[at][1].parse::<i32>().unwrap(),
                            u32::from_str_radix(rows[at][4], 16).unwrap(),
                            u32::from_str_radix(rows[at][5], 16).unwrap(),
                        ));
                        at += 1;
                    }
                    at += 1; // endterm
                    let query =
                        crate::query::Clause::Term(crate::query::TermQuery::new(&field, term));
                    for mode in [Mode::Complete, Mode::TopScores, Mode::NoScores] {
                        for custom in [false, true] {
                            let ctx = LeafContext {
                                fields: &empty,
                                doc_in: None,
                                pos_in: None,
                                pay_in: None,
                                live_docs: None,
                                points: None,
                                norms: Some(&norms[index]),
                                global: (variant != "merged").then_some(&global),
                                max_doc: Some(segment.max_doc),
                                cache: None,
                                reader: Some(segment),
                                similarity: custom
                                    .then_some(&classic as &dyn crate::similarities::Similarity),
                            };
                            let TermForm::Leg(mut leg) = term_leg(&ctx, &query, 1.0, mode).unwrap()
                            else {
                                panic!("missing text term");
                            };
                            for &(doc, bm25, classic) in &expected {
                                assert_eq!(leg.tree_next_doc().unwrap(), doc);
                                let expected_score = if mode == Mode::NoScores {
                                    0
                                } else if custom {
                                    classic
                                } else {
                                    bm25
                                };
                                assert_eq!(
                                    leg.score().unwrap().to_bits(),
                                    expected_score,
                                    "{variant}, {field}, {doc}, {mode:?}"
                                );
                            }
                            assert_eq!(leg.tree_next_doc().unwrap(), NO_MORE_DOCS);
                            let TermForm::Leg(mut leg) = term_leg(&ctx, &query, 1.0, mode).unwrap()
                            else {
                                unreachable!()
                            };
                            leg.next_doc().unwrap();
                            let mut buffer = DocScores::default();
                            let mut actual = Vec::new();
                            loop {
                                leg.next_docs_and_scores(NO_MORE_DOCS, None, &mut buffer)
                                    .unwrap();
                                if buffer.docs.is_empty() {
                                    break;
                                }
                                actual.extend(
                                    buffer
                                        .docs
                                        .iter()
                                        .copied()
                                        .zip(buffer.scores.iter().map(|s| s.to_bits())),
                                );
                            }
                            let expected: Vec<_> = expected
                                .iter()
                                .map(|&(doc, bm25, classic)| {
                                    (
                                        doc,
                                        if mode == Mode::NoScores {
                                            0
                                        } else if custom {
                                            classic
                                        } else {
                                            bm25
                                        },
                                    )
                                })
                                .collect();
                            assert_eq!(actual, expected);
                            let constant = crate::query::Clause::ConstantScore(Box::new(
                                crate::query::ConstantScoreQuery::new(query.clone(), 1.5),
                            ));
                            let TermForm::Leg(mut constant) =
                                term_leg(&ctx, &constant, 2.0, mode).unwrap()
                            else {
                                unreachable!()
                            };
                            assert_eq!(constant.next_doc().unwrap(), expected[0].0);
                            assert_eq!(
                                constant.score().unwrap(),
                                if mode.needs_scores() { 3.0 } else { 0.0 }
                            );
                            for missing in [
                                crate::query::TermQuery::new("absent", b"x"),
                                crate::query::TermQuery::new(&field, b"\xffmissing"),
                            ] {
                                assert!(matches!(
                                    term_leg(&ctx, &missing.into(), 1.0, mode).unwrap(),
                                    TermForm::Absent
                                ));
                            }
                            compared += actual.len();
                        }
                    }
                }
                at += 1; // endfield
            }
        }
    }
    assert!(compared > 1000);
}

/// A small deterministic generator (SplitMix64), so a failure reproduces.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn chance(&mut self, pct: u64) -> bool {
        self.below(100) < pct
    }
}

const MAX_DOC: i32 = 600;
const BLOCK: i32 = 8;

/// A synthetic leaf. See the module doc.
#[derive(Clone)]
struct Leaf {
    /// Ascending (doc, score) matches.
    hits: Vec<(i32, f32)>,
    /// Ascending approximation: `hits`' docs plus, when two-phase, extras.
    approx: Vec<i32>,
    two_phase: bool,
    /// Per block of [`BLOCK`] documents, the best score in it.
    block_max: Vec<f32>,
}

impl Leaf {
    fn new(hits: Vec<(i32, f32)>, approx: Vec<i32>, two_phase: bool) -> Self {
        let mut block_max = vec![0.0f32; (MAX_DOC / BLOCK + 1) as usize];
        for &(d, s) in &hits {
            let b = &mut block_max[(d / BLOCK) as usize];
            *b = b.max(s);
        }
        Leaf {
            hits,
            approx,
            two_phase,
            block_max,
        }
    }

    fn random(rng: &mut Rng) -> Self {
        let density = 1 + rng.below(60);
        let two_phase = rng.chance(30);
        let mut hits = Vec::new();
        let mut approx = Vec::new();
        for d in 0..MAX_DOC {
            if rng.below(100) < density {
                // 1/8 .. 32/8
                hits.push((d, (1 + rng.below(32)) as f32 / 8.0));
                approx.push(d);
            } else if two_phase && rng.chance(20) {
                approx.push(d);
            }
        }
        Leaf::new(hits, approx, two_phase)
    }

    fn score_of(&self, doc: i32) -> Option<f32> {
        self.hits
            .binary_search_by_key(&doc, |h| h.0)
            .ok()
            .map(|i| self.hits[i].1)
    }
}

struct Fake {
    leaf: Leaf,
    at: usize,
    doc: i32,
    shallow: i32,
}

impl Fake {
    fn new(leaf: Leaf) -> Self {
        Fake {
            leaf,
            at: 0,
            doc: -1,
            shallow: 0,
        }
    }
}

impl Scorer for Fake {
    fn doc_id(&self) -> i32 {
        self.doc
    }
    fn next_doc(&mut self) -> Result<i32> {
        self.advance(self.doc + 1)
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        assert!(target > self.doc, "advance({target}) from {}", self.doc);
        while self.at < self.leaf.approx.len() && self.leaf.approx[self.at] < target {
            self.at += 1;
        }
        self.doc = self
            .leaf
            .approx
            .get(self.at)
            .copied()
            .unwrap_or(NO_MORE_DOCS);
        Ok(self.doc)
    }
    fn cost(&self) -> i64 {
        self.leaf.approx.len() as i64
    }
    fn two_phase(&self) -> bool {
        self.leaf.two_phase
    }
    fn matches(&mut self) -> Result<bool> {
        Ok(self.leaf.score_of(self.doc).is_some())
    }
    fn match_cost(&self) -> f32 {
        if self.leaf.two_phase {
            3.0
        } else {
            0.0
        }
    }
    fn score(&mut self) -> Result<f32> {
        Ok(self
            .leaf
            .score_of(self.doc)
            .expect("score() only on a matching document"))
    }
    fn advance_shallow(&mut self, target: i32) -> Result<i32> {
        self.shallow = target.max(0);
        if self.shallow >= MAX_DOC {
            return Ok(NO_MORE_DOCS);
        }
        Ok((self.shallow / BLOCK + 1) * BLOCK - 1)
    }
    fn max_score(&mut self, up_to: i32) -> Result<f32> {
        // Whole blocks: a bound, as impacts are, not an exact maximum.
        let first = (self.shallow / BLOCK).min(self.leaf.block_max.len() as i32) as usize;
        let last = (up_to.min(MAX_DOC - 1) / BLOCK) as usize;
        Ok(self
            .leaf
            .block_max
            .get(
                first
                    ..=last
                        .max(first)
                        .min(self.leaf.block_max.len().saturating_sub(1)),
            )
            .unwrap_or(&[])
            .iter()
            .copied()
            .fold(0.0, f32::max))
    }
}

/// A query tree over [`Leaf`]s.
#[derive(Clone)]
enum Node {
    Leaf(Leaf),
    Bool {
        must: Vec<Node>,
        filter: Vec<Node>,
        should: Vec<Node>,
        must_not: Vec<Node>,
        msm: usize,
    },
    Const(f32, Box<Node>),
    DisMax(f32, Vec<Node>),
    All,
}

fn random_node(rng: &mut Rng, depth: u32) -> Node {
    if depth == 0 || rng.chance(35) {
        return if rng.chance(3) {
            Node::All
        } else {
            Node::Leaf(Leaf::random(rng))
        };
    }
    match rng.below(10) {
        0 => Node::Const(
            (1 + rng.below(8)) as f32 / 4.0,
            Box::new(random_node(rng, depth - 1)),
        ),
        1 => {
            // Up to seven: `DisiQueue` scans four or fewer and heaps more.
            let n = 2 + rng.below(6) as usize;
            let tie = if rng.chance(50) { 0.0 } else { 0.5 };
            Node::DisMax(tie, (0..n).map(|_| random_node(rng, depth - 1)).collect())
        }
        _ => {
            let mut v = |max: u64| -> Vec<Node> {
                (0..rng.below(max + 1))
                    .map(|_| random_node(rng, depth - 1))
                    .collect::<Vec<_>>()
            };
            let (must, filter, should, must_not) = (v(2), v(2), v(4), v(2));
            let msm = if should.is_empty() || rng.chance(50) {
                0
            } else {
                rng.below(should.len() as u64 + 1) as usize
            };
            Node::Bool {
                must,
                filter,
                should,
                must_not,
                msm,
            }
        }
    }
}

/// The scorer tree for `node`, as `build` would compose it.
fn build(node: &Node, mode: Mode, top_level: bool) -> Option<BoxScorer<'static>> {
    match node {
        Node::Leaf(l) => {
            if l.approx.is_empty() {
                None
            } else {
                Some(Box::new(Fake::new(l.clone())))
            }
        }
        Node::All => Some(Box::new(ConstantScorer::new(
            Box::new(AllDocs::new(MAX_DOC)),
            1.0,
            mode == Mode::TopScores,
        ))),
        Node::Const(score, inner) => {
            let inner = build(inner, Mode::NoScores, false)?;
            if !mode.needs_scores() {
                return Some(inner);
            }
            Some(Box::new(ConstantScorer::new(
                inner,
                *score,
                mode == Mode::TopScores,
            )))
        }
        Node::DisMax(tie, nodes) => {
            let mut subs: Vec<BoxScorer<'static>> =
                nodes.iter().filter_map(|n| build(n, mode, false)).collect();
            match subs.len() {
                0 => None,
                1 => subs.pop(),
                _ => {
                    let d = DisjunctionScorer::new(subs, Combine::Max(*tie), mode.needs_scores());
                    Some(Box::new(if mode == Mode::TopScores {
                        d.with_block_propagator().unwrap()
                    } else {
                        d
                    }))
                }
            }
        }
        Node::Bool {
            must,
            filter,
            should,
            must_not,
            msm,
        } => {
            let child_top = top_level && must.len() + should.len() == 1;
            let must: Option<Vec<_>> = must
                .iter()
                .map(|n| build(n, mode, child_top).map(Child::Scorer))
                .collect();
            let filter: Option<Vec<_>> = filter
                .iter()
                .map(|n| build(n, Mode::NoScores, false).map(Child::Scorer))
                .collect();
            let should = should
                .iter()
                .filter_map(|n| build(n, mode, child_top).map(Child::Scorer))
                .collect();
            let must_not = must_not
                .iter()
                .filter_map(|n| build(n, Mode::NoScores, false).map(Child::Scorer))
                .collect();
            compose(must?, filter?, should, must_not, *msm, mode, top_level).unwrap()
        }
    }
}

/// Brute force: does `node` match `doc`, and with what score.
fn eval(node: &Node, doc: i32) -> Option<f64> {
    match node {
        Node::Leaf(l) => l.score_of(doc).map(f64::from),
        Node::All => Some(1.0),
        Node::Const(s, inner) => eval(inner, doc).map(|_| f64::from(*s)),
        Node::DisMax(tie, nodes) => {
            let scores: Vec<f64> = nodes.iter().filter_map(|n| eval(n, doc)).collect();
            if scores.is_empty() {
                return None;
            }
            let max = scores.iter().copied().fold(0.0, f64::max);
            let sum: f64 = scores.iter().sum();
            Some(max + (sum - max) * f64::from(*tie))
        }
        Node::Bool {
            must,
            filter,
            should,
            must_not,
            msm,
        } => {
            if must.is_empty() && filter.is_empty() && should.is_empty() {
                return None;
            }
            let mut score = 0.0;
            for n in must {
                score += eval(n, doc)?;
            }
            for n in filter {
                eval(n, doc)?;
            }
            if must_not.iter().any(|n| eval(n, doc).is_some()) {
                return None;
            }
            let matched: Vec<f64> = should.iter().filter_map(|n| eval(n, doc)).collect();
            let needed = if must.is_empty() && filter.is_empty() {
                (*msm).max(1)
            } else {
                *msm
            };
            if matched.len() < needed {
                return None;
            }
            Some(score + matched.iter().sum::<f64>())
        }
    }
}

/// Every hit, as `(doc, score)`.
struct All(Vec<(i32, f32)>);

impl ScoringCollector for All {
    fn collect(&mut self, doc_id: i32, score: f32) {
        self.0.push((doc_id, score));
    }
}

fn expected(node: &Node, scored: bool) -> Vec<(i32, f32)> {
    (0..MAX_DOC)
        .filter_map(|d| eval(node, d).map(|s| (d, if scored { s as f32 } else { 0.0 })))
        .collect()
}

fn top_k(mut hits: Vec<(i32, f32)>, k: usize) -> Vec<(i32, f32)> {
    hits.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    hits.truncate(k);
    hits
}

fn pairs(docs: &[ScoreDoc]) -> Vec<(i32, f32)> {
    docs.iter().map(|h| (h.doc_id, h.score)).collect()
}

#[test]
fn random_trees_match_brute_force_in_every_mode() {
    let mut rng = Rng(0x5eed);
    let mut pruned_runs = 0;
    for case in 0..1500 {
        let node = random_node(&mut rng, 3);
        let top_level = node_is_bool(&node);
        let label = format!("case {case}");

        // COMPLETE: every match, with its score.
        let mut all = All(Vec::new());
        if let Some(s) = build(&node, Mode::Complete, top_level) {
            score_segment(&mut Bulk::scorer(s), Mode::Complete, None, &mut all, None).unwrap();
        }
        assert_eq!(all.0, expected(&node, true), "{label}: complete");

        // COMPLETE_NO_SCORES: every match.
        let mut none = All(Vec::new());
        if let Some(s) = build(&node, Mode::NoScores, top_level) {
            score_segment(&mut Bulk::scorer(s), Mode::NoScores, None, &mut none, None).unwrap();
        }
        assert_eq!(none.0, expected(&node, false), "{label}: no scores");

        // TOP_SCORES with a small threshold, so pruning starts early.
        let k = 1 + rng.below(12) as usize;
        let mut top = TopDocsCollector::with_total_hits_threshold(k, k as u64);
        if let Some(s) = build(&node, Mode::TopScores, top_level) {
            score_segment(&mut Bulk::scorer(s), Mode::TopScores, None, &mut top, None).unwrap();
        }
        let want = top_k(expected(&node, true), k);
        assert_eq!(pairs(top.top_docs()), want, "{label}: top {k}");
        if top.total_hits().value < expected(&node, true).len() as u64 {
            pruned_runs += 1;
        }
    }
    assert!(
        pruned_runs > 100,
        "pruning must actually skip documents in a good share of cases, got {pruned_runs}"
    );
}

/// `MaxScoreBulkScorer` over arbitrary scorers (`Bulk::ScorerDisjunction`),
/// two-phase ones included, with and without a filter: every surviving hit
/// and score must be brute force's.
#[test]
fn scorer_disjunctions_match_brute_force() {
    use super::bulk::ScorerLeg;
    use crate::bulk_scorer::MaxScore;
    let mut rng = Rng(0xd15c);
    let mut two_phase_runs = 0;
    for case in 0..600 {
        let should: Vec<Node> = (0..2 + rng.below(5))
            .map(|_| random_node(&mut rng, 2))
            .collect();
        let filter: Vec<Node> = if rng.chance(40) {
            vec![random_node(&mut rng, 1)]
        } else {
            Vec::new()
        };
        let node = Node::Bool {
            must: Vec::new(),
            filter: filter.clone(),
            should: should.clone(),
            must_not: Vec::new(),
            msm: if filter.is_empty() { 0 } else { 1 },
        };
        let k = 1 + rng.below(10) as usize;
        let mut legs: Vec<ScorerLeg<'static>> = Vec::new();
        for child in &should {
            if let Some(s) = build(child, Mode::TopScores, false) {
                if s.two_phase() {
                    two_phase_runs += 1;
                }
                legs.push(ScorerLeg::new(s));
            }
        }
        let filter_scorer = match filter.first() {
            Some(f) => match build(f, Mode::NoScores, false) {
                Some(s) => Some(s),
                None => continue,
            },
            None => None,
        };
        if legs.is_empty() {
            continue;
        }
        let state = MaxScore::new(&mut legs);
        let mut bulk = Bulk::ScorerDisjunction(legs, filter_scorer, state);
        let mut top = TopDocsCollector::with_total_hits_threshold(k, k as u64);
        score_segment(&mut bulk, Mode::TopScores, None, &mut top, None).unwrap();
        assert_eq!(
            pairs(top.top_docs()),
            top_k(expected(&node, true), k),
            "case {case}: top {k}"
        );
    }
    assert!(two_phase_runs > 50, "two-phase clauses: {two_phase_runs}");
}

/// The query cache: a non-scoring clause used again and again is cached per
/// segment once the policy says so (a phrase after five uses), and every run
/// (and a term set's rewritten disjunction under a scoring clause) -- uncached,
/// the one that builds the entry, the ones served from it --
/// returns the same hits and score bits, deletions included (the cached set
/// is the core's, live docs are applied after).
#[test]
fn cached_clauses_search_exactly_like_uncached_ones() {
    use crate::directory_reader::DirectoryReader;
    use crate::field_norms::FieldNorms;
    use crate::query::{BooleanQuery, Clause, PhraseQuery, TermQuery};
    use std::collections::HashMap;
    let dir = lucene_store::FsDirectory::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/mixed_boolean_scoring_index"
    ));
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    assert!(segments.iter().any(|s| s.live_docs.is_some()));
    let owned: Vec<HashMap<String, FieldNorms<'_>>> = reader
        .field_norms("body")
        .unwrap()
        .into_iter()
        .map(|n| n.into_iter().map(|n| ("body".to_string(), n)).collect())
        .collect();
    let norms: Vec<Option<&HashMap<String, FieldNorms<'_>>>> = owned.iter().map(Some).collect();
    let term = |w: &str| Clause::Term(TermQuery::new("body", w.as_bytes().to_vec()));
    let phrase = |a: &str, b: &str| Clause::Phrase(PhraseQuery::new("body", [a, b]));
    let mut excluded = BooleanQuery::new();
    excluded.must.push(term("w3"));
    excluded.must_not.push(phrase("w0", "w1"));
    let mut filtered = BooleanQuery::new();
    filtered.filter.push(phrase("w0", "w2"));
    filtered.should.push(term("w1"));
    filtered.should.push(term("w4"));
    // A term set as a scoring `MUST`: its rewrite's `BooleanQuery` of terms
    // is built without scores inside `ConstantScoreQuery`, so it is cached
    // too (after four uses, a compound query) while the clause still scores.
    let mut term_set = BooleanQuery::new();
    term_set
        .must
        .push(Clause::TermInSet(crate::query::TermInSetQuery::new(
            "body",
            ["w3", "w5", "w7"],
        )));
    term_set.should.push(term("w0"));
    for q in [&excluded, &filtered, &term_set] {
        let run = || {
            crate::multi_segment::search_boolean_query_multi_segment_maxscore_counting(
                &segments,
                q,
                &norms,
                10,
                u64::MAX,
            )
            .unwrap()
        };
        let (first, first_total) = run();
        let bits = |h: &[crate::ScoreDoc]| -> Vec<(i32, u32)> {
            h.iter().map(|d| (d.doc_id, d.score.to_bits())).collect()
        };
        for i in 0..7 {
            let (hits, total) = run();
            assert_eq!(bits(&hits), bits(&first), "run {i} of {q:?}");
            assert_eq!(total.value, first_total.value, "run {i} of {q:?}");
        }
    }
    for r in reader.segment_readers() {
        let (entries, bytes) = r.query_cache().stats();
        assert_eq!(
            entries, 3,
            "both phrases and the term set cached in {}",
            r.segment_name
        );
        assert!(bytes > 0);
    }
}

/// A cached term set as a scoring `MUST` beside one optional term, against
/// Lucene through a real `LRUQueryCache` (`AppendCachedTotalsManifest`):
/// each query runs six times on a fresh reader, the first runs iterating the
/// set's postings through `ReqOptSumScorer`, the later ones the bit set the
/// cache built -- through the specialised `Bulk::ReqBitsOpt` when every
/// match is scored, through `ReqOptSumScorer` again under `TOP_SCORES`. Every run returns Lucene's hits and score bits,
/// and its lower-bound total and relation -- the same for every run in
/// Lucene, whose impacts approximation takes its block bounds from the
/// optional term alone whether the required clause is cached or not --
/// deletions and a `MUST_NOT` (which wraps the bulk scorer in `ReqExcl`,
/// re-entering it window by window) included.
#[test]
fn a_cached_required_set_with_an_optional_term_counts_like_lucene() {
    use crate::collector::TotalHitsRelation;
    use crate::directory_reader::DirectoryReader;
    use crate::field_norms::FieldNorms;
    use crate::query::{BooleanQuery, Clause, TermInSetQuery, TermQuery};
    use std::collections::HashMap;
    let base = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/mixed_boolean_scoring_index"
    );
    let dir = lucene_store::FsDirectory::open(base);
    let manifest: HashMap<String, String> =
        std::fs::read_to_string(format!("{base}/manifest.properties"))
            .expect("scripts/gen-fixtures.sh --append-only")
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
    let get = |k: &str| -> &str {
        manifest
            .get(k)
            .unwrap_or_else(|| panic!("manifest key {k} missing"))
    };
    let bits = |h: &[crate::ScoreDoc]| -> Vec<(i32, u32)> {
        h.iter().map(|d| (d.doc_id, d.score.to_bits())).collect()
    };
    let count: usize = get("cached_total.count").parse().unwrap();
    let runs: usize = get("cached_total.runs").parse().unwrap();
    assert!(count >= 20 && runs >= 4, "{count} queries, {runs} runs");
    crate::bulk_scorer::test_only_req_bits_opt_docs::take();
    let mut failures = Vec::new();
    for i in 0..count {
        let k = format!("cached_total.{i}");
        assert_eq!(get(&format!("{k}.cached")), "true", "{k}: Lucene cached it");
        let set: Vec<Vec<u8>> = get(&format!("{k}.set"))
            .split(' ')
            .map(|t| t.as_bytes().to_vec())
            .collect();
        let mut q = BooleanQuery::new();
        q.must
            .push(Clause::TermInSet(TermInSetQuery::new("body", set)));
        q.should.push(Clause::Term(TermQuery::new(
            "body",
            get(&format!("{k}.opt")).as_bytes().to_vec(),
        )));
        let not = get(&format!("{k}.not"));
        if !not.is_empty() {
            q.must_not.push(Clause::Term(TermQuery::new(
                "body",
                not.as_bytes().to_vec(),
            )));
        }
        let top_n: usize = get(&format!("{k}.top_n")).parse().unwrap();
        // `Integer.MAX_VALUE`: an exact count, `COMPLETE`.
        let threshold: u64 = match get(&format!("{k}.threshold")) {
            "2147483647" => u64::MAX,
            t => t.parse().unwrap(),
        };
        let want_hits: Vec<(i32, u32)> = get(&format!("{k}.hits"))
            .split(',')
            .map(|p| {
                let (d, b) = p.split_once(':').unwrap();
                (d.parse().unwrap(), b.parse().unwrap())
            })
            .collect();
        let want: Vec<&str> = get(&format!("{k}.totals")).split(',').collect();
        assert_eq!(want.len(), runs);

        // A fresh reader: every query starts uncached, as each Java query's
        // own fresh cache does.
        let reader = DirectoryReader::open(&dir).unwrap();
        let opened = reader.open_segments().unwrap();
        let segments = opened.as_open_segments();
        assert!(segments.iter().any(|s| s.live_docs.is_some()));
        let owned: Vec<HashMap<String, FieldNorms<'_>>> = reader
            .field_norms("body")
            .unwrap()
            .into_iter()
            .map(|n| n.into_iter().map(|n| ("body".to_string(), n)).collect())
            .collect();
        let norms: Vec<Option<&HashMap<String, FieldNorms<'_>>>> = owned.iter().map(Some).collect();
        for (run, want) in want.iter().enumerate() {
            let (hits, total) =
                crate::multi_segment::search_boolean_query_multi_segment_maxscore_counting(
                    &segments, &q, &norms, top_n, threshold,
                )
                .unwrap();
            let relation = match total.relation {
                TotalHitsRelation::EqualTo => "eq",
                TotalHitsRelation::GreaterThanOrEqualTo => "gte",
            };
            let got = format!("{}:{relation}", total.value);
            if got != *want || bits(&hits) != want_hits {
                failures.push(format!(
                    "{k} run {run} (top {top_n}, threshold {threshold}, not {not:?}): \
                     total {got}, Lucene {want}; hits equal: {}",
                    bits(&hits) == want_hits
                ));
            }
        }
        for r in reader.segment_readers() {
            assert!(
                r.query_cache().stats().0 >= 1,
                "{k}: the set cached in {}",
                r.segment_name
            );
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    // The specialised scorer ran: the cached exhaustive runs above did not
    // all fall back to the generic `ReqOptSumScorer`.
    assert!(crate::bulk_scorer::test_only_req_bits_opt_docs::take() > 0);
}

/// A lone term set, top hits with a small count threshold: once its
/// rewritten disjunction is cached, the bulk scorer walks the cached bit set
/// word by word and stops as soon as the threshold passes the constant score.
/// Every run -- streamed-free uncached ones, the one that builds the entry,
/// the cached ones -- returns the same hits and count relation, deletions
/// included; and a count with no threshold walks the whole set.
#[test]
fn a_cached_term_set_is_walked_as_a_bit_set() {
    use crate::directory_reader::DirectoryReader;
    use crate::field_norms::FieldNorms;
    use crate::query::{BooleanQuery, Clause, TermInSetQuery};
    use std::collections::HashMap;
    let dir = lucene_store::FsDirectory::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/mixed_boolean_scoring_index"
    ));
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    assert!(segments.iter().any(|s| s.live_docs.is_some()));
    let owned: Vec<HashMap<String, FieldNorms<'_>>> = reader
        .field_norms("body")
        .unwrap()
        .into_iter()
        .map(|n| n.into_iter().map(|n| ("body".to_string(), n)).collect())
        .collect();
    let norms: Vec<Option<&HashMap<String, FieldNorms<'_>>>> = owned.iter().map(Some).collect();
    let mut q = BooleanQuery::new();
    q.must.push(Clause::TermInSet(TermInSetQuery::new(
        "body",
        ["w2", "w4", "w6"],
    )));
    let bits = |h: &[crate::ScoreDoc]| -> Vec<(i32, u32)> {
        h.iter().map(|d| (d.doc_id, d.score.to_bits())).collect()
    };
    // Thresholds the cached walk reaches mid-segment, in a later segment, and
    // never: its popcount count must agree with the first, uncached run.
    for (top_n, threshold) in [
        (10, 20u64),
        (5, 0),
        (7, u64::MAX),
        (3, 77),
        (1, 200),
        (2, 100_000),
    ] {
        let run = || {
            crate::multi_segment::search_boolean_query_multi_segment_maxscore_counting(
                &segments, &q, &norms, top_n, threshold,
            )
            .unwrap()
        };
        let (first, first_total) = run();
        assert_eq!(first.len(), top_n);
        for i in 0..6 {
            let (hits, total) = run();
            assert_eq!(bits(&hits), bits(&first), "run {i}, top {top_n}");
            assert_eq!(
                (total.value, total.relation),
                (first_total.value, first_total.relation),
                "run {i}, top {top_n}"
            );
        }
        if threshold == u64::MAX {
            // Counted exactly: the cached walk visits every live match.
            let exact = crate::multi_segment::search_boolean_query_multi_segment_maxscore_counting(
                &segments,
                &q,
                &norms,
                1,
                u64::MAX,
            )
            .unwrap()
            .1;
            assert_eq!(exact.value, first_total.value);
        }
    }
    for r in reader.segment_readers() {
        assert_eq!(
            r.query_cache().stats().0,
            1,
            "the term set cached in {}",
            r.segment_name
        );
    }
}

/// `StreamedTerms` matches exactly the union of every term it was fed:
/// blended (16 iterators, the rest in the set) and plain (all in the set),
/// sparse and dense, and through the collected fallback when the segment
/// gives it no `maxDoc` -- whichever terms the priority queue keeps.
#[test]
fn streamed_terms_match_the_union_of_their_postings() {
    use crate::directory_reader::DirectoryReader;
    use crate::query::{Clause, PrefixQuery};
    let dir = lucene_store::FsDirectory::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/mixed_boolean_scoring_index"
    ));
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let seg = &opened.as_open_segments()[0];
    let ctx = super::build::LeafContext {
        fields: seg.fields,
        doc_in: seg.doc_in,
        pos_in: seg.pos_in,
        pay_in: seg.pay_in,
        live_docs: None,
        points: None,
        norms: None,
        global: None,
        max_doc: seg.max_doc,
        cache: None,
        reader: None,
        similarity: None,
    };
    let no_max_doc = super::build::LeafContext {
        max_doc: None,
        ..ctx
    };
    let field = ctx.fields.field("body").unwrap();
    let mut streamed_some = false;
    for prefix in ["w", "w1", "w2", "w12"] {
        let clause = Clause::Prefix(PrefixQuery::new("body", prefix));
        let terms = crate::expanded_terms(ctx.fields, &clause, true)
            .unwrap()
            .unwrap()
            .1;
        // Reversed as well: the queue then sees its highest `docFreq`s last
        // and has to evict.
        let orders: [Vec<_>; 2] = [terms.clone(), terms.iter().rev().cloned().collect()];
        let mut want: Vec<i32> = Vec::new();
        for (_, t) in &terms {
            let mut c = field
                .lazy_postings_for(
                    t,
                    ctx.doc_in.unwrap(),
                    lucene_codecs::postings::PostingsFlags::DocsOnly,
                )
                .unwrap();
            let mut d = c.next_doc().unwrap();
            while d != NO_MORE_DOCS {
                want.push(d);
                d = c.next_doc().unwrap();
            }
        }
        want.sort_unstable();
        want.dedup();
        streamed_some |= terms.len() > super::multi_term::BOOLEAN_REWRITE_TERM_COUNT_THRESHOLD;
        // A `maxDoc` large enough that the union stays a sparse list, and one
        // whose `maxDoc >> 7` falls inside the terms' summed `docFreq`, so the
        // list upgrades to the bit set part way through.
        let sum_df: i32 = terms.iter().map(|(_, t)| t.stats.doc_freq).sum();
        let sparse = super::build::LeafContext {
            max_doc: Some(1 << 24),
            ..ctx
        };
        let upgrading = super::build::LeafContext {
            max_doc: Some((128 * (sum_df / 2)).max(ctx.max_doc.unwrap())),
            ..ctx
        };
        for c in [&ctx, &no_max_doc, &sparse, &upgrading] {
            for blended in [true, false] {
                for order in &orders {
                    let mut stream = super::multi_term::StreamedTerms::new(c, "body", blended);
                    for (term, seeked) in order.clone() {
                        stream.push(&term, seeked).unwrap();
                    }
                    let mut got = Vec::new();
                    if let Some(mut s) = stream.finish(c, "body", 1.0, Mode::Complete).unwrap() {
                        let mut d = s.next_doc().unwrap();
                        while d != NO_MORE_DOCS {
                            assert_eq!(s.score().unwrap(), 1.0, "constant-scored");
                            got.push(d);
                            d = s.next_doc().unwrap();
                        }
                    }
                    assert_eq!(got, want, "prefix {prefix} blended {blended}");
                }
            }
        }
    }
    assert!(
        streamed_some,
        "some prefix must expand past the boolean rewrite"
    );

    let clause = Clause::Prefix(PrefixQuery::new("body", "w"));
    let terms = crate::expanded_terms(ctx.fields, &clause, true)
        .unwrap()
        .unwrap()
        .1;
    let first_doc = |c: &super::build::LeafContext<'_>, field: &str, blended: bool, n: usize| {
        let mut stream = super::multi_term::StreamedTerms::new(c, field, blended);
        for (term, seeked) in terms.iter().take(n).cloned() {
            stream.push(&term, seeked).unwrap();
        }
        stream
            .finish(c, field, 1.0, Mode::Complete)
            .unwrap()
            .map(|mut s| s.next_doc().unwrap())
    };
    // Every document past a `maxDoc` of 1: the plain union holds document 0
    // at most, and nothing if no term has it.
    let tiny = super::build::LeafContext {
        max_doc: Some(1),
        ..ctx
    };
    assert_eq!(
        first_doc(&tiny, "body", false, terms.len()),
        first_doc(&ctx, "body", false, terms.len()).filter(|&d| d == 0)
    );
    // No terms, a field this segment lacks, no `.doc` input: nothing.
    assert!(first_doc(&ctx, "body", true, 0).is_none());
    assert!(first_doc(&ctx, "nosuchfield", true, 1).is_none());
    let no_docs = super::build::LeafContext {
        doc_in: None,
        ..ctx
    };
    assert!(first_doc(&no_docs, "body", true, 1).is_none());
    // A clause on a field the segment lacks matches nothing in it.
    for absent in [
        Clause::Regexp(crate::query::RegexpQuery::new("nosuchfield", "w.*")),
        Clause::TermInSet(crate::query::TermInSetQuery::new("nosuchfield", ["w1"])),
    ] {
        assert!(matches!(
            super::multi_term::multi_term(&ctx, &absent, 1.0, Mode::Complete).unwrap(),
            Some(None)
        ));
    }
    // `advance` over a blended union steps its set as well as its terms, and
    // lands where stepping one document at a time does.
    let union = || {
        let mut stream = super::multi_term::StreamedTerms::new(&ctx, "body", true);
        for (term, seeked) in terms.iter().cloned() {
            stream.push(&term, seeked).unwrap();
        }
        stream
            .finish(&ctx, "body", 1.0, Mode::Complete)
            .unwrap()
            .unwrap()
    };
    let mut all = Vec::new();
    let mut s = union();
    let mut d = s.next_doc().unwrap();
    while d != NO_MORE_DOCS {
        all.push(d);
        d = s.next_doc().unwrap();
    }
    let mut s = union();
    let mut d = s.next_doc().unwrap();
    while d != NO_MORE_DOCS {
        let target = d + 3;
        d = s.advance(target).unwrap();
        let want = all
            .iter()
            .copied()
            .find(|&x| x >= target)
            .unwrap_or(NO_MORE_DOCS);
        assert_eq!(d, want, "advance({target})");
    }
}

/// A cursor reset onto term after term (`TermsEnum.postings(reuse, ...)`)
/// reads every term's postings exactly as a fresh cursor does, in either
/// order -- no block, bit set or position left over from the term before --
/// and refuses a pulsed term, which has no `.doc` bytes to reset onto.
#[test]
fn a_reused_postings_cursor_reads_each_term_like_a_fresh_one() {
    use crate::directory_reader::DirectoryReader;
    use crate::query::{Clause, PrefixQuery};
    use lucene_codecs::postings::PostingsFlags;
    let dir = lucene_store::FsDirectory::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/mixed_boolean_scoring_index"
    ));
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let seg = &opened.as_open_segments()[0];
    let doc_in = seg.doc_in.unwrap();
    let field = seg.fields.field("body").unwrap();
    let clause = Clause::Prefix(PrefixQuery::new("body", "w"));
    let terms = crate::expanded_terms(seg.fields, &clause, true)
        .unwrap()
        .unwrap()
        .1;
    let drain = |c: &mut lucene_codecs::postings::LazyDocsCursor<'_>| {
        let mut docs = Vec::new();
        let mut d = c.next_doc().unwrap();
        while d != NO_MORE_DOCS {
            docs.push(d);
            d = c.next_doc().unwrap();
        }
        docs
    };
    let mut checked = 0;
    for order in [false, true] {
        let mut reuse = None;
        let list: Vec<_> = if order {
            terms.iter().rev().collect()
        } else {
            terms.iter().collect()
        };
        for (_, t) in list {
            if t.stats.doc_freq <= 1 {
                continue;
            }
            let mut fresh = field
                .lazy_postings_for(t, doc_in, PostingsFlags::DocsOnly)
                .unwrap();
            let want = drain(&mut fresh);
            let reused = field
                .reuse_postings_for(t, doc_in, PostingsFlags::DocsOnly, &mut reuse)
                .unwrap();
            assert_eq!(drain(reused), want);
            checked += 1;
        }
    }
    assert!(
        checked > 2,
        "the prefix must reach several multi-document terms"
    );
    if let Some((_, pulsed)) = terms.iter().find(|(_, t)| t.stats.doc_freq == 1) {
        let mut empty = None;
        assert!(field
            .reuse_postings_for(pulsed, doc_in, PostingsFlags::DocsOnly, &mut empty)
            .is_err());
    }
}

/// Every term of `fields` in the index at `path` (relative to the fixtures
/// directory), checked against [`FieldTerms::tail_only_first_doc`]: a term
/// with `1 < docFreq < block` gets the first document its cursor lands on,
/// every other term no answer. Returns how many were answered, how many of
/// those had fewer than four documents (plain vints rather than a group
/// varint), how many were in `docs_only`, and how many terms filled at
/// least one full block (and so had to get no answer).
///
/// [`FieldTerms::tail_only_first_doc`]: lucene_codecs::blocktree::FieldTerms::tail_only_first_doc
fn check_tail_only_first_doc(
    path: &str,
    fields: &[&str],
    docs_only: &str,
    block: i32,
) -> (usize, usize, usize, usize) {
    use crate::directory_reader::DirectoryReader;
    use lucene_codecs::postings::PostingsFlags;
    let dir = lucene_store::FsDirectory::open(format!(
        "{}/../../fixtures/data/{path}",
        env!("CARGO_MANIFEST_DIR")
    ));
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let (mut answered, mut few, mut only, mut full) = (0, 0, 0, 0);
    for seg in opened.as_open_segments() {
        let doc_in = seg.doc_in.unwrap();
        for &name in fields {
            let Some(field) = seg.fields.field(name) else {
                continue;
            };
            let mut it = field.iter();
            while it.try_next_term().unwrap().is_some() {
                let t = it.try_seeked_term().unwrap().unwrap();
                let got = field.tail_only_first_doc(&t, doc_in).unwrap();
                if t.stats.doc_freq <= 1 || t.stats.doc_freq >= block {
                    assert_eq!(got, None, "{path} {name} df={}", t.stats.doc_freq);
                    full += usize::from(t.stats.doc_freq >= block);
                    continue;
                }
                let mut c = field
                    .lazy_postings_for(&t, doc_in, PostingsFlags::DocsOnly)
                    .unwrap();
                assert_eq!(got, Some(c.next_doc().unwrap()), "{path} {name}");
                answered += 1;
                few += usize::from(t.stats.doc_freq < 4);
                only += usize::from(name == docs_only);
            }
        }
    }
    (answered, few, only, full)
}

/// A tail-only term's first document, read from its first delta alone, is
/// the one its cursor lands on first -- for a field with frequencies (the
/// delta's low bit is the freq flag) and a docs-only one, with fewer than four
/// documents (plain vints) and more (group varints) -- and every other term
/// gets no answer.
#[test]
fn a_tail_only_terms_first_doc_matches_its_cursor() {
    let (answered, few, docs_only, _) = check_tail_only_first_doc(
        "extended_queries_index",
        &["body", "title", "tag"],
        "tag",
        256,
    );
    assert!(
        answered > 0 && few > 0 && docs_only > 0,
        "{answered} {few} {docs_only}"
    );
}

/// The same over indices the 9.12-10.3 postings formats wrote (`Lucene912`,
/// `Lucene101`, blocks of 128 documents), each by that release's own jars: a
/// term of 128 to 255 documents fills a block there, so it must get no
/// answer -- the walk would otherwise skip it on a wrong first document.
#[test]
fn a_tail_only_terms_first_doc_matches_its_cursor_on_older_formats() {
    let (mut answered, mut few, mut docs_only, mut full) = (0, 0, 0, 0);
    for version in ["9.12.2", "10.0.0", "10.2.2"] {
        for root in ["bwc", "bwc-big"] {
            let path = format!("{root}/{version}");
            if !std::path::Path::new(&format!(
                "{}/../../fixtures/data/{path}",
                env!("CARGO_MANIFEST_DIR")
            ))
            .exists()
            {
                continue;
            }
            let (a, f, d, b) =
                check_tail_only_first_doc(&path, &["body", "docs", "freqs", "f", "d"], "docs", 128);
            answered += a;
            few += f;
            docs_only += d;
            full += b;
        }
    }
    assert!(
        answered > 0 && few > 0 && docs_only > 0 && full > 0,
        "{answered} {few} {docs_only} {full}"
    );
}

/// A sink that breaks ends [`super::extended::visit_terms`]'s walk at that
/// term, on the iterator path (a prefix) and the term-range loop alike.
#[test]
fn visit_terms_stops_where_the_sink_breaks() {
    use crate::directory_reader::DirectoryReader;
    use crate::extended_query::{MultiTermSource, TermRangeQuery};
    use crate::query::PrefixQuery;
    use std::ops::ControlFlow;
    let dir = lucene_store::FsDirectory::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/extended_queries_index"
    ));
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let seg = &opened.as_open_segments()[0];
    for source in [
        MultiTermSource::Prefix(PrefixQuery::new("body", Vec::new())),
        MultiTermSource::TermRange(TermRangeQuery::new("body", None, None, true, true)),
    ] {
        let mut all = 0usize;
        super::extended::visit_terms(seg.fields, &source, None, &mut |_, _| {
            all += 1;
            Ok(ControlFlow::Continue(()))
        })
        .unwrap();
        assert!(all > 3, "{all}");
        let mut seen = 0usize;
        super::extended::visit_terms(seg.fields, &source, None, &mut |_, _| {
            seen += 1;
            Ok(if seen == 3 {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            })
        })
        .unwrap();
        assert_eq!(seen, 3);
    }
}

/// The multi-term builder's edges, and its union scorer driven directly.
#[test]
fn multi_term_edges_and_the_term_union() {
    use crate::directory_reader::DirectoryReader;
    use crate::query::{Clause, PrefixQuery, TermQuery};
    let dir = lucene_store::FsDirectory::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/mixed_boolean_scoring_index"
    ));
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let seg = &opened.as_open_segments()[0];
    let ctx = super::build::LeafContext {
        fields: seg.fields,
        doc_in: seg.doc_in,
        pos_in: seg.pos_in,
        pay_in: seg.pay_in,
        live_docs: None,
        points: None,
        norms: None,
        global: None,
        max_doc: seg.max_doc,
        cache: None,
        reader: None,
        similarity: None,
    };
    fn mt<'a>(c: &Clause, ctx: &super::build::LeafContext<'a>) -> Option<Option<BoxScorer<'a>>> {
        super::multi_term::multi_term(ctx, c, 1.0, Mode::Complete).unwrap()
    }
    let term = Clause::Term(TermQuery::new("body", "w0"));
    assert!(mt(&term, &ctx).is_none(), "not the multi-term family");
    let prefix = Clause::Prefix(PrefixQuery::new("body", "w1"));
    let no_docs = super::build::LeafContext {
        doc_in: None,
        ..ctx
    };
    assert!(mt(&prefix, &no_docs).is_none(), "no .doc input");
    let absent = Clause::Prefix(PrefixQuery::new("nosuchfield", "w"));
    assert!(matches!(mt(&absent, &ctx), Some(None)), "absent field");
    let none = Clause::Prefix(PrefixQuery::new("body", "zzz"));
    assert!(matches!(mt(&none, &ctx), Some(None)), "no matching term");
    // The union itself: advance, next, a 0 score and bound.
    let Some(Some(mut s)) = mt(&prefix, &ctx) else {
        panic!("w1 has terms")
    };
    let first = s.next_doc().unwrap();
    let later = s.advance(first + 100).unwrap();
    assert!(later >= first + 100);
    assert_eq!(s.score().unwrap(), 1.0, "constant-scored");
    let terms = crate::expanded_terms(ctx.fields, &prefix, true)
        .unwrap()
        .unwrap()
        .1;
    let field = ctx.fields.field("body").unwrap();
    let leg = |t: &lucene_codecs::blocktree::SeekedTerm| {
        let c = field
            .lazy_postings_for(
                t,
                ctx.doc_in.unwrap(),
                lucene_codecs::postings::PostingsFlags::DocsOnly,
            )
            .unwrap();
        crate::bulk_scorer::TermLeg::filter(c, t.stats.doc_freq as i64)
    };
    let legs = terms.iter().map(|(_, t)| leg(t)).collect();
    let mut u = super::multi_term::TermUnion::new(legs, None);
    assert_eq!(u.next_doc().unwrap(), first);
    assert_eq!(u.advance(first + 100).unwrap(), later);
    assert_eq!(u.score().unwrap(), 0.0);
    assert_eq!(u.max_score(NO_MORE_DOCS).unwrap(), 0.0);
    assert!(u.cost() > 0);

    // All 16 legs of a blended union, with repeated postings and an
    // overlapping bitset. Check every successor, including ties and EOF.
    use super::cache::{CachedScorer, CachedSet};
    use lucene_codecs::postings::PostingsFlags;
    let mut bits = lucene_util::fixed_bit_set::FixedBitSet::new(seg.max_doc.unwrap() as usize);
    let mut docs = Vec::new();
    for doc in (0..seg.max_doc.unwrap()).step_by(7) {
        // FBS: the loop ends at the bitset length.
        bits.set(doc as usize);
        docs.push(doc);
    }
    let set = CachedSet::Bits {
        cardinality: docs.len() as i64,
        bits,
    };
    let legs = terms
        .iter()
        .take(8)
        .cycle()
        .take(16)
        .map(|(term, state)| {
            docs.extend(
                field
                    .postings_with_flags(term, ctx.doc_in, PostingsFlags::DocsOnly)
                    .unwrap()
                    .unwrap()
                    .docs,
            );
            leg(state)
        })
        .collect();
    let extra = CachedScorer::new(std::sync::Arc::new(set));
    let mut union = super::multi_term::TermUnion::new(legs, Some(Box::new(extra)));
    docs.sort_unstable();
    docs.dedup();
    let mut previous = -1;
    for (i, doc) in docs.into_iter().enumerate() {
        let got = if i % 3 == 1 {
            union.advance(previous + 1).unwrap()
        } else {
            union.next_doc().unwrap()
        };
        assert_eq!(got, doc);
        previous = doc;
    }
    assert_eq!(union.next_doc().unwrap(), NO_MORE_DOCS);
}

/// A filter that stops answering by membership mid-way falls back to the
/// leapfrog, and a leg conjunction takes a threshold on its one scoring leg.
#[test]
fn conjunction_membership_fallback_and_leg_thresholds() {
    use super::conjunction::ConjunctionScorer;
    use std::cell::Cell;
    struct Flaky {
        inner: DocList,
        probes: Cell<u32>,
    }
    impl Scorer for Flaky {
        fn doc_id(&self) -> i32 {
            self.inner.doc_id()
        }
        fn next_doc(&mut self) -> crate::Result<i32> {
            self.inner.next_doc()
        }
        fn advance(&mut self, t: i32) -> crate::Result<i32> {
            self.inner.advance(t)
        }
        fn cost(&self) -> i64 {
            100
        }
        fn score(&mut self) -> crate::Result<f32> {
            Ok(0.0)
        }
        fn max_score(&mut self, _: i32) -> crate::Result<f32> {
            Ok(0.0)
        }
        // Random access for the constructor's probe, then never again.
        fn contains(&self, _doc: i32) -> Option<bool> {
            self.probes.set(self.probes.get() + 1);
            (self.probes.get() == 1).then_some(true)
        }
    }
    let filter = Flaky {
        inner: DocList::new(vec![2, 4, 6, 8], Vec::new()),
        probes: Cell::new(0),
    };
    let lead = DocList::new(vec![1, 2, 3, 6, 7, 9], vec![1.0; 6]);
    let mut c = ConjunctionScorer::new(vec![Box::new(filter)], vec![Box::new(lead)]);
    let mut got = Vec::new();
    let mut d = c.next_doc().unwrap();
    while d != NO_MORE_DOCS {
        got.push(d);
        d = c.next_doc().unwrap();
    }
    assert_eq!(got, [2, 6]);

    // `LegConjunctionScorer`: one scoring leg takes the threshold.
    use crate::directory_reader::DirectoryReader;
    use crate::query::{BooleanQuery, Clause, TermQuery};
    let dir = lucene_store::FsDirectory::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/mixed_boolean_scoring_index"
    ));
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let seg = &opened.as_open_segments()[0];
    let ctx = super::build::LeafContext {
        fields: seg.fields,
        doc_in: seg.doc_in,
        pos_in: seg.pos_in,
        pay_in: seg.pay_in,
        live_docs: None,
        points: None,
        norms: None,
        global: None,
        max_doc: seg.max_doc,
        cache: None,
        reader: None,
        similarity: None,
    };
    let mut b = BooleanQuery::new();
    b.must.push(Clause::Term(TermQuery::new("body", "w0")));
    b.filter.push(Clause::Term(TermQuery::new("body", "w1")));
    let clause = Clause::Boolean(Box::new(b));
    let mut s = super::build::build(&ctx, &clause, 1.0, Mode::TopScores, false)
        .unwrap()
        .unwrap();
    let first = s.next_doc().unwrap();
    s.set_min_competitive_score(f32::MAX).unwrap();
    assert!(
        s.next_doc().unwrap() > first,
        "nothing competes past the threshold"
    );
}

/// A fused constant term follows ConstantScoreScorer's mode-only threshold
/// rule; a genuine term still needs its supplier's top-level notification.
#[test]
fn fused_constant_term_thresholds_preserve_iterator_state_and_score_boundaries() {
    use crate::directory_reader::DirectoryReader;
    use crate::query::{Clause, ConstantScoreQuery, TermQuery};
    let reader = DirectoryReader::open(&lucene_store::FsDirectory::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/mixed_boolean_scoring_index"
    )))
    .unwrap();
    let opened = reader.open_segments().unwrap();
    let seg = &opened.as_open_segments()[0];
    let ctx = super::build::LeafContext {
        fields: seg.fields,
        doc_in: seg.doc_in,
        pos_in: seg.pos_in,
        pay_in: seg.pay_in,
        live_docs: None,
        points: None,
        norms: None,
        global: None,
        max_doc: seg.max_doc,
        cache: None,
        reader: None,
        similarity: None,
    };
    for constant in [false, true] {
        let term = Clause::Term(TermQuery::new("body", "w0"));
        let query = if constant {
            ConstantScoreQuery::new(term, 2.0).into()
        } else {
            term
        };
        for mode in [Mode::TopScores, Mode::Complete, Mode::NoScores] {
            for top_level in [false, true] {
                for positioned in [false, true] {
                    for advance in [false, true] {
                        let mut scorer = super::build::build(&ctx, &query, 1.0, mode, top_level)
                            .unwrap()
                            .unwrap();
                        if constant {
                            scorer.set_min_competitive_score(2.0).unwrap();
                        }
                        if positioned {
                            assert_ne!(scorer.next_doc().unwrap(), NO_MORE_DOCS);
                            if constant && mode.needs_scores() {
                                assert_eq!(scorer.score().unwrap(), 2.0);
                            }
                        }
                        let before = scorer.doc_id();
                        scorer.set_min_competitive_score(f32::INFINITY).unwrap();
                        assert_eq!(scorer.doc_id(), before, "setting a threshold does not move");
                        let next = if advance {
                            scorer.advance(before.saturating_add(1)).unwrap()
                        } else {
                            scorer.next_doc().unwrap()
                        };
                        let prunes = mode == Mode::TopScores && (constant || top_level);
                        assert_eq!(next == NO_MORE_DOCS, prunes);
                        if !prunes {
                            assert!(next > before);
                        }
                    }
                }
            }
        }
    }
}

/// A phrase on a segment without norms scores every document at the
/// unnormed length, like a term does.
#[test]
fn a_phrase_without_norms_scores_unnormed() {
    use crate::directory_reader::DirectoryReader;
    use crate::query::{Clause, PhraseQuery};
    let dir = lucene_store::FsDirectory::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/mixed_boolean_scoring_index"
    ));
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let seg = &opened.as_open_segments()[0];
    let ctx = super::build::LeafContext {
        fields: seg.fields,
        doc_in: seg.doc_in,
        pos_in: seg.pos_in,
        pay_in: seg.pay_in,
        live_docs: None,
        points: None,
        norms: None,
        global: None,
        max_doc: seg.max_doc,
        cache: None,
        reader: None,
        similarity: None,
    };
    let phrase = Clause::Phrase(PhraseQuery::new("body", ["w0", "w1"]));
    let s = super::build::build(&ctx, &phrase, 1.0, Mode::Complete, true)
        .unwrap()
        .unwrap();
    let mut all = All(Vec::new());
    score_segment(&mut Bulk::scorer(s), Mode::Complete, None, &mut all, None).unwrap();
    assert!(!all.0.is_empty());
    assert!(all
        .0
        .iter()
        .all(|&(_, score)| score > 0.0 && score.is_finite()));
}

/// A match-all without a maxDoc of its own (as the JVM decodes it) on a
/// segment that supplies none is an error, not a walk to `i32::MAX`.
#[test]
fn a_match_all_needs_some_max_doc() {
    use super::build::LeafContext;
    use crate::query::{Clause, MatchAllDocsQuery};
    let fields = lucene_codecs::blocktree::BlockTreeFields::default();
    let ctx = LeafContext {
        fields: &fields,
        doc_in: None,
        pos_in: None,
        pay_in: None,
        live_docs: None,
        points: None,
        norms: None,
        global: None,
        max_doc: None,
        cache: None,
        reader: None,
        similarity: None,
    };
    let unknown = Clause::MatchAllDocs(MatchAllDocsQuery::new(i32::MAX));
    assert!(matches!(
        super::build::build(&ctx, &unknown, 1.0, Mode::TopScores, true),
        Err(crate::Error::MatchAllWithoutMaxDoc)
    ));
    let known = Clause::MatchAllDocs(MatchAllDocsQuery::new(3));
    let mut all = All(Vec::new());
    let s = super::build::build(&ctx, &known, 1.0, Mode::Complete, true)
        .unwrap()
        .unwrap();
    score_segment(&mut Bulk::scorer(s), Mode::Complete, None, &mut all, None).unwrap();
    assert_eq!(all.0.len(), 3);
}

/// A collector that records the ranges handed to it apart from the single
/// documents, both expanded into the hits a per-document walk gives.
#[derive(Default)]
struct Ranges {
    hits: Vec<(i32, f32)>,
    ranges: Vec<(i32, i32)>,
}

impl ScoringCollector for Ranges {
    fn collect(&mut self, doc_id: i32, score: f32) {
        self.hits.push((doc_id, score));
    }
    fn collect_range(&mut self, min: i32, max: i32, score: f32) {
        self.ranges.push((min, max));
        self.hits.extend((min..max).map(|d| (d, score)));
    }
}

/// A match-all (`ConstantScoreScorer` over every document) hands its
/// documents over as one `collectRange` when the run is at least half a
/// window, as Java's `DenseConjunctionBulkScorer` does -- and never with
/// deleted documents, under `TOP_SCORES`, or for a short segment.
#[test]
fn a_match_all_collects_its_documents_as_ranges() {
    use super::build::LeafContext;
    use crate::query::{Clause, MatchAllDocsQuery};
    let fields = lucene_codecs::blocktree::BlockTreeFields::default();
    let ctx = LeafContext {
        fields: &fields,
        doc_in: None,
        pos_in: None,
        pay_in: None,
        live_docs: None,
        points: None,
        norms: None,
        global: None,
        max_doc: None,
        cache: None,
        reader: None,
        similarity: None,
    };
    let run = |max_doc: i32, mode: Mode, live: Option<&lucene_util::fixed_bit_set::FixedBitSet>| {
        let q = Clause::MatchAllDocs(MatchAllDocsQuery::new(max_doc));
        let s = super::build::build(&ctx, &q, 2.0, mode, true)
            .unwrap()
            .unwrap();
        let mut got = Ranges::default();
        score_segment(&mut Bulk::scorer(s), mode, live, &mut got, None).unwrap();
        got
    };
    for (mode, score) in [(Mode::Complete, 2.0), (Mode::NoScores, 0.0)] {
        let got = run(5000, mode, None);
        assert_eq!(got.ranges, vec![(0, 5000)], "{mode:?}");
        assert_eq!(got.hits, (0..5000).map(|d| (d, score)).collect::<Vec<_>>());
    }
    // Too short a run: a document at a time.
    let short = run(100, Mode::Complete, None);
    assert!(short.ranges.is_empty());
    assert_eq!(short.hits.len(), 100);
    // Deleted documents: each live one, alone.
    let mut live = lucene_util::fixed_bit_set::FixedBitSet::new(5000);
    for d in (0..5000).filter(|d| d % 7 != 0) {
        // FBS: `d < 5000`, the bitset's size.
        live.set(d);
    }
    let deleted = run(5000, Mode::Complete, Some(&live));
    assert!(deleted.ranges.is_empty());
    assert_eq!(
        deleted.hits.iter().map(|h| h.0).collect::<Vec<_>>(),
        (0..5000).filter(|d| d % 7 != 0).collect::<Vec<_>>()
    );
    // Top scores: the scorer's own walk.
    let mut top = TopDocsCollector::new(3);
    let q = Clause::MatchAllDocs(MatchAllDocsQuery::new(5000));
    let s = super::build::build(&ctx, &q, 2.0, Mode::TopScores, true)
        .unwrap()
        .unwrap();
    score_segment(&mut Bulk::scorer(s), Mode::TopScores, None, &mut top, None).unwrap();
    assert_eq!(pairs(top.top_docs()), vec![(0, 2.0), (1, 2.0), (2, 2.0)]);
}

fn node_is_bool(node: &Node) -> bool {
    matches!(node, Node::Bool { .. })
}

#[test]
fn deleted_documents_are_never_collected() {
    let mut rng = Rng(7);
    let mut live = lucene_util::fixed_bit_set::FixedBitSet::new(MAX_DOC as usize);
    for d in 0..MAX_DOC {
        if d % 3 != 0 {
            // FBS: `d < MAX_DOC`, the bitset's size.
            live.set(d as usize);
        }
    }
    for _ in 0..200 {
        let node = random_node(&mut rng, 2);
        let mut all = All(Vec::new());
        if let Some(s) = build(&node, Mode::Complete, true) {
            score_segment(
                &mut Bulk::scorer(s),
                Mode::Complete,
                Some(&live),
                &mut all,
                None,
            )
            .unwrap();
        }
        let want: Vec<(i32, f32)> = expected(&node, true)
            .into_iter()
            .filter(|h| h.0 % 3 != 0)
            .collect();
        assert_eq!(all.0, want);
    }
}

/// A shared collector that already holds a threshold from an earlier segment
/// hands it to the next segment's scorer before its first document.
#[test]
fn a_threshold_from_an_earlier_segment_prunes_from_the_first_document() {
    let leaf = Leaf::new(
        (0..MAX_DOC).map(|d| (d, 1.0)).collect(),
        (0..MAX_DOC).collect(),
        false,
    );
    let node = Node::Const(1.0, Box::new(Node::Leaf(leaf)));
    let mut top = TopDocsCollector::with_total_hits_threshold(2, 2);
    for d in 0..3 {
        top.collect(10_000 + d, 5.0);
    }
    let s = build(&node, Mode::TopScores, true).unwrap();
    score_segment(&mut Bulk::scorer(s), Mode::TopScores, None, &mut top, None).unwrap();
    assert_eq!(
        top.total_hits().value,
        3,
        "a constant 1.0 cannot beat 5.0: nothing in this segment is visited"
    );
}

#[test]
fn doc_list_iterates_advances_and_scores() {
    let mut l = DocList::new(vec![2, 5, 9], vec![0.5, 1.5, 1.0]);
    assert_eq!(l.doc_id(), -1);
    assert_eq!(l.cost(), 3);
    assert_eq!(l.max_score(NO_MORE_DOCS).unwrap(), 1.5);
    assert_eq!(l.next_doc().unwrap(), 2);
    assert_eq!(l.score().unwrap(), 0.5);
    assert_eq!(l.advance(6).unwrap(), 9);
    assert_eq!(l.score().unwrap(), 1.0);
    assert_eq!(l.advance(10).unwrap(), NO_MORE_DOCS);
    assert_eq!(l.next_doc().unwrap(), NO_MORE_DOCS);
    let mut unscored = DocList::new(vec![1], Vec::new());
    assert_eq!(unscored.next_doc().unwrap(), 1);
    assert_eq!(unscored.score().unwrap(), 0.0);
}

#[test]
fn all_docs_is_the_whole_range() {
    let mut a = AllDocs::new(3);
    assert_eq!(a.cost(), 3);
    assert_eq!(a.next_doc().unwrap(), 0);
    assert_eq!(a.advance(2).unwrap(), 2);
    assert_eq!(a.next_doc().unwrap(), NO_MORE_DOCS);
    assert_eq!(a.score().unwrap(), 0.0);
    assert_eq!(a.max_score(0).unwrap(), 0.0);
}

#[test]
fn wand_scaling_matches_lucene() {
    use super::wand::{scale_max_score, scaling_factor};
    // WANDScorer.scalingFactor: FLOAT_MANTISSA_BITS - 1 - getExponent.
    assert_eq!(scaling_factor(1.0), 23);
    assert_eq!(scaling_factor(3.0), 22);
    assert_eq!(scaling_factor(0.25), 25);
    assert_eq!(scaling_factor(0.0), scaling_factor(f32::from_bits(1)) + 1);
    assert_eq!(scaling_factor(f32::INFINITY), scaling_factor(f32::MAX) - 1);
    // Rounds up, and saturates at 2^24 - 1.
    assert_eq!(scale_max_score(1.0, 23), 1 << 23);
    assert_eq!(scale_max_score(1.5, 0), 2);
    assert_eq!(scale_max_score(4.0, 23), (1 << 24) - 1);
}

// ---- the real postings: which bulk scorer each fixture query reaches -------

mod fixture {
    use std::collections::{BTreeSet, HashMap};

    use crate::directory_reader::DirectoryReader;
    use crate::exec::{bulk_boolean, LeafContext, Mode};
    use crate::field_norms::FieldNorms;
    use crate::query::{BoostQuery, ConstantScoreQuery, DisjunctionMaxQuery};
    use crate::{BooleanQuery, Clause, TermQuery};

    fn dir() -> String {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/data/mixed_boolean_scoring_index"
        )
        .to_string()
    }

    #[test]
    fn dense_prohibited_terms_preserve_scores_thresholds_and_window_resumes() {
        let reader = DirectoryReader::open(&lucene_store::FsDirectory::open(dir())).unwrap();
        let opened = reader.open_segments().unwrap();
        let segments = opened.as_open_segments();
        let norms = reader.field_norms_by_field(&["body".to_string()]).unwrap();
        let q = parse("(b 0 (+ (t w0)) (+ (t w1)) (? (t w2)) (- (t w3)))");
        for (i, seg) in segments.iter().enumerate() {
            let run = |cache, threshold, live| {
                let ctx = LeafContext {
                    cache,
                    live_docs: live,
                    norms: Some(&norms[i]),
                    ..LeafContext::for_spans(seg)
                };
                let mut bulk = bulk_boolean(&ctx, &q, 1.0, Mode::TopScores)
                    .unwrap()
                    .unwrap();
                let mut top = crate::TopDocsCollector::with_total_hits_threshold(10, threshold);
                let mut min = 0;
                let mut next = Vec::new();
                for max in [63, 129, 4096, 8193, crate::exec::NO_MORE_DOCS] {
                    next.push(
                        bulk.score(Mode::TopScores, live, &mut top, min, max)
                            .unwrap(),
                    );
                    min = max;
                }
                let hits = top
                    .top_docs()
                    .iter()
                    .map(|d| (d.doc_id, d.score.to_bits()))
                    .collect::<Vec<_>>();
                (bulk.kind(), (next, bulk.cost(), hits, top.total_hits()))
            };
            for n in 0..7 {
                let threshold = [0, 100, u64::MAX][n % 3];
                let live = if n == 5 { None } else { seg.live_docs };
                let (kind, actual) = run(seg.cache, threshold, live);
                assert_eq!(actual, run(None, threshold, live).1);
                assert_eq!(
                    kind,
                    if n < 4 {
                        "req_excl_opt_term"
                    } else {
                        "req_bits_excl_opt_term"
                    }
                );
            }
        }
    }

    /// `+a ?b -c`, `+a #bits ?b` and `+a #bits ?b -c` under `TOP_SCORES`
    /// run the scorer tree's own `ReqOptSumScorer` monomorphically: the same
    /// window resumes, cost, hits, scores and total as the boxed tree.
    #[test]
    fn term_exclusion_and_bit_filter_req_opt_match_the_scorer_tree() {
        let reader = DirectoryReader::open(&lucene_store::FsDirectory::open(dir())).unwrap();
        let mut opened = reader.open_segments().unwrap();
        opened.open_points().unwrap();
        let segments = opened.as_open_segments();
        let norms = reader.field_norms_by_field(&["body".to_string()]).unwrap();
        let mut kinds = BTreeSet::new();
        for text in [
            "(b 0 (+ (t w0)) (? (t w2)) (- (t w3)))",
            "(b 0 (+ (t w9)) (? (t w1)) (- (t w40)))",
            "(b 0 (+ (t w0)) (# (r 1000 8000)) (? (t w2)))",
            "(b 0 (+ (t w9)) (# (r 200 11700)) (? (t w0)))",
            "(b 0 (+ (t w0)) (# (r 1000 8000)) (? (t w2)) (- (t w3)))",
            "(b 0 (+ (t w1)) (# (r 0 11000)) (? (t w5)) (- (t w2)))",
        ] {
            let q = parse(text);
            for (i, seg) in segments.iter().enumerate() {
                let ctx = LeafContext {
                    fields: seg.fields,
                    doc_in: seg.doc_in,
                    pos_in: seg.pos_in,
                    pay_in: seg.pay_in,
                    live_docs: seg.live_docs,
                    points: seg.points,
                    norms: Some(&norms[i]),
                    global: None,
                    max_doc: seg.max_doc,
                    cache: seg.cache,
                    reader: seg.reader,
                    similarity: None,
                };
                for threshold in [0, 100, u64::MAX] {
                    if crate::exec::bulk::bulk_boolean_own(&ctx, &q, 1.0, Mode::TopScores)
                        .unwrap()
                        .is_none()
                    {
                        // A sparse filter is no bit set: the scorer tree runs.
                        continue;
                    }
                    let run = |tree: bool| {
                        let mut bulk = if tree {
                            let clause = Clause::Boolean(Box::new(q.clone()));
                            crate::exec::Bulk::scorer(
                                crate::exec::build::build(
                                    &ctx,
                                    &clause,
                                    1.0,
                                    Mode::TopScores,
                                    true,
                                )
                                .unwrap()
                                .unwrap(),
                            )
                        } else {
                            crate::exec::bulk::bulk_boolean_own(&ctx, &q, 1.0, Mode::TopScores)
                                .unwrap()
                                .unwrap_or_else(|| panic!("{text}: no bulk scorer"))
                        };
                        let mut top =
                            crate::TopDocsCollector::with_total_hits_threshold(10, threshold);
                        let mut min = 0;
                        let mut next = Vec::new();
                        for max in [63, 127, 1023, 4097, 8193, crate::exec::NO_MORE_DOCS] {
                            next.push(
                                bulk.score(Mode::TopScores, seg.live_docs, &mut top, min, max)
                                    .unwrap(),
                            );
                            min = max;
                        }
                        let hits = top
                            .top_docs()
                            .iter()
                            .map(|d| (d.doc_id, d.score.to_bits()))
                            .collect::<Vec<_>>();
                        (bulk.kind(), (next, bulk.cost(), hits, top.total_hits()))
                    };
                    let (kind, actual) = run(false);
                    kinds.insert(kind);
                    assert_eq!(
                        actual,
                        run(true).1,
                        "{text}, segment {i}, threshold {threshold}"
                    );
                }
            }
        }
        assert_eq!(
            kinds,
            BTreeSet::from([
                "req_term_excl_opt_term",
                "req_term_bits_opt_term",
                "req_term_bits_excl_opt_term"
            ])
        );
    }

    /// A lone `combined_fields` query is `BatchScoreBulkScorer` over
    /// `CombinedFieldScorer`: a document is collected, and so counted, only
    /// when its score reaches the minimum competitive score at that point.
    /// The window scorer matches that rule, written out over the scorer
    /// tree's `FreqSumScorer` one document at a time.
    #[test]
    fn lone_combined_field_collects_only_competitive_documents() {
        use crate::collector::{ScoringCollector, TopDocsCollector};
        use crate::exec::{Bulk, NO_MORE_DOCS};
        use crate::extended_query::{CombinedFieldQuery, ExtendedQuery};
        let reader = DirectoryReader::open(&lucene_store::FsDirectory::open(dir())).unwrap();
        let opened = reader.open_segments().unwrap();
        let segments = opened.as_open_segments();
        let norms = reader.field_norms_by_field(&["body".to_string()]).unwrap();
        let mut pruned = 0;
        for (term, fields) in [
            ("w0", vec![("body", 1.0f32)]),
            ("w1", vec![("body", 1.0), ("body", 2.0)]),
            ("w5", vec![("body", 1.5)]),
        ] {
            let q = CombinedFieldQuery::new(
                term.as_bytes().to_vec(),
                fields.iter().map(|&(f, w)| (f.to_string(), w)),
            )
            .unwrap();
            let clause = Clause::Extended(Box::new(ExtendedQuery::CombinedField(q.clone())));
            for (i, seg) in segments.iter().enumerate() {
                let ctx = LeafContext {
                    norms: Some(&norms[i]),
                    ..LeafContext::for_spans(seg)
                };
                for threshold in [0, 100, u64::MAX] {
                    let mut top = TopDocsCollector::with_total_hits_threshold(10, threshold);
                    let window =
                        crate::exec::extended::combined_field_bulk(&ctx, &q, 1.0, Mode::TopScores)
                            .unwrap()
                            .unwrap()
                            .unwrap();
                    let mut bulk = Bulk::Combined(window);
                    assert_eq!(bulk.kind(), "combined");
                    bulk.score(Mode::TopScores, seg.live_docs, &mut top, 0, NO_MORE_DOCS)
                        .unwrap();
                    let mut want = TopDocsCollector::with_total_hits_threshold(10, threshold);
                    let mut scorer =
                        crate::exec::build::build(&ctx, &clause, 1.0, Mode::TopScores, true)
                            .unwrap()
                            .unwrap();
                    let mut doc = scorer.next_doc().unwrap();
                    while doc != NO_MORE_DOCS {
                        if seg.live_docs.is_none_or(|l| l.get_doc(doc)) {
                            let score = scorer.score().unwrap();
                            if score >= crate::bulk_scorer::min_competitive_score(&want) {
                                want.collect(doc, score);
                            }
                        }
                        doc = scorer.next_doc().unwrap();
                    }
                    let hits = |c: &TopDocsCollector| {
                        c.top_docs()
                            .iter()
                            .map(|d| (d.doc_id, d.score.to_bits()))
                            .collect::<Vec<_>>()
                    };
                    assert_eq!(hits(&top), hits(&want), "{term}, segment {i}, {threshold}");
                    assert_eq!(
                        top.total_hits(),
                        want.total_hits(),
                        "{term}, segment {i}, {threshold}"
                    );
                    if threshold == 100 && want.total_hits().value < scorer.cost() as u64 {
                        pruned += 1;
                    }
                }
            }
        }
        assert!(pruned > 0, "no run skipped a non-competitive document");
    }

    #[test]
    fn sparse_leads_and_exclusions_do_not_admit_term_masks() {
        let reader = DirectoryReader::open(&lucene_store::FsDirectory::open(dir())).unwrap();
        let opened = reader.open_segments().unwrap();
        let segments = opened.as_open_segments();
        let seg = &segments[0];
        let cache = seg.cache.unwrap();
        let ctx = LeafContext {
            cache: Some(cache),
            ..LeafContext::for_spans(seg)
        };
        for text in [
            "(b 0 (+ (t w40)) (+ (t w1)) (? (t w2)) (- (t w3)))",
            "(b 0 (+ (t w0)) (+ (t w1)) (? (t w2)) (- (t w40)))",
        ] {
            let q = parse(text);
            for _ in 0..6 {
                let bulk = bulk_boolean(&ctx, &q, 1.0, Mode::TopScores)
                    .unwrap()
                    .unwrap();
                assert_eq!(bulk.kind(), "req_excl_opt_term");
            }
            assert_eq!(cache.stats().0, 0);
        }
    }

    #[test]
    fn bit_filtered_terms_resume_and_prune_like_the_scorer_tree() {
        let reader = DirectoryReader::open(&lucene_store::FsDirectory::open(dir())).unwrap();
        let mut opened = reader.open_segments().unwrap();
        opened.open_points().unwrap();
        let segments = opened.as_open_segments();
        let norms = reader.field_norms_by_field(&["body".to_string()]).unwrap();
        let seg = &segments[0];
        assert!(seg.live_docs.is_some());
        // The point range leads the frequent term, but follows the rare one.
        let mut leads = BTreeSet::new();
        for text in [
            "(b 0 (+ (t w0)) (# (r 1000 8000)))",
            "(b 0 (+ (t w9)) (# (r 200 11700)))",
            "(b 0 (+ (boost -0.0 (t w0))) (# (r 1000 8000)))",
        ] {
            let q = parse(text);
            let ctx = LeafContext {
                fields: seg.fields,
                doc_in: seg.doc_in,
                pos_in: seg.pos_in,
                pay_in: seg.pay_in,
                live_docs: seg.live_docs,
                points: seg.points,
                norms: Some(&norms[0]),
                global: None,
                max_doc: seg.max_doc,
                cache: seg.cache,
                reader: seg.reader,
                similarity: None,
            };
            for threshold in [0, 100, u64::MAX] {
                let run = |scalar| {
                    super::BATCHES_OFF.with(|off| off.set(scalar));
                    let mut bulk = bulk_boolean(&ctx, &q, 1.0, Mode::TopScores)
                        .unwrap()
                        .unwrap();
                    super::BATCHES_OFF.with(|off| off.set(false));
                    let mut top = crate::TopDocsCollector::with_total_hits_threshold(10, threshold);
                    let mut min = 0;
                    let mut next = Vec::new();
                    for max in [63, 127, 1023, 4097, 8193, crate::exec::NO_MORE_DOCS] {
                        next.push(
                            bulk.score(Mode::TopScores, seg.live_docs, &mut top, min, max)
                                .unwrap(),
                        );
                        min = max;
                    }
                    let lead = match &bulk {
                        crate::exec::Bulk::BitFilteredTerm(term, _, cost) => {
                            Some(*cost <= term.cost)
                        }
                        _ => None,
                    };
                    (
                        lead,
                        (
                            next,
                            bulk.cost(),
                            top.top_docs()
                                .iter()
                                .map(|d| (d.doc_id, d.score.to_bits()))
                                .collect::<Vec<_>>(),
                            top.total_hits(),
                        ),
                    )
                };
                let (lead, actual) = run(false);
                leads.insert(lead.expect("specialized scorer"));
                let (generic, reference) = run(true);
                assert_eq!(generic, None);
                assert_eq!(actual, reference, "{text}, threshold {threshold}");
            }
        }
        assert_eq!(leads, BTreeSet::from([false, true]));
    }

    #[test]
    fn optional_terms_under_a_bit_set_filter_rank_like_the_complete_pass() {
        let reader = DirectoryReader::open(&lucene_store::FsDirectory::open(dir())).unwrap();
        let mut opened = reader.open_segments().unwrap();
        opened.open_points().unwrap();
        let segments = opened.as_open_segments();
        let norms = reader.field_norms_by_field(&["body".to_string()]).unwrap();
        let seg = &segments[0];
        let ctx = LeafContext {
            fields: seg.fields,
            doc_in: seg.doc_in,
            pos_in: seg.pos_in,
            pay_in: seg.pay_in,
            live_docs: seg.live_docs,
            points: seg.points,
            norms: Some(&norms[0]),
            global: None,
            max_doc: seg.max_doc,
            cache: None,
            reader: seg.reader,
            similarity: None,
        };
        for text in [
            "(b 0 (? (t w0)) (? (t w1)) (# (r 1000 8000)))",
            "(b 0 (? (t w2)) (? (t w9)) (? (t w40)) (# (r 200 11700)))",
        ] {
            let q = parse(text);
            let run = |mode, threshold| {
                let mut bulk = bulk_boolean(&ctx, &q, 1.0, mode).unwrap().unwrap();
                let mut top = crate::TopDocsCollector::with_total_hits_threshold(10, threshold);
                let mut min = 0;
                for max in [63, 1023, 4097, crate::exec::NO_MORE_DOCS] {
                    bulk.score(mode, seg.live_docs, &mut top, min, max).unwrap();
                    min = max;
                }
                let hits: Vec<_> = top
                    .top_docs()
                    .iter()
                    .map(|d| (d.doc_id, d.score.to_bits()))
                    .collect();
                (bulk.kind(), hits, top.total_hits())
            };
            let (_, want, total) = run(Mode::Complete, u64::MAX);
            assert!(total.value > 100, "{text}");
            for threshold in [0, 100, u64::MAX] {
                let (kind, hits, got) = run(Mode::TopScores, threshold);
                assert_eq!(kind, "filter_bits_opt_term_sum", "{text}");
                assert_eq!(hits, want, "{text}, threshold {threshold}");
                if threshold == u64::MAX {
                    assert_eq!(got, total, "{text}");
                } else {
                    assert!(got.value >= threshold.min(total.value), "{text}");
                }
            }
        }
    }

    /// `GenMixedBooleanScoring`'s grammar, as `tests/mixed_boolean_fixtures.rs`
    /// parses it.
    pub(super) fn parse(text: &str) -> BooleanQuery {
        let toks: Vec<String> = text
            .replace('(', " ( ")
            .replace(')', " ) ")
            .split_whitespace()
            .map(str::to_string)
            .collect();
        let mut at = 0;
        let clause = node(&toks, &mut at);
        match clause {
            Clause::Boolean(b) => *b,
            other => BooleanQuery {
                must: vec![other],
                ..Default::default()
            },
        }
    }

    fn node(t: &[String], at: &mut usize) -> Clause {
        {
            use crate::query::{PrefixQuery, RegexpQuery, TermInSetQuery, WildcardQuery};
            let op = t[*at + 1].as_str();
            if op == "r" {
                let min: i64 = t[*at + 2].parse().unwrap();
                let max: i64 = t[*at + 3].parse().unwrap();
                *at += 5;
                return Clause::PointsRange(crate::query::PointsRangeQuery::new("n", min, max));
            }
            if matches!(op, "pre" | "wc" | "re" | "ts") {
                *at += 2;
                let mut words = Vec::new();
                while t[*at] != ")" {
                    words.push(t[*at].clone());
                    *at += 1;
                }
                *at += 1;
                let w = words[0].clone();
                return match op {
                    "pre" => Clause::Prefix(PrefixQuery::new("body", w.into_bytes())),
                    "wc" => Clause::Wildcard(WildcardQuery::new("body", w.into_bytes())),
                    "re" => Clause::Regexp(RegexpQuery::new("body", w)),
                    _ => Clause::TermInSet(TermInSetQuery::new(
                        "body",
                        words.iter().map(|w| w.clone().into_bytes()),
                    )),
                };
            }
        }
        if t[*at + 1] == "p" || t[*at + 1] == "ps" {
            let slop: u32 = if t[*at + 1] == "ps" {
                *at += 1;
                t[*at + 1].parse().unwrap()
            } else {
                0
            };
            *at += 2;
            let mut words = Vec::new();
            while t[*at] != ")" {
                words.push(t[*at].clone());
                *at += 1;
            }
            *at += 1;
            return Clause::Phrase(crate::query::PhraseQuery::new("body", words).with_slop(slop));
        }
        let mut next = || {
            *at += 1;
            t[*at - 1].clone()
        };
        assert_eq!(next(), "(");
        let op = next();
        let q = match op.as_str() {
            "t" => Clause::Term(TermQuery::new("body", next().into_bytes())),
            "boost" => {
                let f: f32 = next().parse().unwrap();
                BoostQuery::new(node(t, at), f).into()
            }
            "const" => ConstantScoreQuery::new(node(t, at), 1.0).into(),
            "dismax" => {
                let tie: f32 = next().parse().unwrap();
                let mut ds = Vec::new();
                while t[*at] == "(" {
                    ds.push(node(t, at));
                }
                DisjunctionMaxQuery::new(ds, tie).into()
            }
            "b" => {
                let mut b = BooleanQuery::new();
                b.minimum_should_match = next().parse().unwrap();
                while t[*at] == "(" {
                    *at += 1;
                    let occur = t[*at].clone();
                    *at += 1;
                    let c = node(t, at);
                    match occur.as_str() {
                        "+" => b.must.push(c),
                        "#" => b.filter.push(c),
                        "?" => b.should.push(c),
                        _ => b.must_not.push(c),
                    }
                    assert_eq!(t[*at], ")");
                    *at += 1;
                }
                Clause::Boolean(Box::new(b))
            }
            other => panic!("unknown op {other}"),
        };
        assert_eq!(t[*at], ")");
        *at += 1;
        q
    }

    fn manifest() -> HashMap<String, String> {
        std::fs::read_to_string(format!("{}/manifest.properties", dir()))
            .expect("fixture manifest")
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    /// A per-field similarity whose similarity for the searched field is the
    /// default BM25 scores every document bit for bit as no similarity does
    /// (and so as the default path's Lucene fixtures check), in every mode.
    #[test]
    fn a_per_field_default_bm25_scores_as_the_default() {
        use crate::similarities::{
            Bm25Similarity, ClassicSimilarity, PerFieldSimilarity, Similarity,
        };
        use std::sync::Arc;
        let reader = DirectoryReader::open(&lucene_store::FsDirectory::open(dir())).unwrap();
        let opened = reader.open_segments().unwrap();
        let segments = opened.as_open_segments();
        let owned: Vec<HashMap<String, FieldNorms<'_>>> = reader
            .field_norms("body")
            .unwrap()
            .into_iter()
            .map(|n| n.into_iter().map(|n| ("body".to_string(), n)).collect())
            .collect();
        let per_field = PerFieldSimilarity::new(Arc::new(Bm25Similarity::default()))
            .with_field("other", Arc::new(ClassicSimilarity::default()));
        let mut compared = 0;
        for w in ["w0", "w1", "w2", "w9"] {
            let q = BooleanQuery::new().with_must([Clause::Term(TermQuery::new("body", w))]);
            let global = crate::multi_segment::global_boolean_stats(&segments, &q).unwrap();
            let clause = Clause::Term(TermQuery::new("body", w));
            for (s, seg) in segments.iter().enumerate() {
                for mode in [Mode::TopScores, Mode::Complete] {
                    let scores = |sim: Option<&dyn Similarity>| {
                        let ctx = LeafContext {
                            fields: seg.fields,
                            doc_in: seg.doc_in,
                            pos_in: seg.pos_in,
                            pay_in: seg.pay_in,
                            live_docs: seg.live_docs,
                            points: seg.points,
                            norms: Some(&owned[s]),
                            global: Some(&global),
                            max_doc: None,
                            cache: None,
                            reader: None,
                            similarity: sim,
                        };
                        let mut out = Vec::new();
                        if let Some(mut sc) =
                            crate::exec::build::build(&ctx, &clause, 1.0, mode, true).unwrap()
                        {
                            loop {
                                let d = sc.next_doc().unwrap();
                                if d == crate::exec::NO_MORE_DOCS {
                                    break;
                                }
                                out.push((d, sc.score().unwrap().to_bits()));
                            }
                        }
                        out
                    };
                    let want = scores(None);
                    assert_eq!(scores(Some(&per_field)), want, "{w} {mode:?}");
                    compared += want.len();
                }
            }
        }
        assert!(compared > 0);
    }

    /// Every bulk scorer the dispatch can choose is reached by some fixture
    /// query -- so the Lucene differential test in
    /// `tests/mixed_boolean_fixtures.rs` covers each of them, not only the
    /// ones a query mix happens to reach. Also runs every query in
    /// `COMPLETE_NO_SCORES` and checks its count against Lucene's.
    #[test]
    fn the_fixture_queries_reach_every_bulk_scorer_and_count_like_lucene() {
        let m = manifest();
        let reader = DirectoryReader::open(&lucene_store::FsDirectory::open(dir())).unwrap();
        let mut opened = reader.open_segments().unwrap();
        opened.open_points().unwrap();
        let segments = opened.as_open_segments();
        let owned: Vec<HashMap<String, FieldNorms<'_>>> = reader
            .field_norms("body")
            .unwrap()
            .into_iter()
            .map(|n| n.into_iter().map(|n| ("body".to_string(), n)).collect())
            .collect();
        let norms: Vec<Option<&HashMap<String, FieldNorms<'_>>>> = owned.iter().map(Some).collect();
        let count: usize = m["query_count"].parse().unwrap();
        let mut kinds = BTreeSet::new();
        for i in 0..count {
            let q = parse(&m[&format!("query.{i}")]);
            let global = crate::multi_segment::global_boolean_stats(&segments, &q).unwrap();
            // The pruned search, as the Lucene differential runs it.
            crate::multi_segment::search_boolean_query_multi_segment_maxscore_counting(
                &segments, &q, &norms, 10, 100,
            )
            .unwrap();
            let mut total = 0u64;
            for (s, seg) in segments.iter().enumerate() {
                let ctx = LeafContext {
                    fields: seg.fields,
                    doc_in: seg.doc_in,
                    pos_in: seg.pos_in,
                    pay_in: seg.pay_in,
                    live_docs: seg.live_docs,
                    points: seg.points,
                    norms: norms[s],
                    global: Some(&global),
                    max_doc: None,
                    cache: None,
                    reader: None,
                    similarity: None,
                };
                for mode in [Mode::TopScores, Mode::Complete, Mode::NoScores] {
                    if let Some(b) = bulk_boolean(&ctx, &q, 1.0, mode).unwrap() {
                        kinds.insert(b.kind());
                        // `BulkScorer.cost()` is the scorer supplier's cost
                        // whichever bulk scorer is picked, but for
                        // `filteredOptionalBulkScorer`'s `MaxScoreBulkScorer`,
                        // which sums its optional clauses and leaves its filter
                        // out (a lone `MUST` disjunction beside a filter
                        // is inlined into one, as `BooleanQuery.rewrite`
                        // does).
                        if matches!(
                            b,
                            crate::exec::Bulk::Disjunction(_, Some(_), _)
                                | crate::exec::Bulk::TermFilteredDisjunction(..)
                                | crate::exec::Bulk::ScorerDisjunction(_, Some(_), _)
                        ) {
                            continue;
                        }
                        let tree = crate::exec::build::build_boolean(&ctx, &q, 1.0, mode, true)
                            .unwrap()
                            .unwrap();
                        assert_eq!(
                            b.cost(),
                            tree.cost(),
                            "{} {mode:?}: cost",
                            m[&format!("query.{i}")]
                        );
                    }
                }
                if let Some(mut b) = bulk_boolean(&ctx, &q, 1.0, Mode::NoScores).unwrap() {
                    kinds.insert(b.kind());
                    let mut c = Count(0);
                    crate::exec::score_segment(
                        &mut b,
                        Mode::NoScores,
                        seg.live_docs,
                        &mut c,
                        ctx.max_doc,
                    )
                    .unwrap();
                    total += c.0;
                }
                // The dense conjunction, whatever the sizes: the same
                // documents collected one by one, and the same count by
                // popcount.
                let docs_of = |force: bool| {
                    crate::exec::tests::FORCE_DENSE_CONJUNCTION.with(|f| f.set(force));
                    let mut docs = Docs(Vec::new());
                    let mut kind = "";
                    if let Some(mut b) = bulk_boolean(&ctx, &q, 1.0, Mode::NoScores).unwrap() {
                        kind = b.kind();
                        crate::exec::score_segment(
                            &mut b,
                            Mode::NoScores,
                            seg.live_docs,
                            &mut docs,
                            ctx.max_doc,
                        )
                        .unwrap();
                    }
                    let mut counted = Popcount(0);
                    if let Some(mut b) = bulk_boolean(&ctx, &q, 1.0, Mode::NoScores).unwrap() {
                        crate::exec::score_segment(
                            &mut b,
                            Mode::NoScores,
                            seg.live_docs,
                            &mut counted,
                            ctx.max_doc,
                        )
                        .unwrap();
                    }
                    crate::exec::tests::FORCE_DENSE_CONJUNCTION.with(|f| f.set(false));
                    (kind, docs.0, counted.0)
                };
                // `minimum_should_match`: leads enumerate the candidates and the
                // tail is looked up, as against every clause decoded a window
                // at a time -- the same documents and scores, with and without
                // a threshold.
                for mode in [Mode::Complete, Mode::TopScores] {
                    let hits_of = |sparse: bool| {
                        crate::exec::tests::FORCE_SPARSE_MSM.with(|f| f.set(sparse));
                        let mut all = crate::exec::tests::All(Vec::new());
                        let mut top = crate::TopDocsCollector::with_total_hits_threshold(5, 5);
                        let mut kind = "";
                        if let Some(mut b) = bulk_boolean(&ctx, &q, 1.0, mode).unwrap() {
                            kind = b.kind();
                            let c: &mut dyn crate::ScoringCollector = if mode == Mode::Complete {
                                &mut all
                            } else {
                                &mut top
                            };
                            crate::exec::score_segment(&mut b, mode, seg.live_docs, c, ctx.max_doc)
                                .unwrap();
                        }
                        crate::exec::tests::FORCE_SPARSE_MSM.with(|f| f.set(false));
                        (kind, all.0, crate::exec::tests::pairs(top.top_docs()))
                    };
                    let (kind, dense_all, dense_top) = hits_of(false);
                    if kind == "min_should_match" {
                        let (_, sparse_all, sparse_top) = hits_of(true);
                        assert_eq!(
                            sparse_all,
                            dense_all,
                            "{}: sparse msm {mode:?}",
                            m[&format!("query.{i}")]
                        );
                        assert_eq!(
                            sparse_top,
                            dense_top,
                            "{}: sparse msm top {mode:?}",
                            m[&format!("query.{i}")]
                        );
                    }
                }
                let (_, want, _) = docs_of(false);
                let (kind, got, counted) = docs_of(true);
                if !kind.is_empty() {
                    kinds.insert(kind);
                }
                assert_eq!(
                    got,
                    want,
                    "{}: dense conjunction docs",
                    m[&format!("query.{i}")]
                );
                assert_eq!(
                    counted,
                    want.len() as u64,
                    "{}: dense count",
                    m[&format!("query.{i}")]
                );
            }
            assert_eq!(
                total.to_string(),
                m[&format!("query.{i}.total")],
                "{}: COMPLETE_NO_SCORES count",
                m[&format!("query.{i}")]
            );
        }
        let all: BTreeSet<&str> = [
            "scorer",
            "term",
            "conjunction",
            "filtered_term",
            "scorer_conjunction",
            "disjunction",
            "filtered_disjunction",
            "min_should_match",
            "scorer_disjunction",
            "req_opt",
            // A one-phase nested boolean beside one optional term, scored
            // exhaustively (`COMPLETE`: no threshold to skip on).
            "req_scorer_opt",
            // `+a ?b` for top scores.
            "req_opt_terms",
            "req_opt_term_sum",
            // `#a ?b ?c` for top scores.
            "filter_opt_term_sum",
            // `+a +b ?c -d` for top scores.
            "req_excl_opt_term",
            "req_excl",
            "dismax",
            "union",
            "dense_conjunction",
        ]
        .into_iter()
        .collect();
        assert_eq!(kinds, all, "bulk scorers the fixture reaches");
    }

    /// A scored dismax of terms (`TermDisMaxScorer`) answers every question
    /// the dismax `DisjunctionScorer` over the same terms answers: the
    /// documents a walk of `next_doc`s and `advance`s lands on, their
    /// scores and run ends, the block bounds (`advance_shallow`,
    /// `max_score`), with a threshold handed down part way (which a
    /// tie-breaker of 0 passes to the terms), and a batch at a time the
    /// documents and scores the walk gives -- with ties of 0 and not, and a
    /// term the segment lacks.
    #[test]
    fn a_term_dismax_answers_what_the_dismax_disjunction_answers() {
        use super::super::disjunction::{Combine, DisjunctionScorer};
        use super::super::{BoxScorer, NO_MORE_DOCS};
        use crate::query::DisjunctionMaxQuery;
        let reader = DirectoryReader::open(&lucene_store::FsDirectory::open(dir())).unwrap();
        let opened = reader.open_segments().unwrap();
        let seg = &opened.as_open_segments()[0];
        let owned = reader.field_norms("body").unwrap();
        let norms: HashMap<String, FieldNorms<'_>> = owned
            .into_iter()
            .next()
            .flatten()
            .map(|n| ("body".to_string(), n))
            .into_iter()
            .collect();
        let ctx = LeafContext {
            fields: seg.fields,
            doc_in: seg.doc_in,
            pos_in: None,
            pay_in: None,
            live_docs: seg.live_docs,
            points: None,
            norms: Some(&norms),
            global: None,
            max_doc: None,
            cache: None,
            reader: None,
            similarity: None,
        };
        let mut checked = 0usize;
        for tie in [0.0f32, 0.3] {
            for terms in [
                &["w0", "w1"][..],
                &["w2", "w5", "w7"],
                &["w1", "nosuchterm", "w3"],
            ] {
                let d = DisjunctionMaxQuery {
                    disjuncts: terms
                        .iter()
                        .map(|t| Clause::Term(TermQuery::new("body", *t)))
                        .collect(),
                    tie_breaker: tie,
                };
                let clause = Clause::DisjunctionMax(Box::new(d.clone()));
                let fast = || {
                    super::super::build::build(&ctx, &clause, 1.0, Mode::TopScores, false)
                        .unwrap()
                        .unwrap()
                };
                let slow = || -> BoxScorer<'_> {
                    let subs: Vec<BoxScorer<'_>> = d
                        .disjuncts
                        .iter()
                        .filter_map(|c| {
                            super::super::build::build(&ctx, c, 1.0, Mode::TopScores, false)
                                .unwrap()
                        })
                        .collect();
                    Box::new(
                        DisjunctionScorer::new(subs, Combine::Max(tie), true)
                            .with_block_propagator()
                            .unwrap(),
                    )
                };
                // A walk: steps and jumps, bounds read on the way, and a
                // threshold from half way.
                let (mut a, mut b) = (fast(), slow());
                assert_eq!(a.cost(), b.cost());
                assert!(!a.two_phase());
                let mut step = 0i32;
                loop {
                    let (da, db) = if step % 3 == 2 {
                        let target = a.doc_id().saturating_add(1 + step % 97);
                        (a.advance(target).unwrap(), b.advance(target).unwrap())
                    } else {
                        (a.next_doc().unwrap(), b.next_doc().unwrap())
                    };
                    assert_eq!(da, db, "{terms:?} tie {tie} step {step}");
                    if da == NO_MORE_DOCS {
                        break;
                    }
                    assert_eq!(a.doc_id(), b.doc_id());
                    assert_eq!(
                        a.score().unwrap().to_bits(),
                        b.score().unwrap().to_bits(),
                        "{terms:?} tie {tie} doc {da}"
                    );
                    assert_eq!(a.doc_id_run_end(), b.doc_id_run_end());
                    if step % 11 == 0 {
                        let target = da.saturating_add(step % 300);
                        assert_eq!(
                            a.advance_shallow(target).unwrap(),
                            b.advance_shallow(target).unwrap()
                        );
                        let up_to = target.saturating_add(500);
                        assert_eq!(
                            a.max_score(up_to).unwrap().to_bits(),
                            b.max_score(up_to).unwrap().to_bits()
                        );
                    }
                    if step == 200 {
                        a.set_min_competitive_score(1.0).unwrap();
                        b.set_min_competitive_score(1.0).unwrap();
                    }
                    step += 1;
                    checked += 1;
                }
                // Batches: what the per-document walk collects, live ones only.
                let (mut a, mut b) = (fast(), slow());
                a.next_doc().unwrap();
                let mut batched = Vec::new();
                let mut buf = crate::bulk_scorer::DocScores::default();
                let mut up_to = 700;
                while a.doc_id() != NO_MORE_DOCS {
                    a.next_docs_and_scores(up_to, seg.live_docs, &mut buf)
                        .unwrap();
                    if buf.docs.is_empty() {
                        up_to = up_to.saturating_add(9_001);
                        continue;
                    }
                    batched.extend(
                        buf.docs
                            .iter()
                            .zip(&buf.scores)
                            .map(|(&d, &s)| (d, s.to_bits())),
                    );
                }
                let mut walked = Vec::new();
                while b.next_doc().unwrap() != NO_MORE_DOCS {
                    let doc = b.doc_id();
                    if seg.live_docs.is_none_or(|l| l.get_doc(doc)) {
                        walked.push((doc, b.score().unwrap().to_bits()));
                    }
                }
                assert_eq!(batched, walked, "{terms:?} tie {tie} batched");
                // Past the end: an empty batch.
                a.next_docs_and_scores(NO_MORE_DOCS, None, &mut buf)
                    .unwrap();
                assert!(buf.docs.is_empty());
            }
        }
        assert!(checked > 1000, "{checked}");
    }

    struct Count(u64);

    impl crate::collector::ScoringCollector for Count {
        fn collect(&mut self, _doc: i32, _score: f32) {
            self.0 += 1;
        }
        fn score_mode(&self) -> crate::collector::ScoreMode {
            crate::collector::ScoreMode::CompleteNoScores
        }
    }

    struct Docs(Vec<i32>);

    impl crate::collector::ScoringCollector for Docs {
        fn collect(&mut self, doc: i32, _score: f32) {
            self.0.push(doc);
        }
        fn score_mode(&self) -> crate::collector::ScoreMode {
            crate::collector::ScoreMode::CompleteNoScores
        }
    }

    /// A count that takes whole windows (`add_hits`).
    struct Popcount(u64);

    impl crate::collector::ScoringCollector for Popcount {
        fn collect(&mut self, _doc: i32, _score: f32) {
            self.0 += 1;
        }
        fn score_mode(&self) -> crate::collector::ScoreMode {
            crate::collector::ScoreMode::CompleteNoScores
        }
        fn add_hits(&mut self, n: u64) -> bool {
            self.0 += n;
            true
        }
        fn collect_range(&mut self, min: i32, max: i32, _score: f32) {
            self.0 += (max - min) as u64;
        }
    }
}

/// `Mode::of` for each collector score mode, and the `Scorer` trait's
/// defaults -- what a leaf with no block maxima, no two-phase check and no
/// runs longer than one document answers.
#[test]
fn modes_follow_the_collector_and_scorer_defaults_are_conservative() {
    use crate::collector::ScoreMode;

    struct With(ScoreMode);
    impl ScoringCollector for With {
        fn collect(&mut self, _doc: i32, _score: f32) {}
        fn score_mode(&self) -> ScoreMode {
            self.0
        }
    }
    assert_eq!(Mode::of(&With(ScoreMode::CompleteNoScores)), Mode::NoScores);
    assert_eq!(Mode::of(&With(ScoreMode::TopDocs)), Mode::NoScores);
    assert_eq!(Mode::of(&With(ScoreMode::Complete)), Mode::Complete);
    assert_eq!(Mode::of(&With(ScoreMode::TopScores)), Mode::TopScores);
    assert_eq!(
        Mode::of(&With(ScoreMode::TopDocsWithScores)),
        Mode::Complete
    );
    assert!(Mode::TopScores.needs_scores() && !Mode::NoScores.needs_scores());

    let mut all = AllDocs::new(4);
    assert!(!all.two_phase());
    assert!(all.matches().unwrap());
    assert_eq!(all.match_cost(), 0.0);
    assert_eq!(all.advance_shallow(0).unwrap(), NO_MORE_DOCS);
    all.set_min_competitive_score(1.0).unwrap();
    assert_eq!(super::exact_advance(&mut all, 2).unwrap(), 2);
    assert_eq!(all.doc_id_run_end(), 4, "match-all runs to maxDoc");
}

#[test]
fn below_stops_a_scorer_at_its_end() {
    let docs = [2, 5, 9, 14, 20];
    let leaf = || {
        Leaf::new(
            docs.iter().map(|&d| (d, 1.0)).collect(),
            docs.to_vec(),
            false,
        )
    };
    let collect = |mut s: super::Below<'_>| {
        let mut out = Vec::new();
        let mut d = s.next_doc().unwrap();
        while d != NO_MORE_DOCS {
            assert_eq!(s.score().unwrap(), 1.0);
            out.push(d);
            d = s.next_doc().unwrap();
        }
        assert_eq!(s.doc_id(), NO_MORE_DOCS);
        // Once past the end it stays there.
        assert_eq!(s.next_doc().unwrap(), NO_MORE_DOCS);
        out
    };
    // Documents below 14 only: 14 itself is past the end.
    assert_eq!(
        collect(super::Below::new(Box::new(Fake::new(leaf())), 14)),
        [2, 5, 9]
    );
    assert_eq!(
        collect(super::Below::new(Box::new(Fake::new(leaf())), 15)),
        [2, 5, 9, 14]
    );
    assert!(collect(super::Below::new(Box::new(Fake::new(leaf())), 0)).is_empty());
    // advance: to a match below the end, then to a target past it.
    let mut s = super::Below::new(Box::new(Fake::new(leaf())), 14);
    assert_eq!(s.advance(6).unwrap(), 9);
    assert_eq!(s.doc_id(), 9);
    assert_eq!(s.advance(14).unwrap(), NO_MORE_DOCS);
    // advance landing past the end.
    let mut s = super::Below::new(Box::new(Fake::new(leaf())), 12);
    assert_eq!(s.advance(10).unwrap(), NO_MORE_DOCS);
    assert_eq!(s.advance(11).unwrap(), NO_MORE_DOCS);
    // The rest delegates.
    let mut s = super::Below::new(Box::new(Fake::new(leaf())), 12);
    assert_eq!(s.cost(), 5);
    assert!(!s.two_phase());
    assert_eq!(s.match_cost(), 0.0);
    assert!(s.doc_id_run_end() <= 12);
    assert_eq!(s.contains(13), None);
    assert_eq!(s.next_doc().unwrap(), 2);
    assert!(s.matches().unwrap());
    assert!(s.advance_shallow(0).unwrap() >= 0);
    assert!(s.max_score(11).unwrap() >= 1.0);
    s.set_min_competitive_score(0.5).unwrap();
}

/// The popcount the cached bit-set walk counts losing hits with: range ends
/// inside and on word boundaries, deleted documents, and the document that
/// reaches the count.
#[test]
fn count_set_bits_counts_live_bits_until_the_need() {
    use super::bulk::count_set_bits;
    use lucene_util::fixed_bit_set::FixedBitSet;
    let mut bits = FixedBitSet::new(200);
    let set: Vec<usize> = (0..200).filter(|d| d % 3 == 0).collect();
    for &d in &set {
        // FBS: `set` holds documents below 200, the set's length.
        bits.set(d);
    }
    let words = bits.words();
    let naive = |from: usize, end: usize, live: Option<&FixedBitSet>| -> Vec<usize> {
        set.iter()
            .copied()
            .filter(|&d| d >= from && d < end && live.is_none_or(|l| l.get(d)))
            .collect()
    };
    let mut live = FixedBitSet::new(200);
    for d in 0..200 {
        if d % 7 != 0 {
            // FBS: `d < 200`, the set's length.
            live.set(d);
        }
    }
    for l in [None, Some(&live)] {
        for (from, end) in [(0, 200), (1, 64), (63, 129), (64, 128), (100, 101), (5, 5)] {
            let all = naive(from, end, l);
            assert_eq!(
                count_set_bits(words, l, from, end, u64::MAX),
                (all.len() as u64, None)
            );
            for need in 1..=all.len() {
                assert_eq!(
                    count_set_bits(words, l, from, end, need as u64),
                    (need as u64, Some(all[need - 1])),
                    "{from}..{end} need {need}"
                );
            }
        }
    }
}

/// A field indexed without frequencies but with norms, against Lucene
/// (`fixtures/src/GenDocsOnlyNorms.java`): a term's top 10 under three
/// total-hits thresholds, through the term path and, boosted, through the
/// scorer tree. Lucene bounds such a term by the impact `(freq 1, norm 1)`, so
/// a full queue whose threshold passes the one-token score ends the scan: the
/// totals show where, and the skip counter that it was a skip, not the end of
/// the postings.
#[test]
fn a_docs_only_field_with_norms_ends_its_scan_as_lucene_does() {
    use crate::directory_reader::DirectoryReader;
    use crate::field_norms::FieldNorms;
    use crate::query::{BooleanQuery, BoostQuery, Clause, TermQuery};
    use std::collections::HashMap;
    let base = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/docs_only_norms_index"
    );
    let manifest: HashMap<String, String> =
        std::fs::read_to_string(format!("{base}/manifest.properties"))
            .expect("run scripts/gen-fixtures.sh --only GenDocsOnlyNorms")
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
    let get = |k: String| manifest.get(&k).unwrap_or_else(|| panic!("{k}")).clone();
    let reader = DirectoryReader::open(&lucene_store::FsDirectory::open(base)).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let owned = reader.field_norms("docs_only").unwrap();
    assert!(
        owned.iter().all(Option::is_some),
        "the field keeps its norms"
    );
    let term_norms: Vec<Option<&FieldNorms<'_>>> = owned.iter().map(Option::as_ref).collect();
    let maps: Vec<HashMap<String, FieldNorms<'_>>> = reader
        .field_norms("docs_only")
        .unwrap()
        .into_iter()
        .map(|n| {
            n.into_iter()
                .map(|n| ("docs_only".to_string(), n))
                .collect()
        })
        .collect();
    let norms: Vec<Option<&HashMap<String, FieldNorms<'_>>>> = maps.iter().map(Some).collect();
    let runs: usize = get("run_count".into()).parse().unwrap();
    assert_eq!(runs, 18);
    let mut ended_early = 0;
    for r in 0..runs {
        let k = |f: &str| get(format!("run.{r}.{f}"));
        let term = k("term");
        let boost = f32::from_bits(k("boost").parse::<i32>().unwrap() as u32);
        let threshold: u64 = match k("threshold").as_str() {
            "max" => u64::MAX,
            n => n.parse().unwrap(),
        };
        let want: Vec<(i32, u32)> = k("hits")
            .split(',')
            .map(|h| {
                let (d, s) = h.split_once(':').unwrap();
                (d.parse().unwrap(), s.parse::<i32>().unwrap() as u32)
            })
            .collect();
        let want_total: u64 = k("total").parse().unwrap();
        let want_gte = k("relation") == "gte";
        let q = TermQuery::new("docs_only", term.as_bytes().to_vec());
        crate::test_only_maxscore_block_skip_counter::reset();
        let (hits, total) = if boost == 1.0 {
            crate::multi_segment::search_term_query_multi_segment_counting(
                &segments,
                &q,
                &term_norms,
                10,
                threshold,
            )
            .unwrap()
        } else {
            let mut b = BooleanQuery::new();
            b.must.push(Clause::Boost(Box::new(BoostQuery::new(
                Clause::Term(q),
                boost,
            ))));
            crate::multi_segment::search_boolean_query_multi_segment_maxscore_counting(
                &segments, &b, &norms, 10, threshold,
            )
            .unwrap()
        };
        let got: Vec<(i32, u32)> = hits.iter().map(|h| (h.doc_id, h.score.to_bits())).collect();
        assert_eq!(
            got, want,
            "run {r}: docs_only:{term}^{boost} threshold {threshold}"
        );
        assert_eq!(
            (
                total.value,
                total.relation == crate::collector::TotalHitsRelation::GreaterThanOrEqualTo
            ),
            (want_total, want_gte),
            "run {r}: docs_only:{term}^{boost} threshold {threshold}"
        );
        if want_gte && crate::test_only_maxscore_block_skip_counter::count() > 0 {
            ended_early += 1;
        }
    }
    // `kw:a` and `kw:b` at both finite thresholds, boosted or not.
    assert_eq!(ended_early, 8, "the scans a full queue ends");
}

/// Pruning under a similarity other than BM25 is sound: on an index whose
/// terms span many full postings blocks (so `MaxScoreCache`'s per-level
/// bounds, not just the global one, decide what is skipped), the top 10 a
/// pruned search keeps are the first 10 of an unpruned one -- a queue too
/// large to fill never publishes a threshold -- and blocks really are skipped.
#[test]
fn similarity_bounds_prune_soundly() {
    use crate::directory_reader::DirectoryReader;
    use crate::multi_segment::search_boolean_query_multi_segment_with_similarity as search;
    use crate::query::{BooleanQuery, Clause, PhraseQuery, TermQuery};
    use crate::similarities::*;
    use std::sync::Arc;
    let base = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/mixed_boolean_scoring_index"
    );
    let reader = DirectoryReader::open(&lucene_store::FsDirectory::open(base)).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let owned = reader.field_norms_by_field(&["body".to_string()]).unwrap();
    let norms: Vec<_> = owned.iter().map(Some).collect();
    let t = |w: &str| Clause::Term(TermQuery::new("body", w));
    let queries = [
        BooleanQuery::new().with_must([t("w0")]),
        BooleanQuery::new().with_must([t("w3")]),
        BooleanQuery::new().with_should([t("w0"), t("w1"), t("w2")]),
        BooleanQuery::new()
            .with_must([t("w0")])
            .with_should([t("w3")]),
        BooleanQuery::new().with_must([t("w1"), t("w2")]),
        BooleanQuery::new().with_must([Clause::Phrase(PhraseQuery::new("body", ["w0", "w1"]))]),
        BooleanQuery::new().with_should([
            Clause::Phrase(PhraseQuery::new("body", ["w1", "w0"]).with_slop(2)),
            t("w4"),
        ]),
    ];
    let sims: [Arc<dyn Similarity>; 4] = [
        Arc::new(ClassicSimilarity::default()),
        Arc::new(
            DfrSimilarity::new(BasicModel::G, AfterEffect::L, Normalization::H1_DEFAULT).unwrap(),
        ),
        Arc::new(LmDirichletSimilarity::default()),
        Arc::new(Bm25Similarity::new(2.0, 0.3, true).unwrap()),
    ];
    crate::test_only_maxscore_block_skip_counter::reset();
    for sim in &sims {
        for q in &queries {
            let pruned = search(&segments, q, &norms, 10, sim.as_ref()).unwrap();
            let all = search(&segments, q, &norms, 30_000, sim.as_ref()).unwrap();
            assert_eq!(pruned.len(), 10, "{sim:?} {q:?}");
            assert_eq!(pruned, all[..10], "{sim:?} {q:?}");
        }
    }
    assert!(
        crate::test_only_maxscore_block_skip_counter::count() > 0,
        "the bounds skipped nothing: the test proves nothing about them"
    );
}

impl super::disjunction::Clause for Fake {
    type Scorer = Self;
    fn scorer(&mut self) -> &mut Self {
        self
    }
}

/// `DisjunctionScoreBlockBoundaryPropagator`: clauses ordered by their
/// global maximum, block bounds from the lead clause up, the stronger
/// clauses' next documents ending a block early, and the lead moving past
/// every clause the minimum competitive score has outgrown.
#[test]
fn block_boundary_propagator_follows_the_lead_clause() {
    use super::disjunction::BlockBoundaryPropagator;
    let leaf = |hits: &[(i32, f32)]| {
        Fake::new(Leaf::new(
            hits.to_vec(),
            hits.iter().map(|h| h.0).collect(),
            false,
        ))
    };
    // Given strongest first; the propagator orders them weakest first.
    let mut subs = vec![
        leaf(&[(30, 3.0)]),
        leaf(&[(2, 2.0), (50, 2.0)]),
        leaf(&[(0, 1.0), (20, 1.0), (40, 1.0)]),
    ];
    let mut p = BlockBoundaryPropagator::new(&mut subs).unwrap();
    assert_eq!(p.advance_shallow(&mut subs, 0).unwrap(), BLOCK - 1);
    subs[0].next_doc().unwrap();
    subs[1].next_doc().unwrap();
    // The strongest clause is on 30: the block ends before it.
    assert_eq!(p.advance_shallow(&mut subs, 24).unwrap(), 29);
    assert_eq!(p.advance_shallow(&mut subs, 10).unwrap(), 15);

    // Above the weakest clause's maximum: the middle one leads, the weakest
    // is only propagated to.
    p.set_min_competitive_score(1.5);
    subs[2].shallow = 0;
    assert_eq!(p.advance_shallow(&mut subs, 24).unwrap(), 29);
    assert_eq!(subs[2].shallow, 24);
    subs[1].next_doc().unwrap();
    // The lead advances shallowly to its own document when that is beyond.
    assert_eq!(p.advance_shallow(&mut subs, 24).unwrap(), 29);
    assert_eq!(subs[1].shallow, 50);

    // Above both: the strongest leads alone, and never past the last clause.
    p.set_min_competitive_score(2.5);
    p.set_min_competitive_score(10.0);
    assert_eq!(p.advance_shallow(&mut subs, 24).unwrap(), 31);
    assert_eq!(subs[0].shallow, 30);
}

/// `IndexOrDocValuesQuery` in the tree: run alone it takes the points side
/// (`bulkScorer`), behind a selective term the doc-values side
/// (`get(leadCost)` with the term's cost), and either way it matches what
/// each side matches alone.
#[test]
fn index_or_doc_values_picks_its_side_by_the_lead_cost() {
    use super::extended::IODV_PLANS;
    use crate::directory_reader::DirectoryReader;
    use crate::doc_value_query::IndexOrDocValuesPlan;
    use crate::extended_query::{
        IndexOrDocValuesQuery, NumericDocValuesRangeQuery, PointRangeQuery,
    };
    use crate::index_searcher::IndexSearcher;
    use crate::query::{BooleanQuery, Clause, TermQuery};
    let dir = lucene_store::FsDirectory::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/extended_queries_index"
    ));
    let reader = DirectoryReader::open(&dir).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let segments = opened.as_open_segments();
    let norms = vec![None; segments.len()];
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let points = || Clause::from(PointRangeQuery::long_range("num", &[-1000], &[1000]).unwrap());
    let dv = || Clause::from(NumericDocValuesRangeQuery::new("num", -1000, 1000));
    let iodv = || Clause::from(IndexOrDocValuesQuery::new(points(), dv()));
    let iodv_native = || {
        Clause::from(IndexOrDocValuesQuery::new(
            Clause::PointsRange(crate::query::PointsRangeQuery::new("num", -1000, 1000)),
            dv(),
        ))
    };
    let hits = |filter: Clause, lead: bool| {
        let mut q = BooleanQuery::new();
        if lead {
            // Five documents' ids: a lead cost of 5.
            let mut ids = BooleanQuery::new();
            for id in ["1", "2", "3", "4", "5"] {
                ids.should
                    .push(Clause::Term(TermQuery::new("id", id.as_bytes().to_vec())));
            }
            q.must.push(Clause::Boolean(Box::new(ids)));
        }
        q.filter.push(filter);
        IODV_PLANS.with(|p| p.borrow_mut().clear());
        let top = searcher.search(&q, 1000).unwrap();
        let plans = IODV_PLANS.with(|p| p.borrow().clone());
        let docs: Vec<(i32, u32)> = top
            .score_docs
            .iter()
            .map(|h| (h.doc, h.score.to_bits()))
            .collect();
        (docs, plans)
    };
    for lead in [false, true] {
        let (by_points, none) = hits(points(), lead);
        assert!(none.is_empty());
        let (by_dv, _) = hits(dv(), lead);
        let want = if lead {
            IndexOrDocValuesPlan::DocValues
        } else {
            IndexOrDocValuesPlan::Index
        };
        // The index side as `PointRangeQuery`, and as the native long range
        // the plugin sends for one (`NODE_POINT_RANGE_OR_DV`), whose cost is
        // the same estimate.
        for either in [iodv(), iodv_native()] {
            let (either, plans) = hits(either, lead);
            assert!(!either.is_empty());
            assert_eq!(either, by_points);
            assert_eq!(either, by_dv);
            assert!(!plans.is_empty());
            assert!(plans.iter().all(|&p| p == want), "lead {lead}: {plans:?}");
        }
    }
    // Counted as its index side counts (`Weight.count`), alone or not.
    for q in [iodv(), iodv_native()] {
        let lone = |c: Clause| BooleanQuery {
            filter: vec![c],
            ..BooleanQuery::default()
        };
        assert_eq!(
            searcher.count(&lone(q)).unwrap(),
            searcher.count(&lone(points())).unwrap()
        );
    }
    // An empty native range has no index side, so no scorer.
    let empty = Clause::from(IndexOrDocValuesQuery::new(
        Clause::PointsRange(crate::query::PointsRangeQuery::new("num", 5, 4)),
        NumericDocValuesRangeQuery::new("num", 5, 4),
    ));
    assert!(hits(empty, true).0.is_empty());
    // A segment without the field's doc values (or points): no scorer, as
    // Java's `null` supplier.
    let no_dv = Clause::from(IndexOrDocValuesQuery::new(
        points(),
        NumericDocValuesRangeQuery::new("nope", 0, 100),
    ));
    assert!(hits(no_dv, true).0.is_empty());
    let no_points = Clause::from(IndexOrDocValuesQuery::new(
        PointRangeQuery::long_range("nope", &[0], &[100]).unwrap(),
        dv(),
    ));
    assert!(hits(no_points, true).0.is_empty());
    assert!(!hits(no_points_optional(), false).0.is_empty());

    fn no_points_optional() -> Clause {
        let mut q = BooleanQuery::new();
        q.should.push(Clause::from(IndexOrDocValuesQuery::new(
            PointRangeQuery::long_range("nope", &[0], &[100]).unwrap(),
            NumericDocValuesRangeQuery::new("num", 0, 100),
        )));
        q.should
            .push(Clause::Term(TermQuery::new("body", b"t7".to_vec())));
        Clause::Boolean(Box::new(q))
    }
}

#[test]
fn constant_and_zero_wrappers_preserve_cached_membership_until_pruned() {
    use super::cache::{CachedScorer, CachedSet};
    use super::leaf::ZeroScorer;
    use lucene_util::fixed_bit_set::FixedBitSet;
    use std::sync::Arc;

    let mut bits = FixedBitSet::new(8);
    for doc in [1, 2, 5] {
        assert!(doc < bits.len());
        bits.set(doc);
    }
    let set = Arc::new(CachedSet::Bits {
        bits,
        cardinality: 3,
    });
    for top_scores in [false, true] {
        let cached = CachedScorer::constant(Arc::clone(&set), 9.0, false);
        let mut scorer = ConstantScorer::new(Box::new(cached), 2.0, top_scores);
        let (forwarded, score) = scorer.constant_bits().unwrap();
        assert!(Arc::ptr_eq(&forwarded, &set));
        assert_eq!(score, 2.0, "outer constant replaces the cached score");
        for (doc, present) in [(-1, false), (0, false), (1, true), (5, true), (8, false)] {
            assert_eq!(scorer.contains(doc), Some(present));
        }
        assert_eq!(scorer.next_doc().unwrap(), 1);
        assert_eq!(scorer.doc_id_run_end(), 3);
        scorer.set_min_competitive_score(2.0).unwrap();
        assert!(scorer.constant_bits().is_some(), "ties remain competitive");
        assert_eq!(scorer.contains(2), Some(true));
        scorer.set_min_competitive_score(2.0_f32.next_up()).unwrap();
        assert_eq!(
            scorer.doc_id(),
            1,
            "publishing a bound does not move the cursor"
        );
        if top_scores {
            assert!(scorer.constant_bits().is_none());
            assert_eq!(scorer.contains(2), None);
            assert_eq!(scorer.constant_score(), None);
            assert!(!scorer.batch_matches());
            assert_eq!(scorer.doc_id_run_end(), 2);
            assert_eq!(scorer.advance(2).unwrap(), NO_MORE_DOCS);
            assert_eq!(scorer.doc_id_run_end(), NO_MORE_DOCS);
        } else {
            assert!(scorer.constant_bits().is_some());
            assert_eq!(scorer.contains(2), Some(true));
            assert_eq!(scorer.constant_score(), Some(2.0));
            assert_eq!(scorer.advance(2).unwrap(), 2);
        }
    }

    let mut zero = ZeroScorer(Box::new(CachedScorer::new(set)));
    assert_eq!(zero.contains(1), Some(true));
    assert_eq!(zero.contains(3), Some(false));
    assert_eq!(zero.contains(-1), Some(false));
    assert_eq!(zero.contains(8), Some(false));
    assert_eq!(zero.next_doc().unwrap(), 1);
    assert_eq!(zero.score().unwrap(), 0.0);
    assert_eq!(
        zero.contains(5),
        Some(true),
        "membership does not move the cursor"
    );
    assert_eq!(zero.doc_id(), 1);
    let unknown = ZeroScorer(Box::new(DocList::new(vec![1, 5], vec![])));
    assert_eq!(unknown.contains(1), None, "unknown membership is preserved");
}

#[test]
fn constant_wrapper_batch_confirmation_tracks_the_inner_approximation() {
    use super::cache::CachedSet;
    use std::sync::Arc;

    struct EvenDocuments(AllDocs, Arc<CachedSet>);
    impl Scorer for EvenDocuments {
        fn doc_id(&self) -> i32 {
            self.0.doc_id()
        }
        fn next_doc(&mut self) -> Result<i32> {
            self.0.next_doc()
        }
        fn advance(&mut self, target: i32) -> Result<i32> {
            self.0.advance(target)
        }
        fn cost(&self) -> i64 {
            self.0.cost()
        }
        fn two_phase(&self) -> bool {
            true
        }
        fn matches(&mut self) -> Result<bool> {
            Ok(self.doc_id() % 2 == 0)
        }
        fn batch_matches(&self) -> bool {
            true
        }
        fn score(&mut self) -> Result<f32> {
            Ok(19.0)
        }
        fn max_score(&mut self, _: i32) -> Result<f32> {
            Ok(19.0)
        }
        fn constant_bits(&self) -> Option<(Arc<CachedSet>, f32)> {
            Some((Arc::clone(&self.1), 19.0))
        }
    }

    // A dense approximation with selective confirmation is the batch contract
    // used by function ranges; the trait default confirms each requested doc.
    let mut bits = lucene_util::fixed_bit_set::FixedBitSet::new(8);
    for doc in 0..bits.len() {
        bits.set(doc);
    }
    let approximation = Arc::new(CachedSet::Bits {
        bits,
        cardinality: 8,
    });
    let inner = EvenDocuments(AllDocs::new(8), approximation);
    assert!(inner.constant_bits().is_some());
    let mut scorer = ConstantScorer::new(Box::new(inner), 6.0, true);
    assert!(scorer.two_phase());
    assert!(scorer.batch_matches());
    assert!(
        scorer.constant_bits().is_none(),
        "two-phase confirmation cannot be skipped"
    );
    let mut keep = [false, true, true, false];
    scorer.matches_batch(&[0, 1, 3, 4], &mut keep).unwrap();
    assert_eq!(keep, [true, false, false, true]);
    assert_eq!(scorer.doc_id(), 4);
    assert!(scorer.matches().unwrap());
    assert_eq!(scorer.score().unwrap(), 6.0);
    assert_eq!(scorer.next_doc().unwrap(), 5);
    assert!(!scorer.matches().unwrap());
    scorer.matches_batch(&[], &mut []).unwrap();
    assert_eq!(
        scorer.doc_id(),
        5,
        "an empty batch leaves both cursors unchanged"
    );
    let mut keep = [false, true];
    scorer.matches_batch(&[6, 7], &mut keep).unwrap();
    assert_eq!(keep, [true, false]);
    assert_eq!(
        scorer.doc_id(),
        7,
        "the cursor ends on the last approximation, even a nonmatch"
    );
    scorer.set_min_competitive_score(6.0).unwrap();
    assert!(scorer.batch_matches());
    scorer.set_min_competitive_score(6.0_f32.next_up()).unwrap();
    assert!(
        !scorer.batch_matches(),
        "an emptied scorer must not advertise batch confirmation"
    );
    assert_eq!(scorer.doc_id(), 7);
    assert_eq!(scorer.next_doc().unwrap(), NO_MORE_DOCS);
}

#[test]
fn a_dense_two_phase_scorer_is_confirmed_in_batches_with_the_loops_hits() {
    /// Every document the segment has; the ones divisible by 7 confirm.
    struct Sevens(AllDocs, bool);
    impl Scorer for Sevens {
        fn doc_id(&self) -> i32 {
            self.0.doc_id()
        }
        fn next_doc(&mut self) -> Result<i32> {
            self.0.next_doc()
        }
        fn advance(&mut self, target: i32) -> Result<i32> {
            self.0.advance(target)
        }
        fn cost(&self) -> i64 {
            self.0.cost()
        }
        fn two_phase(&self) -> bool {
            true
        }
        fn matches(&mut self) -> Result<bool> {
            Ok(self.doc_id() % 7 == 0)
        }
        fn batch_matches(&self) -> bool {
            self.1
        }
        fn matches_batch(&mut self, docs: &[i32], keep: &mut [bool]) -> Result<()> {
            for (&d, k) in docs.iter().zip(keep.iter_mut()) {
                *k = d % 7 == 0;
            }
            if let Some(&last) = docs.last() {
                self.advance(last)?;
            }
            Ok(())
        }
        fn score(&mut self) -> Result<f32> {
            Ok(0.0)
        }
        fn max_score(&mut self, _: i32) -> Result<f32> {
            Ok(0.0)
        }
    }

    let max_doc = 1000;
    let mut live = lucene_util::fixed_bit_set::FixedBitSet::new(max_doc as usize);
    for d in 0..max_doc as usize {
        if d % 5 != 0 {
            // FBS: `d < max_doc == live.len()`.
            live.set(d);
        }
    }
    for live_docs in [None, Some(&live)] {
        let run = |batched: bool| {
            let mut all = All(Vec::new());
            let s = Sevens(AllDocs::new(max_doc), batched);
            score_segment(
                &mut Bulk::scorer(Box::new(s)),
                Mode::NoScores,
                live_docs,
                &mut all,
                None,
            )
            .unwrap();
            all.0
        };
        let hits = run(true);
        assert_eq!(hits, run(false));
        assert!(hits.len() > 100);
        assert!(hits.iter().all(|(d, _)| d % 7 == 0));
    }
}

#[test]
fn a_scorer_confirms_a_batch_one_document_at_a_time_by_default() {
    let mut s = AllDocs::new(10);
    assert!(!s.batch_matches() && !s.prefers_batches() && !s.constant_scores());
    let mut keep = [false; 3];
    s.matches_batch(&[2, 5, 9], &mut keep).unwrap();
    assert_eq!(keep, [true; 3]);
    assert_eq!(s.doc_id(), 9);
}

/// A block join scoring its children (unbounded maximum) as the one `MUST`
/// beside one optional term takes `Bulk::ReqScorerOpt` in `TOP_SCORES`, and
/// returns Lucene's hits and score bits (`GenBlockJoin`'s
/// recorded searches); with `ScoreMode::None` the join's maximum is its
/// child's, a threshold can skip on it, and top hits keep the generic
/// `ReqOptSumScorer`.
#[test]
fn a_scoring_block_join_beside_an_optional_term_scores_like_lucene() {
    use crate::directory_reader::DirectoryReader;
    use crate::field_norms::FieldNorms;
    use crate::index_searcher::{IndexSearcher, SegmentNorms};
    use crate::join::{QueryBitSetProducer, ScoreMode, ToParentBlockJoinQuery};
    use crate::query::{BooleanQuery, Clause, TermQuery};
    use std::collections::HashMap;
    use std::sync::Arc;
    let data =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/data/block_join");
    let text = std::fs::read_to_string(data.join("searches.tsv")).unwrap();
    let reader =
        DirectoryReader::open(&lucene_store::FsDirectory::open(data.join("index"))).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let owned = reader.field_norms_by_field(&["body".to_string()]).unwrap();
    let norms: Vec<SegmentNorms<'_, '_>> = owned
        .iter()
        .map(|m: &HashMap<String, FieldNorms<'_>>| Some(m))
        .collect();
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let term = |f: &str, v: &str| Clause::Term(TermQuery::new(f, v.as_bytes().to_vec()));
    let query = |mode: ScoreMode, word: &str| {
        let parents = Arc::new(QueryBitSetProducer::new(BooleanQuery {
            must: vec![term("type", "parent")],
            ..Default::default()
        }));
        let children = BooleanQuery {
            filter: vec![term("type", "child")],
            ..Default::default()
        };
        let inner = BooleanQuery {
            must: vec![ToParentBlockJoinQuery::new(children, parents, mode).into()],
            should: vec![term("body", word)],
            ..Default::default()
        };
        BooleanQuery {
            must: vec![Clause::Boolean(Box::new(inner))],
            ..Default::default()
        }
    };
    let hits = |q: &BooleanQuery, n: usize| -> Vec<(i32, u32)> {
        searcher
            .search(q, n)
            .unwrap()
            .score_docs
            .iter()
            .map(|h| (h.doc, h.score.to_bits()))
            .collect()
    };
    for (mode, name, word) in [
        (ScoreMode::Max, "Max", "green"),
        (ScoreMode::Total, "Total", "rare"),
    ] {
        for (kind, n) in [("all", 100_000), ("top", 10)] {
            let spec = format!(
                "bool(must:tp({name},P0,bool(filter:t(type,child))),should:t(body,{word}))"
            );
            let want: Vec<(i32, u32)> = text
                .lines()
                .find_map(|l| l.strip_prefix(&format!("{kind}\t{spec}\t")))
                .unwrap_or_else(|| panic!("no fixture line for {kind} {spec}"))
                .split(' ')
                .filter(|s| *s != "-")
                .map(|h| {
                    let (d, b) = h.split_once(':').unwrap();
                    (d.parse().unwrap(), u32::from_str_radix(b, 16).unwrap())
                })
                .collect();
            super::bulk::test_only_req_scorer_opt::take();
            assert_eq!(hits(&query(mode, word), n), want, "{kind} {spec}");
            assert!(
                super::bulk::test_only_req_scorer_opt::take() > 0,
                "{kind} {spec}: the path ran"
            );
        }
    }
    // No unbounded maximum: top hits (any `n`) through `ReqOptSumScorer`.
    let q = query(ScoreMode::None, "green");
    super::bulk::test_only_req_scorer_opt::take();
    let top = hits(&q, 10);
    let all = hits(&q, 100_000);
    assert_eq!(super::bulk::test_only_req_scorer_opt::take(), 0);
    assert_eq!(top[..], all[..top.len()]);
}

/// Lucene 10.6's `TestDenseConjunctionBulkScorer.testTwoPhaseDefaultRunEndIsPartitionInvariant`
/// (branch_10_6, d1e035949f): a two-phase clause's current document is only
/// a candidate until `matches()`, so no window may collect it as part of a
/// run; scored in one pass or as adjacent width-1 windows, it collects the
/// same documents.
#[test]
fn a_two_phase_clause_is_partition_invariant() {
    struct Docs(Vec<i32>);
    impl ScoringCollector for Docs {
        fn collect(&mut self, doc: i32, _score: f32) {
            self.0.push(doc);
        }
        fn collect_range(&mut self, min: i32, max: i32, _score: f32) {
            self.0.extend(min..max);
        }
    }
    let max_doc = 5_000;
    let hits: Vec<(i32, f32)> = (0..max_doc)
        .filter(|d| d % 3 != 0)
        .map(|d| (d, 1.0))
        .collect();
    let expected: Vec<i32> = hits.iter().map(|h| h.0).collect();
    let leaf = Leaf {
        hits,
        approx: (0..max_doc).collect(),
        two_phase: true,
        block_max: Vec::new(),
    };
    for mode in [Mode::NoScores, Mode::Complete] {
        let mut whole = Bulk::scorer(Box::new(Fake::new(leaf.clone())));
        let mut single = Docs(Vec::new());
        whole
            .score(mode, None, &mut single, 0, NO_MORE_DOCS)
            .unwrap();
        assert_eq!(single.0, expected);
        let mut windows = Bulk::scorer(Box::new(Fake::new(leaf.clone())));
        let mut per_doc = Docs(Vec::new());
        for doc in 0..max_doc {
            windows
                .score(mode, None, &mut per_doc, doc, doc + 1)
                .unwrap();
        }
        assert_eq!(per_doc.0, expected);
    }
}

/// Lucene 10.6's `TestBlockMaxConjunctionBulkScorer.testDoesNotIterateWindowsBeyondMaxDoc`
/// (branch_10_6, #16855): when the windows at the end of a segment are not
/// competitive the lead is not advanced, and scoring must still stop at
/// `maxDoc` rather than iterating windows up to the `max` it was given
/// (`NO_MORE_DOCS` for a whole segment). The clauses here report a block
/// boundary past every target, never `NO_MORE_DOCS`, as a disjunction lead
/// can.
#[test]
fn a_block_max_conjunction_stops_at_max_doc() {
    use crate::bulk_scorer::ConjunctionBulk;
    use crate::collector::ScoreMode;
    use std::cell::Cell;
    use std::rc::Rc;

    struct Counting {
        inner: DocList,
        shallow_calls: Rc<Cell<u64>>,
    }
    impl Scorer for Counting {
        fn doc_id(&self) -> i32 {
            self.inner.doc_id()
        }
        fn next_doc(&mut self) -> Result<i32> {
            self.inner.next_doc()
        }
        fn advance(&mut self, target: i32) -> Result<i32> {
            self.inner.advance(target)
        }
        fn cost(&self) -> i64 {
            self.inner.cost()
        }
        fn score(&mut self) -> Result<f32> {
            Ok(1.0)
        }
        fn advance_shallow(&mut self, _target: i32) -> Result<i32> {
            self.shallow_calls.set(self.shallow_calls.get() + 1);
            Ok(NO_MORE_DOCS - 1)
        }
        fn max_score(&mut self, _up_to: i32) -> Result<f32> {
            Ok(1.0)
        }
    }
    /// A full top-k: nothing scores above its threshold.
    struct Full;
    impl ScoringCollector for Full {
        fn collect(&mut self, doc: i32, _score: f32) {
            panic!("doc {doc} is not competitive");
        }
        fn min_competitive_score(&self) -> Option<f32> {
            Some(10.0)
        }
        fn score_mode(&self) -> ScoreMode {
            ScoreMode::TopScores
        }
    }
    let max_doc = 70_000;
    let calls = Rc::new(Cell::new(0u64));
    let docs: Vec<i32> = (0..max_doc).step_by(3).collect();
    let mut legs: Vec<BoxScorer<'static>> = (0..2)
        .map(|_| {
            Box::new(Counting {
                inner: DocList::new(docs.clone(), vec![1.0; docs.len()]),
                shallow_calls: Rc::clone(&calls),
            }) as BoxScorer<'static>
        })
        .collect();
    let mut state = ConjunctionBulk::new(legs.len(), max_doc);
    let next = state
        .score(&mut legs, None, &mut Full, 0, NO_MORE_DOCS)
        .unwrap();
    assert_eq!(next, NO_MORE_DOCS);
    // Every window calls `advanceShallow` on each clause: a couple of 64K
    // windows, nowhere near the ~32K it takes to reach `Integer.MAX_VALUE`.
    assert!(calls.get() < 100, "{} advanceShallow calls", calls.get());
}

/// `ReqExclBulkScorer` over a written segment with deletions: a two-phase
/// excluded clause whose skip blocks are `YES` runs (Lucene 10.6, #16307:
/// the run skipped at once) and a dense and a sparse excluded disjunction,
/// each counted through the scorer and searched for the top ten -- the
/// matches a brute-force pass over the same documents finds.
#[test]
fn must_not_bulk_scoring_matches_brute_force() {
    use crate::collector::ScoreMode;
    use crate::directory_reader::DirectoryReader;
    use crate::extended_query::NumericDocValuesRangeQuery;
    use crate::index_searcher::IndexSearcher;
    use crate::query::{BooleanQuery, Clause, TermQuery};
    use lucene_index::buffered_updates::Term;
    use lucene_index::document::{Document, NumericDocValuesField, Store, StringField};
    use lucene_index::index_writer::IndexWriter;
    use lucene_index::segment_info::LuceneVersion;

    const DOCS: usize = 40_000;
    let tmp = lucene_util::test_support::TempDir::new("must-not-bulk");
    let dir = lucene_store::FsDirectory::open(tmp.path());
    let version = LuceneVersion {
        major: 10,
        minor: 5,
        bugfix: 0,
    };
    let eligible = |i: usize| !i.is_multiple_of(17);
    let banned = |i: usize| i % 23 != 1 && !(8192..16384).contains(&i);
    let deleted = |i: usize| i % 97 == 3 || (5_000..5_300).contains(&i);
    {
        let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", version).unwrap();
        for i in 0..DOCS {
            let mut d = Document::new();
            d.add(StringField::new("id", i.to_string(), Store::No));
            d.add(StringField::new("body", "all", Store::No));
            if eligible(i) {
                d.add(StringField::new("tags", "eligible", Store::No));
            }
            if banned(i) {
                d.add(StringField::new("tags", "banned", Store::No));
            }
            d.add(NumericDocValuesField::indexed_field("ts", (i / 100) as i64));
            let field = if i % 128 != 0 { "dense" } else { "sparse" };
            d.add(StringField::new(field, format!("t{}", i % 7), Store::No));
            w.add_fields_document(&d).unwrap();
        }
        let terms: Vec<Term> = (0..DOCS)
            .filter(|&i| deleted(i))
            .map(|i| Term::new("id", i.to_string()))
            .collect();
        w.delete_documents_by_term(&terms).unwrap();
        w.commit().unwrap();
    }
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segs = opened.as_open_segments();
    assert_eq!(segs.len(), 1);
    assert!(segs[0].live_docs.is_some());
    let owned = reader.field_norms_by_field(&["body".to_string()]).unwrap();
    let norms: Vec<_> = owned.iter().map(Some).collect();
    let searcher = IndexSearcher::new(&segs, &norms).unwrap();

    // A repeated near-universal prohibition can reuse the core mask.
    // Reverse the two clauses so the prohibition has high document frequency.
    // The cold and warm searches must agree across deletions and the gap.
    let mut dense = BooleanQuery::new();
    dense
        .must
        .push(Clause::Term(TermQuery::new("tags", "banned")));
    dense
        .must_not
        .push(Clause::Term(TermQuery::new("tags", "eligible")));
    let expected: Vec<_> = (0..DOCS)
        .filter(|&i| banned(i) && !eligible(i) && !deleted(i))
        .map(|i| i as i32)
        .collect();
    let cache = reader.segment_readers()[0].query_cache();
    for pass in 0..7 {
        let all = searcher.search(&dense, DOCS).unwrap();
        assert_eq!(all.total_hits.value, expected.len() as u64);
        assert!(all
            .score_docs
            .iter()
            .map(|h| h.doc)
            .eq(expected.iter().copied()));
        if pass == 0 {
            assert_eq!(cache.stats().0, 0);
        }
    }
    assert_eq!(cache.stats().0, 1);

    // A single dense exclusion with a gap, a deleted tail and windows
    // whose ends split postings blocks. A filter scores zero and must
    // keep counting even after the collector publishes a threshold.
    let want: Vec<_> = (0..DOCS)
        .filter(|&i| eligible(i) && !banned(i) && !deleted(i))
        .map(|i| i as i32)
        .collect();
    for filter in [false, true] {
        let mut query = BooleanQuery::new();
        let required = Clause::Term(TermQuery::new("tags", "eligible"));
        if filter {
            query.filter.push(required);
        } else {
            query.must.push(required);
        }
        query
            .must_not
            .push(Clause::Term(TermQuery::new("tags", "banned")));
        let cut = crate::terminate::terminate_after(&segs, &query, 10).unwrap();
        assert!(cut.terminated);
        assert_eq!(cut.last, Some((0, want[9])));
        if filter {
            // A threshold above zero cannot prune a FILTER. A cancellation
            // still ends the search at the next request checkpoint.
            struct CancelOnFirst(Tripping);
            impl ScoringCollector for CancelOnFirst {
                fn collect(&mut self, _doc: i32, score: f32) {
                    assert_eq!(score, 0.0);
                    self.0.add(1);
                }
                fn score_mode(&self) -> ScoreMode {
                    ScoreMode::TopScores
                }
                fn min_competitive_score(&self) -> Option<f32> {
                    (self.0.seen > 0).then_some(1.0)
                }
            }
            let scope = lucene_util::memory::Scope::new("cancel filter", 0, None);
            scope.set_check_docs(4099);
            let _scope = lucene_util::memory::enter(scope.clone());
            let mut collector = CancelOnFirst(Tripping {
                seen: 0,
                trip: 1,
                scope,
            });
            let error = searcher
                .search_collector(&query, &mut collector)
                .unwrap_err();
            assert!(
                matches!(error, crate::Error::Memory(e) if e.reason == lucene_util::memory::Reason::Cancelled)
            );
            assert_eq!(
                collector.0.seen as usize,
                want.partition_point(|&d| d < 4099)
            );
        }
        for stride in [0, 63, 4099] {
            let scope = lucene_util::memory::Scope::new("exclusions", 0, None);
            scope.set_check_docs(stride);
            let _scope = (stride != 0).then(|| lucene_util::memory::enter(scope));
            let all = searcher.search(&query, DOCS).unwrap();
            assert_eq!(all.total_hits.value, want.len() as u64);
            assert!(all
                .score_docs
                .iter()
                .map(|h| h.doc)
                .eq(want.iter().copied()));
            let top = searcher.search(&query, 10).unwrap();
            assert!(top
                .score_docs
                .iter()
                .map(|h| h.doc)
                .eq(want[..10].iter().copied()));
            if filter {
                assert_eq!(top.total_hits.value, want.len() as u64);
                assert!(all.score_docs.iter().all(|h| h.score == 0.0));
            }
        }
    }
    let terms = |field: &str| {
        let mut q = BooleanQuery::new();
        for t in 0..7 {
            q.should
                .push(Clause::Term(TermQuery::new(field, format!("t{t}"))));
        }
        Clause::Boolean(Box::new(q))
    };
    type Excluded = Box<dyn Fn(usize) -> bool>;
    let cases: Vec<(&str, Clause, Excluded)> = vec![
        (
            "dv",
            Clause::from(NumericDocValuesRangeQuery::new("ts", 10, 300)),
            Box::new(|i| (10..=300).contains(&(i / 100))),
        ),
        // An exclusion on either side of a long gap exercises both mask
        // reuse and windows that only need the segment's live documents.
        (
            "isolated",
            Clause::Boolean(Box::new(BooleanQuery {
                should: ["0", "4096", "32768", "39999"]
                    .map(|id| Clause::Term(TermQuery::new("id", id)))
                    .into(),
                ..BooleanQuery::default()
            })),
            Box::new(|i| matches!(i, 0 | 4096 | 32768 | 39999)),
        ),
        ("dense", terms("dense"), Box::new(|i| i % 128 != 0)),
        ("sparse", terms("sparse"), Box::new(|i| i % 128 == 0)),
    ];
    struct Count(u64);
    impl ScoringCollector for Count {
        fn collect(&mut self, _doc: i32, _score: f32) {
            self.0 += 1;
        }
        fn score_mode(&self) -> ScoreMode {
            ScoreMode::CompleteNoScores
        }
        fn add_hits(&mut self, n: u64) -> bool {
            self.0 += n;
            true
        }
    }
    for (name, excl, excluded) in cases {
        let mut q = BooleanQuery::new();
        q.must.push(Clause::Term(TermQuery::new("body", "all")));
        q.must_not.push(excl);
        let want: Vec<i32> = (0..DOCS)
            .filter(|&i| !deleted(i) && !excluded(i))
            .map(|i| i as i32)
            .collect();
        let mut c = Count(0);
        searcher.search_collector(&q, &mut c).unwrap();
        assert_eq!(c.0, want.len() as u64, "{name}: count");
        let top = searcher.search(&q, 10).unwrap();
        let got: Vec<i32> = top.score_docs.iter().map(|d| d.doc).collect();
        assert_eq!(got, want[..10], "{name}: top 10");
        if name == "isolated" {
            // Check both sides of the gap, including the last window.
            let mut all = opened.as_open_segments();
            all[0].live_docs = None;
            let unmasked = IndexSearcher::new(&all, &norms).unwrap();
            for (index, masked) in [(&searcher, true), (&unmasked, false)] {
                let hits = index.search(&q, DOCS).unwrap();
                let mut ids = hits.score_docs.iter().map(|d| d.doc);
                for i in 0..DOCS {
                    if !(excluded(i) || masked && deleted(i)) {
                        assert_eq!(ids.next(), Some(i as i32), "masked={masked}");
                    }
                }
                assert_eq!(ids.next(), None);
            }
        }
    }
}

/// A point range's matches are the same whichever walk builds them: a
/// sorted list (a small range), a bit set (past `maxDoc / 128`), or the
/// dense single-valued field's inverse walk (past half the segment), over
/// leaves of every doc-id encoding -- random values (packed ids), a
/// value per document in document order (one run per leaf), and every
/// third document in order (a bit set per leaf).
#[test]
fn point_range_walks_match_brute_force() {
    use crate::directory_reader::DirectoryReader;
    use crate::extended_query::PointRangeQuery;
    use crate::index_searcher::IndexSearcher;
    use crate::query::{BooleanQuery, Clause, PointsRangeQuery};
    use lucene_index::document::{Document, LongPoint};
    use lucene_index::index_writer::IndexWriter;
    use lucene_index::merge_policy::upgrade::LATEST;

    const DOCS: usize = 30_000;
    let dir = lucene_store::ByteBuffersDirectory::new();
    let mut state = 0x2545_f491_4f6c_dd1du64;
    let mut rng = move |n: u64| {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        state.wrapping_mul(0x9e37_79b9_7f4a_7c15) % n
    };
    let mut values: Vec<[Vec<i64>; 4]> = Vec::with_capacity(DOCS);
    {
        let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
        w.set_ram_buffer_size_mb(1024.0).unwrap();
        for i in 0..DOCS {
            let mut d = Document::new();
            let mut v: [Vec<i64>; 4] = Default::default();
            v[0].push(rng(100_000) as i64);
            v[1].push(i as i64);
            if i % 3 == 0 {
                v[2].push(i as i64);
            }
            if rng(2) == 0 {
                for _ in 0..1 + rng(3) {
                    v[3].push(rng(100_000) as i64);
                }
            }
            for (f, vals) in ["p", "t", "b", "pm"].iter().zip(&v) {
                for &x in vals {
                    d.add(LongPoint::new(*f, &[x]).unwrap());
                }
            }
            w.add_fields_document(&d).unwrap();
            values.push(v);
        }
        w.commit().unwrap();
    }
    let reader = DirectoryReader::open(&dir).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let mut segs = opened.as_open_segments();
    assert_eq!(segs.len(), 1);
    for s in &mut segs {
        s.cache = None;
    }
    let norms = vec![None; segs.len()];
    let searcher = IndexSearcher::new(&segs, &norms).unwrap();
    let ranges: &[(i64, i64)] = &[
        (10, 20),
        (500, 900),
        (1_000, 9_000),
        (5_000, 80_000),
        (-5, 95_000),
        (0, 100_000),
        (29_000, 40_000),
        (17, 17),
    ];
    for (fi, field) in ["p", "t", "b", "pm"].iter().enumerate() {
        for &(lo, hi) in ranges {
            let expected: Vec<i32> = (0..DOCS)
                .filter(|&i| values[i][fi].iter().any(|&x| lo <= x && x <= hi))
                .map(|i| i as i32)
                .collect();
            for clause in [
                Clause::PointsRange(PointsRangeQuery::new(*field, lo, hi)),
                Clause::from(PointRangeQuery::long_range(*field, &[lo], &[hi]).unwrap()),
            ] {
                let q = BooleanQuery::new().with_filter([clause]);
                let mut got: Vec<i32> = searcher
                    .search(&q, DOCS)
                    .unwrap()
                    .score_docs
                    .iter()
                    .map(|h| h.doc)
                    .collect();
                got.sort_unstable();
                assert_eq!(got, expected, "{field} [{lo}, {hi}]");
                assert_eq!(
                    searcher.count(&q).unwrap(),
                    expected.len() as u64,
                    "{field} [{lo}, {hi}]"
                );
            }
        }
    }
}

/// `LRUQueryCache` and an `IndexOrDocValuesQuery` filter: the run that
/// populates the cache builds the clause from its index side
/// (`supplier.bulkScorer()`), whatever side the conjunction's lead cost
/// would pick, and a clause costing more than `skipCacheFactor` times the
/// lead runs uncached, from the side the lead cost picks, every time.
#[test]
fn index_or_doc_values_fills_the_cache_from_its_index_side() {
    use super::extended::IODV_PLANS;
    use crate::directory_reader::DirectoryReader;
    use crate::doc_value_query::IndexOrDocValuesPlan;
    use crate::extended_query::{
        IndexOrDocValuesQuery, NumericDocValuesRangeQuery, PointRangeQuery,
    };
    use crate::index_searcher::IndexSearcher;
    use crate::query::{BooleanQuery, Clause, TermQuery};
    use lucene_index::document::{Document, LongPoint, NumericDocValuesField, Store, StringField};
    use lucene_index::index_writer::IndexWriter;
    use lucene_index::merge_policy::upgrade::LATEST;

    const DOCS: i64 = 100_000;
    let dir = lucene_store::ByteBuffersDirectory::new();
    {
        let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
        w.set_ram_buffer_size_mb(1024.0).unwrap();
        for i in 0..DOCS {
            let mut d = Document::new();
            let v = (i * 7919) % DOCS;
            d.add(LongPoint::new("num", &[v]).unwrap());
            d.add(NumericDocValuesField::new("num", v));
            // 9,000 documents: between a tenth and an eighth of the
            // filter's 80,000.
            if i % 100 < 9 {
                d.add(StringField::new("lead", "mid", Store::No));
            }
            if i % 10_000 == 0 {
                d.add(StringField::new("lead", "few", Store::No));
            }
            w.add_fields_document(&d).unwrap();
        }
        w.commit().unwrap();
    }
    let reader = DirectoryReader::open(&dir).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let segments = opened.as_open_segments();
    assert_eq!(segments.len(), 1);
    let norms = vec![None; segments.len()];
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let iodv = || {
        Clause::from(IndexOrDocValuesQuery::new(
            Clause::from(PointRangeQuery::long_range("num", &[0], &[79_999]).unwrap()),
            Clause::from(NumericDocValuesRangeQuery::new("num", 0, 79_999)),
        ))
    };
    let run = |lead: &str| {
        let mut q = BooleanQuery::new();
        q.must.push(Clause::Term(TermQuery::new(
            "lead",
            lead.as_bytes().to_vec(),
        )));
        q.filter.push(iodv());
        IODV_PLANS.with(|p| p.borrow_mut().clear());
        // Through the search, which builds the clause; a count may answer
        // without building it.
        struct Count(u64);
        impl crate::collector::ScoringCollector for Count {
            fn collect(&mut self, _doc: i32, _score: f32) {
                self.0 += 1;
            }
            fn score_mode(&self) -> crate::collector::ScoreMode {
                crate::collector::ScoreMode::CompleteNoScores
            }
        }
        let mut count = Count(0);
        searcher.search_collector(&q, &mut count).unwrap();
        (count.0, IODV_PLANS.with(|p| p.borrow().clone()))
    };
    // A lead of 10: 80,000 / 10 > 10, so the clause is never cached, and
    // each run builds the side the lead cost picks.
    for _ in 0..7 {
        let (n, p) = run("few");
        assert_eq!(n, 8);
        assert_eq!(p, vec![IndexOrDocValuesPlan::DocValues]);
    }
    // A lead of 9,000 would pick the doc-values side too, but the clause has
    // been used often enough to be cached: the run that fills the cache
    // builds the index side, and later runs build neither.
    let (n, p) = run("mid");
    assert_eq!(n, 7_200);
    assert_eq!(p, vec![IndexOrDocValuesPlan::Index]);
    for _ in 0..3 {
        let (n, p) = run("mid");
        assert_eq!(n, 7_200);
        assert!(p.is_empty(), "{p:?}");
    }
}

/// A boolean of one scoring clause and filters, searched for top scores,
/// declines its own bulk scorers for `DefaultBulkScorer` over the scorer
/// tree: the tree is composed from the clauses already built, so a point
/// range filter walks its tree once per segment, not twice.
#[test]
fn a_lone_scoring_clause_with_filters_builds_each_filter_once() {
    use super::ranges::RANGE_WALKS;
    use crate::directory_reader::DirectoryReader;
    use crate::index_searcher::IndexSearcher;
    use crate::query::{BooleanQuery, Clause, PhraseQuery, PointsRangeQuery, TermQuery};
    use lucene_index::document::{Document, LongPoint, Store, StringField, TextField};
    use lucene_index::index_writer::IndexWriter;
    use lucene_index::merge_policy::upgrade::LATEST;

    const DOCS: i64 = 20_000;
    let dir = lucene_store::ByteBuffersDirectory::new();
    {
        let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
        w.set_ram_buffer_size_mb(1024.0).unwrap();
        for i in 0..DOCS {
            let mut d = Document::new();
            d.add(LongPoint::new("ts", &[(i * 7919) % DOCS]).unwrap());
            if i % 50 == 0 {
                d.add(StringField::new("tenant", "t1", Store::No));
            }
            let body = match (i % 3 == 0, i % 500 == 0) {
                (true, true) => "red fox rare",
                (false, true) => "fox red rare",
                (true, false) => "red fox",
                (false, false) => "fox red",
            };
            d.add(TextField::new("body", body, Store::No));
            w.add_fields_document(&d).unwrap();
        }
        w.commit().unwrap();
    }
    let reader = DirectoryReader::open(&dir).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let mut segs = opened.as_open_segments();
    for s in &mut segs {
        s.cache = None;
    }
    let owned = reader.field_norms_by_field(&["body".to_string()]).unwrap();
    let norms: Vec<_> = owned.iter().map(Some).collect();
    let searcher = IndexSearcher::new(&segs, &norms).unwrap();
    // Complete scoring with a batch-capable filter. The term occurs in
    // 0.2% of documents, so the exclusion uses the sparse scorer tree.
    // It must reuse the prohibited range built during clause selection.
    let q = BooleanQuery {
        must: vec![Clause::Term(TermQuery::new("body", "rare"))],
        filter: vec![crate::function::FunctionMatchQuery::new(
            crate::values_source::constant(1.0),
            std::sync::Arc::new(|v| v == 1.0),
        )
        .into()],
        must_not: vec![Clause::PointsRange(PointsRangeQuery::new(
            "ts",
            0,
            DOCS / 5,
        ))],
        ..Default::default()
    };
    let expected = (0..DOCS)
        .step_by(500)
        .filter(|i| (i * 7919) % DOCS > DOCS / 5)
        .count();
    let run = |s: &IndexSearcher<'_, '_>, q: &BooleanQuery| {
        let mut top = TopDocsCollector::with_total_hits_threshold(10, u64::MAX);
        RANGE_WALKS.with(|n| n.set(0));
        s.search_collector(q, &mut top).unwrap();
        assert_eq!(top.total_hits().value, expected as u64);
        assert_eq!(RANGE_WALKS.with(std::cell::Cell::get), segs.len());
    };
    run(&searcher, &q);

    // A costly range enters the cache on its second use. Recording the
    // same search twice would admit it on the first pass.
    let cached = opened.as_open_segments();
    let cached_searcher = IndexSearcher::new(&cached, &norms).unwrap();
    for entries in [0, 1] {
        run(&cached_searcher, &q);
        for seg in &cached {
            assert_eq!(seg.cache.unwrap().stats().0, entries);
        }
    }

    // Warm the function filter, then use a fresh exclusion that differs
    // only on a document outside the required term's postings.
    for _ in 0..4 {
        let mut top = TopDocsCollector::with_total_hits_threshold(10, u64::MAX);
        cached_searcher.search_collector(&q, &mut top).unwrap();
    }
    let warm = BooleanQuery {
        must_not: vec![Clause::PointsRange(PointsRangeQuery::new(
            "ts",
            0,
            DOCS / 5 + 1,
        ))],
        ..q
    };
    for entries in [2, 3] {
        run(&cached_searcher, &warm);
        for seg in &cached {
            assert_eq!(seg.cache.unwrap().stats().0, entries);
        }
    }

    let scoring = [
        Clause::Term(TermQuery::new("body", b"fox".to_vec())),
        Clause::Phrase(PhraseQuery::new("body", ["red", "fox"].map(String::from))),
    ];
    for (must, want) in scoring.into_iter().zip([81u64, 27]) {
        let q = BooleanQuery {
            must: vec![must],
            filter: vec![
                Clause::Term(TermQuery::new("tenant", b"t1".to_vec())),
                Clause::PointsRange(PointsRangeQuery::new("ts", 0, DOCS / 5)),
            ],
            ..BooleanQuery::default()
        };
        RANGE_WALKS.with(|n| n.set(0));
        let top = searcher.search(&q, 10).unwrap();
        assert_eq!(RANGE_WALKS.with(std::cell::Cell::get), segs.len());
        assert_eq!(top.total_hits.value, want);
    }
}

/// A constant-score scorer over runs of consecutive documents, which reports
/// each run's end (`docIDRunEnd`) as a cached bit set or a match-all does.
/// With `empties`, a competitive threshold above its score empties it, as
/// `ConstantScoreScorer.setMinCompetitiveScore` does; without, it walks on.
struct Runs {
    runs: Vec<(i32, i32)>,
    doc: i32,
    score: f32,
    empties: bool,
    emptied: bool,
}

impl Runs {
    fn new(runs: Vec<(i32, i32)>, score: f32, empties: bool) -> Self {
        Self {
            runs,
            doc: -1,
            score,
            empties,
            emptied: false,
        }
    }
}

impl Scorer for Runs {
    fn doc_id(&self) -> i32 {
        self.doc
    }
    fn next_doc(&mut self) -> crate::Result<i32> {
        self.advance(self.doc.saturating_add(1))
    }
    fn advance(&mut self, target: i32) -> crate::Result<i32> {
        if self.emptied {
            self.doc = NO_MORE_DOCS;
            return Ok(self.doc);
        }
        self.doc = self
            .runs
            .iter()
            .find(|&&(_, end)| end > target)
            .map_or(NO_MORE_DOCS, |&(start, _)| start.max(target));
        Ok(self.doc)
    }
    fn cost(&self) -> i64 {
        self.runs.iter().map(|&(s, e)| i64::from(e - s)).sum()
    }
    fn score(&mut self) -> crate::Result<f32> {
        Ok(self.score)
    }
    fn max_score(&mut self, _: i32) -> crate::Result<f32> {
        Ok(self.score)
    }
    fn constant_score(&self) -> Option<f32> {
        Some(self.score)
    }
    fn set_min_competitive_score(&mut self, min: f32) -> crate::Result<()> {
        self.emptied |= self.empties && min > self.score;
        Ok(())
    }
    fn doc_id_run_end(&self) -> i32 {
        self.runs
            .iter()
            .find(|&&(start, end)| start <= self.doc && self.doc < end)
            .map_or(self.doc.saturating_add(1), |&(_, end)| end)
    }
}

#[test]
fn nested_exclusions_keep_exact_batches_across_runs_and_deletions() {
    use super::req::ReqExclScorer;
    use crate::bulk_scorer::DocScores;
    use lucene_util::fixed_bit_set::FixedBitSet;

    let make = || {
        let req = Runs::new(vec![(0, 100), (110, 400)], 1.5, false);
        let excl = Runs::new(
            vec![(64, 90), (99, 123), (140, 201), (360, 450)],
            0.0,
            false,
        );
        let mut s = ReqExclScorer::new(Box::new(req), Box::new(excl));
        assert_eq!(s.next_doc().unwrap(), 0);
        assert!(s.matches().unwrap());
        s
    };
    let mut live = FixedBitSet::new(400);
    live.set_range(10, 130);
    live.set_range(250, live.len());
    for mask in [None, Some(&live)] {
        let (mut fast, mut reference) = (make(), make());
        let (mut a, mut b) = (DocScores::default(), DocScores::default());
        for end in [0, 64, 90, 99, 130, 160, 240, 400, NO_MORE_DOCS] {
            loop {
                fast.next_docs_and_scores(end, mask, &mut a).unwrap();
                super::docs_and_scores_one_by_one(&mut reference, end, mask, &mut b).unwrap();
                assert_eq!(a.docs, b.docs);
                assert_eq!(a.scores, b.scores);
                assert_eq!(fast.doc_id(), reference.doc_id());
                if fast.doc_id() >= end {
                    break;
                }
            }
        }
    }
}

/// A constant-score page over long runs of documents (a `match_all`, a cached
/// filter) counts the losing part of each run instead of collecting it one
/// document at a time, and gives the same top hits and total, exact or a
/// lower bound, as the per-document walk -- over one or several segments,
/// runs that end mid-segment, and every page size against the `totalHits`
/// threshold.
#[test]
fn a_constant_score_page_over_runs_counts_like_the_per_document_walk() {
    use crate::collector::LeafCollector;
    let layouts: Vec<Vec<Vec<(i32, i32)>>> = vec![
        vec![vec![(0, 5000)]],
        vec![vec![(0, 2048)]],
        vec![vec![(0, 3000)], vec![(0, 7000)]],
        vec![vec![(0, 100)], vec![(0, 5000)], vec![(0, 2047)]],
        vec![vec![(0, 2500), (2600, 2601), (2700, 9000), (9100, 9200)]],
        vec![vec![(10, 4000), (4001, 8000)], vec![(5, 2100)]],
    ];
    let run = |segments: &[Vec<(i32, i32)>], n: usize, threshold: u64, empties: bool, off: bool| {
        BATCHES_OFF.with(|c| c.set(off));
        let mut top = TopDocsCollector::with_total_hits_threshold(n, threshold);
        let mut base = 0;
        for runs in segments {
            let max_doc = runs.last().map_or(0, |r| r.1) + 7;
            let s: BoxScorer<'static> = Box::new(Runs::new(runs.clone(), 1.5, empties));
            let mut leaf = LeafCollector::new(&mut top, base);
            score_segment(
                &mut Bulk::scorer(s),
                Mode::TopScores,
                None,
                &mut leaf,
                Some(max_doc),
            )
            .unwrap();
            base += max_doc;
        }
        BATCHES_OFF.with(|c| c.set(false));
        (pairs(top.top_docs()), top.total_hits())
    };
    for segments in &layouts {
        for n in [1, 10, 100, 2100, 6000] {
            for threshold in [0, 1, 9, 10, 11, 999, 1000, 2047, 2048, 4999, 5000, 20_000] {
                for empties in [true, false] {
                    let want = run(segments, n, threshold, empties, true);
                    let got = run(segments, n, threshold, empties, false);
                    assert_eq!(
                        got, want,
                        "{segments:?} n={n} threshold={threshold} empties={empties}"
                    );
                }
            }
        }
    }
}

/// Counts the documents it is given, and cancels the request once it has
/// seen `trip` of them.
struct Tripping {
    seen: i32,
    trip: i32,
    scope: std::sync::Arc<lucene_util::memory::Scope>,
}

impl Tripping {
    fn add(&mut self, n: i32) {
        self.seen += n;
        if self.seen >= self.trip {
            self.scope.cancel();
        }
    }
}

impl ScoringCollector for Tripping {
    fn collect(&mut self, _doc_id: i32, _score: f32) {
        self.add(1);
    }
    fn collect_range(&mut self, min: i32, max: i32, _score: f32) {
        self.add(max - min);
    }
}

#[test]
fn a_cancelled_request_stops_a_segment_at_its_next_window() {
    use super::build::LeafContext;
    use crate::query::{Clause, MatchAllDocsQuery};
    let fields = lucene_codecs::blocktree::BlockTreeFields::default();
    let ctx = LeafContext {
        fields: &fields,
        doc_in: None,
        pos_in: None,
        pay_in: None,
        live_docs: None,
        points: None,
        norms: None,
        global: None,
        max_doc: None,
        cache: None,
        reader: None,
        similarity: None,
    };
    let run = |check_docs: i32| {
        let scope = lucene_util::memory::Scope::new("t", 0, None);
        scope.set_check_docs(check_docs);
        let _e = lucene_util::memory::enter(std::sync::Arc::clone(&scope));
        let all = Clause::MatchAllDocs(MatchAllDocsQuery::new(100_000));
        let s = super::build::build(&ctx, &all, 1.0, Mode::Complete, true)
            .unwrap()
            .unwrap();
        let mut c = Tripping {
            seen: 0,
            trip: 1500,
            scope,
        };
        let r = score_segment(
            &mut Bulk::scorer(s),
            Mode::Complete,
            None,
            &mut c,
            Some(100_000),
        );
        (r, c.seen)
    };
    // A window of 1,000: the cancel at 1,500 is seen after the second window.
    let (r, seen) = run(1000);
    assert!(r.is_err(), "the cancel ends the segment with an error");
    assert!(
        (1500..=2000).contains(&seen),
        "stopped at a window, saw {seen}"
    );
    // Without a window of its own the first is 4,096, then doubling.
    let (r, seen) = run(0);
    assert!(r.is_err());
    assert!((1500..=4096).contains(&seen), "saw {seen}");
}

#[test]
fn clipped_runs_keep_score_bounds_and_respect_the_exclusive_end() {
    let run = Runs::new(vec![(2, 9)], 1.0, false);
    let mut scorer = super::Below::new(Box::new(run), 5);
    assert_eq!(scorer.next_doc().unwrap(), 2);
    assert!(!scorer.max_score_unbounded());
    assert_eq!(scorer.doc_id_run_end(), 5);
    assert_eq!(scorer.two_phase_run_end(), 2);
    assert_eq!(scorer.advance(5).unwrap(), NO_MORE_DOCS);
    assert_eq!(scorer.doc_id(), NO_MORE_DOCS);
}

#[test]
fn profiling_preserves_scorer_capabilities_and_excludes_unrelated_children() {
    use super::profile::{profiled, wrap_child, Guard, Session};
    use crate::query::{Clause, TermQuery};
    let session = Session::new();
    let _guard = Guard::install(&session);
    let root = Clause::Term(TermQuery::new("f", "a"));
    let other = Clause::Term(TermQuery::new("g", "b"));
    let run = || -> BoxScorer<'static> { Box::new(Runs::new(vec![(2, 9)], 1.5, false)) };
    assert_eq!(wrap_child(&other, run()).cost(), 7);
    assert!(session.report().is_empty());
    let mut scorer = profiled(&root, || {
        let child = wrap_child(&other, run());
        assert_eq!(child.cost(), 7);
        profiled(&other, || Ok(Some(child)))
    })
    .unwrap()
    .unwrap();
    assert_eq!(scorer.next_doc().unwrap(), 2);
    assert_eq!(scorer.two_phase_run_end(), 2);
    assert_eq!(scorer.doc_id_run_end(), 9);
    assert!(!scorer.max_score_unbounded());
    assert_eq!(scorer.indri_boost(), None);
    assert_eq!(scorer.smoothing_score(4).unwrap(), 0.0);
    assert_eq!(scorer.score().unwrap(), 1.5);
    assert_eq!(session.report().len(), 1);
}

#[test]
fn substring_advance_skips_blocks_without_losing_hits_in_the_current_block() {
    use crate::extended_query::{SubstringKind, SubstringQuery};
    use lucene_codecs::doc_values::Lucene90DocValuesFormat;
    use lucene_index::document::{BinaryDocValuesField, Document};
    use lucene_index::index_writer::IndexWriter;
    use lucene_index::merge_policy::upgrade::LATEST;
    let dir = lucene_store::ByteBuffersDirectory::new();
    let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
    writer.set_doc_values_format_for_field("msg", Lucene90DocValuesFormat::rust_substring(3));
    for doc_id in 0..96 {
        let mut document = Document::new();
        let text = if matches!(doc_id, 1 | 3 | 5 | 38 | 70 | 92) {
            "needle"
        } else {
            "other"
        };
        document.add(BinaryDocValuesField::new("msg", text.as_bytes().to_vec()));
        writer.add_fields_document(&document).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let reader = crate::directory_reader::DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let ctx = super::LeafContext::for_spans(&segments[0]);
    // A single byte scans all blocks, whereas trigrams narrow the candidates.
    for pattern in ["n", "needle"] {
        let query = SubstringQuery::new("msg", SubstringKind::Contains, pattern, false).unwrap();
        let mut scorer = super::substring::substring(&ctx, &query, 2.5, Mode::Complete)
            .unwrap()
            .unwrap();
        assert!(scorer.cost() >= 6);
        assert_eq!(scorer.next_doc().unwrap(), 1);
        assert_eq!(scorer.advance(4).unwrap(), 5);
        assert_eq!(scorer.advance(32).unwrap(), 38);
        assert_eq!(scorer.score().unwrap(), 2.5);
        assert_eq!(scorer.advance(67).unwrap(), 70);
        assert_eq!(scorer.next_doc().unwrap(), 92);
        assert_eq!(scorer.advance(NO_MORE_DOCS).unwrap(), NO_MORE_DOCS);
        assert_eq!(scorer.doc_id(), NO_MORE_DOCS);
    }
    let absent = SubstringQuery::new("missing", SubstringKind::Contains, "n", false).unwrap();
    assert!(
        super::substring::substring(&ctx, &absent, 1.0, Mode::Complete)
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_scored_prefix_disjunction_reuses_matches_without_changing_cost_or_totals() {
    use crate::directory_reader::DirectoryReader;
    use crate::query::{BooleanQuery, Clause, PrefixQuery, TermQuery};
    let dir = lucene_store::FsDirectory::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/mixed_boolean_scoring_index"
    ));
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let mut query = BooleanQuery::new();
    query
        .should
        .push(Clause::Prefix(PrefixQuery::new("body", "w1")));
    query
        .should
        .push(Clause::Term(TermQuery::new("body", b"w2".to_vec())));
    let owned: Vec<std::collections::HashMap<_, _>> = reader
        .field_norms("body")
        .unwrap()
        .into_iter()
        .map(|n| n.into_iter().map(|n| ("body".to_owned(), n)).collect())
        .collect();
    let norms: Vec<_> = owned.iter().map(Some).collect();
    let run = |threshold| {
        let (hits, total) =
            crate::multi_segment::search_boolean_query_multi_segment_maxscore_counting(
                &segments, &query, &norms, 50, threshold,
            )
            .unwrap();
        (
            hits.into_iter()
                .map(|h| (h.doc_id, h.score.to_bits()))
                .collect::<Vec<_>>(),
            total.value,
            total.relation,
        )
    };
    let cost = |seg: &crate::multi_segment::OpenSegment<'_>, boost: f32| {
        let ctx = super::build::LeafContext {
            cache: seg.cache,
            ..super::build::LeafContext::for_spans(seg)
        };
        let mut scorer = super::build::build(&ctx, &query.should[0], boost, Mode::TopScores, false)
            .unwrap()
            .unwrap();
        assert_ne!(scorer.next_doc().unwrap(), NO_MORE_DOCS);
        assert_eq!(scorer.score().unwrap(), boost);
        scorer.cost()
    };
    let expected = run(1000);
    let costs = segments
        .iter()
        .map(|seg| {
            let uncached = super::build::LeafContext::for_spans(seg);
            super::build::build(&uncached, &query.should[0], 1.0, Mode::TopScores, false)
                .unwrap()
                .unwrap()
                .cost()
        })
        .collect::<Vec<_>>();
    assert_eq!(expected.0.len(), 50);
    assert_eq!(run(1000), expected);
    for (seg, cold) in segments.iter().zip(costs) {
        assert_eq!(seg.cache.unwrap().stats().0, 1);
        assert_eq!(cost(seg, 2.5), cold);
    }
    assert_eq!(run(1000), expected);
    assert_eq!(run(u64::MAX).0, expected.0);
}

/// A conjunction scoring every match (no threshold yet) tests a bit-set
/// filter's bits itself: the same matches and scores as leapfrogging it, and
/// the filter's scorer is never moved.
#[test]
fn a_doc_first_conjunction_tests_a_bit_set_filter_inline() {
    use crate::bulk_scorer::ConjunctionBulk;
    use crate::collector::ScoreMode;
    use std::cell::Cell;
    use std::rc::Rc;
    use std::sync::Arc;

    /// The filter, counting its moves.
    struct Filter(super::cache::CachedScorer, Rc<Cell<u64>>);
    impl Scorer for Filter {
        fn doc_id(&self) -> i32 {
            self.0.doc_id()
        }
        fn next_doc(&mut self) -> Result<i32> {
            self.1.set(self.1.get() + 1);
            self.0.next_doc()
        }
        fn advance(&mut self, target: i32) -> Result<i32> {
            self.1.set(self.1.get() + 1);
            self.0.advance(target)
        }
        fn cost(&self) -> i64 {
            self.0.cost()
        }
        fn score(&mut self) -> Result<f32> {
            self.0.score()
        }
        fn max_score(&mut self, up_to: i32) -> Result<f32> {
            self.0.max_score(up_to)
        }
        fn constant_bits(&self) -> Option<(Arc<super::cache::CachedSet>, f32)> {
            self.0.constant_bits()
        }
    }
    #[derive(Default)]
    struct All(Vec<(i32, f32)>);
    impl ScoringCollector for All {
        fn collect(&mut self, doc: i32, score: f32) {
            self.0.push((doc, score));
        }
        fn score_mode(&self) -> ScoreMode {
            ScoreMode::Complete
        }
    }
    let max_doc = 10_000;
    // The filter holds 2000..6000 and every 7th document.
    let in_filter = |d: i32| (2000..6000).contains(&d) || d % 7 == 0;
    let mut bits = lucene_util::fixed_bit_set::FixedBitSet::new(max_doc as usize);
    let mut cardinality = 0;
    for d in (0..max_doc).filter(|&d| in_filter(d)) {
        // FBS: `d < max_doc`, the set's length.
        bits.set(d as usize);
        cardinality += 1;
    }
    let set = Arc::new(super::cache::CachedSet::Bits { bits, cardinality });
    let lead: Vec<i32> = (0..max_doc).step_by(3).collect();
    let moves = Rc::new(Cell::new(0u64));
    let mut legs: Vec<BoxScorer<'static>> = vec![
        Box::new(DocList::new(lead.clone(), vec![1.0; lead.len()])),
        Box::new(Filter(
            super::cache::CachedScorer::constant(set, 2.0, false),
            Rc::clone(&moves),
        )),
    ];
    let mut collector = All::default();
    let next = ConjunctionBulk::new(legs.len(), max_doc)
        .score(&mut legs, None, &mut collector, 0, max_doc)
        .unwrap();
    assert!(next >= max_doc);
    let expected: Vec<(i32, f32)> = lead
        .iter()
        .filter(|&&d| in_filter(d))
        .map(|&d| (d, 3.0))
        .collect();
    assert_eq!(collector.0, expected);
    assert_eq!(moves.get(), 0, "the filter's bits answered every candidate");
}

/// A term dismax over sparse clauses scores a document at a time
/// (`DisMaxBulk`'s sparse path) once a window holds too few matches, and
/// goes back to windows where a clause turns dense: every match and score
/// bit is the scorer tree's (`DisjunctionMaxScorer`), deletions skipped.
#[test]
fn a_sparse_term_dismax_scores_as_the_scorer_tree_does() {
    use crate::query::{Clause, DisjunctionMaxQuery, TermQuery};
    use lucene_index::document::{Document, Store, TextField};
    use lucene_index::index_writer::IndexWriter;
    use lucene_index::merge_policy::upgrade::LATEST;
    const DOCS: usize = 20_000;
    let dir = lucene_store::ByteBuffersDirectory::new();
    {
        let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
        for i in 0..DOCS {
            let mut body = String::from("x");
            if i % 997 == 0 {
                body.push_str(" rare");
            }
            if i % 1499 == 0 {
                body.push_str(" rare rare");
            }
            if i >= 15_000 && i % 2 == 1 {
                body.push_str(" late");
            }
            body.push_str(&" pad".repeat(i % 5));
            let mut d = Document::new();
            d.add(TextField::new("body", body, Store::No));
            writer.add_fields_document(&d).unwrap();
        }
        writer.commit().unwrap();
    }
    let reader = crate::directory_reader::DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segs = opened.as_open_segments();
    let norms = reader.field_norms_by_field(&["body".to_owned()]).unwrap();
    let mut live = lucene_util::fixed_bit_set::FixedBitSet::new(DOCS);
    live.set_range(0, DOCS);
    for doc in (0..live.len()).step_by(7) {
        live.clear(doc);
    }
    let ctx = super::LeafContext {
        norms: Some(&norms[0]),
        live_docs: Some(&live),
        ..super::LeafContext::for_spans(&segs[0])
    };
    for (terms, tie) in [(["rare", "late"], 0.3f32), (["late", "rare"], 0.0)] {
        let d = DisjunctionMaxQuery::new(terms.map(|t| TermQuery::new("body", t)), tie);
        let q = crate::query::BooleanQuery {
            must: vec![Clause::DisjunctionMax(Box::new(d.clone()))],
            ..Default::default()
        };
        let mut bulk = super::bulk::bulk_boolean(&ctx, &q, 1.0, Mode::Complete)
            .unwrap()
            .unwrap();
        assert_eq!(bulk.kind(), "dismax");
        let mut top = TopDocsCollector::with_total_hits_threshold(DOCS, u64::MAX);
        bulk.score(Mode::Complete, Some(&live), &mut top, 0, NO_MORE_DOCS)
            .unwrap();
        let clause = Clause::DisjunctionMax(Box::new(d));
        let mut scorer = super::build::build(&ctx, &clause, 1.0, Mode::Complete, false)
            .unwrap()
            .unwrap();
        let mut want = TopDocsCollector::with_total_hits_threshold(DOCS, u64::MAX);
        let mut doc = scorer.next_doc().unwrap();
        while doc != NO_MORE_DOCS {
            if live.get_doc(doc) {
                want.collect(doc, scorer.score().unwrap());
            }
            doc = scorer.next_doc().unwrap();
        }
        let hits = |c: &TopDocsCollector| {
            c.top_docs()
                .iter()
                .map(|d| (d.doc_id, d.score.to_bits()))
                .collect::<Vec<_>>()
        };
        assert!(want.total_hits().value > 2000, "{terms:?}");
        assert_eq!(hits(&top), hits(&want), "{terms:?}");
        assert_eq!(top.total_hits(), want.total_hits(), "{terms:?}");
    }
}

/// Scoring terms beside range filters keep the term conjunction, the ranges
/// tested as bit sets: every match, score bit and total is the scorer
/// tree's (`ConjunctionScorer`), with deletions, both when collecting every
/// match and when the collector prunes, and whichever clause is cheapest.
#[test]
fn terms_with_bit_set_filters_score_as_the_scorer_tree_does() {
    use crate::query::{BooleanQuery, Clause, PointsRangeQuery, TermQuery};
    use lucene_index::document::{Document, LongPoint, Store, TextField};
    use lucene_index::index_writer::IndexWriter;
    use lucene_index::merge_policy::upgrade::LATEST;
    const DOCS: i64 = 40_000;
    let dir = lucene_store::ByteBuffersDirectory::new();
    {
        let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
        w.set_ram_buffer_size_mb(1024.0).unwrap();
        for i in 0..DOCS {
            let mut d = Document::new();
            // `ts` follows the doc id, so a range is one run with gaps
            // around it; `num` scatters.
            d.add(LongPoint::new("ts", &[i]).unwrap());
            d.add(LongPoint::new("num", &[(i * 7919) % DOCS]).unwrap());
            let mut body = String::from(if i % 5 == 0 { "one" } else { "two" });
            if i % 3 == 0 {
                body.push_str(" common");
            }
            if i % 97 == 0 {
                body.push_str(" rare");
            }
            // The best scores come late, after the collector's threshold.
            if i >= 30_000 && i % 2 == 0 {
                body.push_str(" one two common");
            }
            body.push_str(&" pad".repeat((i % 4) as usize));
            d.add(TextField::new("body", body, Store::No));
            w.add_fields_document(&d).unwrap();
        }
        w.commit().unwrap();
    }
    let reader = crate::directory_reader::DirectoryReader::open(&dir).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let segs = opened.as_open_segments();
    assert_eq!(segs.len(), 1);
    let norms = reader.field_norms_by_field(&["body".to_owned()]).unwrap();
    let mut live = lucene_util::fixed_bit_set::FixedBitSet::new(DOCS as usize);
    live.set_range(0, DOCS as usize);
    for doc in (0..live.len()).step_by(11) {
        live.clear(doc);
    }
    let ctx = super::LeafContext {
        norms: Some(&norms[0]),
        live_docs: Some(&live),
        ..super::LeafContext::for_spans(&segs[0])
    };
    let term = |t: &str| Clause::Term(TermQuery::new("body", t));
    let range = |f: &str, lo: i64, hi: i64| Clause::PointsRange(PointsRangeQuery::new(f, lo, hi));
    let cases: Vec<(Vec<Clause>, Vec<Clause>, &str)> = vec![
        // Disjoint terms: nothing matches, the filter skips the lead.
        (
            vec![term("one"), term("two")],
            vec![range("ts", 10_000, 30_000)],
            "conjunction",
        ),
        (
            vec![term("rare"), term("common")],
            vec![range("ts", 5_000, 35_000)],
            "conjunction",
        ),
        (
            vec![term("common"), term("two")],
            vec![range("ts", 20_000, 21_000)],
            "conjunction",
        ),
        (
            vec![term("one"), term("common")],
            vec![range("ts", 1_000, 39_000), range("num", 0, DOCS / 3)],
            "conjunction",
        ),
        (
            vec![term("two"), term("common")],
            vec![range("num", DOCS / 4, DOCS / 2)],
            "conjunction",
        ),
        // A filter matching nothing, and one matching everything.
        (
            vec![term("two"), term("common")],
            vec![range("ts", DOCS, DOCS + 5)],
            "conjunction",
        ),
        // A range holding every document removes nothing: it is left out,
        // alone or beside a bit set.
        (
            vec![term("pad"), term("two")],
            vec![range("ts", 0, DOCS)],
            "conjunction",
        ),
        (
            vec![term("one"), term("two")],
            vec![range("ts", 0, DOCS), range("ts", 30_000, 34_000)],
            "conjunction",
        ),
    ];
    for (must, filter, kind) in cases {
        let q = BooleanQuery {
            must: must.clone(),
            filter: filter.clone(),
            ..Default::default()
        };
        for (mode, n, threshold) in [
            (Mode::Complete, DOCS as usize, u64::MAX),
            (Mode::TopScores, 10, 10),
            (Mode::TopScores, 1000, 1000),
        ] {
            let mut top = TopDocsCollector::with_total_hits_threshold(n, threshold);
            // A filter matching nothing leaves no scorer at all.
            if let Some(mut bulk) = super::bulk::bulk_boolean(&ctx, &q, 1.0, mode).unwrap() {
                assert_eq!(bulk.kind(), kind, "{q:?}");
                bulk.score(mode, Some(&live), &mut top, 0, NO_MORE_DOCS)
                    .unwrap();
            }
            let clause = Clause::Boolean(Box::new(q.clone()));
            let mut want = TopDocsCollector::with_total_hits_threshold(n, u64::MAX);
            if let Some(mut scorer) =
                super::build::build(&ctx, &clause, 1.0, Mode::Complete, false).unwrap()
            {
                let mut doc = scorer.next_doc().unwrap();
                while doc != NO_MORE_DOCS {
                    if live.get_doc(doc) {
                        want.collect(doc, scorer.score().unwrap());
                    }
                    doc = scorer.next_doc().unwrap();
                }
            }
            let hits = |c: &TopDocsCollector| {
                c.top_docs()
                    .iter()
                    .map(|d| (d.doc_id, d.score.to_bits()))
                    .collect::<Vec<_>>()
            };
            assert_eq!(hits(&top), hits(&want), "{q:?} {mode:?}");
            if mode == Mode::Complete {
                assert_eq!(top.total_hits(), want.total_hits(), "{q:?}");
            }
        }
    }
}

/// A required point range outside a segment's values (or on a field the
/// segment has no points for) leaves the segment out before its other
/// clauses are built, as Java's `BooleanWeight` stops at the range's null
/// supplier; ranges that reach a segment, and prohibited ones, count as
/// before.
#[test]
fn a_required_range_outside_a_segment_skips_it() {
    use crate::directory_reader::DirectoryReader;
    use crate::index_searcher::IndexSearcher;
    use crate::query::{BooleanQuery, Clause, PointsRangeQuery, TermQuery};
    use lucene_index::document::{Document, LongPoint, Store, StringField};
    use lucene_index::index_writer::IndexWriter;
    use lucene_index::merge_policy::upgrade::LATEST;

    let dir = lucene_store::ByteBuffersDirectory::new();
    {
        let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
        for base in [0i64, 5_000] {
            for i in 0..1_000 {
                let mut d = Document::new();
                d.add(StringField::new("k", "x", Store::No));
                d.add(LongPoint::new("t", &[base + i]).unwrap());
                w.add_fields_document(&d).unwrap();
            }
            w.commit().unwrap();
        }
    }
    let reader = DirectoryReader::open(&dir).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let mut segs = opened.as_open_segments();
    assert_eq!(segs.len(), 2);
    for s in &mut segs {
        s.cache = None;
    }
    let norms = vec![None; segs.len()];
    let searcher = IndexSearcher::new(&segs, &norms).unwrap();
    let term = || Clause::Term(TermQuery::new("k", "x"));
    for (field, lo, hi, want) in [
        ("t", 5_100, 5_200, 101),
        ("t", 990, 5_009, 20),
        ("t", 2_000, 3_000, 0),
        ("t", 7_000, 6_000, 0),
        ("none", 0, 10_000, 0),
    ] {
        let range = || Clause::PointsRange(PointsRangeQuery::new(field, lo, hi));
        let filtered = BooleanQuery::new()
            .with_must([term()])
            .with_filter([range()]);
        assert_eq!(
            searcher.count(&filtered).unwrap(),
            want,
            "{field} {lo}..{hi}"
        );
        let scored = BooleanQuery::new().with_must([term(), range()]);
        assert_eq!(searcher.count(&scored).unwrap(), want, "{field} {lo}..{hi}");
        let hits = searcher.search(&filtered, 5).unwrap();
        assert_eq!(hits.score_docs.len(), want.min(5) as usize);
        let excluded = BooleanQuery::new()
            .with_must([term()])
            .with_must_not([range()]);
        assert_eq!(searcher.count(&excluded).unwrap(), 2_000 - want);
    }
}
