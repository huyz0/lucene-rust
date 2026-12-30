#![cfg(test)]
use super::*;

fn leaf() -> FieldExistsLeaf {
    FieldExistsLeaf {
        source: Some(FieldExistsSource::DocValues),
        max_doc: 10,
        num_docs: 10,
        has_doc_values_skip_index: false,
        has_points: false,
        is_indexed: false,
        terms_doc_count: None,
        vector_size: None,
        points_doc_count: None,
        skipper_doc_count: None,
    }
}

/// A doc-values field that also declares a skip index -- the arm Java takes
/// first.
fn skipped(doc_count: i32) -> FieldExistsLeaf {
    FieldExistsLeaf {
        has_doc_values_skip_index: true,
        skipper_doc_count: Some(doc_count),
        ..leaf()
    }
}

#[test]
fn match_all_docs_counts_live_documents_only() {
    assert_eq!(count_match_all_docs(7, None), 7);
    let mut bits = FixedBitSet::new(7);
    for i in [0usize, 2, 5] {
        bits.set(i);
    }
    assert_eq!(count_match_all_docs(7, Some(&bits)), 3);
    // A negative `max_doc` is not a value a segment can carry, but it is a
    // value a caller can pass; clamp rather than produce a negative count.
    assert_eq!(count_match_all_docs(-1, None), 0);
}

#[test]
fn a_field_absent_from_the_leaf_counts_zero_and_blocks_the_rewrite() {
    let absent = FieldExistsLeaf {
        source: None,
        ..leaf()
    };
    assert_eq!(count_field_exists_leaf(&absent), Some(0));
    assert!(!field_exists_rewrites_to_match_all_docs(
        &[absent],
        Some(10),
        10
    ));
}

#[test]
fn the_norms_branch_shortcuts_only_when_the_field_is_complete() {
    let complete = FieldExistsLeaf {
        source: Some(FieldExistsSource::Norms),
        terms_doc_count: Some(10),
        num_docs: 8,
        ..leaf()
    };
    // Every document has the field; two are deleted, so the answer is
    // `numDocs()`, not `maxDoc()`.
    assert_eq!(count_field_exists_leaf(&complete), Some(8));
    let partial = FieldExistsLeaf {
        terms_doc_count: Some(6),
        ..complete
    };
    // Java's norms branch has no count of its own for a partial field.
    assert_eq!(count_field_exists_leaf(&partial), None);
}

#[test]
fn a_complete_doc_values_field_answers_num_docs_and_a_partial_one_answers_the_count() {
    let complete = FieldExistsLeaf {
        num_docs: 9,
        ..skipped(10)
    };
    assert_eq!(count_field_exists_leaf(&complete), Some(9));

    assert_eq!(count_field_exists_leaf(&skipped(4)), Some(4));

    // Partial *and* deleted: the two sets have to be intersected, which
    // only a scan can do.
    let partial_with_deletions = FieldExistsLeaf {
        num_docs: 9,
        ..skipped(4)
    };
    assert_eq!(count_field_exists_leaf(&partial_with_deletions), None);

    // Zero short-circuits before either of those.
    let empty = FieldExistsLeaf {
        num_docs: 9,
        ..skipped(0)
    };
    assert_eq!(count_field_exists_leaf(&empty), Some(0));
}

#[test]
fn the_doc_values_arm_is_selected_by_field_info_flags_not_by_what_resolves() {
    // Every proxy present at a different value, so which one Java's ladder
    // takes is visible in the answer.
    let all = FieldExistsLeaf {
        skipper_doc_count: Some(2),
        points_doc_count: Some(3),
        terms_doc_count: Some(4),
        ..leaf()
    };
    assert_eq!(
        count_field_exists_leaf(&FieldExistsLeaf {
            has_doc_values_skip_index: true,
            ..all
        }),
        Some(2)
    );
    assert_eq!(
        count_field_exists_leaf(&FieldExistsLeaf {
            has_points: true,
            ..all
        }),
        Some(3)
    );
    assert_eq!(
        count_field_exists_leaf(&FieldExistsLeaf {
            is_indexed: true,
            ..all
        }),
        Some(4)
    );
    // Points wins over terms when both flags are set, as Java's `else if`
    // chain does.
    assert_eq!(
        count_field_exists_leaf(&FieldExistsLeaf {
            has_points: true,
            is_indexed: true,
            ..all
        }),
        Some(3)
    );
    // A declared skip index whose skipper could not be read counts **0**,
    // Java's `skipper == null ? 0 : docCount()`. It does *not* fall through
    // to the points or terms proxies, which is exactly what a presence-based
    // `.or` chain would have done -- and would have answered 3 here.
    assert_eq!(
        count_field_exists_leaf(&FieldExistsLeaf {
            has_doc_values_skip_index: true,
            skipper_doc_count: None,
            ..all
        }),
        Some(0)
    );
    // No flag set at all is Java's `count == -1` falling through to
    // `super.count`.
    assert_eq!(count_field_exists_leaf(&all), None);
}

#[test]
fn the_points_and_terms_proxies_are_refused_when_the_leaf_has_deletions() {
    // Java gates both on `reader.hasDeletions() == false`: a *doc* count
    // says nothing about which of those documents are live, so with
    // deletions there is nothing to shortcut from. The skipper arm is not
    // gated, because the reconciliation below it already is.
    let deleted = FieldExistsLeaf {
        num_docs: 9,
        points_doc_count: Some(4),
        terms_doc_count: Some(4),
        has_points: true,
        is_indexed: true,
        ..leaf()
    };
    assert_eq!(count_field_exists_leaf(&deleted), None);
    // The same leaf without deletions answers from the proxy.
    assert_eq!(
        count_field_exists_leaf(&FieldExistsLeaf {
            num_docs: 10,
            ..deleted
        }),
        Some(4)
    );
    // And a *complete* field still shortcuts to `numDocs()` with deletions,
    // because that path goes through the skipper arm.
    assert_eq!(
        count_field_exists_leaf(&FieldExistsLeaf {
            num_docs: 9,
            ..skipped(10)
        }),
        Some(9)
    );
}

#[test]
fn the_rewrite_needs_every_leaf_and_reads_the_top_level_reader_for_norms() {
    let dv_complete = FieldExistsLeaf {
        skipper_doc_count: Some(10),
        ..leaf()
    };
    let dv_partial = FieldExistsLeaf {
        skipper_doc_count: Some(3),
        ..leaf()
    };
    assert!(field_exists_rewrites_to_match_all_docs(
        &[dv_complete, dv_complete],
        None,
        20
    ));
    assert!(!field_exists_rewrites_to_match_all_docs(
        &[dv_complete, dv_partial],
        None,
        20
    ));
    // Java's own asymmetry: for a norms-sourced field the per-leaf counts
    // are never read -- both leaves below say 10 of 10, and the decision
    // still comes from the reader-wide pair.
    let norms = FieldExistsLeaf {
        source: Some(FieldExistsSource::Norms),
        terms_doc_count: Some(10),
        ..leaf()
    };
    assert!(field_exists_rewrites_to_match_all_docs(
        &[norms, norms],
        Some(20),
        20
    ));
    assert!(!field_exists_rewrites_to_match_all_docs(
        &[norms, norms],
        Some(19),
        20
    ));
    // A reader with no leaves has no documents, so the two queries agree.
    assert!(field_exists_rewrites_to_match_all_docs(&[], None, 0));
}

/// A term as OpenSearch can wrap it: a boosted constant score.
fn wrapped(term: &crate::query::Clause) -> crate::query::Clause {
    use crate::query::{BoostQuery, ConstantScoreQuery};
    BoostQuery::new(ConstantScoreQuery::new(term.clone(), 1.0), 2.0).into()
}

/// The fixture's `n` range as OpenSearch sends a long field with doc values.
fn with_doc_values(min: i64, max: i64) -> crate::query::Clause {
    use crate::extended_query::{ExtendedQuery, IndexOrDocValuesQuery, NumericDocValuesRangeQuery};
    use crate::query::{Clause, PointsRangeQuery};
    let dv = Clause::Extended(Box::new(ExtendedQuery::NumericDocValuesRange(
        NumericDocValuesRangeQuery::new("n", min, max),
    )));
    Clause::Extended(Box::new(ExtendedQuery::IndexOrDocValues(
        IndexOrDocValuesQuery::new(
            Clause::PointsRange(PointsRangeQuery::new("n", min, max)),
            dv,
        ),
    )))
}

#[test]
fn pair_counts_match_normal_scorers_on_java_postings() {
    use crate::directory_reader::DirectoryReader;
    use crate::query::{BooleanQuery, Clause, PointsRangeQuery};
    let dir = lucene_store::FsDirectory::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/mixed_boolean_scoring_index"
    ));
    let reader = DirectoryReader::open(&dir).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let a = Clause::Term(TermQuery::new("body", "w0"));
    let b = Clause::Term(TermQuery::new("body", "w1"));
    let missing = Clause::Term(TermQuery::new("body", "absent"));
    let range = Clause::PointsRange(PointsRangeQuery::new("n", 1001, 22000));
    let rare = Clause::Term(TermQuery::new("body", "w59"));
    let queries = [
        BooleanQuery {
            should: vec![a.clone(), b.clone()],
            minimum_should_match: 2,
            ..Default::default()
        },
        BooleanQuery {
            should: vec![range.clone(), a.clone(), b.clone()],
            minimum_should_match: 2,
            ..Default::default()
        },
        BooleanQuery {
            must: vec![wrapped(&a), b.clone()],
            filter: vec![range.clone()],
            ..Default::default()
        },
        BooleanQuery {
            filter: vec![a.clone(), b.clone(), wrapped(&a)],
            ..Default::default()
        },
        BooleanQuery {
            should: vec![wrapped(&a), range.clone()],
            ..Default::default()
        },
        BooleanQuery {
            should: vec![wrapped(&a), b.clone(), range.clone(), wrapped(&range)],
            minimum_should_match: 1,
            ..Default::default()
        },
        BooleanQuery {
            should: vec![a.clone(), b.clone(), wrapped(&a)],
            ..Default::default()
        },
        BooleanQuery {
            filter: vec![
                range.clone(),
                Clause::PointsRange(PointsRangeQuery::new("n", 5000, i64::MAX)),
            ],
            ..Default::default()
        },
        BooleanQuery {
            should: vec![rare.clone(), rare.clone()],
            ..Default::default()
        },
        BooleanQuery {
            must: vec![rare.clone(), rare.clone()],
            ..Default::default()
        },
        BooleanQuery {
            must: vec![rare.clone(), b.clone()],
            ..Default::default()
        },
        BooleanQuery {
            should: vec![a.clone(), rare.clone()],
            ..Default::default()
        },
        BooleanQuery {
            must: vec![rare.clone()],
            must_not: vec![rare.clone()],
            ..Default::default()
        },
        BooleanQuery {
            filter: vec![rare, range.clone()],
            ..Default::default()
        },
        BooleanQuery {
            must: vec![a.clone(), b.clone()],
            ..Default::default()
        },
        BooleanQuery {
            should: vec![a.clone(), b.clone()],
            minimum_should_match: 1,
            ..Default::default()
        },
        BooleanQuery {
            filter: vec![a.clone()],
            must_not: vec![b.clone()],
            ..Default::default()
        },
        BooleanQuery {
            filter: vec![range.clone(), a.clone()],
            ..Default::default()
        },
        BooleanQuery {
            must: vec![a.clone()],
            filter: vec![range.clone()],
            ..Default::default()
        },
        // What the plugin sends: wrapped terms and a long range with doc values.
        BooleanQuery {
            filter: vec![wrapped(&a), wrapped(&b)],
            ..Default::default()
        },
    ];
    for mut seg in opened.as_open_segments() {
        seg.cache = None;
        let size = usize::try_from(seg.max_doc.unwrap()).unwrap();
        let mut all = FixedBitSet::new(size);
        all.set_range(0, size);
        let mut partial = FixedBitSet::new(size);
        for id in (0..size).step_by(3) {
            partial.set(id);
        }
        let empty = FixedBitSet::new(size);
        let lone = BooleanQuery {
            filter: vec![range.clone()],
            ..Default::default()
        };
        for mask in [None, Some(&all), Some(&partial), Some(&empty)] {
            seg.live_docs = mask;
            for query in queries.iter().chain([&lone]) {
                // A required wrapper is transparent to lone_leaf. A single
                // SHOULD with minimum one forces the ordinary scorer instead.
                let nested = BooleanQuery {
                    should: vec![Clause::Boolean(Box::new(query.clone()))],
                    minimum_should_match: 1,
                    ..Default::default()
                };
                assert_eq!(
                    crate::count_boolean_query_shortcut(&seg, &nested).unwrap(),
                    None
                );
                assert_eq!(count_boolean(&seg, &nested).unwrap(), None);
                let expected = crate::count_boolean_query_segment(&seg, &nested).unwrap();
                let actual = if std::ptr::eq(query, &lone) {
                    crate::count_boolean_query_shortcut(&seg, query).unwrap()
                } else {
                    count_boolean(&seg, query).unwrap()
                };
                assert_eq!(actual, Some(expected));
            }
        }
        // The fixture's `n` has no doc values, so only the index side is
        // comparable: the wrapper must count exactly as the bare range.
        for mask in [None, Some(&partial)] {
            seg.live_docs = mask;
            let pair = |r: Clause| BooleanQuery {
                filter: vec![wrapped(&a), r],
                ..Default::default()
            };
            let both = |c| BooleanQuery {
                must: vec![wrapped(&range)],
                filter: vec![c],
                ..Default::default()
            };
            assert_eq!(
                count_boolean(&seg, &both(with_doc_values(1001, 22000))).unwrap(),
                crate::count_boolean_query_shortcut(&seg, &lone).unwrap()
            );
            let bare = count_boolean(&seg, &pair(range.clone())).unwrap();
            assert!(bare.is_some());
            assert_eq!(
                count_boolean(&seg, &pair(with_doc_values(1001, 22000))).unwrap(),
                bare
            );
        }
        seg.live_docs = None;
        for query in [
            BooleanQuery {
                should: vec![a.clone(), b.clone()],
                minimum_should_match: 3,
                ..Default::default()
            },
            BooleanQuery {
                filter: vec![range.clone(), a.clone(), missing.clone()],
                ..Default::default()
            },
            BooleanQuery {
                must: vec![range.clone(), a.clone()],
                should: vec![b.clone()],
                ..Default::default()
            },
            BooleanQuery {
                must: vec![a.clone(), missing.clone()],
                ..Default::default()
            },
        ] {
            assert_eq!(count_boolean(&seg, &query).unwrap(), None);
        }
    }
}

/// A lone long range under deletions, counted by the points tree, against the
/// ordinary scorer: doc-ordered values (inside leaves of consecutive ids),
/// every third document (bit-set leaves), random values, and narrow, wide and
/// whole-field bounds that take the visiting, dense and inverse paths.
#[test]
fn masked_range_counts_match_the_scorer_on_every_leaf_shape() {
    use crate::directory_reader::DirectoryReader;
    use crate::query::{BooleanQuery, Clause, PointsRangeQuery};
    use lucene_index::document::{Document, LongPoint};
    use lucene_index::index_writer::IndexWriter;
    use lucene_index::segment_info::LuceneVersion;
    let path = lucene_util::test_support::TempDir::new("masked-range");
    let dir = lucene_store::FsDirectory::open(&path);
    let version = LuceneVersion {
        major: 10,
        minor: 0,
        bugfix: 0,
    };
    let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", version).unwrap();
    let docs = 20_000i64;
    let mut state = 0x2545_f491_4f6c_dd1du64;
    for i in 0..docs {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let mut d = Document::new();
        d.add(LongPoint::new("t", &[i]).unwrap());
        d.add(LongPoint::new("r", &[(state % 100_000) as i64]).unwrap());
        if i % 3 == 0 {
            d.add(LongPoint::new("e", &[i]).unwrap());
        }
        d.add(LongPoint::new("multi", &[i]).unwrap());
        d.add(LongPoint::new("multi", &[docs - 1 - i]).unwrap());
        writer.add_fields_document(&d).unwrap();
    }
    writer.commit().unwrap();
    let reader = DirectoryReader::open(&dir).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    for mut seg in opened.as_open_segments() {
        seg.cache = None;
        let size = usize::try_from(seg.max_doc.unwrap()).unwrap();
        let mut sparse = FixedBitSet::new(size);
        sparse.set_range(0, size);
        for id in (0..size).step_by(37) {
            sparse.clear(id);
        }
        let mut half = FixedBitSet::new(size);
        for id in (0..size).step_by(2) {
            half.set(id);
        }
        let range = |field, lo, hi| Clause::PointsRange(PointsRangeQuery::new(field, lo, hi));
        let pair = |a, b| BooleanQuery {
            filter: vec![a, b],
            ..Default::default()
        };
        for mask in [None, Some(&half), Some(&sparse)] {
            seg.live_docs = mask;
            // The same document may have a different value satisfying
            // each clause. Repeated clauses never count a document twice.
            let clauses = [
                range("t", 0, 12999),
                range("multi", 12000, 19999),
                range("e", 3000, 18000),
                range("multi", 0, 7000),
                range("t", 0, 12999),
            ];
            for width in 2..=clauses.len() {
                for k in 2..=width {
                    let query = BooleanQuery {
                        should: clauses[..width].to_vec(),
                        minimum_should_match: k,
                        ..Default::default()
                    };
                    let nested = BooleanQuery {
                        should: vec![Clause::Boolean(Box::new(query.clone()))],
                        minimum_should_match: 1,
                        ..Default::default()
                    };
                    let expected = crate::count_boolean_query_segment(&seg, &nested).unwrap();
                    assert_eq!(count_boolean(&seg, &query).unwrap(), Some(expected));
                }
                for union in [false, true] {
                    let mut query = BooleanQuery::default();
                    if union {
                        query.should = clauses[..width].to_vec();
                    } else {
                        query.filter = clauses[..width].to_vec();
                    }
                    let nested = BooleanQuery {
                        should: vec![Clause::Boolean(Box::new(query.clone()))],
                        minimum_should_match: 1,
                        ..Default::default()
                    };
                    let expected = crate::count_boolean_query_segment(&seg, &nested).unwrap();
                    assert_eq!(count_boolean(&seg, &query).unwrap(), Some(expected));
                }
            }
            for (a, b) in [
                (range("t", 100, 17500), range("r", 2000, 90000)),
                (range("t", 0, 5000), range("e", 1000, 10000)),
                (range("multi", 0, 12000), range("multi", 15000, 20000)),
                (range("t", 0, 8000), range("t", 10000, i64::MAX)),
            ] {
                let query = pair(a, b);
                let nested = BooleanQuery {
                    should: vec![Clause::Boolean(Box::new(query.clone()))],
                    minimum_should_match: 1,
                    ..Default::default()
                };
                let expected = crate::count_boolean_query_segment(&seg, &nested).unwrap();
                assert_eq!(count_boolean(&seg, &query).unwrap(), Some(expected));
            }
        }
        seg.live_docs = None;
        let all = range("t", i64::MIN, i64::MAX);
        for other in [
            range("absent", 0, 100),
            range("r", 10, 0),
            range("t", -30, -1),
        ] {
            for query in [pair(all.clone(), other.clone()), pair(other, all.clone())] {
                assert_eq!(count_boolean(&seg, &query).unwrap(), None);
            }
        }
        // Two ranges are bit sets whatever their density, so a segment
        // past a million documents still counts them by windows.
        let broad = pair(all.clone(), all);
        seg.max_doc = Some((1 << 20) + 1);
        assert_eq!(count_boolean(&seg, &broad).unwrap(), Some(docs as u64));
        seg.max_doc = Some(size as i32);
        for mask in [&sparse, &half] {
            seg.live_docs = Some(mask);
            for (field, min, max) in [
                ("t", 100, 900),
                ("t", 0, 2000),
                ("t", 512, 1535),
                ("t", 1000, 19_000),
                ("t", i64::MIN, i64::MAX),
                ("t", 7, 7),
                ("e", 0, 6000),
                ("e", 30, 18_000),
                ("r", 0, 4000),
                ("r", 10_000, 90_000),
            ] {
                let lone = BooleanQuery {
                    filter: vec![Clause::PointsRange(PointsRangeQuery::new(field, min, max))],
                    ..Default::default()
                };
                let nested = BooleanQuery {
                    should: vec![Clause::Boolean(Box::new(lone.clone()))],
                    minimum_should_match: 1,
                    ..Default::default()
                };
                let expected = crate::count_boolean_query_segment(&seg, &nested).unwrap();
                assert_eq!(
                    crate::count_boolean_query_shortcut(&seg, &lone).unwrap(),
                    Some(expected),
                    "{field} {min}..={max}"
                );
            }
        }
    }
}

#[test]
fn sparse_term_range_count_deduplicates_points_and_applies_live_docs() {
    use crate::directory_reader::DirectoryReader;
    use crate::query::{BooleanQuery, Clause, PointsRangeQuery};
    use lucene_index::document::{Document, LongPoint, Store, StringField};
    use lucene_index::index_writer::IndexWriter;
    use lucene_index::merge_policy::upgrade::LATEST;

    let dir = lucene_store::ByteBuffersDirectory::new();
    let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
    for id in 0..1024 {
        let mut doc = Document::new();
        let group = if matches!(id, 7 | 64 | 900 | 901) {
            "rare"
        } else {
            "common"
        };
        doc.add(StringField::new("group", group, Store::No));
        doc.add(LongPoint::new("price", &[id]).unwrap());
        if id == 64 {
            doc.add(LongPoint::new("price", &[65]).unwrap());
        }
        writer.add_fields_document(&doc).unwrap();
    }
    writer.commit().unwrap();
    writer.close().unwrap();
    let reader = DirectoryReader::open(&dir).unwrap();
    let mut opened = reader.open_segments().unwrap();
    let term = Clause::Term(TermQuery::new("group", "rare"));
    let pair = |field: &str, min, max| BooleanQuery {
        filter: vec![
            Clause::PointsRange(PointsRangeQuery::new(field, min, max)),
            term.clone(),
        ],
        ..Default::default()
    };
    let query = pair("price", 64, 900);
    assert_eq!(
        count_boolean(&opened.as_open_segments()[0], &query).unwrap(),
        None
    );
    opened.open_points().unwrap();
    let mut live = FixedBitSet::new(1024);
    live.set_range(0, 1024);
    live.clear(900);
    let mut seg = opened.as_open_segments().remove(0);
    assert_eq!(count_boolean(&seg, &query).unwrap(), Some(2));
    assert_eq!(
        count_boolean(&seg, &pair("price", 65, 65)).unwrap(),
        Some(1)
    );
    assert_eq!(count_boolean(&seg, &pair("absent", 0, 10)).unwrap(), None);
    assert_eq!(count_boolean(&seg, &pair("price", 10, 0)).unwrap(), None);
    seg.live_docs = Some(&live);
    assert_eq!(count_boolean(&seg, &query).unwrap(), Some(1));
    let short = FixedBitSet::new(64);
    seg.live_docs = Some(&short);
    assert_eq!(count_boolean(&seg, &query).unwrap(), None);
}

/// Exercise carry boundaries, duplicate votes, padding and a spilled plane
/// vector independently of the scorer and any query rewriting.
#[test]
fn bit_sliced_votes_match_scalar_counts() {
    const LEN: usize = 137;
    for n in [3, 4, 7, 8, 9, 15, 16, 17, 31, 32, 65, 129] {
        for k in 1..=n {
            let mut counts = super::WindowCounts::new(n);
            for vote in 1..=n {
                let mut bits = [0u64; super::WINDOW_WORDS];
                for doc in 0..LEN {
                    if (doc * 53) % LEN >= vote {
                        bits[doc >> 6] |= 1 << (doc & 63);
                    }
                }
                counts.add(&bits[..LEN.div_ceil(64)]);
            }
            let mut result = [0u64; super::WINDOW_WORDS];
            counts.at_least(k, &mut result);
            for doc in 0..LEN {
                assert_eq!(
                    result[doc >> 6] >> (doc & 63) & 1 == 1,
                    (doc * 53) % LEN >= k,
                    "n={n} k={k} doc={doc}"
                );
            }
        }
    }
}

#[test]
fn range_exclusions_and_sparse_probes_match_scalar_membership() {
    use crate::directory_reader::DirectoryReader;
    use crate::query::{BooleanQuery, Clause, PointsRangeQuery};
    use lucene_index::document::{Document, LongPoint, SortedNumericDocValuesField};
    use lucene_index::index_writer::IndexWriter;
    use lucene_index::merge_policy::upgrade::LATEST;
    let dir = lucene_store::ByteBuffersDirectory::new();
    let n = 65537;
    let y = |i: i64| (i * 7919) % n;
    {
        let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
        for i in 0..n {
            let mut doc = Document::new();
            doc.add(LongPoint::new("x", &[i]).unwrap());
            doc.add(LongPoint::new("n", &[y(i)]).unwrap());
            doc.add(SortedNumericDocValuesField::new("n", y(i)));
            writer.add_fields_document(&doc).unwrap();
        }
        writer.commit().unwrap();
    }
    let reader = DirectoryReader::open(&dir).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let segments = opened.as_open_segments();
    assert_eq!(segments.len(), 1);
    let mut live = FixedBitSet::new(n as usize);
    live.set_range(0, n as usize);
    for i in (0..n as usize).step_by(7) {
        live.clear(i);
    }
    let x = |lo, hi| Clause::PointsRange(PointsRangeQuery::new("x", lo, hi));
    let other = wrapped(&with_doc_values(15000, 46000));
    let mut seg = segments.into_iter().next().unwrap();
    for mask in [None, Some(&live)] {
        seg.live_docs = mask;
        for (lo, hi) in [(171, 266), (300, 303), (12000, 60000)] {
            for mode in 0..4 {
                let mut query = BooleanQuery::default();
                match mode {
                    0 => query.filter = vec![x(lo, hi), other.clone()],
                    1 => query.filter = vec![other.clone(), x(lo, hi)],
                    2 => {
                        query.must = vec![x(lo, hi)];
                        query.must_not = vec![other.clone()];
                    }
                    _ if lo == 12000 => {
                        query.filter = vec![x(lo, hi)];
                        query.must_not = vec![other.clone(), x(35000, 41000)];
                    }
                    _ => continue,
                }
                let expected = (lo..=hi)
                    .filter(|&i| {
                        let hit = (15000..=46000).contains(&y(i));
                        mask.is_none_or(|bits| bits.get(i as usize))
                            && (hit == (mode < 2))
                            && (mode != 3 || !(35000..=41000).contains(&i))
                    })
                    .count();
                assert_eq!(
                    count_boolean(&seg, &query).unwrap(),
                    Some(expected as u64),
                    "mode {mode}, {lo}"
                );
            }
        }
        let neg = BooleanQuery {
            must_not: vec![other.clone()],
            ..Default::default()
        };
        assert_eq!(count_boolean(&seg, &neg).unwrap(), None);
        let no_dv = BooleanQuery {
            filter: vec![x(20, 99), x(15, 20000)],
            ..Default::default()
        };
        assert_eq!(count_boolean(&seg, &no_dv).unwrap(), None);
    }
}

/// 40,000 documents: `x` = i, `y` a permutation of i, `k` "a" on even
/// documents, `w` one of 20 keywords `t00`..`t19`. Every operand below is
/// dense enough to be counted by bit sets on a segment of a million and more.
fn large_count_fixture() -> lucene_store::ByteBuffersDirectory {
    use lucene_index::document::{Document, LongPoint, Store, StringField};
    use lucene_index::index_writer::IndexWriter;
    use lucene_index::merge_policy::upgrade::LATEST;
    let dir = lucene_store::ByteBuffersDirectory::new();
    let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
    for i in 0..LARGE_DOCS {
        let mut doc = Document::new();
        doc.add(LongPoint::new("x", &[i]).unwrap());
        doc.add(LongPoint::new("y", &[large_y(i)]).unwrap());
        doc.add(StringField::new(
            "k",
            if i % 2 == 0 { "a" } else { "b" },
            Store::No,
        ));
        doc.add(StringField::new("w", format!("t{:02}", i % 20), Store::No));
        doc.add(StringField::new("r", format!("{}", i % 500), Store::No));
        writer.add_fields_document(&doc).unwrap();
    }
    writer.force_merge(1).unwrap();
    writer.commit().unwrap();
    dir
}

const LARGE_DOCS: i64 = 40_000;

fn large_y(i: i64) -> i64 {
    (i * 7919) % LARGE_DOCS
}

#[test]
fn single_set_counts_are_bounded_by_bytes_not_by_segment_size() {
    // A 16 MiB set covers 134M documents.
    assert!(bitmaps_fit((1 << 20) + 1, 1));
    assert!(bitmaps_fit(128 << 20, 1));
    assert!(!bitmaps_fit((128 << 20) + 8, 1));
    assert!(!bitmaps_fit(i32::MAX, 1));
}

#[test]
fn dense_count_plans_follow_density_relative_to_the_segment() {
    use crate::directory_reader::DirectoryReader;
    use crate::query::{BooleanQuery, Clause, PointsRangeQuery, TermQuery};
    let dir = large_count_fixture();
    let reader = DirectoryReader::open(&dir).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let mut seg = opened.as_open_segments().into_iter().next().unwrap();
    seg.cache = None;
    let x = |lo, hi| Clause::PointsRange(PointsRangeQuery::new("x", lo, hi));
    let y = |lo, hi| Clause::PointsRange(PointsRangeQuery::new("y", lo, hi));
    let k = || Clause::Term(TermQuery::new("k", "a"));
    let w = |t: &str| Clause::Term(TermQuery::new("w", t));
    let count = |f: &dyn Fn(i64) -> bool| (0..LARGE_DOCS).filter(|&i| f(i)).count() as u64;
    // (query, count, cost the rule reads, segment fraction it must reach;
    // 0 for none)
    let cases: Vec<(BooleanQuery, u64, i64, i32)> = vec![
        (
            BooleanQuery {
                filter: vec![x(1_000, 35_000), y(5_000, 30_000), k()],
                ..Default::default()
            },
            count(&|i| {
                (1_000..=35_000).contains(&i)
                    && (5_000..=30_000).contains(&large_y(i))
                    && i % 2 == 0
            }),
            // A sparse lead whose other clauses are bit sets still counts
            // by windows, jumping to the lead's documents.
            0,
            0,
        ),
        (
            BooleanQuery {
                filter: vec![x(1_000, 35_000), k(), w("t02")],
                ..Default::default()
            },
            count(&|i| (1_000..=35_000).contains(&i) && i % 20 == 2),
            // A sparse term lead walks the other clauses.
            2_000,
            256,
        ),
        (
            BooleanQuery {
                must: vec![x(0, 30_000), y(10_000, 39_999)],
                ..Default::default()
            },
            count(&|i| i <= 30_000 && large_y(i) >= 10_000),
            0,
            0,
        ),
        (
            BooleanQuery {
                should: vec![k(), x(0, 20_000), y(0, 20_000)],
                minimum_should_match: 2,
                ..Default::default()
            },
            count(&|i| {
                u8::from(i % 2 == 0) + u8::from(i <= 20_000) + u8::from(large_y(i) <= 20_000) >= 2
            }),
            // Counted by windows at any density (each clause is over
            // one document in 128).
            0,
            0,
        ),
        (
            BooleanQuery {
                should: vec![x(0, 20_000), y(0, 20_000), k()],
                ..Default::default()
            },
            count(&|i| i <= 20_000 || large_y(i) <= 20_000 || i % 2 == 0),
            0,
            0,
        ),
        // A dense term and a dense range: the pair's window loop.
        (
            BooleanQuery {
                must: vec![k()],
                filter: vec![y(0, 25_000)],
                ..Default::default()
            },
            count(&|i| i % 2 == 0 && large_y(i) <= 25_000),
            0,
            0,
        ),
    ];
    // Documents past the real ones match nothing, so the counts are
    // unchanged, but Java's density rules are relative to the segment: the
    // same clauses are sparse in a larger one and lead the scorer.
    for max in [LARGE_DOCS as i32, (1 << 20) + 1, 2_000_000] {
        seg.max_doc = Some(max);
        for (query, expected, cost, fraction) in &cases {
            let dense = *fraction == 0 || *cost >= i64::from(max / fraction);
            assert_eq!(
                count_boolean(&seg, query).unwrap(),
                dense.then_some(*expected),
                "{max} documents: {query:?}"
            );
        }
    }
    // A range matching a few documents of a large segment leads the scorer
    // instead of a bit per document and a pass over the term.
    seg.max_doc = Some(3_000_000);
    let sparse = BooleanQuery {
        must: vec![k()],
        filter: vec![x(100, 120)],
        ..Default::default()
    };
    assert_eq!(count_boolean(&seg, &sparse).unwrap(), None);
}

#[test]
fn a_lone_dense_multi_term_clause_counts_by_one_bit_set() {
    use crate::directory_reader::DirectoryReader;
    use crate::query::{
        BooleanQuery, Clause, PrefixQuery, RegexpQuery, TermInSetQuery, WildcardQuery,
    };
    let dir = large_count_fixture();
    let reader = DirectoryReader::open(&dir).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let mut seg = opened.as_open_segments().into_iter().next().unwrap();
    seg.cache = None;
    let per_term = (LARGE_DOCS / 20) as u64;
    let mut live = FixedBitSet::new(LARGE_DOCS as usize);
    live.set_range(0, LARGE_DOCS as usize);
    for i in (0..LARGE_DOCS as usize).step_by(3) {
        live.clear(i);
    }
    for (clause, terms) in [
        (Clause::Prefix(PrefixQuery::new("w", "t")), 20),
        (Clause::Wildcard(WildcardQuery::new("w", "t1?")), 10),
        (Clause::Regexp(RegexpQuery::new("w", "t0[0-4]")), 5),
        (
            Clause::TermInSet(TermInSetQuery::new(
                "w",
                ["t03", "t07", "t11"].map(|t| t.as_bytes().to_vec()),
            )),
            3,
        ),
    ] {
        let matching = |i: i64| match terms {
            20 => true,
            10 => i % 20 >= 10,
            5 => i % 20 < 5,
            _ => [3, 7, 11].contains(&(i % 20)),
        };
        for occur in 0..3 {
            let mut query = BooleanQuery::default();
            match occur {
                0 => query.must.push(clause.clone()),
                1 => query.filter.push(clause.clone()),
                _ => query.should.push(clause.clone()),
            }
            seg.live_docs = None;
            assert_eq!(
                multi_term_union(&seg, LARGE_DOCS as i32, &query).unwrap(),
                Some(per_term * terms),
                "{clause:?}"
            );
            seg.live_docs = Some(&live);
            let visible = (0..LARGE_DOCS)
                .filter(|&i| i % 3 != 0 && matching(i))
                .count();
            assert_eq!(
                multi_term_union(&seg, LARGE_DOCS as i32, &query).unwrap(),
                Some(visible as u64),
                "{clause:?} with deletions"
            );
        }
    }
    seg.live_docs = None;
    // Not a lone clause: left to the scorer.
    let pair = BooleanQuery {
        must: vec![Clause::Prefix(PrefixQuery::new("w", "t"))],
        must_not: vec![Clause::Prefix(PrefixQuery::new("w", "t0"))],
        ..Default::default()
    };
    assert_eq!(
        multi_term_union(&seg, LARGE_DOCS as i32, &pair).unwrap(),
        None
    );
}

#[test]
fn a_multi_term_operand_joins_the_bit_set_plan() {
    use crate::directory_reader::DirectoryReader;
    use crate::query::{BooleanQuery, Clause, PrefixQuery, RegexpQuery, TermQuery, WildcardQuery};
    let dir = large_count_fixture();
    let reader = DirectoryReader::open(&dir).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let mut seg = opened.as_open_segments().into_iter().next().unwrap();
    seg.cache = None;
    let mut live = FixedBitSet::new(LARGE_DOCS as usize);
    live.set_range(0, LARGE_DOCS as usize);
    for i in (0..LARGE_DOCS as usize).step_by(3) {
        live.clear(i);
    }
    let k = |v: &str| Clause::Term(TermQuery::new("k", v.as_bytes().to_vec()));
    let x = || Clause::PointsRange(crate::query::PointsRangeQuery::new("x", 0, 9_999));
    let t1 = || Clause::Wildcard(WildcardQuery::new("w", "t1?"));
    let t0 = || Clause::Regexp(RegexpQuery::new("w", "t0[0-4]"));
    let even = |i: i64| i % 2 == 0;
    let in_t1 = |i: i64| i % 20 >= 10;
    let in_t0 = |i: i64| i % 20 < 5;
    type Case = (BooleanQuery, Box<dyn Fn(i64) -> bool>);
    let cases: Vec<Case> = vec![
        (
            BooleanQuery {
                must: vec![k("a"), t1()],
                ..Default::default()
            },
            Box::new(move |i| even(i) && in_t1(i)),
        ),
        (
            BooleanQuery {
                must: vec![t0()],
                filter: vec![k("b")],
                ..Default::default()
            },
            Box::new(move |i| !even(i) && in_t0(i)),
        ),
        (
            BooleanQuery {
                should: vec![k("a"), t0()],
                ..Default::default()
            },
            Box::new(move |i| even(i) || in_t0(i)),
        ),
        (
            BooleanQuery {
                filter: vec![x(), t1()],
                ..Default::default()
            },
            Box::new(move |i| i < 10_000 && in_t1(i)),
        ),
        (
            BooleanQuery {
                must: vec![t1()],
                must_not: vec![k("a")],
                ..Default::default()
            },
            Box::new(move |i| in_t1(i) && !even(i)),
        ),
    ];
    for (query, matching) in &cases {
        for deletes in [false, true] {
            seg.live_docs = deletes.then_some(&live);
            let expected = (0..LARGE_DOCS)
                .filter(|&i| (!deletes || i % 3 != 0) && matching(i))
                .count() as u64;
            assert_eq!(
                count_boolean(&seg, query).unwrap(),
                Some(expected),
                "{query:?} deletes={deletes}"
            );
        }
    }
    seg.live_docs = None;
    // A sparse union leads the scorer instead.
    let sparse = BooleanQuery {
        must: vec![k("a"), Clause::Prefix(PrefixQuery::new("w", "zz"))],
        ..Default::default()
    };
    assert_eq!(count_boolean(&seg, &sparse).unwrap(), None);
}

#[test]
fn a_rare_term_reads_the_doc_values_side_of_a_wide_range() {
    use crate::directory_reader::DirectoryReader;
    use crate::extended_query::{ExtendedQuery, IndexOrDocValuesQuery, NumericDocValuesRangeQuery};
    use crate::query::{BooleanQuery, Clause, PointsRangeQuery};
    let dir = large_count_fixture();
    let reader = DirectoryReader::open(&dir).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let mut seg = opened.as_open_segments().into_iter().next().unwrap();
    seg.cache = None;
    // One document in 500, and a range over almost all of them.
    let rare = Clause::Term(TermQuery::new("r", "0"));
    let index = |hi| Clause::PointsRange(PointsRangeQuery::new("x", 10, hi));
    let either = |hi| {
        let dv = NumericDocValuesRangeQuery::new("x", 10, hi);
        Clause::Extended(Box::new(ExtendedQuery::IndexOrDocValues(
            IndexOrDocValuesQuery::new(
                index(hi),
                Clause::Extended(Box::new(ExtendedQuery::NumericDocValuesRange(dv))),
            ),
        )))
    };
    let count = |range: Clause| {
        let query = BooleanQuery {
            filter: vec![rare.clone(), range],
            ..Default::default()
        };
        count_boolean(&seg, &query).unwrap()
    };
    // Left to the scorer, which leads with the term.
    assert_eq!(count(either(39_000)), None);
    // Without doc values, or with a range near the term's size, the points.
    assert_eq!(count(index(39_000)), Some(78));
    assert_eq!(count(either(300)), Some(0));
}

#[test]
fn a_range_lead_reads_windows_down_to_one_document_in_128() {
    use crate::directory_reader::DirectoryReader;
    use crate::query::{BooleanQuery, Clause, PointsRangeQuery};
    let dir = large_count_fixture();
    let reader = DirectoryReader::open(&dir).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let mut seg = opened.as_open_segments().into_iter().next().unwrap();
    seg.cache = None;
    let query = |hi| BooleanQuery {
        filter: vec![
            Clause::PointsRange(PointsRangeQuery::new("x", 0, hi)),
            Clause::PointsRange(PointsRangeQuery::new("y", 0, 30_000)),
            Clause::Term(TermQuery::new("k", "a")),
        ],
        ..Default::default()
    };
    let expected = |hi| {
        (0..LARGE_DOCS)
            .filter(|&i| i <= hi && large_y(i) <= 30_000 && i % 2 == 0)
            .count() as u64
    };
    // A range lead is over one document in 128 (40,000 / 128 = 312) by
    // its BKD estimate, so it never falls under the term rule's one in
    // 256: past that cut-off it counts by windows that jump to its
    // documents.
    let max = LARGE_DOCS as i32;
    assert_eq!(dense_boolean(&seg, max, &query(299)).unwrap(), None);
    for hi in [599, 1_999] {
        assert_eq!(
            dense_boolean(&seg, max, &query(hi)).unwrap(),
            Some(expected(hi))
        );
    }
}

#[test]
fn an_index_or_doc_values_range_far_costlier_than_the_lead_is_checked_by_doc_values() {
    use crate::directory_reader::DirectoryReader;
    use crate::extended_query::{ExtendedQuery, IndexOrDocValuesQuery, NumericDocValuesRangeQuery};
    use crate::query::{BooleanQuery, Clause, PointsRangeQuery};
    use lucene_index::document::{Document, LongPoint, SortedNumericDocValuesField};
    use lucene_index::index_writer::IndexWriter;
    use lucene_index::merge_policy::upgrade::LATEST;
    // `x` = i; `y` a permutation of i and `m` both values, as points and
    // doc values.
    let dir = lucene_store::ByteBuffersDirectory::new();
    let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
    for i in 0..LARGE_DOCS {
        let mut doc = Document::new();
        doc.add(LongPoint::new("x", &[i]).unwrap());
        doc.add(LongPoint::new("y", &[large_y(i)]).unwrap());
        doc.add(SortedNumericDocValuesField::new("y", large_y(i)));
        for v in [i, large_y(i)] {
            doc.add(LongPoint::new("m", &[v]).unwrap());
            doc.add(SortedNumericDocValuesField::new("m", v));
        }
        writer.add_fields_document(&doc).unwrap();
    }
    writer.force_merge(1).unwrap();
    writer.commit().unwrap();
    let reader = DirectoryReader::open(&dir).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let segments = opened.as_open_segments();
    assert_eq!(segments.len(), 1);
    let mut seg = segments.into_iter().next().unwrap();
    seg.cache = None;
    let either = |field: &str, lo, hi| {
        let dv = NumericDocValuesRangeQuery::new(field, lo, hi);
        Clause::Extended(Box::new(ExtendedQuery::IndexOrDocValues(
            IndexOrDocValuesQuery::new(
                Clause::PointsRange(PointsRangeQuery::new(field, lo, hi)),
                Clause::Extended(Box::new(ExtendedQuery::NumericDocValuesRange(dv))),
            ),
        )))
    };
    // A lead of about 1,000 documents (a BKD estimate): a range walking more
    // than 8 points per lead document is checked by doc values, at the
    // windows' candidates; one walking fewer is a bit set. Both count the
    // same documents, with and without deletions.
    let lead = || Clause::PointsRange(PointsRangeQuery::new("x", 0, 999));
    let mut live = FixedBitSet::new(LARGE_DOCS as usize);
    live.set_range(0, LARGE_DOCS as usize);
    for i in (0..LARGE_DOCS as usize).step_by(5) {
        live.clear(i);
    }
    for mask in [None, Some(&live)] {
        seg.live_docs = mask;
        let visible = |i: i64| mask.is_none_or(|m| m.get(i as usize));
        for (field, hi, single) in [
            ("y", 19_999, true),
            ("y", 4_999, true),
            ("m", 19_999, false),
        ] {
            let query = BooleanQuery {
                filter: vec![lead(), either(field, 0, hi)],
                ..Default::default()
            };
            let expected = (0..1_000)
                .filter(|&i| visible(i) && (large_y(i) <= hi || (!single && i <= hi)))
                .count() as u64;
            assert_eq!(
                dense_boolean(&seg, LARGE_DOCS as i32, &query).unwrap(),
                Some(expected),
                "{field} 0..={hi} deletions={}",
                mask.is_some()
            );
        }
    }
}

#[test]
fn windows_jump_gaps_in_the_lead_and_apply_deletions() {
    use crate::directory_reader::DirectoryReader;
    use crate::query::{BooleanQuery, Clause};
    use lucene_index::document::{Document, Store, StringField};
    use lucene_index::index_writer::IndexWriter;
    use lucene_index::merge_policy::upgrade::LATEST;
    const DOCS: usize = 20_000;
    let in_g = |i: usize| i < 700 || (15_000..16_000).contains(&i) || i == DOCS - 1;
    let dir = lucene_store::ByteBuffersDirectory::new();
    let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
    for i in 0..DOCS {
        let mut doc = Document::new();
        if in_g(i) {
            doc.add(StringField::new("g", "x", Store::No));
        }
        doc.add(StringField::new(
            "h",
            if i % 2 == 0 { "x" } else { "y" },
            Store::No,
        ));
        doc.add(StringField::new("a", "x", Store::No));
        writer.add_fields_document(&doc).unwrap();
    }
    writer.force_merge(1).unwrap();
    writer.commit().unwrap();
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let mut seg = opened.as_open_segments().into_iter().next().unwrap();
    seg.cache = None;
    let t = |f: &str| Clause::Term(TermQuery::new(f, "x"));
    let conjunction = BooleanQuery {
        filter: vec![t("a"), t("h"), t("g")],
        ..Default::default()
    };
    let exclusion = BooleanQuery {
        must: vec![t("g"), t("a")],
        must_not: vec![t("h")],
        ..Default::default()
    };
    let mut live = FixedBitSet::new(DOCS);
    live.set_range(0, DOCS);
    for i in (0..DOCS).step_by(7) {
        live.clear(i);
    }
    for mask in [None, Some(&live)] {
        seg.live_docs = mask;
        let visible = |i: usize| mask.is_none_or(|m| m.get(i));
        for (query, parity) in [(&conjunction, 0), (&exclusion, 1)] {
            let expected = (0..DOCS)
                .filter(|&i| in_g(i) && i % 2 == parity && visible(i))
                .count() as u64;
            assert_eq!(
                dense_boolean(&seg, DOCS as i32, query).unwrap(),
                Some(expected),
                "{query:?} deletions={}",
                mask.is_some()
            );
        }
    }
}

#[test]
fn a_two_term_count_walks_only_a_lead_under_one_document_in_256() {
    assert!(walks_lead(0, 256));
    assert!(!walks_lead(1, 256));
    assert!(walks_lead(3_905, 1_000_000));
    assert!(!walks_lead(3_907, 1_000_000));
    // No overflow at the largest segment.
    assert!(walks_lead(8_388_607, i32::MAX));
    assert!(!walks_lead(i32::MAX, i32::MAX));
}

#[test]
fn two_term_counts_walk_a_rare_lead_and_window_the_rest() {
    use crate::directory_reader::DirectoryReader;
    use crate::query::{BooleanQuery, Clause, TermQuery};
    let dir = large_count_fixture();
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let mut seg = opened.as_open_segments().into_iter().next().unwrap();
    seg.cache = None;
    let term = |f: &str, t: &str| Clause::Term(TermQuery::new(f, t));
    // `r` holds 80 documents (one in 500), `w` 2,000 (one in 20), `k` half.
    let (r7, r9, w3, k) = (
        term("r", "7"),
        term("r", "9"),
        term("w", "t03"),
        term("k", "a"),
    );
    let size = LARGE_DOCS as usize;
    let mut live = FixedBitSet::new(size);
    for d in (0..size).filter(|d| d % 10 != 1) {
        live.set(d);
    }
    let and = |a: &Clause, b: &Clause| BooleanQuery {
        filter: vec![a.clone(), b.clone()],
        ..Default::default()
    };
    let or = |a: &Clause, b: &Clause| BooleanQuery {
        should: vec![a.clone(), b.clone()],
        ..Default::default()
    };
    let not = |a: &Clause, b: &Clause| BooleanQuery {
        filter: vec![a.clone()],
        must_not: vec![b.clone()],
        ..Default::default()
    };
    // Under deletions the lead is the rarer list of an intersection, the
    // longer of a union and the required side of a difference. Without, one
    // intersection answers all three, so the rarer list leads.
    type Case = (BooleanQuery, fn(i64) -> bool, [bool; 2]);
    let cases: [Case; 6] = [
        (and(&r7, &k), |d| d % 500 == 7 && d % 2 == 0, [true, true]),
        (and(&w3, &k), |d| d % 20 == 3 && d % 2 == 0, [false, false]),
        (or(&r7, &r9), |d| d % 500 == 7 || d % 500 == 9, [true, true]),
        (or(&r7, &w3), |d| d % 500 == 7 || d % 20 == 3, [true, false]),
        (not(&r7, &k), |d| d % 500 == 7 && d % 2 != 0, [true, true]),
        (
            not(&w3, &r9),
            |d| d % 20 == 3 && d % 500 != 9,
            [true, false],
        ),
    ];
    for (deletions, mask) in [None, Some(&live)].into_iter().enumerate() {
        seg.live_docs = mask;
        for (query, matches, walks) in &cases {
            let expected = (0..LARGE_DOCS)
                .filter(|&d| matches(d) && mask.is_none_or(|m| m.get(d as usize)))
                .count() as u64;
            let before = WALKED_PAIRS.with(std::cell::Cell::get);
            let got = count_boolean(&seg, query).unwrap();
            let walked = WALKED_PAIRS.with(std::cell::Cell::get) > before;
            assert_eq!(
                got,
                Some(expected),
                "{query:?}, deletions {}",
                mask.is_some()
            );
            assert_eq!(
                walked,
                walks[deletions],
                "{query:?}, deletions {}",
                mask.is_some()
            );
        }
    }
}
