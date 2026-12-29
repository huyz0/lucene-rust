//! Unit tests of the grouping module's own boundaries: the merges, the
//! ordered set, the range factories, the facet result, and the argument
//! checks. The collectors themselves are proven against Lucene by
//! `tests/grouping_fixtures.rs`.

use super::*;
use crate::sort::GroupSortValue as V;
use lucene_search::leaf_collector::SegmentCollector;
use lucene_search::query::BooleanQuery;
use lucene_search::top_field::SortType;
use lucene_util::fx_hash::avalanche::FxHasher;

fn sg(value: Option<&str>, sort: f32) -> SearchGroup<Vec<u8>> {
    SearchGroup {
        group_value: value.map(|v| v.as_bytes().to_vec()),
        sort_values: vec![V::Float(sort)],
    }
}

fn hit(doc: i32, score: f32) -> GroupScoreDoc {
    GroupScoreDoc {
        doc,
        score,
        fields: None,
        shard_index: -1,
    }
}

fn docs(value: Option<&str>, hits: Vec<GroupScoreDoc>, score: f32) -> GroupDocs<Vec<u8>> {
    GroupDocs {
        score,
        max_score: hits.first().map_or(f32::NAN, |h| h.score),
        total_hits: TotalHits {
            value: hits.len() as u64,
            relation: TotalHitsRelation::EqualTo,
        },
        score_docs: hits,
        group_value: value.map(|v| v.as_bytes().to_vec()),
        group_sort_values: vec![V::Float(1.0)],
    }
}

fn tg(groups: Vec<GroupDocs<Vec<u8>>>, total_group_count: Option<i32>) -> TopGroups<Vec<u8>> {
    TopGroups {
        total_hit_count: 10,
        total_grouped_hit_count: 8,
        total_group_count,
        groups,
        group_sort: vec![SortField::score()],
        within_group_sort: vec![SortField::score()],
        max_score: 1.0,
    }
}

#[test]
fn the_tree_set_keeps_order_and_drops_equals() {
    let mut set: TreeSet<i32> = TreeSet::new();
    let mut cmp = |a: &i32, b: &i32| a.cmp(b);
    for x in [5, 1, 9, 5] {
        set.add(x, &mut cmp);
    }
    assert_eq!(set.len(), 3);
    assert_eq!(set.iter().copied().collect::<Vec<_>>(), vec![1, 5, 9]);
    assert_eq!((set.first(), set.last()), (Some(1), Some(9)));
    assert!(set.remove(&5, &mut cmp));
    assert!(!set.remove(&5, &mut cmp));
    assert_eq!(set.poll_first(), Some(1));
    assert_eq!(set.poll_last(), Some(9));
    assert_eq!(set.poll_first(), None);
    assert_eq!(set.poll_last(), None);
}

#[test]
fn the_group_index_holds_one_null_key() {
    let mut ix: GroupIndex<String> = GroupIndex::default();
    ix.insert(None, 3);
    ix.insert(Some("a".into()), 1);
    assert_eq!(ix.len(), 2);
    assert_eq!(ix.get(None), Some(3));
    assert_eq!(ix.get(Some(&"a".to_string())), Some(1));
    ix.remove(None);
    ix.remove(Some(&"a".to_string()));
    assert_eq!(ix.len(), 0);
    assert_eq!(ix.get(None), None);
}

#[test]
fn non_nan_max_skips_nan() {
    assert_eq!(non_nan_max(f32::NAN, 2.0), 2.0);
    assert_eq!(non_nan_max(3.0, f32::NAN), 3.0);
    assert_eq!(non_nan_max(1.0, 2.0), 2.0);
    assert!(non_nan_max(f32::NAN, f32::NAN).is_nan());
}

#[test]
fn search_groups_merge_by_their_best_shard() {
    let sort = Sort::relevance();
    let shards = vec![
        vec![sg(Some("a"), 5.0), sg(Some("b"), 3.0), sg(None, 1.0)],
        vec![sg(Some("b"), 4.0), sg(Some("c"), 3.5), sg(Some("a"), 0.5)],
        vec![],
    ];
    let merged = SearchGroup::merge(&shards, 0, 10, &sort);
    let names: Vec<_> = merged
        .iter()
        .map(|g| g.group_value.clone().map(|v| String::from_utf8(v).unwrap()))
        .collect();
    assert_eq!(
        names,
        vec![Some("a".into()), Some("b".into()), Some("c".into()), None]
    );
    // `b`'s values are its best shard's.
    assert_eq!(merged[1].sort_values, vec![V::Float(4.0)]);
    // Offsets and limits.
    let page = SearchGroup::merge(&shards, 1, 2, &sort);
    assert_eq!(page.len(), 2);
    assert_eq!(page[0].group_value.as_deref(), Some(&b"b"[..]));
    assert!(SearchGroup::merge(&shards, 9, 2, &sort).is_empty());
    // A tie goes to the lower shard.
    let ties = vec![vec![sg(Some("x"), 1.0)], vec![sg(Some("y"), 1.0)]];
    let merged = SearchGroup::merge(&ties, 0, 2, &sort);
    assert_eq!(merged[0].group_value.as_deref(), Some(&b"x"[..]));
    // The same group, equal in a later shard, keeps the lower shard.
    let same = vec![vec![sg(Some("x"), 1.0)], vec![sg(Some("x"), 1.0)]];
    assert_eq!(SearchGroup::merge(&same, 0, 2, &sort).len(), 1);
}

#[test]
fn top_groups_merge_checks_its_shards_and_combines_scores() {
    let sort = Sort::relevance();
    // No shards: no groups (Lucene 10.6, `branch_10_6`, #16305).
    let empty = TopGroups::<Vec<u8>>::merge(&[], &sort, &sort, 0, 5, ScoreMergeMode::None).unwrap();
    assert!(empty.groups.is_empty() && empty.max_score.is_nan());
    assert_eq!(
        (
            empty.total_hit_count,
            empty.total_grouped_hit_count,
            empty.total_group_count
        ),
        (0, 0, None)
    );
    assert_eq!(empty.group_sort, sort.fields);
    assert_eq!(empty.within_group_sort, sort.fields);
    let a = tg(
        vec![docs(Some("g"), vec![hit(1, 3.0), hit(4, 1.0)], 2.0)],
        Some(2),
    );
    let b = tg(vec![docs(Some("g"), vec![hit(9, 2.0)], 1.0)], None);
    let total = TopGroups::merge(
        &[a.clone(), b.clone()],
        &sort,
        &sort,
        0,
        5,
        ScoreMergeMode::Total,
    )
    .unwrap();
    assert_eq!(total.total_hit_count, 20);
    assert_eq!(total.total_group_count, Some(2));
    let g = &total.groups[0];
    assert_eq!(g.score, 3.0);
    assert_eq!(g.total_hits.value, 3);
    assert_eq!(
        g.score_docs
            .iter()
            .map(|h| (h.doc, h.shard_index))
            .collect::<Vec<_>>(),
        vec![(1, 0), (9, 1), (4, 0)]
    );
    assert_eq!(g.max_score, 3.0);
    let avg = TopGroups::merge(
        &[a.clone(), b.clone()],
        &sort,
        &sort,
        1,
        1,
        ScoreMergeMode::Avg,
    )
    .unwrap();
    assert_eq!(avg.groups[0].score, 1.0);
    assert_eq!(avg.groups[0].score_docs.len(), 1);
    assert_eq!(avg.groups[0].score_docs[0].doc, 9);
    let none = TopGroups::merge(
        std::slice::from_ref(&a),
        &sort,
        &sort,
        0,
        5,
        ScoreMergeMode::None,
    )
    .unwrap();
    assert!(none.groups[0].score.is_nan());
    // An empty group under `Avg` has no score.
    let empty = tg(vec![docs(Some("g"), vec![], 0.0)], None);
    let r = TopGroups::merge(&[empty], &sort, &sort, 0, 5, ScoreMergeMode::Avg).unwrap();
    assert!(r.groups[0].score.is_nan());
    // By a field: each hit's sort values; the max scores combined.
    let by_doc = Sort::index_order();
    let mut fa = a.clone();
    for h in &mut fa.groups[0].score_docs {
        h.fields = Some(vec![V::Int(h.doc)]);
    }
    let mut fb = b.clone();
    fb.groups[0].score_docs[0].fields = Some(vec![V::Int(9)]);
    let r = TopGroups::merge(&[fb, fa], &sort, &by_doc, 0, 2, ScoreMergeMode::None).unwrap();
    assert_eq!(
        r.groups[0]
            .score_docs
            .iter()
            .map(|h| h.doc)
            .collect::<Vec<_>>(),
        vec![1, 4]
    );
    assert_eq!(r.groups[0].max_score, 3.0);
    // Shards that disagree.
    let other = tg(vec![docs(Some("h"), vec![], 0.0)], None);
    let err = TopGroups::merge(
        &[a.clone(), other],
        &sort,
        &sort,
        0,
        5,
        ScoreMergeMode::None,
    );
    assert!(err.unwrap_err().to_string().contains("group values differ"));
    let null = tg(vec![docs(None, vec![], 0.0)], None);
    assert!(
        TopGroups::merge(&[null, a.clone()], &sort, &sort, 0, 5, ScoreMergeMode::None).is_err()
    );
    let two = tg(
        vec![docs(Some("g"), vec![], 0.0), docs(Some("h"), vec![], 0.0)],
        None,
    );
    let err = TopGroups::merge(&[a, two], &sort, &sort, 0, 5, ScoreMergeMode::None);
    assert!(err
        .unwrap_err()
        .to_string()
        .contains("number of groups differs"));
}

#[test]
fn block_groups_merge_by_their_sort_values() {
    let sort = Sort::new(vec![SortField::numeric("n", SortType::Long, false)]);
    let mk = |vals: &[i64], max: f32, count: Option<i32>| {
        let groups = vals
            .iter()
            .map(|&v| {
                let mut d = docs(None, vec![hit(v as i32, 1.0)], f32::NAN);
                d.group_sort_values = vec![V::Long(v)];
                d
            })
            .collect();
        let mut t = tg(groups, count);
        t.max_score = max;
        t
    };
    let shards = vec![
        mk(&[1, 4], 2.0, Some(2)),
        mk(&[], 9.0, None),
        mk(&[2, 4], 3.0, Some(3)),
    ];
    let r = TopGroups::merge_block_groups(&shards, &sort, 1, 2, &sort);
    assert_eq!(
        r.groups
            .iter()
            .map(|g| g.group_sort_values.clone())
            .collect::<Vec<_>>(),
        vec![vec![V::Long(2)], vec![V::Long(4)]]
    );
    // Ties to the lower slice: the first `4` is the first shard's.
    assert_eq!(r.groups[1].score_docs[0].doc, 4);
    assert_eq!(r.total_group_count, Some(5));
    assert_eq!(r.total_hit_count, 30);
    assert_eq!(r.total_grouped_hit_count, 2);
    // A slice without groups adds no max score.
    assert_eq!(r.max_score, 3.0);
    // By relevance the max score is the first group's shard's.
    let rel = TopGroups::merge_block_groups(&shards[..1], &Sort::relevance(), 0, 5, &sort);
    assert_eq!(rel.max_score, 2.0);
    let none = TopGroups::<()>::merge_block_groups(&[], &sort, 0, 5, &sort);
    assert!(none.groups.is_empty() && none.max_score.is_nan() && none.total_group_count.is_none());
    let tc = tg(vec![], None).with_total_group_count(Some(7));
    assert_eq!(tc.total_group_count, Some(7));
}

#[test]
fn range_factories_bucket_as_java_does() {
    let f = LongRangeFactory {
        min: 0,
        width: 10,
        max: 50,
    };
    assert_eq!(
        f.get_range(-1).unwrap(),
        LongRange {
            min: i64::MIN,
            max: 0
        }
    );
    assert_eq!(
        f.get_range(50).unwrap(),
        LongRange {
            min: 50,
            max: i64::MAX
        }
    );
    assert_eq!(f.get_range(27).unwrap(), LongRange { min: 20, max: 30 });
    let zero = LongRangeFactory {
        min: 0,
        width: 0,
        max: 50,
    };
    assert!(zero.get_range(5).is_err());
    assert!(zero.get_range(-5).is_ok());
    let d = DoubleRangeFactory {
        min: 0.0,
        width: 0.5,
        max: 2.0,
    };
    assert_eq!(
        d.get_range(-1.0),
        DoubleRange {
            min: f64::from_bits(1),
            max: 0.0
        }
    );
    assert_eq!(
        d.get_range(2.0),
        DoubleRange {
            min: 2.0,
            max: f64::MAX
        }
    );
    assert_eq!(d.get_range(1.2), DoubleRange { min: 1.0, max: 1.5 });
    let nan = d.get_range(f64::NAN);
    assert!(nan.min.is_nan() && nan == nan);
    assert_ne!(
        DoubleRange { min: 0.0, max: 1.0 },
        DoubleRange {
            min: -0.0,
            max: 1.0
        }
    );
    let mut set = std::collections::HashSet::new();
    set.insert(nan);
    assert!(set.contains(&d.get_range(f64::NAN)));
}

#[test]
fn the_facet_result_keeps_the_top_entries() {
    let mut by_count = GroupedFacetResult::new(2, 1, true, 10, 3);
    by_count.add_facet_count(b"a".to_vec(), 3);
    by_count.add_facet_count(b"b".to_vec(), 5);
    by_count.add_facet_count(b"z".to_vec(), 0);
    // Full: only an entry sorting before the last gets in.
    by_count.add_facet_count(b"c".to_vec(), 3);
    by_count.add_facet_count(b"0".to_vec(), 4);
    let e = by_count.facet_entries(0, 10);
    assert_eq!(
        e.iter()
            .map(|e| (e.value.clone(), e.count))
            .collect::<Vec<_>>(),
        vec![(b"b".to_vec(), 5), (b"0".to_vec(), 4)]
    );
    assert_eq!(by_count.facet_entries(1, 1).len(), 1);
    assert!(by_count.facet_entries(5, 1).is_empty());
    assert_eq!(
        (by_count.total_count(), by_count.total_missing_count()),
        (10, 3)
    );
    let mut by_value = GroupedFacetResult::new(3, 0, false, 0, 0);
    for (v, c) in [("m", 1), ("a", 9), ("z", 2), ("b", 1)] {
        by_value.add_facet_count(v.as_bytes().to_vec(), c);
    }
    assert_eq!(
        by_value
            .facet_entries(0, 9)
            .iter()
            .map(|e| e.value.clone())
            .collect::<Vec<_>>(),
        vec![b"a".to_vec(), b"m".to_vec(), b"z".to_vec()],
        "once full, the last entry's count is the minimum, by value too"
    );
}

#[test]
fn collectors_check_their_arguments() {
    let sort = Sort::relevance();
    assert!(
        FirstPassGroupingCollector::new(TermGroupSelector::new("g"), sort.clone(), 0, false)
            .is_err()
    );
    assert!(FirstPassGroupingCollectorManager::new(
        || TermGroupSelector::new("g"),
        sort.clone(),
        0,
        0,
        false
    )
    .is_err());
    assert!(TopGroupsCollector::new(
        TermGroupSelector::new("g"),
        vec![],
        sort.clone(),
        sort.clone(),
        1,
        true
    )
    .is_err());
    for by_score in [true, false] {
        let Err(e) = GroupTopDocs::new(by_score, &sort, 0, false) else {
            panic!("no hits accepted");
        };
        assert!(e.to_string().contains("numHits must be > 0"));
    }
    let end = BooleanQuery::default();
    assert!(BlockGroupingCollector::new(sort.clone(), 0, true, end.clone()).is_err());
    assert!(BlockGroupingCollectorManager::new(
        sort.clone(),
        0,
        0,
        true,
        end.clone(),
        sort.clone(),
        0,
        1
    )
    .is_err());
    assert!(BlockGroupingCollectorManager::new(
        sort.clone(),
        0,
        1,
        true,
        end.clone(),
        sort.clone(),
        0,
        0
    )
    .is_err());
    // A block collector that saw nothing has no groups.
    let c = BlockGroupingCollector::new(sort.clone(), 2, true, end).unwrap();
    assert!(c.top_groups(&sort, 0, 0, 1).unwrap().is_none());
    let mut first =
        FirstPassGroupingCollector::new(TermGroupSelector::new("g"), sort.clone(), 2, false)
            .unwrap();
    assert!(first.top_groups(0).is_none());
    assert_eq!(first.group_selector().current_value(), None);
    let _ = first.into_group_selector();
    let all = AllGroupsCollector::new(TermGroupSelector::new("g"));
    assert_eq!(all.group_count(), 0);
    let heads = AllGroupHeadsCollector::new(TermGroupSelector::new("g"), sort);
    assert_eq!(heads.group_heads_size(), 0);
    assert!(heads.retrieve_group_heads().is_empty());
    assert_eq!(heads.retrieve_group_heads_bits(4).cardinality(), 0);
}

#[test]
fn group_top_docs_keep_the_best_hits() {
    let sort = Sort::relevance();
    let mut c = GroupTopDocs::new(true, &sort, 2, false).unwrap();
    let leaf_free = |c: &mut GroupTopDocs<'_>| {
        for (doc, score) in [(0, 1.0), (1, 3.0), (2, 3.0), (3, 2.0), (4, f32::NAN)] {
            c.collect(doc, score).unwrap();
        }
    };
    leaf_free(&mut c);
    assert_eq!(
        c.all().iter().map(|h| h.doc).collect::<Vec<_>>(),
        vec![1, 2],
        "ties keep the earlier document"
    );
    assert_eq!(c.total_hits().value, 5);
    assert_eq!(c.top_docs(1, 5).len(), 1);
    assert!(c.top_docs(2, 5).is_empty());
    assert!(c.top_docs(0, 0).is_empty());
    assert!(c.max_score().is_none());
    // A field sort needs its segment's keys before it collects.
    let mut f = GroupTopDocs::new(false, &Sort::index_order(), 2, true).unwrap();
    assert!(f.max_score().unwrap().is_nan());
    assert!(f.collect(0, 1.0).is_err());
    assert!(!f.sorted_by_score());
}

#[test]
fn heads_results_set_their_bits() {
    let r = GroupHeadsResult {
        group_heads: vec![1, 3, 99],
    };
    assert_eq!(r.retrieve_group_heads(), &[1, 3, 99]);
    let bits = r.retrieve_group_heads_bits(4);
    assert!(bits.get(1) && bits.get(3) && bits.cardinality() == 2);
}

#[test]
fn a_queued_group_moves_up_when_a_later_shard_beats_it() {
    let sort = Sort::relevance();
    // `x` and `y` lead their shards; once they are taken, `b` is queued at
    // 7 behind `z` (7.8), and shard 1's 7.5 for `b` beats it.
    let shards = vec![
        vec![sg(Some("x"), 9.0), sg(Some("b"), 7.0)],
        vec![sg(Some("y"), 8.0), sg(Some("b"), 7.5)],
        vec![sg(Some("z"), 7.8)],
    ];
    let merged = SearchGroup::merge(&shards, 0, 4, &sort);
    let names: Vec<_> = merged
        .iter()
        .map(|g| (g.group_value.clone().unwrap(), g.sort_values.clone()))
        .collect();
    assert_eq!(
        names,
        vec![
            (b"x".to_vec(), vec![V::Float(9.0)]),
            (b"y".to_vec(), vec![V::Float(8.0)]),
            (b"z".to_vec(), vec![V::Float(7.8)]),
            (b"b".to_vec(), vec![V::Float(7.5)]),
        ]
    );
}

#[test]
fn doubles_compare_with_one_nan() {
    let d = SortField::numeric("d", SortType::Double, false);
    assert_eq!(
        sort::compare_values(&d, &V::Double(f64::NAN), &V::Double(-f64::NAN)),
        Ordering::Equal
    );
    assert_eq!(
        sort::compare_values(&d, &V::Double(f64::NAN), &V::Double(f64::INFINITY)),
        Ordering::Greater
    );
}

/// Enough distinct terms that the term selector walks the segment's
/// dictionary (more than 32 unmapped ordinals): every group is still found
/// once, in first-seen order, and each head is its group's first document.
#[test]
fn all_groups_and_heads_over_a_walked_dictionary() {
    use self::test_index::{id_doc, match_all, plain_index};
    use lucene_index::document::SortedDocValuesField;
    use lucene_search::leaf_collector::search_segments;
    let group_of = |i: usize| (i * 37) % 150;
    let docs: Vec<_> = (0..400)
        .map(|i| {
            let mut d = id_doc(&i.to_string());
            if i % 7 != 3 {
                let g = format!("group-value-{:012}", group_of(i));
                d.add(SortedDocValuesField::new("g", g.into_bytes()));
            }
            d
        })
        .collect();
    plain_index(docs, &[199]).with(|searcher, reader, _| {
        assert_eq!(reader.segment_readers().len(), 2);
        let q = match_all(reader);
        let mut all = AllGroupsCollector::new(TermGroupSelector::new("g"));
        search_segments(searcher, &q, &mut all).unwrap();
        let mut heads = AllGroupHeadsCollector::new(TermGroupSelector::new("g"), Sort::relevance());
        search_segments(searcher, &q, &mut heads).unwrap();
        let mut want: Vec<Option<Vec<u8>>> = Vec::new();
        let mut first_doc: Vec<i32> = Vec::new();
        for i in 0..400 {
            let v = (i % 7 != 3).then(|| format!("group-value-{:012}", group_of(i)).into_bytes());
            if !want.contains(&v) {
                want.push(v);
                first_doc.push(i as i32);
            }
        }
        assert_eq!(all.groups(), want.as_slice());
        assert_eq!(heads.group_heads_size(), want.len());
        let mut got = heads.retrieve_group_heads();
        got.sort_unstable();
        first_doc.sort_unstable();
        assert_eq!(got, first_doc);
    });
}

/// The ordered set built by one sort holds what adding each item in turn
/// leaves: the same order, an item comparing equal to an earlier one
/// dropped.
#[test]
fn a_tree_set_built_at_once_is_the_one_built_by_adds() {
    // Ordered by the tens only: many ties, the first added of each kept.
    let mut cmp = |a: &i32, b: &i32| (a / 10).cmp(&(b / 10));
    let items: Vec<i32> = (0..200).map(|i| (i * 37) % 101).collect();
    let mut added: TreeSet<i32> = TreeSet::new();
    for &x in &items {
        added.add(x, &mut cmp);
    }
    let built = TreeSet::from_items(items, &mut cmp);
    assert_eq!(
        built.iter().copied().collect::<Vec<_>>(),
        added.iter().copied().collect::<Vec<_>>()
    );
    assert_eq!(built.len(), 11);
    let empty = TreeSet::from_items(Vec::new(), &mut cmp);
    assert_eq!(empty.first(), None);
}

/// The first pass by a keyword key with many ties (5 values and a missing
/// one over 50 groups, two segments): every group's value is its least,
/// a tie going to the group whose least came first -- the order of a plain
/// sort of the groups, for any number of top groups.
#[test]
fn a_string_sorted_first_pass_breaks_ties_by_the_top_document() {
    use self::test_index::{id_doc, match_all, plain_index};
    use lucene_index::document::SortedDocValuesField;
    use lucene_search::leaf_collector::search_segments;
    use lucene_search::top_field::SortField;
    let group_of = |i: usize| format!("g{:02}", (i * 37) % 50).into_bytes();
    let value_of = |i: usize| {
        (!i.is_multiple_of(11)).then(|| format!("s{}", (i * 7 + i / 13) % 5).into_bytes())
    };
    let docs: Vec<_> = (0..600)
        .map(|i| {
            let mut d = id_doc(&i.to_string());
            d.add(SortedDocValuesField::new("g", group_of(i)));
            if let Some(v) = value_of(i) {
                d.add(SortedDocValuesField::new("s", v));
            }
            d
        })
        .collect();
    plain_index(docs, &[299]).with(|searcher, reader, _| {
        assert_eq!(reader.segment_readers().len(), 2);
        for (reverse, missing_last) in [(false, false), (true, false), (false, true)] {
            let mut field = SortField::string("s", reverse);
            field.missing = i64::from(missing_last);
            // Each group's best value and the first document holding it.
            let mut best: Vec<(Vec<u8>, Option<Vec<u8>>, usize)> = Vec::new();
            let better = |a: &Option<Vec<u8>>, b: &Option<Vec<u8>>| {
                let c = sort::compare_values(&field, &V::Bytes(a.clone()), &V::Bytes(b.clone()));
                (if reverse { c.reverse() } else { c }) == Ordering::Less
            };
            for i in 0..600 {
                let (g, v) = (group_of(i), value_of(i));
                match best.iter_mut().find(|b| b.0 == g) {
                    None => best.push((g, v, i)),
                    Some(b) => {
                        if better(&v, &b.1) {
                            b.1 = v;
                            b.2 = i;
                        }
                    }
                }
            }
            best.sort_by(|a, b| {
                if better(&a.1, &b.1) {
                    Ordering::Less
                } else if better(&b.1, &a.1) {
                    Ordering::Greater
                } else {
                    a.2.cmp(&b.2)
                }
            });
            for top_n in [1usize, 3, 10, 49, 50, 80] {
                let sort = Sort::new(vec![field.clone()]);
                let mut fp = FirstPassGroupingCollector::new(
                    TermGroupSelector::new("g"),
                    sort,
                    top_n,
                    false,
                )
                .unwrap();
                search_segments(searcher, &match_all(reader), &mut fp).unwrap();
                let got: Vec<(Option<Vec<u8>>, Vec<GroupSortValue>)> = fp
                    .top_groups(0)
                    .unwrap()
                    .into_iter()
                    .map(|g| (g.group_value, g.sort_values))
                    .collect();
                let want: Vec<(Option<Vec<u8>>, Vec<GroupSortValue>)> = best
                    .iter()
                    .take(top_n)
                    .map(|b| (Some(b.0.clone()), vec![V::Bytes(b.1.clone())]))
                    .collect();
                assert_eq!(
                    got, want,
                    "top {top_n} reverse {reverse} last {missing_last}"
                );
            }
        }
    });
}

/// Blocks with many ties (5 prices over 200 blocks of 3, two segments):
/// the queue keeps the blocks a plain sort ranks first -- the best price,
/// a tie going to the block whose best came first -- for any queue size.
#[test]
fn block_groups_keep_the_sorted_order_on_ties() {
    use self::test_index::{id_doc, match_all, plain_index};
    use lucene_index::document::{NumericDocValuesField, Store, StringField};
    use lucene_search::query::{Clause, TermQuery};
    use lucene_search::top_field::SortField;
    let price = |i: usize| ((i * 7 + i / 11) % 5) as i64;
    let docs: Vec<_> = (0..600)
        .map(|i| {
            let mut d = id_doc(&i.to_string());
            d.add(NumericDocValuesField::new("price", price(i)));
            if i % 3 == 2 {
                d.add(StringField::new("end", "x", Store::No));
            }
            d
        })
        .collect();
    plain_index(docs, &[299]).with(|searcher, reader, _| {
        let end = BooleanQuery {
            must: vec![Clause::Term(TermQuery::new("end", "x"))],
            ..Default::default()
        };
        for reverse in [true, false] {
            // (best price, its first document, the block's first document).
            let mut blocks: Vec<(i64, usize, usize)> = (0..200)
                .map(|b| {
                    let docs = 3 * b..3 * b + 3;
                    let best = if reverse {
                        docs.clone().map(price).max()
                    } else {
                        docs.clone().map(price).min()
                    }
                    .unwrap();
                    let at = docs.clone().find(|&d| price(d) == best).unwrap();
                    (best, at, 3 * b)
                })
                .collect();
            blocks.sort_by(|a, b| {
                let c = a.0.cmp(&b.0);
                (if reverse { c.reverse() } else { c }).then(a.1.cmp(&b.1))
            });
            for top_n in [1usize, 2, 7, 50, 199, 200, 300] {
                let gs = GroupingSearch::by_blocks(end.clone())
                    .set_group_sort(Sort::new(vec![SortField::numeric(
                        "price",
                        SortType::Long,
                        reverse,
                    )]))
                    .set_sort_within_group(Sort::index_order());
                let tg = gs
                    .search_blocks(searcher, &match_all(reader), 0, top_n)
                    .unwrap();
                let got: Vec<(Vec<GroupSortValue>, i32)> = tg
                    .groups
                    .iter()
                    .map(|g| (g.group_sort_values.clone(), g.score_docs[0].doc))
                    .collect();
                let want: Vec<(Vec<GroupSortValue>, i32)> = blocks
                    .iter()
                    .take(top_n)
                    .map(|b| (vec![V::Long(b.0)], b.2 as i32))
                    .collect();
                assert_eq!(got, want, "top {top_n} reverse {reverse}");
                assert_eq!(tg.total_group_count, Some(200));
            }
        }
    });
}

/// `FxHasher::finish` mixes the high bits down: keys differing only in the
/// high bytes of their last word (ASCII digits, little-endian) still spread
/// over the low bits a hash table takes its bucket from.
#[test]
fn fx_hashes_of_similar_keys_spread_over_the_low_bits() {
    use std::hash::{BuildHasher, BuildHasherDefault};
    let build = BuildHasherDefault::<FxHasher>::default();
    let buckets: std::collections::HashSet<u64> = (0..4096)
        .map(|g| build.hash_one(format!("group-value-{g:012}").into_bytes()) & 0xfff)
        .collect();
    assert!(buckets.len() > 2048, "{} distinct buckets", buckets.len());
}

/// A singleton `SORTED_NUMERIC` key (read off its column) sorts the groups
/// as the same values in a `NUMERIC` field do, sparse and with a missing
/// value, for every selector that picks a document's only value; `SUM`
/// reads it through the iterator and agrees too.
#[test]
fn a_singleton_sorted_numeric_key_sorts_as_its_numeric_twin() {
    use self::test_index::{id_doc, match_all, plain_index};
    use lucene_index::document::{
        NumericDocValuesField, SortedDocValuesField, SortedNumericDocValuesField,
    };
    use lucene_search::leaf_collector::search_segments;
    use lucene_search::top_field::{Selector, SortField};
    let docs: Vec<_> = (0..500usize)
        .map(|i| {
            let mut d = id_doc(&i.to_string());
            d.add(SortedDocValuesField::new(
                "g",
                format!("g{:02}", (i * 37) % 40).into_bytes(),
            ));
            if !i.is_multiple_of(7) {
                let v = ((i * 7919) % 1000) as i64 - 300;
                d.add(NumericDocValuesField::new("n", v));
                d.add(SortedNumericDocValuesField::new("sn", v));
            }
            d
        })
        .collect();
    plain_index(docs, &[249]).with(|searcher, reader, _| {
        let top = |field: SortField| {
            let mut fp = FirstPassGroupingCollector::new(
                TermGroupSelector::new("g"),
                Sort::new(vec![field]),
                12,
                false,
            )
            .unwrap();
            search_segments(searcher, &match_all(reader), &mut fp).unwrap();
            fp.top_groups(0)
                .unwrap()
                .into_iter()
                .map(|g| (g.group_value, g.sort_values))
                .collect::<Vec<_>>()
        };
        for reverse in [false, true] {
            for missing in [0i64, -1_000, 1_000] {
                let mut numeric = SortField::numeric("n", SortType::Long, reverse);
                numeric.missing = missing;
                let want = top(numeric);
                for selector in [
                    Selector::Min,
                    Selector::Max,
                    Selector::MiddleMin,
                    Selector::Sum,
                ] {
                    let mut sn = SortField::numeric("sn", SortType::Long, reverse);
                    sn.missing = missing;
                    sn.selector = selector;
                    assert_eq!(top(sn), want, "{selector:?} {reverse} {missing}");
                }
            }
        }
    });
}

/// Small in-memory indexes and a searcher over them.
mod test_index {
    use lucene_index::document::{Document, Store, StringField};
    use lucene_index::index_writer::IndexWriter;
    use lucene_index::merge_policy::upgrade::LATEST;
    use lucene_search::directory_reader::DirectoryReader;
    use lucene_search::index_searcher::IndexSearcher;
    use lucene_search::query::{BooleanQuery, Clause, MatchAllDocsQuery};
    use lucene_store::ByteBuffersDirectory;

    /// An index in memory.
    pub(super) struct PlainIndex(ByteBuffersDirectory);

    /// Indexes `docs`, flushing a segment after each document whose index
    /// is in `flush_after`.
    pub(super) fn plain_index(docs: Vec<Document>, flush_after: &[usize]) -> PlainIndex {
        let dir = ByteBuffersDirectory::new();
        {
            let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
            for (i, d) in docs.iter().enumerate() {
                w.add_fields_document(d).unwrap();
                if flush_after.contains(&i) {
                    w.flush().unwrap();
                }
            }
            w.commit().unwrap();
        }
        PlainIndex(dir)
    }

    impl PlainIndex {
        /// Runs `f` with a searcher over the index and the reader.
        pub(super) fn with<R>(
            &self,
            f: impl FnOnce(&IndexSearcher<'_, '_>, &DirectoryReader, ()) -> R,
        ) -> R {
            let reader = DirectoryReader::open(&self.0).unwrap();
            let opened = reader.open_segments().unwrap();
            let segments = opened.as_open_segments();
            let owned = reader.field_norms_by_field(&["id".to_string()]).unwrap();
            let norms: Vec<_> = owned.iter().map(Some).collect();
            let searcher = IndexSearcher::new(&segments, &norms).unwrap();
            f(&searcher, &reader, ())
        }
    }

    /// A document with an `id` of `id`.
    pub(super) fn id_doc(id: &str) -> Document {
        let mut d = Document::new();
        d.add(StringField::new("id", id, Store::No));
        d
    }

    /// `MatchAllDocsQuery`.
    pub(super) fn match_all(reader: &DirectoryReader) -> BooleanQuery {
        BooleanQuery {
            must: vec![Clause::MatchAllDocs(MatchAllDocsQuery::new(
                reader.max_doc(),
            ))],
            ..Default::default()
        }
    }
}

/// A distance key's group and hit values are the comparator's `value(slot)`:
/// metres, once each, also where the same key appears twice.
#[test]
fn distance_sorts_report_metres() {
    use self::test_index::{id_doc, match_all, plain_index};
    use lucene_index::document::{LatLonDocValuesField, SortedDocValuesField};
    use lucene_search::document::geo::LatLonPointSortField;
    use lucene_search::top_field::SortField;
    let docs: Vec<_> = [2.0, 1.0, 3.0]
        .iter()
        .enumerate()
        .map(|(i, &lat)| {
            let mut d = id_doc(&i.to_string());
            d.add(LatLonDocValuesField::new("p", lat, 0.0).unwrap());
            d.add(SortedDocValuesField::new("g", vec![b'a' + (i % 2) as u8]));
            d
        })
        .collect();
    plain_index(docs, &[1]).with(|searcher, reader, _| {
        let source = LatLonPointSortField::new("p", 0.0, 0.0)
            .unwrap()
            .comparator_source();
        let near = SortField::with_source("p", source, false);
        let sort = Sort::new(vec![near.clone(), near]);
        let groups = GroupingSearch::new(|| TermGroupSelector::new("g"))
            .set_group_sort(sort.clone())
            .set_sort_within_group(sort)
            .search(searcher, &match_all(reader), 0, 2)
            .unwrap()
            .top_groups
            .groups;
        assert_eq!(groups.len(), 2);
        for (group, degrees) in groups.iter().zip([1.0, 2.0]) {
            let hit = group.score_docs[0].fields.as_ref().unwrap();
            assert_eq!(hit, &group.group_sort_values);
            assert_eq!(hit[0], hit[1]);
            let V::Long(value) = hit[0] else {
                panic!("{hit:?}");
            };
            let metres = lucene_util::numeric_utils::sortable_long_to_double(value);
            assert!((metres / degrees - 111_195.0).abs() < 10.0, "{metres}");
        }
    });
}

/// Two groups whose nearest documents are far apart, over enough documents
/// that a distance comparator refreshes its bounding box only now and then:
/// each group's head is still its own nearest document.
#[test]
fn a_groups_head_is_its_nearest_document() {
    use self::test_index::{id_doc, match_all, plain_index};
    use lucene_index::document::{LatLonDocValuesField, SortedDocValuesField};
    use lucene_search::document::geo::LatLonPointSortField;
    use lucene_search::leaf_collector::search_segments;
    use lucene_search::top_field::SortField;
    let docs: Vec<_> = (0..3000)
        .map(|i| {
            let near = i % 2 == 0;
            let lat = (if near { 1.0 } else { 60.0 }) + f64::from(3000 - i) / 200.0;
            let mut d = id_doc(&i.to_string());
            d.add(LatLonDocValuesField::new("p", lat, 0.0).unwrap());
            d.add(SortedDocValuesField::new(
                "g",
                if near { b"near" } else { &b"far"[..] }.to_vec(),
            ));
            d
        })
        .collect();
    plain_index(docs, &[]).with(|searcher, reader, _| {
        let source = LatLonPointSortField::new("p", 0.0, 0.0)
            .unwrap()
            .comparator_source();
        let sort = Sort::new(vec![SortField::with_source("p", source, false)]);
        let mut heads = AllGroupHeadsCollector::new(TermGroupSelector::new("g"), sort);
        search_segments(searcher, &match_all(reader), &mut heads).unwrap();
        let mut docs = heads.retrieve_group_heads();
        docs.sort_unstable();
        assert_eq!(docs, [2998, 2999]);
    });
}
