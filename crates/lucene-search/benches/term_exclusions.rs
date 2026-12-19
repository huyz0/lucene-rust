//! Isolate a single MUST_NOT term on the benchmark corpus. Set
//! LUCENE_BENCH_INDEX to either the merged or segmented GenCorpus index.
//! Run with `cargo bench -p lucene-search --bench term_exclusions`.

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::query::{BooleanQuery, Clause, TermQuery};
use lucene_search::search_boolean_query_multi_segment_maxscore_counting;
use lucene_store::MmapDirectory;

#[path = "support/corpus.rs"]
mod corpus;
#[path = "support/membership.rs"]
mod membership;

fn bench(c: &mut Criterion) {
    let Some(path) = corpus::corpus_dir() else {
        return;
    };
    let dir = MmapDirectory::open(path);
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let owned = reader.field_norms_by_field(&["body".to_string()]).unwrap();
    let norms: Vec<_> = owned.iter().map(Some).collect();
    let mut group = c.benchmark_group("term_exclusions");
    let term = |s: &str| Clause::Term(TermQuery::new("body", s));
    for (label, required, excluded, filter) in [
        ("q54_filter_dense", "t1", "t0", true),
        ("q55_must_dense", "t2s", "t0", false),
        ("q41_must_dense", "t0", "t1", false),
        ("filter_sparse", "t1", "t100", true),
        ("must_sparse", "t2s", "t100", false),
        ("rare_required", "t100", "t0", false),
    ] {
        let mut q = BooleanQuery::new();
        if filter {
            q.filter.push(term(required));
        } else {
            q.must.push(term(required));
        }
        q.must_not.push(term(excluded));
        let run = |threshold| {
            search_boolean_query_multi_segment_maxscore_counting(
                &segments,
                black_box(&q),
                &norms,
                50,
                threshold,
            )
            .unwrap()
        };
        let (want, exact) = run(u64::MAX);
        let (got, total) = run(1000);
        assert_eq!(got, want, "{label}");
        assert!(total.value <= exact.value);
        assert_eq!(got.len(), exact.value.min(50) as usize);
        let count: usize = segments
            .iter()
            .map(|seg| {
                assert!(seg.live_docs.is_none(), "expected an undeleted corpus");
                let mut matches = membership::docs(seg, required);
                matches.and_not(&membership::docs(seg, excluded));
                matches.cardinality()
            })
            .sum();
        assert_eq!(exact.value, count as u64);
        if filter {
            assert_eq!(total.value, exact.value);
            assert!(got.iter().all(|hit| hit.score == 0.0));
        }
        group.bench_function(label, |b| b.iter(|| black_box(run(1000))));
    }
    group.finish();
}

criterion_group!(benches, bench);
criterion_main!(benches);
