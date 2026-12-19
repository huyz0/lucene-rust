//! Measures what `PostingsFlags::DocsOnly` actually buys the unscored paths
//! in `lucene-search` (`PForUtil.skip`).
//!
//! The A/B is in one build rather than across two: the same term's postings
//! are resolved twice, once with `Freqs` (what these paths asked for before the change)
//! and once with `DocsOnly` (what they ask for). The difference is exactly
//! the frequency-block decode that the constant-score / `Occur::FILTER` /
//! `TermInSetQuery` / wildcard-family paths were paying for and discarding.
//!
//! Expect 1.07-1.32x, not more: a `.doc` block is dominated by the doc-delta
//! bit-packing, not the frequency bit-packing. Measured on this crate's own
//! call shape, over three terms whose posting lists differ by two orders of
//! magnitude.
//!
//! Measured against `benchmarks/.corpus/merged` (`scripts/bench-corpus.sh`);
//! set LUCENE_BENCH_INDEX to use another merged corpus.
//!
//! Run with `cargo bench -p lucene-search --bench docs_only_postings`.

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use lucene_codecs::postings::PostingsFlags;
use lucene_codecs::terms_dict::TermsDict;
use lucene_search::directory_reader::DirectoryReader;
use lucene_store::MmapDirectory;

#[path = "support/corpus.rs"]
mod corpus;

fn bench(c: &mut Criterion) {
    let Some(dir_path) = corpus::corpus_dir() else {
        eprintln!(
            "docs_only_postings: benchmarks/.corpus/merged is absent -- \
             run scripts/bench-corpus.sh to measure this. Skipping."
        );
        return;
    };

    let dir = MmapDirectory::open(dir_path);
    let reader = DirectoryReader::open(&dir).expect("open index");
    let opened = reader.open_segments().expect("open segments");
    let segments = opened.as_open_segments();
    assert_eq!(segments.len(), 1, "expected a merged index");
    let seg = &segments[0];
    assert!(seg.live_docs.is_none(), "expected an undeleted corpus");
    let field_terms = seg.fields.field("body").expect("a body field");

    let mut group = c.benchmark_group("docs_only_postings");

    // Three terms, chosen for posting-list size rather than meaning: the
    // saving is per decoded block, so it should scale with docFreq and be
    // invisible on a short list.
    for term in ["t0", "t1", "t999", "t999!"] {
        let seek = || {
            field_terms
                .try_seek_exact(black_box(term.as_bytes()))
                .unwrap()
        };
        let stats = seek();
        assert_eq!(stats.is_some(), term != "t999!", "body:{term}");
        group.bench_function(format!("seek/{term}"), |b| b.iter(seek));
        // Include reader setup for a first lookup. Filesystem pages stay warm.
        let reopen = || {
            let reader = DirectoryReader::open(&dir).unwrap();
            let opened = reader.open_segments().unwrap();
            let segments = opened.as_open_segments();
            segments[0]
                .fields
                .field("body")
                .unwrap()
                .try_seek_exact(black_box(term.as_bytes()))
                .unwrap()
        };
        assert_eq!(reopen(), stats);
        group.bench_function(format!("reopen_seek/{term}"), |b| b.iter(reopen));
        let read = |flags| {
            field_terms
                .postings_with_flags(black_box(term.as_bytes()), seg.doc_in, flags)
                .unwrap()
        };
        let Some(stats) = stats else {
            assert!(read(PostingsFlags::Freqs).is_none());
            assert!(read(PostingsFlags::DocsOnly).is_none());
            continue;
        };
        let df = stats.doc_freq;
        let postings = read(PostingsFlags::Freqs).unwrap();
        assert_eq!(postings.docs.len(), df as usize);
        assert_eq!(postings.freqs.len(), postings.docs.len());
        assert_eq!(
            postings.freqs.iter().copied().map(i64::from).sum::<i64>(),
            stats.total_term_freq
        );
        assert_eq!(read(PostingsFlags::DocsOnly).unwrap().docs, postings.docs);
        for (name, flags) in [
            ("freqs", PostingsFlags::Freqs),
            ("docs_only", PostingsFlags::DocsOnly),
        ] {
            group.bench_function(format!("{term}_df{df}/{name}"), |b| {
                b.iter(|| black_box(read(flags).unwrap()))
            });
        }
    }

    // Deliberately no whole-query case here. A query-level number would be
    // one-sided -- there is no way to run the *old* clause shape in this build,
    // so it would measure "after" against nothing. The per-term A/B above is
    // the honest measurement of what changed; the query-level effect is a
    // fraction of it, since the postings decode is one part of a larger cost.

    group.finish();
}

// GenCorpus indexes the same keyword in BlockTree and sorted doc values.
// Enumerating the former gives an independent byte oracle for the latter.
fn ordinals(c: &mut Criterion) {
    let Some(path) = corpus::corpus_dir() else {
        return;
    };
    let dir = MmapDirectory::open(path);
    let reader = DirectoryReader::open(&dir).unwrap();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    assert_eq!(segments.len(), 1);
    let mut iter = segments[0].fields.field("keyword").unwrap().iter();
    let mut keys = Vec::new();
    while let Some(term) = iter.try_next_term().unwrap() {
        keys.push(term.to_vec());
    }
    let r = &reader.segment_readers()[0];
    let field = r.field_infos().field_by_name("keyword").unwrap().number;
    let (meta, data) = r.doc_values_for_field(field).unwrap();
    let entry = &meta.sorted_entry(field).unwrap().terms;
    let open = || TermsDict::open(data, entry).unwrap();
    let size = entry.terms_dict_size;
    assert_eq!(size as usize, keys.len());
    assert!(size >= 128, "need multiple keyword blocks");
    let mut group = c.benchmark_group("keyword_lookup_ord");
    const N: u64 = 4096;
    group.throughput(criterion::Throughput::Elements(N));
    for pattern in ["sequential", "stride4099", "random", "one_block"] {
        let mut seed = 0x9023_abcd_u64;
        let ords: Vec<i64> = (0..N as i64)
            .map(|i| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                match pattern {
                    "sequential" => i % size,
                    "stride4099" => ((i + 1) * 4099) % size,
                    "random" => (seed % size as u64) as i64,
                    _ => 64 + (seed % 64) as i64,
                }
            })
            .collect();
        let mut dict = open();
        // Validate both a fresh reader and reuse across batch boundaries.
        for _ in 0..2 {
            for &ord in &ords {
                assert_eq!(dict.lookup_ord(ord).unwrap(), keys[ord as usize]);
            }
        }
        let run = |dict: &mut TermsDict<'_>| {
            for &ord in black_box(&ords) {
                black_box(dict.lookup_ord(ord).unwrap());
            }
        };
        group.bench_function(format!("{pattern}/warm"), |b| b.iter(|| run(&mut dict)));
        // This resets the decoder, not the OS page cache.
        group.bench_function(format!("{pattern}/reopen"), |b| b.iter(|| run(&mut open())));
    }
    group.finish();
}

criterion_group!(benches, bench, ordinals);
criterion_main!(benches);
