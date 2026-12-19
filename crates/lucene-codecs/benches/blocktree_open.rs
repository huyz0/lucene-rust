//! Segment-open, per-seek and term-intersection cost of the block-tree term
//! dictionary, measured against a **real Lucene 10.5.0-written** segment.
//!
//! Like `Lucene103BlockTreeTermsReader`, open reads only each field's `.tmd`
//! record and `SegmentTermsEnum` loads individual `.tim` blocks lazily as a
//! seek walks into them; Lucene's whole `DirectoryReader.open` costs ~0.34 ms.
//!
//! The corpus is `benchmarks/.corpus/merged` (see `scripts/bench-corpus.sh`),
//! the same single-segment, force-merged, real-Lucene index
//! `scripts/bench-compare.sh` runs both engines over: ~4.7 MB `.tim`,
//! ~89 KB `.tip`, 579k distinct terms. Point `ACCELERATED_BENCH_INDEX` at
//! another index directory to use that instead.
//!
//! Measured runs skip absent generated corpora. Criterion test runs use the
//! checked-in Lucene regexp fixture by default so both paths can be checked
//! without generating either corpus. Explicit index paths take precedence.
//! ACCELERATED_BENCH_TERMS_INDEX selects the dictionary for intersections.
//! Its generated default is the million decimal terms from GenTermCorpus.java.
//!
//! Run with: `cargo bench -p lucene-codecs --bench blocktree_open`
// Test-support code opts out of the arithmetic gate at the file boundary:
// the gate exists for values read off disk in production decode paths, not
// for a fixture builder's own index arithmetic. See
// `docs/arithmetic-gate.md`.
#![allow(clippy::arithmetic_side_effects)]

use std::path::{Path, PathBuf};

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use lucene_codecs::regexp::RegexpPattern;
use lucene_codecs::{blocktree, field_infos};
use lucene_store::codec_util;
use lucene_store::data_input::{DataInput, SliceInput};

/// One real segment's term-dictionary bytes plus everything `blocktree::open`
/// needs to open them.
struct Corpus {
    tim: Vec<u8>,
    tip: Vec<u8>,
    tmd: Vec<u8>,
    field_infos: field_infos::FieldInfos,
    segment_id: [u8; 16],
    suffix: String,
}

/// Match Criterion's test mode (cargo test --benches or an explicit --test).
/// The fixture must never substitute for the measured corpus.
fn load_corpus(variable: &str, generated: &str, generator: &str) -> Option<Corpus> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let test_mode =
        !std::env::args_os().any(|a| a == "--bench") || std::env::args_os().any(|a| a == "--test");
    let (dir, required) = match std::env::var_os(variable) {
        Some(p) => (PathBuf::from(p), test_mode),
        None if test_mode => (root.join("fixtures/data/regexp_intersect_index"), true),
        None => (root.join("benchmarks/.corpus").join(generated), false),
    };
    let corpus = load_corpus_at(&dir);
    if corpus.is_none() {
        assert!(!required, "cannot load Lucene fixture at {}", dir.display());
        eprintln!(
            "blocktree_open: no corpus at {} -- skipping (run {generator})",
            dir.display()
        );
    }
    corpus
}

fn load_corpus_at(dir: &Path) -> Option<Corpus> {
    // Choose one dictionary deterministically, then use its exact siblings.
    let tim_path = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "tim"))
        .min()?;
    let tim = std::fs::read(&tim_path).ok()?;
    let tip = std::fs::read(tim_path.with_extension("tip")).ok()?;
    let tmd = std::fs::read(tim_path.with_extension("tmd")).ok()?;

    // `_1z_Lucene104_0.tim` -> `Lucene104_0`; the codec suffix is part of every
    // index header this triple carries.
    let stem = tim_path.file_stem()?.to_str()?;
    let (segment, suffix) = stem.strip_prefix('_')?.split_once('_')?;
    let fnm = std::fs::read(dir.join(format!("_{segment}.fnm"))).ok()?;

    // The segment id is the 16 bytes after the `IndexHeader`'s magic/codec
    // name/version -- read it straight off the `.tim` rather than parsing the
    // `.si`, which this crate has no reader for.
    let mut r = SliceInput::new(&tim);
    codec_util::check_header(&mut r, "BlockTreeTermsDict", 0, 0).ok()?;
    let mut segment_id = [0u8; 16];
    r.read_bytes(&mut segment_id).ok()?;

    let field_infos = field_infos::parse(&fnm, &segment_id, "").ok()?;
    Some(Corpus {
        tim,
        tip,
        tmd,
        field_infos,
        segment_id,
        suffix: suffix.to_owned(),
    })
}

impl Corpus {
    fn open(&self) -> blocktree::BlockTreeFields {
        blocktree::open(
            &self.tim,
            &self.tip,
            &self.tmd,
            &self.field_infos,
            &self.segment_id,
            &self.suffix,
            i32::MAX,
        )
        .expect("open the benchmark corpus' term dictionary")
    }
}

/// Deterministic pseudo-random ordering, so the seek benchmark measures cold
/// block loads rather than one hot block.
fn shuffle<T>(v: &mut [T]) {
    let mut state = 0x9E3779B97F4A7C15u64;
    for i in (1..v.len()).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        v.swap(i, (state % (i as u64 + 1)) as usize);
    }
}

fn bench_blocktree(c: &mut Criterion) {
    let Some(corpus) = load_corpus(
        "ACCELERATED_BENCH_INDEX",
        "merged",
        "scripts/bench-corpus.sh",
    ) else {
        return;
    };

    let mut group = c.benchmark_group("blocktree");
    group.sample_size(10);
    group.bench_function("open", |b| b.iter(|| black_box(corpus.open())));
    group.finish();

    let fields = corpus.open();
    // Benchmark the widest indexed field (body in the generated corpus).
    let (field_name, field) = fields
        .iter_fields()
        .max_by_key(|(_, f)| f.num_terms)
        .expect("the corpus has at least one indexed field");
    eprintln!(
        "blocktree_open: field {field_name:?} has {} terms",
        field.num_terms
    );

    // A sample of real terms, in a shuffled order, plus their misses.
    let mut sampled = Vec::new();
    let mut it = field.iter();
    let mut n = 0usize;
    while let Some((t, stats)) = it.try_next().expect("decode the next term") {
        if n.is_multiple_of(97) {
            sampled.push((t.to_vec(), stats));
        }
        n += 1;
    }
    assert_eq!(
        i64::try_from(n).unwrap(),
        field.num_terms,
        "incomplete term walk"
    );
    shuffle(&mut sampled);
    sampled.truncate(2000);
    // Validate the same inputs with fallible APIs before timing the original
    // convenience methods. The hit and miss groups keep identical loop bodies.
    let terms: Vec<_> = sampled
        .into_iter()
        .map(|(term, stats)| {
            assert_eq!(field.try_seek_exact(&term).expect("seek hit"), Some(stats));
            term
        })
        .collect();
    let misses: Vec<Vec<u8>> = terms
        .iter()
        .map(|t| {
            let mut m = t.clone();
            m.push(b'~');
            while field
                .try_seek_exact(&m)
                .expect("check miss candidate")
                .is_some()
            {
                m.push(b'~');
            }
            m
        })
        .collect();

    let mut group = c.benchmark_group("blocktree/seek_exact");
    group.bench_function("hit", |b| {
        b.iter(|| {
            let mut acc = 0i64;
            for t in &terms {
                acc += field
                    .seek_exact(black_box(t))
                    .map_or(0, |s| s.doc_freq as i64);
            }
            black_box(acc)
        })
    });
    group.bench_function("miss", |b| {
        b.iter(|| {
            let mut acc = 0i64;
            for t in &misses {
                acc += field
                    .seek_exact(black_box(t))
                    .map_or(0, |s| s.doc_freq as i64);
            }
            black_box(acc)
        })
    });
    group.finish();

    // Ordered enumeration of the whole field -- `TermsEnum.next()`.
    let mut group = c.benchmark_group("blocktree/next");
    group.sample_size(10);
    group.bench_function("whole_field", |b| {
        b.iter(|| {
            let mut it = field.iter();
            let mut n = 0u64;
            while let Some((t, s)) = it.next() {
                n += t.len() as u64 + s.doc_freq as u64;
            }
            black_box(n)
        })
    });
    group.finish();
}

/// `FieldReader.intersect`'s equivalent: how much the dead-prefix skip saves
/// now that skipping a prefix range also skips *loading* the `.tim` blocks
/// under it.
///
/// `scan` is the same walk with the skip taken out: seek to the pattern's
/// literal prefix, then `next()` through the range testing every term.
fn bench_regexp_intersect(c: &mut Criterion) {
    let Some(corpus) = load_corpus(
        "ACCELERATED_BENCH_TERMS_INDEX",
        "terms1m",
        "benchmarks/corpus/src/GenTermCorpus.java",
    ) else {
        return;
    };
    let fields = corpus.open();
    let (_, field) = fields
        .iter_fields()
        .max_by_key(|(_, f)| f.num_terms)
        .expect("the term corpus has at least one indexed field");

    for src in ["t1[0-9]", "t1*z", "t[0-9]{4}", "t.*99"] {
        let pattern = RegexpPattern::new(src.as_bytes()).expect("valid pattern");
        let prefix = pattern.literal_prefix();

        // No-skip baseline: walk the whole literal-prefix range.
        let scan = || {
            let mut it = field.iter();
            let mut hits = 0usize;
            if it.seek_ceil(&prefix) == blocktree::SeekStatus::End {
                return hits;
            }
            while let Some((term, _)) = it.current() {
                if !term.starts_with(&prefix) {
                    break;
                }
                if pattern.matches(term) {
                    hits += 1;
                }
                if it.next().is_none() {
                    break;
                }
            }
            hits
        };
        let skip = || field.regexp_intersect(&pattern).count();

        // Before timing, check order, bytes and statistics against an
        // independent full scan. Equal counts alone can hide substitutions.
        let mut all = field.iter();
        let mut range = field.iter();
        range.try_seek_ceil(&prefix).expect("seek literal prefix");
        let mut matches = field.regexp_intersect(&pattern);
        let mut expected = 0;
        while let Some((term, stats)) = all.try_next().expect("scan dictionary") {
            if term.starts_with(&prefix) {
                assert_eq!(
                    range.try_current().expect("read prefix range"),
                    Some((term, stats)),
                    "{src}: prefix range"
                );
                range.try_next().expect("advance prefix range");
            }
            if pattern.matches(term) {
                assert!(
                    term.starts_with(&prefix),
                    "{src}: literal prefix excluded {term:?}"
                );
                let (got, actual) = matches.next().expect("missing match").expect("read match");
                assert_eq!(got, term, "{src}: unexpected term");
                assert_eq!(actual, stats, "{src}: term statistics for {term:?}");
                expected += 1;
            }
        }
        assert!(!range
            .try_current()
            .expect("end of prefix range")
            .is_some_and(|(t, _)| t.starts_with(&prefix)));
        assert!(
            matches
                .next()
                .transpose()
                .expect("finish intersection")
                .is_none(),
            "{src}: extra match"
        );
        assert_eq!(scan(), expected, "{src}: literal prefix excluded matches");
        assert_eq!(skip(), expected, "{src}: the skip changed the match count");

        let mut group = c.benchmark_group(format!("blocktree/regexp_intersect/{src}"));
        group.sample_size(10);
        group.bench_function("scan", |b| b.iter(|| black_box(scan())));
        group.bench_function("skip", |b| b.iter(|| black_box(skip())));
        group.finish();
    }
}

criterion_group!(benches, bench_blocktree, bench_regexp_intersect);
criterion_main!(benches);
