#![cfg(test)]
// Test arithmetic on small constants; see docs/arithmetic-gate.md.
#![allow(clippy::arithmetic_side_effects)]

use lucene_codecs::doc_values;
use lucene_codecs::field_infos::{
    DocValuesSkipIndexType, FieldInfos, VectorEncoding, VectorSimilarityFunction,
};
use lucene_codecs::per_field_postings::Lucene104PostingsFormat;
use lucene_codecs::term_vectors::{TermVectorField, TermVectorTerm};
use lucene_store::directory::Directory;
use lucene_store::ByteBuffersDirectory;

use super::*;
use crate::index_writer::{BufferedDocument, DocumentVector, VectorValue};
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

/// `read` without the documents before `from` of the terms with positions, which the live writer gives whole.
fn from_on(mut read: LiveBuffer, from: i32) -> LiveBuffer {
    for field in &mut read.fields {
        if !field.info.index_options.subsumes_positions() {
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
/// documents.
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
            let want = from_on(want.buffers[0].clone(), from);
            assert_eq!(format!("{got:?}"), format!("{want:?}"));
        }
        model.close_live_view(&view);
    }
    assert_eq!(buffer.len(), given.len() as i32);
    assert!(buffer.checkpoints.ram_bytes() > 0);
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
fn columns_are_those_appended() {
    let dir = ByteBuffersDirectory::new();
    let mut buffer = VersionBuffer::new(&writer(&dir)).unwrap();
    let mut r = Random(11);
    let docs: Vec<ExplicitDocument> = (0..300).map(|i| document(&mut r, i)).collect();
    buffer.append(docs.clone()).unwrap();
    for (from, to) in [(0, 300), (5, 9), (130, 131), (4, 4)] {
        let (parts, values) = buffer.columns(from..to, &[COUNT]).unwrap();
        let own = |d: i32| docs[d as usize].fields.doc_values.first();
        let given = (from..to).filter(|d| own(*d).is_some()).count();
        assert_eq!(parts.max_doc, to - from);
        assert!(parts.norms.is_none() && parts.points.is_none());
        let names: Vec<_> = parts.field_infos.iter().map(|f| f.number).collect();
        assert_eq!(names, vec![COUNT; given.min(1)]);
        assert_eq!(values.fields().collect::<Vec<_>>(), names);
        let Some(encoded) = values.encode(COUNT, &parts.segment_id).unwrap() else {
            assert_eq!(given, 0);
            continue;
        };
        let infos = FieldInfos::new(parts.field_infos).unwrap();
        let (id, suffix) = (&parts.segment_id, &encoded.segment_suffix);
        let (_, mut meta) = doc_values::parse_meta(&encoded.dvm, id, suffix, &infos).unwrap();
        if let Some(dvp) = encoded.dvp {
            let input = lucene_store::directory::Input::Owned(dvp);
            meta.attach_disi(doc_values::DisiBytes::from_input(Arc::new(input)));
        }
        let entry = meta.numeric_entry(COUNT).unwrap();
        for doc in from..to {
            let read = doc_values::numeric_value(&encoded.dvd, entry, doc - from).unwrap();
            let want = own(doc).map(|v| v.value.clone());
            assert_eq!(read.map(FieldValue::Long), want, "{doc}");
        }
    }
    // Past the end, before the start, backwards; no doc values, no field,
    // and one twice.
    #[allow(clippy::reversed_empty_ranges)]
    for docs in [0..301, -1..3, 9..5] {
        assert!(buffer.columns(docs, &[COUNT]).is_err());
    }
    for fields in [&[PLACE][..], &[77], &[COUNT, COUNT]] {
        assert!(buffer.columns(0..300, fields).is_err());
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

const KEY: i32 = 6;
const VECTOR: i32 = 7;

/// [`writer`] with two fields the buffer does not know, its segments' files
/// apart.
fn wider(dir: &ByteBuffersDirectory) -> IndexWriter<'_> {
    let mut w = writer(dir);
    w.set_use_compound_file(false);
    for f in [
        FieldInfo::new("key", KEY)
            .with_index_options(IndexOptions::Docs)
            .with_omit_norms(true)
            .with_doc_values(DocValuesType::Binary, DocValuesSkipIndexType::None, -1),
        FieldInfo::new("vector", VECTOR).with_vectors(
            2,
            VectorEncoding::Float32,
            VectorSimilarityFunction::Euclidean,
        ),
    ] {
        let number = f.number;
        assert_eq!(w.register_field(f).unwrap(), number);
    }
    w
}

fn more(i: i32) -> ExplicitFields {
    let key = format!("k{}", i * 37 % 1000);
    ExplicitFields {
        inverted: vec![InvertedField {
            field_number: KEY,
            terms: vec![plain(&key)].into(),
            norm: None,
        }],
        doc_values: vec![value(KEY, FieldValue::Binary(key.into_bytes()))],
        ..ExplicitFields::default()
    }
}

fn vectors(i: i32) -> Vec<DocumentVector> {
    let vector = DocumentVector {
        field_name: "vector".into(),
        value: VectorValue::Float32(Arc::new(vec![i as f32, 1.0])),
    };
    (i % 3 > 0).then_some(vector).into_iter().collect()
}

fn buffered(number: i32) -> BufferedDocument {
    BufferedDocument {
        number,
        more: more(number),
        vectors: vectors(number),
    }
}

/// Each segment's files, without their ids and checksums, but for the `.si`,
/// which has the time in it.
fn files(dir: &ByteBuffersDirectory) -> Vec<(String, Vec<u8>)> {
    let infos = crate::segment_infos::read_latest(dir).unwrap();
    let mut names = dir.list_all().unwrap();
    names.sort();
    names.retain(|n| n.starts_with('_') && !n.ends_with(".si"));
    let mut out = Vec::new();
    for name in names {
        let mut bytes = dir.open(&name).unwrap().to_vec();
        let checksum = bytes.len() - 8;
        bytes.truncate(checksum);
        for s in &infos.segments {
            let id = s.segment_id;
            while let Some(at) = bytes.windows(id.len()).position(|w| w == id) {
                bytes[at..at + id.len()].fill(0);
            }
        }
        out.push((name, bytes));
    }
    assert!(!out.is_empty());
    out
}

/// Any of its documents are written as if they had been added to the writer.
#[test]
fn a_segment_written_from_it_has_the_files_of_one_built_anew() {
    compare_with_built_anew(|_| {});
}

/// The same with a terms dictionary that needs every field laid out first.
#[test]
fn so_has_one_with_another_terms_dictionary() {
    let ords = Lucene104PostingsFormat::block_tree_ords(10, 20).unwrap();
    compare_with_built_anew(|w| w.set_postings_format_for_field("exact", ords));
}

fn compare_with_built_anew(configure: impl Fn(&mut IndexWriter<'_>)) {
    let mut r = Random(0xD1B5_4A32_D192_ED03);
    let small = ByteBuffersDirectory::new();
    let mut buffer = VersionBuffer::new(&writer(&small)).unwrap();
    let mut given: Vec<ExplicitDocument> = (0..700).map(|i| document(&mut r, i)).collect();
    for inverted in given.iter_mut().flat_map(|d| &mut d.fields.inverted) {
        // Zero for a field without terms and no other, as an analyzed one's.
        let has = !inverted.terms.is_empty();
        inverted.norm = inverted.norm.map(|n| if has { n.max(1) } else { 0 });
    }
    // The ids come beside the buffer's fields, whose numbers are higher, as
    // the keys do, whose number is.
    let mut ids = Vec::new();
    for d in &mut given {
        assert_eq!(d.fields.inverted[0].field_number, ID);
        ids.push(d.fields.inverted.remove(0));
    }
    let more = |i: i32| {
        let mut fields = more(i);
        fields.inverted.insert(0, ids[i as usize].clone());
        fields
    };
    buffer.append(given.clone()).unwrap();
    let some: Vec<i32> = (0..700).filter(|_| r.below(3) > 0).collect();
    let few: Vec<i32> = (0..700).filter(|_| r.below(40) == 0).collect();
    let has_payloads = |d: &ExplicitDocument| {
        let exact = d.fields.inverted.iter().find(|v| v.field_number == EXACT);
        exact.is_some_and(|v| {
            let mut terms = v.terms.iter();
            terms.any(|t| (0..t.positions.len()).any(|i| !t.payloads.get(i).is_empty()))
        })
    };
    let no_payloads: Vec<i32> = (0..700)
        .filter(|&i| !has_payloads(&given[i as usize]))
        .collect();
    assert!(no_payloads.len() > 100);
    for kept in [
        (0..700).collect(),
        some,
        (650..700).collect(),
        few,
        no_payloads,
    ] {
        let (dir, model_dir) = (ByteBuffersDirectory::new(), ByteBuffersDirectory::new());
        let (mut w, mut model) = (wider(&dir), wider(&model_dir));
        configure(&mut w);
        configure(&mut model);
        let mut docs = Vec::new();
        for &i in &kept {
            let mut d = given[i as usize].clone();
            d.fields.append(more(i));
            docs.push(d);
        }
        let lists = kept.iter().map(|&i| vectors(i)).collect();
        model
            .add_explicit_documents_with_vectors(None, docs, lists)
            .unwrap();
        let documents = kept.iter().map(|&i| BufferedDocument {
            more: more(i),
            ..buffered(i)
        });
        w.write_buffered(&buffer, documents).unwrap();
        model.commit().unwrap();
        w.commit().unwrap();
        let (got, want) = (files(&dir), files(&model_dir));
        let names = |f: &[(String, Vec<u8>)]| f.iter().map(|f| f.0.clone()).collect::<Vec<_>>();
        assert_eq!(names(&got), names(&want));
        for (got, want) in got.iter().zip(&want) {
            assert!(got.1 == want.1, "{} of {} documents", got.0, kept.len());
        }
        for checked in crate::check_index::check_directory(&dir).unwrap() {
            assert!(checked.all_passed(), "{:?}", checked.failures());
        }
    }
}

/// What the writer had is a segment before it; nothing kept is no segment;
/// and a refused write leaves neither a segment nor files.
#[test]
fn a_segment_joins_the_writers_others_or_is_not_there() {
    let mut r = Random(21);
    let small = ByteBuffersDirectory::new();
    let mut buffer = VersionBuffer::new(&writer(&small)).unwrap();
    buffer
        .append((0..9).map(|i| document(&mut r, i)).collect())
        .unwrap();
    let dir = ByteBuffersDirectory::new();
    let mut w = wider(&dir);
    w.add_explicit_documents(vec![document(&mut r, 9)]).unwrap();
    w.write_buffered(&buffer, Vec::new()).unwrap();
    w.write_buffered(&buffer, [2, 5].map(buffered)).unwrap();
    w.commit().unwrap();
    let lengths = |dir: &ByteBuffersDirectory| {
        let infos = crate::segment_infos::read_latest(dir).unwrap();
        infos.segments.len()
    };
    assert_eq!(lengths(&dir), 2);
    let checked = crate::check_index::check_directory(&dir).unwrap();
    let docs: Vec<i32> = checked.iter().filter_map(|c| c.max_doc).collect();
    assert_eq!(docs, [1, 2]);
    let names = dir.list_all().unwrap();

    let again = |mut d: BufferedDocument, number| {
        let mut inverted = more(1).inverted;
        inverted[0].field_number = number;
        if number == BODY {
            inverted[0].norm = Some(1);
            inverted[0].terms.edit(|t| t[0].positions = vec![0]);
        }
        d.more.inverted.extend(inverted);
        d
    };
    let mut unknown = buffered(1);
    unknown.more.registered.push(99);
    unknown.more.doc_values = vec![value(99, FieldValue::Long(1))];
    let mut odd = buffered(1);
    odd.vectors = [vectors(1), vectors(1)].concat();
    for bad in [
        vec![buffered(5), buffered(2)],
        vec![buffered(5), buffered(5)],
        vec![buffered(8), buffered(9)],
        vec![buffered(-1)],
        vec![again(buffered(3), ID)],
        vec![unknown],
        vec![odd],
    ] {
        assert!(w.write_buffered(&buffer, bad).is_err());
    }
    // A field the document lacks but the buffer has terms of.
    let lacks = (0..9).find(|&i| {
        let mut has = false;
        buffer
            .for_each_document(|n, f| {
                has |= n == i as usize && f.inverted.iter().any(|v| v.field_number == BODY);
                Ok(())
            })
            .unwrap();
        !has
    });
    let refused = w.write_buffered(&buffer, [again(buffered(lacks.unwrap()), BODY)]);
    assert!(refused.unwrap_err().to_string().contains("version buffer"));
    w.commit().unwrap();
    assert_eq!(
        (lengths(&dir), dir.list_all().unwrap().len()),
        (2, names.len())
    );

    // A build that fails: another has the name of a file it writes.
    let next = (0..99).map(|i| format!("_{i}"));
    let taken = next
        .rev()
        .find(|n| names.iter().any(|f| f.starts_with(&format!("{n}."))));
    let next = format!("_{}.fnm", taken.unwrap()[1..].parse::<u32>().unwrap() + 1);
    drop(dir.create_output(&next).unwrap());
    let failed = (0..9).map(|_| w.write_buffered(&buffer, [buffered(1)]));
    let failed = failed.take_while(Result::is_err).count();
    assert_eq!(failed, 1);
    w.commit().unwrap();
    assert_eq!(lengths(&dir), 3);
    let left = dir.list_all().unwrap();
    let left: Vec<_> = left.iter().filter(|f| f.starts_with(&next[..3])).collect();
    assert_eq!(left, [&next]);

    let mut narrow = IndexWriter::open(&small, Vec::new(), "Lucene104", VERSION).unwrap();
    let refused = narrow.write_buffered(&buffer, [buffered(1)]);
    assert!(refused.unwrap_err().to_string().contains("not enabled"));
    narrow.enable_explicit_documents().unwrap();
    assert!(narrow.write_buffered(&buffer, [buffered(1)]).is_err());
    let other = ByteBuffersDirectory::new();
    let mut w = IndexWriter::open(&other, Vec::new(), "Lucene104", VERSION).unwrap();
    w.enable_explicit_documents().unwrap();
    for mut f in fields() {
        if f.number == BODY {
            f.index_options = IndexOptions::DocsAndFreqs;
        }
        w.register_field(f).unwrap();
    }
    let plain = BufferedDocument {
        number: 1,
        ..BufferedDocument::default()
    };
    let refused = w.write_buffered(&buffer, [plain]).unwrap_err();
    assert!(refused.to_string().contains("not the version buffer's"));
    let sorted = ByteBuffersDirectory::new();
    let mut w = wider(&sorted);
    w.set_index_sort(Some(&[crate::segment_info::IndexSortField::long(
        "count", false, None,
    )]))
    .unwrap();
    assert!(w.write_buffered(&buffer, [buffered(1)]).is_err());
}

/// A pattern's terms with positions start at the range too.
#[test]
fn a_pattern_with_positions_keeps_to_its_range() {
    let mut r = Random(5);
    let dir = ByteBuffersDirectory::new();
    let mut buffer = VersionBuffer::new(&writer(&dir)).unwrap();
    buffer
        .append((0..60).map(|i| document(&mut r, i)).collect())
        .unwrap();
    let request = |terms: Vec<Vec<u8>>, patterns| LiveRequest {
        fields: vec![LiveFieldRequest {
            field: "body".to_string(),
            terms,
            positions: true,
            patterns,
        }],
    };
    let prefix = LivePattern::Wildcard(lucene_codecs::wildcard::WildcardPattern::prefix(b"w1"));
    let by_pattern = request(vec![b"w1".to_vec(), b"w2".to_vec()], vec![prefix]);
    let mut all = vec![b"w1".to_vec(), b"w2".to_vec()];
    all.extend((10..20).map(|n| format!("w{n}").into_bytes()));
    let by_name = request(all, Vec::new());
    let mut found = 0;
    for start in 0..60 {
        let got = buffer.read(start..start + 5, &by_pattern).unwrap();
        let want = buffer.read(start..start + 5, &by_name).unwrap();
        assert_eq!(format!("{got:?}"), format!("{want:?}"));
        for t in &got.fields[0].terms {
            assert!(t.docs.iter().all(|d| (start..start + 5).contains(&d.0)));
            found += t.docs.len();
        }
    }
    assert!(found > 0);
}

/// The buffer's documents are read through the target's fields, so every
/// property of a field that says how has to match.
#[test]
fn a_field_with_other_columns_or_points_is_refused() {
    let dir = ByteBuffersDirectory::new();
    let buffer = VersionBuffer::new(&writer(&dir)).unwrap();
    let change: [fn(&mut FieldInfo); 3] = [
        |f| f.doc_values_type = DocValuesType::SortedNumeric,
        |f| f.doc_values_skip_index_type = DocValuesSkipIndexType::Range,
        |f| {
            (
                f.point_dimension_count,
                f.point_index_dimension_count,
                f.point_num_bytes,
            ) = (2, 2, 2)
        },
    ];
    for (changed, change) in [COUNT, COUNT, PLACE].into_iter().zip(change) {
        let other = ByteBuffersDirectory::new();
        let mut w = IndexWriter::open(&other, Vec::new(), "Lucene104", VERSION).unwrap();
        w.enable_explicit_documents().unwrap();
        for mut f in fields() {
            if f.number == changed {
                change(&mut f);
            }
            w.register_field(f).unwrap();
        }
        let refused = w.write_buffered(&buffer, []).unwrap_err();
        assert!(refused.to_string().contains("not the version buffer's"));
    }
}
