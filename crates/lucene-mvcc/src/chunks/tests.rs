#![cfg(test)]
#![allow(clippy::arithmetic_side_effects)]

use lucene_codecs::field_infos::{DocValuesSkipIndexType, DocValuesType, FieldInfo, IndexOptions};
use lucene_index::index_writer::{InvertedField, InvertedTerms};
use lucene_search::points_query::pack_i64;
use lucene_search::query::{BooleanQuery, Clause, PointsRangeQuery, PrefixQuery, TermQuery};

use super::shared::Held;
use super::*;
use crate::buffer::Batch;
use crate::document::{Document, Schema};

#[test]
fn few_runs_and_each_document_encoded_a_few_times() {
    for step in [1usize, 7, 300, 1024, 5000] {
        let (mut kept, mut len, mut encoded) = (Vec::new(), 0, 0usize);
        while len < 100_000 {
            len += step;
            let (start, stay) = next_run(&kept, len);
            kept.truncate(stay);
            assert_eq!(start, kept.last().map_or(0, |c: &(usize, usize)| c.1));
            kept.push((start, len));
            // The tail is encoded at each step; the rest is what counts.
            if len - start > SMALLEST {
                encoded += len - start;
            }
        }
        assert!(kept.len() <= 9, "{kept:?} at steps of {step}");
        assert!(encoded <= 12 * len, "{encoded} at steps of {step}");
    }
}

#[test]
fn a_run_shows_what_the_mask_shows() {
    let bits = |len: usize| {
        let mut b = FixedBitSet::new(len);
        (0..len)
            .filter(|d| d % 3 != 0 && d % 7 != 2)
            // FBS: `d` is below `len`, its length.
            .for_each(|d| b.set(d));
        b
    };
    for (start, end, seen) in [
        (0, 200, 200),
        (64, 192, 200),
        (5, 70, 100),
        (63, 64, 64),
        (100, 300, 130),
    ] {
        let mask = Mask {
            bits: Arc::new(bits(seen)),
            visible: 1,
            len: seen,
            totals: Vec::new(),
        };
        let live = slice(&mask.bits, start, end - start);
        assert_eq!(live.len(), end - start);
        for d in start..end {
            assert_eq!(live.get(d - start), mask.sees(d), "{d} of {start}..{end}");
        }
        assert_eq!(
            live.cardinality(),
            (start..end).filter(|&d| mask.sees(d)).count()
        );
    }
}

#[test]
fn hidden_documents_are_counted_alike_as_a_list_and_as_bits() {
    let mut live = FixedBitSet::new(1000);
    // FBS: below its length, 1,000.
    (0..1000).filter(|d| d % 4 != 0).for_each(|d| live.set(d));
    for step in [3usize, 100] {
        let docs = Docs::new((0..1000).step_by(step), 1000);
        assert_eq!(matches!(docs, Docs::Few(_)), step == 100);
        let want = (0..1000).step_by(step).filter(|d| d % 4 == 0).count();
        assert_eq!(docs.hidden(&live), want as i64);
        assert!(docs.bytes() > 0);
    }
}

fn request(word: &str) -> Request {
    let term = TermQuery::new("body", word.as_bytes().to_vec());
    Request::new(&schema(), &Clause::Term(term)).unwrap()
}

/// `n` documents "a b{i}", two in three of them with the number `i`.
fn batch(n: usize) -> Batch {
    let mut batch = Batch::default();
    for i in 0..n {
        let mut terms = InvertedTerms::new();
        for t in ["a".to_string(), format!("b{i}")] {
            terms.push::<&[u8]>(t.as_bytes(), 1, &[], &[], &[]);
        }
        let field = InvertedField {
            field_number: 0,
            terms,
            norm: Some(2),
        };
        let mut doc = Document {
            inverted: vec![field],
            ..Document::default()
        };
        if i % 3 > 0 {
            doc = doc.with_long(1, i as i64).with_number(1, i as i64);
        }
        batch.push(i.to_be_bytes().to_vec(), doc);
    }
    batch
}

fn schema() -> Schema {
    let body = FieldInfo::new("body", 0).with_index_options(IndexOptions::DocsAndFreqs);
    let number = |name, n| {
        FieldInfo::new(name, n)
            .with_points(1, 1, 8)
            .with_doc_values(DocValuesType::Numeric, DocValuesSkipIndexType::None, -1)
    };
    Schema::new(vec![body, number("n", 1), number("m", 2)]).unwrap()
}

/// A buffer of [`batch`]'s documents.
fn buffer(n: usize) -> Buffer {
    let buffer = Buffer::new(Arc::new(schema())).unwrap();
    buffer.push(1, batch(n)).unwrap();
    buffer
}

fn view(b: &Buffer, r: &Request, mask: &Mask) -> Vec<View> {
    b.chunks.view(b, r, &terms(r), mask).unwrap()
}

#[test]
fn the_last_few_requests_are_kept_and_shared() {
    let b = buffer(3_000);
    let mask = b.versions.visible_at(1);
    let first = view(&b, &request("a"), &mask);
    for i in 0..REQUESTS {
        view(&b, &request(&format!("b{i}")), &mask);
        // Asked for again, it stays.
        let again = view(&b, &request("a"), &mask);
        assert!(Arc::ptr_eq(&first[0].chunk, &again[0].chunk));
    }
    let kept = |word: &str| {
        let r = request(word);
        b.chunks.lock().iter().any(|e| e.request.same(&r))
    };
    assert_eq!(b.chunks.lock().len(), REQUESTS);
    assert!(kept("a") && !kept("b0") && kept("b1"));
    // A search that got less far does not take the place of one further on.
    b.chunks.put(&request("a"), Kept::default(), 3_000);
    let again = view(&b, &request("a"), &mask);
    assert!(Arc::ptr_eq(&first[0].chunk, &again[0].chunk));
}

#[test]
fn a_kept_request_is_charged_for_its_own_terms() {
    let b = buffer(1_024);
    let mask = b.versions.visible_at(1);
    // Two take more than half of what is allowed each, all in terms.
    let long = |c: &str| request(&c.repeat(LEAST_BYTES / 2 + 1));
    for r in [request("a"), long("y"), long("z")] {
        view(&b, &r, &mask);
    }
    let entries = b.chunks.lock();
    assert_eq!(entries.len(), 1);
    assert!(entries[0].request.same(&long("z")));
}

#[test]
fn runs_past_the_bytes_allowed_are_dropped_but_the_latest() {
    let b = buffer(2_000);
    let mask = b.versions.visible_at(1);
    let run = Arc::clone(&view(&b, &request("a"), &mask)[0].chunk);
    let copies = LEAST_BYTES / run.bytes();
    let put = |word: &str, n: usize| {
        let kept = Kept {
            chunks: vec![Arc::clone(&run); n],
            matched: Vec::new(),
        };
        b.chunks.put(&request(word), kept, 0);
        b.chunks.lock().len()
    };
    assert_eq!(put("b1", copies / 2), 2);
    assert_eq!(put("b2", copies * 2), 1);
    assert_eq!(put("b3", 1), 1);
    assert_eq!(put("b4", 1), 2);
}

#[test]
fn a_long_buffer_is_read_a_part_at_a_time() {
    let b = buffer(LARGEST + 10);
    let spans = |b: &Buffer| {
        let mask = b.versions.visible_at(1);
        let views = view(b, &request("a"), &mask);
        let spans = views.iter().map(|v| (v.chunk.start, v.chunk.end));
        (spans.collect::<Vec<_>>(), Arc::clone(&views[0].chunk))
    };
    let (first, run) = spans(&b);
    assert_eq!(first, [(0, LARGEST), (LARGEST, LARGEST + 10)]);
    // A full run is never encoded again, whatever follows it.
    b.push(1, batch(LARGEST)).unwrap();
    let (then, same_run) = spans(&b);
    assert_eq!(
        then,
        [
            (0, LARGEST),
            (LARGEST, 2 * LARGEST),
            (2 * LARGEST, 2 * LARGEST + 10)
        ]
    );
    assert!(Arc::ptr_eq(&run, &same_run));
}

#[test]
fn aligned_runs_are_few_and_shared_by_longer_buffers() {
    let mut encoded = 0;
    let mut before: Vec<(usize, usize)> = Vec::new();
    for len in (0..200_000).step_by(777) {
        let runs = aligned(len);
        assert_eq!(runs.first().map_or(0, |r| r.0), 0);
        assert_eq!(runs.last().map_or(0, |r| r.1), len);
        assert!(runs.windows(2).all(|w| w[0].1 == w[1].0));
        assert!(runs.iter().all(|r| r.0 < r.1 && r.1 - r.0 <= LARGEST));
        assert!(runs.len() <= len / LARGEST + 7, "{runs:?}");
        let new = runs.iter().filter(|r| !before.contains(r));
        encoded += new
            .map(|r| r.1 - r.0)
            .filter(|n| *n >= SMALLEST)
            .sum::<usize>();
        before = runs;
    }
    assert!(encoded <= 7 * 200_000, "{encoded}");
}

/// A word, and a range of field `field`.
fn with_range(word: &str, field: &str) -> Request {
    let mut q = BooleanQuery::new();
    let term = TermQuery::new("body", word.as_bytes().to_vec());
    q.must.push(Clause::Term(term));
    q.filter.push(PointsRangeQuery::new(field, 5, 9).into());
    Request::new(&schema(), &Clause::Boolean(Box::new(q))).unwrap()
}

#[test]
fn points_are_kept_whatever_the_words() {
    let b = buffer(3_500);
    let at = |b: &Buffer, r: &Request| -> Vec<((usize, usize), Arc<Points>)> {
        let views = view(b, r, &b.versions.visible_at(1));
        let points = views.iter().map(|v| {
            let run = (v.chunk.start, v.chunk.end);
            (run, Arc::clone(v.chunk.points.as_ref().unwrap()))
        });
        points.collect()
    };
    let first = at(&b, &with_range("a", "n"));
    let spans: Vec<_> = first.iter().map(|(r, _)| *r).collect();
    assert_eq!(spans, [(0, 2048), (2048, 3072), (3072, 3500)]);
    let same = |a: &[((usize, usize), Arc<Points>)], b: &[((usize, usize), Arc<Points>)]| {
        let pairs = a.iter().zip(b);
        pairs.filter(|(a, b)| Arc::ptr_eq(&a.1, &b.1)).count()
    };
    assert_eq!(same(&first, &at(&b, &with_range("b1", "n"))), 3);
    assert_eq!(same(&first, &at(&b, &with_range("a", "m"))), 0);
    for ((start, end), points) in &first {
        let reader = points.reader();
        let all = pack_i64(i64::MIN)..=pack_i64(i64::MAX);
        let mut docs = reader.range_query(1, all.start(), all.end()).unwrap();
        docs.sort_unstable();
        let want = (*start..*end).filter(|i| i % 3 > 0);
        let want: Vec<i32> = want.map(|i| (i - start) as i32).collect();
        assert_eq!(docs, want);
        assert!(points.bytes() > 0);
        assert!(reader.field(2).is_none());
    }
    // More documents: the last run is made again, and one it takes in is gone.
    b.push(1, batch(1_000)).unwrap();
    let then = at(&b, &with_range("b2", "n"));
    let spans: Vec<_> = then.iter().map(|(r, _)| *r).collect();
    assert_eq!(spans, [(0, 4096), (4096, 4500)]);
    assert_eq!(same(&first, &then), 0);
    // An older snapshot with other words uses the runs of the later one.
    let mut old = b.versions.visible_at(1);
    old.len = 3_500;
    let views = view(&b, &with_range("b3", "n"), &old);
    let run = views[0].chunk.points.as_ref().unwrap();
    assert!(views.len() == 1 && Arc::ptr_eq(run, &then[0].1));
    let runs = |n: i32| b.chunks.points.runs(&[n]);
    assert_eq!((runs(1), runs(2)), (2, 3));
}

#[test]
fn requests_that_read_the_same_share_runs() {
    let request = |c: Clause| Request::new(&schema(), &c).unwrap();
    let prefix = |p: &str| request(Clause::Prefix(PrefixQuery::new("body", p)));
    assert!(prefix("b").same(&prefix("b")));
    assert!(!prefix("b").same(&prefix("b1")));
    let range = |field: &str, to| request(PointsRangeQuery::new(field, 0, to).into());
    assert!(range("n", 3).same(&range("n", 4)));
    assert!(!range("n", 3).same(&range("m", 3)));
    assert!(!range("n", 3).same(&prefix("b")));
}

#[test]
fn patterns_look_at_new_terms_alone() {
    let b = buffer(2_000);
    let body = |c: Clause| Request::new(&schema(), &c).unwrap();
    let prefix = body(Clause::Prefix(PrefixQuery::new("body", "b1")));
    let found = |n: u32| {
        let views = view(&b, &prefix, &b.versions.visible_at(1));
        assert!(views.iter().all(|v| v.live.is_none()));
        let kept = b.chunks.get(&prefix).matched;
        // "a" is each buffer's first term, and stands for one.
        assert_eq!(kept.iter().map(|m| m.seen).collect::<Vec<_>>(), [n + 1]);
        kept[0].terms.len()
    };
    // 1, 10 to 19, 100 to 199 and 1,000 to 1,999.
    assert_eq!(found(2_000), 1_111);
    assert_eq!(found(2_000), 1_111);
    // The same terms again, then new ones.
    b.push(1, batch(500)).unwrap();
    assert_eq!(found(2_000), 1_111);
    b.push(1, batch(12_000)).unwrap();
    assert_eq!(found(12_000), 3_111);
}

#[test]
fn columns_are_kept_by_field() {
    let b = buffer(3_500);
    let at = |fields: &[i32], len| b.chunks.columns(&b, fields, len).unwrap();
    let first = at(&[1], 3_500);
    let starts = |runs: &[Arc<Columns>]| runs.iter().map(|r| r.start).collect::<Vec<_>>();
    assert_eq!(starts(&first), [0, 2048, 3072]);
    assert_eq!(first.iter().map(|r| r.len()).sum::<usize>(), 3_500);
    let same = |a: &[Arc<Columns>], b: &[Arc<Columns>]| {
        let pairs = a.iter().zip(b);
        pairs.filter(|(a, b)| Arc::ptr_eq(a, b)).count()
    };
    assert_eq!(same(&first, &at(&[1], 3_500)), 3);
    // No document has the other field: a segment without it.
    for run in at(&[2], 3_500) {
        assert!(run.reader.field_infos().fields.is_empty());
        assert_eq!(run.bytes(), 0);
    }
    for run in &first {
        let info = &run.reader.field_infos().fields;
        assert_eq!((info.len(), info[0].point_dimension_count), (1, 0));
        assert!(run.bytes() > 0);
        assert!(run.reader.doc_values_for_field(1).is_some());
    }
    assert_eq!(same(&first, &at(&[1, 2], 3_500)), 0);
    // More documents: the last run is made again. An older snapshot uses it.
    b.push(1, batch(1_000)).unwrap();
    let then = at(&[1], 4_500);
    assert_eq!(starts(&then), [0, 4096]);
    let old = at(&[1], 3_500);
    assert!(old.len() == 1 && Arc::ptr_eq(&old[0], &then[0]));
    assert_eq!(b.chunks.columns.runs(&[1]), 2);
}

/// A run that takes so many bytes.
struct Fake(usize);

impl Held for Fake {
    fn bytes(&self) -> usize {
        self.0
    }
}

#[test]
fn fields_asked_for_last_stay() {
    let shared = Shared::<Fake>::default();
    let get = |field: i32, bytes| {
        let run = shared.get(&[field], (0, 10), 0, || Ok(Fake(bytes)));
        run.unwrap().0
    };
    let some = LEAST_BYTES / 3;
    assert_eq!(
        (get(1, some), get(2, some), get(3, some)),
        (some, some, some)
    );
    // Kept, and the latest again.
    assert_eq!(get(1, 7), some);
    get(4, some);
    let runs = |f: i32| shared.runs(&[f]);
    assert_eq!((runs(1), runs(2), runs(3), runs(4)), (1, 0, 1, 1));
    let failed = shared.get(&[5], (0, 10), 0, || Err(Error::Full));
    assert!(matches!(failed, Err(Error::Full)));
    assert_eq!((runs(5), runs(1), shared.reach(&[5])), (0, 1, 0));
    assert_eq!(shared.reach(&[1]), 10);
}
