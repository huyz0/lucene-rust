//! This port's half of the random query comparison: answers
//! `scripts/query-fuzz.py`'s searches over an index real Lucene wrote, in the
//! query grammar the fixture tests share (`lucene-search/tests/extended_grammar`),
//! with joins, geo, facets and grouping beside it.
//! `fixtures/src/QueryFuzz.java` is the other half and documents the requests.
//!
//! Lucene answers a search once. This port has several ways to run the same
//! search -- the one a search request takes, the searcher's, the collector's,
//! the sliced ones -- and each must give Lucene's answer, so a `run` answers
//! with a tab-separated `path=answer` for every one that serves the mode.
// Example code: see `docs/arithmetic-gate.md`'s "Test code" section.
#![allow(clippy::arithmetic_side_effects)]

#[path = "../../../lucene-search/tests/extended_grammar/mod.rs"]
mod extended_grammar;
mod facets;
mod geo;
#[path = "../../../lucene-grouping/tests/support/mod.rs"]
mod grouping;
mod joins;
#[allow(dead_code)]
#[path = "../../../lucene-search/tests/support/geo_shapes.rs"]
mod shapes;

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{BufRead as _, Write as _};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::Duration;

use extended_grammar::{query, sim, Ctx, Tokens};
use lucene_facet::taxonomy::directory::DirectoryTaxonomyReader;
use lucene_grouping::Sort;
use lucene_search::collector::{TopDocsCollector, TotalHits, TotalHitsRelation};
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::field_norms::FieldNorms;
use lucene_search::index_searcher::{Escalation, IndexSearcher};
use lucene_search::knn_recall::knn_top_hits_exact;
use lucene_search::knn_search::{knn_top_hits, KnnTarget};
use lucene_search::multi_segment::{
    search_boolean_query_multi_segment, search_boolean_query_multi_segment_maxscore_concurrent,
    search_boolean_query_multi_segment_maxscore_counting,
    search_boolean_query_multi_segment_maxscore_counting_split, OpenSegment,
};
use lucene_search::similarities::Similarity;
use lucene_search::top_field::{
    search_sorted_escalating, search_sorted_min_score, FieldDoc, Selector, SortField, SortType,
    TopFieldDocs,
};
use lucene_search::vector_query::{
    byte_vector_similarity_clause, filter_bitsets, float_vector_similarity_clause,
    knn_hits_to_clause, search_knn_byte_vector_query_multi_segment,
    search_knn_float_vector_query_multi_segment, ByteVectorSimilarityQuery,
    FloatVectorSimilarityQuery, KnnByteVectorQuery, KnnFloatVectorQuery, KnnSegment, VectorsInput,
};
use lucene_search::{BooleanQuery, Clause, ScoreDoc};
use lucene_store::FsDirectory;

type Norms<'s, 'a> = [Option<&'s HashMap<String, FieldNorms<'a>>>];

struct Open<'s, 'a> {
    reader: &'s DirectoryReader,
    segments: &'s [OpenSegment<'a>],
    norms: &'s Norms<'s, 'a>,
    /// The similarity, unless it is the default BM25; the segments hold it too.
    sim: Option<&'s dyn Similarity>,
    taxo: &'s DirectoryTaxonomyReader<'s>,
}

fn total(t: TotalHits) -> String {
    let relation = match t.relation {
        TotalHitsRelation::EqualTo => "eq",
        TotalHitsRelation::GreaterThanOrEqualTo => "gte",
    };
    format!("{} {relation}", t.value)
}

fn scored(total: &str, hits: &[ScoreDoc]) -> String {
    let mut out = total.to_string();
    for h in hits {
        write!(out, " {}:{:x}", h.doc_id, h.score.to_bits()).unwrap();
    }
    out
}

fn threshold(s: &str) -> u64 {
    // `Integer.MAX_VALUE`: count every hit.
    match s.parse().unwrap() {
        2_147_483_647 => u64::MAX,
        n => n,
    }
}

/// `QueryFuzz.sort`'s keys.
fn sort_keys(spec: &str) -> Vec<SortField> {
    spec.split(',')
        .map(|k| match k {
            "score" => SortField::score(),
            "score!" => SortField {
                reverse: true,
                ..SortField::score()
            },
            "doc" => SortField::doc(),
            _ if k.starts_with("geo:") => geo::sort(&k[4..]),
            _ if k.starts_with("join:") => joins::sort(&k[5..]),
            _ => {
                let p: Vec<&str> = k.split(':').collect();
                let (reverse, last) = (p[3] == "desc", p[4] == "last");
                let high = last != reverse;
                let bound = |lo: i64, hi: i64| if high { hi } else { lo };
                let (ty, missing) = match p[1] {
                    "string" => (SortType::String, i64::from(last)),
                    "long" => (SortType::Long, bound(i64::MIN, i64::MAX)),
                    "int" => (
                        SortType::Int,
                        bound(i64::from(i32::MIN), i64::from(i32::MAX)),
                    ),
                    "double" => (
                        SortType::Double,
                        lucene_util::numeric_utils::double_to_sortable_long(if high {
                            f64::INFINITY
                        } else {
                            f64::NEG_INFINITY
                        }),
                    ),
                    other => panic!("sort type {other}"),
                };
                SortField {
                    selector: if p[2] == "max" {
                        Selector::Max
                    } else {
                        Selector::Min
                    },
                    missing: if p[4] == "none" { 0 } else { missing },
                    ..SortField::numeric(p[0], ty, reverse)
                }
            }
        })
        .collect()
}

/// `QueryFuzz.sorted`, with the hits' scores when there are any.
fn sorted(keys: &[SortField], top: &TopFieldDocs, scores: Option<&[f32]>) -> String {
    let mut out = total(top.total);
    for (n, h) in top.hits.iter().enumerate() {
        write!(out, " {}", h.doc).unwrap();
        for (i, k) in keys.iter().enumerate() {
            let term = match (&k.ty, h.terms.get(i)) {
                (SortType::String, t) => Some(t.and_then(Option::as_ref)),
                (SortType::Custom(_), Some(t)) if is_term_key(k) => Some(t.as_ref()),
                _ => None,
            };
            match term {
                Some(Some(t)) => write!(out, ":s{}", String::from_utf8_lossy(t)).unwrap(),
                Some(None) => out.push_str(":n"),
                None => write!(out, ":{}", h.values[i]).unwrap(),
            }
        }
        if let Some(scores) = scores {
            write!(out, ":{:x}", canonical(scores[n])).unwrap();
        }
    }
    out
}

/// `Float.floatToIntBits`.
fn canonical(f: f32) -> u32 {
    if f.is_nan() {
        0x7fc0_0000
    } else {
        f.to_bits()
    }
}

/// Whether a custom key's values are terms: a parent sort by a string.
fn is_term_key(key: &SortField) -> bool {
    lucene_search::top_field::custom_comparator(
        match key.ty {
            SortType::Custom(id) => id,
            _ => return false,
        },
        key,
        1,
    )
    .is_ok_and(|c| c.values_are_bytes())
}

/// One path's answer; a panic or an error is an answer that starts with `!`.
fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| p.downcast_ref::<&str>().copied())
        .unwrap_or("?")
        .replace(['\t', '\n'], " ")
}

fn answer(out: &mut String, path: &str, run: impl FnOnce() -> lucene_search::Result<String>) {
    let text = match catch_unwind(AssertUnwindSafe(run)) {
        Ok(Ok(s)) => s,
        Ok(Err(e)) => format!("!{e}"),
        Err(p) => format!("!panic {}", panic_text(&*p)),
    };
    // A search request arrives rewritten: a path that takes the query as it
    // comes does not serve a span wildcard, and says so.
    if text.contains("Rewrite first!") {
        return;
    }
    let text = text.replace(['\t', '\n'], " ");
    if !out.is_empty() {
        out.push('\t');
    }
    write!(out, "{path}={text}").unwrap();
}

/// Contiguous halves, as a concurrent search's slices.
fn halves(n: usize) -> Vec<Vec<usize>> {
    let mid = n.div_ceil(2);
    vec![(0..mid).collect(), (mid..n).collect()]
}

/// A vector field's numbers: `vec` holds floats, `bvec` bytes.
fn target(field: &str, s: &str) -> KnnTarget {
    let parts = s.split(',');
    match field {
        "vec" => KnnTarget::Float(parts.map(|x| x.parse().unwrap()).collect()),
        _ => KnnTarget::Byte(parts.map(|x| x.parse::<i8>().unwrap() as u8).collect()),
    }
}

/// `KQ` and `VQ`, rewritten to the hits they stand for as `rewrite` does.
fn vector_clause(
    o: &Open<'_, '_>,
    op: &str,
    field: &str,
    arg: &str,
    filter: Option<&Clause>,
) -> lucene_search::Result<Clause> {
    // `AbstractKnnVectorQuery.rewrite` rewrites its filter before it runs it.
    let filters = filter
        .map(|f| {
            let q = BooleanQuery::new().with_must([f.clone()]);
            let q = IndexSearcher::new(o.segments, o.norms)?.rewrite(&q)?;
            filter_bitsets(o.segments, &Clause::Boolean(Box::new(q)))
        })
        .transpose()?;
    let mut segments = Vec::new();
    for (i, seg) in o.reader.segment_readers().iter().enumerate() {
        let infos = seg.field_infos();
        let Some(info) = infos.field_by_name(field) else {
            continue;
        };
        let Some((flat, graph)) = seg.knn_vectors_for(info.number)? else {
            continue;
        };
        segments.push(KnnSegment {
            vectors: VectorsInput {
                flat,
                hnsw: graph.map(Into::into),
                field_infos: infos,
                live_docs: seg.live_docs(),
                filter: filters.as_ref().map(|f| &f[i]),
                max_doc: seg.max_doc,
            },
            doc_base: seg.doc_base,
        });
    }
    let (n, vector) = arg.split_once(':').unwrap();
    Ok(match (op, target(field, vector)) {
        ("KQ", KnnTarget::Float(v)) => {
            let q = KnnFloatVectorQuery::new(field, v, n.parse().unwrap())?;
            let hits = search_knn_float_vector_query_multi_segment(&segments, &q)?;
            knn_hits_to_clause(&segments, &hits)
        }
        ("KQ", KnnTarget::Byte(v)) => {
            let q = KnnByteVectorQuery::new(field, v, n.parse().unwrap())?;
            let hits = search_knn_byte_vector_query_multi_segment(&segments, &q)?;
            knn_hits_to_clause(&segments, &hits)
        }
        (_, KnnTarget::Float(v)) => {
            let q = FloatVectorSimilarityQuery::new(field, v, n.parse().unwrap(), 0.5)?;
            float_vector_similarity_clause(&segments, &q)?
        }
        (_, KnnTarget::Byte(v)) => {
            let q = ByteVectorSimilarityQuery::new(field, v, n.parse().unwrap(), 0.5)?;
            byte_vector_similarity_clause(&segments, &q)?
        }
    })
}

fn run(o: &Open<'_, '_>, mode: &str, text: &str) -> String {
    let knn = |op: &str, field: &str, arg: &str, filter: Option<Clause>| {
        Some(vector_clause(o, op, field, arg, filter.as_ref()).unwrap())
    };
    let mut searcher = IndexSearcher::new(o.segments, o.norms).unwrap();
    if let Some(sim) = o.sim {
        searcher.set_similarity(sim);
    }
    let more = |op: &str, tok: &mut Tokens<'_>, ctx: &Ctx<'_>| match op {
        "GQ" => Some(geo::clause(tok.next().unwrap())),
        "FR" => facets::range(tok, ctx),
        _ => joins::clause(op, tok, ctx, &searcher),
    };
    let ctx = Ctx {
        knn: &knn,
        more: &more,
    };
    let q = query(text, &ctx).expect("a query of the grammar");
    let (mode, fast) = mode.split_once(" | ").unwrap_or((mode, ""));
    let fast = (!fast.is_empty()).then(|| query(fast, &ctx).expect("a query of the grammar"));
    let m: Vec<&str> = mode.split(' ').collect();
    let mut out = String::new();
    match m[0] {
        "count" => count(o, &searcher, &q, &mut out),
        "top" => top(
            o,
            &searcher,
            &q,
            m[1].parse().unwrap(),
            threshold(m[2]),
            &mut out,
        ),
        "page" => {
            let (n, limit) = (m[1].parse().unwrap(), threshold(m[2]));
            answer(&mut out, "collector", || {
                let mut first = TopDocsCollector::with_total_hits_threshold(n, limit);
                searcher.search_collector(&q, &mut first)?;
                let Some(&last) = first.top_docs().last() else {
                    return Ok("0 eq".into());
                };
                let mut c = TopDocsCollector::with_total_hits_threshold(n, limit).with_after(last);
                searcher.search_collector(&q, &mut c)?;
                Ok(scored(&total(c.total_hits()), c.top_docs()))
            });
        }
        "sort" => sort(o, &q, &m, &mut out),
        "exact" => {
            let (field, n, target) = (m[1], m[2].parse().unwrap(), target(m[1], m[3]));
            let filter = (text != "ALL").then(|| Clause::Boolean(Box::new(q)));
            let hits = |hits: Vec<ScoreDoc>| scored(&format!("{} eq", hits.len()), &hits);
            answer(&mut out, "exact", || {
                knn_top_hits_exact(o.segments, field, &target, n, filter.as_ref(), None).map(hits)
            });
            // The search a request runs, by the graph: judged by its recall.
            answer(&mut out, "recall", || {
                knn_top_hits(o.segments, field, &target, n, n, filter.as_ref()).map(hits)
            });
        }
        "facet" => facets::run(o, &searcher, o.taxo, &m, fast, &q, &mut out),
        "group" => group(&mut searcher, o, &m, &q, &mut out),
        "nearest" => answer(&mut out, "nearest", || geo::nearest(o.segments, &m)),
        other => panic!("mode {other}"),
    }
    out
}

/// `FuzzGrouping`.
fn group<'a>(
    searcher: &mut IndexSearcher<'_, 'a>,
    o: &Open<'_, 'a>,
    m: &[&str],
    q: &BooleanQuery,
    out: &mut String,
) {
    let p = grouping::params(m[2]);
    if p.get("sliced").is_some_and(|s| *s == "1") {
        let every_other = |first| (first..o.segments.len()).step_by(2).collect();
        let slices = (0..o.segments.len().min(2)).map(every_other).collect();
        searcher.set_slices(slices).unwrap();
    }
    let on = grouping::Search {
        query: q,
        sort: &|s| match s {
            "REL" => Sort::relevance(),
            "IDX" => Sort::index_order(),
            _ => Sort::new(sort_keys(s)),
        },
        last: &joins::kind("parent"),
    };
    answer(out, "grouping", || grouping::run(searcher, m[1], &p, &on));
}

fn count(o: &Open<'_, '_>, searcher: &IndexSearcher<'_, '_>, q: &BooleanQuery, out: &mut String) {
    answer(out, "searcher", || Ok(format!("{} eq", searcher.count(q)?)));
    answer(out, "request", || {
        let global = lucene_search::count_preparation(o.segments, q)?;
        let mut n = 0;
        for seg in o.segments {
            n += lucene_search::count_boolean_query_segment_with(seg, q, global.as_ref())?;
        }
        Ok(format!("{n} eq"))
    });
    // What a k-NN filter or a filter aggregation reads: the documents
    // themselves, deleted ones included or not.
    answer(out, "filter", || {
        let bits = filter_bitsets(o.segments, &Clause::Boolean(Box::new(q.clone())))?;
        let mut n = 0;
        for (seg, bits) in o.segments.iter().zip(&bits) {
            for doc in 0..bits.len() {
                let live = seg.live_docs.is_none_or(|l| l.get(doc));
                n += usize::from(live && bits.get(doc));
            }
        }
        Ok(format!("{n} eq"))
    });
}

fn top(
    o: &Open<'_, '_>,
    searcher: &IndexSearcher<'_, '_>,
    q: &BooleanQuery,
    n: usize,
    limit: u64,
    out: &mut String,
) {
    answer(out, "collector", || {
        let mut c = TopDocsCollector::with_total_hits_threshold(n, limit);
        searcher.search_collector(q, &mut c)?;
        Ok(scored(&total(c.total_hits()), c.top_docs()))
    });
    answer(out, "request", || {
        let (hits, t) = search_boolean_query_multi_segment_maxscore_counting_split(
            o.segments, q, o.norms, n, limit,
        )?;
        Ok(scored(&total(t), &hits))
    });
    answer(out, "rewritten", || {
        let (hits, t) = search_boolean_query_multi_segment_maxscore_counting_split(
            o.segments,
            &searcher.rewrite(q)?,
            o.norms,
            n,
            limit,
        )?;
        Ok(scored(&total(t), &hits))
    });
    answer(out, "counting", || {
        let (hits, t) =
            search_boolean_query_multi_segment_maxscore_counting(o.segments, q, o.norms, n, limit)?;
        Ok(scored(&total(t), &hits))
    });
    // These two return no total.
    answer(out, "exhaustive", || {
        let hits = search_boolean_query_multi_segment(o.segments, q, o.norms, n)?;
        Ok(scored("- -", &hits))
    });
    answer(out, "concurrent", || {
        let hits =
            search_boolean_query_multi_segment_maxscore_concurrent(o.segments, q, o.norms, n)?;
        Ok(scored("- -", &hits))
    });
}

fn sort(o: &Open<'_, '_>, q: &BooleanQuery, m: &[&str], out: &mut String) {
    let keys = sort_keys(m[1]);
    let (n, limit) = (m[2].parse().unwrap(), threshold(m[3]));
    let readers = o.reader.segment_readers();
    let request = |after: Option<&FieldDoc>, slices: &[Vec<usize>]| {
        search_sorted_min_score(
            o.segments, readers, q, o.norms, &keys, n, limit, after, false, slices, None,
        )
        .map_err(|e| lucene_search::Error::IllegalArgument(e.to_string()))
    };
    let cursor = || -> lucene_search::Result<Option<FieldDoc>> {
        let mut last = request(None, &[])?.hits.pop();
        if m[4] == "values" {
            if let Some(d) = &mut last {
                d.doc = i32::MAX;
            }
        }
        Ok(last)
    };
    let mut path = |name: &str, run: &dyn Fn(Option<&FieldDoc>) -> _| {
        answer(out, name, || {
            if m[4] == "first" {
                return Ok(sorted(&keys, &run(None)?, None));
            }
            match cursor()? {
                None => Ok("0 eq".into()),
                Some(after) => Ok(sorted(&keys, &run(Some(&after))?, None)),
            }
        });
    };
    path("request", &|after| request(after, &[]));
    if o.segments.len() > 1 {
        path("sliced", &|after| request(after, &halves(o.segments.len())));
        path("escalating", &|after| {
            let escalation = Escalation {
                after: Duration::ZERO,
                min_left: Duration::ZERO,
                slices: || 2,
                step: 1,
            };
            search_sorted_escalating(
                o.segments,
                readers,
                q,
                o.norms,
                &keys,
                (n, limit),
                after,
                None,
                escalation,
            )
            .map_err(|e| lucene_search::Error::IllegalArgument(e.to_string()))
        });
    }
}

/// Answers `run` requests over one index until another is opened.
fn serve(dir: &str, sim_name: &str, lines: &mut impl Iterator<Item = String>) -> Option<String> {
    let reader = DirectoryReader::open(&FsDirectory::open(dir)).unwrap();
    // Lucene's searcher runs without a query cache; ours would answer one
    // path from what another left.
    reader.disable_query_caching();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let similarity = sim(sim_name);
    let sim = (sim_name != "bm25").then_some(similarity.as_ref());
    let mut segments = opened.as_open_segments();
    for s in &mut segments {
        s.similarity = sim;
    }
    let fields = ["body", "title", "freq", "kw", "tag", "id", "kind"].map(str::to_string);
    let owned = reader.field_norms_by_field(&fields).unwrap();
    let norms: Vec<_> = owned.iter().map(Some).collect();
    let taxo_dir = FsDirectory::open(format!("{dir}-taxo"));
    let taxo = DirectoryTaxonomyReader::open(&taxo_dir).unwrap();
    let open = Open {
        reader: &reader,
        segments: &segments,
        norms: &norms,
        sim,
        taxo: &taxo,
    };
    reply(&format!("ok {} {}", segments.len(), reader.num_docs()));
    for line in lines {
        let c: Vec<&str> = line.splitn(3, '\t').collect();
        if c[0] != "run" {
            return Some(line);
        }
        // Only a query that was not built panics out here: each path answers
        // for its own.
        let out = catch_unwind(AssertUnwindSafe(|| run(&open, c[1], c[2])))
            .unwrap_or_else(|p| format!("all=!panic {}", panic_text(&*p)));
        reply(&out);
    }
    None
}

fn reply(s: &str) {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{s}").unwrap();
    out.flush().unwrap();
}

fn main() {
    // A panic is a path's answer, not noise on standard error.
    std::panic::set_hook(Box::new(|_| {}));
    let mut lines = std::io::stdin().lock().lines().map(Result::unwrap);
    let mut next = lines.next();
    while let Some(line) = next {
        let c: Vec<&str> = line.splitn(3, '\t').collect();
        assert_eq!(c[0], "open", "{line}");
        next = serve(c[1], c[2], &mut lines);
    }
}
