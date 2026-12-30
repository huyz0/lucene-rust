//! Rust side of `../Confluence.java`: the same line protocol over the same
//! Java-written index (see `../run.py` for the protocol).
use lucene_aggs::bucket_aggs::{aggregate_tree, AggNode, AggResult, Globals, TermsOrder};
use lucene_search::collector::TotalHitsRelation;
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::extended_query::{DocAndScoreQuery, ExtendedQuery};
use lucene_search::index_searcher::IndexSearcher;
use lucene_search::knn_search::{knn_top_hits, KnnTarget};
use lucene_search::multi_segment::search_boolean_query_multi_segment_maxscore_counting_split as search;
use lucene_search::query::{
    Clause, DisjunctionMaxQuery, FuzzyQuery, PhraseQuery, PrefixQuery, TermInSetQuery,
};
use lucene_search::top_field::{search_sorted, SortField, SortType};
use lucene_search::{BooleanQuery, TermQuery};
use lucene_store::FsDirectory;
use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::time::Instant;

#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

const DIM: usize = 1024;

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

fn clause(spec: &str) -> Clause {
    let p: Vec<&str> = spec.split(':').collect();
    match p[1] {
        "term" => Clause::Term(TermQuery::new(p[2], dec(p[3]))),
        "tis" => Clause::TermInSet(TermInSetQuery::new(p[2], p[3].split(',').map(dec))),
        "prefix" => Clause::Prefix(PrefixQuery::new(p[2], dec(p[3]))),
        "fuzzy" => Clause::Fuzzy(FuzzyQuery {
            field: p[2].into(),
            term: dec(p[3]),
            max_edits: 2,
            prefix_length: 0,
            transpositions: true,
            max_expansions: 50,
        }),
        "phrase" => Clause::Phrase(
            PhraseQuery::new(p[2], p[4].split(',').map(dec)).with_slop(p[3].parse().unwrap()),
        ),
        "dmxor" => Clause::DisjunctionMax(Box::new(DisjunctionMaxQuery::new(
            p[2].split(',').map(|f| {
                let mut b = BooleanQuery::default();
                for t in p[3].split(',') {
                    b.should.push(Clause::Term(TermQuery::new(f, dec(t))));
                }
                Clause::Boolean(Box::new(b))
            }),
            p[4].parse().unwrap(),
        ))),
        _ => panic!("{spec}"),
    }
}

fn query(specs: &[&str], filters_only: bool) -> BooleanQuery {
    let mut q = BooleanQuery::default();
    for s in specs {
        let occ = s.split(':').next().unwrap();
        if filters_only && occ != "filter" {
            continue;
        }
        let c = clause(s);
        match occ {
            "must" => q.must.push(c),
            "filter" => q.filter.push(c),
            "should" => q.should.push(c),
            _ => q.must_not.push(c),
        }
    }
    q
}

fn hits(total: u64, relation: TotalHitsRelation, docs: impl Iterator<Item = (i32, f32)>) -> String {
    let mut s = format!(
        "{} {}",
        total,
        if relation == TotalHitsRelation::EqualTo {
            "eq"
        } else {
            "gte"
        }
    );
    for (d, sc) in docs {
        s += &format!(" {d}:{sc}");
    }
    s
}

fn main() {
    let mut args = std::env::args().skip(1);
    let index = args.next().expect("index dir");
    let corpus = args.next().expect("corpus dir");
    let raw = std::fs::read(std::path::Path::new(&corpus).join("qvec.f32")).unwrap();
    let qv: Vec<Vec<f32>> = raw
        .chunks_exact(DIM * 4)
        .map(|c| {
            c.chunks_exact(4)
                .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
                .collect()
        })
        .collect();
    let reader = DirectoryReader::open(&FsDirectory::open(index)).unwrap();
    let mut opened = reader.open_segments().unwrap();
    opened.open_points().unwrap();
    let segments = opened.as_open_segments();
    let readers = reader.segment_readers();
    let owned = reader
        .field_norms_by_field(&["title".to_string(), "body".to_string()])
        .unwrap();
    let norms: Vec<_> = owned.iter().map(Some).collect();
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let mut ords = HashMap::new();
    for f in ["space", "creator", "type"] {
        ords.insert(f.to_string(), reader.global_ords(f).unwrap());
    }
    let globals = Globals::new(&ords);
    let slices = vec![(0..segments.len()).collect::<Vec<_>>()];
    let doc_bases: Vec<i32> = segments.iter().map(|s| s.doc_base).collect();
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut parts = line.split(" | ");
        let head: Vec<&str> = parts.next().unwrap().split_whitespace().collect();
        let count: usize = head[0].parse().unwrap();
        let top: usize = head[1].parse().unwrap();
        let limit: u64 = head[2].parse().unwrap();
        let specs = &head[3..];
        let mode: Vec<&str> = parts.next().unwrap_or("score").split_whitespace().collect();
        let mut times = Vec::with_capacity(count);
        let mut out = String::new();
        let mut timed = |f: &mut dyn FnMut() -> String| {
            for _ in 0..count {
                let t = Instant::now();
                out = std::hint::black_box(f());
                times.push(t.elapsed().as_nanos());
            }
        };
        match mode[0] {
            "score" => {
                let q = searcher.rewrite(&query(specs, false)).unwrap();
                timed(&mut || {
                    let (h, total) = search(&segments, &q, &norms, top, limit).unwrap();
                    hits(
                        total.value,
                        total.relation,
                        h.iter().map(|h| (h.doc_id, h.score)),
                    )
                });
            }
            "count" => {
                let q = searcher.rewrite(&query(specs, false)).unwrap();
                timed(&mut || format!("{} eq", searcher.count(&q).unwrap()));
            }
            "sort" => {
                let q = searcher.rewrite(&query(specs, false)).unwrap();
                let mut f = SortField::numeric(mode[1], SortType::Long, mode[2] == "desc");
                if mode[1].ends_with("_kw") {
                    f.ty = SortType::String;
                }
                let sort = [f];
                timed(&mut || {
                    let r = search_sorted(&segments, readers, &q, &norms, &sort, top, limit, None)
                        .unwrap();
                    let mut s = format!(
                        "{} {}",
                        r.total.value,
                        if r.total.relation == TotalHitsRelation::EqualTo {
                            "eq"
                        } else {
                            "gte"
                        }
                    );
                    for h in r.hits {
                        s += &format!(" {}", h.doc);
                    }
                    s
                });
            }
            "terms" => {
                let q = searcher.rewrite(&query(specs, false)).unwrap();
                let size: usize = mode[2].parse().unwrap();
                let nodes = [AggNode::Terms {
                    field: mode[1].into(),
                    missing: None,
                    accepted: None,
                    shard_size: size,
                    order: TermsOrder::CountDesc,
                    zero_buckets: false,
                    subs: vec![],
                }];
                timed(&mut || {
                    let r = aggregate_tree(&segments, readers, &q, &nodes, &globals, &slices, None)
                        .unwrap()
                        .remove(0)
                        .remove(0);
                    let mut s = String::from("agg");
                    if let AggResult::Terms { buckets, .. } = r {
                        let mut b = buckets[0].1.clone();
                        b.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
                        for (k, c) in b.iter().take(size) {
                            s += &format!(" {}={}", String::from_utf8_lossy(k), c);
                        }
                    }
                    s
                });
            }
            "knn" | "hybrid" => {
                let k: usize = mode[1].parse().unwrap();
                let cand: usize = mode[2].parse().unwrap();
                let target = KnnTarget::Float(qv[mode[3].parse::<usize>().unwrap()].clone());
                let fq = query(specs, true);
                let filter = (!fq.filter.is_empty())
                    .then(|| Clause::Boolean(Box::new(searcher.rewrite(&fq).unwrap())));
                if mode[0] == "knn" {
                    timed(&mut || {
                        let h = knn_top_hits(&segments, "vec", &target, k, cand, filter.as_ref())
                            .unwrap();
                        hits(
                            h.len() as u64,
                            TotalHitsRelation::EqualTo,
                            h.iter().map(|h| (h.doc_id, h.score)),
                        )
                    });
                } else {
                    let mut text = BooleanQuery::default();
                    for s in specs.iter().filter(|s| !s.starts_with("filter:")) {
                        text.should.push(clause(s));
                    }
                    timed(&mut || {
                        // as Java's KnnFloatVectorQuery(cand) inside a bool: all `cand` hits, not cut to `k`
                        let h =
                            knn_top_hits(&segments, "vec", &target, cand, cand, filter.as_ref())
                                .unwrap();
                        let dsq = DocAndScoreQuery::new(
                            h.iter().map(|h| (h.doc_id, h.score)).collect(),
                            &doc_bases,
                        );
                        let mut b = BooleanQuery::default();
                        b.should.push(Clause::Boolean(Box::new(text.clone())));
                        b.should
                            .push(Clause::Extended(Box::new(ExtendedQuery::DocAndScore(dsq))));
                        b.filter = fq.filter.clone();
                        b.minimum_should_match = 1;
                        let q = searcher.rewrite(&b).unwrap();
                        let (h, total) = search(&segments, &q, &norms, top, limit).unwrap();
                        hits(
                            total.value,
                            total.relation,
                            h.iter().map(|h| (h.doc_id, h.score)),
                        )
                    });
                }
            }
            m => panic!("mode {m}"),
        }
        print!("{out}\t");
        for t in times {
            print!(" {t}");
        }
        println!();
        io::stdout().flush().unwrap();
    }
}
