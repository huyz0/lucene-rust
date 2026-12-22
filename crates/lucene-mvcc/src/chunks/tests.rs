#![cfg(test)]
#![allow(clippy::arithmetic_side_effects)]

use lucene_codecs::field_infos::{FieldInfo, IndexOptions};
use lucene_index::index_writer::{InvertedField, InvertedTerms};
use lucene_search::live_segment::live_request;
use lucene_search::query::{Clause, TermQuery};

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
        let chunk = Chunk {
            start,
            end,
            segment: LiveSegment::build(&[], 0, &[]).unwrap(),
            docs: Vec::new(),
        };
        let live = chunk.live(&mask);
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

fn request(word: &str) -> LiveRequest {
    let term = TermQuery::new("body", word.as_bytes().to_vec());
    live_request(&Clause::Term(term)).unwrap()
}

/// `n` documents "a b{i}".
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
        let doc = Document {
            inverted: vec![field],
            vectors: Vec::new(),
        };
        batch.push(i.to_be_bytes().to_vec(), doc);
    }
    batch
}

/// A buffer of [`batch`]'s documents.
fn buffer(n: usize) -> Buffer {
    let body = FieldInfo::new("body", 0).with_index_options(IndexOptions::DocsAndFreqs);
    let buffer = Buffer::new(Arc::new(Schema::new(vec![body]).unwrap())).unwrap();
    buffer.push(1, batch(n)).unwrap();
    buffer
}

fn view(b: &Buffer, r: &LiveRequest, mask: &Mask) -> Vec<View> {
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
        b.chunks.lock().iter().any(|e| same(&e.request, &r))
    };
    assert_eq!(b.chunks.lock().len(), REQUESTS);
    assert!(kept("a") && !kept("b0") && kept("b1"));
    // A search that got less far does not take the place of one further on.
    b.chunks.put(&request("a"), Vec::new(), 3_000);
    let again = view(&b, &request("a"), &mask);
    assert!(Arc::ptr_eq(&first[0].chunk, &again[0].chunk));
}

#[test]
fn runs_past_the_bytes_allowed_are_dropped_but_the_latest() {
    let b = buffer(2_000);
    let mask = b.versions.visible_at(1);
    let run = Arc::clone(&view(&b, &request("a"), &mask)[0].chunk);
    let copies = LEAST_BYTES / run.bytes();
    let put = |word: &str, n: usize| {
        b.chunks.put(&request(word), vec![Arc::clone(&run); n], 0);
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
