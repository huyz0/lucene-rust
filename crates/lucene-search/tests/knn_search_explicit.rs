//! KNN searches over explicit documents with vectors, as the OpenSearch
//! engine writes them: several segments of HNSW (and scalar-quantized HNSW)
//! vectors through a `ConcurrentIndexWriter`, searched whole-reader
//! ([`knn_top_hits`]) and per segment ([`KnnLeafQuery`]), checked against an
//! exhaustive scan.

#![allow(clippy::arithmetic_side_effects)]

use lucene_codecs::field_infos::{FieldInfo, VectorEncoding, VectorSimilarityFunction};
use lucene_codecs::per_field_knn_vectors::KnnVectorsFormat;
use lucene_codecs::stored_fields::{FieldValue, StoredField};
use lucene_index::buffered_updates::Term;
use lucene_index::concurrent_writer::ConcurrentIndexWriter;
use lucene_index::index_writer::{
    DocumentVector, ExplicitDocument, IndexWriter, InvertedField, InvertedTerms,
};
use lucene_index::segment_info::LuceneVersion;
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::document::search_all;
use lucene_search::knn_search::{knn_top_hits, KnnLeafKind, KnnLeafQuery, KnnTarget};
use lucene_search::query::{Clause, TermQuery};
use lucene_store::FsDirectory;
use lucene_util::quantization::ScalarEncoding;
use lucene_util::test_support::TempDir;

const DIM: usize = 8;
const DOCS: usize = 240;
const PER_SEGMENT: usize = 80;

fn vector(id: usize) -> Vec<f32> {
    (0..DIM)
        .map(|d| (((id * 31 + d * 17) % 97) as f32 / 97.0) - 0.5)
        .collect()
}

fn l2_score(a: &[f32], b: &[f32]) -> f32 {
    let d: f32 = a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum();
    1.0 / (1.0 + d)
}

/// `id` stored, the `parity` keyword term (`even`/`odd`) and the vector.
fn doc(id: usize) -> (ExplicitDocument, Vec<DocumentVector>) {
    let mut terms = InvertedTerms::default();
    let term: &[u8] = if id.is_multiple_of(2) {
        b"even"
    } else {
        b"odd"
    };
    terms.push::<Vec<u8>>(term, 1, &[], &[], &[]);
    let mut d = ExplicitDocument::default();
    d.stored.push(StoredField {
        field_number: 0,
        value: FieldValue::String(id.to_string()),
    });
    d.fields.inverted.push(InvertedField {
        field_number: 1,
        terms,
        norm: None,
    });
    (d, vec![DocumentVector::float32("v", vector(id))])
}

fn build(dir: &FsDirectory, format: KnnVectorsFormat) {
    let mut w = IndexWriter::open(
        dir,
        Vec::new(),
        "Lucene104",
        LuceneVersion {
            major: 10,
            minor: 5,
            bugfix: 0,
        },
    )
    .unwrap();
    w.enable_explicit_documents().unwrap();
    w.register_field(FieldInfo::new("id", 0)).unwrap();
    w.register_field(
        FieldInfo::new("parity", 0)
            .with_index_options(lucene_codecs::field_infos::IndexOptions::Docs)
            .with_omit_norms(true),
    )
    .unwrap();
    w.register_field(FieldInfo::new("v", 0).with_vectors(
        DIM as i32,
        VectorEncoding::Float32,
        VectorSimilarityFunction::Euclidean,
    ))
    .unwrap();
    w.set_knn_vectors_format_for_field("v", format);
    w.set_ram_buffer_size_mb(64.0).unwrap();
    w.set_merge_policy(None);
    let w = ConcurrentIndexWriter::new(w, 1).unwrap();
    for start in (0..DOCS).step_by(PER_SEGMENT) {
        let (docs, vectors): (Vec<_>, Vec<_>) = (start..start + PER_SEGMENT).map(doc).unzip();
        w.add_explicit_documents_with_vectors_in(None, docs, vectors)
            .unwrap();
        w.flush().unwrap();
    }
    w.commit().unwrap();
    w.into_writer().unwrap().close().unwrap();
}

fn exact_top(target: &[f32], k: usize, keep: impl Fn(usize) -> bool) -> Vec<(usize, f32)> {
    let mut all: Vec<(usize, f32)> = (0..DOCS)
        .filter(|&id| keep(id))
        .map(|id| (id, l2_score(target, &vector(id))))
        .collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    all.truncate(k);
    all
}

/// Exact scores must find exactly `want`; quantized scores (int7 codes, as
/// Lucene scores them) must find most of it.
fn assert_ids(got: &[usize], want: &[usize], exact: bool, what: &str) {
    if exact {
        assert_eq!(got, want, "{what}");
    } else {
        let found = got.iter().filter(|d| want.contains(d)).count();
        assert!(
            found * 10 >= want.len() * 7 && got.len() == want.len(),
            "{what}: {got:?} vs {want:?}"
        );
    }
}

fn check(format: KnnVectorsFormat, exact_scores: bool) {
    let tmp = TempDir::new("knn-search-explicit");
    let dir = FsDirectory::open(&tmp);
    build(&dir, format);
    let reader = DirectoryReader::open(&dir).unwrap();
    assert_eq!(reader.segment_readers().len(), DOCS / PER_SEGMENT);
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let target = vector(7777);
    // Doc ids are ids: one writer thread, segments in order.
    let k = 10;
    let hits = knn_top_hits(
        &segments,
        "v",
        &KnnTarget::Float(target.clone()),
        k,
        100,
        None,
    )
    .unwrap();
    let want = exact_top(&target, k, |_| true);
    let got: Vec<usize> = hits.iter().map(|h| h.doc_id as usize).collect();
    let want_ids: Vec<usize> = want.iter().map(|w| w.0).collect();
    assert_ids(&got, &want_ids, exact_scores, "global top");
    if exact_scores {
        for (h, w) in hits.iter().zip(&want) {
            assert!((h.score - w.1).abs() < 1e-6, "{} vs {}", h.score, w.1);
        }
    }
    // Quantized scores stay close to each hit's float score: wrong
    // corrections, query quantization or ordinals would drift far from it.
    for h in &hits {
        let float = l2_score(&target, &vector(h.doc_id as usize));
        assert!(
            (h.score - float).abs() <= 0.02 * float,
            "doc {}: {} vs {float}",
            h.doc_id,
            h.score
        );
    }

    // Filtered to even documents.
    let even = Clause::Term(TermQuery::new("parity", b"even".to_vec()));
    let hits = knn_top_hits(
        &segments,
        "v",
        &KnnTarget::Float(target.clone()),
        k,
        100,
        Some(&even),
    )
    .unwrap();
    let got: Vec<usize> = hits.iter().map(|h| h.doc_id as usize).collect();
    let want: Vec<usize> = exact_top(&target, k, |id| id.is_multiple_of(2))
        .iter()
        .map(|w| w.0)
        .collect();
    assert_ids(&got, &want, exact_scores, "filtered top");

    // Per segment: k hits from every segment.
    let leaf = KnnLeafQuery::new(
        "v",
        KnnTarget::Float(target.clone()),
        KnnLeafKind::TopK {
            k: 5,
            ef_search: 100,
        },
    )
    .unwrap();
    let all = search_all(&segments, &leaf).unwrap();
    assert_eq!(all.len(), 5 * (DOCS / PER_SEGMENT));
    for seg in 0..DOCS / PER_SEGMENT {
        let lo = seg * PER_SEGMENT;
        let mut got: Vec<usize> = all
            .iter()
            .map(|h| h.doc_id as usize)
            .filter(|&d| d >= lo && d < lo + PER_SEGMENT)
            .collect();
        got.sort_unstable();
        let mut want: Vec<usize> = exact_top(&target, 5, |id| id >= lo && id < lo + PER_SEGMENT)
            .iter()
            .map(|w| w.0)
            .collect();
        want.sort_unstable();
        assert_ids(&got, &want, exact_scores, "segment");
    }

    // Radial: everything scoring at least the 20th best's score.
    let threshold = exact_top(&target, 20, |_| true)[19].1;
    let radial = KnnLeafQuery::new(
        "v",
        KnnTarget::Float(target.clone()),
        KnnLeafKind::Radial {
            min_score: threshold,
        },
    )
    .unwrap();
    let all = search_all(&segments, &radial).unwrap();
    if exact_scores {
        assert_eq!(all.len(), 20);
    }
    // Not vacuous: quantized scores are close to the float ones, so the
    // search still finds most of the 20.
    assert!(all.len() >= 14, "{} hits", all.len());
    assert!(all.iter().all(|h| h.score >= threshold));
}

#[test]
fn hnsw_float_vectors_find_the_exact_neighbours() {
    check(KnnVectorsFormat::hnsw(16, 100).unwrap(), true);
}

#[test]
fn quantized_hnsw_vectors_are_searched() {
    check(
        KnnVectorsFormat::hnsw_scalar_quantized(ScalarEncoding::SevenBit, 16, 100).unwrap(),
        false,
    );
}

#[test]
fn deleted_documents_are_never_returned() {
    let tmp = TempDir::new("knn-search-explicit-deletes");
    let dir = FsDirectory::open(&tmp);
    build(&dir, KnnVectorsFormat::default());
    {
        let mut w = IndexWriter::open(
            &dir,
            Vec::new(),
            "Lucene104",
            LuceneVersion {
                major: 10,
                minor: 5,
                bugfix: 0,
            },
        )
        .unwrap();
        w.delete_documents_by_term(&[Term {
            field: "parity".into(),
            bytes: b"odd".to_vec(),
        }])
        .unwrap();
        w.commit().unwrap();
        w.close().unwrap();
    }
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let target = vector(4242);
    let hits = knn_top_hits(
        &segments,
        "v",
        &KnnTarget::Float(target.clone()),
        10,
        100,
        None,
    )
    .unwrap();
    let got: Vec<usize> = hits.iter().map(|h| h.doc_id as usize).collect();
    let want: Vec<usize> = exact_top(&target, 10, |id| id.is_multiple_of(2))
        .iter()
        .map(|w| w.0)
        .collect();
    assert_eq!(got, want);
}

/// Radial search at thresholds from "only the best" to "everything" and past
/// the best score: every hit really scores at least the threshold with its
/// exact score, none repeats, and the search finds nearly all of the
/// documents an exhaustive scan finds. A threshold above every score finds
/// nothing, and one at or below the worst finds all of them.
#[test]
fn radial_search_matches_an_exhaustive_scan_at_every_threshold() {
    let tmp = TempDir::new("knn-search-explicit-radial");
    let dir = FsDirectory::open(&tmp);
    build(&dir, KnnVectorsFormat::hnsw(16, 100).unwrap());
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let target = vector(7777);
    let ranked = exact_top(&target, DOCS, |_| true);
    let best = ranked[0].1;
    let worst = ranked[DOCS - 1].1;
    // Vectors repeat across ids, so ties make the count at a threshold
    // larger than its rank: count the scores reaching it.
    let thresholds = [
        ranked[0].1,
        ranked[4].1,
        ranked[49].1,
        ranked[149].1,
        worst,
        best + 1.0,
    ];
    for threshold in thresholds {
        let expected = ranked.iter().filter(|r| r.1 >= threshold).count();
        let query = KnnLeafQuery::new(
            "v",
            KnnTarget::Float(target.clone()),
            KnnLeafKind::Radial {
                min_score: threshold,
            },
        )
        .unwrap();
        let hits = search_all(&segments, &query).unwrap();
        let mut ids: Vec<i32> = hits.iter().map(|h| h.doc_id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), hits.len(), "a document repeats at {threshold}");
        for h in &hits {
            let exact = l2_score(&target, &vector(h.doc_id as usize));
            assert!(h.score >= threshold, "{} < {threshold}", h.score);
            assert!((h.score - exact).abs() < 1e-6, "{} vs {exact}", h.score);
        }
        assert!(
            hits.len() <= expected && hits.len() * 10 >= expected * 9,
            "threshold {threshold}: found {} of {expected}",
            hits.len()
        );
    }
}

#[test]
fn buffered_vectors_merge_with_disk_hits_in_global_doc_order_after_filtering() {
    use lucene_codecs::buffer_vectors::{BufferGraph, BufferVector};
    use lucene_search::knn_search::{knn_top_hits_buffered, BufferedVectors};
    use lucene_search::Error;

    let tmp = TempDir::new("knn-search-buffered");
    let dir = FsDirectory::open(&tmp);
    build(&dir, KnnVectorsFormat::hnsw(16, 100).unwrap());
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    assert_eq!(segments.len(), 3);

    // Segment zero stays on disk. The buffer's document zero is the first
    // document of segment one. Leave the vectors pending for exact scoring.
    let graph = BufferGraph::new(
        VectorEncoding::Float32,
        VectorSimilarityFunction::Euclidean,
        DIM,
        16,
        100,
        42,
    )
    .unwrap();
    for id in PER_SEGMENT..DOCS {
        // Only the buffer has an exact match at its first document. A
        // search that ignores the buffer would return [4, 198, ...].
        let source = if id == PER_SEGMENT { 4 } else { id };
        graph
            .push(
                (id - PER_SEGMENT) as i32,
                BufferVector::Float32(vector(source).into()),
            )
            .unwrap();
    }
    let mut buffer = BufferedVectors {
        index: &graph,
        count: graph.len(),
        segments: 1..3,
    };
    let target = vector(4);
    let query = KnnTarget::Float(target.clone());
    let filter = Clause::Term(TermQuery::new("parity", "even"));
    let search = |buffers: &[BufferedVectors<'_>], slack| {
        knn_top_hits_buffered(
            &segments,
            "v",
            &query,
            12,
            DOCS,
            Some(&filter),
            0,
            buffers,
            Some(slack),
        )
    };
    let got = search(std::slice::from_ref(&buffer), 0.0).unwrap();
    let mut expected = exact_top(&target, 11, |id| id != PER_SEGMENT && id.is_multiple_of(2));
    expected.insert(1, (PER_SEGMENT, 1.0));
    let ids: Vec<_> = got.iter().map(|hit| hit.doc_id as usize).collect();
    assert_eq!(ids, expected.iter().map(|&(id, _)| id).collect::<Vec<_>>());
    // All three exact matches tie across disk and both buffered segments.
    assert_eq!(&ids[..3], &[4, 80, 198]);
    assert!(got[..3].iter().all(|hit| hit.score == 1.0));
    for (hit, &(_, score)) in got.iter().zip(&expected) {
        assert!(
            (hit.score - score).abs() < 1e-6,
            "doc {}: {} vs {score}",
            hit.doc_id,
            hit.score
        );
    }
    assert!(search(&[], f32::NAN).is_err());
    buffer.segments = 1..4;
    assert!(
        matches!(search(&[buffer], 0.0), Err(Error::MissingSegmentReader(reason)) if reason.contains("outside the reader"))
    );
}

#[test]
fn knn_leaf_queries_validate_parameters_and_require_segment_readers() {
    use lucene_search::collectors::NoOpCollector;
    use lucene_search::document::DocumentQuery;
    use lucene_search::knn_search::{knn_top_hits_grouped, KnnGroupBy};
    use lucene_search::top_field::CollapseKind;
    use lucene_search::Error;

    let query = |kind| KnnLeafQuery::new("v", KnnTarget::Float(vector(0)), kind);
    for kind in [
        KnnLeafKind::TopK { k: 0, ef_search: 4 },
        KnnLeafKind::Radial {
            min_score: f32::NAN,
        },
    ] {
        assert!(matches!(query(kind), Err(Error::InvalidKnnQuery(_))));
    }
    let leaf = query(KnnLeafKind::TopK { k: 1, ef_search: 4 }).unwrap();
    assert_eq!(leaf.field(), Some("v"));
    assert!(!leaf.constant_score());
    assert!(leaf.needs_live_docs());
    assert!(leaf.empty_filter_matches_nothing());
    assert!(leaf.equals(&leaf.clone()));
    assert!(!leaf.equals(&query(KnnLeafKind::Radial { min_score: 0.5 }).unwrap()));

    let tmp = TempDir::new("knn-search-no-reader");
    let dir = FsDirectory::open(&tmp);
    build(&dir, KnnVectorsFormat::default());
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let mut segments = opened.as_open_segments();
    segments[0].reader = None;
    assert!(matches!(
        leaf.score_leaf(&segments[0], 1.0, &mut NoOpCollector),
        Err(Error::MissingSegmentReader(_))
    ));
    assert!(matches!(
        knn_top_hits(&segments, "v", &leaf.target, 1, 4, None),
        Err(Error::MissingSegmentReader(_))
    ));
    let groups = KnnGroupBy {
        field: "group".into(),
        kind: CollapseKind::Numeric,
        per_group: 1,
    };
    assert!(matches!(
        knn_top_hits_grouped(&segments, "v", &leaf.target, 1, 4, None, &groups, 0),
        Err(Error::MissingSegmentReader(_))
    ));
}

/// A k-NN query under a block join picks its hits among the live documents,
/// though the join itself lets a deleted child bring its parent.
#[test]
fn a_joined_knn_query_passes_over_deleted_children() {
    use lucene_search::extended_query::DocumentClause;
    use lucene_search::index_searcher::IndexSearcher;
    use lucene_search::join::{QueryBitSetProducer, ScoreMode, ToParentBlockJoinQuery};
    use lucene_search::query::BooleanQuery;
    let tmp = TempDir::new("knn-search-joined-deletes");
    let dir = FsDirectory::open(&tmp);
    build(&dir, KnnVectorsFormat::default());
    let version = LuceneVersion {
        major: 10,
        minor: 5,
        bugfix: 0,
    };
    let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", version).unwrap();
    w.delete_documents_by_term(&[Term::new("parity", "odd")])
        .unwrap();
    w.commit().unwrap();
    w.close().unwrap();
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let norms = vec![None; segments.len()];
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let one = |c: Clause| BooleanQuery {
        must: vec![c],
        ..Default::default()
    };
    let even = one(Clause::Term(TermQuery::new("parity", "even")));
    for odd in [5, 21, 47] {
        let kind = KnnLeafKind::TopK {
            k: 1,
            ef_search: 100,
        };
        let knn = KnnLeafQuery::new("v", KnnTarget::Float(vector(odd)), kind).unwrap();
        let knn: Clause = DocumentClause::new("knn", std::sync::Arc::new(knn)).into();
        let parents = std::sync::Arc::new(QueryBitSetProducer::new(even.clone()));
        let join = ToParentBlockJoinQuery::new(knn, parents, ScoreMode::None);
        let join = one(join.into());
        let hits = searcher.search_sorted(
            reader.segment_readers(),
            &join,
            10,
            &[lucene_search::top_field::SortField::doc()],
            None,
        );
        let nearest = exact_top(&vector(odd), 1, |id| id < PER_SEGMENT && id % 2 == 0)[0].0;
        assert_ne!(nearest + 2, odd + 1);
        // The parent after the live document the k-NN query found.
        let hit = hits.unwrap().hits[0].doc;
        assert_eq!(hit as usize, nearest + 2);
        // The k-NN query reads the segment's reader, explained too. (Its
        // document is a parent itself, so advancing to the next one's block
        // finds no child, in Java as well.)
        assert!(!searcher.explain(&join, hit).unwrap().matched);
    }
}
