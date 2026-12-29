//! `FuzzFacets`' modes and range query.

use std::sync::LazyLock;

use lucene_facet::range::{DoubleRange, DoubleRangeFacetCounts, LongRange, LongRangeFacetCounts};
use lucene_facet::taxonomy::directory::DirectoryTaxonomyReader;
use lucene_facet::taxonomy::{
    AssociationAggregationFunction, FastTaxonomyFacetCounts, TaxonomyFacetFloatAssociations,
    TaxonomyFacetIntAssociations,
};
use lucene_facet::{
    ConcurrentSortedSetDocValuesFacetCounts, DefaultSortedSetDocValuesReaderState, DrillDownQuery,
    DrillSideways, DrillSidewaysResult, FacetResult, FacetValue, Facets, FacetsCollector,
    FacetsCollectorManager, FacetsConfig, LongValueFacetCounts, StringDocValuesReaderState,
    StringValueFacetCounts,
};
use lucene_search::index_searcher::IndexSearcher;
use lucene_search::reader::{DocIdSetIterator, NO_MORE_DOCS};
use lucene_search::values_source::{self, ValuesContext};
use lucene_search::{BooleanQuery, Clause, Result};

use super::extended_grammar::{parse, Ctx, Tokens};
use super::{answer, scored, sort_keys, sorted, total, Open};

pub static CONFIG: LazyLock<FacetsConfig> = LazyLock::new(|| {
    let mut c = FacetsConfig::new();
    for d in ["A", "SA"] {
        c.set_hierarchical(d, true);
    }
    for d in ["A", "M", "SA", "SM", "IA", "FA"] {
        c.set_multi_valued(d, true);
    }
    for d in ["M", "SM"] {
        c.set_require_dim_count(d, true);
    }
    for d in ["SA", "SB", "SM"] {
        c.set_index_field_name(d, "$ss");
    }
    c.set_index_field_name("IA", "$ia");
    c.set_index_field_name("FA", "$fa");
    c
});

// ---------------------------------------------------------------- answers

fn number(v: FacetValue) -> String {
    match v {
        FacetValue::Int(i) => format!("i{i}"),
        FacetValue::Float(f) => format!("f{:x}", f.to_bits()),
    }
}

/// `GenValueFacets.res`.
fn result(r: Option<FacetResult>, sort_children: bool) -> String {
    let Some(r) = r else {
        return "null".into();
    };
    let mut children: Vec<String> = r
        .label_values
        .iter()
        .map(|l| format!("{}={}={}", l.label, number(l.value), l.count))
        .collect();
    if sort_children {
        children.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    }
    format!(
        "{}|{}|{}|{}|{}",
        r.dim,
        r.path.join("/"),
        number(r.value),
        r.child_count,
        children.join(",")
    )
}

fn list(l: Vec<FacetResult>) -> String {
    l.into_iter()
        .map(|r| result(Some(r), false))
        .collect::<Vec<_>>()
        .join(";")
}

/// `GenDrillDown.digest`.
fn digest(fc: &FacetsCollector<'_>) -> String {
    let mut segments: Vec<_> = fc.matching_docs().iter().collect();
    segments.sort_by_key(|m| m.context.doc_base);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let (mut hits, mut n) = (0i64, 0i64);
    for m in segments {
        hits += i64::from(m.total_hits);
        let mut it = m.bits.iterator();
        let mut d = it.next_doc().unwrap();
        while d != NO_MORE_DOCS {
            h ^= i64::from(m.context.doc_base + d) as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
            n += 1;
            d = it.next_doc().unwrap();
        }
    }
    assert_eq!(n, hits, "bits != totalHits");
    format!("{hits}:{h:x}")
}

/// `FuzzFacets.probe`.
fn probe(f: &dyn Facets, ordered: bool, dims: &[&str]) -> String {
    let mut out = Vec::new();
    let mut put = |r: Result<String>| out.push(r.unwrap_or_else(|_| "!".into()));
    put(f.get_all_dims(3).map(list));
    put(f.get_top_dims(2, 2).map(list));
    for d in dims {
        let one = |sort: bool| move |r| result(r, sort);
        let top = f.get_top_children(2, d, &[]);
        let label = match &top {
            Ok(Some(r)) if !r.label_values.is_empty() => r.label_values[0].label.clone(),
            _ => "zz".into(),
        };
        put(top.map(one(false)));
        put(f.get_top_children(1000, d, &[]).map(one(false)));
        put(f.get_all_children(d, &[]).map(one(!ordered)));
        put(f.get_specific_value(d, &[&label]).map(number));
        put(f.get_top_children(3, d, &[&label]).map(one(false)));
        put(f.get_all_children(d, &[&label]).map(one(!ordered)));
    }
    out.join(" ")
}

// ---------------------------------------------------------------- queries

fn long_range(r: &str) -> LongRange {
    let p: Vec<&str> = r.split(':').collect();
    LongRange::new(
        r,
        p[0].parse().unwrap(),
        p[2] == "1",
        p[1].parse().unwrap(),
        p[3] == "1",
    )
    .unwrap()
}

fn double_range(r: &str) -> DoubleRange {
    let p: Vec<&str> = r.split(':').collect();
    DoubleRange::new(
        r,
        p[0].parse().unwrap(),
        p[2] == "1",
        p[1].parse().unwrap(),
        p[3] == "1",
    )
    .unwrap()
}

/// `FuzzFacets.range`.
pub fn range(tok: &mut Tokens<'_>, ctx: &Ctx<'_>) -> Option<Clause> {
    let mut next = || *tok.next().unwrap();
    let (longs, field, range, filtered) = (next() == "long", next(), next(), next() != "0");
    let fast = if filtered {
        Some(BooleanQuery::new().with_must([parse(tok, ctx)?]))
    } else {
        None
    };
    Some(if longs {
        long_range(range)
            .get_query(fast, values_source::long_from_long_field(field))
            .clause()
    } else {
        double_range(range)
            .get_query(fast, values_source::from_double_field(field))
            .clause()
    })
}

/// `FuzzFacets.drillDown`, and its dims in order.
fn drill_down<'s>(
    base: &BooleanQuery,
    steps: &'s str,
) -> Result<(DrillDownQuery<'static>, Vec<&'s str>)> {
    let mut q = DrillDownQuery::with_base(&CONFIG, Clause::Boolean(Box::new(base.clone())));
    let mut dims = Vec::new();
    for step in steps.split(';') {
        let path: Vec<&str> = step.split('/').collect();
        q.add(path[0], &path[1..])?;
        if !dims.contains(&path[0]) {
            dims.push(path[0]);
        }
    }
    Ok((q, dims))
}

// ---------------------------------------------------------------- modes

fn function(s: &str) -> AssociationAggregationFunction {
    match s {
        "sum" => AssociationAggregationFunction::Sum,
        _ => AssociationAggregationFunction::Max,
    }
}

/// `facet ..`: `fast` is the query after the mode's bar.
pub fn run<'a>(
    o: &Open<'_, 'a>,
    searcher: &IndexSearcher<'_, 'a>,
    taxo: &DirectoryTaxonomyReader<'_>,
    m: &[&str],
    fast: Option<BooleanQuery>,
    q: &BooleanQuery,
    out: &mut String,
) {
    match m[1] {
        "sideways" | "sidesort" => {
            return answer(out, "facets", || sideways(o, searcher, taxo, m, q))
        }
        "sorted" => {
            return answer(out, "facets", || {
                let keys = sort_keys(m[4]);
                let r = FacetsCollectorManager::search_sorted(
                    searcher,
                    q,
                    m[3].parse().unwrap(),
                    &keys,
                    m[2] == "1",
                    &FacetsCollectorManager::new(false),
                )?;
                let hits = sorted(&keys, &r.top_docs, Some(&r.scores));
                Ok(format!("{hits} {}", digest(&r.facets_collector)))
            });
        }
        _ => {}
    }
    answer(out, "facets", || {
        let fc = FacetsCollectorManager::new(m[1] == "tscore").collect(searcher, q)?;
        let hits = digest(&fc);
        let facets = counts(o, searcher, taxo, m, fast.clone(), &fc)?;
        Ok(format!("{hits} {facets}"))
    });
}

const SORTED_SET_DIMS: [&str; 4] = ["SA", "SB", "SM", "A"];

fn counts(
    o: &Open<'_, '_>,
    searcher: &IndexSearcher<'_, '_>,
    taxo: &DirectoryTaxonomyReader<'_>,
    m: &[&str],
    fast: Option<BooleanQuery>,
    fc: &FacetsCollector<'_>,
) -> Result<String> {
    let config: &FacetsConfig = &CONFIG;
    Ok(match m[1] {
        "taxo" => probe(
            &FastTaxonomyFacetCounts::new(taxo, config, fc)?,
            false,
            &["A", "B", "M", "SB"],
        ),
        "iassoc" => probe(
            &TaxonomyFacetIntAssociations::with_field("$ia", taxo, config, fc, function(m[2]))?,
            false,
            &["IA"],
        ),
        "fassoc" => probe(
            &TaxonomyFacetFloatAssociations::with_field("$fa", taxo, config, fc, function(m[2]))?,
            false,
            &["FA"],
        ),
        "tscore" => probe(
            &TaxonomyFacetFloatAssociations::with_values_source(
                taxo,
                config,
                fc,
                function(m[2]),
                values_source::scores().as_ref(),
                &ValuesContext::new(searcher),
            )?,
            false,
            &["A", "B", "M"],
        ),
        "ss" => {
            let state = state(o)?;
            let f = lucene_facet::SortedSetDocValuesFacetCounts::with_hits(&state, fc)?;
            probe(&f, false, &SORTED_SET_DIMS)
        }
        "css" => {
            let state = state(o)?;
            let f = ConcurrentSortedSetDocValuesFacetCounts::with_hits(&state, fc)?;
            probe(&f, false, &SORTED_SET_DIMS)
        }
        "long" => probe(&LongValueFacetCounts::new(m[2], fc)?, false, &[m[2]]),
        "str" => {
            let state = StringDocValuesReaderState::new(o.reader, m[2])?;
            let f = StringValueFacetCounts::with_hits(&state, fc)?;
            probe(&f, false, &[m[2]])
        }
        "lrange" => {
            let ranges: Vec<LongRange> = m[3].split(';').map(long_range).collect();
            let f = LongRangeFacetCounts::with_fast_match(m[2], Some(searcher), fc, fast, &ranges)?;
            probe(&f, true, &[m[2]])
        }
        "drange" => {
            let ranges: Vec<DoubleRange> = m[3].split(';').map(double_range).collect();
            let f =
                DoubleRangeFacetCounts::with_fast_match(m[2], Some(searcher), fc, fast, &ranges)?;
            probe(&f, true, &[m[2]])
        }
        other => panic!("facets {other}"),
    })
}

fn state<'r>(o: &Open<'r, '_>) -> Result<DefaultSortedSetDocValuesReaderState<'r>> {
    DefaultSortedSetDocValuesReaderState::with_field(o.reader, "$ss", &CONFIG)
}

fn after_hits<R>(r: &DrillSidewaysResult<'_, '_, R>, dims: &[&str]) -> String {
    let sideways = match (&r.drill_sideways_dims, &r.drill_sideways_facets_collector) {
        (Some(dims), Some(fcs)) => dims
            .iter()
            .zip(fcs)
            .map(|(d, fc)| format!("{d}={}", digest(fc)))
            .collect::<Vec<_>>()
            .join(";"),
        _ => "-".into(),
    };
    format!(
        "{} {sideways} {}",
        digest(&r.drill_down_facets_collector),
        probe(&r.facets, false, dims)
    )
}

fn sideways<'a>(
    o: &Open<'_, 'a>,
    searcher: &IndexSearcher<'_, 'a>,
    taxo: &DirectoryTaxonomyReader<'_>,
    m: &[&str],
    q: &BooleanQuery,
) -> Result<String> {
    let state;
    let mut ds = if m[2] == "taxo" {
        DrillSideways::new(searcher, &CONFIG, taxo)
    } else {
        state = self::state(o)?;
        DrillSideways::with_state(searcher, &CONFIG, &state)
    };
    match m[3] {
        "conc" => ds = ds.with_executor(),
        "atonce" => ds = ds.with_score_sub_docs_at_once(true),
        _ => {}
    }
    let n = m[4].parse().unwrap();
    let (dd, dims) = drill_down(q, m[m.len() - 1])?;
    if m[1] == "sidesort" {
        let keys = sort_keys(m[5]);
        let r = ds.search_sorted(&dd, None, None, n, &keys, m[3] == "1")?;
        let hits = sorted(&keys, &r.hits.0, Some(&r.hits.1));
        return Ok(format!("{hits} {}", after_hits(&r, &dims)));
    }
    let r = ds.search(&dd, n)?;
    let hits: Vec<_> = r
        .hits
        .score_docs
        .iter()
        .map(|h| lucene_search::ScoreDoc {
            doc_id: h.doc,
            score: h.score,
        })
        .collect();
    let hits = scored(&total(r.hits.total_hits), &hits);
    Ok(format!("{hits} {}", after_hits(&r, &dims)))
}
