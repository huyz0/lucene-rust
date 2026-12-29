//! Rust side of Patterns.java: same line protocol, same index.
use lucene_aggs::bucket_aggs::{aggregate_tree, AggNode, AggResult, DateRounding, DateUnit, Globals, RoundingKind, TermsOrder};
use lucene_aggs::metric_aggs::{Source, ValueKind, NEED_ALL};
use lucene_search::collector::TotalHitsRelation;
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::index_searcher::IndexSearcher;
use lucene_search::multi_segment::search_boolean_query_multi_segment_maxscore_counting_split as search;
use lucene_search::query::{Clause, DisjunctionMaxQuery, FieldExistsQuery, FuzzyQuery, MatchAllDocsQuery, MultiPhraseQuery, PhraseQuery, PointsRangeQuery, PrefixQuery, SpanQuery};
use lucene_search::extended_query::{ExtendedQuery, SynonymQuery};
use lucene_search::intervals::{IntervalQuery, Intervals};
use lucene_search::spans::SpanNode;
use lucene_search::top_field::{search_sorted, SortField, SortType};
use lucene_search::{BooleanQuery, TermQuery};
use lucene_store::FsDirectory;
use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::time::Instant;

#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn dec(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' => {
                out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
                i += 2;
            }
            c => out.push(c),
        }
        i += 1;
    }
    out
}

fn words(s: &str) -> Vec<Vec<u8>> {
    s.split(',').map(dec).collect()
}

fn terms(field: &str, list: &str) -> Vec<Clause> {
    words(list).into_iter().map(|w| Clause::Term(TermQuery::new(field, w))).collect()
}

fn clause(spec: &str) -> Clause {
    let p: Vec<&str> = spec.split(':').collect();
    match p[1] {
        "all" => Clause::MatchAllDocs(MatchAllDocsQuery::new(i32::MAX)),
        "term" => Clause::Term(TermQuery::new(p[2], dec(p[3]))),
        "phrase" => Clause::Phrase(PhraseQuery::new(p[2], p[3].split(',').map(|w| dec(w)).collect::<Vec<_>>())),
        "sloppy" => Clause::Phrase(PhraseQuery::new(p[2], words(p[3])).with_slop(p[4].parse().unwrap())),
        "mphrase" => Clause::MultiPhrase(MultiPhraseQuery::new(p[2], p[3].split(',').map(|slot| slot.split('|').map(dec).collect()).collect::<Vec<Vec<Vec<u8>>>>())),
        "spannear" => Clause::Span(SpanQuery::span_near(words(p[3]).into_iter().map(|w| SpanQuery::span_term(p[2], w)), p[4].parse().unwrap(), p[5] == "ordered")),
        "spanor" => Clause::Span(SpanQuery::span_or(words(p[3]).into_iter().map(|w| SpanQuery::span_term(p[2], w)))),
        // An or of span nears, `a,b|b,c:slop:ordered`: as the core query, or
        // ("lazy") as OpenSearch's span clauses build it.
        "spannested" => Clause::Span(SpanQuery::span_or(p[3].split('|').map(|g| {
            SpanQuery::span_near(words(g).into_iter().map(|w| SpanQuery::span_term(p[2], w)), p[4].parse().unwrap(), p[5] == "ordered")
        }))),
        "spannestedlazy" => {
            let near = |g: &str| SpanNode::near(words(g).into_iter().map(|w| SpanNode::term(p[2], w)).collect(), p[4].parse().unwrap(), p[5] == "ordered").unwrap();
            Clause::Extended(Box::new(ExtendedQuery::Span(if p[3].contains('|') { SpanNode::or(p[3].split('|').map(near).collect()).unwrap() } else { near(p[3]) })))
        }
        "ivgap" => {
            let ordered = Intervals::ordered(words(p[3]).into_iter().map(Intervals::term).collect());
            let source = Intervals::maxgaps(p[4].parse().unwrap(), ordered).unwrap();
            Clause::Extended(Box::new(ExtendedQuery::Interval(IntervalQuery::new(p[2], source))))
        }
        "fuzzy" => Clause::Fuzzy(FuzzyQuery { field: p[2].into(), term: dec(p[3]), max_edits: 1, prefix_length: 0, transpositions: true, max_expansions: 50 }),
        "prefix" => Clause::Prefix(PrefixQuery::new(p[2], dec(p[3]))),
        "syn" => Clause::Extended(Box::new(ExtendedQuery::Synonym(SynonymQuery::new(p[2], p[3].split(',').map(|t| (dec(t), 1.0f32))).unwrap()))),
        "dmax" => Clause::DisjunctionMax(Box::new(DisjunctionMaxQuery::new(terms(p[2], p[3]), 0.0))),
        // Terms of which `msm` match, or an or of such groups: `a,b|c,d:msm`.
        "any" => {
            let group = |g: &str| Clause::Boolean(Box::new(BooleanQuery { minimum_should_match: p[4].parse().unwrap(), ..BooleanQuery::new().with_should(terms(p[2], g)) }));
            if p[3].contains('|') { Clause::Boolean(Box::new(BooleanQuery::new().with_should(p[3].split('|').map(group)))) } else { group(p[3]) }
        }
        "has" => Clause::Exists(FieldExistsQuery::new(p[2])),
        "range" => Clause::PointsRange(PointsRangeQuery::new(p[2], p[3].parse().unwrap(), p[4].parse().unwrap())),
        _ => panic!("{spec}"),
    }
}

fn query(specs: &[&str]) -> BooleanQuery {
    let mut q = BooleanQuery::default();
    for s in specs {
        let c = clause(s);
        match s.split(':').next().unwrap() {
            "must" => q.must.push(c),
            "filter" => q.filter.push(c),
            "should" => q.should.push(c),
            _ => q.must_not.push(c),
        }
    }
    q
}

fn main() {
    let index = std::env::args().nth(1).expect("index");
    let reader = DirectoryReader::open(&FsDirectory::open(index)).unwrap();
    // The Java driver searches with `setQueryCache(null)`; without the same
    // here, a repeated count is answered from our segment query cache.
    reader.disable_query_caching();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let segments = opened.as_open_segments();
    let readers = reader.segment_readers();
    let owned = reader.field_norms_by_field(&["body".to_string()]).unwrap();
    let norms: Vec<_> = owned.iter().map(Some).collect();
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let mut ords = HashMap::new();
    for f in ["kw", "kw2"] {
        ords.insert(f.to_string(), reader.global_ords(f).unwrap());
    }
    let globals = Globals::new(&ords);
    let slices = vec![(0..segments.len()).collect::<Vec<_>>()];
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut parts = line.split(" | ");
        let head: Vec<&str> = parts.next().unwrap().split_whitespace().collect();
        let count: usize = head[0].parse().unwrap();
        let top: usize = head[1].parse().unwrap();
        let limit: u64 = head[2].parse().unwrap();
        let q = searcher.rewrite(&query(&head[3..])).unwrap();
        let mode: Vec<&str> = parts.next().unwrap_or("score").split_whitespace().collect();
        let mut times = Vec::with_capacity(count);
        let out: String = match mode[0] {
            "score" => {
                let mut r = None;
                for _ in 0..count {
                    let t = Instant::now();
                    r = Some(std::hint::black_box(search(&segments, &q, &norms, top, limit).unwrap()));
                    times.push(t.elapsed().as_nanos());
                }
                let (hits, total) = r.unwrap();
                let mut s = format!("{} {}", total.value, if total.relation == TotalHitsRelation::EqualTo { "eq" } else { "gte" });
                for h in hits {
                    s += &format!(" {}:{}", h.doc_id, h.score);
                }
                s
            }
            "sort" => {
                let field = if mode[1].starts_with("kw") {
                    let mut f = SortField::numeric(mode[1], SortType::String, mode[2] == "desc");
                    f.ty = SortType::String;
                    f
                } else {
                    SortField::numeric(mode[1], SortType::Long, mode[2] == "desc")
                };
                let sort = [field];
                let after = (mode.len() > 3).then(|| {
                    let first = search_sorted(&segments, readers, &q, &norms, &sort, top, limit, None).unwrap();
                    first.hits.last().unwrap().clone()
                });
                let mut r = None;
                for _ in 0..count {
                    let t = Instant::now();
                    r = Some(std::hint::black_box(search_sorted(&segments, readers, &q, &norms, &sort, top, limit, after.as_ref()).unwrap()));
                    times.push(t.elapsed().as_nanos());
                }
                let r = r.unwrap();
                let mut s = format!("{} {}", r.total.value, if r.total.relation == TotalHitsRelation::EqualTo { "eq" } else { "gte" });
                for h in r.hits {
                    s += &format!(" {}", h.doc);
                }
                s
            }
            "count" => {
                let mut c = 0;
                for _ in 0..count {
                    let t = Instant::now();
                    c = std::hint::black_box(searcher.count(&q).unwrap());
                    times.push(t.elapsed().as_nanos());
                }
                format!("{c} eq")
            }
            "agg" => {
                let a = &mode[1..];
                let metric = |f: &str| AggNode::Metric { field: f.into(), missing: None, kind: ValueKind::Long, source: Source::DocValues, needs: NEED_ALL, script: None };
                let node = match a[0] {
                    "terms" => AggNode::Terms { field: a[1].into(), missing: None, accepted: None, shard_size: a[2].parse().unwrap(), order: TermsOrder::CountDesc, zero_buckets: false, subs: vec![] },
                    "datehist" => {
                        let iv: i64 = a[2].parse().unwrap();
                        let kind = if iv == 3_600_000 { RoundingKind::Unit(DateUnit::Hour) } else { RoundingKind::Interval(iv) };
                        AggNode::DateHistogram { field: a[1].into(), missing: None, rounding: DateRounding { kind, zone_ms: 0, region: None, offset: 0 }, hard_bounds: (None, None), script: None, subs: if a.len() > 3 { vec![metric(a[3])] } else { vec![] } }
                    }
                    "range" => {
                        let b: Vec<f64> = a[2..].iter().map(|x| x.parse::<i64>().unwrap() as f64).collect();
                        let mut ranges = vec![(f64::NEG_INFINITY, b[0])];
                        for w in b.windows(2) { ranges.push((w[0], w[1])); }
                        ranges.push((*b.last().unwrap(), f64::INFINITY));
                        AggNode::Range { field: a[1].into(), missing: None, kind: ValueKind::Long, ranges, script: None, subs: vec![] }
                    }
                    "stats" => metric(a[1]),
                    _ => panic!("agg {}", a[0]),
                };
                let nodes = [node];
                let mut r = None;
                for _ in 0..count {
                    let t = Instant::now();
                    r = Some(std::hint::black_box(aggregate_tree(&segments, readers, &q, &nodes, &globals, &slices, None).unwrap()));
                    times.push(t.elapsed().as_nanos());
                }
                let r = r.unwrap().remove(0).remove(0);
                let mut s = String::from("agg");
                match r {
                    AggResult::Terms { buckets, .. } => {
                        let mut b = buckets[0].1.clone();
                        b.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
                        for (k, c) in b.iter().take(a[2].parse().unwrap()) {
                            s += &format!(" {}={}", String::from_utf8_lossy(k), c);
                        }
                    }
                    AggResult::DateHistogram { buckets, subs } => {
                        let stats = match subs.first() { Some(AggResult::Metric(m)) => Some(m.clone()), _ => None };
                        for (i, (k, c)) in buckets[0].iter().enumerate() {
                            if *c == 0 { continue; }
                            s += &format!(" {k}={c}");
                            if let Some(m) = &stats { s += &format!("/{}/{}", m[i].min as i64, m[i].max as i64); }
                        }
                    }
                    AggResult::Fixed { docs, .. } => { for d in docs { s += &format!(" {d}"); } }
                    AggResult::Metric(m) => { let m = &m[0]; s += &format!(" {} {} {} {}", m.count, m.min as i64, m.max as i64, m.sum as i64); }
                    other => s += &format!(" {other:?}"),
                }
                s
            }
            m => panic!("mode {m}"),
        };
        print!("{out}\t");
        for t in times { print!(" {t}"); }
        println!();
        io::stdout().flush().unwrap();
    }
}
