//! Counting a conjunction of terms (`count(+a +b)`, filter-only `#a #b`) on
//! the benchmark corpus: the dense window-AND path against the leapfrog.
//! Requires `benchmarks/.corpus/merged` or LUCENE_BENCH_INDEX.
//!
//! Run with `cargo bench -p lucene-search --bench conjunction_count`.

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::query::{BooleanQuery, Clause, TermQuery};
use lucene_store::MmapDirectory;

#[path = "support/corpus.rs"]
mod corpus;
#[path = "support/membership.rs"]
mod membership;

fn term(t: &str) -> Clause {
    Clause::Term(TermQuery::new("body", t))
}

fn bench(c: &mut Criterion) {
    let Some(dir_path) = corpus::corpus_dir() else {
        eprintln!("conjunction_count: benchmarks/.corpus/merged is absent. Skipping.");
        return;
    };
    let dir = MmapDirectory::open(dir_path);
    let reader = DirectoryReader::open(&dir).expect("open index");
    let opened = reader.open_segments().expect("open segments");
    let segments = opened.as_open_segments();
    assert_eq!(segments.len(), 1, "expected a merged index");
    let s0 = &segments[0];
    assert!(s0.live_docs.is_none(), "expected an undeleted corpus");
    let n = s0.max_doc.unwrap();
    let live = lucene_search::accept_bitset((0..n).filter(|d| d % 7 != 0), n);
    let mut g = c.benchmark_group("conjunction_count");
    g.sample_size(20);
    for (name, terms, filter) in [
        ("and_t0_t1", &["t0", "t1"][..], false),
        ("and_t0_t1_t2", &["t0", "t1", "t2"], false),
        ("filter_t0_t1", &["t0", "t1"], true),
        ("and_t0_tz", &["t0", "tz"], false),
        ("and_t0_t100", &["t0", "t100"], false),
    ] {
        let clauses: Vec<_> = terms.iter().map(|t| term(t)).collect();
        let q = if filter {
            BooleanQuery::new().with_filter(clauses)
        } else {
            BooleanQuery::new().with_must(clauses)
        };
        let mut expected = membership::docs(s0, terms[0]);
        for term in &terms[1..] {
            expected.and(&membership::docs(s0, term));
        }
        assert!(expected.cardinality() > 0);
        for (suffix, live_docs) in [("", None), ("/deleted", Some(&live))] {
            // No query cache: the count is computed every time.
            let seg = lucene_search::multi_segment::OpenSegment {
                cache: None,
                live_docs,
                ..*s0
            };
            if let Some(mask) = live_docs {
                expected.and(mask);
            }
            let run = || lucene_search::count_boolean_query_segment(&seg, black_box(&q)).unwrap();
            assert_eq!(run(), expected.cardinality() as u64, "{name}{suffix}");
            g.bench_function(format!("{name}{suffix}"), |b| b.iter(run));
        }
    }
    g.finish();
}

criterion_group!(benches, bench);
criterion_main!(benches);
