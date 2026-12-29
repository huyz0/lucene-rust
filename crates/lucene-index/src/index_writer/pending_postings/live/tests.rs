#![cfg(test)]
// Test arithmetic on small constants; see docs/arithmetic-gate.md.
#![allow(clippy::arithmetic_side_effects)]

use lucene_codecs::field_infos::IndexOptions;
use lucene_codecs::postings_writer::TermSource;

use super::super::super::explicit::{InvertedField, InvertedTerm};
use super::super::{SEALED_DOCS, SIZED_FIELDS};
use super::*;

const FULL: IndexOptions = IndexOptions::DocsAndFreqsAndPositionsAndOffsets;

fn term(t: &str, positions: &[i32], payload: &[u8]) -> InvertedTerm {
    InvertedTerm {
        term: t.as_bytes().to_vec(),
        freq: i32::try_from(positions.len()).unwrap(),
        positions: positions.to_vec(),
        offsets: positions.iter().map(|&p| (p * 4, p * 4 + 3)).collect(),
        payloads: positions.iter().map(|_| payload.to_vec()).collect(),
    }
}

fn add(p: &mut PendingPostings, doc: i32, terms: Vec<InvertedTerm>) {
    let field = InvertedField {
        field_number: 0,
        terms: terms.into(),
        norm: None,
    };
    p.add_field(doc, &field, FULL).unwrap();
}

/// Documents `0..n`: "a" in each (doc % 3 + 1 times), "b" in the even
/// ones, a payload on "b" in every fourth.
fn buffer(n: i32) -> PendingPostings {
    let mut p = PendingPostings::default();
    p.seal_blocks();
    fill(&mut p, 0..n);
    p
}

fn fill(p: &mut PendingPostings, docs: std::ops::Range<i32>) {
    for doc in docs {
        let a: Vec<i32> = (0..=doc % 3).map(|k| k * 2).collect();
        let mut terms = vec![term("a", &a, b"")];
        if doc % 2 == 0 {
            let payload: &[u8] = if doc % 4 == 0 { b"pp" } else { b"" };
            terms.push(term("b", &[7], payload));
        }
        add(p, doc, terms);
    }
}

/// A buffered term reads back as the flush lays it out, with and
/// without its occurrences; a term the buffer lacks is `None`.
#[test]
fn a_buffered_term_reads_as_the_flush_lays_it_out() {
    let p = buffer(300);
    let flushed = p.flushed(None).unwrap();
    let lists = flushed.term_lists();
    let runs = p.live_field(0).unwrap();
    for t in ["a", "b"] {
        let want = lists[0]
            .2
            .iter()
            .find(|v| v.term() == t.as_bytes())
            .unwrap();
        let full = runs
            .live_term(t.as_bytes(), true, 0..i32::MAX)
            .unwrap()
            .unwrap();
        assert_eq!(full.docs, want.docs(), "{t}");
        assert_eq!(full.position_lists(), want.position_lists(), "{t}");
        assert_eq!(full.offset_lists(), want.offset_lists(), "{t}");
        for i in 0..full.position_lists() {
            assert_eq!(full.positions(i), want.positions(i), "{t} doc {i}");
            assert_eq!(full.offsets(i), want.offsets(i), "{t} doc {i}");
        }
        assert_eq!(full.payload_lengths, want.payload_lengths(), "{t}");
        assert_eq!(full.payload_bytes, want.payload_bytes(), "{t}");
        let docs = runs
            .live_term(t.as_bytes(), false, 0..i32::MAX)
            .unwrap()
            .unwrap();
        assert_eq!(docs.docs, want.docs(), "{t}");
        assert!(docs.positions.is_empty() && docs.payload_bytes.is_empty());
    }
    assert!(runs.live_term(b"c", true, 0..i32::MAX).unwrap().is_none());
    assert!(runs.live_stats().payloads);
}

/// The statistics count every buffered document, and a rollback takes
/// back what the undone documents added.
#[test]
fn statistics_follow_adds_and_rollbacks() {
    let mut p = buffer(300);
    let want = LiveFieldStats {
        num_terms: 2,
        // "a" in all 300, "b" in 150.
        sum_doc_freq: 450,
        // "a" 1+2+3 per three documents, "b" once each.
        sum_total_term_freq: 600 + 150,
        doc_count: 300,
        payloads: true,
    };
    assert_eq!(p.live_field(0).unwrap().live_stats(), want);
    let cp = p.checkpoint(300);
    add(
        &mut p,
        300,
        vec![term("a", &[0], b""), term("c", &[1, 2], b"")],
    );
    let grown = p.live_field(0).unwrap().live_stats();
    assert_eq!(
        (
            grown.num_terms,
            grown.sum_doc_freq,
            grown.sum_total_term_freq,
            grown.doc_count
        ),
        (3, 452, 753, 301)
    );
    p.rollback(cp);
    assert_eq!(p.live_field(0).unwrap().live_stats(), want);
}

/// A term with sealed blocks reads the same documents from any
/// document on, and after a rollback cut its last block.
#[test]
fn sealed_blocks_read_as_the_streams() {
    let n = 3 * SEALED_DOCS as i32 + 17;
    // The rollback cuts back into the third block.
    let cut = 2 * SEALED_DOCS as i32 + 5;
    let mut p = buffer(cut);
    let cp = p.checkpoint(cut);
    fill(&mut p, cut..n);
    let flushed = p.flushed(None).unwrap();
    let lists = flushed.term_lists();
    let want = |t: &str| {
        lists[0]
            .2
            .iter()
            .find(|v| v.term() == t.as_bytes())
            .unwrap()
            .docs()
            .to_vec()
    };
    let (a, b) = (want("a"), want("b"));
    drop(flushed);
    let runs = p.live_field(0).unwrap();
    let id = runs.terms.find(b"a").unwrap();
    assert_eq!(runs.sealed_blocks(id).len(), 3);
    for from in [0, 1, 255, 256, 257, 600, n - 1, n] {
        for end in [0, 1, 255, 256, 257, 511, 513, 700, n - 1, n, i32::MAX] {
            for (term, all) in [("a", &a), ("b", &b)] {
                let mut got = vec![(-1, -1)];
                runs.live_docs_of(term.as_bytes(), from..end, &mut got);
                let mut expect = vec![(-1, -1)];
                expect.extend(all.iter().filter(|d| d.0 >= from && d.0 < end));
                assert_eq!(got, expect, "{term} in {from}..{end}");
            }
        }
    }
    // The third block goes, the first two stay.
    p.rollback(cp);
    let runs = p.live_field(0).unwrap();
    assert_eq!(runs.sealed_blocks(id).len(), 2);
    let mut got = Vec::new();
    runs.live_docs_of(b"a", 0..i32::MAX, &mut got);
    let expect: Vec<_> = a.iter().copied().filter(|d| d.0 < cut).collect();
    assert_eq!(got, expect);
}

/// Reads of documents after a long payload pass it once between them: the
/// next goes on from past it.
#[test]
fn a_long_payload_is_passed_once() {
    use crate::index_writer::pending_postings::Checkpoints;
    let mut p = PendingPostings::default();
    let long = vec![9u8; 1 << 20];
    add(&mut p, 0, vec![term("a", &[0, 3], &long)]);
    add(&mut p, 1, vec![term("a", &[1], b"xy")]);
    add(&mut p, 2, vec![term("a", &[4], b"")]);
    let runs = p.live_field(0).unwrap();
    let checkpoints = Checkpoints::default();
    let read = |docs| runs.live_term_range(b"a", docs, (&checkpoints, 0));
    let first = read((1, 2)).unwrap();
    assert_eq!(
        (first.docs, first.payload_bytes),
        (vec![(1, 1)], b"xy".to_vec())
    );
    let kept = checkpoints.ram_bytes();
    assert!(kept > 0, "where the payload ended is kept");
    let next = read((1, 3)).unwrap();
    assert_eq!(next.docs, [(1, 1), (2, 1)]);
    assert_eq!(next.positions, [1, 4]);
    // The payload itself still reads whole.
    let whole = read((0, 1)).unwrap();
    assert_eq!(
        whole.payload_lengths.iter().sum::<u32>() as usize,
        whole.payload_bytes.len()
    );
    assert!(whole.payload_bytes.iter().all(|&b| b == 9));
    assert!(whole.payload_bytes.len() >= long.len());
}

/// Sizing the buffer after a document costs the fields it touched, however
/// many the buffer holds, and answers what measuring them all does.
#[test]
fn sizing_costs_the_fields_a_document_touched() {
    let mut p = PendingPostings::default();
    let put = |p: &mut PendingPostings, number: i32, doc: i32| {
        let field = InvertedField {
            field_number: number,
            terms: vec![term("a", &[doc % 5], b"")].into(),
            norm: None,
        };
        p.checkpoint(doc);
        p.add_field(doc, &field, FULL).unwrap();
        p.bytes()
    };
    for number in 0..500 {
        put(&mut p, number, number);
    }
    SIZED_FIELDS.set(0);
    for doc in 500..600 {
        put(&mut p, 7, doc);
    }
    assert!(SIZED_FIELDS.get() <= 200, "{}", SIZED_FIELDS.get());
    let all: usize = p.fields.values().map(|f| f.ram_bytes()).sum();
    assert_eq!(p.bytes(), all);
}
