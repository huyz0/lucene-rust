//! The index against a model that keeps every version in a list: random
//! commits, seals, merges, restarts and snapshots, every answer compared with one
//! worked out by hand over the model.
#![allow(clippy::arithmetic_side_effects)]

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use lucene_codecs::field_infos::{
    DocValuesSkipIndexType, DocValuesType, FieldInfo, IndexOptions, VectorEncoding,
    VectorSimilarityFunction,
};
use lucene_codecs::stored_fields::{FieldValue, StoredField};
use lucene_index::index_writer::{IndexWriter, InvertedField, InvertedTerms};
use lucene_index::segment_info::IndexSortField;
use lucene_mvcc::{
    Change, Counts, Document, Error, Hit, KeyRange, OpenOptions, Schema, SegmentStats, Snapshot,
    SortKey, VersionedIndex,
};
use lucene_search::directory_reader::SegmentReader;
use lucene_search::extended_query::{
    DocAndScoreQuery, NumericDocValuesRangeQuery, PointInSetQuery, PointRangeQuery,
};
use lucene_search::knn_search::KnnTarget;
use lucene_search::points_query::pack_i64;
use lucene_search::query::{
    BooleanQuery, BoostQuery, Clause, ConstantScoreQuery, DisjunctionMaxQuery, FuzzyQuery,
    PhraseQuery, PointsRangeQuery, PrefixQuery, RegexpQuery, TermQuery, WildcardQuery,
};
use lucene_search::reader::{DocValuesIterator, LeafReader};
use lucene_search::similarities::Bm25Similarity;
use lucene_store::byte_buffers_directory::ByteBuffersDirectory;
use lucene_store::data_output::DataOutput;
use lucene_store::directory::Directory;
use lucene_store::index_output::FsIndexOutput;

const WORDS: u64 = 12;
const KEYS: u64 = 60;

struct Rng(u64);

impl Rng {
    fn next(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// A row: its words, its tags, its numbers, its place and its vector when it
/// has them.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    body: Vec<String>,
    /// Up to three of them.
    tags: BTreeSet<String>,
    /// Up to two of them.
    numbers: Vec<i64>,
    place: Option<[u32; 2]>,
    vector: Option<Vec<f32>>,
}

impl Row {
    fn random(rng: &mut Rng) -> Self {
        let body = (0..1 + rng.next(12))
            .map(|_| format!("w{}", rng.next(WORDS) * rng.next(WORDS) / WORDS))
            .collect();
        Row {
            body,
            tags: (0..rng.next(4))
                .map(|_| format!("t{}", rng.next(3)))
                .collect(),
            numbers: (0..rng.next(3)).map(|_| number(rng)).collect(),
            place: (rng.next(3) > 0).then(|| [rng.next(10) as u32, rng.next(10) as u32]),
            vector: (rng.next(4) > 0)
                .then(|| (0..4).map(|_| rng.next(1000) as f32 / 100.0).collect()),
        }
    }

    fn document(&self) -> Document {
        let mut doc = Document::default().with_text(0, &self.body);
        let mut terms = InvertedTerms::new();
        for t in &self.tags {
            terms.push::<&[u8]>(t.as_bytes(), 1, &[], &[], &[]);
        }
        doc.inverted.push(InvertedField {
            field_number: 1,
            terms,
            norm: None,
        });
        for n in &self.numbers {
            doc = doc.with_long(3, *n).with_number(3, *n);
        }
        for (field, values) in COLUMNS.iter().zip(self.columns()).skip(1) {
            for v in values {
                doc = match v {
                    Value::Number(n) => doc.with_number(field.1, n),
                    Value::Bytes(b) => doc.with_bytes(field.1, &b),
                };
            }
        }
        // A set holds each value once, however often it is given.
        for t in self.tags.iter().take(1) {
            doc = doc.with_bytes(8, t.as_bytes());
        }
        doc.points.extend(self.place.map(|p| StoredField {
            field_number: 4,
            value: FieldValue::Binary(packed(p)),
        }));
        match &self.vector {
            Some(v) => doc.with_vector("vec", v.clone()),
            None => doc,
        }
    }
}

/// The fields with doc values, their number and type.
const COLUMNS: [(&str, i32, DocValuesType); 5] = [
    ("num", 3, DocValuesType::SortedNumeric),
    ("rank", 5, DocValuesType::Numeric),
    ("raw", 6, DocValuesType::Binary),
    ("city", 7, DocValuesType::Sorted),
    ("label", 8, DocValuesType::SortedSet),
];

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Value {
    Number(i64),
    Bytes(Vec<u8>),
}

impl Row {
    /// By position in [`COLUMNS`], its values, ascending.
    fn columns(&self) -> [Vec<Value>; 5] {
        let bytes = |s: &String| Value::Bytes(s.clone().into_bytes());
        let mut numbers: Vec<_> = self.numbers.iter().map(|n| Value::Number(*n)).collect();
        numbers.sort();
        [
            numbers.clone(),
            numbers.into_iter().take(1).collect(),
            (!self.tags.is_empty())
                .then(|| bytes(&self.body.join(" ")))
                .into_iter()
                .collect(),
            self.body
                .first()
                .iter()
                .take(self.body.len() % 3)
                .map(|w| bytes(w))
                .collect(),
            self.tags.iter().map(bytes).collect(),
        ]
    }
}

/// `field`'s values in each of `docs`, ascending, of `reader`.
fn values(reader: &SegmentReader, field: &str, of: DocValuesType, docs: &[i32]) -> Vec<Vec<Value>> {
    /// `read` for the documents `values` has, nothing for the others.
    fn each<T: DocValuesIterator + ?Sized>(
        values: Option<Box<T>>,
        docs: &[i32],
        read: impl Fn(&mut T) -> Vec<Value>,
    ) -> Vec<Vec<Value>> {
        let Some(mut values) = values else {
            return vec![Vec::new(); docs.len()];
        };
        let docs = docs.iter();
        docs.map(|doc| match values.advance_exact(*doc).unwrap() {
            true => read(&mut values),
            false => Vec::new(),
        })
        .collect()
    }
    match of {
        DocValuesType::Numeric => each(reader.numeric_doc_values(field).unwrap(), docs, |v| {
            vec![Value::Number(v.long_value())]
        }),
        DocValuesType::SortedNumeric => each(
            reader.sorted_numeric_doc_values(field).unwrap(),
            docs,
            |v| {
                let values = (0..v.doc_value_count()).map(|_| v.next_value().unwrap());
                values.map(Value::Number).collect()
            },
        ),
        DocValuesType::Binary => each(reader.binary_doc_values(field).unwrap(), docs, |v| {
            vec![Value::Bytes(v.binary_value().to_vec())]
        }),
        DocValuesType::Sorted => each(reader.sorted_doc_values(field).unwrap(), docs, |v| {
            vec![Value::Bytes(v.lookup_ord(v.ord_value()).unwrap())]
        }),
        DocValuesType::SortedSet => each(reader.sorted_set_doc_values(field).unwrap(), docs, |v| {
            let ords: Vec<i64> = (0..v.doc_value_count())
                .map(|_| v.next_ord().unwrap())
                .collect();
            let terms = ords.into_iter().map(|o| v.lookup_ord(o).unwrap());
            terms.map(Value::Bytes).collect()
        }),
        DocValuesType::None => unreachable!(),
    }
}

/// What `snapshot`'s columns say of the rows `filter` takes, by key.
fn check_columns(snapshot: &Snapshot, state: &State, rng: &mut Rng) {
    let every: Predicate = Box::new(|_| true);
    let mut asked = vec![(None, every)];
    for (q, matches) in some(cases(rng), 1, rng) {
        asked.push((Some(Clause::Boolean(Box::new(q))), matches));
    }
    for (filter, matches) in asked {
        let fields: Vec<_> = COLUMNS
            .iter()
            .enumerate()
            .filter(|_| rng.next(2) > 0)
            .collect();
        let names: Vec<&str> = fields.iter().map(|(_, f)| f.0).rev().collect();
        let mut seen = BTreeSet::new();
        let mut next = 0;
        for segment in snapshot.columns(&names, filter.as_ref()).unwrap() {
            let reader = segment.reader();
            for info in &reader.field_infos().fields {
                // A field with a skip index in name only would be read as empty.
                let said = info.doc_values_skip_index_type != DocValuesSkipIndexType::None;
                let skipper = reader.doc_values_skip_index(info.number).unwrap();
                assert_eq!(said, skipper.is_some(), "{info:?}");
            }
            let live = segment.live();
            let shown = |doc: i32| live.is_none_or(|l| l.get(doc as usize));
            let docs: Vec<i32> = (0..reader.max_doc).filter(|d| shown(*d)).collect();
            let (first, last) = (docs[0], docs[docs.len() - 1]);
            assert!(segment.doc_base() + first >= next, "out of order");
            next = segment.doc_base() + last + 1;
            assert_eq!(live.is_none(), docs.len() == reader.max_doc as usize);
            let keys = docs.iter().map(|d| snapshot.key(segment.doc_base() + d));
            let keys: Vec<Vec<u8>> = keys.map(|k| k.unwrap()).collect();
            for (i, (name, _, of)) in &fields {
                let want = keys.iter().map(|k| state[k].columns()[*i].clone());
                let got = values(reader, name, *of, &docs);
                assert_eq!(got, want.collect::<Vec<_>>(), "{name} of {keys:?}");
            }
            for key in keys {
                assert!(seen.insert(key), "a key twice");
            }
        }
        let want = state.iter().filter(|(_, r)| matches(r));
        assert_eq!(seen, want.map(|(k, _)| k.clone()).collect(), "{filter:?}");
    }
}

/// A few sorts, by up to three keys, against one of the rows themselves.
fn check_sorted(snapshot: &Snapshot, state: &State, rng: &mut Rng) {
    // Ties go to the document indexed first.
    let mut order = BTreeMap::new();
    for segment in snapshot.columns(&["rank"], None).unwrap() {
        let shown = |d: &i32| segment.live().is_none_or(|l| l.get(*d as usize));
        for doc in (0..segment.reader().max_doc).filter(shown) {
            let doc = segment.doc_base() + doc;
            order.insert(snapshot.key(doc).unwrap(), doc);
        }
    }
    let every: Predicate = Box::new(|_| true);
    let mut asked = vec![(None, every)];
    for (q, matches) in some(cases(rng), 2, rng) {
        asked.push((Some(q), matches));
    }
    for (query, matches) in asked {
        let keys: Vec<SortKey> = (0..rng.next(4))
            .map(|_| match rng.next(6) {
                0 => SortKey::Score,
                _ => SortKey::Field {
                    name: COLUMNS[rng.next(5) as usize].0.into(),
                    descending: rng.next(2) > 0,
                    nulls_first: rng.next(2) > 0,
                },
            })
            .collect();
        let by_score = query.is_some() && keys.contains(&SortKey::Score);
        let scores: BTreeMap<Vec<u8>, f32> = match &query {
            Some(q) if by_score => {
                let hits = snapshot.search(q, 1000).unwrap().into_iter();
                hits.map(|h| (h.key, h.score)).collect()
            }
            _ => BTreeMap::new(),
        };
        let score = |key: &Vec<u8>| scores.get(key).copied().unwrap_or(0.0);
        let mut want: Vec<&Vec<u8>> = state
            .iter()
            .filter(|(_, r)| matches(r))
            .map(|(k, _)| k)
            .collect();
        want.sort_by(|a, b| {
            let mut by = Ordering::Equal;
            for key in &keys {
                by = by.then_with(|| match key {
                    SortKey::Score => score(b).total_cmp(&score(a)),
                    SortKey::Field {
                        name,
                        descending,
                        nulls_first,
                    } => {
                        let at = COLUMNS.iter().position(|c| c.0 == name).unwrap();
                        let value = |k: &Vec<u8>| {
                            let values = state[k].columns()[at].clone();
                            match descending {
                                true => values.into_iter().next_back(),
                                false => values.into_iter().next(),
                            }
                        };
                        match (value(a), value(b)) {
                            (Some(a), Some(b)) if *descending => b.cmp(&a),
                            (Some(a), Some(b)) => a.cmp(&b),
                            (a, b) if *nulls_first => a.is_some().cmp(&b.is_some()),
                            (a, b) => b.is_some().cmp(&a.is_some()),
                        }
                    }
                });
            }
            by.then_with(|| order[*a].cmp(&order[*b]))
        });
        for k in [1 + rng.next(9) as usize, 1000] {
            let hits = snapshot.search_sorted(query.as_ref(), &keys, k).unwrap();
            let got: Vec<&Vec<u8>> = hits.iter().map(|h| &h.key).collect();
            assert_eq!(
                got,
                want[..k.min(want.len())],
                "{k} by {keys:?} of {query:?}"
            );
            assert!(hits.iter().all(|h| h.score == score(&h.key)));
        }
    }
}

fn schema() -> Schema {
    let skipped = DocValuesSkipIndexType::Range;
    let column = |i: usize| {
        let (name, number, of) = COLUMNS[i];
        FieldInfo::new(name, number).with_doc_values(of, DocValuesSkipIndexType::None, -1)
    };
    Schema::new(vec![
        FieldInfo::new("body", 0).with_index_options(IndexOptions::DocsAndFreqsAndPositions),
        FieldInfo::new("tag", 1)
            .with_index_options(IndexOptions::Docs)
            .with_omit_norms(true),
        FieldInfo::new("vec", 2).with_vectors(
            4,
            VectorEncoding::Float32,
            VectorSimilarityFunction::Euclidean,
        ),
        column(0).with_points(1, 1, 8),
        FieldInfo::new("place", 4).with_points(2, 2, 4),
        column(1).with_doc_values(DocValuesType::Numeric, skipped, -1),
        column(2),
        column(3).with_doc_values(DocValuesType::Sorted, skipped, -1),
        column(4),
    ])
    .unwrap()
}

/// Few of them, negative ones and the extremes too.
fn number(rng: &mut Rng) -> i64 {
    match rng.next(20) {
        0 => i64::MIN,
        1 => i64::MAX,
        n => n as i64 - 10,
    }
}

fn packed(place: [u32; 2]) -> Vec<u8> {
    place.iter().flat_map(|c| c.to_be_bytes()).collect()
}

fn term(field: &str, t: &str) -> Clause {
    Clause::Term(TermQuery::new(field, t.as_bytes().to_vec()))
}

type State = BTreeMap<Vec<u8>, Row>;

type Predicate = Box<dyn Fn(&Row) -> bool>;

/// Queries with the predicate each stands for.
type Case = (BooleanQuery, Predicate);

fn cases(rng: &mut Rng) -> Vec<Case> {
    let (a, b) = (format!("w{}", rng.next(8)), format!("w{}", rng.next(8)));
    let tag = format!("t{}", rng.next(3));
    let has = |w: &str| {
        let w = w.to_string();
        move |r: &Row| r.body.contains(&w)
    };
    let mut out: Vec<Case> = Vec::new();
    let mut q = BooleanQuery::new();
    q.should.push(term("body", &a));
    q.should.push(term("body", &b));
    let (ha, hb) = (has(&a), has(&b));
    out.push((q, Box::new(move |r| ha(r) || hb(r))));
    let mut q = BooleanQuery::new();
    q.must.push(term("body", &a));
    q.filter.push(term("tag", &tag));
    q.must_not.push(term("body", &b));
    let (ha, hb, t) = (has(&a), has(&b), tag.clone());
    out.push((q, Box::new(move |r| ha(r) && r.tags.contains(&t) && !hb(r))));
    let mut q = BooleanQuery::new();
    q.must
        .push(Clause::Phrase(PhraseQuery::new("body", [a.as_str(), &b])));
    out.push((
        q,
        Box::new({
            let (a, b) = (a.clone(), b.clone());
            move |r| r.body.windows(2).any(|w| w[0] == a && w[1] == b)
        }),
    ));
    // A field without norms, some documents with several terms, scored.
    let mut q = BooleanQuery::new();
    q.should.push(term("tag", &tag));
    q.should.push(term("body", &a));
    let (ha, t) = (has(&a), tag.clone());
    out.push((q, Box::new(move |r| ha(r) || r.tags.contains(&t))));
    // A term that brings its document frequency, no more than what is hidden.
    let mut q = BooleanQuery::new();
    q.must.push(Clause::Term(
        TermQuery::new("body", a.as_bytes().to_vec()).with_doc_freq(1),
    ));
    out.push((q, Box::new(has(&a))));
    out.extend(range_cases(rng));
    out.extend(pattern_cases(rng));
    let mut q = BooleanQuery::new();
    q.must.push(term("nowhere", "x"));
    q.should.push(PointsRangeQuery::new("nowhere", 0, 9).into());
    out.push((q, Box::new(|_| false)));
    out
}

fn one(clause: Clause) -> BooleanQuery {
    let mut q = BooleanQuery::new();
    q.must.push(clause);
    q
}

/// By number and place, alone and with a word.
fn range_cases(rng: &mut Rng) -> Vec<Case> {
    let mut out: Vec<Case> = Vec::new();
    let (a, b) = (number(rng), number(rng));
    let (lo, hi) = (a.min(b), a.max(b));
    let range = || Clause::PointsRange(PointsRangeQuery::new("num", lo, hi));
    let within = move |r: &Row| r.numbers.iter().any(|n| (lo..=hi).contains(n));
    out.push((one(range()), Box::new(within)));
    let word = format!("w{}", rng.next(8));
    let mut q = one(term("body", &word));
    q.filter.push(range());
    let w = word.clone();
    out.push((q, Box::new(move |r| r.body.contains(&w) && within(r))));
    let mut q = one(term("body", &word));
    q.must_not
        .push(Clause::ConstantScore(Box::new(ConstantScoreQuery::new(
            range(),
            1.0,
        ))));
    out.push((q, Box::new(move |r| r.body.contains(&word) && !within(r))));
    let set = [a, b, 3];
    let points = set.iter().map(|n| pack_i64(*n).to_vec());
    let q = PointInSetQuery::new("num", 1, 8, points).unwrap();
    let mut both = BooleanQuery::new();
    both.should.push(q.into());
    let corner = [rng.next(10) as u32, rng.next(10) as u32];
    let far = corner.map(|c| c + 3);
    let q = PointRangeQuery::new("place", 2, packed(corner), packed(far)).unwrap();
    both.should
        .push(Clause::Boost(Box::new(BoostQuery::new(q, 2.0))));
    out.push((
        both,
        Box::new(move |r| {
            let inside = |p: [u32; 2]| (0..2).all(|i| (corner[i]..=far[i]).contains(&p[i]));
            r.numbers.iter().any(|n| set.contains(n)) || r.place.is_some_and(inside)
        }),
    ));
    out
}

/// By the shape of a word, alone and with a phrase or a word.
fn pattern_cases(rng: &mut Rng) -> Vec<Case> {
    let mut out: Vec<Case> = Vec::new();
    let any = |of: fn(&str) -> bool| move |r: &Row| r.body.iter().any(|w| of(w));
    let q = one(Clause::Prefix(PrefixQuery::new("body", "w1")));
    out.push((q, Box::new(any(|w| w.starts_with("w1")))));
    let word = format!("w{}", rng.next(8));
    let mut q = one(term("body", &word));
    q.must_not
        .push(Clause::Wildcard(WildcardQuery::new("body", "w?0")));
    let ends = any(|w| w.len() == 3 && w.ends_with('0'));
    let w = word.clone();
    out.push((q, Box::new(move |r| r.body.contains(&w) && !ends(r))));
    let mut q = BooleanQuery::new();
    q.should
        .push(Clause::Regexp(RegexpQuery::new("tag", "t[12]")));
    let phrase = [word.as_str(), &word];
    q.should
        .push(Clause::Phrase(PhraseQuery::new("body", phrase)));
    q.should
        .push(Clause::Prefix(PrefixQuery::new("body", "w5")));
    out.push((
        q,
        Box::new(move |r| {
            r.tags.contains("t1")
                || r.tags.contains("t2")
                || r.body.windows(2).any(|p| p[0] == word && p[1] == word)
                || r.body.iter().any(|w| w.starts_with("w5"))
        }),
    ));
    out
}

fn keys(hits: &[Hit]) -> BTreeSet<Vec<u8>> {
    let set: BTreeSet<_> = hits.iter().map(|h| h.key.clone()).collect();
    assert_eq!(set.len(), hits.len(), "a key returned twice");
    set
}

/// `VectorSimilarityFunction.EUCLIDEAN`'s score.
fn score(a: &[f32], b: &[f32]) -> f32 {
    1.0 / (1.0 + a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum::<f32>())
}

/// `n` of `cases`: each history asks for all of them many times.
fn some(mut cases: Vec<Case>, n: usize, rng: &mut Rng) -> Vec<Case> {
    while cases.len() > n {
        drop(cases.swap_remove(rng.next(cases.len() as u64) as usize));
    }
    cases
}

/// BM25 of a row's words by `counts`, those of `words`.
fn ranked(row: &Row, words: &[String], counts: &Counts, (k1, b): (f64, f64)) -> f64 {
    let average = counts.tokens as f64 / counts.docs as f64;
    let short = k1 * (1.0 - b + b * row.body.len() as f64 / average);
    let word = |(w, with): (&String, &i64)| {
        let freq = row.body.iter().filter(|x| *x == w).count() as f64;
        let without = (counts.docs - with) as f64;
        (1.0 + (without + 0.5) / (*with as f64 + 0.5)).ln() * freq / (freq + short)
    };
    words.iter().zip(&counts.with_term).map(word).sum()
}

/// What the rows of `state` count.
fn counted(state: &State, words: &[String]) -> Counts {
    let with = |w: &String| state.values().filter(|r| r.body.contains(w)).count() as i64;
    Counts {
        docs: state.len() as i64,
        tokens: state.values().map(|r| r.body.len() as i64).sum(),
        with_term: words.iter().map(with).collect(),
    }
}

/// Each row scores as the counts say, whatever the similarity.
fn check_ranking(snapshot: &Snapshot, state: &State, rng: &mut Rng) {
    // One of them may be in no row, one is in none.
    let words = [rng.next(4), 4 + rng.next(8), 99].map(|w| format!("w{w}"));
    let terms: Vec<&[u8]> = words.iter().map(|w| w.as_bytes()).collect();
    let counts = snapshot.counts("body", &terms).unwrap();
    // Rows that are gone may count still.
    let least = counted(state, &words);
    assert!(counts.docs >= least.docs && counts.tokens >= least.tokens);
    for (all, seen) in counts.with_term.iter().zip(&least.with_term) {
        assert!(all >= seen && *all <= counts.docs);
    }
    let mut query = BooleanQuery::new();
    query.should = words.iter().map(|w| term("body", w)).collect();
    for (k1, b) in [(1.2, 0.75), (0.4, 0.0), (3.0, 1.0)] {
        let similarity = Bm25Similarity::new(k1, b, true).unwrap();
        let hits = snapshot.search_with(&query, 1000, &similarity).unwrap();
        let has = |r: &&Row| words.iter().any(|w| r.body.contains(w));
        assert_eq!(keys(&hits).len(), state.values().filter(has).count());
        assert!(hits.windows(2).all(|w| w[0].score >= w[1].score));
        for h in &hits {
            let want = ranked(&state[&h.key], &words, &counts, (k1.into(), b.into()));
            assert!((f64::from(h.score) - want).abs() < 1e-5, "{h:?}: {want}");
        }
        let few = snapshot.search_with(&query, 3, &similarity).unwrap();
        assert_eq!(few, hits[..hits.len().min(3)]);
    }
}

/// Everything `snapshot` answers equals what `state` says.
fn check(snapshot: &Snapshot, state: &State, rng: &mut Rng) {
    assert_eq!(snapshot.len(), state.len());
    assert_eq!(snapshot.is_empty(), state.is_empty());
    for (query, matches) in some(cases(rng), 7, rng) {
        let want: BTreeSet<Vec<u8>> = state
            .iter()
            .filter(|(_, r)| matches(r))
            .map(|(k, _)| k.clone())
            .collect();
        let hits = snapshot.search(&query, 1000).unwrap();
        assert_eq!(keys(&hits), want, "{query:?}");
        assert!(hits.windows(2).all(|w| w[0].score >= w[1].score));
        assert_eq!(snapshot.count(&query).unwrap(), want.len() as u64);
        // All of them unscored, or word that there are more.
        for most in [1000, want.len(), want.len().saturating_sub(1), 0] {
            let mut found = Vec::new();
            let all = snapshot.keys(&query, most, |key| found.push(key.to_vec()));
            assert_eq!(all.unwrap(), want.len() <= most, "{query:?}");
            assert!(found.len() <= most);
            if want.len() <= most {
                assert_eq!(found.len(), want.len(), "{query:?}");
                assert_eq!(found.into_iter().collect::<BTreeSet<_>>(), want);
            }
        }
        // The best few are the head of the whole ranking.
        let few = snapshot.search(&query, 3).unwrap();
        assert_eq!(few, hits[..hits.len().min(3)]);
    }
    check_ranking(snapshot, state, rng);
    check_columns(snapshot, state, rng);
    check_sorted(snapshot, state, rng);
    let target: Vec<f32> = (0..4).map(|_| rng.next(1000) as f32 / 100.0).collect();
    let filters = some(cases(rng), 2, rng);
    let filters = filters.into_iter().map(|(q, matches)| {
        let clause = Clause::Boolean(Box::new(q));
        (Some(clause), matches)
    });
    let every: Predicate = Box::new(|_| true);
    for (filter, matches) in filters.chain([(None, every)]) {
        let mut want: Vec<f32> = state
            .values()
            .filter(|r| matches(r))
            .filter_map(|r| Some(score(&target, r.vector.as_ref()?)))
            .collect();
        want.sort_by(|a, b| b.total_cmp(a));
        want.truncate(5);
        let hits = snapshot
            .knn(
                "vec",
                &KnnTarget::Float(target.clone()),
                5,
                1000,
                0,
                filter.as_ref(),
            )
            .unwrap();
        keys(&hits);
        let got: Vec<f32> = hits.iter().map(|h| h.score).collect();
        assert_eq!(got.len(), want.len());
        for (g, w) in got.iter().zip(&want) {
            assert!((g - w).abs() < 1e-5, "{got:?} is not {want:?}");
        }
        for h in &hits {
            let row = &state[&h.key];
            assert!((h.score - score(&target, row.vector.as_ref().unwrap())).abs() < 1e-5);
        }
    }
}

/// One commit's changes: `None` deletes the key.
type Commit = Vec<(Vec<u8>, Option<Row>)>;

/// One history: what each timestamp must show.
#[derive(Default)]
struct Model {
    /// `(timestamp, changes)` in apply order: the caller's log.
    log: Vec<(u64, Commit)>,
    /// The keys the index has.
    range: Option<KeyRange>,
}

impl Model {
    fn at(&self, ts: u64) -> State {
        let mut state = State::new();
        self.replay(ts, |_, key, row| {
            match row {
                Some(row) => state.insert(key.clone(), row.clone()),
                None => state.remove(key),
            };
        });
        state
    }

    /// Every change up to `ts`, in the order of their timestamps.
    fn replay(&self, ts: u64, mut f: impl FnMut(u64, &Vec<u8>, &Option<Row>)) {
        let mut commits: Vec<_> = self.log.iter().filter(|(t, _)| *t <= ts).collect();
        commits.sort_by_key(|(t, _)| *t);
        for (ts, commit) in commits {
            for (key, row) in commit {
                if self.range.as_ref().is_none_or(|r| r.contains(key)) {
                    f(*ts, key, row);
                }
            }
        }
    }

    /// The newest commit after `ts` and by `until` that wrote or ended a row
    /// `matches` takes.
    fn changed(&self, ts: u64, until: u64, matches: &Predicate) -> Option<u64> {
        let mut state = State::new();
        let mut newest = None;
        self.replay(until, |at, key, row| {
            let before = match row {
                Some(row) => state.insert(key.clone(), row.clone()),
                None => state.remove(key),
            };
            let touched = before.iter().chain(row).any(matches);
            if at > ts && touched {
                newest = Some(at);
            }
        });
        newest
    }

    /// `snapshot`, just opened, knows of the changes after it.
    fn check_changed(&self, snapshot: &Snapshot, until: u64, rng: &mut Rng) {
        let every: Predicate = Box::new(|_| true);
        let want = self.changed(snapshot.ts(), until, &every);
        assert_eq!(snapshot.changed_until(until, None).unwrap(), want);
        for (query, matches) in some(cases(rng), 3, rng) {
            let want = self.changed(snapshot.ts(), until, &matches);
            let clause = Clause::Boolean(Box::new(query));
            let got = snapshot.changed_until(until, Some(&clause)).unwrap();
            assert_eq!(got, want, "{clause:?} until {until}");
        }
    }
}

/// `range`, or a part of it.
fn narrower(range: Option<KeyRange>, rng: &mut Rng) -> KeyRange {
    let mut range = range.unwrap_or(KeyRange {
        from: Vec::new(),
        to: None,
    });
    let key = format!("k{}", rng.next(KEYS)).into_bytes();
    if range.contains(&key) {
        if rng.next(2) == 0 {
            range.from = key;
        } else {
            range.to = Some(key);
        }
    }
    range
}

fn changes(of: &[(Vec<u8>, Option<Row>)]) -> Vec<Change> {
    of.iter()
        .map(|(key, row)| match row {
            Some(row) => Change::upsert(key.clone(), row.document()),
            None => Change::delete(key.clone()),
        })
        .collect()
}

/// Applies `commit` in one call or in several, and before the last of them asks what was before it.
fn apply(index: &VersionedIndex, ts: u64, commit: &Commit, model: &Model, rng: &mut Rng) {
    let at_once = 1 + rng.next(5) as usize;
    let mut pieces = commit.chunks(at_once).peekable();
    if pieces.peek().is_none() {
        index.apply(ts, Vec::new()).unwrap();
    }
    while let Some(piece) = pieces.next() {
        index.apply(ts, changes(piece)).unwrap();
        if pieces.peek().is_some() && rng.next(4) == 0 {
            // The commit at `ts - 1` may come later.
            check(&index.snapshot(ts - 2).unwrap(), &model.at(ts - 2), rng);
        }
    }
}

fn random_changes(rng: &mut Rng, but: &BTreeSet<Vec<u8>>) -> Commit {
    let keys: BTreeSet<Vec<u8>> = (0..1 + rng.next(5))
        .map(|_| format!("k{}", rng.next(KEYS)).into_bytes())
        .filter(|k| !but.contains(k))
        .collect();
    keys.into_iter()
        .map(|k| {
            let row = (rng.next(4) > 0).then(|| Row::random(rng));
            (k, row)
        })
        .collect()
}

/// Another directory with the same files.
fn copied(from: &ByteBuffersDirectory) -> ByteBuffersDirectory {
    let to = ByteBuffersDirectory::new();
    for name in from.list_all().unwrap() {
        let mut out = to.create_output(&name).unwrap();
        out.write_bytes(&from.open(&name).unwrap());
        out.close().unwrap();
    }
    to
}

fn run(seed: u64) {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut index = VersionedIndex::new(schema()).unwrap();
    let mut model = Model::default();
    let mut dirs: Vec<ByteBuffersDirectory> = Vec::new();
    let mut replay_from = 0;
    // The log's length before the first of the seals failed since the last.
    let mut failed: Option<usize> = None;
    let mut horizon = 0;
    let mut open: Vec<(Snapshot, State)> = Vec::new();
    let mut now = 10u64;
    for _ in 0..120 {
        match rng.next(15) {
            0..=5 => {
                // One commit, or two to different keys, the later first.
                now += 2;
                let first = random_changes(&mut rng, &BTreeSet::new());
                if rng.next(3) == 0 {
                    let taken = first.iter().map(|(k, _)| k.clone()).collect();
                    let second = random_changes(&mut rng, &taken);
                    apply(&index, now + 1, &second, &model, &mut rng);
                    model.log.push((now + 1, second));
                }
                apply(&index, now, &first, &model, &mut rng);
                model.log.push((now, first));
                now += 1;
            }
            6 => index.maintain().unwrap(),
            14 if !dirs.is_empty() => {
                // A segment moves, with the ends it got since it was written.
                let at = rng.next(dirs.len() as u64) as usize;
                let to = copied(&dirs[at]);
                assert!(index.reopen(&to).unwrap());
                dirs[at] = to;
            }
            7 => {
                let dir = ByteBuffersDirectory::new();
                let position = failed.unwrap_or(model.log.len());
                let raised = horizon.max(now.saturating_sub(rng.next(40)));
                let stats = index.seal(&dir, raised).unwrap();
                assert!(failed.take().is_some() || index.buffered() == 0);
                if stats.is_some() {
                    horizon = raised;
                    dirs.push(dir);
                }
                replay_from = position;
            }
            12 if !dirs.is_empty() => {
                // Any run of segments, under any horizon, the last one's
                // versions maybe ended by commits not sealed yet.
                let first = rng.next(dirs.len() as u64) as usize;
                let last = first + 1 + rng.next((dirs.len() - first) as u64) as usize;
                let raised = horizon.max(now.saturating_sub(rng.next(40)));
                let before = index.segments(raised);
                let sources: Vec<&dyn Directory> = dirs[first..last]
                    .iter()
                    .map(|d| d as &dyn Directory)
                    .collect();
                let dir = ByteBuffersDirectory::new();
                // Commits, and maybe a seal, while it runs.
                let mut sealed = None;
                let stats = index
                    .merge_with(&sources, &dir, raised, |_| {
                        for _ in 0..rng.next(4) {
                            now += 2;
                            let c = random_changes(&mut rng, &BTreeSet::new());
                            index.apply(now, changes(&c)).unwrap();
                            model.log.push((now, c));
                        }
                        if rng.next(3) == 0 {
                            let dir = ByteBuffersDirectory::new();
                            let position = failed.take().unwrap_or(model.log.len());
                            if index.seal(&dir, 0).unwrap().is_some() {
                                sealed = Some(dir);
                                replay_from = position;
                            }
                        }
                        Ok(())
                    })
                    .unwrap();
                horizon = raised;
                let sum = |of: fn(&SegmentStats) -> usize| -> usize {
                    before[first..last].iter().map(of).sum()
                };
                assert_eq!(stats.dropped, sum(|s| s.dead));
                assert_eq!(stats.versions, sum(|s| s.versions) - stats.dropped);
                assert!(first > 0 || stats.ends == 0);
                dirs.splice(first..last, [dir]);
                dirs.extend(sealed);
                let after = index.segments(0);
                assert_eq!(after.len(), dirs.len());
                assert_eq!(after[first].versions, stats.versions);
                if horizon > 1 {
                    let e = index.snapshot(horizon - 1).err();
                    assert!(matches!(e, Some(Error::SnapshotTooOld { .. })), "{e:?}");
                }
                for ts in [horizon, horizon + rng.next(now - horizon + 1), now] {
                    check(&index.snapshot(ts).unwrap(), &model.at(ts), &mut rng);
                }
            }
            13 => {
                // Sealed by the next one, together with nothing newer.
                let e = index.seal_with(&ByteBuffersDirectory::new(), 0, |w| {
                    w.set_max_buffered_docs(1)
                });
                assert!(matches!(e, Ok(None) | Err(Error::Writer(_))), "{e:?}");
                if e.is_err() {
                    failed.get_or_insert(model.log.len());
                }
            }
            8 => {
                // A restart, with the log replayed from before the seal.
                let refs: Vec<&dyn Directory> = dirs.iter().map(|d| d as &dyn Directory).collect();
                // Maybe as one of two it is split into.
                if rng.next(6) == 0 {
                    model.range = Some(narrower(model.range.take(), &mut rng));
                }
                let options = OpenOptions {
                    range: model.range.clone(),
                    ..OpenOptions::default()
                };
                index = VersionedIndex::open_with(schema(), &refs, options).unwrap();
                failed = None;
                let from = replay_from - rng.next(replay_from as u64 + 1) as usize;
                for (ts, c) in &model.log[from..] {
                    index.apply(*ts, changes(c)).unwrap();
                }
                // Older than what a seal dropped: refused, never wrong.
                if horizon > 1 {
                    let e = index.snapshot(horizon - 1).err();
                    assert!(matches!(e, Some(Error::SnapshotTooOld { .. })), "{e:?}");
                }
                check(&index.snapshot(now).unwrap(), &model.at(now), &mut rng);
            }
            9 => {
                let ts = horizon.max(now.saturating_sub(rng.next(30)));
                let snapshot = index.snapshot(ts).unwrap();
                assert_eq!(snapshot.ts(), ts);
                let state = model.at(ts);
                check(&snapshot, &state, &mut rng);
                model.check_changed(&snapshot, ts + rng.next(now - ts + 3), &mut rng);
                now = now.max(ts);
                open.push((snapshot, state));
            }
            10 => {
                let snapshot = index.snapshot(now).unwrap();
                let mut state = model.at(now);
                let own = random_changes(&mut rng, &BTreeSet::new());
                let mine = snapshot.with_own_writes(changes(&own)).unwrap();
                let again = random_changes(&mut rng, &BTreeSet::new());
                let twice = mine.with_own_writes(changes(&again)).unwrap();
                check(&snapshot, &state, &mut rng);
                for (step, seen) in [(own, mine), (again, twice)] {
                    for (key, row) in step {
                        if model.range.as_ref().is_some_and(|r| !r.contains(&key)) {
                            continue;
                        }
                        match row {
                            Some(row) => state.insert(key, row),
                            None => state.remove(&key),
                        };
                    }
                    check(&seen, &state, &mut rng);
                }
            }
            _ => {
                // An old snapshot still says what it said.
                if !open.is_empty() {
                    let i = rng.next(open.len() as u64) as usize;
                    let (snapshot, state) = &open[i];
                    check(snapshot, state, &mut rng);
                }
            }
        }
    }
    for (snapshot, state) in &open {
        check(snapshot, state, &mut rng);
    }
}

#[test]
fn random_histories_answer_as_the_model() {
    // 40 seeds on main and in manual runs, 10 on a pull request.
    for seed in 1..=lucene_util::test_support::stress(10, 40) as u64 {
        println!("seed {seed}");
        run(seed);
    }
}

/// A commit in several calls: nobody can have looked at it in between, or the rest is refused; and all
/// of it, or some, can be applied again.
#[test]
fn a_commit_can_come_in_several_calls() {
    let mut rng = Rng(3);
    let mut row = |k: u64| (format!("k{k}").into_bytes(), Some(Row::random(&mut rng)));
    let index = VersionedIndex::new(schema()).unwrap();
    let old: Commit = (0..20).map(&mut row).collect();
    let mut new: Commit = (5..30).map(&mut row).collect();
    // Some are deletes, of rows that are there and of ones that are not.
    for i in [0, 3, 9, 17, 24] {
        new[i].1 = None;
    }
    index.apply(1, changes(&old)).unwrap();
    let mut model = Model::default();
    model.log.push((1, old));
    for piece in new.chunks(7) {
        index.apply(2, changes(piece)).unwrap();
        check(&index.snapshot(1).unwrap(), &model.at(1), &mut Rng(9));
    }
    for piece in new[3..].chunks(5) {
        index.apply(2, changes(piece)).unwrap();
    }
    model.log.push((2, new));
    let whole = index.snapshot(2).unwrap();
    check(&whole, &model.at(2), &mut Rng(9));
    let late = vec![row(1)];
    assert!(matches!(
        index.apply(2, changes(&late)),
        Err(Error::LateCommit { .. })
    ));
}

/// Whatever commits, seals and graph insertions happen, an open snapshot
/// returns the same documents in the same order with the same scores.
#[test]
fn a_snapshot_repeats_its_scores() {
    let mut rng = Rng(77);
    let index = VersionedIndex::new(schema()).unwrap();
    let dirs: Vec<ByteBuffersDirectory> = (0..4).map(|_| ByteBuffersDirectory::new()).collect();
    let mut q = BooleanQuery::new();
    q.should.push(term("body", "w1"));
    q.should.push(term("body", "w3"));
    let mut held: Vec<(Snapshot, Vec<Hit>)> = Vec::new();
    for ts in 1..400u64 {
        index
            .apply(ts, changes(&random_changes(&mut rng, &BTreeSet::new())))
            .unwrap();
        if ts % 25 == 0 {
            let s = index.snapshot(ts).unwrap();
            let hits = s.search(&q, 20).unwrap();
            held.push((s, hits));
        }
        if ts % 100 == 50 {
            index.maintain().unwrap();
            index.seal(&dirs[ts as usize / 100], ts).unwrap().unwrap();
        }
        for (s, hits) in &held {
            if ts % 10 == 0 {
                assert_eq!(&s.search(&q, 20).unwrap(), hits);
            }
        }
    }
}

/// Buffered documents, a transaction's own among them, score as the flushed
/// index of exactly the visible rows does: no trace of ended or hidden
/// versions in the statistics.
#[test]
fn buffered_scores_are_those_of_an_index_of_the_visible_rows() {
    let mut rng = Rng(5);
    let index = VersionedIndex::new(schema()).unwrap();
    let mut model = Model::default();
    for ts in 1..200 {
        let c = random_changes(&mut rng, &BTreeSet::new());
        index.apply(ts, changes(&c)).unwrap();
        model.log.push((ts, c));
    }
    let committed = index.snapshot(199).unwrap();
    let own: Vec<_> = (0..20)
        .map(|k| {
            let row = (k % 3 > 0).then(|| Row::random(&mut rng));
            (format!("k{k}").into_bytes(), row)
        })
        .collect();
    let mine = committed.with_own_writes(changes(&own)).unwrap();
    let before = model.at(199);
    model.log.push((200, own));
    for (live, state) in [(committed, before), (mine, model.at(200))] {
        let words = ["w0", "w1", "w9", "w99"].map(String::from);
        let terms = words.each_ref().map(|w| w.as_bytes());
        let counts = live.counts("body", &terms).unwrap();
        assert_eq!(counts, counted(&state, &words));
        let docs = live.counts("body", &[]).unwrap().docs;
        assert_eq!(docs, state.len() as i64);
        assert_eq!(live.counts("none", &terms[..1]).unwrap().docs, 0);
        let fresh = VersionedIndex::new(schema()).unwrap();
        let rows: Vec<_> = state.into_iter().map(|(k, r)| (k, Some(r))).collect();
        fresh.apply(1, changes(&rows)).unwrap();
        fresh
            .seal(&ByteBuffersDirectory::new(), 0)
            .unwrap()
            .unwrap();
        let flushed = fresh.snapshot(1).unwrap();
        for (query, _) in cases(&mut rng) {
            let scores = |s: &Snapshot| -> BTreeMap<Vec<u8>, f32> {
                let hits = s.search(&query, 1000).unwrap();
                hits.into_iter().map(|h| (h.key, h.score)).collect()
            };
            assert_eq!(scores(&live), scores(&flushed), "{query:?}");
        }
    }
}

/// Buffers long enough to be encoded in several runs, which later searches
/// go on using: whichever snapshot asks, held or new, at whatever timestamp,
/// it gets the scores an index of just its rows gives.
#[test]
fn runs_encoded_for_one_snapshot_serve_the_others() {
    let mut rng = Rng(21);
    let index = VersionedIndex::new(schema()).unwrap();
    let mut state: State = BTreeMap::new();
    let queries: Vec<BooleanQuery> = (0..4)
        .flat_map(|_| cases(&mut rng).into_iter().map(|(q, _)| q))
        .collect();
    let mut held: Vec<(Snapshot, State)> = Vec::new();
    for ts in 1..=40u64 {
        // Commits of very different sizes, over keys that repeat.
        let n = [1, 40, 300, 700][rng.next(4) as usize];
        let batch: BTreeMap<Vec<u8>, Option<Row>> = (0..n)
            .map(|_| {
                let key = format!("k{}", rng.next(3000)).into_bytes();
                (key, (rng.next(8) > 0).then(|| Row::random(&mut rng)))
            })
            .collect();
        for (key, row) in &batch {
            match row {
                Some(r) => state.insert(key.clone(), r.clone()),
                None => state.remove(key),
            };
        }
        let batch: Commit = batch.into_iter().collect();
        index.apply(ts, changes(&batch)).unwrap();
        if ts % 8 == 0 {
            held.push((index.snapshot(ts).unwrap(), state.clone()));
        }
        // Encodes the newest documents, past what the held ones see.
        let now = index.snapshot(ts).unwrap();
        for q in &queries {
            now.search(q, 10).unwrap();
        }
    }
    assert!(index.buffered() > 5_000);
    for (snapshot, state) in &held {
        let fresh = VersionedIndex::new(schema()).unwrap();
        let rows: Commit = state
            .iter()
            .map(|(k, r)| (k.clone(), Some(r.clone())))
            .collect();
        fresh.apply(1, changes(&rows)).unwrap();
        fresh.seal(&ByteBuffersDirectory::new(), 0).unwrap();
        let flushed = fresh.snapshot(1).unwrap();
        for q in &queries {
            let scores = |s: &Snapshot| -> BTreeMap<Vec<u8>, f32> {
                let hits = s.search(q, 10_000).unwrap();
                hits.into_iter().map(|h| (h.key, h.score)).collect()
            };
            assert_eq!(scores(snapshot), scores(&flushed), "{q:?}");
            // Pruned as the exhaustive one ranks.
            let all = snapshot.search(q, 10_000).unwrap();
            assert_eq!(snapshot.search(q, 7).unwrap(), all[..all.len().min(7)]);
            assert_eq!(snapshot.count(q).unwrap(), all.len() as u64);
        }
    }
}

/// A commit applied while a seal writes its file ends versions the file
/// holds as open, in memory at once and after a restart.
#[test]
fn a_commit_during_a_seal_is_not_lost() {
    let index = VersionedIndex::new(schema()).unwrap();
    let doc = |w: &str| Document::default().with_text(0, &[w]);
    let first = vec![Change::upsert("a", doc("x")), Change::upsert("b", doc("x"))];
    index.apply(1, first).unwrap();
    let dirs = [ByteBuffersDirectory::new(), ByteBuffersDirectory::new()];
    index
        .seal_with(&dirs[0], 0, |_| {
            let during = vec![Change::delete("a"), Change::upsert("b", doc("y"))];
            index.apply(2, during).unwrap();
            Ok(())
        })
        .unwrap()
        .unwrap();
    let seen = |index: &VersionedIndex, ts| {
        let of = |w: &str| {
            let mut q = BooleanQuery::new();
            q.must.push(term("body", w));
            index.snapshot(ts).unwrap().count(&q).unwrap()
        };
        (of("x"), of("y"))
    };
    assert_eq!(seen(&index, 1), (2, 0));
    assert_eq!(seen(&index, 2), (0, 1));
    index.seal(&dirs[1], 0).unwrap().unwrap();
    assert_eq!(seen(&index, 2), (0, 1));
    let index = VersionedIndex::open(schema(), &[&dirs[0], &dirs[1]]).unwrap();
    assert_eq!(seen(&index, 1), (2, 0));
    assert_eq!(seen(&index, 2), (0, 1));
}

fn body(w: &str) -> Document {
    Document::default().with_text(0, &[w])
}

fn count(index: &VersionedIndex, ts: u64, w: &str) -> u64 {
    let mut q = BooleanQuery::new();
    q.must.push(term("body", w));
    index.snapshot(ts).unwrap().count(&q).unwrap()
}

/// Commits and a seal while a merge writes its file: the ends they set are
/// on the merged versions, in memory at once and after a restart.
#[test]
fn commits_and_a_seal_during_a_merge_are_not_lost() {
    let index = VersionedIndex::new(schema()).unwrap();
    let dirs: Vec<ByteBuffersDirectory> = (0..4).map(|_| ByteBuffersDirectory::new()).collect();
    // The second segment's first document is dropped, so what follows it is
    // elsewhere in the merged one.
    index
        .apply(1, vec![Change::upsert("a", body("x"))])
        .unwrap();
    index.seal(&dirs[0], 0).unwrap().unwrap();
    let both = vec![
        Change::upsert("gone", body("x")),
        Change::upsert("b", body("x")),
    ];
    index.apply(2, both).unwrap();
    index.seal(&dirs[1], 0).unwrap().unwrap();
    index.apply(3, vec![Change::delete("gone")]).unwrap();
    let stats = index
        .merge_with(&[&dirs[0], &dirs[1]], &dirs[2], 3, |_| {
            index.apply(4, vec![Change::delete("a")]).unwrap();
            index.seal(&dirs[3], 0).unwrap().unwrap();
            index
                .apply(5, vec![Change::upsert("b", body("y"))])
                .unwrap();
            Ok(())
        })
        .unwrap();
    assert_eq!((stats.versions, stats.dropped, stats.ends), (2, 1, 0));
    let seen = |index: &VersionedIndex, ts| (count(index, ts, "x"), count(index, ts, "y"));
    for (ts, want) in [(3, (2, 0)), (4, (1, 0)), (5, (0, 1))] {
        assert_eq!(seen(&index, ts), want, "at {ts}");
    }
    let index = VersionedIndex::open(schema(), &[&dirs[2], &dirs[3]]).unwrap();
    assert_eq!(seen(&index, 4), (1, 0));
    // The one commit after the seal, from the log.
    index
        .apply(5, vec![Change::upsert("b", body("y"))])
        .unwrap();
    assert_eq!(seen(&index, 5), (0, 1));
}

/// The end of a version in a segment older than the merged ones stays with
/// them, until that segment is merged too.
#[test]
fn a_merge_keeps_the_ends_older_segments_need() {
    let index = VersionedIndex::new(schema()).unwrap();
    let dirs: Vec<ByteBuffersDirectory> = (0..6).map(|_| ByteBuffersDirectory::new()).collect();
    for (ts, change) in [
        (1, Change::upsert("a", body("x"))),
        (2, Change::upsert("a", body("y"))),
        (3, Change::delete("a")),
    ] {
        index.apply(ts, vec![change]).unwrap();
        index.seal(&dirs[ts as usize - 1], 0).unwrap().unwrap();
    }
    // Nothing of the two is left but the end of the first segment's.
    let stats = index.merge(&[&dirs[1], &dirs[2]], &dirs[3], 3).unwrap();
    assert_eq!((stats.versions, stats.dropped, stats.ends), (0, 1, 1));
    let index = VersionedIndex::open(schema(), &[&dirs[0], &dirs[3]]).unwrap();
    assert!(index.snapshot(3).unwrap().is_empty());
    assert!(matches!(
        index.snapshot(2),
        Err(Error::SnapshotTooOld { ts: 2, horizon: 3 })
    ));
    // Merged again, that end is still the first segment's business alone.
    let stats = index.merge(&[&dirs[3]], &dirs[4], 0).unwrap();
    assert_eq!((stats.versions, stats.ends), (0, 1));
    let dead = index.segments(0).iter().map(|s| s.dead).collect::<Vec<_>>();
    assert_eq!(dead, [1, 0]);
    let stats = index.merge(&[&dirs[0], &dirs[4]], &dirs[5], 0).unwrap();
    assert_eq!((stats.versions, stats.dropped, stats.ends), (0, 1, 0));
    let index = VersionedIndex::open(schema(), &[&dirs[5]]).unwrap();
    index
        .apply(4, vec![Change::upsert("a", body("z"))])
        .unwrap();
    assert_eq!((count(&index, 4, "x"), count(&index, 4, "z")), (0, 1));
}

#[test]
fn a_merge_that_cannot_be_done_changes_nothing() {
    let index = VersionedIndex::new(schema()).unwrap();
    let dirs: Vec<ByteBuffersDirectory> = (0..3).map(|_| ByteBuffersDirectory::new()).collect();
    for (ts, dir) in (1u64..).zip(&dirs) {
        let change = Change::upsert(format!("k{ts}"), body("x"));
        index.apply(ts, vec![change]).unwrap();
        index.seal(dir, 0).unwrap().unwrap();
    }
    let elsewhere = VersionedIndex::new(schema()).unwrap();
    elsewhere
        .apply(1, vec![Change::upsert("a", body("x"))])
        .unwrap();
    let other = ByteBuffersDirectory::new();
    elsewhere.seal(&other, 0).unwrap().unwrap();
    let wrong: [&[&dyn Directory]; 6] = [
        &[],
        &[&other],
        &[&dirs[0], &other],
        &[&dirs[1], &dirs[0]],
        &[&dirs[0], &dirs[2]],
        &[&dirs[2], &dirs[0]],
    ];
    let into = ByteBuffersDirectory::new();
    for sources in wrong {
        let e = index.merge(sources, &into, 3).err();
        assert!(matches!(e, Some(Error::NotMergeable(_))), "{e:?}");
    }
    assert!(into.list_all().unwrap().is_empty());
    for e in [
        index.merge(&[&dirs[0]], &into, u64::MAX).err(),
        index.seal(&into, u64::MAX).err(),
    ] {
        assert!(
            matches!(e, Some(Error::InvalidTimestamp(u64::MAX))),
            "{e:?}"
        );
    }
    let e = index.merge(&[&into], &dirs[0], 3).err();
    assert!(matches!(e, Some(Error::Corrupt(_))), "{e:?}");
    // One that fails halfway.
    let all: Vec<&dyn Directory> = dirs.iter().map(|d| d as &dyn Directory).collect();
    let e = index.merge_with(&all, &into, 3, |w| w.set_max_buffered_docs(1));
    assert!(matches!(e, Err(Error::Writer(_))), "{e:?}");
    assert_eq!(index.segments(3).len(), 3);
    assert_eq!(count(&index, 1, "x"), 1);
    // Then one that does not, and leaves one segment's files.
    let into = ByteBuffersDirectory::new();
    let held = index.snapshot(2).unwrap();
    index.merge(&all, &into, 3).unwrap();
    assert_eq!(held.len(), 2);
    assert_eq!(count(&index, 3, "x"), 3);
    let files = into.list_all().unwrap();
    let infos = files.iter().filter(|f| f.ends_with(".si")).count();
    assert_eq!(infos, 1, "{files:?}");
}

/// A power cut right after a merge returned: whatever the disk had not been
/// told to keep is gone, and the merged directory opens all the same.
#[test]
fn a_merged_directory_survives_a_power_cut() {
    use lucene_store::crashing_directory::CrashingDirectory;
    use lucene_store::directory::FsDirectory;
    let index = VersionedIndex::new(schema()).unwrap();
    let dirs = [ByteBuffersDirectory::new(), ByteBuffersDirectory::new()];
    index
        .apply(1, vec![Change::upsert("a", body("x"))])
        .unwrap();
    index.seal(&dirs[0], 0).unwrap().unwrap();
    index
        .apply(2, vec![Change::upsert("a", body("y"))])
        .unwrap();
    index.seal(&dirs[1], 0).unwrap().unwrap();
    let sources: [&dyn Directory; 2] = [&dirs[0], &dirs[1]];
    for seed in 0..20 {
        let index = VersionedIndex::open(schema(), &sources).unwrap();
        let root = std::env::temp_dir().join(format!("mvcc-cut-{}-{seed}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let into = CrashingDirectory::new(&root, seed);
        index.merge(&sources, &into, 0).unwrap();
        into.power_loss().unwrap();
        let after = VersionedIndex::open(schema(), &[&FsDirectory::open(&root)]).unwrap();
        let seen = |ts| (count(&after, ts, "x"), count(&after, ts, "y"));
        assert_eq!((seen(1), seen(2)), ((1, 0), (0, 1)));
        drop(after);
        std::fs::remove_dir_all(&root).unwrap();
    }
}

/// Vectors in an IVF index: after merges that drop a third of the versions
/// the index is built again from the sources' clusters, and finds at its
/// calibrated depth what it did before.
#[test]
fn merged_clusters_find_the_neighbours() {
    use lucene_codecs::per_field_knn_vectors::KnnVectorsFormat;
    const DIMENSION: usize = 32;
    const ROWS: u64 = 3_000;
    let schema = || {
        Schema::new(vec![FieldInfo::new("vec", 0).with_vectors(
            DIMENSION as i32,
            VectorEncoding::Float32,
            VectorSimilarityFunction::Euclidean,
        )])
        .unwrap()
    };
    let mut rng = Rng(5);
    let centers: Vec<Vec<f32>> = (0..40)
        .map(|_| (0..DIMENSION).map(|_| rng.next(100) as f32).collect())
        .collect();
    let mut near = move || -> Vec<f32> {
        let center = &centers[rng.next(40) as usize];
        center
            .iter()
            .map(|c| c + rng.next(1000) as f32 / 8.0)
            .collect()
    };
    let ivf = |w: &mut lucene_index::index_writer::IndexWriter<'_>| {
        w.set_knn_vectors_format_for_field("vec", KnnVectorsFormat::ivf(64, 0).unwrap());
        Ok(())
    };
    let index = VersionedIndex::new(schema()).unwrap();
    let mut rows: BTreeMap<Vec<u8>, Vec<f32>> = BTreeMap::new();
    let dirs: Vec<ByteBuffersDirectory> = (0..3).map(|_| ByteBuffersDirectory::new()).collect();
    for (ts, dir) in (1u64..).zip(&dirs) {
        // A third of each one's rows are written again by the next.
        let from = (ts - 1) * ROWS * 2 / 3;
        let batch = (from..from + ROWS)
            .map(|k| {
                let (key, v) = (k.to_be_bytes().to_vec(), near());
                rows.insert(key.clone(), v.clone());
                Change::upsert(key, Document::default().with_vector("vec", v))
            })
            .collect();
        index.apply(ts, batch).unwrap();
        index.seal_with(dir, 0, ivf).unwrap().unwrap();
    }
    let targets: Vec<Vec<f32>> = (0..50).map(|_| near()).collect();
    let recall = |index: &VersionedIndex| {
        let snapshot = index.snapshot(3).unwrap();
        let mut found = 0;
        for target in &targets {
            let mut want: Vec<(f32, &Vec<u8>)> =
                rows.iter().map(|(k, v)| (score(target, v), k)).collect();
            want.sort_by(|a, b| b.0.total_cmp(&a.0));
            let want: BTreeSet<&Vec<u8>> = want[..10].iter().map(|(_, k)| *k).collect();
            let of = KnnTarget::Float(target.clone());
            let hits = snapshot.knn("vec", &of, 10, 100, 0, None).unwrap();
            assert_eq!(hits.len(), 10);
            for h in &hits {
                let exact = score(target, &rows[&h.key]);
                assert!((h.score - exact).abs() < 1e-5);
            }
            found += hits.iter().filter(|h| want.contains(&h.key)).count();
        }
        found as f64 / (10 * targets.len()) as f64
    };
    let before = recall(&index);
    let steps: [ByteBuffersDirectory; 2] = Default::default();
    index
        .merge_with(&[&dirs[0], &dirs[1]], &steps[0], 3, ivf)
        .unwrap();
    let stats = index
        .merge_with(&[&steps[0], &dirs[2]], &steps[1], 3, ivf)
        .unwrap();
    assert_eq!(stats.versions, rows.len());
    let files = steps[1].list_all().unwrap();
    assert!(files.iter().any(|f| f.ends_with(".ivp")), "{files:?}");
    let after = recall(&index);
    println!("recall {before} before the merges, {after} after");
    assert!(before >= 0.95, "{before}");
    assert!(after >= 0.95, "{after}");
}

/// Transfers between two words: every snapshot, taken while writers, a
/// sealer and a merge run, sees both halves of each commit.
#[test]
fn concurrent_snapshots_see_whole_commits() {
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
    const COMMITS: u64 = 600;
    let index = VersionedIndex::new(schema()).unwrap();
    let dirs: Vec<ByteBuffersDirectory> = (0..6).map(|_| ByteBuffersDirectory::new()).collect();
    let doc = |w: &str, ts: u64| {
        Document::default()
            .with_text(0, &[w])
            .with_keyword(1, b"t")
            .with_number(5, ts as i64)
            .with_vector("vec", vec![ts as f32, 0.0, 0.0, 0.0])
    };
    let merged = ByteBuffersDirectory::new();
    let applied = AtomicU64::new(0);
    let sealed = AtomicUsize::new(0);
    std::thread::scope(|s| {
        s.spawn(|| {
            for ts in 1..=COMMITS {
                // Both rows carry the parity of their commit.
                let w = if ts.is_multiple_of(2) { "even" } else { "odd" };
                let batch = vec![
                    Change::upsert("a", doc(w, ts)),
                    Change::upsert("b", doc(w, ts)),
                ];
                index.apply(ts, batch).unwrap();
                applied.store(ts, Ordering::Release);
            }
        });
        s.spawn(|| {
            for dir in &dirs {
                std::thread::sleep(std::time::Duration::from_millis(5));
                index.maintain().unwrap();
                index.seal(dir, 0).unwrap();
                sealed.fetch_add(1, Ordering::Release);
            }
        });
        s.spawn(|| {
            // Segments move all the while.
            while applied.load(Ordering::Acquire) < COMMITS {
                for dir in &dirs[..sealed.load(Ordering::Acquire)] {
                    if !dir.list_all().unwrap().is_empty() {
                        index.reopen(&copied(dir)).unwrap();
                    }
                }
                std::thread::yield_now();
            }
        });
        s.spawn(|| {
            // Beside the last seals and the commits.
            while index.segments(0).len() < 3 {
                if applied.load(Ordering::Acquire) == COMMITS {
                    return;
                }
                std::thread::yield_now();
            }
            let sources: Vec<&dyn Directory> =
                dirs[..3].iter().map(|d| d as &dyn Directory).collect();
            index.merge(&sources, &merged, 0).unwrap();
        });
        for _ in 0..2 {
            s.spawn(|| loop {
                let ts = applied.load(Ordering::Acquire);
                let snapshot = index.snapshot(ts).unwrap();
                if ts > 0 {
                    let (w, other) = if ts.is_multiple_of(2) {
                        ("even", "odd")
                    } else {
                        ("odd", "even")
                    };
                    for (word, n) in [(w, 2), (other, 0)] {
                        let mut q = BooleanQuery::new();
                        q.must.push(term("body", word));
                        assert_eq!(snapshot.count(&q).unwrap(), n, "{word} at {ts}");
                    }
                    let ranks = snapshot.columns(&["rank"], None).unwrap();
                    let ranks = ranks.iter().flat_map(|s| {
                        let shown = |d: &i32| s.live().is_none_or(|l| l.get(*d as usize));
                        let docs: Vec<i32> = (0..s.reader().max_doc).filter(shown).collect();
                        values(s.reader(), "rank", DocValuesType::Numeric, &docs)
                    });
                    let ranks: Vec<_> = ranks.collect();
                    assert_eq!(ranks, vec![vec![Value::Number(ts as i64)]; 2]);
                    let target = KnnTarget::Float(vec![ts as f32, 0.0, 0.0, 0.0]);
                    let hits = snapshot.knn("vec", &target, 5, 5, 0, None).unwrap();
                    assert_eq!(hits.len(), 2);
                    assert!(hits.iter().all(|h| h.score == 1.0), "{hits:?} at {ts}");
                }
                if ts == COMMITS {
                    break;
                }
            });
        }
    });
}

/// Buffered vectors enough for their graph to be walked, not scanned: a
/// snapshot held while more are committed, ended and inserted finds only what
/// it sees, with right scores, and most of the true neighbours.
#[test]
fn a_held_snapshot_searches_a_graph_that_grew() {
    const DIMENSION: usize = 512;
    let fields = |every: bool| {
        let schema = Schema::new(vec![
            FieldInfo::new("tag", 0)
                .with_index_options(IndexOptions::Docs)
                .with_omit_norms(true),
            FieldInfo::new("vec", 1).with_vectors(
                DIMENSION as i32,
                VectorEncoding::Float32,
                VectorSimilarityFunction::Euclidean,
            ),
        ]);
        (every, schema.unwrap())
    };
    // Every row with a vector (ordinals are documents), then not every one.
    for (every, schema) in [fields(true), fields(false)] {
        let mut rng = Rng(11);
        let mut vector = || -> Vec<f32> {
            // Few free dimensions, so that neighbours are near.
            let seed: Vec<f32> = (0..8).map(|_| rng.next(1000) as f32 / 1000.0).collect();
            (0..DIMENSION).map(|i| seed[i % 8]).collect()
        };
        let index = VersionedIndex::new(schema).unwrap();
        let mut rows: BTreeMap<Vec<u8>, (bool, Vec<f32>)> = BTreeMap::new();
        let mut put = |ts: u64, keys: std::ops::Range<u32>| {
            let mut batch = Vec::new();
            for k in keys {
                let tag = k % 2 == 0;
                let mut doc = Document::default().with_keyword(0, if tag { b"t" } else { b"f" });
                if every || k % 5 != 0 {
                    let v = vector();
                    doc = doc.with_vector("vec", v.clone());
                    if ts == 1 {
                        rows.insert(k.to_be_bytes().to_vec(), (tag, v));
                    }
                }
                batch.push(Change::upsert(k.to_be_bytes(), doc));
            }
            index.apply(ts, batch).unwrap();
        };
        put(1, 0..1_500);
        let held = index.snapshot(1).unwrap();
        // Replaces a third of what it sees and doubles the graph twice over.
        put(2, 1_000..6_000);
        index.maintain().unwrap();
        for filter in [None, Some(term("tag", "t"))] {
            let mut found = 0;
            for (_, target) in rows.values().step_by(100) {
                let mut want: Vec<f32> = rows
                    .values()
                    .filter(|(tag, _)| filter.is_none() || *tag)
                    .map(|(_, v)| score(target, v))
                    .collect();
                want.sort_by(|a, b| b.total_cmp(a));
                let query = KnnTarget::Float(target.clone());
                let hits = held.knn("vec", &query, 10, 10, 0, filter.as_ref()).unwrap();
                assert_eq!(keys(&hits).len(), 10);
                for h in &hits {
                    let (tag, v) = &rows[&h.key];
                    assert!(filter.is_none() || *tag);
                    assert!((h.score - score(target, v)).abs() < 1e-4);
                }
                found += hits.iter().filter(|h| h.score >= want[9] - 1e-4).count();
            }
            let asked = rows.values().step_by(100).len() * 10;
            assert!(found * 10 >= asked * 8, "{found} of {asked} neighbours");
        }
    }
}

#[test]
fn refusals_change_nothing() {
    let index = VersionedIndex::new(schema()).unwrap();
    let ok = || Document::default().with_text(0, &["x"]);
    index.apply(5, vec![Change::upsert("a", ok())]).unwrap();
    let bad = [
        Document::default().with_text(9, &["x"]),
        Document::default().with_text(2, &["x"]),
        Document::default()
            .with_text(0, &["x"])
            .with_text(0, &["y"]),
        Document::default().with_text(1, &["x"]),
        Document::default().with_keyword(0, b"x"),
        Document::default().with_keyword(1, &[b'x'; 40_000]),
        Document::default().with_vector("vec", vec![0.0; 3]),
        Document::default().with_vector("vec", vec![f32::NAN; 4]),
        Document::default().with_vector("body", vec![0.0; 4]),
        Document::default()
            .with_vector("vec", vec![0.0; 4])
            .with_vector("vec", vec![0.0; 4]),
        // No doc values, no such field, a value of another type, two where
        // there is one, and a term too long.
        Document::default().with_number(0, 1),
        Document::default().with_number(99, 1),
        Document::default().with_number(-1, 1),
        Document::default().with_bytes(3, b"x"),
        Document::default().with_number(6, 1),
        Document::default().with_number(5, 1).with_number(5, 1),
        Document::default().with_bytes(6, b"x").with_bytes(6, b"y"),
        Document::default().with_bytes(7, b"x").with_bytes(7, b"y"),
        Document::default().with_bytes(6, &[b'x'; 32_767]),
        Document::default().with_bytes(7, &[b'x'; 32_767]),
        Document::default().with_bytes(8, &[b'x'; 32_767]),
        // Not a points field, no such field, and a point too short.
        Document::default().with_long(0, 1),
        Document::default().with_long(-1, 1),
        Document {
            points: vec![StoredField {
                field_number: 3,
                value: FieldValue::Binary(vec![0; 4]),
            }],
            ..Document::default()
        },
        Document {
            points: vec![StoredField {
                field_number: 3,
                value: FieldValue::Long(1),
            }],
            ..Document::default()
        },
        Document {
            vectors: vec![lucene_index::index_writer::DocumentVector::byte(
                "vec",
                vec![0; 4],
            )],
            ..Document::default()
        },
    ];
    // Terms no analysis gives: (term, freq, positions, an offset).
    type Term<'a> = (&'a str, i32, &'a [i32], &'a [(i32, i32)]);
    let malformed: [&[Term<'_>]; 6] = [
        &[("x", 1, &[0], &[]), ("x", 1, &[1], &[])],
        &[("x", 0, &[], &[])],
        &[("x", 2, &[0], &[])],
        &[("x", 2, &[3, 1], &[])],
        &[("x", 1, &[0], &[(0, 1)])],
        &[("x", i32::MAX, &[], &[]), ("y", 1, &[0], &[])],
    ];
    let malformed = malformed.into_iter().map(|terms| {
        let mut inverted = InvertedTerms::new();
        for (term, freq, positions, offsets) in terms {
            inverted.push::<&[u8]>(term.as_bytes(), *freq, positions, offsets, &[]);
        }
        Document {
            inverted: vec![InvertedField {
                field_number: 0,
                terms: inverted,
                norm: Some(1),
            }],
            ..Document::default()
        }
    });
    for doc in bad.into_iter().chain(malformed) {
        let e = index.apply(6, vec![Change::upsert("b", ok()), Change::upsert("c", doc)]);
        assert!(matches!(e, Err(Error::InvalidDocument(_))), "{e:?}");
    }
    let twice = vec![Change::upsert("b", ok()), Change::delete("b")];
    assert!(matches!(index.apply(6, twice), Err(Error::DuplicateKey)));
    let long = vec![Change::delete(vec![b'k'; 40_000])];
    assert!(matches!(
        index.apply(6, long),
        Err(Error::InvalidDocument(_))
    ));
    for ts in [0, u64::MAX] {
        assert!(matches!(
            index.apply(ts, vec![]),
            Err(Error::InvalidTimestamp(_))
        ));
    }
    assert!(matches!(
        index.snapshot(u64::MAX),
        Err(Error::InvalidTimestamp(_))
    ));
    let snapshot = index.snapshot(8).unwrap();
    assert_eq!(snapshot.len(), 1);
    assert!(matches!(
        index.apply(8, vec![Change::delete("a")]),
        Err(Error::LateCommit { ts: 8, snapshot: 8 })
    ));
    // Ended at 20, then changed at 15.
    index.apply(20, vec![Change::delete("a")]).unwrap();
    assert!(matches!(
        index.apply(15, vec![Change::delete("a")]),
        Err(Error::OutOfOrder { ts: 15, end: 20 })
    ));
    index.apply(20, vec![Change::delete("a")]).unwrap();
    index.apply(21, vec![Change::delete("nobody")]).unwrap();
    assert!(index.snapshot(21).unwrap().is_empty());
}

#[test]
fn queries_the_buffer_cannot_answer_are_refused() {
    let index = VersionedIndex::new(schema()).unwrap();
    index
        .apply(
            1,
            vec![Change::upsert(
                "a",
                Document::default().with_text(0, &["x"]),
            )],
        )
        .unwrap();
    let s = index.snapshot(1).unwrap();
    // A fuzzy term, doc values (alone and nested), hits found elsewhere, and
    // ranges of another shape than the field's points.
    let fuzzy = Clause::Fuzzy(FuzzyQuery::new("body", "x"));
    let narrow = PointRangeQuery::new("num", 1, vec![0; 4], vec![1; 4]).unwrap();
    let flat = PointRangeQuery::new("num", 2, vec![0; 8], vec![1; 8]).unwrap();
    let refused = [
        fuzzy.clone(),
        Clause::ConstantScore(Box::new(ConstantScoreQuery::new(fuzzy, 1.0))),
        NumericDocValuesRangeQuery::new("num", 0, 1).into(),
        DocAndScoreQuery::new(vec![(0, 1.0)], &[0]).into(),
        PointsRangeQuery::new("place", 0, 1).into(),
        narrow.into(),
        flat.into(),
        PointInSetQuery::new("place", 1, 8, [vec![0; 8]])
            .unwrap()
            .into(),
        // Regexps that do not parse, or nest too deep to be parsed.
        Clause::Regexp(RegexpQuery::new("body", "a(")),
        Clause::Regexp(RegexpQuery::new("body", "(".repeat(100_000))),
        // A reserved name, which no field has.
        term("_mvcc_key", "a"),
        Clause::Prefix(PrefixQuery::new("_mvcc_key", "a")),
    ];
    let target = KnnTarget::Float(vec![0.0; 4]);
    for clause in refused {
        let q = one(clause.clone());
        let e = s.search(&q, 1);
        assert!(matches!(e, Err(Error::UnsupportedQuery)), "{clause:?}");
        let e = s.knn("vec", &target, 1, 1, 0, Some(&clause));
        assert!(matches!(e, Err(Error::UnsupportedQuery)), "{clause:?}");
    }
    let e = s.knn("body", &target, 1, 1, 0, None);
    assert!(matches!(e, Err(Error::InvalidDocument(_))));
    for bad in [KnnTarget::Float(vec![0.0; 3]), KnnTarget::Byte(vec![0; 4])] {
        let e = s.knn("vec", &bad, 1, 1, 0, None);
        assert!(matches!(e, Err(Error::InvalidDocument(_))), "{e:?}");
    }
    assert!(s.knn("vec", &target, 0, 1, 0, None).unwrap().is_empty());
    assert!(s.knn("vec", &target, 1, 1, 0, None).unwrap().is_empty());
}

#[test]
fn a_failed_seal_keeps_the_versions_and_the_next_one_writes_them() {
    let index = VersionedIndex::new(schema()).unwrap();
    let doc = |w: &str| Document::default().with_text(0, &[w]);
    index
        .apply(
            1,
            vec![Change::upsert("a", doc("x")), Change::upsert("b", doc("x"))],
        )
        .unwrap();
    let dir = ByteBuffersDirectory::new();
    let e = index.seal_with(&dir, 0, |w| w.set_max_buffered_docs(1));
    assert!(matches!(e, Err(Error::Writer(_))));
    // Commits go on, over what the failed seal froze.
    index.apply(2, vec![Change::upsert("a", doc("y"))]).unwrap();
    let count = |ts, w: &str| {
        let mut q = BooleanQuery::new();
        q.must.push(term("body", w));
        index.snapshot(ts).unwrap().count(&q).unwrap()
    };
    assert_eq!((count(2, "x"), count(2, "y")), (1, 1));
    let dirs = [ByteBuffersDirectory::new(), ByteBuffersDirectory::new()];
    let first = index.seal(&dirs[0], 0).unwrap().unwrap();
    assert_eq!((first.versions, first.dropped, first.ends), (2, 0, 0));
    assert_eq!(index.buffered(), 1);
    let second = index.seal(&dirs[1], 0).unwrap().unwrap();
    assert_eq!((second.versions, second.dropped, second.ends), (1, 0, 1));
    assert_eq!((count(2, "x"), count(2, "y")), (1, 1));
    let empty = ByteBuffersDirectory::new();
    assert_eq!(index.seal(&empty, 0).unwrap(), None);
    // Reopened, the end of `a`'s first version is found in the second one.
    let index = VersionedIndex::open(schema(), &[&dirs[0], &dirs[1]]).unwrap();
    assert_eq!(index.snapshot(2).unwrap().len(), 2);
    assert_eq!(index.schema().fields().len(), 9);
}

#[test]
fn a_seal_drops_what_no_snapshot_can_see() {
    let index = VersionedIndex::new(schema()).unwrap();
    let doc = || Document::default().with_text(0, &["x"]);
    for ts in 1..=9 {
        index.apply(ts, vec![Change::upsert("a", doc())]).unwrap();
    }
    let old = index.snapshot(3).unwrap();
    let dir = ByteBuffersDirectory::new();
    let stats = index.seal(&dir, 7).unwrap().unwrap();
    // Alive at 7 or later: the versions of 7, 8 and 9.
    assert_eq!((stats.versions, stats.dropped, stats.ends), (3, 6, 0));
    assert_eq!(old.len(), 1);
    assert!(matches!(
        index.snapshot(6),
        Err(Error::SnapshotTooOld { ts: 6, horizon: 7 })
    ));
    // The horizon is in the files.
    let index = VersionedIndex::open(schema(), &[&dir]).unwrap();
    assert!(matches!(
        index.snapshot(6),
        Err(Error::SnapshotTooOld { .. })
    ));
    assert_eq!(index.snapshot(7).unwrap().len(), 1);
    // Nothing survives: only the horizon is written.
    let index = VersionedIndex::new(schema()).unwrap();
    index.apply(1, vec![Change::upsert("a", doc())]).unwrap();
    index.apply(2, vec![Change::delete("a")]).unwrap();
    let dir = ByteBuffersDirectory::new();
    let stats = index.seal(&dir, 2).unwrap().unwrap();
    assert_eq!((stats.versions, stats.dropped, stats.ends), (0, 1, 0));
    assert_eq!(index.buffered(), 0);
    let index = VersionedIndex::open(schema(), &[&dir]).unwrap();
    let e = index.snapshot(1).err();
    assert!(matches!(
        e,
        Some(Error::SnapshotTooOld { ts: 1, horizon: 2 })
    ));
    assert!(index.snapshot(2).unwrap().is_empty());
}

#[test]
fn directories_seal_did_not_write_are_refused() {
    let index = VersionedIndex::new(schema()).unwrap();
    let doc = Document::default().with_text(0, &["x"]);
    index.apply(1, vec![Change::upsert("a", doc)]).unwrap();
    let dir = ByteBuffersDirectory::new();
    index.seal(&dir, 0).unwrap().unwrap();
    let other = Schema::new(vec![
        FieldInfo::new("id", 0).with_index_options(IndexOptions::Docs),
        FieldInfo::new("body", 1).with_index_options(IndexOptions::DocsAndFreqsAndPositions),
    ])
    .unwrap();
    // One field renamed, all else equal.
    let mut renamed = schema().fields().to_vec();
    renamed[0].name = "title".into();
    // Or its points of another width.
    let mut narrower = schema().fields().to_vec();
    narrower[3].point_num_bytes = 4;
    // Or its values of another type, or skipped over.
    let mut single = schema().fields().to_vec();
    single[8].doc_values_type = DocValuesType::Sorted;
    let mut skipped = schema().fields().to_vec();
    skipped[8].doc_values_skip_index_type = DocValuesSkipIndexType::Range;
    let changed = [renamed, narrower, single, skipped].map(|f| Schema::new(f).unwrap());
    for schema in changed.into_iter().chain([other]) {
        let e = VersionedIndex::open(schema, &[&dir]).err();
        assert!(matches!(e, Some(Error::Corrupt(_))), "{e:?}");
    }
    let empty = ByteBuffersDirectory::new();
    let e = VersionedIndex::open(schema(), &[&empty]).err();
    assert!(matches!(e, Some(Error::Corrupt(_))), "{e:?}");
}

#[test]
fn schemas_the_index_cannot_hold_are_refused() {
    let text = |name: &str, n| FieldInfo::new(name, n).with_index_options(IndexOptions::Docs);
    let bad = [
        vec![text("a", 1)],
        vec![text("a", 0), text("a", 1)],
        vec![text("_mvcc_key", 0)],
        vec![FieldInfo::new("a", 0)],
        // More dimensions than a point has, or not all indexed; none; and too
        // long.
        vec![text("a", 0).with_points(17, 1, 8)],
        vec![text("a", 0).with_points(1, 2, 8)],
        vec![text("a", 0).with_points(9, 9, 8)],
        vec![text("a", 0).with_points(2, 1, 8)],
        vec![text("a", 0).with_points(0, 0, 8)],
        vec![text("a", 0).with_points(1, 1, 17)],
        vec![text("a", 0).with_store_term_vectors(true)],
        vec![text("a", 0).with_store_payloads(true)],
        vec![text("a", 0).with_doc_values(
            // Lucene keeps no ranges of bytes.
            DocValuesType::Binary,
            DocValuesSkipIndexType::Range,
            -1,
        )],
        vec![FieldInfo::new("a", 0)
            .with_index_options(IndexOptions::DocsAndFreqsAndPositionsAndOffsets)],
    ];
    for fields in bad {
        assert!(matches!(Schema::new(fields), Err(Error::InvalidSchema(_))));
    }
}

/// Its files name documents by their place, which a sort changes.
#[test]
fn a_segment_in_another_order_is_refused() {
    let index = VersionedIndex::new(schema()).unwrap();
    for ts in 1..4u32 {
        let doc = Document::default().with_number(COLUMNS[1].1, -i64::from(ts));
        let change = Change::upsert(ts.to_be_bytes(), doc);
        index.apply(ts.into(), vec![change]).unwrap();
    }
    let sort = |w: &mut IndexWriter<'_>| {
        w.set_index_sort(Some(&[IndexSortField::long(COLUMNS[1].0, false, None)]))
    };
    let dirs = [ByteBuffersDirectory::new(), ByteBuffersDirectory::new()];
    let e = index.seal_with(&dirs[0], 0, sort).err();
    assert!(matches!(e, Some(Error::InvalidSchema(_))), "{e:?}");
    index.seal(&dirs[1], 0).unwrap().unwrap();
    let e = index.merge_with(&[&dirs[1]], &dirs[0], 0, sort).err();
    assert!(matches!(e, Some(Error::InvalidSchema(_))), "{e:?}");
    assert_eq!(index.snapshot(3).unwrap().len(), 3);
}

/// `FieldInvertState.length` is an `int`.
#[test]
fn a_field_of_more_tokens_than_an_int_counts_is_refused() {
    let body = FieldInfo::new("body", 0).with_index_options(IndexOptions::DocsAndFreqs);
    let index = VersionedIndex::new(Schema::new(vec![body]).unwrap()).unwrap();
    let doc = |more: i32| {
        let mut terms = InvertedTerms::new();
        for (t, freq) in [("x", i32::MAX - 1), ("y", more)] {
            terms.push::<&[u8]>(t.as_bytes(), freq, &[], &[], &[]);
        }
        Document {
            inverted: vec![InvertedField {
                field_number: 0,
                terms,
                norm: Some(1),
            }],
            ..Document::default()
        }
    };
    let put = |ts, more| index.apply(ts, vec![Change::upsert("a", doc(more))]);
    assert!(matches!(put(1, 2), Err(Error::InvalidDocument(_))));
    put(1, 1).unwrap();
    let mut q = BooleanQuery::new();
    q.must.push(term("body", "y"));
    assert_eq!(index.snapshot(1).unwrap().search(&q, 1).unwrap().len(), 1);
}

/// Byte vectors are searched in memory and after a seal alike.
#[test]
fn byte_vectors_are_found_buffered_and_sealed() {
    let field = FieldInfo::new("vec", 0).with_vectors(
        2,
        VectorEncoding::Byte,
        VectorSimilarityFunction::Euclidean,
    );
    let index = VersionedIndex::new(Schema::new(vec![field]).unwrap()).unwrap();
    let doc = |x: u8| Document {
        vectors: vec![lucene_index::index_writer::DocumentVector::byte(
            "vec",
            vec![x; 2],
        )],
        ..Document::default()
    };
    let batch = (0..9u8).map(|x| Change::upsert(vec![x], doc(x))).collect();
    index.apply(1, batch).unwrap();
    let nearest = || {
        let s = index.snapshot(1).unwrap();
        let hits = s
            .knn("vec", &KnnTarget::Byte(vec![4; 2]), 3, 9, 0, None)
            .unwrap();
        assert_eq!(hits[0].key, [4]);
        assert_eq!(hits[0].score, 1.0);
        keys(&hits)
    };
    let buffered = nearest();
    index
        .seal(&ByteBuffersDirectory::new(), 0)
        .unwrap()
        .unwrap();
    assert_eq!(nearest(), buffered);
}

/// Several nodes applying one log, each at its own pace, windows ending at
/// the same positions. One seals and merges, and may be another one after a
/// handover; the rest attach what it wrote, and a node may start again from
/// the segments. Every node answers as the model at every step.
///
/// The index begins empty, or from rows that were there: then the nodes
/// apply the log while other indexes write segments of those rows, and each
/// attaches them when it likes.
fn run_nodes(seed: u64, built: bool) {
    struct Node {
        index: VersionedIndex,
        /// How much of the log it applied.
        applied: usize,
        /// How many of the leader's segments it attached.
        attached: usize,
        building: bool,
    }
    #[derive(Clone)]
    enum Entry {
        Commit(u64, Commit),
        Freeze,
    }
    let mut rng = Rng(seed.wrapping_mul(0xD6E8_FEB8_6659_FD93) | 1);
    let mut now = 10u64;
    // The first entry makes every node write whole windows only.
    let mut log: Vec<Entry> = vec![Entry::Freeze];
    // Each written, in order, with the log it needs applied, and whether the
    // rows the index is built from; and which of them make up the index now.
    let mut written: Vec<(ByteBuffersDirectory, usize, bool)> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    let mut options = OpenOptions::default();
    if built {
        for _ in 0..rng.next(20) {
            now += 1;
            let c = random_changes(&mut rng, &BTreeSet::new());
            log.push(Entry::Commit(now, c));
        }
        if rng.next(2) == 0 {
            options.range = Some(narrower(None, &mut rng));
        }
        options.built_from = now;
        options.building = true;
        let mut rows: BTreeMap<Vec<u8>, (u64, Option<Row>)> = BTreeMap::new();
        for entry in &log {
            if let Entry::Commit(ts, c) = entry {
                rows.extend(c.iter().map(|(k, row)| (k.clone(), (*ts, row.clone()))));
            }
        }
        // Two writers, the second one's in several segments.
        let writers = [(); 2].map(|()| VersionedIndex::new(schema()).unwrap());
        let mut seal = |index: &VersionedIndex| {
            let dir = ByteBuffersDirectory::new();
            if index.seal(&dir, 0).unwrap().is_some() {
                written.push((dir, 0, true));
            }
        };
        for (key, (ts, row)) in rows.into_iter().filter(|(_, (_, row))| row.is_some()) {
            let to = &writers[rng.next(2) as usize];
            to.apply(ts, changes(&[(key, row)])).unwrap();
            if rng.next(20) == 0 {
                seal(&writers[1]);
            }
        }
        writers.iter().for_each(&mut seal);
    }
    let first_window = written.len();
    let new = || Node {
        index: VersionedIndex::open_with(schema(), &[], options.clone()).unwrap(),
        applied: 0,
        attached: first_window,
        building: built,
    };
    let complete = |node: &mut Node, written: &[(ByteBuffersDirectory, usize, bool)]| {
        let dirs: Vec<&dyn Directory> = written[..first_window]
            .iter()
            .map(|(dir, ..)| dir as &dyn Directory)
            .collect();
        assert_eq!(node.index.is_building(), node.building);
        assert_eq!(node.index.complete(&dirs).unwrap(), node.building);
        node.building = false;
    };
    // Whether the rows are part of `current`.
    let mut complete_by_all = !built;
    let mut nodes = [new(), new(), new()];
    let mut leader = 0;
    let mut horizon = 0;
    // Applies the log up to `to`; false when a snapshot forbids it.
    let apply = |node: &mut Node, log: &[Entry], to: usize| {
        for (at, entry) in log.iter().enumerate().take(to).skip(node.applied) {
            match entry {
                Entry::Commit(ts, c) => node.index.apply(*ts, changes(c)).unwrap(),
                Entry::Freeze => drop(node.index.freeze(at as u64).unwrap()),
            }
        }
        node.applied = node.applied.max(to);
    };
    let model = |log: &[Entry]| Model {
        log: log
            .iter()
            .filter_map(|e| match e {
                Entry::Commit(ts, c) => Some((*ts, c.clone())),
                Entry::Freeze => None,
            })
            .collect(),
        range: options.range.clone(),
    };
    let mut handovers = 0;
    for _ in 0..150 {
        let who = rng.next(3) as usize;
        match rng.next(12) {
            0..=3 => {
                // Two commits to different keys, the later first at times.
                now += 3;
                let first = random_changes(&mut rng, &BTreeSet::new());
                let taken = first.iter().map(|(k, _)| k.clone()).collect();
                let second = random_changes(&mut rng, &taken);
                let late = now + 1 - rng.next(3);
                log.push(Entry::Commit(now, first));
                log.push(Entry::Commit(
                    if late == now { now + 1 } else { late },
                    second,
                ));
                now += 1;
            }
            4 => log.push(Entry::Freeze),
            5 | 6 => {
                let to = nodes[who].applied + rng.next(5) as usize;
                apply(&mut nodes[who], &log, to.min(log.len()));
            }
            7 | 8 => {
                // The leader seals its oldest window, if it has one.
                let node = &mut nodes[leader];
                apply(node, &log, log.len());
                let raised = horizon.max(now.saturating_sub(rng.next(40)));
                let dir = ByteBuffersDirectory::new();
                if let Some(stats) = node.index.seal(&dir, raised).unwrap() {
                    assert_eq!(stats.position, node.index.position());
                    horizon = raised;
                    current.push(written.len());
                    written.push((dir, log.len(), complete_by_all));
                    node.attached = written.len();
                }
            }
            9 if !current.is_empty() => {
                let first = rng.next(current.len() as u64) as usize;
                let last = first + 1 + rng.next((current.len() - first) as u64) as usize;
                let node = &mut nodes[leader];
                apply(node, &log, log.len());
                let raised = horizon.max(now.saturating_sub(rng.next(40)));
                let sources: Vec<&dyn Directory> = current[first..last]
                    .iter()
                    .map(|&i| &written[i].0 as &dyn Directory)
                    .collect();
                let dir = ByteBuffersDirectory::new();
                node.index.merge(&sources, &dir, raised).unwrap();
                horizon = raised;
                current.splice(first..last, [written.len()]);
                written.push((dir, log.len(), complete_by_all));
                node.attached = written.len();
            }
            10 => {
                // A handover: the new leader catches up first.
                if who != leader {
                    handovers += 1;
                    leader = who;
                    let node = &mut nodes[who];
                    apply(node, &log, log.len());
                    if complete_by_all && node.building {
                        complete(node, &written);
                    }
                    for (dir, ..) in &written[node.attached..] {
                        assert!(node.index.attach(dir).unwrap());
                        assert!(!node.index.attach(dir).unwrap());
                    }
                    node.attached = written.len();
                }
            }
            _ => {
                // A node starts again, from the segments and the log after
                // them, or from anywhere before.
                let dirs: Vec<&dyn Directory> = current
                    .iter()
                    .map(|&i| &written[i].0 as &dyn Directory)
                    .collect();
                let again = OpenOptions {
                    building: !complete_by_all,
                    ..options.clone()
                };
                let index = VersionedIndex::open_with(schema(), &dirs, again).unwrap();
                if options.built_from > 0 && complete_by_all {
                    let e = index.snapshot(options.built_from - 1).err();
                    assert!(matches!(e, Some(Error::SnapshotTooOld { .. })), "{e:?}");
                }
                let after = index.position().map_or(0, |p| p as usize + 1);
                let applied = after - rng.next(after as u64 + 1) as usize;
                nodes[who] = Node {
                    index,
                    applied,
                    attached: written.len(),
                    building: !complete_by_all,
                };
                apply(&mut nodes[who], &log, log.len());
            }
        }
        // Another attaches what it is due, once its log is that far or a bit
        // before: windows are complete either way.
        let node = &mut nodes[who];
        // Once merged into others they are not all there to be given again.
        if built && rng.next(12) == 0 && (node.building || !complete_by_all) {
            // The leader's makes them part of the index.
            complete(node, &written);
            if who == leader && !complete_by_all {
                complete_by_all = true;
                current.splice(0..0, 0..first_window);
            }
        }
        if let Some((dir, needs, all)) = written.get(node.attached) {
            if rng.next(2) == 0 {
                if *all && node.building {
                    complete(node, &written);
                }
                apply(node, &log, *needs);
                assert!(node.index.attach(dir).unwrap());
                node.attached += 1;
            }
        }
        let node = &mut nodes[who];
        if node.building {
            assert!(matches!(node.index.snapshot(now), Err(Error::Building)));
        } else if rng.next(3) == 0 {
            // Snapshots need every commit below them.
            apply(node, &log, log.len());
            let model = model(&log);
            let oldest = horizon.max(options.built_from);
            for ts in [oldest.max(now.saturating_sub(rng.next(30))), now] {
                let snapshot = node.index.snapshot(ts).unwrap();
                check(&snapshot, &model.at(ts), &mut rng);
                model.check_changed(&snapshot, now, &mut rng);
            }
        }
    }
    assert!(handovers > 0);
}

#[test]
fn nodes_that_take_over_each_others_segments_answer_as_the_model() {
    let seeds = std::env::var("MVCC_SEEDS")
        .map_or(lucene_util::test_support::stress(10, 40) as u64, |s| {
            s.parse().unwrap()
        });
    for seed in 0..seeds {
        run_nodes(seed, false);
    }
}

#[test]
fn an_index_built_from_rows_while_commits_go_on_answers_as_the_model() {
    let seeds = std::env::var("MVCC_SEEDS")
        .map_or(lucene_util::test_support::stress(10, 40) as u64, |s| {
            s.parse().unwrap()
        });
    for seed in 0..seeds {
        println!("seed {seed}");
        run_nodes(seed, true);
    }
}

/// What does not belong in an index is not attached.
#[test]
fn rows_and_merges_of_another_index_are_refused() {
    let put = |k: &str| Change::upsert(k, body("a"));
    let not_attachable = |r: lucene_mvcc::Result<bool>| {
        assert!(matches!(r, Err(Error::NotAttachable(_))), "{r:?}");
    };
    let rows = ByteBuffersDirectory::new();
    let writer = VersionedIndex::new(schema()).unwrap();
    writer.apply(5, vec![put("k1"), put("k2")]).unwrap();
    writer.seal(&rows, 0).unwrap().unwrap();
    let built = |built_from, building| {
        let options = OpenOptions {
            built_from,
            building,
            range: None,
        };
        VersionedIndex::open_with(schema(), &[], options).unwrap()
    };
    // Rows from after they were to be read.
    let index = built(4, true);
    not_attachable(index.complete(&[&rows]));
    assert!(index.is_building());
    assert!(matches!(index.snapshot(9), Err(Error::Building)));
    // Rows for an index that waits for none.
    not_attachable(built(5, false).complete(&[&rows]));
    let index = built(5, true);
    // The rows have what was committed by then.
    index.apply(5, vec![put("k3")]).unwrap();
    index
        .apply(6, vec![put("k2"), Change::delete("k1")])
        .unwrap();
    assert!(index.complete(&[&rows]).unwrap());
    assert!(!index.complete(&[&rows]).unwrap());
    let found = |ts| {
        keys(
            &index
                .snapshot(ts)
                .unwrap()
                .search(&one(term("body", "a")), 9)
                .unwrap(),
        )
    };
    let names =
        |of: &[&str]| -> BTreeSet<Vec<u8>> { of.iter().map(|k| k.as_bytes().to_vec()).collect() };
    assert_eq!(found(5), names(&["k1", "k2"]));
    assert_eq!(found(6), names(&["k2"]));

    // A merge left out keys this one has.
    let parent = [&rows as &dyn Directory];
    let range = Some(KeyRange {
        from: b"k2".to_vec(),
        to: None,
    });
    let of = |range| {
        let options = OpenOptions {
            range,
            ..OpenOptions::default()
        };
        VersionedIndex::open_with(schema(), &parent, options).unwrap()
    };
    let (half, all, other) = (of(range.clone()), of(None), of(range));
    let merged = ByteBuffersDirectory::new();
    let stats = half.merge(&parent, &merged, 0).unwrap();
    assert_eq!((stats.versions, stats.dropped), (1, 1));
    not_attachable(all.attach(&merged));
    assert!(other.attach(&merged).unwrap());
    // Another half's row is not seen here, committed or not.
    let changes = || vec![put("k1"), put("k4")];
    let own = other.snapshot(8).unwrap().with_own_writes(changes());
    assert_eq!(own.unwrap().len(), 2);
    other.apply(9, changes()).unwrap();
    assert_eq!(other.snapshot(9).unwrap().len(), 2);
}

/// What happened to the other half's rows is no change to this one's.
#[test]
fn changes_outside_the_range_are_not_reported() {
    let dirs = [ByteBuffersDirectory::new(), ByteBuffersDirectory::new()];
    let index = VersionedIndex::new(schema()).unwrap();
    let rows = ["k1", "k2"].map(|k| Change::upsert(k, body("a")));
    index.apply(5, rows.into()).unwrap();
    index.seal(&dirs[0], 0).unwrap().unwrap();
    index.apply(6, vec![Change::delete("k2")]).unwrap();
    index.apply(7, vec![Change::delete("k1")]).unwrap();
    index
        .apply(8, vec![Change::upsert("k1", body("a"))])
        .unwrap();
    index.seal(&dirs[1], 0).unwrap().unwrap();
    let options = OpenOptions {
        range: Some(KeyRange {
            from: b"k2".to_vec(),
            to: None,
        }),
        ..OpenOptions::default()
    };
    let parent = [&dirs[0] as &dyn Directory, &dirs[1]];
    let half = VersionedIndex::open_with(schema(), &parent, options).unwrap();
    let snapshot = half.snapshot(5).unwrap();
    let clause = term("body", "a");
    for (until, change) in [(5, None), (6, Some(6)), (9, Some(6))] {
        for filter in [None, Some(&clause)] {
            assert_eq!(snapshot.changed_until(until, filter).unwrap(), change);
        }
    }
    let later = half.snapshot(6).unwrap();
    assert_eq!(later.changed_until(9, None).unwrap(), None);
    assert_eq!(
        index.snapshot(6).unwrap().changed_until(9, None).unwrap(),
        Some(8)
    );
}

/// Commits that come while the rows are attached end their versions too.
#[test]
fn commits_during_completion_are_not_lost() {
    const ROWS: u64 = 400;
    let key = |i: u64| format!("k{i}");
    let rows = ByteBuffersDirectory::new();
    let writer = VersionedIndex::new(schema()).unwrap();
    let all = (0..ROWS).map(|i| Change::upsert(key(i), body("a")));
    writer.apply(1, all.collect()).unwrap();
    writer.seal(&rows, 0).unwrap().unwrap();
    for round in 0..30 {
        let options = OpenOptions {
            built_from: 1,
            building: true,
            range: None,
        };
        let index = VersionedIndex::open_with(schema(), &[], options).unwrap();
        let started = std::sync::Barrier::new(2);
        std::thread::scope(|s| {
            s.spawn(|| {
                for i in 0..ROWS {
                    if i == round * 5 {
                        started.wait();
                    }
                    index.apply(2 + i, vec![Change::delete(key(i))]).unwrap();
                }
            });
            started.wait();
            assert!(index.complete(&[&rows]).unwrap());
        });
        assert_eq!(index.snapshot(2 + ROWS).unwrap().len(), 0, "round {round}");
    }
}

/// What a build keeps is counted: more with each key and its length, through a
/// seal and a restart, until the build is complete.
#[test]
fn a_build_tells_what_it_keeps() {
    let options = || OpenOptions {
        built_from: 1,
        building: true,
        range: None,
    };
    let index = VersionedIndex::open_with(schema(), &[], options()).unwrap();
    assert_eq!(index.building_bytes(), 0);
    let key = |i: u64| format!("{i:0>1000}");
    let mut last = 0;
    for i in 0..100 {
        // A deleted row of the build is kept as a new one is.
        let change = match i % 2 {
            0 => Change::delete(key(i)),
            _ => Change::upsert(key(i), body("a")),
        };
        index.apply(2 + i, vec![change]).unwrap();
        let now = index.building_bytes();
        assert!(now >= last + 1000, "{last} then {now}");
        last = now;
    }
    // The key, a timestamp and the vectors that hold them.
    assert!((103_200..110_000).contains(&last), "{last}");
    // One it has a version of is not kept.
    index.apply(200, vec![Change::delete(key(1))]).unwrap();
    assert_eq!(index.building_bytes(), last);

    let sealed = ByteBuffersDirectory::new();
    let stats = index.seal(&sealed, 0).unwrap().unwrap();
    // The one of the version here went with it.
    assert_eq!((stats.versions, stats.ends), (50, 100));
    assert_eq!(index.building_bytes(), last);
    let again = VersionedIndex::open_with(schema(), &[&sealed], options()).unwrap();
    assert!((103_200..110_000).contains(&again.building_bytes()));

    let rows = ByteBuffersDirectory::new();
    let writer = VersionedIndex::new(schema()).unwrap();
    writer
        .apply(1, vec![Change::upsert(key(0), body("a"))])
        .unwrap();
    writer.seal(&rows, 0).unwrap().unwrap();
    assert_eq!(writer.building_bytes(), 0);
    for built in [index, again] {
        assert!(built.complete(&[&rows]).unwrap());
        assert_eq!(built.building_bytes(), 0);
    }
}

/// A segment only takes the place of the versions it was made of.
#[test]
fn a_segment_of_other_versions_is_not_attached() {
    let fill = |keys: &[&str]| {
        let index = VersionedIndex::new(schema()).unwrap();
        for (ts, key) in (1u64..).zip(keys) {
            index
                .apply(ts, vec![Change::upsert(*key, body("x"))])
                .unwrap();
        }
        index
    };
    let refused = |index: &VersionedIndex, dir: &ByteBuffersDirectory| {
        let e = index.attach(dir).err();
        assert!(matches!(e, Some(Error::NotAttachable(_))), "{e:?}");
        assert_eq!(index.segments(0).len(), 0);
    };
    let leader = fill(&["a", "b"]);
    assert!(leader.freeze(7).unwrap());
    // Nothing since.
    assert!(!leader.freeze(8).unwrap());
    let dir = ByteBuffersDirectory::new();
    assert_eq!(leader.position(), None);
    leader.seal(&dir, 0).unwrap().unwrap();
    // A window that has not ended is not written.
    leader
        .apply(9, vec![Change::upsert("z", body("y"))])
        .unwrap();
    assert_eq!(leader.seal(&dir, 0).unwrap(), None);
    assert_eq!(leader.position(), Some(7));
    let other = fill(&["a", "c"]);
    refused(&other, &dir); // no window
    other.freeze(7).unwrap();
    refused(&other, &dir); // other keys
    let other = fill(&["a", "b"]);
    other.freeze(6).unwrap();
    refused(&other, &dir); // another position
    let other = fill(&["b", "a"]);
    other.freeze(7).unwrap();
    refused(&other, &dir); // another order
    let same = fill(&["a", "b"]);
    same.freeze(7).unwrap();
    let merged = ByteBuffersDirectory::new();
    leader.merge(&[&dir], &merged, 0).unwrap();
    refused(&same, &merged); // before what it merged
    let held = same.snapshot(1).unwrap();
    assert!(same.attach(&dir).unwrap());
    assert!(same.attach(&merged).unwrap());
    assert_eq!((held.len(), count(&same, 2, "x")), (1, 2));
    assert_eq!((same.buffered(), same.position()), (0, Some(7)));
    // A window the segments already reach, and one below.
    assert!(!same.freeze(7).unwrap() && !same.freeze(3).unwrap());
}

/// Ending the same window twice by mistake loses nothing.
#[test]
fn a_position_given_again_keeps_later_commits() {
    let index = VersionedIndex::new(schema()).unwrap();
    index
        .apply(1, vec![Change::upsert("a", body("x"))])
        .unwrap();
    assert!(index.freeze(1).unwrap());
    index
        .apply(2, vec![Change::upsert("b", body("x"))])
        .unwrap();
    assert!(!index.freeze(1).unwrap());
    index.seal(&ByteBuffersDirectory::new(), 0).unwrap();
    assert!(!index.freeze(1).unwrap());
    assert_eq!((index.buffered(), count(&index, 2, "x")), (1, 2));
}

/// Runs `between` when a file named `at` is created in it.
struct Hooked<'a> {
    inner: ByteBuffersDirectory,
    at: &'static str,
    between: &'a (dyn Fn() + Send + Sync),
}

impl Directory for Hooked<'_> {
    fn list_all(&self) -> lucene_store::Result<Vec<String>> {
        self.inner.list_all()
    }
    fn open(&self, name: &str) -> lucene_store::Result<lucene_store::directory::Input> {
        self.inner.open(name)
    }
    fn create_output(&self, name: &str) -> lucene_store::Result<FsIndexOutput> {
        if name == self.at {
            (self.between)();
        }
        self.inner.create_output(name)
    }
    fn sync(&self, names: &[String]) -> lucene_store::Result<()> {
        self.inner.sync(names)
    }
    fn rename(&self, source: &str, dest: &str) -> lucene_store::Result<()> {
        self.inner.rename(source, dest)
    }
    fn delete_file(&self, name: &str) -> lucene_store::Result<()> {
        self.inner.delete_file(name)
    }
    fn sync_meta_data(&self) -> lucene_store::Result<()> {
        self.inner.sync_meta_data()
    }
    fn obtain_lock(&self, name: &str) -> lucene_store::Result<Box<dyn lucene_store::lock::Lock>> {
        self.inner.obtain_lock(name)
    }
}

/// A commit and a seal between a merge's last look at the index and its
/// files: the sealed segment names versions by the merged segment's sources,
/// and an index opened from the two finds them by key.
#[test]
fn an_end_sealed_while_a_merge_writes_its_last_file_is_found() {
    let index = VersionedIndex::new(schema()).unwrap();
    let dirs = [ByteBuffersDirectory::new(), ByteBuffersDirectory::new()];
    let after = ByteBuffersDirectory::new();
    // Twice the same key, so the open version has to be told from the other.
    for (ts, w, dir) in [(1, "x", &dirs[0]), (2, "y", &dirs[1])] {
        let rows = vec![
            Change::upsert("a", body(w)),
            Change::upsert(format!("k{ts}"), body("z")),
        ];
        index.apply(ts, rows).unwrap();
        index.seal(dir, 0).unwrap().unwrap();
    }
    let between = || {
        index.apply(3, vec![Change::delete("a")]).unwrap();
        let stats = index.seal(&after, 0).unwrap().unwrap();
        assert_eq!(stats.ends, 1);
    };
    let into = Hooked {
        inner: ByteBuffersDirectory::new(),
        at: "mvcc.versions",
        between: &between,
    };
    index.merge(&[&dirs[0], &dirs[1]], &into, 0).unwrap();
    // One more after it, naming versions by the merged segment.
    index.apply(4, vec![Change::delete("k1")]).unwrap();
    let last = ByteBuffersDirectory::new();
    index.seal(&last, 0).unwrap().unwrap();
    let seen = |index: &VersionedIndex| -> Vec<(u64, u64, u64)> {
        let of = |ts| {
            (
                count(index, ts, "x"),
                count(index, ts, "y"),
                count(index, ts, "z"),
            )
        };
        (1..5).map(of).collect()
    };
    let want = [(1, 0, 1), (0, 1, 2), (0, 0, 2), (0, 0, 1)];
    assert_eq!(seen(&index), want);
    let again = VersionedIndex::open(schema(), &[&into, &after, &last]).unwrap();
    assert_eq!(seen(&again), want);
    // The caller stopped before it noted the merge: its sources still make
    // up the index, with what was sealed after.
    let again = VersionedIndex::open(schema(), &[&dirs[0], &dirs[1], &after, &last]).unwrap();
    assert_eq!(seen(&again), want);
}

/// A window of nothing but a delete the attached segment tells of already is
/// still a window, and what a leader dropped is refused.
#[test]
fn a_window_that_only_ends_a_version_is_attached() {
    let commits = [
        vec![
            Change::upsert("a", body("x")),
            Change::upsert("b", body("x")),
        ],
        vec![Change::delete("a")],
    ];
    let [leader, other] = [(); 2].map(|()| VersionedIndex::new(schema()).unwrap());
    let dirs = [ByteBuffersDirectory::new(), ByteBuffersDirectory::new()];
    for index in [&leader, &other] {
        index.apply(1, commits[0].clone()).unwrap();
        assert!(index.freeze(1).unwrap());
    }
    leader.apply(2, commits[1].clone()).unwrap();
    leader.freeze(2).unwrap();
    leader.seal(&dirs[0], 0).unwrap().unwrap();
    leader.seal(&dirs[1], 2).unwrap().unwrap();
    assert!(other.attach(&dirs[0]).unwrap());
    other.apply(2, commits[1].clone()).unwrap();
    assert!(other.freeze(2).unwrap());
    assert_eq!(count(&other, 1, "x"), 2);
    assert!(other.attach(&dirs[1]).unwrap());
    let e = other.snapshot(1).err();
    assert!(
        matches!(e, Some(Error::SnapshotTooOld { ts: 1, horizon: 2 })),
        "{e:?}"
    );
    assert_eq!((count(&other, 2, "x"), other.position()), (1, Some(2)));
}

/// One field with terms and points, and queries that match nothing, over
/// buffered, sealed and a transaction's own versions.
#[test]
fn ranges_and_patterns_on_any_field_answer_alike_everywhere() {
    let both = FieldInfo::new("both", 0)
        .with_index_options(IndexOptions::DocsAndFreqsAndPositions)
        .with_points(1, 1, 8);
    let vector = FieldInfo::new("vec", 1).with_vectors(
        4,
        VectorEncoding::Float32,
        VectorSimilarityFunction::Euclidean,
    );
    let number = FieldInfo::new("num", 2).with_points(1, 1, 8);
    let schema = Schema::new(vec![both, vector, number]).unwrap();
    let doc = |words: &[&str], n: i64| {
        Document::default()
            .with_text(0, words)
            .with_long(0, n)
            .with_long(2, -n)
            .with_vector("vec", vec![n as f32; 4])
    };
    let rows = vec![
        Change::upsert("a", doc(&["red", "fox"], 1)),
        Change::upsert("b", doc(&["red", "reed"], 2)),
        Change::upsert("c", doc(&["blue"], 3)),
    ];
    let range = |field: &str, lo, hi| Clause::from(PointsRangeQuery::new(field, lo, hi));
    let prefix = |field: &str, p: &str| Clause::Prefix(PrefixQuery::new(field, p));
    let none = PointInSetQuery::new("num", 1, 8, Vec::<Vec<u8>>::new()).unwrap();
    let dismax = DisjunctionMaxQuery::new(vec![range("both", 3, 9), prefix("both", "fo")], 0.0);
    let boosted = Clause::Boost(Box::new(BoostQuery::new(prefix("both", "bl"), 3.0)));
    let mut mixed = BooleanQuery::new();
    mixed.should = vec![
        Clause::Phrase(PhraseQuery::new("both", ["red", "fox"])),
        prefix("both", "ree"),
        range("nowhere", 0, 9),
    ];
    let cases: Vec<(Clause, &str)> = vec![
        (range("both", 2, 3), "bc"),
        (range("num", -1, 5), "a"),
        (range("nowhere", 0, 9), ""),
        (range("vec", 0, 9), ""),
        (range("both", 3, 2), ""),
        (none.into(), ""),
        (prefix("both", "re"), "ab"),
        (prefix("num", ""), ""),
        (prefix("nowhere", "re"), ""),
        (Clause::DisjunctionMax(Box::new(dismax)), "ac"),
        (
            Clause::ConstantScore(Box::new(ConstantScoreQuery::new(boosted, 1.0))),
            "c",
        ),
        (Clause::Boolean(Box::new(mixed)), "ab"),
    ];
    let same = |s: &Snapshot, place: &str| {
        for (clause, want) in &cases {
            let want: BTreeSet<Vec<u8>> = want.bytes().map(|b| vec![b]).collect();
            let q = one(clause.clone());
            assert_eq!(keys(&s.search(&q, 9).unwrap()), want, "{place}: {clause:?}");
            assert_eq!(s.count(&q).unwrap(), want.len() as u64);
            let target = KnnTarget::Float(vec![0.0; 4]);
            let near = s.knn("vec", &target, 9, 9, 0, Some(clause)).unwrap();
            assert_eq!(keys(&near), want, "{place}, nearest: {clause:?}");
        }
    };
    let index = VersionedIndex::new(schema).unwrap();
    let own = index.snapshot(1).unwrap().with_own_writes(rows.clone());
    same(&own.unwrap(), "own writes");
    index.apply(2, rows).unwrap();
    same(&index.snapshot(2).unwrap(), "buffered");
    index.seal(&ByteBuffersDirectory::new(), 0).unwrap();
    same(&index.snapshot(2).unwrap(), "sealed");
}

/// Segments with and without a value, and longer ones, read alike.
#[test]
fn columns_are_the_same_buffered_and_sealed() {
    let mut rng = Rng(77);
    let rows: Vec<Row> = (0..3_000).map(|_| Row::random(&mut rng)).collect();
    let index = VersionedIndex::new(schema()).unwrap();
    let key = |i: usize| format!("{i:05}").into_bytes();
    let changes = rows.iter().enumerate();
    let changes = changes.map(|(i, r)| Change::upsert(key(i), r.document()));
    index.apply(1, changes.collect()).unwrap();
    let no_column = |s: &Snapshot, field: &str| {
        let refused = s.columns(&["rank", field], None);
        assert!(matches!(refused, Err(Error::NoColumn(f)) if f == field));
    };
    let read = |s: &Snapshot| {
        let names = COLUMNS.map(|c| c.0);
        let mut out = Vec::new();
        for segment in s.columns(&names, None).unwrap() {
            let reader = segment.reader();
            let docs: Vec<i32> = (0..reader.max_doc).collect();
            let columns = COLUMNS.map(|(name, _, of)| values(reader, name, of, &docs));
            for (i, doc) in docs.into_iter().enumerate() {
                let row = columns.each_ref().map(|c| c[i].clone());
                out.push((s.key(segment.doc_base() + doc).unwrap(), row));
            }
        }
        no_column(s, "body");
        no_column(s, "nowhere");
        no_column(s, "_mvcc_begin");
        // None asked for: what is there, all the same.
        let none = s.columns(&[], None).unwrap();
        assert_eq!(none.iter().map(|s| s.reader().max_doc).sum::<i32>(), 3_000);
        assert!(format!("{none:?}").starts_with("[ColumnSegment"));
        for nowhere in [-1, 3_000] {
            assert!(matches!(s.key(nowhere), Err(Error::NoDocument(_))));
        }
        out
    };
    let buffered = read(&index.snapshot(1).unwrap());
    let want = rows.iter().enumerate();
    let want: Vec<_> = want.map(|(i, r)| (key(i), r.columns())).collect();
    assert!(buffered == want);
    // Rows of a later run ended: each run shows its own.
    let ended = (2_500..2_600).map(|i| Change::delete(key(i)));
    index.apply(2, ended.collect()).unwrap();
    let left = |s: &Snapshot| {
        let mut keys = Vec::new();
        for segment in s.columns(&["rank"], None).unwrap() {
            let shown = |d: &i32| segment.live().is_none_or(|l| l.get(*d as usize));
            let docs = (0..segment.reader().max_doc).filter(shown);
            keys.extend(docs.map(|d| s.key(segment.doc_base() + d).unwrap()));
        }
        keys
    };
    let want_left: Vec<_> = (0..2_500).chain(2_600..3_000).map(key).collect();
    assert!(left(&index.snapshot(2).unwrap()) == want_left);
    index.seal(&ByteBuffersDirectory::new(), 0).unwrap();
    assert_eq!(index.buffered(), 0);
    assert!(read(&index.snapshot(1).unwrap()) == want);
    assert!(left(&index.snapshot(2).unwrap()) == want_left);
    // A filter that no search takes.
    let gone = index.snapshot(1).unwrap();
    let fuzzy = Clause::Fuzzy(FuzzyQuery::new("body", "w1"));
    let refused = gone.columns(&["rank"], Some(&fuzzy));
    assert!(matches!(refused, Err(Error::UnsupportedQuery)));
}

/// An old snapshot reads the runs made for a later one, which go on past what
/// it sees: into the numbers of its own transaction's rows.
#[test]
fn a_run_past_an_old_snapshot_shows_nothing_new() {
    let index = VersionedIndex::new(schema()).unwrap();
    let doc = |n: i64| Document::default().with_number(5, n);
    let rows = |from: i64, to: i64| -> Vec<Change> {
        let rows = (from..to).map(|n| Change::upsert(format!("{n:05}"), doc(n)));
        rows.collect()
    };
    index.apply(1, rows(0, 100)).unwrap();
    let before = index.buffered_bytes();
    let old = index.snapshot(1).unwrap();
    index.apply(2, rows(100, 2_100)).unwrap();
    assert!(before > 100 * 5 && index.buffered_bytes() > before);
    let new = index.snapshot(2).unwrap();
    assert_eq!(new.columns(&["rank"], None).unwrap().len(), 2);
    let mut own = rows(5_000, 5_003);
    own.push(Change::delete("00007"));
    let mine = old.with_own_writes(own).unwrap();
    let segments = mine.columns(&["rank"], None).unwrap();
    assert_eq!(segments.len(), 2);
    assert_eq!(segments[0].reader().max_doc, 2048);
    let mut seen = Vec::new();
    for s in &segments {
        let shown = |d: &i32| s.live().is_none_or(|l| l.get(*d as usize));
        let docs: Vec<i32> = (0..s.reader().max_doc).filter(shown).collect();
        let ranks = values(s.reader(), "rank", DocValuesType::Numeric, &docs);
        for (doc, rank) in docs.iter().zip(ranks) {
            let key = mine.key(s.doc_base() + doc).unwrap();
            let n: i64 = String::from_utf8(key).unwrap().parse().unwrap();
            assert_eq!(rank, [Value::Number(n)]);
            seen.push(n);
        }
    }
    let want = (0..100).filter(|n| *n != 7).chain(5_000..5_003);
    assert_eq!(seen, want.collect::<Vec<_>>());
    for hidden in [7, 103, 2_000] {
        let e = mine.key(hidden);
        assert!(matches!(e, Err(Error::NoDocument(d)) if d == hidden));
    }
}

/// Runs long enough for a skip index: a column in about the order its rows
/// came, one in no order, and both with rows that lack a value, sorted both
/// ways over the buffer, over it and a segment, and over segments alone.
#[test]
fn long_runs_sort_as_their_rows() {
    const ROWS: usize = 40_000;
    let mut rng = Rng(5);
    let row = |i: usize, rng: &mut Rng| Row {
        body: vec![format!("w{}", rng.next(4)); 1 + i % 3],
        tags: BTreeSet::new(),
        numbers: match rng.next(8) {
            0 if i > ROWS / 2 => Vec::new(),
            // In one block only, which leaves the others apart.
            1 if i < 2_000 => vec![i64::MIN],
            2 if i < 2_000 => vec![i64::MAX],
            3 => vec![(i / 3) as i64, (i / 3 + rng.next(90) as usize) as i64],
            _ => vec![(i / 3) as i64],
        },
        place: None,
        vector: None,
    };
    let index = VersionedIndex::new(schema()).unwrap();
    let key = |i: usize| format!("{i:05}").into_bytes();
    let mut state = State::new();
    let commit = |ts: u64, ids: Vec<usize>, state: &mut State, rng: &mut Rng| {
        let mut changes = Vec::new();
        for i in ids {
            let row = row(i, rng);
            changes.push(Change::upsert(key(i), row.document()));
            state.insert(key(i), row);
        }
        index.apply(ts, changes).unwrap();
    };
    commit(1, (0..ROWS / 2).collect(), &mut state, &mut rng);
    let mut dirs = vec![(1, None)];
    let sealed = ByteBuffersDirectory::new();
    dirs.push((2, Some(&sealed)));
    let again = ByteBuffersDirectory::new();
    dirs.push((3, Some(&again)));
    for (step, seal) in dirs {
        if let Some(dir) = seal {
            check_long(&index.snapshot(step).unwrap(), &state, false);
            index.seal(dir, step).unwrap();
        }
        check_long(&index.snapshot(step).unwrap(), &state, step == 1);
        let more = match step {
            1 => (ROWS / 2..ROWS).chain((0..50).map(|i| i * 7)).collect(),
            _ => (0..4_500).map(|i| (i * 11) % ROWS).collect(),
        };
        let more: BTreeSet<usize> = more;
        commit(step + 1, more.into_iter().collect(), &mut state, &mut rng);
    }
    check_long(&index.snapshot(4).unwrap(), &state, false);
}

fn check_long(snapshot: &Snapshot, state: &State, runs: bool) {
    let mut order = Vec::new();
    let mut any = false;
    for segment in snapshot.columns(&["rank"], None).unwrap() {
        let info = segment.reader().field_infos().field_by_name("rank");
        let indexed =
            info.is_some_and(|f| f.doc_values_skip_index_type != DocValuesSkipIndexType::None);
        any |= indexed;
        if indexed {
            // A search for the documents with a value counts them by it.
            let reader = segment.reader();
            let mut values = reader.numeric_doc_values("rank").unwrap().unwrap();
            let have = (0..reader.max_doc).filter(|d| values.advance_exact(*d).unwrap());
            let have = have.count() as i32;
            let leaf = reader.field_exists_leaf("rank", None).unwrap();
            assert_eq!(leaf.skipper_doc_count, Some(have));
        }
        let shown = |d: &i32| segment.live().is_none_or(|l| l.get(*d as usize));
        let docs = (0..segment.reader().max_doc).filter(shown);
        order.extend(docs.map(|d| snapshot.key(segment.doc_base() + d).unwrap()));
    }
    assert!(any || !runs, "no run has a skip index");
    let word = one(term("body", "w1"));
    for (query, descending, nulls_first) in [None, Some(&word)]
        .into_iter()
        .flat_map(|q| (0..4).map(move |i| (q, i & 1 > 0, i & 2 > 0)))
    {
        for (field, column) in [("rank", 1), ("num", 0)] {
            let mut want: Vec<&Vec<u8>> = order
                .iter()
                .filter(|k| query.is_none() || state[*k].body[0] == "w1")
                .collect();
            want.sort_by_cached_key(|k| {
                let mut values = state[*k].columns()[column].clone().into_iter();
                let value = match descending {
                    true => values.next_back(),
                    false => values.next(),
                };
                let value = value.map(|v| match v {
                    Value::Number(n) if descending => -i128::from(n),
                    Value::Number(n) => i128::from(n),
                    Value::Bytes(_) => unreachable!(),
                });
                (value.is_some() == nulls_first, value)
            });
            let by = [SortKey::Field {
                name: field.into(),
                descending,
                nulls_first,
            }];
            for k in [1, 10, 3_000] {
                let hits = snapshot.search_sorted(query, &by, k).unwrap();
                let got: Vec<&Vec<u8>> = hits.iter().map(|h| &h.key).collect();
                assert_eq!(got, want[..k.min(want.len())], "{k} by {by:?}");
            }
        }
    }
}

/// What a sort answers without rows, keys or a query, and by a field that
/// has no column.
#[test]
fn a_sort_by_little_or_nothing() {
    let index = VersionedIndex::new(schema()).unwrap();
    let by = |name: &str| [SortKey::ascending(name)];
    let empty = index.snapshot(0).unwrap();
    assert!(empty
        .search_sorted(None, &by("rank"), 5)
        .unwrap()
        .is_empty());
    let rows = [
        ("a", Some(3)),
        ("b", None),
        ("c", Some(1)),
        ("d", Some(i64::MAX)),
    ];
    let rows = rows.map(|(key, n)| {
        let doc = Document::default().with_text(0, &[key]);
        Change::upsert(key, n.map_or(doc.clone(), |n| doc.with_number(5, n)))
    });
    index.apply(1, rows.to_vec()).unwrap();
    let sealed = ByteBuffersDirectory::new();
    for seal in [false, true] {
        if seal {
            index.seal(&sealed, 1).unwrap();
        }
        let s = index.snapshot(1).unwrap();
        let keys = |query: Option<&BooleanQuery>, by: &[SortKey], k| {
            let hits = s.search_sorted(query, by, k).unwrap();
            assert!(hits.iter().all(|h| h.score == 0.0));
            let keys: Vec<u8> = hits.into_iter().flat_map(|h| h.key).collect();
            String::from_utf8(keys).unwrap()
        };
        assert_eq!(keys(None, &by("rank"), 0), "");
        assert_eq!(keys(None, &by("rank"), usize::MAX), "cadb");
        assert_eq!(keys(None, &[SortKey::descending("rank")], 9), "bdac");
        // Without a query there is no score, and without a key the order in
        // which the rows came.
        assert_eq!(keys(None, &[], 3), "abc");
        assert_eq!(keys(None, &[SortKey::Score], 9), "abcd");
        assert_eq!(keys(Some(&one(term("body", "c"))), &[], 9), "c");
        assert_eq!(keys(Some(&one(term("body", "z"))), &by("rank"), 9), "");
        for field in ["body", "nowhere", "_mvcc_begin"] {
            let refused = s.search_sorted(None, &by(field), 1);
            assert!(matches!(refused, Err(Error::NoColumn(f)) if f == field));
        }
        // Scores are those of a search.
        let q = one(term("body", "a"));
        let sorted = s.search_sorted(Some(&q), &[SortKey::Score], 9).unwrap();
        let found = s.search(&q, 9).unwrap();
        assert_eq!(format!("{sorted:?}"), format!("{found:?}"));
    }
}

/// A field whose terms, or points, are not its doc values: a sealed
/// segment's search must not skip through them.
#[test]
fn a_sort_reads_nothing_into_terms_and_points_that_differ() {
    let none = DocValuesSkipIndexType::None;
    let words = FieldInfo::new("title", 0)
        .with_index_options(IndexOptions::Docs)
        .with_omit_norms(true)
        .with_doc_values(DocValuesType::Sorted, none, -1);
    let short = FieldInfo::new("short", 1)
        .with_points(1, 1, 4)
        .with_doc_values(DocValuesType::Numeric, none, -1);
    let index = VersionedIndex::new(Schema::new(vec![words, short]).unwrap()).unwrap();
    const ROWS: i64 = 9_000;
    // The later, the smaller.
    let rows = (0..ROWS).map(|i| {
        let mut doc = Document::default().with_number(1, ROWS - i);
        doc = doc.with_bytes(0, format!("the {:05}", ROWS - i).as_bytes());
        let mut terms = InvertedTerms::new();
        terms.push::<&[u8]>(format!("{:05}", i % 50).as_bytes(), 1, &[], &[], &[]);
        doc.inverted.push(InvertedField {
            field_number: 0,
            terms,
            norm: None,
        });
        doc.points.push(StoredField {
            field_number: 1,
            value: FieldValue::Binary((i as i32).to_be_bytes().to_vec()),
        });
        Change::upsert(format!("{i:05}"), doc)
    });
    index.apply(1, rows.collect()).unwrap();
    index.seal(&ByteBuffersDirectory::new(), 1).unwrap();
    let s = index.snapshot(1).unwrap();
    for field in ["title", "short"] {
        for (key, want) in [
            (SortKey::ascending(field), ["08999", "08998"]),
            (SortKey::descending(field), ["00000", "00001"]),
        ] {
            let hits = s.search_sorted(None, &[key], 2).unwrap();
            let got: Vec<_> = hits.iter().map(|h| h.key.as_slice()).collect();
            assert_eq!(got, want.map(str::as_bytes), "{field}");
        }
    }
}

/// What a buffer reports covers its vectors, their graph, its keys and its
/// versions, each counted once.
#[test]
fn a_buffers_bytes_cover_what_it_holds() {
    let schema = || {
        let (encoding, near) = (VectorEncoding::Float32, VectorSimilarityFunction::Euclidean);
        Schema::new(vec![
            FieldInfo::new("v", 0).with_vectors(256, encoding, near)
        ])
        .unwrap()
    };
    let bytes = |vectors: bool, key: usize| {
        let index = VersionedIndex::new(schema()).unwrap();
        let empty = index.buffered_bytes();
        let row = |n: usize| {
            let doc = Document::default();
            let doc = if vectors {
                doc.with_vector("v", vec![n as f32; 256])
            } else {
                doc
            };
            Change::upsert(format!("{n:0key$}"), doc)
        };
        index.apply(1, (0..1_000).map(row).collect()).unwrap();
        index.buffered_bytes() - empty
    };
    let rows = bytes(false, 8);
    // Begin, key, its end, its predecessor and its place by hash.
    let each = 8 + 8 + 8 + 4 + 12;
    assert!((1_000 * each..4_000 * each).contains(&rows), "{rows}");
    let keys = bytes(false, 508) - rows;
    assert!((500_000..=1_100_000).contains(&keys), "{keys}");
    let vectors = bytes(true, 8) - rows;
    // 256 components, and 33 neighbours of the graph.
    let each = 1_024 + 33 * 8;
    assert!((1_000 * each..1_300 * each).contains(&vectors), "{vectors}");

    // Deletes of sealed rows wait for a seal too.
    let index = VersionedIndex::new(schema()).unwrap();
    let key = |n: usize| format!("{n:0100}");
    let row = |n| Change::upsert(key(n), Document::default());
    index.apply(1, (0..1_000).map(row).collect()).unwrap();
    index.seal(&ByteBuffersDirectory::new(), 0).unwrap();
    let before = index.buffered_bytes();
    assert_eq!(index.buffered_ends_bytes(), 0);
    let deletes = (0..1_000).map(|n| Change::delete(key(n))).collect();
    index.apply(2, deletes).unwrap();
    let ends = index.buffered_bytes() - before;
    assert_eq!(index.buffered_ends_bytes(), ends);
    assert!((100_000..500_000).contains(&ends), "{ends}");
}

/// What a merge's caller holds is taken once all is written and before the
/// swap, and not at all when the merge fails.
#[test]
fn a_merge_is_swapped_in_while_its_caller_holds() {
    let index = VersionedIndex::new(schema()).unwrap();
    let dirs = [(); 2].map(|()| ByteBuffersDirectory::new());
    for (ts, dir) in (1..).zip(&dirs) {
        let row = Change::upsert(format!("{ts}"), Document::default());
        index.apply(ts, vec![row]).unwrap();
        index.seal(dir, 0).unwrap();
    }
    let lock = std::sync::Mutex::new(0);
    let hold = || {
        assert_eq!(index.segments(0).len(), 2);
        let mut calls = lock.lock().unwrap();
        *calls += 1;
        calls
    };
    let sources: [&dyn Directory; 2] = [&dirs[0], &dirs[1]];
    let fail = |_: &mut lucene_index::index_writer::IndexWriter<'_>| {
        Err(lucene_index::index_writer::Error::MergeAborted)
    };
    let into = ByteBuffersDirectory::new();
    assert!(index.merge_holding(&sources, &into, 0, fail, hold).is_err());
    assert_eq!(*lock.lock().unwrap(), 0);

    index.snapshot(2).unwrap();
    let into = ByteBuffersDirectory::new();
    let (stats, calls) = index
        .merge_holding(&sources, &into, 1, |_| Ok(()), hold)
        .unwrap();
    assert!(lock.try_lock().is_err());
    assert_eq!((*calls, stats.versions, stats.horizon), (1, 2, 1));
    assert_eq!(index.segments(0).len(), 1);
    drop(calls);
    // The horizon does not go back.
    let last = ByteBuffersDirectory::new();
    let again = index.merge(&[&into], &last, 0).unwrap();
    assert_eq!(again.horizon, 1);
}

#[test]
fn a_segment_read_from_elsewhere_keeps_its_ends() {
    let index = VersionedIndex::new(schema()).unwrap();
    let dirs = [(); 2].map(|()| ByteBuffersDirectory::new());
    let rows = ["a", "b"].map(|key| Change::upsert(key, body("x")));
    index.apply(1, rows.to_vec()).unwrap();
    index.seal(&dirs[0], 0).unwrap().unwrap();
    index.apply(2, vec![Change::delete("a")]).unwrap();
    let before = index.snapshot(2).unwrap();
    let to = copied(&dirs[0]);
    assert!(index.reopen(&to).unwrap());
    for ts in [1, 2] {
        assert_eq!(count(&index, ts, "x"), 3 - ts);
    }
    index.apply(3, vec![Change::delete("b")]).unwrap();
    assert_eq!(count(&index, 3, "x"), 0);
    // A snapshot from before reads on, and a merge takes either directory.
    assert_eq!(before.count(&one(term("body", "x"))).unwrap(), 1);
    index.merge(&[&dirs[0]], &dirs[1], 2).unwrap();
    assert_eq!(count(&index, 2, "x"), 1);
    assert!(!index.reopen(&to).unwrap());
    let e = index.reopen(&ByteBuffersDirectory::new()).err();
    assert!(matches!(e, Some(Error::Corrupt(_))), "{e:?}");
    assert_eq!(count(&index, 3, "x"), 0);
}

/// The copy differs in a key, which no reader of the old one would see.
#[test]
fn a_reopened_segment_is_read_from_its_new_place() {
    let index = VersionedIndex::new(schema()).unwrap();
    let dir = ByteBuffersDirectory::new();
    index
        .apply(1, vec![Change::upsert("key", body("x"))])
        .unwrap();
    index.seal(&dir, 0).unwrap().unwrap();
    let to = ByteBuffersDirectory::new();
    for name in dir.list_all().unwrap() {
        let mut bytes = dir.open(&name).unwrap().to_vec();
        if name == "mvcc.keys" {
            // The last byte before the footer.
            let at = bytes.len() - 17;
            assert_eq!(bytes[at], b'y');
            bytes[at] = b'n';
        }
        let mut out = to.create_output(&name).unwrap();
        out.write_bytes(&bytes);
        out.close().unwrap();
    }
    let key = |index: &VersionedIndex| {
        let snapshot = index.snapshot(1).unwrap();
        let hits = snapshot.search(&one(term("body", "x")), 1).unwrap();
        hits[0].key.clone()
    };
    assert_eq!(key(&index), b"key");
    assert!(index.reopen(&to).unwrap());
    assert_eq!(key(&index), b"ken");
}
