//! Differentially against Lucene 10.5.0:
//! `fixtures/src/GenGrouping.java`.
//!
//! Every recorded search -- `GroupingSearch` by a term, long-range,
//! double-range or score-range selector (group and within-group sorts,
//! offsets and limits, max scores, all groups, group heads, documents
//! without a group, caching), the collector managers over one slice and two
//! (first pass, top groups with each score merge mode, distinct values, all
//! groups, group heads), `GroupingSearch` by blocks, and
//! `TermGroupFacetCollector` (single- and multi-valued, prefixes, sizes,
//! minimum counts, orders, offsets) -- is run here over the same index and
//! printed as the generator prints it: the same groups, documents, score
//! bits and sort values, or an error where Lucene threw.

// Test fixtures' own arithmetic -- see `docs/arithmetic-gate.md`'s "Test code".
#![allow(clippy::arithmetic_side_effects)]

#[path = "support/mod.rs"]
mod support;

use lucene_grouping::{
    GroupSelector, GroupSortValue, GroupingSearch, LongRangeFactory, LongRangeGroupSelector, Sort,
    TermGroupSelector,
};
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::index_searcher::{IndexSearcher, SegmentNorms};
use lucene_search::leaf_collector::search_segments;
use lucene_search::query::{BooleanQuery, Clause, MatchAllDocsQuery, TermQuery};
use lucene_search::top_field::{Selector, SortField, SortType};
use lucene_search::values_source;
use lucene_store::FsDirectory;

fn data() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/data/grouping")
}

fn term(field: &str, value: &str) -> Clause {
    Clause::Term(TermQuery::new(field, value.as_bytes().to_vec()))
}

/// The generator's query spec.
fn query(spec: &str) -> BooleanQuery {
    let (kind, words) = spec.split_once(':').unwrap_or((spec, ""));
    let two = || {
        let (a, b) = words.split_once(',').unwrap();
        (term("body", a), term("body", b))
    };
    match kind {
        "all" => BooleanQuery {
            must: vec![Clause::MatchAllDocs(MatchAllDocsQuery::new(0))],
            ..Default::default()
        },
        "t" => BooleanQuery {
            must: vec![term("body", words)],
            ..Default::default()
        },
        "or" => {
            let (a, b) = two();
            BooleanQuery {
                should: vec![a, b],
                ..Default::default()
            }
        }
        "not" => {
            let (a, b) = two();
            BooleanQuery {
                must: vec![a],
                must_not: vec![b],
                ..Default::default()
            }
        }
        k => panic!("query {k}"),
    }
}

/// The generator's sort spec.
fn sort(spec: &str) -> Sort {
    match spec {
        "REL" => return Sort::relevance(),
        "IDX" => return Sort::index_order(),
        _ => {}
    }
    Sort::new(
        spec.split(',')
            .map(|k| {
                let (name, rev) = match k.strip_suffix(":r") {
                    Some(n) => (n, true),
                    None => (k, false),
                };
                let mut f = match name {
                    "score" => SortField::score(),
                    "doc" => SortField::doc(),
                    "s" | "slast" => SortField::string("s", false),
                    "g" => SortField::string("g", false),
                    "fmv" => SortField::string("fmv", false),
                    "n" | "nm" => SortField::numeric("n", SortType::Long, false),
                    "ni" => SortField::numeric("ni", SortType::Int, false),
                    "ds" => SortField::numeric("ds", SortType::Double, false),
                    "fs" => SortField::numeric("fs", SortType::Float, false),
                    "mvmax" => SortField::numeric("mv", SortType::Long, false),
                    n => panic!("sort key {n}"),
                };
                f.reverse = rev;
                match name {
                    "slast" => f.missing = 1,
                    "nm" => f.missing = 7,
                    "mvmax" => f.selector = Selector::Max,
                    _ => {}
                }
                f
            })
            .collect(),
    )
}

#[test]
fn grouping_matches_lucene() {
    let dir = data();
    let reader = DirectoryReader::open(&FsDirectory::open(dir.join("index"))).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let owned = reader.field_norms_by_field(&["body".to_string()]).unwrap();
    let norms: Vec<SegmentNorms<'_, '_>> = owned.iter().map(Some).collect();
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let mut sliced = IndexSearcher::new(&segments, &norms).unwrap();
    sliced.set_slices(vec![vec![0, 2], vec![1, 3]]).unwrap();

    let breader = DirectoryReader::open(&FsDirectory::open(dir.join("blocks"))).unwrap();
    let bopened = breader.open_segments().unwrap();
    let bsegments = bopened.as_open_segments();
    let bowned = breader.field_norms_by_field(&["body".to_string()]).unwrap();
    let bnorms: Vec<SegmentNorms<'_, '_>> = bowned.iter().map(Some).collect();
    let bsearcher = IndexSearcher::new(&bsegments, &bnorms).unwrap();
    let mut bsliced = IndexSearcher::new(&bsegments, &bnorms).unwrap();
    bsliced.set_slices(vec![vec![0], vec![1, 2]]).unwrap();

    let end = BooleanQuery {
        must: vec![term("end", "x")],
        ..Default::default()
    };
    let text = std::fs::read_to_string(dir.join("searches.tsv")).unwrap();
    let (mut checked, mut errors) = (0, 0);
    let mut kinds = std::collections::HashMap::new();
    for line in text.lines() {
        let mut cols = line.splitn(3, '\t');
        let (kind, spec, want) = (
            cols.next().unwrap(),
            cols.next().unwrap(),
            cols.next().unwrap(),
        );
        let p = support::params(spec);
        let q = query(p["q"]);
        let on = support::Search {
            query: &q,
            sort: &sort,
            last: &end,
        };
        let one = p.get("sliced").is_none_or(|s| *s == "0");
        let got = support::run(
            match (kind, one) {
                ("block", true) => &bsearcher,
                ("block", false) => &bsliced,
                (_, true) => &searcher,
                (_, false) => &sliced,
            },
            kind,
            &p,
            &on,
        );
        if kind == "facet" {
            let other = support::run(&sliced, kind, &p, &on);
            assert_eq!(got.as_ref().ok(), other.as_ref().ok());
        }
        if want.starts_with("ERR ") {
            assert!(
                got.is_err(),
                "{kind} {spec}: Lucene threw {want}, got {got:?}"
            );
            errors += 1;
        } else {
            let got = got.unwrap_or_else(|e| panic!("{kind} {spec}: {e}"));
            assert_eq!(got, want, "{kind} {spec}");
        }
        *kinds.entry(kind).or_insert(0) += 1;
        checked += 1;
    }
    assert!(checked > 600, "{checked}");
    assert!(errors >= 3, "{errors}");
    assert!(kinds.len() == 4, "{kinds:?}");
}

#[path = "../../lucene-search/tests/support/sort_sources.rs"]
mod custom;

/// Lucene 10.6.1 GroupingSearch("k") over GenFunction's four segments.
/// Both sorts use the tested key then FIELD_DOC, with a four-document limit.
#[test]
fn binary_and_custom_group_sorts_match_lucene() {
    let dir = data().join("../function/index");
    let reader = DirectoryReader::open(&FsDirectory::open(dir)).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let norms = vec![None; segments.len()];
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let run = |key| {
        let sort = Sort::new(vec![key, SortField::doc()]);
        GroupingSearch::new(|| TermGroupSelector::new("k"))
            .set_group_sort(sort.clone())
            .set_sort_within_group(sort)
            .set_group_docs_limit(4)
            .set_include_max_score(false)
            .search(&searcher, &query("all"), 0, 5)
    };
    let ids = |groups: &[lucene_grouping::GroupDocs<Vec<u8>>]| {
        groups
            .iter()
            .map(|g| {
                g.score_docs
                    .iter()
                    .map(|d| d.doc.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .collect::<Vec<_>>()
            .join("|")
    };
    for (field, reverse, last, first, expected) in [
        (
            "b",
            false,
            false,
            None,
            "2,16,18,0|8,28,63,31|12,24,30,49|14,50,3,22|38,52,69,70",
        ),
        (
            "b",
            false,
            true,
            Some(""),
            "0,19,26,27|3,22,6,75|7,42,68,20|21,71,74,41|31,77,8,28",
        ),
        (
            "b",
            true,
            false,
            Some("bin8"),
            "9,15,29,65|48,61,41,74|10,62,39|46,73,1,13|75,6,3,22",
        ),
        (
            "b",
            true,
            true,
            None,
            "2,16,18,25|8,28,63,77|12,24,30,49|14,50,75,6|38,69,70,52",
        ),
        (
            "absent",
            false,
            true,
            None,
            "0,2,16,18|1,13,23,33|3,6,14,22|4,5,7,9|8,28,31,63",
        ),
    ] {
        let groups = run(SortField::binary(field, reverse, last))
            .unwrap()
            .top_groups
            .groups;
        assert_eq!(
            groups[0].group_sort_values[0],
            GroupSortValue::Bytes(first.map(|s| s.as_bytes().to_vec()))
        );
        assert_eq!(
            ids(&groups),
            expected,
            "{field} reverse={reverse} last={last}"
        );
    }
    let (mod3, length) = custom::ids();
    for (field, source, reverse, expected) in [
        (
            "i",
            mod3,
            false,
            "45,0,18,19|50,75,6,14|69,70,38,52|8,28,77,31|11,58,60,44",
        ),
        (
            "i",
            mod3,
            true,
            "57,35,37,44|63,31,77,28|1,46,13,73|21,48,41,74|78,2,16,27",
        ),
        (
            "b",
            length,
            false,
            "2,16,18,0|8,28,63,31|12,24,30,49|14,50,3,22|38,52,69,70",
        ),
        (
            "b",
            length,
            true,
            "9,15,29,65|48,61,41,74|10,62,39|46,73,1,13|75,6,3,22",
        ),
    ] {
        let groups = run(SortField::custom(field, source, reverse))
            .unwrap()
            .top_groups
            .groups;
        assert_eq!(ids(&groups), expected, "{field} reverse={reverse}");
    }
    assert!(matches!(
        run(SortField::string_val("s", false)),
        Err(lucene_search::Error::IllegalState(_))
    ));
}

/// GenSortVal.LengthSource on unequal byte lengths. Lucene's descending
/// lexical order would return 34 and 286 in the last two slots.
#[test]
fn custom_byte_order_within_a_group() {
    let dir = data().join("../sort_val_index");
    let reader = DirectoryReader::open(&FsDirectory::open(dir)).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let norms = vec![None; segments.len()];
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let sort = Sort::new(vec![
        SortField::custom("bv", custom::ids().1, true),
        SortField::doc(),
    ]);
    let result = GroupingSearch::new(|| TermGroupSelector::new("k"))
        .set_group_sort(sort.clone())
        .set_sort_within_group(sort)
        .set_group_docs_limit(10)
        .set_include_max_score(false)
        .search(&searcher, &query("all"), 0, 5)
        .unwrap();
    assert_eq!(result.top_groups.groups.len(), 1);
    let hits = &result.top_groups.groups[0].score_docs;
    assert_eq!(
        hits.iter().map(|d| d.doc).collect::<Vec<_>>(),
        [164, 483, 74, 621, 625, 643, 379, 634, 190, 229]
    );
}

/// What the recorded searches do not reach: the collectors driven directly,
/// their accessors, and their refusals.
#[test]
fn grouping_edges() {
    use lucene_grouping::{
        AllGroupHeadsCollector, BlockGroupingCollector, DistinctValuesCollector,
        FirstPassGroupingCollector, TopGroupsCollector,
    };
    use lucene_search::leaf_collector::SegmentCollector;

    let dir = data();
    let reader = DirectoryReader::open(&FsDirectory::open(dir.join("index"))).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let owned = reader.field_norms_by_field(&["body".to_string()]).unwrap();
    let norms: Vec<SegmentNorms<'_, '_>> = owned.iter().map(Some).collect();
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let all = query("all");

    // The two passes by hand, a group given twice.
    let mut first =
        FirstPassGroupingCollector::new(TermGroupSelector::new("g"), Sort::index_order(), 3, true)
            .unwrap();
    search_segments(&searcher, &all, &mut first).unwrap();
    let mut groups = first.top_groups(0).unwrap();
    assert_eq!(groups.len(), 3);
    assert!(groups.iter().all(|g| g.group_value.is_some()), "ignored");
    groups.push(groups[0].clone());
    let mut second = TopGroupsCollector::new(
        TermGroupSelector::new("g"),
        groups.clone(),
        Sort::index_order(),
        Sort::relevance(),
        2,
        false,
    )
    .unwrap();
    search_segments(&searcher, &all, &mut second).unwrap();
    let pass = second.second_pass();
    assert_eq!(pass.groups().len(), 4);
    assert!(pass.total_hit_count() >= pass.total_grouped_hit_count());
    assert!(pass.group_selector().current_value().is_some());
    let _ = pass.reducer();
    let tg = second.top_groups(0);
    assert_eq!(tg.groups[0].score_docs, tg.groups[3].score_docs);
    let mut distinct = DistinctValuesCollector::new(
        TermGroupSelector::new("g"),
        groups,
        TermGroupSelector::new("g2"),
    )
    .unwrap();
    search_segments(&searcher, &all, &mut distinct).unwrap();
    let counts = distinct.groups();
    assert_eq!(counts.len(), 4);
    assert_eq!(counts[0], counts[3]);
    assert!(distinct.second_pass().total_hit_count() > 0);
    let mut heads = AllGroupHeadsCollector::new(TermGroupSelector::new("g"), Sort::index_order());
    search_segments(&searcher, &all, &mut heads).unwrap();
    assert_eq!(heads.group_heads().len(), heads.group_heads_size());
    assert_eq!(
        heads.retrieve_group_heads_bits(1).cardinality(),
        1,
        "only doc 0 fits"
    );

    // A STRING_VAL key over a SORTED column, and a segment without a reader.
    let by_val = SortField::string_val("s", false);
    let mut bad = FirstPassGroupingCollector::new(
        TermGroupSelector::new("g"),
        Sort::new(vec![by_val]),
        3,
        false,
    )
    .unwrap();
    assert!(search_segments(&searcher, &all, &mut bad).is_err());
    let bare: Vec<_> = segments
        .iter()
        .map(|s| lucene_search::multi_segment::OpenSegment { reader: None, ..*s })
        .collect();
    for sort in [sort("n"), sort("s")] {
        let mut c =
            FirstPassGroupingCollector::new(TermGroupSelector::new("g"), sort, 3, false).unwrap();
        assert!(c.set_next_reader(0, &bare[0]).is_err());
    }
    // Selectors before a segment: none, or no values to read.
    let mut t = TermGroupSelector::new("g");
    assert_eq!(
        t.advance_to(0, 1.0).unwrap(),
        lucene_grouping::GroupState::Skip
    );
    let mut lr = LongRangeGroupSelector::new(
        values_source::long_from_long_field("n"),
        LongRangeFactory {
            min: 0,
            width: 1,
            max: 9,
        },
    );
    assert!(lr.set_scorer().is_err());
    assert!(lr.advance_to(0, 1.0).is_err());

    // GroupingSearch asked for the grouping it was not built for.
    let by_field = GroupingSearch::new(|| TermGroupSelector::new("g")).disable_caching();
    assert!(by_field.search_blocks(&searcher, &all, 0, 1).is_err());
    let end = BooleanQuery {
        must: vec![term("end", "x")],
        ..Default::default()
    };
    let by_blocks = GroupingSearch::by_blocks(end.clone());
    assert!(
        by_blocks.search_blocks(&searcher, &all, 0, 1).is_err(),
        "no group ends"
    );

    // Blocks sorted by relevance within the group need scores.
    let breader = DirectoryReader::open(&FsDirectory::open(dir.join("blocks"))).unwrap();
    let bopened = breader.open_segments().unwrap();
    let bsegments = bopened.as_open_segments();
    let bnorms: Vec<SegmentNorms<'_, '_>> = bsegments.iter().map(|_| None).collect();
    let bsearcher = IndexSearcher::new(&bsegments, &bnorms).unwrap();
    let mut block = BlockGroupingCollector::new(Sort::index_order(), 3, false, end).unwrap();
    search_segments(&bsearcher, &all, &mut block).unwrap();
    assert!(block.top_groups(&Sort::relevance(), 0, 0, 1).is_err());
    let tg = block
        .top_groups(&Sort::index_order(), 1, 0, 1)
        .unwrap()
        .unwrap();
    assert_eq!(tg.groups.len(), 2);
    assert!(tg.max_score.is_nan());
    assert!(block
        .top_groups(&Sort::index_order(), 3, 0, 1)
        .unwrap()
        .is_none());
}
