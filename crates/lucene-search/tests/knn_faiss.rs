//! Float vectors in `FaissEngineVectorsFormat`: flushed and merged segments
//! carry Faiss indexes (`.faissm`/`.faissd`) beside the raw vectors, and KNN
//! searches ask them and return Lucene's scores, with filters, deletions and
//! a forced merge, checked against an exhaustive scan.

#![allow(clippy::arithmetic_side_effects)]

use lucene_codecs::field_infos::{
    FieldInfo, IndexOptions, VectorEncoding, VectorSimilarityFunction,
};
use lucene_codecs::per_field_knn_vectors::KnnVectorsFormat;
use lucene_codecs::stored_fields::{Document, FieldValue, StoredField};
use lucene_index::buffered_updates::Term;
use lucene_index::concurrent_writer::ConcurrentIndexWriter;
use lucene_index::index_writer::{
    DocumentVector, ExplicitDocument, IndexWriter, InvertedField, InvertedTerms,
};
use lucene_index::segment_info::LuceneVersion;
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::knn_search::{knn_top_hits, knn_top_hits_options, KnnSearchOptions, KnnTarget};
use lucene_search::query::{Clause, TermQuery};
use lucene_store::FsDirectory;
use lucene_util::test_support::TempDir;

const DIM: usize = 24;
const PER_SEGMENT: usize = 1500;
const SEGMENTS: usize = 3;
const DOCS: usize = PER_SEGMENT * SEGMENTS;
const K: usize = 10;
const CANDIDATES: usize = 60;
const VERSION: LuceneVersion = LuceneVersion {
    major: 10,
    minor: 5,
    bugfix: 0,
};

fn noise(seed: u64) -> impl FnMut() -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    move || {
        x ^= x >> 29;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        ((x >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
    }
}

/// The field's similarity, and whether some documents have no vector.
#[derive(Clone, Copy)]
struct Case {
    similarity: VectorSimilarityFunction,
    /// Every fifth document has no vector, so ordinals and doc ids differ.
    sparse: bool,
}

const L2: Case = Case {
    similarity: VectorSimilarityFunction::Euclidean,
    sparse: false,
};

impl Case {
    fn has_vector(self, id: usize) -> bool {
        !(self.sparse && id % 5 == 3)
    }

    /// [`vector`], unit length for dot product (which requires it).
    fn vector(self, id: usize) -> Vec<f32> {
        let mut v = vector(id);
        if self.similarity == VectorSimilarityFunction::DotProduct {
            let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
            v.iter_mut().for_each(|x| *x /= norm);
        }
        v
    }

    fn score(self, a: &[f32], b: &[f32]) -> f32 {
        self.similarity.score(a, b)
    }
}

/// Points around 20 centres.
fn vector(id: usize) -> Vec<f32> {
    let mut centre = noise((id % 20) as u64 + 1_000_000);
    let mut jitter = noise(id as u64);
    (0..DIM).map(|_| centre() * 4.0 + jitter()).collect()
}

/// `id` stored, the `parity` term (`even`/`odd`) and the `rare` term
/// (`yes` for one document in 64).
fn doc(case: Case, id: usize) -> (ExplicitDocument, Vec<DocumentVector>) {
    let mut d = ExplicitDocument::default();
    d.stored.push(StoredField {
        field_number: 0,
        value: FieldValue::String(id.to_string()),
    });
    for (field_number, term) in [
        (
            1,
            if id.is_multiple_of(2) {
                &b"even"[..]
            } else {
                b"odd"
            },
        ),
        (
            2,
            if id.is_multiple_of(64) {
                &b"yes"[..]
            } else {
                b"no"
            },
        ),
    ] {
        let mut terms = InvertedTerms::default();
        terms.push::<Vec<u8>>(term, 1, &[], &[], &[]);
        d.fields.inverted.push(InvertedField {
            field_number,
            terms,
            norm: None,
        });
    }
    let vectors = if case.has_vector(id) {
        vec![DocumentVector::float32("v", case.vector(id))]
    } else {
        Vec::new()
    };
    (d, vectors)
}

fn writer(dir: &FsDirectory, format: KnnVectorsFormat, case: Case) -> IndexWriter<'_> {
    let mut w = IndexWriter::open(dir, Vec::new(), "Lucene104", VERSION).unwrap();
    w.enable_explicit_documents().unwrap();
    w.register_field(FieldInfo::new("id", 0)).unwrap();
    for name in ["parity", "rare"] {
        w.register_field(
            FieldInfo::new(name, 0)
                .with_index_options(IndexOptions::Docs)
                .with_omit_norms(true),
        )
        .unwrap();
    }
    w.register_field(FieldInfo::new("v", 0).with_vectors(
        DIM as i32,
        VectorEncoding::Float32,
        case.similarity,
    ))
    .unwrap();
    w.set_knn_vectors_format_for_field("v", format);
    w.set_ram_buffer_size_mb(256.0).unwrap();
    w.set_merge_policy(None);
    w
}

fn build(dir: &FsDirectory, format: KnnVectorsFormat) {
    build_case(dir, format, L2);
}

fn build_case(dir: &FsDirectory, format: KnnVectorsFormat, case: Case) {
    build_with(writer(dir, format, case), case);
}

fn build_with(w: IndexWriter<'_>, case: Case) {
    let w = ConcurrentIndexWriter::new(w, 1).unwrap();
    for start in (0..DOCS).step_by(PER_SEGMENT) {
        let (docs, vectors): (Vec<_>, Vec<_>) =
            (start..start + PER_SEGMENT).map(|id| doc(case, id)).unzip();
        w.add_explicit_documents_with_vectors_in(None, docs, vectors)
            .unwrap();
        w.flush().unwrap();
    }
    w.commit().unwrap();
    w.into_writer().unwrap().close().unwrap();
}

fn exact_top(case: Case, target: &[f32], k: usize, keep: impl Fn(usize) -> bool) -> Vec<usize> {
    let mut all: Vec<(usize, f32)> = (0..DOCS)
        .filter(|&id| keep(id) && case.has_vector(id))
        .map(|id| (id, case.score(target, &case.vector(id))))
        .collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    all.into_iter().take(k).map(|(id, _)| id).collect()
}

/// Recall@[`K`] of searches for [`CANDIDATES`] candidates against the
/// exhaustive top [`K`] of the documents `keep` passes; every hit's score is
/// checked to be Lucene's for that pair. `id_of` maps a global doc id to its id.
fn recall(
    dir: &FsDirectory,
    filter: Option<&Clause>,
    keep: impl Fn(usize) -> bool,
    id_of: impl Fn(i32) -> usize,
) -> f64 {
    recall_case(dir, L2, filter, keep, id_of)
}

fn recall_case(
    dir: &FsDirectory,
    case: Case,
    filter: Option<&Clause>,
    keep: impl Fn(usize) -> bool,
    id_of: impl Fn(i32) -> usize,
) -> f64 {
    let reader = DirectoryReader::open(dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let queries = 30;
    let mut found = 0;
    for q in 0..queries {
        let target = case.vector(1_000_000 + q);
        let hits = knn_top_hits(
            &segments,
            "v",
            &KnnTarget::Float(target.clone()),
            K,
            CANDIDATES,
            filter,
        )
        .unwrap();
        assert_eq!(hits.len(), K);
        for h in &hits {
            let id = id_of(h.doc_id);
            assert!(keep(id) && case.has_vector(id), "doc {id} should not match");
            let exact = case.score(&target, &case.vector(id));
            assert!(
                (h.score - exact).abs() <= 1e-4 * exact.abs().max(1.0),
                "doc {id} score {} vs {exact}",
                h.score
            );
        }
        let want = exact_top(case, &target, K, &keep);
        found += hits
            .iter()
            .filter(|h| want.contains(&id_of(h.doc_id)))
            .count();
    }
    found as f64 / (queries * K) as f64
}

fn hnsw() -> KnnVectorsFormat {
    KnnVectorsFormat::faiss(false, 16, 100).unwrap()
}

fn ivf(nlist: i32) -> KnnVectorsFormat {
    KnnVectorsFormat::faiss(true, nlist, 0).unwrap()
}

/// Files of the directory with `ext`, sorted by name.
fn files_with(dir: &std::path::Path, ext: &str) -> Vec<std::path::PathBuf> {
    let mut out: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == ext))
        .collect();
    out.sort();
    out
}

fn field_number(seg: &lucene_search::directory_reader::SegmentReader) -> i32 {
    seg.field_infos()
        .fields
        .iter()
        .find(|f| f.name == "v")
        .unwrap()
        .number
}

#[test]
fn flush_writes_faiss_indexes_and_searches_find_the_neighbours() {
    for (name, format, min_recall) in [
        ("hnsw", hnsw(), 0.9),
        ("ivf", ivf(4), 0.5),
        (
            "hnsw-pq",
            KnnVectorsFormat::faiss_pq(false, false, 16, 100, 12, 8).unwrap(),
            0.5,
        ),
        (
            "ivf-pq",
            KnnVectorsFormat::faiss_pq(false, true, 4, 0, 12, 4).unwrap(),
            0.2,
        ),
    ] {
        let tmp = TempDir::new(&format!("knn-faiss-{name}"));
        let dir = FsDirectory::open(&tmp);
        build(&dir, format);
        let reader = DirectoryReader::open(&dir).unwrap();
        assert_eq!(reader.segment_readers().len(), SEGMENTS);
        for seg in reader.segment_readers() {
            let number = field_number(seg);
            let field = seg
                .field_infos()
                .fields
                .iter()
                .find(|f| f.number == number)
                .unwrap();
            assert!(field.attributes.iter().any(|(k, v)| {
                k == "PerFieldKnnVectorsFormat.format" && v == "FaissEngineVectorsFormat"
            }));
            let faiss = seg.faiss_for(number).unwrap().expect("faiss index");
            // Lucene's sandbox files keep the caller's beam.
            assert!(!faiss.is_stock());
            let index = faiss.field(number).unwrap().index();
            assert_eq!(index.ntotal(), PER_SEGMENT);
            // An HNSW index records its efSearch, an IVF index none.
            let ivf = format.faiss_params().is_some_and(|(ivf, ..)| ivf);
            assert_eq!(index.recorded_ef_search().is_some(), !ivf);
            assert_eq!(index.uses_pq(), format.faiss_encoder().is_some());
            seg.check_integrity().unwrap();
        }
        assert_eq!(files_with(&tmp, "faissm").len(), SEGMENTS);
        assert_eq!(files_with(&tmp, "faissd").len(), SEGMENTS);
        let r = recall(&dir, None, |_| true, |d| d as usize);
        assert!(r >= min_recall, "{name} recall {r}");
    }
}

/// The stock layout: one `<segment>_<version>_<field>.faiss[c]` per field and
/// the stock vectors format name, searched through the same reader.
#[test]
fn the_stock_layout_writes_one_index_file_per_field_and_searches_it() {
    let tmp = TempDir::new("knn-faiss-stock");
    let dir = FsDirectory::open(&tmp);
    build(&dir, KnnVectorsFormat::faiss_stock(false, 16, 100).unwrap());
    let reader = DirectoryReader::open(&dir).unwrap();
    assert_eq!(reader.segment_readers().len(), SEGMENTS);
    for seg in reader.segment_readers() {
        let number = field_number(seg);
        let field = seg
            .field_infos()
            .fields
            .iter()
            .find(|f| f.number == number)
            .unwrap();
        assert!(field.attributes.iter().any(|(k, v)| {
            k == "PerFieldKnnVectorsFormat.format" && v == "NativeEngines990KnnVectorsFormat"
        }));
        let faiss = seg.faiss_for(number).unwrap().expect("faiss index");
        assert_eq!(faiss.field(number).unwrap().index().ntotal(), PER_SEGMENT);
        seg.check_integrity().unwrap();
    }
    assert!(files_with(&tmp, "faissm").is_empty());
    assert!(files_with(&tmp, "faissd").is_empty());
    let stock = files_with(&tmp, "faiss").len() + files_with(&tmp, "faissc").len();
    assert_eq!(stock, SEGMENTS);
    let r = recall(&dir, None, |_| true, |d| d as usize);
    assert!(r >= 0.9, "stock layout recall {r}");
}

/// The stock layout under `index.knn.advanced.approximate_threshold`: a
/// flush or merge of fewer vectors than the threshold, or any under a
/// negative one, writes no `.faiss` file, and its segment is searched
/// exactly; a merge reaching the threshold writes one.
#[test]
fn the_stock_layout_skips_the_index_below_the_build_threshold() {
    let format = KnnVectorsFormat::faiss_stock(false, 16, 100).unwrap();
    let stock = |tmp: &TempDir| files_with(tmp, "faiss").len() + files_with(tmp, "faissc").len();
    let tmp = TempDir::new("knn-faiss-threshold");
    let dir = FsDirectory::open(&tmp);
    let mut w = writer(&dir, format, L2);
    w.set_stock_faiss_build_threshold(PER_SEGMENT as i32 + 1);
    assert_eq!(w.stock_faiss_build_threshold(), PER_SEGMENT as i32 + 1);
    build_with(w, L2);
    assert_eq!(stock(&tmp), 0, "no flush reached the threshold");
    let reader = DirectoryReader::open(&dir).unwrap();
    for seg in reader.segment_readers() {
        assert!(seg.faiss_for(field_number(seg)).unwrap().is_none());
    }
    assert_eq!(recall(&dir, None, |_| true, |d| d as usize), 1.0);

    for (threshold, files) in [(-1, 0), (DOCS as i32 + 1, 0), (DOCS as i32, 1)] {
        let tmp = TempDir::new("knn-faiss-threshold-merge");
        let dir = FsDirectory::open(&tmp);
        let mut w = writer(&dir, format, L2);
        w.set_stock_faiss_build_threshold(-1);
        build_with(w, L2);
        let mut w = writer(&dir, format, L2);
        w.set_stock_faiss_build_threshold(threshold);
        w.force_merge(1).unwrap();
        w.commit().unwrap();
        w.close().unwrap();
        assert_eq!(stock(&tmp), files, "a merge of {DOCS} under {threshold}");
        let r = recall(&dir, None, |_| true, |d| d as usize);
        assert!(r >= if files == 0 { 1.0 } else { 0.9 }, "merged recall {r}");
    }
}

/// A writer of plain (not explicit) documents follows the threshold too,
/// and a change on the open writer applies to its next flush.
#[test]
fn a_plain_flush_follows_a_threshold_changed_on_the_open_writer() {
    let tmp = TempDir::new("knn-faiss-threshold-plain");
    let dir = FsDirectory::open(&tmp);
    let v = FieldInfo::new("v", 0).with_vectors(DIM as i32, VectorEncoding::Float32, L2.similarity);
    let mut w = IndexWriter::open(&dir, vec![v], "Lucene104", VERSION).unwrap();
    w.add_vector_field("v").unwrap();
    w.set_knn_vectors_format_for_field("v", KnnVectorsFormat::faiss_stock(false, 16, 100).unwrap());
    w.set_merge_policy(None);
    let stock = || files_with(&tmp, "faiss").len() + files_with(&tmp, "faissc").len();
    for (threshold, files) in [(65, 0), (0, 1)] {
        w.set_stock_faiss_build_threshold(threshold);
        for id in 0..64 {
            let doc = Document { fields: Vec::new() };
            w.add_document_with_vectors(doc, vec![DocumentVector::float32("v", L2.vector(id))])
                .unwrap();
        }
        w.commit().unwrap();
        assert_eq!(stock(), files, "64 vectors flushed under {threshold}");
    }
    w.close().unwrap();
}

/// A stock `HNSW` mapped with `ef_search` records it in the index, as the
/// stock k-NN plugin does: its reader searches with the recorded `efSearch`
/// when a query gives none. Without it the index records Faiss's 16.
#[test]
fn the_stock_layout_records_the_mapped_ef_search() {
    for (format, ef_search, ef_construction) in [
        (
            KnnVectorsFormat::faiss_stock_hnsw(8, 64, 77).unwrap(),
            77,
            64,
        ),
        (
            KnnVectorsFormat::faiss_stock(false, 16, 100).unwrap(),
            16,
            100,
        ),
    ] {
        let tmp = TempDir::new("knn-faiss-stock-ef-search");
        let dir = FsDirectory::open(&tmp);
        build(&dir, format);
        let files = files_with(&tmp, "faiss");
        assert_eq!(files.len(), SEGMENTS);
        for file in files {
            let bytes = std::fs::read(file).unwrap();
            // The stock file is the Faiss bytes, then a 16-byte Lucene footer.
            let index = lucene_faiss::read_index(&bytes[..bytes.len() - 16]).unwrap();
            let lucene_faiss::Index::IdMap { sub, .. } = index else {
                panic!("not an id map");
            };
            let lucene_faiss::Index::Hnsw { hnsw, .. } = *sub else {
                panic!("not an HNSW over flat vectors");
            };
            assert_eq!(hnsw.ef_search, ef_search);
            assert_eq!(hnsw.ef_construction, ef_construction);
        }
        // A merge builds the merged segment's index with the same efSearch.
        let mut w = writer(&dir, format, L2);
        w.force_merge(1).unwrap();
        w.commit().unwrap();
        w.close().unwrap();
        let merged = files_with(&tmp, "faiss");
        assert_eq!(merged.len(), 1);
        let bytes = std::fs::read(&merged[0]).unwrap();
        let lucene_faiss::Index::IdMap { sub, ids } =
            lucene_faiss::read_index(&bytes[..bytes.len() - 16]).unwrap()
        else {
            panic!("not an id map");
        };
        assert_eq!(ids.len(), DOCS);
        let lucene_faiss::Index::Hnsw { hnsw, .. } = *sub else {
            panic!("not an HNSW over flat vectors");
        };
        assert_eq!(hnsw.ef_search, ef_search);
    }
}

#[test]
fn a_stock_ef_search_must_be_positive() {
    assert!(KnnVectorsFormat::faiss_stock_hnsw(16, 100, 0).is_err());
    assert_eq!(
        KnnVectorsFormat::faiss_stock_hnsw(16, 100, 5)
            .unwrap()
            .faiss_ef_search(),
        Some(5)
    );
    assert_eq!(
        KnnVectorsFormat::faiss_stock(false, 16, 100)
            .unwrap()
            .faiss_ef_search(),
        None
    );
    assert_eq!(
        KnnVectorsFormat::hnsw(16, 100).unwrap().faiss_ef_search(),
        None
    );
}

/// A compound segment lists the stock index beside its `.cfs`, as `.faissc`,
/// and reads it from there.
#[test]
fn a_compound_segment_keeps_the_stock_index_outside_the_archive() {
    let tmp = TempDir::new("knn-faiss-stock-compound");
    let dir = FsDirectory::open(&tmp);
    let mut inner = writer(
        &dir,
        KnnVectorsFormat::faiss_stock(false, 16, 100).unwrap(),
        L2,
    );
    inner.set_use_compound_file(true);
    let w = ConcurrentIndexWriter::new(inner, 1).unwrap();
    for start in (0..DOCS).step_by(PER_SEGMENT) {
        let (docs, vectors): (Vec<_>, Vec<_>) =
            (start..start + PER_SEGMENT).map(|id| doc(L2, id)).unzip();
        w.add_explicit_documents_with_vectors_in(None, docs, vectors)
            .unwrap();
        w.flush().unwrap();
    }
    w.commit().unwrap();
    w.into_writer().unwrap().close().unwrap();
    assert_eq!(files_with(&tmp, "faissc").len(), SEGMENTS);
    assert!(files_with(&tmp, "faiss").is_empty());
    assert_eq!(files_with(&tmp, "cfs").len(), SEGMENTS);
    let reader = DirectoryReader::open(&dir).unwrap();
    for seg in reader.segment_readers() {
        let number = field_number(seg);
        let faiss = seg.faiss_for(number).unwrap().expect("faiss index");
        assert_eq!(faiss.field(number).unwrap().index().ntotal(), PER_SEGMENT);
        seg.check_integrity().unwrap();
    }
    let r = recall(&dir, None, |_| true, |d| d as usize);
    assert!(r >= 0.9, "compound stock layout recall {r}");
    drop(reader);

    // The merger sees external .faissc files alongside the compound members.
    let mut w = writer(
        &dir,
        KnnVectorsFormat::faiss_stock(false, 16, 100).unwrap(),
        L2,
    );
    w.force_merge(1).unwrap();
    w.commit().unwrap();
    w.close().unwrap();
    let merged = DirectoryReader::open(&dir).unwrap();
    assert_eq!(merged.segment_readers().len(), 1);
    let seg = &merged.segment_readers()[0];
    let number = field_number(seg);
    let faiss = seg.faiss_for(number).unwrap().expect("merged Faiss index");
    assert_eq!(faiss.field(number).unwrap().index().ntotal(), DOCS);
}

/// A stock index is walked with at least the `efSearch` it recorded, as the
/// k-NN plugin's reader walks it: a search at `k` candidates over an index
/// that recorded a beam of 1,000 answers what faiss answers at that beam,
/// which on a sparse `m = 4` graph differs from what it answers at `k`.
#[test]
fn a_stock_index_is_walked_with_the_ef_search_it_recorded() {
    use lucene_search::document::search_all;
    use lucene_search::knn_search::{KnnLeafKind, KnnLeafQuery};
    const RECORDED: i32 = 1_000;
    let tmp = TempDir::new("knn-faiss-stock-walk");
    let dir = FsDirectory::open(&tmp);
    build(
        &dir,
        KnnVectorsFormat::faiss_stock_hnsw(4, 8, RECORDED).unwrap(),
    );
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let scores = |hits: Vec<(i32, f32)>| -> Vec<u32> {
        hits.iter().map(|(_, score)| score.to_bits()).collect()
    };
    let mut narrower = 0;
    for (i, seg) in reader.segment_readers().iter().enumerate() {
        let faiss = seg
            .faiss_for(field_number(seg))
            .unwrap()
            .expect("faiss index");
        assert!(faiss.is_stock());
        let field = faiss.field(field_number(seg)).unwrap();
        assert_eq!(field.index().recorded_ef_search(), Some(RECORDED));
        let at = |target: &[f32], ef: usize| {
            let params = lucene_faiss::SearchParams {
                ef_search: Some(ef),
                nprobe: None,
            };
            scores(field.search(target, K, &params, None).unwrap())
        };
        for q in 0..30 {
            let target = L2.vector(1_000_000 + q);
            let walked = knn_top_hits(
                &segments[i..=i],
                "v",
                &KnnTarget::Float(target.clone()),
                K,
                K,
                None,
            )
            .unwrap();
            let walked = scores(walked.iter().map(|h| (h.doc_id, h.score)).collect());
            let wide = at(&target, RECORDED as usize);
            assert_eq!(walked, wide, "segment {i} query {q}");
            // A query naming its own `ef_search` is walked with it instead.
            let named = knn_top_hits_options(
                &segments[i..=i],
                "v",
                &KnnTarget::Float(target.clone()),
                K,
                K,
                None,
                None,
                KnnSearchOptions::default().with_native_ef_search(Some(K)),
            )
            .unwrap();
            let named = scores(named.iter().map(|h| (h.doc_id, h.score)).collect());
            assert_eq!(named, at(&target, K), "segment {i} query {q}");
            // The same through a leaf query.
            let leaf = KnnLeafQuery::new(
                "v",
                KnnTarget::Float(target.clone()),
                KnnLeafKind::TopK { k: K, ef_search: K },
            )
            .unwrap()
            .with_native_ef_search(Some(K));
            let leaf = search_all(&segments[i..=i], &leaf).unwrap();
            let mut leaf: Vec<(i32, f32)> = leaf.iter().map(|h| (h.doc_id, h.score)).collect();
            leaf.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            assert_eq!(scores(leaf), at(&target, K), "leaf segment {i} query {q}");
            if at(&target, K) != wide {
                narrower += 1;
            }
        }
    }
    // The comparison can tell: a walk at `k` answers some query otherwise.
    assert!(narrower > 0, "every query answered alike at a beam of {K}");
}

#[test]
fn filters_and_deletions_hold() {
    let tmp = TempDir::new("knn-faiss-filter");
    let dir = FsDirectory::open(&tmp);
    build(&dir, hnsw());
    let even = Clause::Term(TermQuery::new("parity", b"even".to_vec()));
    let r = recall(&dir, Some(&even), |id| id.is_multiple_of(2), |d| d as usize);
    assert!(r >= 0.9, "filtered recall {r}");
    // One in 64: below the leaf's top k, scanned exactly on the raw vectors.
    let rare = Clause::Term(TermQuery::new("rare", b"yes".to_vec()));
    assert_eq!(
        recall(
            &dir,
            Some(&rare),
            |id| id.is_multiple_of(64),
            |d| d as usize
        ),
        1.0
    );
    let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", VERSION).unwrap();
    w.delete_documents_by_term(&[Term {
        field: "parity".into(),
        bytes: b"odd".to_vec(),
    }])
    .unwrap();
    w.commit().unwrap();
    w.close().unwrap();
    let r = recall(&dir, None, |id| id.is_multiple_of(2), |d| d as usize);
    assert!(r >= 0.9, "recall after deletes {r}");
}

/// A filter a graph walk would visit more vectors for than it passes is
/// scanned exactly: half of 1,500 vectors searched for `k` candidates (a
/// beam of 20, which the cost model before the scan rule walked) gives the
/// exact top `k` on every query. One segment of 6,000 searched alike still
/// walks the graph through the same filter, and keeps to it.
#[test]
fn a_filtered_graph_scans_when_the_walk_costs_more() {
    let tmp = TempDir::new("knn-faiss-filter-scan");
    let dir = FsDirectory::open(&tmp);
    build(&dir, hnsw());
    let even = Clause::Term(TermQuery::new("parity", b"even".to_vec()));
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    for q in 0..30 {
        let target = L2.vector(1_000_000 + q);
        let hits = knn_top_hits(
            &segments,
            "v",
            &KnnTarget::Float(target.clone()),
            K,
            K,
            Some(&even),
        )
        .unwrap();
        let got: Vec<usize> = hits.iter().map(|h| h.doc_id as usize).collect();
        assert_eq!(
            got,
            exact_top(L2, &target, K, |id| id.is_multiple_of(2)),
            "query {q}"
        );
    }

    let tmp = TempDir::new("knn-faiss-filter-walk");
    let dir = FsDirectory::open(&tmp);
    let w = ConcurrentIndexWriter::new(writer(&dir, hnsw(), L2), 1).unwrap();
    let (docs, vectors): (Vec<_>, Vec<_>) = (0..6000).map(|id| doc(L2, id)).unzip();
    w.add_explicit_documents_with_vectors_in(None, docs, vectors)
        .unwrap();
    w.commit().unwrap();
    w.into_writer().unwrap().close().unwrap();
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let mut found = 0;
    for q in 0..30 {
        let target = L2.vector(1_000_000 + q);
        let hits = knn_top_hits(
            &segments,
            "v",
            &KnnTarget::Float(target.clone()),
            K,
            K,
            Some(&even),
        )
        .unwrap();
        assert_eq!(hits.len(), K);
        assert!(
            hits.iter().all(|h| h.doc_id % 2 == 0),
            "a hit the filter rejects"
        );
        let mut all: Vec<(usize, f32)> = (0..6000)
            .filter(|id| id % 2 == 0)
            .map(|id| (id, L2.score(&target, &L2.vector(id))))
            .collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        found += hits
            .iter()
            .filter(|h| all[..K].iter().any(|&(id, _)| id == h.doc_id as usize))
            .count();
    }
    let r = found as f64 / (30 * K) as f64;
    assert!(r >= 0.9, "walked filtered recall {r}");
}

#[test]
fn a_merge_rebuilds_the_index_over_the_merged_vectors() {
    for format in [
        hnsw(),
        KnnVectorsFormat::faiss_pq(true, false, 16, 100, 12, 8).unwrap(),
        KnnVectorsFormat::faiss_pq(true, true, 4, 0, 12, 4).unwrap(),
    ] {
        let tmp = TempDir::new("knn-faiss-merge");
        let dir = FsDirectory::open(&tmp);
        build(&dir, format);
        let mut w = writer(&dir, format, L2);
        w.delete_documents_by_term(&[Term {
            field: "rare".into(),
            bytes: b"yes".to_vec(),
        }])
        .unwrap();
        w.commit().unwrap();
        w.force_merge(1).unwrap();
        w.commit().unwrap();
        w.close().unwrap();
        let reader = DirectoryReader::open(&dir).unwrap();
        assert_eq!(reader.segment_readers().len(), 1);
        let seg = &reader.segment_readers()[0];
        let number = field_number(seg);
        let faiss = seg.faiss_for(number).unwrap().expect("merged index");
        assert_eq!(
            faiss.field(number).unwrap().index().ntotal(),
            DOCS - DOCS.div_ceil(64)
        );
        let ids: Vec<usize> = (0..seg.max_doc)
            .map(
                |doc| match &seg.stored_document(doc).unwrap().unwrap().fields[0].value {
                    FieldValue::String(s) => s.parse().unwrap(),
                    other => panic!("id {other:?}"),
                },
            )
            .collect();
        let r = recall(&dir, None, |id| !id.is_multiple_of(64), |d| ids[d as usize]);
        let pq = format.faiss_encoder().is_some();
        assert_eq!(faiss.field(number).unwrap().index().uses_pq(), pq);
        assert!(r >= if pq { 0.2 } else { 0.9 }, "merged recall {r}");
    }
}

#[test]
fn bad_parameters_are_refused() {
    assert!(KnnVectorsFormat::faiss(false, 1, 100).is_err());
    assert!(KnnVectorsFormat::faiss(false, 0, 100).is_err());
    assert!(KnnVectorsFormat::faiss(false, 16, 0).is_err());
    assert!(KnnVectorsFormat::faiss(true, 0, 0).is_err());
    assert!(KnnVectorsFormat::faiss(true, 65_537, 0).is_err());
    assert!(KnnVectorsFormat::faiss(true, 128, 0).is_ok());
}

#[test]
fn every_similarity_and_sparse_fields_score_as_lucene_does() {
    for (similarity, sparse) in [
        (VectorSimilarityFunction::Cosine, false),
        (VectorSimilarityFunction::DotProduct, false),
        (VectorSimilarityFunction::MaximumInnerProduct, false),
        (VectorSimilarityFunction::Euclidean, true),
        (VectorSimilarityFunction::Cosine, true),
    ] {
        let case = Case { similarity, sparse };
        let tmp = TempDir::new(&format!("knn-faiss-{similarity:?}-{sparse}"));
        let dir = FsDirectory::open(&tmp);
        build_case(&dir, hnsw(), case);
        let r = recall_case(&dir, case, None, |_| true, |d| d as usize);
        assert!(r >= 0.9, "{similarity:?} sparse {sparse}: recall {r}");
        let even = Clause::Term(TermQuery::new("parity", b"even".to_vec()));
        let r = recall_case(
            &dir,
            case,
            Some(&even),
            |id| id.is_multiple_of(2),
            |d| d as usize,
        );
        assert!(
            r >= 0.9,
            "{similarity:?} sparse {sparse}: filtered recall {r}"
        );
    }
}

/// `check_integrity` checksums the index files: a flipped byte inside
/// `.faissd` fails it.
#[test]
fn damaged_indexes_are_reported() {
    let tmp = TempDir::new("knn-faiss-damaged");
    let dir = FsDirectory::open(&tmp);
    build(&dir, hnsw());
    let data = files_with(&tmp, "faissd").remove(0);
    let mut bytes = std::fs::read(&data).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 0x40;
    std::fs::write(&data, &bytes).unwrap();
    let reader = DirectoryReader::open(&dir).unwrap();
    assert!(reader
        .segment_readers()
        .iter()
        .any(|seg| seg.check_integrity().is_err()));
}

/// A segment below [`lucene_index::faiss_vectors::MIN_VECTORS`] has no index
/// and is searched exhaustively.
#[test]
fn a_tiny_segment_is_scanned() {
    for (format, count) in [
        (hnsw(), 8),
        (
            KnnVectorsFormat::faiss_pq(false, false, 16, 100, 1, 8).unwrap(),
            192,
        ),
    ] {
        let tmp = TempDir::new("knn-faiss-tiny");
        let dir = FsDirectory::open(&tmp);
        let w = ConcurrentIndexWriter::new(writer(&dir, format, L2), 1).unwrap();
        let (docs, vectors): (Vec<_>, Vec<_>) = (0..count).map(|id| doc(L2, id)).unzip();
        w.add_explicit_documents_with_vectors_in(None, docs, vectors)
            .unwrap();
        w.commit().unwrap();
        w.into_writer().unwrap().close().unwrap();
        assert!(files_with(&tmp, "faissd").is_empty());
        let reader = DirectoryReader::open(&dir).unwrap();
        let opened = reader.open_segments().unwrap();
        let segments = opened.as_open_segments();
        let target = L2.vector(3);
        let hits = knn_top_hits(&segments, "v", &KnnTarget::Float(target), 3, 3, None).unwrap();
        assert_eq!(hits[0].doc_id, 3);
    }
}

/// A radial search of a Faiss HNSW index is Faiss's range search: one walk
/// that returns the matches it reaches, each scored as a top-k hit is, with
/// documents without a vector and deleted ones never returned. A radius every
/// vector is inside returns what the walk reached, not the whole segment.
#[test]
fn a_radial_search_is_one_range_walk_of_the_graph() {
    use lucene_search::document::search_all;
    use lucene_search::knn_search::{KnnLeafKind, KnnLeafQuery};
    let case = Case {
        similarity: VectorSimilarityFunction::Euclidean,
        sparse: true,
    };
    let tmp = TempDir::new("knn-faiss-radial");
    let dir = FsDirectory::open(&tmp);
    build_case(&dir, hnsw(), case);
    let target = vector(1_000_001);
    let mut ranked: Vec<(usize, f32)> = (0..DOCS)
        .filter(|&id| case.has_vector(id))
        .map(|id| (id, case.score(&target, &case.vector(id))))
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let radial_at = |min_score: f32, dir: &FsDirectory, beam: Option<usize>| {
        let reader = DirectoryReader::open(dir).unwrap();
        let opened = reader.open_segments().unwrap();
        let query = KnnLeafQuery::new(
            "v",
            KnnTarget::Float(target.clone()),
            KnnLeafKind::Radial { min_score },
        )
        .unwrap()
        .with_native_ef_search(beam);
        search_all(&opened.as_open_segments(), &query).unwrap()
    };
    let radial = |min_score: f32, dir: &FsDirectory| radial_at(min_score, dir, None);
    for want in [5usize, 40, 300] {
        let min_score = ranked[want - 1].1;
        let hits = radial(min_score, &dir);
        for h in &hits {
            let id = h.doc_id as usize;
            assert!(case.has_vector(id));
            assert!(h.score >= min_score);
            let exact = case.score(&target, &case.vector(id));
            assert!((h.score - exact).abs() <= 1e-5 * exact.max(1.0));
        }
        let found = hits
            .iter()
            .filter(|h| ranked[..want].iter().any(|r| r.0 == h.doc_id as usize))
            .count();
        assert!(
            found as f64 >= 0.95 * want as f64,
            "found {found} of {want}"
        );
    }
    let everything = radial(0.0, &dir);
    assert!(!everything.is_empty() && everything.len() < ranked.len());
    // A query's own `ef_search` sizes the walk: a narrower one reaches fewer.
    let narrow = radial_at(0.0, &dir, Some(16));
    assert!(
        narrow.len() < everything.len(),
        "{} of {}",
        narrow.len(),
        everything.len()
    );
    let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", VERSION).unwrap();
    w.delete_documents_by_term(&[Term {
        field: "parity".into(),
        bytes: b"odd".to_vec(),
    }])
    .unwrap();
    w.commit().unwrap();
    w.close().unwrap();
    let even: Vec<&(usize, f32)> = ranked.iter().filter(|r| r.0.is_multiple_of(2)).collect();
    let hits = radial(even[39].1, &dir);
    assert!(hits.len() >= 38, "{} of 40 after deletes", hits.len());
    assert!(hits.iter().all(|h| h.doc_id % 2 == 0));
}
