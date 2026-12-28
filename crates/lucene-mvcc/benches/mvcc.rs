//! What a transactional caller pays: a commit, a snapshot, and searches over
//! buffered and sealed versions.
#![allow(clippy::arithmetic_side_effects, clippy::unwrap_used)]

use std::hint::black_box;

use criterion::{criterion_group, criterion_main, BatchSize, Criterion, Throughput};
use lucene_codecs::field_infos::{
    DocValuesSkipIndexType, DocValuesType, FieldInfo, IndexOptions, VectorEncoding,
    VectorSimilarityFunction,
};
use lucene_mvcc::{Change, Document, Schema, SortKey, VersionedIndex};
use lucene_search::extended_query::{ExtendedQuery, PointRangeQuery};
use lucene_search::knn_search::KnnTarget;
use lucene_search::points_query::pack_i64;
use lucene_search::query::{BooleanQuery, Clause, TermQuery};
use lucene_store::byte_buffers_directory::ByteBuffersDirectory;
use lucene_store::directory::Directory;

const DOCS: u64 = 20_000;
const TOKENS: u64 = 50;
const DIMENSION: usize = 128;

struct Rng(u64);

impl Rng {
    fn next(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }

    /// Words of a skewed vocabulary of 10,000.
    fn tokens(&mut self) -> Vec<String> {
        (0..TOKENS)
            .map(|_| {
                let r = self.next(1000);
                format!("w{}", r * r * r / 100_000)
            })
            .collect()
    }

    fn vector(&mut self) -> Vec<f32> {
        (0..DIMENSION)
            .map(|_| self.next(2000) as f32 / 1000.0 - 1.0)
            .collect()
    }
}

fn text() -> Schema {
    let body = FieldInfo::new("body", 0).with_index_options(IndexOptions::DocsAndFreqsAndPositions);
    Schema::new(vec![body]).unwrap()
}

fn vectors() -> Schema {
    let vec = FieldInfo::new("vec", 0).with_vectors(
        DIMENSION as i32,
        VectorEncoding::Float32,
        VectorSimilarityFunction::Euclidean,
    );
    Schema::new(vec![vec]).unwrap()
}

fn commit(rng: &mut Rng, keys: std::ops::Range<u64>) -> Vec<Change> {
    keys.map(|k| {
        let doc = Document::default().with_text(0, &rng.tokens());
        Change::upsert(k.to_be_bytes(), doc)
    })
    .collect()
}

/// `DOCS` rows in commits of 100, every tenth updated once.
fn filled(sealed: bool) -> (VersionedIndex, u64) {
    let mut rng = Rng(9);
    let index = VersionedIndex::new(text()).unwrap();
    let mut ts = 0;
    for from in (0..DOCS).step_by(100).chain((0..DOCS / 10).step_by(100)) {
        ts += 1;
        index.apply(ts, commit(&mut rng, from..from + 100)).unwrap();
    }
    if sealed {
        index
            .seal(&ByteBuffersDirectory::new(), 0)
            .unwrap()
            .unwrap();
    }
    (index, ts)
}

fn or(words: &[&str]) -> BooleanQuery {
    let mut q = BooleanQuery::new();
    for w in words {
        let term = TermQuery::new("body", w.as_bytes().to_vec());
        q.should.push(Clause::Term(term));
    }
    q
}

fn commits(c: &mut Criterion) {
    let mut g = c.benchmark_group("apply");
    for (name, n) in [("one_row", 1), ("hundred_rows", 100)] {
        g.throughput(Throughput::Elements(n));
        for sealed in [false, true] {
            let (index, mut ts) = filled(sealed);
            let mut rng = Rng(3);
            let id = format!(
                "{name}/{}",
                if sealed {
                    "updates_sealed"
                } else {
                    "updates_buffered"
                }
            );
            g.bench_function(id, |b| {
                b.iter_batched(
                    || {
                        let from = rng.next(DOCS - n);
                        commit(&mut rng, from..from + n)
                    },
                    |batch| {
                        ts += 1;
                        index.apply(ts, batch).unwrap();
                    },
                    BatchSize::SmallInput,
                );
            });
        }
    }
    g.finish();
}

fn searches(c: &mut Criterion) {
    let mut g = c.benchmark_group("search_top10");
    for (part, sealed) in [("buffered", false), ("sealed", true)] {
        let (index, ts) = filled(sealed);
        let snapshot = index.snapshot(ts).unwrap();
        for (name, q) in [
            ("rare_term", or(&["w8986"])),
            ("common_term", or(&["w0"])),
            ("three_terms", or(&["w10", "w500", "w4000"])),
        ] {
            println!("{part}/{name}: {} matches", snapshot.count(&q).unwrap());
            g.bench_function(format!("{part}/{name}"), |b| {
                b.iter(|| snapshot.search(black_box(&q), 10).unwrap());
            });
        }
    }
    g.finish();
}

/// By columns: `at` rises with the rows and one lacks it, `price` is random.
fn sorts(c: &mut Criterion) {
    let mut g = c.benchmark_group("sort_top10");
    let mut rng = Rng(9);
    let number = |name: &str, n| {
        let info = FieldInfo::new(name, n).with_points(1, 1, 8);
        info.with_doc_values(DocValuesType::Numeric, DocValuesSkipIndexType::None, -1)
    };
    let body = FieldInfo::new("body", 0).with_index_options(IndexOptions::DocsAndFreqsAndPositions);
    let schema = Schema::new(vec![body, number("at", 1), number("price", 2)]).unwrap();
    let index = VersionedIndex::new(schema).unwrap();
    let rows = (0..DOCS * 3).map(|k| {
        let price = rng.next(1_000_000) as i64;
        let word = if k % 3_000 == 0 { "rare" } else { "common" };
        let doc = Document::default().with_text(0, &[word]);
        let mut doc = doc.with_long(2, price).with_number(2, price);
        if k != 77 {
            doc = doc.with_long(1, k as i64).with_number(1, k as i64);
        }
        Change::upsert(k.to_be_bytes(), doc)
    });
    index.apply(1, rows.collect()).unwrap();
    for part in ["buffered", "sealed"] {
        if part == "sealed" {
            index.seal(&ByteBuffersDirectory::new(), 1).unwrap();
        }
        let snapshot = index.snapshot(1).unwrap();
        for (name, query, key) in [
            ("random", None, SortKey::ascending("price")),
            ("newest", None, SortKey::descending("at")),
            (
                "newest_rare",
                Some(or(&["rare"])),
                SortKey::descending("at"),
            ),
            ("score", Some(or(&["common"])), SortKey::Score),
        ] {
            let by = [key];
            g.bench_function(format!("{part}/{name}"), |b| {
                b.iter(|| {
                    let query = black_box(query.as_ref());
                    snapshot.search_sorted(query, &by, 10).unwrap()
                });
            });
        }
    }
    g.finish();
}

/// A commit of one row, then a snapshot that must see it: what a read
/// committed statement after every write costs.
fn commit_then_snapshot(c: &mut Criterion) {
    let (index, mut ts) = filled(false);
    let mut rng = Rng(4);
    c.bench_function("commit_then_snapshot", |b| {
        b.iter_batched(
            || {
                let k = rng.next(DOCS);
                commit(&mut rng, k..k + 1)
            },
            |batch| {
                ts += 1;
                index.apply(ts, batch).unwrap();
                index.snapshot(ts).unwrap()
            },
            BatchSize::SmallInput,
        );
    });
}

fn nearest(c: &mut Criterion) {
    let mut g = c.benchmark_group("knn_top10");
    let mut rng = Rng(8);
    let index = VersionedIndex::new(vectors()).unwrap();
    for ts in 1..=DOCS / 100 {
        let from = (ts - 1) * 100;
        let batch = (from..from + 100)
            .map(|k| {
                Change::upsert(
                    k.to_be_bytes(),
                    Document::default().with_vector("vec", rng.vector()),
                )
            })
            .collect();
        index.apply(ts, batch).unwrap();
    }
    let target = KnnTarget::Float(rng.vector());
    let snapshot = index.snapshot(DOCS / 100).unwrap();
    g.bench_function("buffered_no_graph_yet", |b| {
        b.iter(|| {
            snapshot
                .knn("vec", black_box(&target), 10, 100, 0, None)
                .unwrap()
        });
    });
    index.maintain().unwrap();
    g.bench_function("buffered_graph", |b| {
        b.iter(|| {
            snapshot
                .knn("vec", black_box(&target), 10, 100, 0, None)
                .unwrap()
        });
    });
    index
        .seal(&ByteBuffersDirectory::new(), 0)
        .unwrap()
        .unwrap();
    let snapshot = index.snapshot(DOCS / 100).unwrap();
    g.bench_function("sealed", |b| {
        b.iter(|| {
            snapshot
                .knn("vec", black_box(&target), 10, 100, 0, None)
                .unwrap()
        });
    });
    g.finish();
}

/// The rows whose number is below a share of all, as a filter that a point
/// range answers: named in a buffer and in a segment.
fn filters(c: &mut Criterion) {
    let mut g = c.benchmark_group("filter_columns");
    let field = FieldInfo::new("n", 0).with_points(1, 1, 8).with_doc_values(
        DocValuesType::Numeric,
        DocValuesSkipIndexType::None,
        -1,
    );
    let index = VersionedIndex::new(Schema::new(vec![field]).unwrap()).unwrap();
    for ts in 1..=DOCS / 100 {
        let from = (ts - 1) * 100;
        let batch = (from..from + 100)
            .map(|k| {
                let n = i64::try_from(k * 7_919 % 1_000).unwrap();
                Change::upsert(
                    k.to_be_bytes(),
                    Document::default().with_long(0, n).with_number(0, n),
                )
            })
            .collect();
        index.apply(ts, batch).unwrap();
    }
    for part in ["buffered", "sealed"] {
        let snapshot = index.snapshot(DOCS / 100).unwrap();
        for (name, below) in [("half", 500), ("tenth", 100), ("hundredth", 10)] {
            let range = PointRangeQuery {
                field: "n".into(),
                num_dims: 1,
                bytes_per_dim: 8,
                lower: pack_i64(0).to_vec(),
                upper: pack_i64(below - 1).to_vec(),
            };
            let only = Clause::Extended(Box::new(ExtendedQuery::PointRange(range)));
            let filter = Clause::from(BooleanQuery::new().with_filter([only]));
            g.bench_function(format!("{part}/{name}"), |b| {
                b.iter(|| snapshot.columns(&[], Some(black_box(&filter))).unwrap());
            });
        }
        if part == "buffered" {
            index
                .seal(&ByteBuffersDirectory::new(), 0)
                .unwrap()
                .unwrap();
        }
    }
    g.finish();
}

/// Four sealed segments of `DOCS / 4` rows, a quarter of each written again
/// by the later ones, into one.
fn merges(c: &mut Criterion) {
    let mut rng = Rng(9);
    let dirs: Vec<ByteBuffersDirectory> = (0..4).map(|_| ByteBuffersDirectory::new()).collect();
    let index = VersionedIndex::new(text()).unwrap();
    let per = DOCS / 4;
    for (ts, dir) in (1u64..).zip(&dirs) {
        let from = (ts - 1) * per * 3 / 4;
        index.apply(ts, commit(&mut rng, from..from + per)).unwrap();
        index.seal(dir, 0).unwrap().unwrap();
    }
    let sources: Vec<&dyn Directory> = dirs.iter().map(|d| d as &dyn Directory).collect();
    let mut g = c.benchmark_group("merge");
    g.throughput(Throughput::Elements(DOCS));
    g.sample_size(10);
    g.bench_function("four_segments", |b| {
        b.iter_batched(
            || VersionedIndex::open(text(), &sources).unwrap(),
            |index| {
                let into = ByteBuffersDirectory::new();
                index.merge(&sources, &into, 4).unwrap()
            },
            BatchSize::PerIteration,
        )
    });
    g.finish();
}

/// Opening the index again: a segment, and one with the ends of a tenth of
/// its versions.
fn opens(c: &mut Criterion) {
    let index = VersionedIndex::new(text()).unwrap();
    let dirs = [ByteBuffersDirectory::new(), ByteBuffersDirectory::new()];
    let mut ts = 0;
    let rows = (0..DOCS).step_by(100).map(|from| (from, 1));
    let again = (0..DOCS / 10).step_by(100).map(|from| (from, 10));
    for (from, spread) in rows.chain(again) {
        if (from, spread) == (0, 10) {
            index.seal(&dirs[0], 0).unwrap().unwrap();
        }
        ts += 1;
        let row = |k: u64| {
            let doc = Document::default().with_text(0, &[format!("w{}", k % 1000)]);
            Change::upsert((k * spread).to_be_bytes(), doc)
        };
        index
            .apply(ts, (from..from + 100).map(row).collect())
            .unwrap();
    }
    index.seal(&dirs[1], 0).unwrap().unwrap();
    let dirs: Vec<&dyn Directory> = dirs.iter().map(|d| d as _).collect();
    let mut g = c.benchmark_group("open");
    for (name, at) in [("newest_snapshot", ts), ("older_snapshot", DOCS / 200)] {
        g.bench_function(name, |b| {
            b.iter(|| {
                let index = VersionedIndex::open(text(), &dirs).unwrap();
                black_box(index.snapshot(at).unwrap().len())
            });
        });
    }
    g.finish();
}

criterion_group!(
    benches,
    commits,
    opens,
    commit_then_snapshot,
    searches,
    filters,
    sorts,
    nearest,
    merges
);
criterion_main!(benches);
