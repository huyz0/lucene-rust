//! Sorted, collapsed, rescored, joined and grouped searches whose inputs meet
//! in one search: a sort that needs the searcher, a returned cursor used
//! again, a clause the reader must rewrite inside a join, a group whose
//! members compete with each other. Each index is a handful of documents
//! whose answer follows by hand from Lucene's rules.

#![allow(clippy::arithmetic_side_effects)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use lucene_codecs::field_infos::{
    DocValuesSkipIndexType, DocValuesType, FieldInfo, IndexOptions, VectorSimilarityFunction,
};
use lucene_index::document::{
    Document, KnnFloatVectorField, LatLonDocValuesField, LongPoint, NumericDocValuesField,
    SortedDocValuesField, SortedNumericDocValuesField, Store, StringField, TextField,
};
use lucene_index::index_writer::{ExplicitDocument, IndexWriter, InvertedField, InvertedTerms};
use lucene_index::segment_info::{
    IndexSortField, IndexSortKind, LuceneVersion, NumericSortKey, SortedNumericSelector,
    SortedSetSelector, StringMissingValue,
};
use lucene_search::collector::{TotalHits, TotalHitsRelation};
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::document::geo::LatLonPointSortField;
use lucene_search::function::{
    from_double_values_source, index_reader_functions::term_freq, sort_field,
    valuesource::ConstValueSource, FunctionMatchQuery,
};
use lucene_search::index_searcher::IndexSearcher;
use lucene_search::join::{
    create_global_ordinals_join_query, BitSetProducer, DiversifyingChildrenFloatKnnVectorQuery,
    ParentChildrenBlockJoinQuery, ParentsChildrenBlockJoinQuery, QueryBitSetProducer, ScoreMode,
    ToChildBlockJoinQuery,
};
use lucene_search::knn_search::{knn_top_hits_grouped, KnnGroupBy, KnnTarget};
use lucene_search::multi_segment::OpenSegment;
use lucene_search::query::{
    BooleanQuery, Clause, MatchAllDocsQuery, PointsRangeQuery, PrefixQuery, SpanQuery, TermQuery,
};
use lucene_search::reader::exitable::QueryTimeout;
use lucene_search::reader::sorting::{sort_doc_map, SortingCodecReader};
use lucene_search::reader::{CodecReader, LeafReader};
use lucene_search::rescorer::{RescoreTopNQuery, SortRescorer};
use lucene_search::sandbox::search::PhraseWildcardBuilder;
use lucene_search::similarities::BooleanSimilarity;
use lucene_search::spans::payloads::{PayloadDecoder, PayloadFunction, PayloadScoreQuery};
use lucene_search::spans::SpanNode;
use lucene_search::top_docs::{ShardScoreDoc, TopDocs};
use lucene_search::top_field::{search_collapsed, CollapseKind, SortField, SortType};
use lucene_search::values_source::{self, ValuesContext};
use lucene_search::vector_query::{
    search_grouped_float_knn_per_segment, KnnFloatVectorQuery, KnnSegment, SegmentGroups,
    VectorsInput,
};
use lucene_store::FsDirectory;
use lucene_util::fixed_bit_set::FixedBitSet;
use lucene_util::test_support::TempDir;

const VERSION: LuceneVersion = LuceneVersion {
    major: 10,
    minor: 5,
    bugfix: 0,
};

/// One segment written by `write`, opened with its points and searched by
/// `search`.
fn with_index(
    name: &str,
    write: impl FnOnce(&mut IndexWriter<'_>),
    search: impl FnOnce(&IndexSearcher<'_, '_>, &DirectoryReader),
) {
    with_segments(name, 1, write, search);
}

/// As [`with_index`], for documents written as `count` segments.
fn with_segments(
    name: &str,
    count: usize,
    write: impl FnOnce(&mut IndexWriter<'_>),
    search: impl FnOnce(&IndexSearcher<'_, '_>, &DirectoryReader),
) {
    let tmp = TempDir::new(name);
    let dir = FsDirectory::open(&tmp);
    {
        let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", VERSION).unwrap();
        write(&mut w);
        w.commit().unwrap();
    }
    let reader = DirectoryReader::open(&dir).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let segments = opened.as_open_segments();
    assert_eq!(segments.len(), count);
    let norms = vec![None; segments.len()];
    search(&IndexSearcher::new(&segments, &norms).unwrap(), &reader);
}

/// A document of the fields given.
macro_rules! doc {
    ($($field:expr),* $(,)?) => {{
        let mut d = Document::new();
        $(d.add($field);)*
        d
    }};
}

fn keyword(field: &str, value: &str) -> StringField {
    StringField::new(field, value, Store::No)
}

fn term(field: &str, value: &str) -> Clause {
    Clause::Term(TermQuery::new(field, value.as_bytes().to_vec()))
}

fn all() -> Clause {
    Clause::MatchAllDocs(MatchAllDocsQuery::new(0))
}

fn must(clause: impl Into<Clause>) -> BooleanQuery {
    BooleanQuery {
        must: vec![clause.into()],
        ..Default::default()
    }
}

fn exactly(value: u64) -> TotalHits {
    TotalHits {
        value,
        relation: TotalHitsRelation::EqualTo,
    }
}

fn docs_of(searcher: &IndexSearcher<'_, '_>, query: &BooleanQuery) -> Vec<i32> {
    let mut docs: Vec<i32> = searcher
        .search(query, 10)
        .unwrap()
        .score_docs
        .iter()
        .map(|h| h.doc)
        .collect();
    docs.sort_unstable();
    docs
}

/// `RescoreTopNQuery` over everything: the lowest document, scored 1.
fn first_rescored(query: Clause) -> Clause {
    RescoreTopNQuery::new(must(query), values_source::constant(1.0), 1)
        .unwrap()
        .into()
}

#[test]
fn a_sorted_search_rewrites_a_rescore_clause() {
    with_index(
        "sorted-rescore",
        |w| {
            for _ in 0..2 {
                w.add_fields_document(&doc![keyword("f", "a")]).unwrap();
            }
        },
        |searcher, reader| {
            let query = must(first_rescored(all()));
            let sort = [SortField::score(), SortField::doc()];
            for counting in [false, true] {
                let top = if counting {
                    searcher.search_sorted_counting_all(
                        reader.segment_readers(),
                        &query,
                        1,
                        &sort,
                        None,
                    )
                } else {
                    searcher.search_sorted(reader.segment_readers(), &query, 1, &sort, None)
                }
                .unwrap();
                assert_eq!(top.hits.iter().map(|h| h.doc).collect::<Vec<_>>(), [0]);
                assert_eq!(top.total, exactly(1));
            }
        },
    );
}

#[derive(Debug)]
struct Expired(AtomicUsize);

impl QueryTimeout for Expired {
    fn should_exit(&self) -> bool {
        self.0.fetch_add(1, Ordering::Relaxed);
        true
    }
}

#[test]
fn a_sorted_search_stops_at_the_searchers_timeout() {
    with_index(
        "sorted-timeout",
        |w| {
            for i in 0..500 {
                let n = NumericDocValuesField::new("n", i % 7);
                w.add_fields_document(&doc![keyword("f", "a"), n]).unwrap();
            }
        },
        |searcher, reader| {
            let readers = reader.segment_readers();
            let sort = [SortField::numeric("n", SortType::Long, true)];
            for query in [must(all()), must(term("f", "a"))] {
                let mut searcher = IndexSearcher::new(searcher.segments(), &[None]).unwrap();
                let full = searcher
                    .search_sorted_counting_all(readers, &query, 3, &sort, None)
                    .unwrap();
                assert_eq!(full.total.value, 500);
                assert!(!searcher.timed_out());

                let timeout = Arc::new(Expired(AtomicUsize::new(0)));
                searcher.set_timeout(Some(timeout.clone()));
                let top = searcher
                    .search_sorted_counting_all(readers, &query, 3, &sort, None)
                    .unwrap();
                assert!(top.hits.is_empty(), "{:?}", top.hits);
                assert!(searcher.timed_out());
                assert!(timeout.0.load(Ordering::Relaxed) > 0);
            }
        },
    );
}

/// The hits of the first `n` pages of one hit each, every page continued from
/// the hit the one before returned.
fn pages(
    searcher: &IndexSearcher<'_, '_>,
    reader: &DirectoryReader,
    sort: &[SortField],
    n: usize,
) -> Vec<i32> {
    let mut after = None;
    let mut out = Vec::new();
    for _ in 0..n {
        let top = searcher
            .search_sorted_counting_all(
                reader.segment_readers(),
                &must(all()),
                1,
                sort,
                after.as_ref(),
            )
            .unwrap();
        out.extend(top.hits.first().map(|h| h.doc));
        after = top.hits.into_iter().next();
        if after.is_none() {
            break;
        }
    }
    out
}

#[test]
fn a_distance_sorts_hit_continues_the_search() {
    with_index(
        "distance-pages",
        |w| {
            for lat in [2.0, 1.0, 3.0] {
                let p = LatLonDocValuesField::new("p", lat, 0.0).unwrap();
                w.add_fields_document(&doc![p]).unwrap();
            }
            w.add_fields_document(&doc![keyword("f", "nowhere")])
                .unwrap();
        },
        |searcher, reader| {
            let source = LatLonPointSortField::new("p", 0.0, 0.0)
                .unwrap()
                .comparator_source();
            let sort = [SortField::with_source("p", source, false), SortField::doc()];
            assert_eq!(pages(searcher, reader, &sort, 5), [1, 0, 2, 3]);
            // The value reported is `LatLonPointDistanceComparator`'s: metres.
            let top = searcher
                .search_sorted(reader.segment_readers(), &must(all()), 1, &sort, None)
                .unwrap();
            let metres = lucene_util::numeric_utils::sortable_long_to_double(top.hits[0].values[0]);
            assert!((metres - 111_195.0).abs() < 10.0, "{metres}");
            // So does a sort rescore's.
            let first = TopDocs {
                total_hits: exactly(2),
                score_docs: vec![ShardScoreDoc::new(0, 1.0), ShardScoreDoc::new(1, 1.0)],
            };
            let rescored = SortRescorer::new(sort.to_vec())
                .rescore_field_docs(&ValuesContext::new(searcher), &first, 2)
                .unwrap();
            assert_eq!(rescored.hits[0].fields.doc, 1);
            assert_eq!(rescored.hits[0].fields.values[0], top.hits[0].values[0]);
        },
    );
}

#[test]
fn every_sorted_search_reports_a_distance_sorts_metres() {
    use lucene_index::document::Geo3DDocValuesField;
    use lucene_search::document::geo::geo3d::geo3d_doc_values_field;
    use lucene_search::index_searcher::Escalation;
    use lucene_search::top_field::{search_sorted_escalating, search_sorted_min_score, FieldDoc};
    use lucene_spatial3d::GeoPoint;
    let wgs84 = lucene_spatial3d::PlanetModel::wgs84();
    with_segments(
        "distance-entries",
        3,
        |w| {
            for lat in [2.0, 1.0, 3.0] {
                let p = LatLonDocValuesField::new("p", lat, 0.0).unwrap();
                let g = Geo3DDocValuesField::new(
                    "g",
                    &GeoPoint::from_lat_lon(&wgs84, lat.to_radians(), 0.0).unwrap(),
                    &wgs84,
                )
                .unwrap();
                w.add_fields_document(&doc![p, g]).unwrap();
                w.commit().unwrap();
            }
        },
        |searcher, reader| {
            let flat = LatLonPointSortField::new("p", 0.0, 0.0).unwrap();
            let round =
                geo3d_doc_values_field::new_distance_sort("g", 0.0, 0.0, 1_000_000.0, &wgs84)
                    .unwrap();
            let keys = [SortField::with_source(
                "p",
                flat.key_comparator_source(),
                false,
            )];
            let metres = [SortField::with_source("p", flat.comparator_source(), false)];
            let page = |sort: &[SortField], after: Option<&FieldDoc>| {
                let top =
                    searcher.search_sorted(reader.segment_readers(), &must(all()), 2, sort, after);
                top.unwrap().hits
            };
            // Hits that carry sort keys are paged by metres all the same.
            let last = page(&metres, None).pop();
            assert!(page(&keys, None)[1].values < last.as_ref().unwrap().values);
            let next = page(&keys, last.as_ref());
            assert_eq!(next.iter().map(|h| h.doc).collect::<Vec<_>>(), [2]);
            for (field, source) in [
                ("p", flat.comparator_source()),
                ("g", round.comparator_source()),
            ] {
                let sort = [SortField::with_source(field, source, false)];
                let segments = searcher.segments();
                let readers = reader.segment_readers();
                let norms = vec![None; segments.len()];
                let q = must(all());
                let sliced = |after: Option<&FieldDoc>, slices: &[Vec<usize>]| {
                    search_sorted_min_score(
                        segments, readers, &q, &norms, &sort, 2, 100, after, false, slices, None,
                    )
                    .unwrap()
                    .hits
                };
                let escalating = |after: Option<&FieldDoc>| {
                    let now = Escalation {
                        after: std::time::Duration::ZERO,
                        min_left: std::time::Duration::ZERO,
                        slices: || 2,
                        step: 1,
                    };
                    search_sorted_escalating(
                        segments,
                        readers,
                        &q,
                        &norms,
                        &sort,
                        (2, 100),
                        after,
                        None,
                        now,
                    )
                    .unwrap()
                    .hits
                };
                let want = searcher
                    .search_sorted(readers, &q, 2, &sort, None)
                    .unwrap()
                    .hits;
                assert_eq!(want.iter().map(|h| h.doc).collect::<Vec<_>>(), [1, 0]);
                for (hit, degrees) in want.iter().zip([1.0, 2.0]) {
                    let metres = lucene_util::numeric_utils::sortable_long_to_double(hit.values[0]);
                    assert!((metres / degrees - 111_195.0).abs() < 200.0, "{metres}");
                }
                let halves = [vec![0], (1..segments.len()).collect()];
                for page in [sliced(None, &[]), sliced(None, &halves), escalating(None)] {
                    assert_eq!(page, want);
                }
                // The last hit continues the search in each of them.
                let last = want.last();
                for page in [sliced(last, &[]), sliced(last, &halves), escalating(last)] {
                    assert_eq!(page.iter().map(|h| h.doc).collect::<Vec<_>>(), [2]);
                }
            }
        },
    );
}

#[test]
fn a_sort_rescore_counts_the_hits_it_reranked() {
    with_index(
        "sort-rescore",
        |w| {
            for _ in 0..3 {
                w.add_fields_document(&doc![keyword("f", "a")]).unwrap();
            }
        },
        |searcher, _| {
            let ctx = ValuesContext::new(searcher);
            let first = TopDocs {
                total_hits: exactly(3),
                score_docs: vec![ShardScoreDoc::new(1, 2.0), ShardScoreDoc::new(0, 1.0)],
            };
            let by_doc = SortRescorer::new(vec![SortField::doc()]);
            let top = by_doc.rescore_field_docs(&ctx, &first, 2).unwrap();
            assert_eq!(top.total_hits, exactly(2));
        },
    );
}

#[test]
fn values_sources_sort_without_a_rewrite_by_the_caller() {
    with_index(
        "source-sorts",
        |w| {
            for text in ["a a", "b", "a a a", "a"] {
                w.add_fields_document(&doc![TextField::new("f", text, Store::No)])
                    .unwrap();
            }
        },
        |searcher, reader| {
            let readers = reader.segment_readers();
            let run = |query: &BooleanQuery, sort: SortField| -> Vec<i32> {
                let top = searcher
                    .search_sorted_counting_all(readers, query, 4, &[sort, SortField::doc()], None)
                    .unwrap();
                top.hits.iter().map(|h| h.doc).collect()
            };
            // A term's frequency, read from the segment's postings.
            let freq = values_source::double_sort_field(term_freq("f", b"a"), false, 0.0);
            assert_eq!(run(&must(all()), freq), [1, 3, 0, 2]);
            // The score, through a `ValueSource`.
            let scores = sort_field(from_double_values_source(values_source::scores()), true);
            assert_eq!(
                run(&must(term("f", "a")), scores),
                run(&must(term("f", "a")), SortField::score())
            );
            // A source `ValueSource.getSortField` makes rewrite itself.
            let one = sort_field(Arc::new(ConstValueSource::new(1.0)), false);
            assert_eq!(run(&must(all()), one), [0, 1, 2, 3]);
        },
    );
}

#[test]
fn a_points_range_is_read_from_the_points_in_a_sorted_index() {
    with_index(
        "points-over-sort",
        |w| {
            w.enable_explicit_documents().unwrap();
            w.register_field(
                FieldInfo::new("x", 0)
                    .with_doc_values(DocValuesType::Numeric, DocValuesSkipIndexType::None, -1)
                    .with_points(1, 1, 8),
            )
            .unwrap();
            w.set_index_sort(Some(&[IndexSortField::long("x", false, None)]))
                .unwrap();
            for (value, point) in [(1, 2), (2, 1)] {
                w.add_fields_document(&doc![
                    keyword("f", "a"),
                    NumericDocValuesField::new("x", value),
                    LongPoint::new("x", &[point]).unwrap(),
                ])
                .unwrap();
            }
        },
        |searcher, _| {
            let query = BooleanQuery {
                must: vec![term("f", "a")],
                filter: vec![Clause::PointsRange(PointsRangeQuery::new("x", 1, 1))],
                ..Default::default()
            };
            assert_eq!(docs_of(searcher, &query), [1]);
        },
    );
}

#[test]
fn a_collapse_scores_by_the_segments_similarity() {
    with_index(
        "collapse-similarity",
        |w| {
            w.add_fields_document(&doc![
                TextField::new("f", "a", Store::No),
                NumericDocValuesField::new("g", 5),
            ])
            .unwrap();
        },
        |searcher, reader| {
            let by_g = [SortField::numeric("g", SortType::Long, false)];
            let run = |similarity: Option<&'static BooleanSimilarity>| {
                let segments: Vec<OpenSegment<'_>> = searcher
                    .segments()
                    .iter()
                    .map(|s| OpenSegment {
                        similarity: similarity.map(|s| s as _),
                        ..*s
                    })
                    .collect();
                let top = search_collapsed(
                    &segments,
                    reader.segment_readers(),
                    &must(term("f", "a")),
                    &[None],
                    &by_g,
                    "g",
                    CollapseKind::Numeric,
                    1,
                    None,
                    true,
                    &[],
                    Some(0.5),
                )
                .unwrap();
                (top[0].hits.len(), top[0].max_score)
            };
            assert_eq!(run(Some(&BooleanSimilarity)), (1, 1.0));
            // BM25 scores the only document below the minimum.
            assert_eq!(run(None).0, 0);
        },
    );
}

/// Children `c0`, `c1` of a parent `p`, each child's `f` holding a phrase.
fn write_family(w: &mut IndexWriter<'_>) {
    let child = |text: &str| doc![keyword("kind", "c"), TextField::new("f", text, Store::No),];
    let parent = doc![
        keyword("kind", "p"),
        TextField::new("f", "x y", Store::No),
        NumericDocValuesField::new("level", 1),
    ];
    w.add_fields_documents(&[child("a bx"), child("a cx"), parent])
        .unwrap();
}

#[test]
fn clauses_the_reader_rewrites_are_rewritten_inside_block_joins() {
    with_index("rewrites-in-joins", write_family, |searcher, _| {
        let parents: Arc<dyn BitSetProducer> =
            Arc::new(QueryBitSetProducer::new(must(term("kind", "p"))));
        let phrase = |first: &str, prefix: &str| -> Clause {
            let mut b = PhraseWildcardBuilder::new("f", 1);
            b.add_term(first.as_bytes().to_vec());
            b.add_multi_term(&Clause::Prefix(PrefixQuery::new("f", prefix)))
                .unwrap();
            b.build().into()
        };
        for child in [phrase("a", "b"), first_rescored(term("kind", "c"))] {
            let of_parent =
                ParentChildrenBlockJoinQuery::new(Arc::clone(&parents), child.clone(), 2);
            assert_eq!(docs_of(searcher, &must(of_parent)), [0]);
            let of_parents =
                ParentsChildrenBlockJoinQuery::new(Arc::clone(&parents), all_parents(), child, 1)
                    .unwrap();
            assert_eq!(docs_of(searcher, &must(of_parents)), [0]);
        }
        let to_child = ToChildBlockJoinQuery::new(phrase("x", "y"), parents);
        assert_eq!(docs_of(searcher, &must(to_child)), [0, 1]);
    });
}

fn all_parents() -> Clause {
    term("kind", "p")
}

#[test]
fn a_function_query_selects_the_parents_of_a_block() {
    with_index("function-parents", write_family, |searcher, _| {
        let level = FunctionMatchQuery::new(
            values_source::from_long_field("level"),
            Arc::new(|level: f64| level >= 1.0),
        );
        let bits = QueryBitSetProducer::new(must(level))
            .bit_set(&searcher.segments()[0])
            .unwrap()
            .expect("a parent");
        assert_eq!((bits.cardinality(), bits.get(2)), (1, true));
        // A source over the whole reader has no answer in one segment.
        let whole = FunctionMatchQuery::new(
            lucene_search::function::index_reader_functions::num_docs(),
            Arc::new(|n: f64| n >= 1.0),
        );
        assert!(QueryBitSetProducer::new(must(whole))
            .bit_set(&searcher.segments()[0])
            .is_err());
    });
}

#[test]
fn a_global_ordinals_join_rewrites_its_target() {
    with_index(
        "ordinals-target",
        |w| {
            w.add_fields_document(&doc![SortedDocValuesField::new("f", b"x".to_vec())])
                .unwrap();
        },
        |searcher, _| {
            for mode in [ScoreMode::None, ScoreMode::Total] {
                let join = create_global_ordinals_join_query(
                    "f",
                    &all(),
                    &first_rescored(all()),
                    searcher,
                    mode,
                    None,
                    0,
                    i32::MAX,
                )
                .unwrap();
                assert_eq!(docs_of(searcher, &must(join)), [0], "{mode:?}");
            }
        },
    );
}

fn vector(values: &[f32]) -> KnnFloatVectorField {
    KnnFloatVectorField::new("v", values.to_vec(), VectorSimilarityFunction::Euclidean).unwrap()
}

/// `(document, score)` of a grouped search for the vector `[0]`.
fn grouped(
    searcher: &IndexSearcher<'_, '_>,
    k: usize,
    candidates: usize,
    per_group: usize,
    filter: Option<&Clause>,
) -> Vec<(i32, f32)> {
    let by = KnnGroupBy {
        field: "g".into(),
        kind: CollapseKind::Numeric,
        per_group,
    };
    let target = KnnTarget::Float(vec![0.0]);
    knn_top_hits_grouped(
        searcher.segments(),
        "v",
        &target,
        k,
        candidates,
        filter,
        &by,
        0,
    )
    .unwrap()
    .iter()
    .map(|h| (h.doc_id, h.score))
    .collect()
}

#[test]
fn a_group_beaten_and_back_keeps_its_first_members() {
    with_index(
        "group-returns",
        |w| {
            for (x, group) in [(2.0, 0), (1.0, 1), (0.0, 0)] {
                w.add_fields_document(&doc![
                    vector(&[x]),
                    SortedNumericDocValuesField::new("g", group),
                ])
                .unwrap();
            }
        },
        |searcher, _| {
            assert_eq!(grouped(searcher, 1, 1, 2, None), [(2, 1.0), (0, 0.2)]);
        },
    );
}

#[test]
fn a_document_of_several_groups_takes_no_place_in_the_missing_one() {
    with_index(
        "group-multi",
        |w| {
            for i in 0..32 {
                let mut d = doc![vector(&[match i {
                    0 => 1.0,
                    1 => 0.0,
                    2 => 2.0,
                    i => i as f32,
                }])];
                let groups: &[i64] = match i {
                    1 | 2 => &[],
                    3 => &[1, 2],
                    _ => &[7],
                };
                for &g in groups {
                    d.add(SortedNumericDocValuesField::new("g", g));
                }
                if i < 3 {
                    d.add(keyword("f", "in"));
                }
                w.add_fields_document(&d).unwrap();
            }
        },
        |searcher, _| {
            let filter = term("f", "in");
            let hits = grouped(searcher, 1, 3, 2, Some(&filter));
            assert_eq!(hits, [(1, 1.0), (2, 0.2)]);
        },
    );
}

/// The searcher's segments as inputs of a vector query, without graphs.
fn flat<'a>(reader: &'a DirectoryReader) -> Vec<KnnSegment<'a>> {
    reader
        .segment_readers()
        .iter()
        .scan(0, |doc_base, r| {
            let base = *doc_base;
            *doc_base += r.max_doc;
            Some((r, base))
        })
        .map(|(r, doc_base)| KnnSegment {
            vectors: VectorsInput {
                flat: r.flat_vectors_reader().unwrap().unwrap(),
                hnsw: None,
                field_infos: r.field_infos(),
                live_docs: None,
                filter: None,
                max_doc: r.max_doc,
            },
            doc_base,
        })
        .collect()
}

#[test]
fn a_grouped_search_returns_no_more_groups_than_asked() {
    with_index(
        "group-count",
        |w| {
            for x in [0.0, 1.0] {
                w.add_fields_document(&doc![vector(&[x])]).unwrap();
            }
        },
        |_, reader| {
            let mut query = KnnFloatVectorQuery::new("v", vec![0.0], 1).unwrap();
            query.ef_search = 2;
            let own_group = |doc: i32| doc;
            let groups = Some(SegmentGroups {
                group: &own_group,
                groups: 2,
                per_group: 1,
                fill: None,
            });
            let hits =
                search_grouped_float_knn_per_segment(&flat(reader), &[groups], &query).unwrap();
            assert_eq!(hits[0].iter().map(|h| h.doc_id).collect::<Vec<_>>(), [0]);
        },
    );
}

#[test]
fn a_group_keeps_its_members_of_a_segment_led_by_other_groups() {
    with_segments(
        "group-segments",
        2,
        |w| {
            w.set_merge_policy(None);
            for segment in [[(0.0, 0), (9.0, 3)], [(1.0, 1), (2.0, 0)]] {
                for (x, g) in segment {
                    let mut d = doc![vector(&[x])];
                    d.add(SortedNumericDocValuesField::new("g", g));
                    w.add_fields_document(&d).unwrap();
                }
                w.commit().unwrap();
            }
        },
        |searcher, _| {
            assert_eq!(grouped(searcher, 1, 1, 2, None), [(0, 1.0), (3, 0.2)]);
        },
    );
}

/// Counts the parent sets asked of it.
#[derive(Debug, Default)]
struct Asked(AtomicUsize);

impl BitSetProducer for Asked {
    fn bit_set(&self, leaf: &OpenSegment<'_>) -> lucene_search::Result<Option<Arc<FixedBitSet>>> {
        self.0.fetch_add(1, Ordering::Relaxed);
        let docs = leaf.max_doc.unwrap() as usize;
        let mut bits = FixedBitSet::new(docs);
        bits.set(docs - 1);
        Ok(Some(Arc::new(bits)))
    }

    fn key(&self) -> String {
        "asked".into()
    }
}

#[test]
fn a_child_vector_search_asks_no_parents_of_a_leaf_without_the_field() {
    let tmp = TempDir::new("knn-no-field");
    let dir = FsDirectory::open(&tmp);
    {
        let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", VERSION).unwrap();
        w.set_merge_policy(None);
        let other =
            KnnFloatVectorField::new("other", vec![1.0], VectorSimilarityFunction::Euclidean)
                .unwrap();
        for child in [doc![other], doc![vector(&[1.0])]] {
            w.add_fields_documents(&[child, doc![keyword("kind", "p")]])
                .unwrap();
            w.commit().unwrap();
        }
    }
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let knn = flat(&reader);
    assert_eq!(knn.len(), 2);
    let parents = Arc::new(Asked::default());
    let query = KnnFloatVectorQuery::new("v", vec![0.0], 1).unwrap();
    let hits = DiversifyingChildrenFloatKnnVectorQuery::new(query, parents.clone())
        .search(&segments, &knn)
        .unwrap();
    assert_eq!(hits.iter().map(|h| h.doc_id).collect::<Vec<_>>(), [2]);
    assert_eq!(parents.0.load(Ordering::Relaxed), 1);
}

/// One document whose `f` holds each term at the positions given, every
/// occurrence with the payload `payload`.
fn with_positions(
    name: &str,
    terms: &[(&str, &[i32])],
    payload: &[u8],
    search: impl FnOnce(&IndexSearcher<'_, '_>),
) {
    with_index(
        name,
        |w| {
            w.enable_explicit_documents().unwrap();
            w.register_field(
                FieldInfo::new("f", 0)
                    .with_index_options(IndexOptions::DocsAndFreqsAndPositions)
                    .with_omit_norms(true),
            )
            .unwrap();
            let mut inverted = InvertedTerms::default();
            for (term, at) in terms {
                let payloads: Vec<Vec<u8>> = if payload.is_empty() {
                    Vec::new()
                } else {
                    vec![payload.to_vec(); at.len()]
                };
                inverted.push(term.as_bytes(), at.len() as i32, at, &[], &payloads);
            }
            let mut d = ExplicitDocument::default();
            d.fields.inverted.push(InvertedField {
                field_number: 0,
                terms: inverted,
                norm: None,
            });
            w.add_explicit_documents(vec![d]).unwrap();
        },
        |searcher, _| search(searcher),
    );
}

fn best(searcher: &IndexSearcher<'_, '_>, query: impl Into<Clause>) -> f32 {
    let top = searcher.search(&must(query), 1).unwrap();
    assert_eq!(top.score_docs.len(), 1);
    top.score_docs[0].score
}

/// Two spans that start and end together: `NearSpansUnordered` advances the
/// one at its heap's top, which changes how often the pair occurs. The clause
/// and the span tree score it alike.
#[test]
fn an_unordered_pair_on_a_tie_scores_as_the_span_tree() {
    with_positions(
        "span-pair-tie",
        &[("a", &[2, 3]), ("b", &[1, 2])],
        &[],
        |searcher| {
            let compact = SpanQuery::SpanNear {
                clauses: ["a", "b"]
                    .map(|t| SpanQuery::SpanTerm {
                        field: "f".into(),
                        term: t.into(),
                    })
                    .to_vec(),
                slop: 0,
                in_order: false,
            };
            let tree = SpanNode::near(
                vec![SpanNode::term("f", "a"), SpanNode::term("f", "b")],
                0,
                false,
            )
            .unwrap();
            assert_eq!(
                best(searcher, compact).to_bits(),
                best(searcher, tree).to_bits()
            );
        },
    );
}

/// The inner payload query's weight has no similarity, so the outer one
/// scores no payload: `AveragePayloadFunction` of none is 1.
#[test]
fn a_payload_score_over_another_sees_no_payloads() {
    // `PayloadDecoder.FLOAT_DECODER`: the payload's first byte.
    with_positions("payload-nested", &[("a", &[0])], &[4], |searcher| {
        let scored = |inner| {
            SpanNode::PayloadScore(Box::new(PayloadScoreQuery::new(
                inner,
                PayloadFunction::Average,
                PayloadDecoder::Float,
                false,
            )))
        };
        let once = scored(SpanNode::term("f", "a"));
        assert_eq!(best(searcher, once.clone()), 4.0);
        assert_eq!(best(searcher, scored(once)), 1.0);
    });
}

fn codec(reader: &DirectoryReader) -> Arc<dyn CodecReader> {
    Arc::new(reader.segment_readers()[0].clone())
}

/// `Sorter.sort` compares the keys of each document's parent: blocks move
/// whole.
#[test]
fn a_sorted_view_keeps_blocks_together() {
    with_index(
        "sorted-view-blocks",
        |w| {
            w.set_parent_field(Some("_parent")).unwrap();
            for rank in [2, 1] {
                w.add_fields_documents(&[
                    doc![keyword("kind", "c")],
                    doc![
                        keyword("kind", "p"),
                        NumericDocValuesField::new("rank", rank)
                    ],
                ])
                .unwrap();
            }
        },
        |_, reader| {
            let map = sort_doc_map(
                &*codec(reader),
                &[IndexSortField::long("rank", false, None)],
            )
            .unwrap()
            .expect("the blocks change places");
            let order: Vec<i32> = (0..4).map(|doc| map.new_to_old(doc)).collect();
            assert_eq!(order, [2, 3, 0, 1]);
        },
    );
}

/// The sorts' `DocValues.getSortedNumeric` and `getSortedSet` read a
/// single-valued column too; a field without the doc values is an error, not
/// a column of missing values.
#[test]
fn a_view_sorts_by_single_valued_columns_and_refuses_a_field_without_one() {
    with_index(
        "sorted-view-columns",
        |w| {
            for (n, s) in [(2, "b"), (1, "a")] {
                w.add_fields_document(&doc![
                    NumericDocValuesField::new("n", n),
                    SortedDocValuesField::new("s", s.as_bytes().to_vec()),
                    keyword("indexed", s),
                    vector(&[n as f32]),
                ])
                .unwrap();
            }
        },
        |_, reader| {
            let by_number = IndexSortField {
                field: "n".into(),
                reverse: false,
                kind: IndexSortKind::SortedNumeric {
                    key: NumericSortKey::Long(None),
                    selector: SortedNumericSelector::Min,
                },
            };
            let by_word = IndexSortField {
                field: "s".into(),
                reverse: false,
                kind: IndexSortKind::SortedSet {
                    selector: SortedSetSelector::Min,
                    missing: StringMissingValue::None,
                },
            };
            for sort in [by_number, by_word] {
                let map = sort_doc_map(&*codec(reader), std::slice::from_ref(&sort)).unwrap();
                let map = map.unwrap_or_else(|| panic!("{sort:?} left the order alone"));
                assert_eq!((map.new_to_old(0), map.new_to_old(1)), (1, 0), "{sort:?}");
            }
            let indexed = IndexSortField::long("indexed", false, None);
            let err = sort_doc_map(&*codec(reader), &[indexed]).unwrap_err();
            assert!(
                matches!(err, lucene_search::Error::IllegalState(_)),
                "{err:?}"
            );
        },
    );
}

/// A view that changes no order searches its reader's graph, which finds a
/// vector within a budget that a scan would spend before reaching it.
#[test]
fn a_view_that_moves_nothing_searches_its_readers_graph() {
    with_index(
        "sorted-view-graph",
        |w| {
            for i in 0..2000 {
                w.add_fields_document(&doc![vector(&[i as f32])]).unwrap();
            }
        },
        |_, reader| {
            let none = IndexSortField::long("nope", false, None);
            let view = SortingCodecReader::wrap_sorted(codec(reader), vec![none]).unwrap();
            assert!(view.doc_map().is_none());
            let target = || KnnTarget::Float(vec![1999.0]);
            let (hits, early) = view
                .search_nearest_vectors_with_limit("v", target(), 1, None, 1000)
                .unwrap();
            assert!(!early);
            assert_eq!(hits.iter().map(|h| h.doc_id).collect::<Vec<_>>(), [1999]);
        },
    );
}

/// The sorted collector run on its own as any manager is, and what it refuses.
#[test]
fn a_top_field_manager_searches_alone_and_checks_its_sort() {
    use lucene_search::leaf_collector::{
        search_manager, SegmentCollector, SegmentCollectorManager,
    };
    use lucene_search::top_field::{FieldDoc, TopFieldCollectorManager};
    with_segments(
        "top-field-manager",
        3,
        |w| {
            for n in [2, 3, 1] {
                w.add_fields_document(&doc![NumericDocValuesField::new("n", n)])
                    .unwrap();
                w.commit().unwrap();
            }
        },
        |searcher, reader| {
            let sort = [SortField::numeric("n", SortType::Long, true)];
            let manager = |sort: &[SortField], after: Option<&FieldDoc>| {
                TopFieldCollectorManager::new(searcher, sort, 2, after).map(|_| ())
            };
            let q = must(all());
            let top = TopFieldCollectorManager::new(searcher, &sort, 2, None).unwrap();
            let got = search_manager(searcher, &q, &top).unwrap();
            let want = searcher
                .search_sorted(reader.segment_readers(), &q, 2, &sort, None)
                .unwrap();
            assert_eq!(got.hits, want.hits);
            assert_eq!(got.total.value, 3);
            assert!(manager(&[], None).is_err());
            let two = [sort[0].clone(), SortField::doc()];
            assert!(manager(&two, want.hits.last()).is_err());
            let term = [SortField::string("k", false)];
            assert!(manager(&term, want.hits.last()).is_err());
            // Outside a segment there is nothing to collect from.
            let mut idle = top.new_collector().unwrap();
            assert!(idle.collect(0, 0.0).is_err());
            idle.finish().unwrap();
        },
    );
}
