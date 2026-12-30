//! lucene-rust side of the performance gate.
//!
//! Reads a Java-written index and a query file, runs each query, and emits one
//! TSV line per query. The Java runner (`benchmarks/java-runner`) emits the
//! identical schema so `scripts/bench-compare.sh` can join them.
//!
//! Output columns:
//!   id  hits  topdocs  qps  p50_us  p95_us  p99_us
//!
//! `hits` and `topdocs` exist so the comparison can cross-check recall before
//! it compares timings: if the two engines disagree on what matched, the
//! timings are measuring different work and mean nothing.

use std::collections::HashMap;
use std::time::Instant;

use lucene_codecs::norms;
use lucene_search::collector::ScoringCollector;
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::field_norms::FieldNorms;
use lucene_search::query::{BooleanQuery, Clause, PhraseQuery, TermQuery};
use lucene_search::{
    search_boolean_query_multi_segment, search_boolean_query_multi_segment_maxscore,
    search_term_query_multi_segment,
};
use lucene_store::MmapDirectory;

mod sexpr;

const TOP_N: usize = 50;

/// `TopScoreDocCollector`'s default `totalHitsThreshold`: the hit count is
/// exact up to here and a lower bound past it.
const TOTAL_HITS_THRESHOLD: usize = 1000;

/// One query from the checked-in query file.
struct Query {
    id: String,
    kind: String,
    field: String,
    args: Vec<String>,
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 5 {
        eprintln!("usage: bench-runner <index-dir> <queries.tsv> <warmup_ms> <measure_ms>");
        std::process::exit(2);
    }
    let (dir_path, queries_path) = (&a[1], &a[2]);
    // Time-boxed, not count-based. A fixed iteration count cannot serve both a
    // 5us query and a 15s one: low enough for the slow query leaves the JVM's
    // JIT cold on the fast ones, which biases exactly the queries where Rust
    // wins. Time-boxing gives every query the same warmup *duration*.
    let warmup_ms: u128 = a[3].parse().expect("warmup_ms");
    let measure_ms: u128 = a[4].parse().expect("measure_ms");
    let negative_control: u32 = std::env::var("BENCH_NEGATIVE_CONTROL")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1)
        .max(1);

    // `BENCH_NO_QUERY_CACHE=1`: no cached sets, as a Lucene `IndexSearcher`
    // run with `setQueryCache(null)`, so a repeated query does its work each
    // time.
    if std::env::var("BENCH_NO_QUERY_CACHE").is_ok() {
        lucene_search::query_cache_budget::set_node_budget(0);
    }
    let queries = load_queries(queries_path);
    let dir = MmapDirectory::open(dir_path.clone());
    let reader = DirectoryReader::open(&dir).expect("open index");
    let mut opened = reader.open_segments().expect("open segments");
    // Points for the `sexpr` kind's `(r FIELD MIN MAX)`, opened once like
    // every other per-segment reader here.
    opened.open_points().expect("open points");
    let segments = opened.as_open_segments();

    // Norms, wired per segment. DirectoryReader does not load these itself, so the runner reads .nvm/.nvd directly -- without them
    // BM25 loses length normalization and would not match Lucene's scores.
    let norms_by_seg = load_norms(dir_path, &reader, &segments);
    let bool_norms: Vec<Option<&HashMap<String, FieldNorms<'_>>>> =
        norms_by_seg.iter().map(|m| m.as_ref()).collect();
    // Points readers, opened once like every other per-segment reader here --
    // Java's `IndexSearcher` holds its `PointValues` open across queries, and
    // reopening (re-parsing `.kdm` and the packed `.kdi` index) inside the
    // timed loop charged q28 for work Lucene never repeats.
    let points_readers: Vec<_> = reader
        .segment_readers()
        .iter()
        .map(|r| {
            r.points_files().map(|(kdm, kdi, kdd)| {
                lucene_codecs::points::open(kdm, kdi, kdd, &r.segment_id(), "")
                    .expect("open points")
            })
        })
        .collect();

    if std::env::var("BENCH_DUMP_STATS").is_ok() {
        // Per-segment collection statistics, to show how far this port's
        // per-segment idf drifts from Lucene's global one.
        let mut tot_df = 0i64;
        let mut tot_dc = 0i64;
        for (i, seg) in segments.iter().enumerate() {
            if let Some(ft) = seg.fields.field("body") {
                let df = ft.seek_exact(b"t0").map(|s| s.doc_freq).unwrap_or(0) as i64;
                let dc = ft.doc_count as i64;
                tot_df += df;
                tot_dc += dc;
                let idf = ((dc as f64 - df as f64 + 0.5) / (df as f64 + 0.5) + 1.0).ln();
                eprintln!("  seg {i:>2}: docCount={dc:>9} docFreq(t0)={df:>9} idf={idf:.6}");
            }
        }
        let gidf = ((tot_dc as f64 - tot_df as f64 + 0.5) / (tot_df as f64 + 0.5) + 1.0).ln();
        eprintln!(
            "  GLOBAL: docCount={tot_dc} docFreq={tot_df} idf={gidf:.6}  <- what Lucene uses"
        );
        return;
    }
    println!("id\thits\ttop1doc\ttop1score\ttopset\tqps\tp50_us\tp95_us\tp99_us\tscored\tblocks");
    for q in &queries {
        // Parsed once, outside the timed loop, as the Java runner builds its
        // `Query` and `Sort` once.
        let parsed = matches!(q.kind.as_str(), "sexpr" | "sorted" | "count")
            .then(|| sexpr::root(sexpr::parse(&q.field, &q.args[0])));
        let parsed_sort = (q.kind == "sorted").then(|| sexpr::sort(&q.args[1]));
        let run = || -> Vec<lucene_search::collector::ScoreDoc> {
            match q.kind.as_str() {
                // Probe: the existing impacts-pruned single-segment path, which
                // search_term_query_multi_segment does NOT call. Single-segment
                // only (the merged corpus), which is all the probe needs.
                // Diagnostic: the eager (unpruned) path, merged by hand exactly as
                // merge_multi_segment_scored does, to isolate whether a
                // multi-segment disagreement comes from the pruned path or was
                // already there.
                "term_eager" => {
                    let tq = TermQuery {
                        field: q.field.clone(),
                        term: q.args[0].clone().into_bytes(),
                        doc_freq: None,
                        total_term_freq: None,
                    };
                    let mut merged = lucene_search::collector::TopDocsCollector::new(TOP_N);
                    for (i, seg) in segments.iter().enumerate() {
                        let mut local = lucene_search::collector::TopDocsCollector::new(TOP_N);
                        lucene_search::search_term_query_scored(
                            seg.fields,
                            seg.doc_in,
                            seg.live_docs,
                            &tq,
                            norms_by_seg[i].as_ref().and_then(|m| m.get(&q.field)),
                            &mut local,
                        )
                        .expect("term_eager");
                        for hit in local.top_docs() {
                            merged.collect(hit.doc_id + seg.doc_base, hit.score);
                        }
                    }
                    merged.top_docs().to_vec()
                }
                "term_ms" => {
                    let tq = TermQuery {
                        field: q.field.clone(),
                        term: q.args[0].clone().into_bytes(),
                        doc_freq: None,
                        total_term_freq: None,
                    };
                    let seg = &segments[0];
                    let mut c = lucene_search::collector::TopDocsCollector::new(TOP_N);
                    lucene_search::search_term_query_scored_maxscore(
                        seg.fields,
                        seg.doc_in,
                        seg.live_docs,
                        &tq,
                        norms_by_seg[0].as_ref().and_then(|m| m.get(&q.field)),
                        &mut c,
                    )
                    .expect("term_ms");
                    c.top_docs().to_vec()
                }
                "term" => {
                    let tq = TermQuery {
                        field: q.field.clone(),
                        term: q.args[0].clone().into_bytes(),
                        doc_freq: None,
                        total_term_freq: None,
                    };
                    // Per-query field, not a hardcoded one: scoring a `title` or
                    // `keyword` query with `body`'s norms silently produces a
                    // different ranking, which first showed up as a phantom
                    // recall mismatch against Java.
                    let tn: Vec<Option<&FieldNorms<'_>>> = norms_by_seg
                        .iter()
                        .map(|m| m.as_ref().and_then(|m| m.get(&q.field)))
                        .collect();
                    search_term_query_multi_segment(&segments, &tq, &tn, TOP_N).expect("term")
                }
                // A mixed boolean in `GenMixedBooleanScoring`'s S-expression
                // grammar, run the way the OpenSearch plugin runs it: the
                // counting multi-segment search, Lucene's default threshold.
                "sexpr" => {
                    let bq = parsed.as_ref().expect("parsed");
                    lucene_search::search_boolean_query_multi_segment_maxscore_counting(
                        &segments,
                        bq,
                        &bool_norms,
                        TOP_N,
                        TOTAL_HITS_THRESHOLD as u64,
                    )
                    .expect("sexpr")
                    .0
                }
                // `IndexSearcher.count`: one hit whose doc id is the count.
                "count" => {
                    let bq = parsed.as_ref().expect("parsed");
                    let mut n = 0u64;
                    for seg in &segments {
                        n += lucene_search::count_boolean_query_segment(seg, bq).expect("count");
                    }
                    vec![lucene_search::collector::ScoreDoc {
                        doc_id: n as i32,
                        score: 0.0,
                    }]
                }
                // A query and a sort (`GenSortedSearch`'s grammar), as
                // `TopFieldCollectorManager(sort, n, null, 1000)`.
                "sorted" => {
                    let bq = parsed.as_ref().expect("parsed");
                    let sort = parsed_sort.as_ref().expect("sort");
                    lucene_search::top_field::search_sorted(
                        &segments,
                        reader.segment_readers(),
                        bq,
                        &bool_norms,
                        sort,
                        TOP_N,
                        TOTAL_HITS_THRESHOLD as u64,
                        None,
                    )
                    .expect("sorted")
                    .hits
                    .into_iter()
                    .map(|h| lucene_search::collector::ScoreDoc {
                        doc_id: h.doc,
                        score: 0.0,
                    })
                    .collect()
                }
                "and_exact" | "or_exact" | "and_split" | "or_split" => {
                    let clauses: Vec<Clause> = q
                        .args
                        .iter()
                        .map(|t| {
                            Clause::Term(TermQuery {
                                field: q.field.clone(),
                                term: t.clone().into_bytes(),
                                doc_freq: None,
                                total_term_freq: None,
                            })
                        })
                        .collect();
                    let bq = if q.kind.starts_with("and") {
                        BooleanQuery {
                            must: clauses,
                            ..Default::default()
                        }
                    } else {
                        BooleanQuery {
                            should: clauses,
                            ..Default::default()
                        }
                    };
                    if q.kind.ends_with("_exact") {
                        let (h, t) = lucene_search::multi_segment::search_boolean_query_multi_segment_maxscore_counting(
                            &segments, &bq, &bool_norms, TOP_N, u64::MAX).expect("exact");
                        if std::env::var("CHK").is_ok() {
                            eprintln!("{} exact total {:?}", q.id, t);
                        }
                        std::hint::black_box(&t);
                        h
                    } else {
                        let (h, t) = lucene_search::search_boolean_query_multi_segment_maxscore_counting_split(
                            &segments, &bq, &bool_norms, TOP_N, u64::MAX).expect("split");
                        if std::env::var("CHK").is_ok() {
                            eprintln!("{} split total {:?}", q.id, t);
                        }
                        h
                    }
                }
                "and" | "or" | "or_maxscore" => {
                    let clauses: Vec<Clause> = q
                        .args
                        .iter()
                        .map(|t| {
                            Clause::Term(TermQuery {
                                field: q.field.clone(),
                                term: t.clone().into_bytes(),
                                doc_freq: None,
                                total_term_freq: None,
                            })
                        })
                        .collect();
                    let bq = if q.kind == "and" {
                        BooleanQuery {
                            must: clauses,
                            ..Default::default()
                        }
                    } else {
                        BooleanQuery {
                            should: clauses,
                            ..Default::default()
                        }
                    };
                    if q.kind == "or_maxscore" {
                        search_boolean_query_multi_segment_maxscore(
                            &segments,
                            &bq,
                            &bool_norms,
                            TOP_N,
                        )
                        .expect("bool maxscore")
                    } else {
                        search_boolean_query_multi_segment(&segments, &bq, &bool_norms, TOP_N)
                            .expect("bool")
                    }
                }
                // Further query kinds. `intersect`'s own
                // doc comment says this port narrows by literal prefix and then
                // linearly scans, where Lucene intersects a compiled automaton
                // against the term dictionary -- an unquantified divergence
                // until now.
                // Numeric doc-values range + sort. Never compared against
                // Lucene before the hunt outside the benchmark's original
                // four query shapes.
                // Points range. Never measured before, and only reachable now
                // that DirectoryReader opens .kdm/.kdi/.kdd at all -- note it
                // still has to be run per segment, because `OpenSegment` has no
                // points slot and the multi-segment boolean path passes `None`.
                "points" => {
                    let min: i64 = q.args[0].parse().expect("points min");
                    let max: i64 = q.args[1].parse().expect("points max");
                    let point_segments: Vec<lucene_search::points_query::PointsSegment<'_>> =
                        reader
                            .segment_readers()
                            .iter()
                            .zip(segments.iter())
                            .zip(points_readers.iter())
                            .filter_map(|((r, s), pr)| {
                                let fi =
                                    r.field_infos().fields.iter().find(|f| f.name == q.field)?;
                                Some(lucene_search::points_query::PointsSegment {
                                    reader: pr.as_ref()?,
                                    field_number: fi.number,
                                    live_docs: s.live_docs,
                                    doc_base: s.doc_base,
                                })
                            })
                            .collect();
                    // `searcher.search(query, TOP_N)` with the default
                    // 1000-hit threshold, as the Java runner runs it.
                    let (hits, _total, _exact) =
                        lucene_search::points_query::points_range_top_n_multi_segment(
                            &point_segments,
                            &lucene_search::points_query::pack_i64(min),
                            &lucene_search::points_query::pack_i64(max),
                            TOP_N,
                            TOTAL_HITS_THRESHOLD,
                        )
                        .expect("points range");
                    hits.into_iter()
                        .map(|doc_id| lucene_search::collector::ScoreDoc { doc_id, score: 1.0 })
                        .collect()
                }
                "dv_sort" => {
                    let min: i64 = q.args[0].parse().expect("dv_sort min");
                    let max: i64 = q.args[1].parse().expect("dv_sort max");
                    // Each segment's `num` points ride along: Lucene's
                    // `NumericComparator` prunes with them once its queue is
                    // full, and so does the `_with_points` sort.
                    #[allow(clippy::type_complexity)]
                    let (dv_segments, sort_points): (
                        Vec<lucene_search::multi_segment::DocValueSegment<'_>>,
                        Vec<Option<lucene_search::multi_segment::SortPoints<'_>>>,
                    ) = reader
                        .segment_readers()
                        .iter()
                        .zip(segments.iter())
                        .zip(points_readers.iter())
                        .filter_map(|((r, s), pr)| {
                            let data = r.doc_values_data()?;
                            let meta = r.doc_values_meta()?;
                            let num = r.field_infos().fields.iter().find(|f| f.name == q.field)?;
                            let entry = meta.numeric_entry(num.number)?;
                            let sp = pr.as_ref().map(|reader| {
                                lucene_search::multi_segment::SortPoints {
                                    reader,
                                    field_number: num.number,
                                }
                            });
                            Some((
                                lucene_search::multi_segment::DocValueSegment {
                                    // One column serves both the range and the
                                    // sort here: this corpus has no doc-values
                                    // update, so no field is served from its own
                                    // generation (see `DocValueSegment::range_data`).
                                    range_data: data,
                                    range_entry: entry,
                                    sort_data: data,
                                    sort_entry: entry,
                                    live_docs: s.live_docs,
                                    max_doc: r.max_doc,
                                    doc_base: s.doc_base,
                                },
                                sp,
                            ))
                        })
                        .unzip();
                    let hits = lucene_search::multi_segment::search_numeric_range_sorted_by_field_multi_segment_with_points(
                        &dv_segments,
                        &sort_points,
                        min,
                        max,
                        lucene_search::collector::SortDirection::Ascending,
                        lucene_search::doc_value_query::MissingValue::Exclude,
                        TOP_N,
                    )
                    .expect("dv_sort");
                    // Reported through the same ScoreDoc shape as every other
                    // kind; the sort value stands in for the score.
                    hits.into_iter()
                        .map(|h| lucene_search::collector::ScoreDoc {
                            doc_id: h.doc_id,
                            score: h.value as f32,
                        })
                        .collect()
                }
                "fuzzy" | "regexp" => {
                    let clause = if q.kind == "fuzzy" {
                        Clause::Fuzzy(lucene_search::query::FuzzyQuery {
                            field: q.field.clone(),
                            term: q.args[0].clone().into_bytes(),
                            max_edits: 2,
                            prefix_length: 0,
                            transpositions: true,
                            // Lucene's BooleanQuery.getMaxClauseCount default,
                            // which is what FuzzyQuery's rewrite is bounded by.
                            max_expansions: 1024,
                        })
                    } else {
                        Clause::Regexp(lucene_search::query::RegexpQuery::new(
                            q.field.clone(),
                            q.args[0].clone(),
                        ))
                    };
                    let bq = BooleanQuery {
                        must: vec![clause],
                        ..Default::default()
                    };
                    search_boolean_query_multi_segment(&segments, &bq, &bool_norms, TOP_N)
                        .expect("fuzzy/regexp")
                }
                "prefix" | "wildcard" => {
                    let clause = if q.kind == "prefix" {
                        Clause::Prefix(lucene_search::query::PrefixQuery::new(
                            q.field.clone(),
                            q.args[0].clone().into_bytes(),
                        ))
                    } else {
                        Clause::Wildcard(lucene_search::query::WildcardQuery::new(
                            q.field.clone(),
                            q.args[0].clone().into_bytes(),
                        ))
                    };
                    let bq = BooleanQuery {
                        must: vec![clause],
                        ..Default::default()
                    };
                    search_boolean_query_multi_segment(&segments, &bq, &bool_norms, TOP_N)
                        .expect("prefix/wildcard")
                }
                "phrase" => {
                    let pq = PhraseQuery {
                        field: q.field.clone(),
                        terms: q.args.iter().map(|t| t.clone().into_bytes()).collect(),
                        slop: 0,
                        ..Default::default()
                    };
                    let bq = BooleanQuery {
                        must: vec![Clause::Phrase(pq)],
                        ..Default::default()
                    };
                    search_boolean_query_multi_segment(&segments, &bq, &bool_norms, TOP_N)
                        .expect("phrase")
                }
                other => panic!("unknown query kind: {other}"),
            }
        };

        // How effective is block pruning actually? Counting skips answers
        // whether the remaining gap is decode speed or blocks never skipped.
        if std::env::var("BENCH_COUNT_SKIPS").is_ok() {
            lucene_search::test_only_maxscore_block_skip_counter::reset();
            let hits = run();
            let skips = lucene_search::test_only_maxscore_block_skip_counter::count();
            eprintln!("  {}: {} hits, {} blocks skipped", q.id, hits.len(), skips);
            continue;
        }

        let w = Instant::now();
        loop {
            std::hint::black_box(run());
            if w.elapsed().as_millis() >= warmup_ms {
                break;
            }
        }
        let mut samples = Vec::new();
        let mut last;
        let t0 = Instant::now();
        loop {
            let s = Instant::now();
            // The nightly perf job's negative control: every timed query runs
            // `N` times, a known `N`-fold regression the gate must catch
            // (`scripts/bench-gate.py --negative-control`).
            for _ in 1..negative_control {
                std::hint::black_box(run());
            }
            last = run();
            samples.push(s.elapsed().as_micros() as u64);
            // At least 5 samples so a percentile means something, even when a
            // single execution already exceeds the measurement budget.
            if t0.elapsed().as_millis() >= measure_ms && samples.len() >= 5 {
                break;
            }
        }
        let wall = t0.elapsed().as_secs_f64();
        let iters = samples.len();

        // One extra, untimed run with the counter armed. Kept out of the timed
        // loop so the instrumentation cannot bias the timings, and matching the
        // Java runner, which does the same. This counts documents the scorer
        // produced -- the number that says whether a slower query is doing more
        // work or doing the same work slower.
        lucene_search::test_only_scored_docs_counter::reset();
        lucene_codecs::postings::test_only_block_decode_counter::reset();
        std::hint::black_box(run());
        let scored = lucene_search::test_only_scored_docs_counter::count();
        let decoded = lucene_codecs::postings::test_only_block_decode_counter::count();

        samples.sort_unstable();
        let pct = |p: f64| samples[((samples.len() - 1) as f64 * p) as usize];
        // Compare the top-k as a SET, not an ordered list: equal-scoring docs
        // may legitimately tie-break differently between engines, and treating
        // that as a recall mismatch would hide the real ones.
        let mut ids: Vec<i32> = last.iter().map(|d| d.doc_id).collect();
        ids.sort_unstable();
        let topset = ids
            .iter()
            .map(|d| d.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let (top1doc, top1score) = last
            .first()
            .map(|d| (d.doc_id, d.score))
            .unwrap_or((-1, 0.0));
        println!(
            "{}\t{}\t{}\t{:.6}\t{}\t{:.1}\t{}\t{}\t{}\t{}\t{}",
            q.id,
            last.len(),
            top1doc,
            top1score,
            topset,
            iters as f64 / wall,
            pct(0.50),
            pct(0.95),
            pct(0.99),
            scored,
            decoded
        );
    }
}

fn load_queries(path: &str) -> Vec<Query> {
    std::fs::read_to_string(path)
        .expect("read queries")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            Query {
                id: f[0].to_string(),
                kind: f[1].to_string(),
                field: f[2].to_string(),
                args: f[3..].iter().map(|s| s.to_string()).collect(),
            }
        })
        .collect()
}

/// Read each segment's `.nvm`/`.nvd` and build a field -> FieldNorms map.
fn load_norms<'a>(
    dir_path: &str,
    reader: &'a DirectoryReader,
    segments: &[lucene_search::multi_segment::OpenSegment<'a>],
) -> Vec<Option<HashMap<String, FieldNorms<'a>>>> {
    // Buffers must outlive the FieldNorms borrowing them, so leak them: the
    // runner is a short-lived process measuring steady-state query cost, and a
    // self-referential owner here would add lifetime noise for no benefit.
    reader
        .segment_readers()
        .iter()
        .zip(reader.segment_infos.segments.iter())
        .enumerate()
        .map(|(i, (seg, commit))| {
            let base = std::path::Path::new(dir_path);
            let meta = std::fs::read(base.join(format!("{}.nvm", seg.segment_name))).ok()?;
            let data = std::fs::read(base.join(format!("{}.nvd", seg.segment_name))).ok()?;
            let data: &'a [u8] = Box::leak(data.into_boxed_slice());
            let (_, parsed) = norms::parse_meta(&meta, &commit.segment_id, "").ok()?;
            let mut out = HashMap::new();
            for fi in &seg.field_infos().fields {
                if let Some(entry) = parsed.entry(fi.number) {
                    // Lucene-exact avgdl from the field's .tmd counters, not the
                    // average of lossy decoded norms. See FieldNorms::from_field_stats.
                    if segments[i].fields.field(&fi.name).is_some() {
                        // Reader-wide avgdl, not this segment's. Lucene's
                        // CollectionStatistics aggregates sumTotalTermFreq and
                        // docCount across every leaf and scores each one with the
                        // same average, so a per-segment average puts the ranking
                        // out of step with Java on any multi-segment index.
                        let (stf, dc) = segments.iter().fold((0i64, 0i64), |(a, b), sg| {
                            match sg.fields.field(&fi.name) {
                                Some(f) => (a + f.sum_total_term_freq, b + f.doc_count as i64),
                                None => (a, b),
                            }
                        });
                        out.insert(
                            fi.name.clone(),
                            FieldNorms::from_field_stats(data, *entry, stf, dc as i32),
                        );
                    }
                }
            }
            Some(out)
        })
        .collect()
}
