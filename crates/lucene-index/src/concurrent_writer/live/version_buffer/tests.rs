#![cfg(test)]
// Test arithmetic on small constants; see docs/arithmetic-gate.md.
#![allow(clippy::arithmetic_side_effects)]

use lucene_codecs::field_infos::DocValuesSkipIndexType;
use lucene_codecs::term_vectors::{TermVectorField, TermVectorTerm};
use lucene_store::ByteBuffersDirectory;

use super::*;
use crate::index_writer::{InvertedField, InvertedTerm};
use crate::segment_info::LuceneVersion;

const VERSION: LuceneVersion = LuceneVersion {
    major: 10,
    minor: 5,
    bugfix: 0,
};

const ID: i32 = 0;
const BODY: i32 = 1;
const EXACT: i32 = 2;
const COUNT: i32 = 3;
const PLACE: i32 = 4;
const VECTORED: i32 = 5;

fn fields() -> Vec<FieldInfo> {
    vec![
        FieldInfo::new("id", ID)
            .with_index_options(IndexOptions::Docs)
            .with_omit_norms(true),
        FieldInfo::new("body", BODY).with_index_options(IndexOptions::DocsAndFreqsAndPositions),
        FieldInfo::new("exact", EXACT)
            .with_index_options(IndexOptions::DocsAndFreqsAndPositionsAndOffsets),
        FieldInfo::new("count", COUNT).with_doc_values(
            DocValuesType::Numeric,
            DocValuesSkipIndexType::None,
            -1,
        ),
        FieldInfo::new("place", PLACE).with_points(1, 1, 4),
        FieldInfo::new("vectored", VECTORED)
            .with_index_options(IndexOptions::DocsAndFreqs)
            .with_store_term_vectors(true),
    ]
}

fn writer(dir: &ByteBuffersDirectory) -> IndexWriter<'_> {
    let mut w = IndexWriter::open(dir, Vec::new(), "Lucene104", VERSION).unwrap();
    w.enable_explicit_documents().unwrap();
    for f in fields() {
        let number = f.number;
        assert_eq!(w.register_field(f).unwrap(), number);
    }
    w
}

struct Random(u64);

impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// Distinct words, some in nearly every document and most in few, with
/// ascending positions.
fn words(r: &mut Random, offsets: bool) -> Vec<InvertedTerm> {
    let mut out: Vec<InvertedTerm> = Vec::new();
    for _ in 0..r.below(6) {
        let rank = r.below(40) * r.below(40) / 40;
        let term = format!("w{rank}").into_bytes();
        if out.iter().any(|t| t.term == term) {
            continue;
        }
        let freq = 1 + r.below(3) as i32;
        out.push(InvertedTerm {
            term,
            freq,
            positions: (0..freq).map(|p| p * 3 + r.below(3) as i32).collect(),
            offsets: if offsets {
                (0..freq).map(|p| (p * 10, p * 10 + 4)).collect()
            } else {
                Vec::new()
            },
            payloads: if offsets && r.below(2) == 0 {
                (0..freq).map(|p| vec![b'p'; p as usize]).collect()
            } else {
                Vec::new()
            },
        });
    }
    out
}

fn plain(term: &str) -> InvertedTerm {
    InvertedTerm {
        term: term.as_bytes().to_vec(),
        freq: 1,
        positions: Vec::new(),
        offsets: Vec::new(),
        payloads: Vec::new(),
    }
}

fn value(field_number: i32, value: FieldValue) -> StoredField {
    StoredField {
        field_number,
        value,
    }
}

fn document(r: &mut Random, i: u64) -> ExplicitDocument {
    let mut fields = ExplicitFields {
        inverted: vec![InvertedField {
            field_number: ID,
            terms: vec![plain(&format!("d{i}"))].into(),
            norm: None,
        }],
        ..ExplicitFields::default()
    };
    for (field_number, offsets) in [(BODY, false), (EXACT, true)] {
        if r.below(4) > 0 {
            fields.inverted.push(InvertedField {
                field_number,
                terms: words(r, offsets).into(),
                // Some norms do not fit a byte.
                norm: Some(r.below(if i > 200 { 1 << 20 } else { 100 }) as i64),
            });
        }
    }
    if r.below(3) > 0 {
        let v = FieldValue::Long(r.below(1000) as i64);
        fields.doc_values.push(value(COUNT, v));
    }
    if r.below(3) > 0 {
        let v = FieldValue::Binary((r.below(1 << 31) as u32).to_be_bytes().to_vec());
        fields.points.push(value(PLACE, v));
    }
    if r.below(20) == 0 {
        fields.inverted.push(InvertedField {
            field_number: VECTORED,
            terms: vec![plain("tv")].into(),
            norm: Some(1),
        });
        fields.term_vectors.push(TermVectorField {
            field_number: VECTORED,
            has_positions: false,
            has_offsets: false,
            has_payloads: false,
            terms: vec![TermVectorTerm {
                term: b"tv".to_vec(),
                freq: 1,
                positions: None,
                start_offsets: None,
                end_offsets: None,
                payloads: None,
            }],
        });
    }
    ExplicitDocument {
        stored: Vec::new(),
        fields,
    }
}

fn request(r: &mut Random) -> LiveRequest {
    let mut fields = Vec::new();
    for field in ["body", "exact", "id", "vectored", "nobody"] {
        if r.below(3) == 0 {
            continue;
        }
        let mut terms: Vec<Vec<u8>> = (0..r.below(6))
            .map(|_| format!("w{}", r.below(45)).into_bytes())
            .collect();
        terms.push(b"tv".to_vec());
        terms.push(format!("d{}", r.below(500)).into_bytes());
        fields.push(LiveFieldRequest {
            field: field.to_string(),
            terms,
            positions: r.below(2) == 0,
            patterns: if r.below(3) == 0 {
                vec![LivePattern::Wildcard(
                    lucene_codecs::wildcard::WildcardPattern::prefix(b"w1"),
                )]
            } else {
                Vec::new()
            },
        });
    }
    LiveRequest { fields }
}

/// Terms by bytes: a buffer gives them back in its own order.
fn sorted(mut d: ExplicitDocument) -> String {
    for inv in &mut d.fields.inverted {
        inv.terms.edit(|t| {
            t.sort_by(|a, b| a.term.cmp(&b.term));
            for t in t {
                if t.payloads.iter().all(Vec::is_empty) {
                    t.payloads.clear();
                }
            }
        });
    }
    format!("{:?}", d.fields)
}

/// `read` without the documents before `from` of the terms `request` wants
/// with positions, which the live writer gives whole.
fn from_on(mut read: LiveBuffer, from: i32, request: &LiveRequest) -> LiveBuffer {
    for field in &mut read.fields {
        let asked = request.fields.iter().find(|r| r.field == field.info.name);
        if !field.info.index_options.subsumes_positions() || !asked.unwrap().patterns.is_empty() {
            continue;
        }
        for t in &mut field.terms {
            let docs = t.docs.partition_point(|d| d.0 < from);
            t.docs.drain(..docs);
            let gone = t.ends.drain(..docs).next_back().unwrap_or(0);
            t.ends.iter_mut().for_each(|e| *e -= gone);
            let occurrences = gone as usize;
            t.positions.drain(..occurrences);
            t.offsets.drain(..occurrences.min(t.offsets.len()));
            let lengths = occurrences.min(t.payload_lengths.len());
            let bytes: u32 = t.payload_lengths.drain(..lengths).sum();
            t.payload_bytes.drain(..bytes as usize);
        }
        field.terms.retain(|t| !t.docs.is_empty());
    }
    read
}

/// What it reads is what a one-slot live writer reads, over any run of
/// documents, and its documents come back as they were given.
#[test]
fn it_reads_as_the_live_writer_does() {
    let mut r = Random(0x9E37_79B9_7F4A_7C15);
    let (dir, model_dir) = (ByteBuffersDirectory::new(), ByteBuffersDirectory::new());
    let mut buffer = VersionBuffer::new(&writer(&dir)).unwrap();
    let mut w = writer(&model_dir);
    w.set_ram_buffer_size_mb(512.0).unwrap();
    let model = ConcurrentIndexWriter::new(w, 1).unwrap();
    model.enable_live_search().unwrap();
    assert!(buffer.is_empty());
    let mut given: Vec<ExplicitDocument> = Vec::new();
    while given.len() < 600 {
        let n = r.below(9);
        let batch: Vec<ExplicitDocument> = (0..n)
            .map(|i| document(&mut r, given.len() as u64 + i))
            .collect();
        let start = given.len() as i32;
        given.extend(batch.iter().cloned());
        assert_eq!(
            buffer.append(batch.clone()).unwrap(),
            start..given.len() as i32
        );
        if n == 0 {
            continue;
        }
        model.add_explicit_documents(batch).unwrap();
        let view = model.open_live_view(None).unwrap();
        for _ in 0..4 {
            let request = request(&mut r);
            let from = r.below(given.len() as u64 + 2) as i32;
            let want = model
                .live_view_snapshot_from(&view, &request, &[from])
                .unwrap();
            // A range past the end stops at the last document.
            let got = buffer.read(from..given.len() as i32 + 1, &request).unwrap();
            let want = from_on(want.buffers[0].clone(), from, &request);
            assert_eq!(format!("{got:?}"), format!("{want:?}"));
        }
        model.close_live_view(&view);
    }
    assert_eq!(buffer.len(), given.len() as i32);
    assert!(buffer.checkpoints.ram_bytes() > 0);
    for _ in 0..20 {
        let from = r.below(600) as i32;
        let to = r.below(700) as i32;
        let got = buffer.documents(from..to).unwrap();
        let want: Vec<String> = given
            .iter()
            .take(to as usize)
            .skip(from as usize)
            .cloned()
            .map(sorted)
            .collect();
        assert_eq!(got.into_iter().map(sorted).collect::<Vec<_>>(), want);
    }
}

/// A read that stops before the last document sees nothing after it.
#[test]
fn a_range_ends_before_later_documents() {
    let mut r = Random(77);
    let dir = ByteBuffersDirectory::new();
    let mut grown = VersionBuffer::new(&writer(&dir)).unwrap();
    let mut whole = grown.new_empty();
    let docs: Vec<ExplicitDocument> = (0..300).map(|i| document(&mut r, i)).collect();
    whole.append(docs.clone()).unwrap();
    for (i, d) in docs.into_iter().enumerate() {
        grown.append(vec![d]).unwrap();
        let request = request(&mut r);
        let end = i as i32 + 1;
        let start = r.below(end as u64) as i32;
        let (a, b) = (
            grown.read(start..end, &request).unwrap(),
            whole.read(start..end, &request).unwrap(),
        );
        assert_eq!((a.max_doc, b.max_doc), (end, end));
        for f in &b.fields {
            let g = a.fields.iter().find(|g| g.info.number == f.info.number);
            // A field no document has yet is not reported.
            let (terms, norms) = g.map_or((String::from("[]"), None), |g| {
                (format!("{:?}", g.terms), g.norms.clone())
            });
            assert_eq!(terms, format!("{:?}", f.terms));
            if g.is_some() {
                assert_eq!(norms, f.norms);
            }
        }
    }
}

#[test]
fn a_refused_append_changes_nothing() {
    let dir = ByteBuffersDirectory::new();
    let mut buffer = VersionBuffer::new(&writer(&dir)).unwrap();
    let mut r = Random(5);
    buffer.append(vec![document(&mut r, 0)]).unwrap();
    let before = (buffer.len(), buffer.ram_bytes());
    let mut stored = document(&mut r, 1);
    stored.stored.push(value(COUNT, FieldValue::Long(1)));
    let mut unknown = document(&mut r, 2);
    unknown.fields.registered.clear();
    unknown.fields.doc_values = vec![value(99, FieldValue::Long(1))];
    for bad in [stored, unknown] {
        assert!(buffer.append(vec![document(&mut r, 3), bad]).is_err());
        assert_eq!((buffer.len(), buffer.ram_bytes()), before);
    }
    buffer.limit = buffer.postings.bytes();
    assert!(buffer.append(vec![document(&mut r, 3)]).is_err());
    assert_eq!((buffer.len(), buffer.ram_bytes()), before);
    buffer.limit = HARD_MAX_BYTES_PER_SLOT;
    assert_eq!(buffer.append(vec![document(&mut r, 3)]).unwrap(), 1..2);
    buffer.broken = true;
    assert!(buffer.append(Vec::new()).is_err());
}

#[test]
fn it_needs_explicit_documents_and_no_index_sort() {
    let dir = ByteBuffersDirectory::new();
    let w = IndexWriter::open(&dir, Vec::new(), "Lucene104", VERSION).unwrap();
    assert!(VersionBuffer::new(&w).is_err());
    let dir = ByteBuffersDirectory::new();
    let mut w = writer(&dir);
    w.set_index_sort(Some(&[crate::segment_info::IndexSortField::long(
        "count", false, None,
    )]))
    .unwrap();
    assert!(VersionBuffer::new(&w).is_err());
}

#[test]
fn points_are_those_appended() {
    let dir = ByteBuffersDirectory::new();
    let mut buffer = VersionBuffer::new(&writer(&dir)).unwrap();
    let mut r = Random(9);
    let mut docs: Vec<ExplicitDocument> = (0..300).map(|i| document(&mut r, i)).collect();
    let second = value(PLACE, FieldValue::Binary(vec![1, 2, 3, 4]));
    docs[7].fields.points.push(second);
    let short = value(PLACE, FieldValue::Binary(vec![1]));
    let mut bad = document(&mut r, 300);
    bad.fields.points = vec![short];
    assert!(buffer.append(vec![bad]).is_err());
    buffer.append(docs.clone()).unwrap();
    for (from, to) in [(0, 300), (5, 9), (130, 131), (299, 900), (4, 4), (-3, 2)] {
        // `COUNT` and 77 are no points fields.
        let read = buffer.points(from..to, &[COUNT, PLACE, 77]).unwrap();
        let [field] = read.as_slice() else {
            panic!("{read:?}");
        };
        let shape = (field.num_dims, field.num_index_dims, field.bytes_per_dim);
        assert_eq!((field.field_number, shape), (PLACE, (1, 1, 4)));
        let start = from.max(0);
        let (mut numbers, mut values) = (Vec::new(), Vec::new());
        for doc in start..to.min(300) {
            for p in &docs[doc as usize].fields.points {
                let FieldValue::Binary(v) = &p.value else {
                    panic!("{p:?}");
                };
                numbers.push(doc - start);
                values.extend_from_slice(v);
            }
        }
        assert_eq!((&field.docs, &field.values), (&numbers, &values));
    }
}

#[test]
fn matching_terms_go_on_from_those_seen() {
    let dir = ByteBuffersDirectory::new();
    let mut buffer = VersionBuffer::new(&writer(&dir)).unwrap();
    let wildcard =
        |p: &[u8]| LivePattern::Wildcard(lucene_codecs::wildcard::WildcardPattern::prefix(p));
    let patterns = [wildcard(b"w1"), wildcard(b"w2")];
    assert_eq!(buffer.matching("body", &patterns, 0), (Vec::new(), 0));
    assert_eq!(buffer.matching("nowhere", &patterns, 0), (Vec::new(), 0));
    let mut r = Random(11);
    let (mut seen, mut found) = (0, Vec::new());
    for i in 0..60 {
        buffer.append(vec![document(&mut r, i)]).unwrap();
        let (new, now) = buffer.matching("body", &patterns, seen);
        assert!(now >= seen);
        seen = now;
        found.extend(new);
        assert_eq!(buffer.matching("body", &patterns, 0), (found.clone(), now));
    }
    assert_eq!(buffer.matching("body", &patterns, seen).0.len(), 0);
    assert!(found.len() > 5 && found.len() < seen as usize);
    assert!(found
        .iter()
        .all(|t| t.starts_with(b"w1") || t.starts_with(b"w2")));
}
