//! Runs a grouping search from `GenGrouping`'s specs and prints it as
//! `GenGrouping` does: the fixture test's half and
//! `lucene-search-integration/examples/query_fuzz`'s, which includes this file by path.

// Test fixtures' own arithmetic -- see `docs/arithmetic-gate.md`'s "Test code".
#![allow(clippy::arithmetic_side_effects)]

use std::collections::HashMap;
use std::fmt::Debug;
use std::hash::Hash;

use lucene_grouping::{
    AllGroupHeadsCollectorManager, AllGroupsCollectorManager, DistinctValuesCollectorManager,
    DoubleRange, DoubleRangeFactory, DoubleRangeGroupSelector, FirstPassGroupingCollectorManager,
    GroupSelector, GroupSortValue, GroupingSearch, LongRange, LongRangeFactory,
    LongRangeGroupSelector, ScoreMergeMode, SearchGroup, Sort, TermGroupFacetCollector,
    TermGroupSelector, TopGroups, TopGroupsCollectorManager,
};
use lucene_search::index_searcher::IndexSearcher;
use lucene_search::leaf_collector::{search_manager, search_segments};
use lucene_search::query::BooleanQuery;
use lucene_search::values_source;

pub type Params<'s> = HashMap<&'s str, &'s str>;

/// What a caller's specs name in its own way.
pub struct Search<'q> {
    pub query: &'q BooleanQuery,
    pub sort: &'q dyn Fn(&str) -> Sort,
    /// The documents that end a block.
    pub last: &'q BooleanQuery,
}

/// `key=value;...`.
pub fn params(spec: &str) -> Params<'_> {
    spec.split(';')
        .map(|kv| kv.split_once('=').unwrap())
        .collect()
}

fn hex32(f: f32) -> String {
    format!("{:x}", if f.is_nan() { 0x7fc0_0000 } else { f.to_bits() })
}

fn hex64(d: f64) -> String {
    format!(
        "{:x}",
        if d.is_nan() {
            0x7ff8_0000_0000_0000
        } else {
            d.to_bits()
        }
    )
}

fn sort_value(v: &GroupSortValue) -> String {
    match v {
        GroupSortValue::Float(f) => format!("f:{}", hex32(*f)),
        GroupSortValue::Double(d) => format!("d:{}", hex64(*d)),
        GroupSortValue::Long(l) => format!("l:{l}"),
        GroupSortValue::Int(i) => format!("i:{i}"),
        GroupSortValue::Bytes(None) => "null".into(),
        GroupSortValue::Bytes(Some(b)) => format!("b:{}", String::from_utf8_lossy(b)),
    }
}

fn sort_values(vs: &[GroupSortValue]) -> String {
    vs.iter().map(sort_value).collect::<Vec<_>>().join(",")
}

/// How a group value prints.
trait Value {
    fn fmt(&self) -> String;
}

impl Value for Vec<u8> {
    fn fmt(&self) -> String {
        format!("b:{}", String::from_utf8_lossy(self))
    }
}

impl Value for LongRange {
    fn fmt(&self) -> String {
        format!("L({},{})", self.min, self.max)
    }
}

impl Value for DoubleRange {
    fn fmt(&self) -> String {
        format!("D({},{})", hex64(self.min), hex64(self.max))
    }
}

impl Value for () {
    fn fmt(&self) -> String {
        "null".into()
    }
}

fn val<V: Value>(v: Option<&V>) -> String {
    v.map_or_else(|| "null".into(), Value::fmt)
}

fn sorted_vals<V: Value>(vs: &[Option<V>]) -> String {
    let mut l: Vec<String> = vs.iter().map(|v| val(v.as_ref())).collect();
    l.sort();
    l.join(",")
}

fn top_groups<V: Value>(tg: Option<&TopGroups<V>>) -> String {
    let Some(tg) = tg else {
        return "null".into();
    };
    let mut b = format!(
        "thc={} tghc={} tgc={} ms={} gsn={} wsn={}",
        tg.total_hit_count,
        tg.total_grouped_hit_count,
        tg.total_group_count
            .map_or_else(|| "null".into(), |n| n.to_string()),
        hex32(tg.max_score),
        tg.group_sort.len(),
        tg.within_group_sort.len()
    );
    for g in &tg.groups {
        b.push_str(&format!(
            " |gv={} sv={} s={} ms={} th={} docs=",
            val(g.group_value.as_ref()),
            sort_values(&g.group_sort_values),
            hex32(g.score),
            hex32(g.max_score),
            g.total_hits.value
        ));
        let docs: Vec<String> = g
            .score_docs
            .iter()
            .map(|d| {
                let mut s = format!("{}:{}", d.doc, hex32(d.score));
                if let Some(f) = &d.fields {
                    s.push(':');
                    s.push_str(&sort_values(f));
                }
                s
            })
            .collect();
        b.push_str(&docs.join(";"));
    }
    b
}

fn search_groups<V: Value>(groups: &[SearchGroup<V>]) -> String {
    groups
        .iter()
        .map(|g| {
            format!(
                "{}={}",
                val(g.group_value.as_ref()),
                sort_values(&g.sort_values)
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn bits(b: &lucene_util::fixed_bit_set::FixedBitSet) -> String {
    (0..b.len())
        .filter(|&i| b.get(i))
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// A `GroupingSearch` by a selector, printed.
fn grouping_search<'a, S, F>(
    searcher: &IndexSearcher<'_, 'a>,
    p: &Params<'_>,
    on: &Search<'_>,
    factory: F,
) -> lucene_search::Result<String>
where
    S: GroupSelector<'a>,
    S::Value: Value,
    F: Fn() -> S,
{
    let n = |k: &str| p[k].parse::<usize>().unwrap();
    let flag = |k: &str| p[k] == "1";
    let mut g = GroupingSearch::new(factory)
        .set_group_sort((on.sort)(p["gs"]))
        .set_sort_within_group((on.sort)(p["ws"]))
        .set_group_docs_offset(n("gdo"))
        .set_group_docs_limit(n("gdl"))
        .set_include_max_score(flag("ms"))
        .set_all_groups(flag("ag"))
        .set_all_group_heads(flag("ah"))
        .set_ignore_docs_without_group_field(flag("ign"));
    let cache: Vec<&str> = p["cache"].split(':').collect();
    match cache[0] {
        "docs" => g = g.set_caching(cache[1].parse().unwrap(), cache[2] == "1"),
        "mb" => g = g.set_caching_in_mb(cache[1].parse().unwrap(), cache[2] == "1"),
        _ => {}
    }
    let r = g.search(searcher, on.query, n("go"), n("gl"))?;
    Ok(format!(
        "{} #groups={} #heads={}",
        top_groups(Some(&r.top_groups)),
        sorted_vals(&r.matching_groups),
        bits(&r.matching_group_heads)
    ))
}

/// The collector managers, printed.
fn managers<'a, S, F>(
    searcher: &IndexSearcher<'_, 'a>,
    p: &Params<'_>,
    on: &Search<'_>,
    factory: F,
) -> lucene_search::Result<String>
where
    S: GroupSelector<'a>,
    S::Value: Value + Clone + Eq + Hash + Debug,
    F: Fn() -> S + Copy,
{
    let n = |k: &str| p[k].parse::<usize>().unwrap();
    let flag = |k: &str| p[k] == "1";
    let q = on.query;
    let (gs, ws) = ((on.sort)(p["gs"]), (on.sort)(p["ws"]));
    let first = search_manager(
        searcher,
        q,
        &FirstPassGroupingCollectorManager::new(
            factory,
            gs.clone(),
            n("go"),
            n("gl"),
            flag("ign"),
        )?,
    )?;
    let mut b = format!("first={}", search_groups(&first));
    if !first.is_empty() {
        let smm = match p["smm"] {
            "None" => ScoreMergeMode::None,
            "Total" => ScoreMergeMode::Total,
            "Avg" => ScoreMergeMode::Avg,
            m => panic!("{m}"),
        };
        let top = search_manager(
            searcher,
            q,
            &TopGroupsCollectorManager::new(
                factory,
                first.clone(),
                gs.clone(),
                ws.clone(),
                n("gdo"),
                n("gdl"),
                flag("ms"),
                smm,
            ),
        )?;
        b.push_str(&format!(" #top={}", top_groups(Some(&top))));
        let distinct = search_manager(
            searcher,
            q,
            &DistinctValuesCollectorManager::new(factory, first, || TermGroupSelector::new("g2")),
        )?;
        b.push_str(" #distinct=");
        for gc in &distinct {
            b.push_str(&format!(
                "{}{{{}}}",
                val(gc.group_value.as_ref()),
                sorted_vals(&gc.unique_values)
            ));
        }
    }
    match search_manager(searcher, q, &AllGroupsCollectorManager::new(factory)) {
        Ok(all) => b.push_str(&format!(" #all={}", sorted_vals(&all))),
        Err(_) => b.push_str(" #all=ERR"),
    }
    match search_manager(
        searcher,
        q,
        &AllGroupHeadsCollectorManager::new(factory, ws),
    ) {
        Ok(heads) => {
            let mut h = heads.retrieve_group_heads().to_vec();
            h.sort_unstable();
            b.push_str(&format!(
                " #heads=[{}]",
                h.iter()
                    .map(|d| d.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            ));
        }
        Err(_) => b.push_str(" #heads=ERR"),
    }
    Ok(b)
}

/// Runs `$body` with `$factory` bound to the selector `$spec` names.
macro_rules! with_selector {
    ($spec:expr, |$factory:ident| $body:expr) => {{
        let parts: Vec<&str> = $spec.split(':').collect();
        match parts[0] {
            "term" => {
                let field = parts[1].to_string();
                let $factory = || TermGroupSelector::new(&field);
                $body
            }
            "long" => {
                let f = LongRangeFactory {
                    min: parts[2].parse().unwrap(),
                    width: parts[3].parse().unwrap(),
                    max: parts[4].parse().unwrap(),
                };
                let $factory = || {
                    LongRangeGroupSelector::new(values_source::long_from_long_field(parts[1]), f)
                };
                $body
            }
            "double" => {
                let f = DoubleRangeFactory {
                    min: parts[2].parse().unwrap(),
                    width: parts[3].parse().unwrap(),
                    max: parts[4].parse().unwrap(),
                };
                let $factory =
                    || DoubleRangeGroupSelector::new(values_source::from_double_field(parts[1]), f);
                $body
            }
            "dscore" => {
                let f = DoubleRangeFactory {
                    min: parts[1].parse().unwrap(),
                    width: parts[2].parse().unwrap(),
                    max: parts[3].parse().unwrap(),
                };
                let $factory = || DoubleRangeGroupSelector::new(values_source::scores(), f);
                $body
            }
            s => panic!("selector {s}"),
        }
    }};
}

fn block<'a>(
    searcher: &IndexSearcher<'_, 'a>,
    p: &Params<'_>,
    on: &Search<'_>,
) -> lucene_search::Result<String> {
    let n = |k: &str| p[k].parse::<usize>().unwrap();
    let tg = GroupingSearch::by_blocks(on.last.clone())
        .set_group_sort((on.sort)(p["gs"]))
        .set_sort_within_group((on.sort)(p["ws"]))
        .set_group_docs_offset(n("gdo"))
        .set_group_docs_limit(n("gdl"))
        .search_blocks(searcher, on.query, n("go"), n("gl"))?;
    Ok(top_groups(Some(&tg)))
}

fn facet<'a>(
    searcher: &IndexSearcher<'_, 'a>,
    p: &Params<'_>,
    on: &Search<'_>,
) -> lucene_search::Result<String> {
    let n = |k: &str| p[k].parse::<usize>().unwrap();
    let prefix = (p["prefix"] != "-").then(|| p["prefix"].as_bytes().to_vec());
    let manager = lucene_grouping::TermGroupFacetCollectorManager::new(
        p["group"],
        p["field"],
        p["mv"] == "1",
        prefix.clone(),
        n("size"),
        p["min"].parse().unwrap(),
        p["bycount"] == "1",
    );
    let managed = search_manager(searcher, on.query, &manager)?;
    let mut c = TermGroupFacetCollector::new(p["group"], p["field"], p["mv"] == "1", prefix);
    search_segments(searcher, on.query, &mut c)?;
    let res = c.merge_segment_results(n("size"), p["min"].parse().unwrap(), p["bycount"] == "1")?;
    assert_eq!(managed.total_count(), res.total_count());
    assert_eq!(managed.total_missing_count(), res.total_missing_count());
    assert_eq!(
        managed.facet_entries(0, n("size")),
        res.facet_entries(0, n("size"))
    );
    let mut b = format!(
        "total={} missing={}",
        res.total_count(),
        res.total_missing_count()
    );
    for e in res.facet_entries(n("offset"), n("limit")) {
        b.push_str(&format!(
            " {}:{}",
            String::from_utf8_lossy(&e.value),
            e.count
        ));
    }
    Ok(b)
}

/// The search a `kind` and its specs name.
pub fn run<'a>(
    searcher: &IndexSearcher<'_, 'a>,
    kind: &str,
    p: &Params<'_>,
    on: &Search<'_>,
) -> lucene_search::Result<String> {
    match kind {
        "gs" => with_selector!(p["sel"], |f| grouping_search(searcher, p, on, f)),
        "mgr" => with_selector!(p["sel"], |f| managers(searcher, p, on, f)),
        "block" => block(searcher, p, on),
        "facet" => facet(searcher, p, on),
        k => panic!("kind {k}"),
    }
}
