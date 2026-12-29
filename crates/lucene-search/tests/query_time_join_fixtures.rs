//! Differentially against Lucene 10.5.0:
//! `fixtures/src/GenQueryTimeJoin.java`.
//!
//! A four-segment index of from and to documents with deletions in two
//! segments. Every recorded `JoinUtil.createJoinQuery` -- terms joins
//! (single- and multi-valued from fields, single- and multi-term to fields),
//! numeric joins (long, int, float and double points, single- and
//! multi-valued), global-ordinal joins (with and without min/max), in every
//! score mode -- is built here from the same from query over the same index
//! and searched alone (every hit) and boosted inside a boolean (the top
//! ten): the same hits with the same score bits, or an error where Lucene
//! threw.

// Test fixtures' own arithmetic -- see `docs/arithmetic-gate.md`'s "Test code".
#![allow(clippy::arithmetic_side_effects)]

use std::collections::HashMap;
use std::sync::Arc;

use lucene_search::directory_reader::DirectoryReader;
use lucene_search::field_norms::FieldNorms;
use lucene_search::index_searcher::{IndexSearcher, SegmentNorms};
use lucene_search::join::{
    create_global_ordinals_join_query, create_join_query, create_numeric_join_query, ordinal_map,
    NumericType, ScoreMode,
};
use lucene_search::ordinal_map::OrdinalMap;
use lucene_search::query::{BooleanQuery, BoostQuery, Clause, MatchAllDocsQuery, TermQuery};
use lucene_store::FsDirectory;

fn data() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/data/query_time_join")
}

fn term(field: &str, value: &str) -> Clause {
    Clause::Term(TermQuery::new(field, value.as_bytes().to_vec()))
}

/// A reader of the generator's query specs.
struct Parser<'s> {
    s: &'s str,
    at: usize,
}

impl<'s> Parser<'s> {
    fn peek(&self) -> u8 {
        self.s.as_bytes()[self.at]
    }

    fn eat(&mut self, c: u8) {
        assert_eq!(self.peek(), c, "at {} of {}", self.at, self.s);
        self.at += 1;
    }

    fn word(&mut self) -> &'s str {
        let start = self.at;
        while !matches!(self.peek(), b',' | b'(' | b')') {
            self.at += 1;
        }
        &self.s[start..self.at]
    }

    fn query(&mut self) -> Clause {
        let head = self.word();
        self.eat(b'(');
        let q = match head {
            "t" => {
                let f = self.word();
                self.eat(b',');
                let v = self.word();
                term(f, v)
            }
            "all" => Clause::MatchAllDocs(MatchAllDocsQuery::new(0)),
            "bool" => {
                let mut b = BooleanQuery::default();
                loop {
                    let start = self.at;
                    while self.peek() != b':' {
                        self.at += 1;
                    }
                    let occ = &self.s[start..self.at];
                    self.at += 1;
                    let c = self.query();
                    match occ {
                        "must" => b.must.push(c),
                        "should" => b.should.push(c),
                        "filter" => b.filter.push(c),
                        "not" => b.must_not.push(c),
                        other => panic!("occur {other}"),
                    }
                    if self.peek() == b')' {
                        break;
                    }
                    self.eat(b',');
                }
                Clause::Boolean(Box::new(b))
            }
            other => panic!("query head {other} in {}", self.s),
        };
        self.eat(b')');
        q
    }
}

fn mode(name: &str) -> ScoreMode {
    match name {
        "None" => ScoreMode::None,
        "Avg" => ScoreMode::Avg,
        "Max" => ScoreMode::Max,
        "Total" => ScoreMode::Total,
        "Min" => ScoreMode::Min,
        other => panic!("score mode {other}"),
    }
}

/// The join query a spec names, built over `searcher`.
fn build(
    spec: &str,
    searcher: &IndexSearcher<'_, '_>,
    gj: &Arc<OrdinalMap>,
) -> lucene_search::Result<Clause> {
    let (head, rest) = spec.split_once('(').expect("join spec");
    let inner = rest.strip_suffix(')').expect("join spec");
    let fields = match head {
        "terms" => 5,
        "num" => 6,
        _ => 4,
    };
    let mut parts = inner.splitn(fields, ',');
    let mut next = || parts.next().expect("spec part");
    match head {
        "terms" => {
            let (from, mv, to, m) = (next(), next() == "true", next(), mode(next()));
            let q = Parser { s: next(), at: 0 }.query();
            create_join_query(from, mv, to, &q, searcher, m)
        }
        "num" => {
            let (from, mv, to) = (next(), next() == "true", next());
            let ty = match next() {
                "Long" => NumericType::Long,
                "Integer" => NumericType::Int,
                "Float" => NumericType::Float,
                "Double" => NumericType::Double,
                other => panic!("type {other}"),
            };
            let m = mode(next());
            let q = Parser { s: next(), at: 0 }.query();
            create_numeric_join_query(from, mv, to, ty, &q, searcher, m)
        }
        "gord" | "gord1" => {
            let m = mode(next());
            let min: i32 = next().parse().unwrap();
            let max: i32 = next().parse().unwrap();
            let mut p = Parser { s: next(), at: 0 };
            let from = p.query();
            p.eat(b',');
            let to = p.query();
            create_global_ordinals_join_query(
                "gj",
                &from,
                &to,
                searcher,
                m,
                (head == "gord").then(|| Arc::clone(gj)),
                min,
                max,
            )
        }
        "gord-nomap" => create_global_ordinals_join_query(
            "gj",
            &term("type", "from"),
            &Clause::MatchAllDocs(MatchAllDocsQuery::new(0)),
            searcher,
            ScoreMode::None,
            None,
            0,
            i32::MAX,
        ),
        other => panic!("join {other}"),
    }
}

/// `doc:scorebits ..`, or `-` for none.
fn scored_hits(want: &str) -> Vec<(i32, u32)> {
    want.split(' ')
        .filter(|s| *s != "-")
        .map(|h| {
            let (d, b) = h.split_once(':').unwrap();
            (d.parse().unwrap(), u32::from_str_radix(b, 16).unwrap())
        })
        .collect()
}

fn search(
    searcher: &IndexSearcher<'_, '_>,
    clause: Clause,
    n: usize,
) -> lucene_search::Result<Vec<(i32, u32)>> {
    let query = BooleanQuery {
        must: vec![clause],
        ..Default::default()
    };
    Ok(searcher
        .search(&query, n)?
        .score_docs
        .iter()
        .map(|h| (h.doc, h.score.to_bits()))
        .collect())
}

#[test]
fn query_time_joins_match_lucene_bit_for_bit() {
    let dir = data();
    let text = std::fs::read_to_string(dir.join("searches.tsv"))
        .expect("run scripts/gen-fixtures.sh --only GenQueryTimeJoin");
    let reader = DirectoryReader::open(&FsDirectory::open(dir.join("index"))).unwrap();
    assert_eq!(reader.segment_readers().len(), 4);
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let segments = opened.as_open_segments();
    let owned = reader.field_norms_by_field(&["body".to_string()]).unwrap();
    let norms: Vec<SegmentNorms<'_, '_>> = owned
        .iter()
        .map(|m: &HashMap<String, FieldNorms<'_>>| Some(m))
        .collect();
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let gj = ordinal_map(&searcher, "gj").unwrap();
    // The first segment alone, as `new IndexSearcher(leafReader)`: its own
    // statistics, its own average field length.
    let first: HashMap<String, FieldNorms<'_>> = reader.segment_readers()[0]
        .field_norms("body")
        .unwrap()
        .map(|n| ("body".to_string(), n))
        .into_iter()
        .collect();
    let first_norms: Vec<SegmentNorms<'_, '_>> = vec![Some(&first)];
    let one = IndexSearcher::new(&segments[..1], &first_norms).unwrap();

    let (mut cases, mut errors, mut failures) = (0, 0, Vec::new());
    let mut kinds: HashMap<String, usize> = HashMap::new();
    for line in text.lines() {
        let [kind, spec, want] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("bad line {line}");
        };
        cases += 1;
        let (join_spec, word) = match spec.rsplit_once('|') {
            Some((j, w)) if kind == "bool" => (j, Some(w)),
            _ => (spec, None),
        };
        *kinds
            .entry(join_spec.split('(').next().unwrap().to_string())
            .or_default() += 1;
        let on = if kind == "one" { &one } else { &searcher };
        let got = build(join_spec, on, &gj).and_then(|join| match word {
            None => {
                let hits = search(on, join.clone(), 100_000)?;
                // `count` runs the join without scores.
                let count = on.count(&BooleanQuery {
                    must: vec![join],
                    ..Default::default()
                })?;
                assert_eq!(count, hits.len() as u64, "count of {spec}");
                Ok(hits)
            }
            Some(w) => {
                let q = BooleanQuery {
                    must: vec![Clause::Boost(Box::new(BoostQuery::new(join, 2.0)))],
                    filter: vec![term("type", "to")],
                    should: vec![term("body", w)],
                    ..Default::default()
                };
                Ok(searcher
                    .search(&q, 10)?
                    .score_docs
                    .iter()
                    .map(|h| (h.doc, h.score.to_bits()))
                    .collect())
            }
        });
        match (want.starts_with("ERR "), got) {
            (true, Err(_)) => errors += 1,
            (true, Ok(got)) => failures.push(format!("{line}\n  Lucene threw; got {got:?}")),
            (false, Err(e)) => failures.push(format!("{line}\n  error {e}")),
            (false, Ok(got)) => {
                let want = scored_hits(want);
                if got != want {
                    failures.push(format!("{kind}\t{spec}\n  want {want:?}\n  got  {got:?}"));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {cases} searches differ from Lucene:\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert!(cases >= 800, "{cases} searches");
    assert!(errors >= 4, "{errors} expected errors");
    assert!(kinds.get("gord1").copied().unwrap_or(0) >= 25, "{kinds:?}");
    for k in ["terms", "num", "gord"] {
        assert!(kinds.get(k).copied().unwrap_or(0) >= 100, "{k}: {kinds:?}");
    }
}

/// The paths the recorded searches do not reach: explanations, the doc-values
/// getters' refusals and singletons, the term-set enum over a real terms
/// enum, the leaf collector's segment walk, and misuse of the to-fields.
#[test]
fn query_time_join_edges() {
    use lucene_search::join::seeking_term_set_terms_enum;
    use lucene_search::leaf_collector::{search_segments, SegmentCollector};
    use lucene_search::multi_segment::OpenSegment;
    use lucene_search::reader::doc_values::{
        get_numeric, get_sorted, get_sorted_numeric, get_sorted_set,
    };
    use lucene_search::reader::{LeafReader, TermsEnum};

    let dir = data();
    let reader = DirectoryReader::open(&FsDirectory::open(dir.join("index"))).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let segments = opened.as_open_segments();
    let owned = reader.field_norms_by_field(&["body".to_string()]).unwrap();
    let norms: Vec<SegmentNorms<'_, '_>> = owned.iter().map(Some).collect();
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let from = term("type", "from");
    let all = |c: Clause| BooleanQuery {
        must: vec![c],
        ..Default::default()
    };

    // `explain` gives the score a search gives.
    for (join, desc) in [
        (
            create_join_query("fkm", true, "pkm", &from, &searcher, ScoreMode::Max).unwrap(),
            "Score based on join value k",
        ),
        (
            create_numeric_join_query(
                "nfk",
                false,
                "npl",
                NumericType::Long,
                &from,
                &searcher,
                ScoreMode::Total,
            )
            .unwrap(),
            "A match",
        ),
    ] {
        let hits = search(&searcher, join.clone(), 5).unwrap();
        assert!(!hits.is_empty());
        for (doc, bits) in hits {
            let e = searcher.explain(&all(join.clone()), doc).unwrap();
            assert_eq!(e.value.to_bits(), bits, "{e:?}");
            assert!(e.description.starts_with(desc), "{e:?}");
        }
        // Boosted, too: the points join scores without the boost.
        let boosted: Clause = BoostQuery::new(join.clone(), 3.0).into();
        for (doc, bits) in search(&searcher, boosted.clone(), 5).unwrap() {
            let e = searcher.explain(&all(boosted.clone()), doc).unwrap();
            assert_eq!(e.value.to_bits(), bits, "{e:?}");
        }
        let nothing: Clause = BoostQuery::new(join.clone(), 0.0).into();
        for (_, bits) in search(&searcher, nothing, 5).unwrap() {
            assert_eq!(bits, 0);
        }
        // A from document is never a match.
        let f = search(&searcher, term("type", "from"), 1).unwrap()[0].0;
        let miss = searcher.explain(&all(join.clone()), f).unwrap();
        assert!(!miss.matched, "{miss:?}");
    }
    // A to-field no segment has.
    for join in [
        create_join_query("fk", false, "nofield", &from, &searcher, ScoreMode::Avg).unwrap(),
        create_numeric_join_query(
            "nfk",
            false,
            "nofield",
            NumericType::Long,
            &from,
            &searcher,
            ScoreMode::Avg,
        )
        .unwrap(),
    ] {
        assert!(search(&searcher, join.clone(), 10).unwrap().is_empty());
        assert!(!searcher.explain(&all(join), 0).unwrap().matched);
    }
    let gord = create_global_ordinals_join_query(
        "gj",
        &from,
        &term("type", "to"),
        &searcher,
        ScoreMode::Max,
        Some(ordinal_map(&searcher, "gj").unwrap()),
        0,
        i32::MAX,
    )
    .unwrap();
    let hits = search(&searcher, gord.clone(), 10).unwrap();
    assert!(!hits.is_empty());
    for &(doc, score) in &hits {
        let e = searcher.explain(&all(gord.clone()), doc).unwrap();
        assert!(
            e.matched && e.value.to_bits() == score,
            "{doc}: {e:?}, not {score}"
        );
    }
    let miss = (0..).find(|d| hits.iter().all(|h| h.0 != *d)).unwrap();
    assert!(!searcher.explain(&all(gord), miss).unwrap().matched);

    // The to-field must be one-dimensional points of the type's width.
    for (to, ty) in [("pk", NumericType::Long), ("npl", NumericType::Int)] {
        let join =
            create_numeric_join_query("nfk", false, to, ty, &from, &searcher, ScoreMode::Max)
                .unwrap();
        let err = search(&searcher, join, 10).unwrap_err().to_string();
        assert!(err.contains("was indexed with"), "{err}");
    }
    // An empty from side.
    let none = create_join_query(
        "fk",
        false,
        "pk",
        &term("body", "nosuchword"),
        &searcher,
        ScoreMode::None,
    )
    .unwrap();
    assert!(search(&searcher, none, 10).unwrap().is_empty());
    // No segments, and a single segment without the join field.
    let empty = IndexSearcher::new(&[], &[]).unwrap();
    let q = create_global_ordinals_join_query(
        "gj",
        &from,
        &from,
        &empty,
        ScoreMode::None,
        None,
        0,
        i32::MAX,
    )
    .unwrap();
    assert!(matches!(q, Clause::MatchNoDocs(_)));
    let one = IndexSearcher::new(&segments[..1], &norms[..1]).unwrap();
    let q =
        create_global_ordinals_join_query("nope", &from, &from, &one, ScoreMode::Avg, None, 0, 9)
            .unwrap();
    assert!(matches!(q, Clause::MatchNoDocs(_)));

    // A to-query that visits few documents takes Java's per-document
    // ordinal lookup; it finds what the full join finds, with the same
    // score bits.
    for mode in [ScoreMode::None, ScoreMode::Max, ScoreMode::Avg] {
        let map = Some(ordinal_map(&searcher, "gj").unwrap());
        let gord = |to: &Clause| {
            create_global_ordinals_join_query(
                "gj",
                &from,
                to,
                &searcher,
                mode,
                map.clone(),
                0,
                i32::MAX,
            )
            .unwrap()
        };
        let full: HashMap<i32, u32> = search(&searcher, gord(&term("type", "to")), 1000)
            .unwrap()
            .into_iter()
            .collect();
        let mut seen = 0;
        for id in 0..400 {
            let one = term("id", &format!("t{id}"));
            let Some(&(doc, _)) = search(&searcher, one.clone(), 1).unwrap().first() else {
                continue;
            };
            let to = Clause::Boolean(Box::new(BooleanQuery {
                filter: vec![term("type", "to")],
                must: vec![one],
                ..Default::default()
            }));
            let hits = search(&searcher, gord(&to), 10).unwrap();
            match full.get(&doc) {
                Some(&bits) => {
                    assert_eq!(hits, vec![(doc, bits)], "{mode:?} t{id}");
                    seen += 1;
                }
                None => assert!(hits.is_empty(), "{mode:?} t{id}"),
            }
        }
        assert!(seen > 10, "{seen}");
    }
    // A to-query without a scorer in any segment.
    for mode in [ScoreMode::None, ScoreMode::Max] {
        let q = create_global_ordinals_join_query(
            "gj",
            &from,
            &term("body", "nosuchword"),
            &searcher,
            mode,
            Some(ordinal_map(&searcher, "gj").unwrap()),
            0,
            i32::MAX,
        )
        .unwrap();
        assert!(search(&searcher, q, 10).unwrap().is_empty());
    }
    // A global-ordinals join run over a reader it was not built for: the
    // segments are not the ordinal map's (Java's `IllegalStateException`),
    // and with scores a segment without the join field matches nothing.
    {
        let other_dir = data().join("../block_join/index");
        let other = DirectoryReader::open(&FsDirectory::open(other_dir)).unwrap();
        let other_opened = other.open_segments().unwrap();
        let other_segments = other_opened.as_open_segments();
        let other_norms: Vec<SegmentNorms<'_, '_>> = other_segments.iter().map(|_| None).collect();
        let foreign = IndexSearcher::new(&other_segments, &other_norms).unwrap();
        let map = Some(ordinal_map(&searcher, "gj").unwrap());
        let match_all = Clause::MatchAllDocs(MatchAllDocsQuery::new(0));
        let q = create_global_ordinals_join_query(
            "gj",
            &from,
            &match_all,
            &searcher,
            ScoreMode::None,
            map.clone(),
            0,
            i32::MAX,
        )
        .unwrap();
        let err = search(&foreign, q, 10).unwrap_err().to_string();
        assert!(err.contains("different index reader"), "{err}");
        let q = create_global_ordinals_join_query(
            "gj",
            &from,
            &match_all,
            &searcher,
            ScoreMode::Max,
            map,
            0,
            i32::MAX,
        )
        .unwrap();
        assert!(search(&foreign, q, 10).unwrap().is_empty());
    }
    // A query built over one segment (so with no ordinal map) and run over
    // the whole reader: the other segments' ordinals are not the first's,
    // and reading them as its own would answer with wrong hits.
    {
        let one = IndexSearcher::new(&segments[..1], &norms[..1]).unwrap();
        let match_all = Clause::MatchAllDocs(MatchAllDocsQuery::new(0));
        for mode in [ScoreMode::None, ScoreMode::Max] {
            let q = create_global_ordinals_join_query(
                "gj",
                &from,
                &match_all,
                &one,
                mode,
                None,
                0,
                i32::MAX,
            )
            .unwrap();
            assert!(!search(&one, q.clone(), 10).unwrap().is_empty(), "{mode:?}");
            let err = search(&searcher, q, 10).unwrap_err().to_string();
            assert!(err.contains("different index reader"), "{mode:?}: {err}");
        }
    }
    // A scoring numeric join over segments whose points were not opened.
    {
        let unopened = reader.open_segments().unwrap();
        let bare = unopened.as_open_segments();
        let bare_searcher = IndexSearcher::new(&bare, &norms).unwrap();
        let join = create_numeric_join_query(
            "nfk",
            false,
            "npl",
            NumericType::Long,
            &from,
            &bare_searcher,
            ScoreMode::Max,
        )
        .unwrap();
        assert!(search(&bare_searcher, join, 10).is_err());
    }

    // The doc-values getters.
    let seg = &reader.segment_readers()[0];
    let msg = |r: lucene_search::Result<()>| r.unwrap_err().to_string();
    assert!(msg(get_sorted(seg, "nfk").map(|_| ()))
        .contains("unexpected docvalues type NUMERIC for field 'nfk' (expected=SORTED). Re-index"));
    assert!(msg(get_sorted_set(seg, "nfk").map(|_| ()))
        .contains("(expected one of [SORTED, SORTED_SET])"));
    assert!(msg(get_numeric(seg, "fk").map(|_| ())).contains("(expected=NUMERIC)"));
    assert!(msg(get_sorted_numeric(seg, "fk").map(|_| ()))
        .contains("(expected one of [SORTED_NUMERIC, NUMERIC])"));
    assert!(msg(get_sorted(seg, "body").map(|_| ())).contains("type NONE"));
    let mut empty = get_sorted(seg, "nosuchfield").unwrap();
    assert_eq!(empty.next_doc().unwrap(), i32::MAX);
    let mut single = get_sorted(seg, "fk").unwrap();
    let mut set = get_sorted_set(seg, "fk").unwrap();
    assert_eq!(set.value_count(), i64::from(single.value_count()));
    let mut docs = 0;
    while set.next_doc().unwrap() != i32::MAX {
        let doc = set.doc_id();
        assert!(single.advance_exact(doc).unwrap());
        assert_eq!(set.doc_value_count(), 1);
        let ord = set.next_ord().unwrap();
        assert_eq!(ord, i64::from(single.ord_value()));
        assert!(set.next_ord().is_err(), "one ordinal per document");
        assert_eq!(
            set.lookup_ord(ord).unwrap(),
            single.lookup_ord(single.ord_value()).unwrap()
        );
        docs += 1;
    }
    assert!(docs > 0 && set.cost() > 0);
    assert!(set.advance(0).unwrap() == i32::MAX);
    assert!(set.lookup_ord(i64::MAX).is_err());
    let mut set = get_sorted_set(seg, "fk").unwrap();
    let first = set.advance(0).unwrap();
    assert!(set.advance_exact(first).unwrap());
    let mut num = get_numeric(seg, "nfk").unwrap();
    let mut sn = get_sorted_numeric(seg, "nfk").unwrap();
    let mut first = true;
    while sn.next_doc().unwrap() != i32::MAX {
        let doc = sn.doc_id();
        assert!(num.advance_exact(doc).unwrap());
        assert_eq!(sn.doc_value_count(), 1);
        assert_eq!(sn.next_value().unwrap(), num.long_value());
        assert!(sn.next_value().is_err());
        if first {
            first = false;
            let mut again = get_sorted_numeric(seg, "nfk").unwrap();
            assert_eq!(again.advance(doc).unwrap(), doc);
            assert!(again.advance_exact(doc).unwrap());
            assert!(again.cost() > 0);
        }
    }

    // `SeekingTermSetTermsEnum` over the segment's terms of `pk`.
    let terms = seg.terms("pk").unwrap().unwrap();
    let want: Vec<Vec<u8>> = ["k1", "k10", "k5", "k99", "zz"]
        .iter()
        .map(|t| t.as_bytes().to_vec())
        .collect();
    let mut it = seeking_term_set_terms_enum(terms.iterator().unwrap(), want.clone().into());
    let mut found = Vec::new();
    while let Some(t) = it.next().unwrap() {
        found.push(t.to_vec());
        assert!(it.doc_freq().unwrap() > 0);
    }
    let mut present = Vec::new();
    let mut all_terms = terms.iterator().unwrap();
    while let Some(t) = all_terms.next().unwrap() {
        if want.iter().any(|w| w.as_slice() == t) {
            present.push(t.to_vec());
        }
    }
    assert_eq!(found, present);
    assert!(!found.is_empty());

    // The leaf collector enters and finishes every segment, matching or not,
    // and stops at the first error.
    struct Walk {
        entered: Vec<usize>,
        finished: usize,
        docs: usize,
        fail_at: Option<usize>,
    }
    impl<'a> SegmentCollector<'a> for Walk {
        fn score_mode(&self) -> lucene_search::collector::ScoreMode {
            lucene_search::collector::ScoreMode::CompleteNoScores
        }
        fn set_next_reader(
            &mut self,
            ord: usize,
            _leaf: &OpenSegment<'a>,
        ) -> lucene_search::Result<()> {
            self.entered.push(ord);
            Ok(())
        }
        fn collect(&mut self, _doc: i32, _score: f32) -> lucene_search::Result<()> {
            self.docs += 1;
            if Some(self.docs) == self.fail_at {
                return Err(lucene_search::Error::IllegalState("stop".into()));
            }
            Ok(())
        }
        fn finish(&mut self) -> lucene_search::Result<()> {
            self.finished += 1;
            Ok(())
        }
    }
    let mut w = Walk {
        entered: Vec::new(),
        finished: 0,
        docs: 0,
        fail_at: None,
    };
    search_segments(&searcher, &all(term("id", "f0")), &mut w).unwrap();
    assert_eq!(w.entered, vec![0, 1, 2, 3]);
    assert_eq!(w.finished, 4);
    assert!(w.docs <= 1);
    let mut w = Walk {
        entered: Vec::new(),
        finished: 0,
        docs: 0,
        fail_at: Some(3),
    };
    assert!(search_segments(&searcher, &all(from.clone()), &mut w).is_err());

    // A collector per slice, each walking its own slice's segments.
    let mut sliced = IndexSearcher::new(&segments, &norms).unwrap();
    sliced.set_slices(vec![vec![2, 0], vec![3, 1]]).unwrap();
    let walks = lucene_search::leaf_collector::search_slices(&sliced, &all(from.clone()), || {
        Ok(Walk {
            entered: Vec::new(),
            finished: 0,
            docs: 0,
            fail_at: None,
        })
    })
    .unwrap();
    assert_eq!(walks.len(), 2);
    assert_eq!(walks[0].entered, vec![0, 2]);
    assert_eq!(walks[1].entered, vec![1, 3]);
    let total: usize = walks.iter().map(|w| w.docs).sum();
    assert_eq!(total as u64, searcher.count(&all(from.clone())).unwrap());
    // The concurrent form hands back the same collectors in slice order.
    let concurrent = lucene_search::leaf_collector::search_slices_concurrent(
        &sliced,
        &all(from.clone()),
        || {
            Ok(Walk {
                entered: Vec::new(),
                finished: 0,
                docs: 0,
                fail_at: None,
            })
        },
    )
    .unwrap();
    assert_eq!(
        concurrent
            .iter()
            .map(|w| (w.entered.clone(), w.docs))
            .collect::<Vec<_>>(),
        walks
            .iter()
            .map(|w| (w.entered.clone(), w.docs))
            .collect::<Vec<_>>()
    );
    let mut w = Walk {
        entered: Vec::new(),
        finished: 0,
        docs: 0,
        fail_at: None,
    };
    assert!(
        lucene_search::leaf_collector::search_slice(&searcher, &all(from), &[9], &mut w).is_err()
    );
    let none = sliced.set_slices(Vec::new());
    assert!(none.is_ok());
    let walks = lucene_search::leaf_collector::search_slices(&sliced, &all(term("x", "y")), || {
        Ok(Walk {
            entered: Vec::new(),
            finished: 0,
            docs: 0,
            fail_at: None,
        })
    })
    .unwrap();
    assert_eq!(walks.len(), 1, "no slices: one empty collector");
    let walks = lucene_search::leaf_collector::search_slices_concurrent(
        &sliced,
        &all(term("x", "y")),
        || {
            Ok(Walk {
                entered: Vec::new(),
                finished: 0,
                docs: 0,
                fail_at: None,
            })
        },
    )
    .unwrap();
    assert_eq!(walks.len(), 1, "no slices: one empty collector");
}

/// OpenSearch's `has_child`/`has_parent` as the plugin hands them over: every
/// recorded global-ordinal join, as a [`LateJoinQuery`] inside a boolean,
/// resolved against the searcher with the reader's cached global ordinals
/// ([`resolve_late_joins`]) -- the same hits with the same score bits as
/// Lucene's `JoinUtil.createJoinQuery`, also as a boosted clause beside
/// another.
#[test]
fn late_joins_resolve_to_lucenes_joins() {
    use lucene_search::extended_query::ExtendedQuery;
    use lucene_search::join::{resolve_late_joins, LateJoinQuery};
    let dir = data();
    let Ok(text) = std::fs::read_to_string(dir.join("searches.tsv")) else {
        panic!("run scripts/gen-fixtures.sh --only GenQueryTimeJoin");
    };
    let reader = DirectoryReader::open(&FsDirectory::open(dir.join("index"))).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let segments = opened.as_open_segments();
    let owned = reader.field_norms_by_field(&["body".to_string()]).unwrap();
    let norms: Vec<SegmentNorms<'_, '_>> = owned
        .iter()
        .map(|m: &HashMap<String, FieldNorms<'_>>| Some(m))
        .collect();
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let ords = |field: &str| -> lucene_search::Result<Option<Arc<OrdinalMap>>> {
        Ok(Some(reader.global_ords(field)?.ordinal_map()))
    };
    let mut checked = 0;
    for line in text.lines() {
        let [kind, spec, want] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("bad line {line}");
        };
        if kind != "all" || !spec.starts_with("gord(") || want.starts_with("ERR ") {
            continue;
        }
        let inner = spec["gord(".len()..].strip_suffix(')').unwrap();
        let mut parts = inner.splitn(4, ',');
        let mut next = || parts.next().unwrap();
        let (m, min, max) = (
            mode(next()),
            next().parse().unwrap(),
            next().parse().unwrap(),
        );
        let mut p = Parser { s: next(), at: 0 };
        let from = p.query();
        p.eat(b',');
        let to = p.query();
        let late = Clause::Extended(Box::new(ExtendedQuery::LateJoin(LateJoinQuery {
            scope_prefix: None,
            join_field: "gj".into(),
            from_query: Box::new(from),
            to_query: Box::new(to),
            score_mode: m,
            min,
            max,
        })));
        let query = BooleanQuery {
            must: vec![late.clone()],
            ..Default::default()
        };
        let resolved = resolve_late_joins(&query, &searcher, &ords)
            .unwrap()
            .expect("a join to resolve");
        let got: Vec<(i32, u32)> = searcher
            .search(&resolved, 100_000)
            .unwrap()
            .score_docs
            .iter()
            .map(|h| (h.doc, h.score.to_bits()))
            .collect();
        assert_eq!(got, scored_hits(want), "{spec}");
        // Boosted beside a term: still resolved where it sits.
        let beside = BooleanQuery {
            should: vec![
                Clause::Boost(Box::new(BoostQuery::new(late, 2.0))),
                term("body", "a"),
            ],
            ..Default::default()
        };
        let resolved = resolve_late_joins(&beside, &searcher, &ords)
            .unwrap()
            .unwrap();
        assert!(!lucene_search::join::has_late_joins(&resolved), "{spec}");
        checked += 1;
    }
    assert!(checked >= 50, "{checked} joins");
}

fn scoped_query(prefix: Option<&[u8]>, mode: ScoreMode, min: i32, max: i32) -> BooleanQuery {
    use lucene_search::extended_query::ExtendedQuery;
    use lucene_search::join::LateJoinQuery;
    let join = LateJoinQuery {
        scope_prefix: prefix.map(<[u8]>::to_vec),
        join_field: "gj".into(),
        from_query: Box::new(term("type", "from")),
        to_query: Box::new(term("type", "to")),
        score_mode: mode,
        min,
        max,
    };
    BooleanQuery {
        must: vec![Clause::Extended(Box::new(ExtendedQuery::LateJoin(join)))],
        ..Default::default()
    }
}

#[test]
fn scoped_joins_match_filtered_global_hits() {
    use lucene_search::join::{resolve_late_joins, resolve_reader_joins};
    use lucene_search::reader::doc_values::get_sorted;
    let reader = DirectoryReader::open(&FsDirectory::open(data().join("index"))).unwrap();
    let opened = reader.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    let mut keys = HashMap::new();
    for leaf in &leaves {
        let mut col = get_sorted(leaf.reader.unwrap(), "gj").unwrap();
        while col.next_doc().unwrap() != i32::MAX {
            let ord = col.ord_value();
            keys.insert(leaf.doc_base + col.doc_id(), col.lookup_ord(ord).unwrap());
        }
    }
    let mut matched = 0;
    for segs in [&leaves[..], &leaves[..1]] {
        let norms = vec![None; segs.len()];
        let s = IndexSearcher::new(segs, &norms).unwrap();
        let run = |q: &BooleanQuery| {
            let resolved = if segs.len() == leaves.len() {
                resolve_reader_joins(q, &s, &reader)
            } else {
                resolve_late_joins(q, &s, &|_| panic!("full map"))
            }
            .unwrap()
            .unwrap();
            s.search(&resolved, 100000)
                .unwrap()
                .score_docs
                .into_iter()
                .map(|h| (h.doc, h.score.to_bits()))
                .collect::<Vec<_>>()
        };
        for mode in [
            ScoreMode::None,
            ScoreMode::Avg,
            ScoreMode::Min,
            ScoreMode::Max,
            ScoreMode::Total,
        ] {
            for (min, max) in [(0, i32::MAX), (2, 3)] {
                let all = run(&scoped_query(None, mode, min, max));
                for prefix in [b"k1".as_slice(), b"k", b"k9", b"a", b"z"] {
                    let expected = all
                        .iter()
                        .copied()
                        .filter(|(doc, _)| keys[doc].starts_with(prefix))
                        .collect::<Vec<_>>();
                    let q = scoped_query(Some(prefix), mode, min, max);
                    assert_eq!(run(&q), expected);
                    assert_eq!(run(&q), expected);
                    if prefix == b"k1" {
                        matched += expected.len()
                    }
                }
            }
        }
        assert!(resolve_reader_joins(
            &scoped_query(Some(b""), ScoreMode::None, 0, 10),
            &s,
            &reader
        )
        .is_err());
    }
    assert!(matched > 0);
}

#[test]
#[ignore = "release microbenchmark, run with --ignored --nocapture"]
fn scoped_join_benchmark() {
    use lucene_search::join::{resolve_late_joins, resolve_reader_joins};
    let reader = DirectoryReader::open(&FsDirectory::open(data().join("index"))).unwrap();
    let opened = reader.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    let norms = vec![None; leaves.len()];
    let s = IndexSearcher::new(&leaves, &norms).unwrap();
    let mut filtered = scoped_query(None, ScoreMode::Avg, 0, i32::MAX);
    // GenQueryTimeJoin.to indexes the same key in pk and gj.
    filtered
        .filter
        .push(lucene_search::query::PrefixQuery::new("pk", b"k1".to_vec()).into());
    let scoped = |p| scoped_query(p, ScoreMode::Avg, 0, i32::MAX);
    let hits = |q| {
        s.search(
            &resolve_reader_joins(q, &s, &reader).unwrap().unwrap(),
            100000,
        )
        .unwrap()
        .score_docs
        .into_iter()
        .map(|d| (d.doc, d.score.to_bits()))
        .collect::<Vec<_>>()
    };
    assert_eq!(hits(&filtered), hits(&scoped(Some(b"k1"))));
    for (label, q) in [
        ("full", scoped(None)),
        ("full + pk filter", filtered),
        ("k1", scoped(Some(b"k1"))),
        ("k", scoped(Some(b"k"))),
    ] {
        let before = lucene_search::ordinal_map::held_bytes();
        let resolved = resolve_late_joins(&q, &s, &|f| ordinal_map(&s, f).map(Some))
            .unwrap()
            .unwrap();
        println!(
            "{label} ordinal array bytes {}",
            lucene_search::ordinal_map::held_bytes() - before
        );
        drop(resolved);
        for cached in [false, true] {
            let run = || {
                let query = if cached {
                    resolve_reader_joins(&q, &s, &reader)
                } else {
                    resolve_late_joins(&q, &s, &|f| ordinal_map(&s, f).map(Some))
                }
                .unwrap()
                .unwrap();
                std::hint::black_box(s.search(&query, 10).unwrap());
            };
            run();
            let mut times = Vec::new();
            for _ in 0..9 {
                let start = std::time::Instant::now();
                for _ in 0..200 {
                    run()
                }
                times.push(start.elapsed() / 200);
            }
            times.sort();
            println!("{label} cached {cached} median {:?}", times[4]);
        }
    }
}

#[test]
fn scoped_join_identity_and_cancellation() {
    use lucene_search::join::resolve_reader_joins;
    use lucene_search::reader::exitable::QueryTimeout;
    use std::sync::atomic::{AtomicUsize, Ordering};
    #[derive(Debug)]
    struct AfterFirstCheck(AtomicUsize);
    impl QueryTimeout for AfterFirstCheck {
        fn should_exit(&self) -> bool {
            self.0.fetch_add(1, Ordering::Relaxed) > 0
        }
    }
    let reader = DirectoryReader::open(&FsDirectory::open(data().join("index"))).unwrap();
    let opened = reader.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    let norms = vec![None; leaves.len()];
    let mut s = IndexSearcher::new(&leaves, &norms).unwrap();
    let q = |p: &[u8]| scoped_query(Some(p), ScoreMode::None, 0, i32::MAX);
    let a = resolve_reader_joins(&q(b"k8"), &s, &reader)
        .unwrap()
        .unwrap();
    let b = resolve_reader_joins(&q(b"k9"), &s, &reader)
        .unwrap()
        .unwrap();
    assert_ne!(a.must, b.must);
    let other = DirectoryReader::open(&FsDirectory::open(data().join("index"))).unwrap();
    assert!(resolve_reader_joins(&q(b"k9"), &s, &other).is_err());
    s.set_timeout(Some(Arc::new(AfterFirstCheck(AtomicUsize::new(0)))));
    assert!(matches!(
        resolve_reader_joins(&q(b"k9"), &s, &reader),
        Err(lucene_search::Error::ExitingReader(_))
    ));
}

#[test]
fn reader_joins_reject_reordered_leaves() {
    use lucene_search::join::resolve_reader_joins;
    let reader = DirectoryReader::open(&FsDirectory::open(data().join("index"))).unwrap();
    let opened = reader.open_segments().unwrap();
    let mut leaves = opened.as_open_segments();
    assert!(leaves.len() > 1);
    leaves.reverse();
    let norms = vec![None; leaves.len()];
    let s = IndexSearcher::new(&leaves, &norms).unwrap();
    for prefix in [None, Some(b"k1".as_slice())] {
        let q = scoped_query(prefix, ScoreMode::None, 0, i32::MAX);
        assert!(matches!(
            resolve_reader_joins(&q, &s, &reader),
            Err(lucene_search::Error::IllegalArgument(message)) if message.contains("reader mismatch")
        ));
    }
}

#[test]
fn scoped_join_timeout_is_local_to_the_collection() {
    use lucene_search::join::resolve_reader_joins;
    use lucene_search::reader::exitable::QueryTimeout;
    use std::sync::atomic::{AtomicUsize, Ordering};

    // On a warm map the first poll is the cache lookup. Interrupt one
    // collection window only, so polling again cannot detect the lost hits.
    #[derive(Debug)]
    struct Once(AtomicUsize);
    impl QueryTimeout for Once {
        fn should_exit(&self) -> bool {
            self.0.fetch_add(1, Ordering::Relaxed) == 1
        }
    }

    let reader = DirectoryReader::open(&FsDirectory::open(data().join("index"))).unwrap();
    let opened = reader.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    let norms = vec![None; leaves.len()];
    let fresh = IndexSearcher::new(&leaves, &norms).unwrap();
    let mut reused = IndexSearcher::new(&leaves, &norms).unwrap();
    for mode in [ScoreMode::None, ScoreMode::Avg] {
        let q = scoped_query(Some(b"k1"), mode, 0, i32::MAX);
        let hits = |s: &IndexSearcher<'_, '_>| {
            let resolved = resolve_reader_joins(&q, s, &reader).unwrap().unwrap();
            s.search(&resolved, 100_000)
                .unwrap()
                .score_docs
                .into_iter()
                .map(|h| (h.doc, h.score.to_bits()))
                .collect::<Vec<_>>()
        };
        let expected = hits(&fresh);
        assert!(!expected.is_empty());
        reused.set_timeout(Some(Arc::new(Once(AtomicUsize::new(0)))));
        assert!(matches!(
            resolve_reader_joins(&q, &reused, &reader),
            Err(lucene_search::Error::ExitingReader(_))
        ));
        assert!(reused.timed_out());
        reused.set_timeout(None);
        assert_eq!(hits(&reused), expected);
        assert!(reused.timed_out());
        reused.set_timeout(Some(Arc::new(Once(AtomicUsize::new(2)))));
        assert_eq!(hits(&reused), expected);
    }
}

#[test]
fn scoped_join_rejects_interrupted_nested_collection() {
    use lucene_search::extended_query::ExtendedQuery;
    use lucene_search::join::resolve_reader_joins;
    use lucene_search::reader::exitable::QueryTimeout;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[derive(Debug)]
    struct FirstPoll(AtomicBool);
    impl QueryTimeout for FirstPoll {
        fn should_exit(&self) -> bool {
            self.0.swap(false, Ordering::Relaxed)
        }
    }

    let reader = DirectoryReader::open(&FsDirectory::open(data().join("index"))).unwrap();
    let opened = reader.open_segments().unwrap();
    let leaves = opened.as_open_segments();
    let norms = vec![None; leaves.len()];
    let mut s = IndexSearcher::new(&leaves, &norms).unwrap();
    let mut outer = scoped_query(Some(b"k1"), ScoreMode::Avg, 0, 3);
    let Clause::Extended(e) = &mut outer.must[0] else {
        unreachable!()
    };
    let ExtendedQuery::LateJoin(join) = e.as_mut() else {
        unreachable!()
    };
    *join.from_query = scoped_query(None, ScoreMode::None, 0, i32::MAX)
        .must
        .remove(0);
    s.set_timeout(Some(Arc::new(FirstPoll(AtomicBool::new(true)))));
    assert!(matches!(
        resolve_reader_joins(&outer, &s, &reader),
        Err(lucene_search::Error::ExitingReader(_))
    ));
    assert!(s.timed_out());
}
