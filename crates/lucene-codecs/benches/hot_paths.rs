//! Microbenchmarks for the read-path decode loops that are actually wired
//! up end to end in this port (see `docs/parity.md`): bit-packed monotonic
//! sequence lookup, stored-fields document decode (LZ4), BKD point
//! decoding, and per-doc numeric doc-values lookup. Each reuses real
//! Java-Lucene-produced fixture bytes from `fixtures/data/` (the same ones
//! the differential tests in `crates/lucene-codecs/tests/` verify against)
//! rather than synthetic data, so timings track something representative
//! of real segments.
//!
//! Run with: `cargo bench -p lucene-codecs`
// Test-support code opts out of the arithmetic gate at the file boundary:
// the gate exists for values read off disk in production decode paths, not
// for a fixture builder's own index arithmetic. See
// `docs/arithmetic-gate.md`.
#![allow(clippy::arithmetic_side_effects)]

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use lucene_codecs::hnsw::HnswGraphView as _;
use lucene_codecs::{
    blocktree, direct_monotonic, doc_values as ndv, field_infos, hnsw, hnsw_vectors, points,
    postings, postings_writer, stored_fields, vectors,
};

fn fixtures_dir() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/data/").to_string()
}

fn id_from_hex(hex: &str) -> [u8; 16] {
    let mut id = [0u8; 16];
    for i in 0..16 {
        id[i] = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    id
}

struct Manifest {
    kv: Vec<(String, String)>,
}

impl Manifest {
    fn load(sub_dir: &str) -> Self {
        let text =
            std::fs::read_to_string(format!("{}{}/manifest.properties", fixtures_dir(), sub_dir))
                .expect("run fixtures generator first");
        let kv = text
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Manifest { kv }
    }

    fn get(&self, key: &str) -> &str {
        self.kv
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
            .unwrap_or_else(|| panic!("manifest key {key} missing"))
    }
}

/// `DirectMonotonicReader.get` bit-unpacking, at 16384 values/block -- the
/// same per-block granularity `Lucene90DocValuesFormat` uses for variable-
/// length binary doc-values address arrays.
fn bench_direct_monotonic_get(c: &mut Criterion) {
    const NUM_VALUES: i64 = 16384;
    const BLOCK_SHIFT: u32 = 10; // 1024 values/block, matches typical DV address blocks
    let values: Vec<i64> = (0..NUM_VALUES).map(|i| i * 7 + (i % 5)).collect();
    let (meta_bytes, data) = direct_monotonic::write(&values, BLOCK_SHIFT);
    let mut input = lucene_store::SliceInput::new(&meta_bytes);
    let meta = direct_monotonic::load_meta(&mut input, NUM_VALUES, BLOCK_SHIFT).unwrap();

    c.bench_function("direct_monotonic/get_block", |b| {
        b.iter(|| {
            let mut sum: i64 = 0;
            for i in 0..NUM_VALUES {
                sum = sum.wrapping_add(direct_monotonic::get(&data, &meta, black_box(i)).unwrap());
            }
            black_box(sum)
        })
    });
}

/// `StoredFieldsReader::document` -- per-document LZ4 chunk decompress plus
/// field decode, using the real `.fdt`/`.fdx`/`.fdm` fixture (6 docs, one
/// field of every supported type).
fn bench_stored_fields_document(c: &mut Criterion) {
    let manifest = Manifest::load("stored_fields_index");
    let dir = format!("{}stored_fields_index/", fixtures_dir());
    let id = id_from_hex(manifest.get("id_hex"));
    let fdt = std::fs::read(format!("{dir}{}.raw", manifest.get("fdt_file_name"))).unwrap();
    let fdx = std::fs::read(format!("{dir}{}.raw", manifest.get("fdx_file_name"))).unwrap();
    let fdm = std::fs::read(format!("{dir}{}.raw", manifest.get("fdm_file_name"))).unwrap();
    let max_doc: i32 = manifest.get("max_doc").parse().unwrap();

    let reader = stored_fields::open(&fdt, &fdx, &fdm, &id, "").unwrap();
    c.bench_function("stored_fields/document_all_docs", |b| {
        b.iter(|| {
            for doc_id in 0..max_doc {
                black_box(reader.document(black_box(doc_id)).unwrap());
            }
        })
    });
}

/// `PointsReader::decode_all_points` -- BKD leaf decode across ~2000 points
/// (several leaves past the default 512-points-per-leaf threshold).
fn bench_points_decode_all(c: &mut Criterion) {
    let manifest = Manifest::load("points_index");
    let dir = format!("{}points_index/", fixtures_dir());
    let id = id_from_hex(manifest.get("id_hex"));
    let kdm = std::fs::read(format!("{dir}{}.raw", manifest.get("kdm_file_name"))).unwrap();
    let kdi = std::fs::read(format!("{dir}{}.raw", manifest.get("kdi_file_name"))).unwrap();
    let kdd = std::fs::read(format!("{dir}{}.raw", manifest.get("kdd_file_name"))).unwrap();
    let field_number: i32 = manifest.get("field_number").parse().unwrap();

    let reader = points::open(&kdm, &kdi, &kdd, &id, "").unwrap();
    c.bench_function("points/decode_all_points", |b| {
        b.iter(|| black_box(reader.decode_all_points(black_box(field_number)).unwrap()))
    });

    // Pruning (`intersect`, the port of `PointValues.intersect`) vs. the
    // decode-everything-and-filter shape `lucene-search`'s points query
    // still uses. Same answer, different cost: `range_query` never touches a
    // leaf whose cell is outside the box, and decodes only doc ids (not
    // packed values) for leaves entirely inside it.
    let points = reader.decode_all_points(field_number).unwrap();
    let mut values: Vec<Vec<u8>> = points.iter().map(|p| p.packed_value.clone()).collect();
    values.sort();
    // A ~1%-selectivity window in the middle of the value range.
    let lo = values[values.len() / 2].clone();
    let hi = values[(values.len() / 2 + values.len() / 100).min(values.len() - 1)].clone();
    c.bench_function("points/range_query_selective", |b| {
        b.iter(|| {
            black_box(
                reader
                    .range_query(black_box(field_number), &lo, &hi)
                    .unwrap(),
            )
        })
    });
    // The Java fixture is only 1333 points => 3 leaves, so pruning there is
    // capped at ~3x by construction. This synthetic 200k-point / 391-leaf
    // tree (written by this port's own `points::write`, read back through
    // its own reader) shows the asymptotic shape: a selective query touches
    // O(log n) inner nodes and a handful of leaves instead of all of them.
    let synthetic: Vec<(i32, Vec<u8>)> = (0..200_000i32)
        .map(|i| {
            let v = (i as i64).wrapping_mul(2_654_435_761) % 1_000_000_007;
            (
                i,
                ((v as u64) ^ 0x8000_0000_0000_0000).to_be_bytes().to_vec(),
            )
        })
        .collect();
    let (big_kdm, big_kdi, big_kdd) = points::write(
        &[points::WritePointsField {
            field_number: 0,
            num_dims: 1,
            num_index_dims: 1,
            bytes_per_dim: 8,
            points: synthetic,
        }],
        points::DEFAULT_MAX_POINTS_IN_LEAF_NODE,
        &id,
        "",
    )
    .unwrap();
    let big = points::open(&big_kdm, &big_kdi, &big_kdd, &id, "").unwrap();
    {
        let mut group = c.benchmark_group("points");
        group.sample_size(20);
        // `write_packed`, the flat layout a flush hands the BKD writer.
        let field = points::PackedPointsField {
            field_number: 0,
            num_dims: 1,
            num_index_dims: 1,
            bytes_per_dim: 8,
            docs: (0..200_000i32).collect(),
            values: (0..200_000i64)
                .flat_map(|i| {
                    let v = i.wrapping_mul(2_654_435_761) % 1_000_000_007;
                    ((v as u64) ^ 0x8000_0000_0000_0000).to_be_bytes()
                })
                .collect(),
        };
        group.bench_function("write_packed_200k_1d", |b| {
            b.iter(|| {
                black_box(
                    points::write_packed(
                        vec![field.clone()],
                        points::DEFAULT_MAX_POINTS_IN_LEAF_NODE,
                        200_000,
                        &id,
                        "",
                    )
                    .unwrap(),
                )
            })
        });
        let field2 = points::PackedPointsField {
            field_number: 0,
            num_dims: 2,
            num_index_dims: 2,
            bytes_per_dim: 4,
            docs: (0..200_000i32).collect(),
            values: (0..200_000u32)
                .flat_map(|i| {
                    let x = i.wrapping_mul(2_654_435_761);
                    let y = i.wrapping_mul(40_503).rotate_left(7);
                    let mut v = [0u8; 8];
                    v[..4].copy_from_slice(&x.to_be_bytes());
                    v[4..].copy_from_slice(&y.to_be_bytes());
                    v
                })
                .collect(),
        };
        group.bench_function("write_packed_200k_2d", |b| {
            b.iter(|| {
                black_box(
                    points::write_packed(
                        vec![field2.clone()],
                        points::DEFAULT_MAX_POINTS_IN_LEAF_NODE,
                        200_000,
                        &id,
                        "",
                    )
                    .unwrap(),
                )
            })
        });
        group.finish();
    }
    let mut big_values: Vec<Vec<u8>> = big
        .decode_all_points(0)
        .unwrap()
        .into_iter()
        .map(|p| p.packed_value)
        .collect();
    big_values.sort();
    let big_lo = big_values[big_values.len() / 2].clone();
    let big_hi = big_values[big_values.len() / 2 + big_values.len() / 1000].clone();
    c.bench_function("points/range_query_selective_200k", |b| {
        b.iter(|| black_box(big.range_query(black_box(0), &big_lo, &big_hi).unwrap()))
    });
    c.bench_function("points/decode_all_then_filter_selective_200k", |b| {
        b.iter(|| {
            let out: Vec<i32> = big
                .decode_all_points(black_box(0))
                .unwrap()
                .into_iter()
                .filter(|p| p.packed_value >= big_lo && p.packed_value <= big_hi)
                .map(|p| p.doc_id)
                .collect();
            black_box(out)
        })
    });

    c.bench_function("points/decode_all_then_filter_selective", |b| {
        b.iter(|| {
            let out: Vec<i32> = reader
                .decode_all_points(black_box(field_number))
                .unwrap()
                .into_iter()
                .filter(|p| p.packed_value >= lo && p.packed_value <= hi)
                .map(|p| p.doc_id)
                .collect();
            black_box(out)
        })
    });
}

/// `doc_values::numeric_value` -- per-doc numeric doc-values lookup. The
/// fixture segment is only 5 docs (small by construction of the
/// differential-test generator), so this loops over it many times per
/// `iter()` to get a stable per-call measurement rather than reflecting a
/// realistic single-block size like the other benchmarks here.
fn bench_doc_values_numeric_value(c: &mut Criterion) {
    let manifest = Manifest::load("doc_values_index");
    let dir = format!("{}doc_values_index/", fixtures_dir());
    let id = id_from_hex(manifest.get("id_hex"));
    let fnm = std::fs::read(format!("{dir}{}.raw", manifest.get("fnm_file_name"))).unwrap();
    let fis = field_infos::parse(&fnm, &id, "").unwrap();
    let meta_buf = std::fs::read(format!("{dir}{}.raw", manifest.get("dvm_file_name"))).unwrap();
    let data_buf = std::fs::read(format!("{dir}{}.raw", manifest.get("dvd_file_name"))).unwrap();
    let segment_name = manifest.get("segment_name");
    let dvm_name = manifest.get("dvm_file_name");
    let suffix = dvm_name
        .strip_prefix(&format!("{segment_name}_"))
        .and_then(|s| s.strip_suffix(".dvm"))
        .unwrap();
    let (_, parsed) = ndv::parse_meta(&meta_buf, &id, suffix, &fis).unwrap();
    let field_number: i32 = manifest
        .get("field_numbers")
        .split(',')
        .find_map(|kv| {
            let (name, num) = kv.split_once(':').unwrap();
            (name == "varying").then(|| num.parse().unwrap())
        })
        .unwrap();
    let entry = parsed.numeric_entry(field_number).unwrap();
    let max_doc: i32 = manifest.get("max_doc").parse().unwrap();

    c.bench_function("doc_values/numeric_value_repeated", |b| {
        b.iter(|| {
            // Repeat over the small fixture segment ~3300x to approximate
            // one 16384-doc block's worth of per-doc lookups.
            let mut sum: i64 = 0;
            for _ in 0..3300 {
                for doc in 0..max_doc {
                    if let Some(v) = ndv::numeric_value(&data_buf, entry, black_box(doc)).unwrap() {
                        sum = sum.wrapping_add(v);
                    }
                }
            }
            black_box(sum)
        })
    });
}

/// Sparse doc-values lookup, at three field cardinalities.
///
/// This one is here to demonstrate a scaling defect rather than to track a
/// speed. `norms::norm_value` and `doc_values`' sparse paths call
/// `indexed_disi::decode_doc_ids`, which decodes the **entire** `IndexedDISI`
/// region into a fresh `Vec<i32>` and then binary-searches it -- so one lookup
/// is O(number of documents with the field) in both time and allocation.
/// Lucene's `IndexedDISI` is a forward-only iterator with a jump table and
/// answers `advance(target)` in roughly constant time.
///
/// Both shapes are measured. `decode_all` is the linear-in-`n` alternative;
/// `cursor` is `DisiCursor`, which walks at most one block header per 65,536
/// documents and should be flat. No Java counterpart: the point is the shape
/// on this side, not a ratio.
fn bench_sparse_doc_values_lookup(c: &mut Criterion) {
    // `indexed_disi::write` never emits a DENSE rank table, so the matching
    // metadata byte is `0xFF` (Java's `denseRankPower == -1`). `0` is not a
    // legal value for that byte and is rejected.
    const NO_RANK: u8 = 0xFF;

    let mut group = c.benchmark_group("indexed_disi/sparse_lookup");
    for n in [1_000usize, 10_000, 100_000] {
        // Every 7th doc present, so the blocks are genuinely SPARSE rather
        // than degenerating to ALL.
        let doc_ids: Vec<i32> = (0..n).map(|i| (i * 7) as i32).collect();
        let (region, jumps) = lucene_codecs::indexed_disi::write(&doc_ids);
        let target = doc_ids[n / 2];
        // The old shape: decode the whole region, then binary-search it.
        group.bench_function(format!("decode_all/n{n}"), |b| {
            b.iter(|| {
                let decoded =
                    lucene_codecs::indexed_disi::decode_doc_ids(black_box(&region), NO_RANK)
                        .unwrap();
                black_box(lucene_codecs::indexed_disi::rank_of(
                    &decoded,
                    black_box(target),
                ));
            });
        });
        // What the sparse doc-values and norms paths do now: a forward-only
        // cursor that walks block headers. Flat in `n` where the above is
        // linear -- that contrast is the finding and the fix in one chart.
        group.bench_function(format!("cursor/n{n}"), |b| {
            b.iter(|| {
                let mut c = lucene_codecs::indexed_disi::DisiCursor::new(
                    black_box(&region),
                    NO_RANK,
                    jumps,
                );
                black_box(c.advance_exact(black_box(target)).unwrap());
            });
        });
    }
    group.finish();
}

/// Sequential `numeric_value` over a real varying-bits-per-value NUMERIC field
/// -- the access pattern a sort or a facet count has.
///
/// `numeric_value` re-reads the per-field jump table and the block header (one
/// byte, one `i64`, one `i32`) for **every value**. Lucene's
/// `VaryingBPVReader.getLongValue` opens with `if (this.block != block)` and
/// keeps the decoded block, paying that once per 16,384-value block instead.
///
/// **The two cases coming out equal is the finding, not a failure of the
/// benchmark.** `stride1` stays inside one block for 16,384 consecutive calls
/// and `stride16k` crosses a block on every call; an implementation that caches
/// the block is much faster on the first and no faster on the second. This
/// port's free-function path is identical on both, because it caches nothing.
/// [`ndv::NumericReader`] is the version that does, and is measured beside it.
///
/// Rust-only: what matters is the difference between access patterns on this
/// side, not a ratio against Java.
fn bench_varying_bpv_numeric(c: &mut Criterion) {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/doc_values_varying_bpv/"
    );
    let text = match std::fs::read_to_string(format!("{dir}manifest.properties")) {
        Ok(t) => t,
        // The fixture is generated, not committed in every checkout; skip
        // rather than fail the whole bench binary.
        Err(_) => return,
    };
    let kv: Vec<(String, String)> = text
        .lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let get = |key: &str| -> String {
        kv.iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| panic!("manifest key {key} missing"))
    };

    let id = id_from_hex(&get("id_hex"));
    let fnm = std::fs::read(format!("{dir}{}.raw", get("fnm_file_name"))).unwrap();
    let fis = field_infos::parse(&fnm, &id, "").unwrap();
    let meta = std::fs::read(format!("{dir}{}.raw", get("dvm_file_name"))).unwrap();
    let data = std::fs::read(format!("{dir}{}.raw", get("dvd_file_name"))).unwrap();

    let segment_name = get("segment_name");
    let dvm = get("dvm_file_name");
    let suffix = dvm
        .strip_prefix(&format!("{segment_name}_"))
        .and_then(|s| s.strip_suffix(".dvm"))
        .expect("unexpected dvm file name shape")
        .to_string();

    let (_, parsed) = ndv::parse_meta(&meta, &id, &suffix, &fis).unwrap();
    let field_number: i32 = get("field_numbers")
        .split(',')
        .find_map(|kv| {
            let (name, num) = kv.split_once(':').unwrap();
            (name == "varying_bpv").then(|| num.parse().unwrap())
        })
        .expect("varying_bpv field missing");
    let entry = parsed.numeric_entry(field_number).unwrap().clone();
    assert!(
        entry.block_shift.is_some(),
        "fixture is not a varying-bits-per-value field, so this measures nothing"
    );
    let max_doc: i32 = get("max_doc").parse().unwrap();

    let mut group = c.benchmark_group("doc_values/varying_bpv");
    // Sequential: thousands of consecutive reads land in one block.
    group.bench_function("stride1", |b| {
        let mut doc = 0i32;
        b.iter(|| {
            doc = (doc + 1) % max_doc;
            black_box(ndv::numeric_value(black_box(&data), &entry, doc).unwrap());
        });
    });
    // Control: one block crossing per call, so per-block setup is unavoidable
    // for either implementation.
    group.bench_function("stride16k", |b| {
        let mut doc = 0i32;
        b.iter(|| {
            doc = (doc + 16384) % max_doc;
            black_box(ndv::numeric_value(black_box(&data), &entry, doc).unwrap());
        });
    });
    // The same two patterns through the block-caching reader.
    group.bench_function("reader_stride1", |b| {
        let mut reader = ndv::NumericReader::new(&data, &entry);
        let mut doc = 0i32;
        b.iter(|| {
            doc = (doc + 1) % max_doc;
            black_box(reader.value(doc).unwrap());
        });
    });
    group.bench_function("reader_stride16k", |b| {
        let mut reader = ndv::NumericReader::new(&data, &entry);
        let mut doc = 0i32;
        b.iter(|| {
            doc = (doc + 16384) % max_doc;
            black_box(reader.value(doc).unwrap());
        });
    });
    group.finish();
}

/// `.doc` postings iteration through [`postings::LazyDocsCursor`] -- the
/// decode-on-demand cursor every scored query walks.
///
/// Two baseline shapes and a boundary sweep:
///
/// - **`tail_block`**: a `docFreq == 200` term, i.e. entirely one group-varint
///   tail block with no level-0 skip header at all. This is what the vast
///   majority of real terms look like, and `refillRemainder` is the only decode
///   involved.
/// - **`full_blocks`**: a `docFreq == 2600` term -- ten full 256-doc
///   `ForUtil`/`PForUtil` blocks plus a 40-doc tail -- which is where the
///   bit-unpacking kernel and the level-0 header walk actually show up.
///
/// - **`sweep`**: scan and jump near 128, 256 and 8192 postings.
///
/// Bytes come from this crate's own writer rather than a fixture, because no
/// checked-in fixture has a term with a tail block big enough to time (the
/// blocktree fixtures top out at a handful of docs per term).
fn bench_postings_lazy_cursor(c: &mut Criterion) {
    use field_infos::{
        DocValuesSkipIndexType, DocValuesType, FieldInfo, FieldInfos, IndexOptions, VectorEncoding,
        VectorSimilarityFunction,
    };

    let seg_id = [7u8; 16];
    let term_with = |name: &[u8], doc_freq: i32| postings_writer::TermPostings {
        term: name.to_vec(),
        // Irregular gaps and freqs, so neither the all-consecutive nor the
        // all-equal fast path stands in for a realistic block.
        docs: {
            let mut doc = -1i32;
            (0..doc_freq)
                .map(|i| {
                    doc += 1 + (i % 7);
                    (doc, 1 + (i % 4))
                })
                .collect()
        },
        ..Default::default()
    };
    // Include the legacy 128-doc boundary, Lucene104's 256-doc
    // blocks, and the 32-block level-1 skip interval.
    let mut terms = vec![term_with(b"big", 2600), term_with(b"small", 200)];
    for n in [127, 128, 129, 255, 256, 257, 8191, 8192, 8193] {
        terms.push(term_with(format!("sweep{n:04}").as_bytes(), n));
    }
    let max_doc = terms
        .iter()
        .flat_map(|t| t.docs.iter())
        .map(|&(d, _)| d)
        .max()
        .unwrap()
        + 1;
    let input = postings_writer::FieldPostingsInput {
        field_number: 0,
        index_options: IndexOptions::DocsAndFreqs,
        // Every list is a prefix of the longest one.
        doc_count: 8193,
        has_payloads: false,
        terms: &terms,
    };
    let out = postings_writer::write_single_field(&input, &seg_id, "").unwrap();

    let field_infos = FieldInfos {
        fields: vec![FieldInfo {
            name: "f".to_string(),
            number: 0,
            store_term_vectors: false,
            omit_norms: false,
            store_payloads: false,
            soft_deletes_field: false,
            parent_field: false,
            index_options: IndexOptions::DocsAndFreqs,
            doc_values_type: DocValuesType::None,
            doc_values_skip_index_type: DocValuesSkipIndexType::None,
            doc_values_gen: -1,
            attributes: Vec::new(),
            point_dimension_count: 0,
            point_index_dimension_count: 0,
            point_num_bytes: 0,
            vector_dimension: 0,
            vector_encoding: VectorEncoding::Float32,
            vector_similarity_function: VectorSimilarityFunction::Euclidean,
        }],
    };
    let fields = blocktree::open(
        &out.tim,
        &out.tip,
        &out.tmd,
        &field_infos,
        &seg_id,
        "",
        max_doc,
    )
    .unwrap();
    let doc_in = postings::DocInput::open(&out.doc, &seg_id, "").unwrap();
    let field = fields.field("f").unwrap();

    let mut group = c.benchmark_group("postings/lazy_cursor");
    for input in &terms {
        let term = input.term.as_slice();
        let name = match term {
            b"small" => "tail_block",
            b"big" => "full_blocks",
            _ => std::str::from_utf8(term).unwrap(),
        };
        let mut cursor = field.lazy_postings(term, &doc_in).unwrap().unwrap();
        for &(doc, freq) in &input.docs {
            assert_eq!(cursor.next_doc().unwrap(), doc);
            assert_eq!(cursor.freq(), Some(freq));
        }
        assert_eq!(cursor.next_doc().unwrap(), postings::NO_MORE_DOCS);
        // Seek to the last posting from a fresh cursor, forcing the skip
        // reader to cross the boundary when the tail contains one doc.
        let (last, freq) = *input.docs.last().unwrap();
        let jump = || {
            let mut cursor = field
                .lazy_postings(black_box(term), &doc_in)
                .unwrap()
                .unwrap();
            (cursor.advance(black_box(last)).unwrap(), cursor.freq())
        };
        assert_eq!(jump(), (last, Some(freq)));
        group.bench_function(format!("advance/{name}"), |b| b.iter(jump));
        group.bench_function(name, |b| {
            b.iter(|| {
                let mut cursor = field.lazy_postings(term, &doc_in).unwrap().unwrap();
                let mut sum = 0i64;
                loop {
                    let doc = cursor.next_doc().unwrap();
                    if doc == postings::NO_MORE_DOCS {
                        break;
                    }
                    sum += doc as i64 + cursor.freq().unwrap() as i64;
                }
                black_box(sum)
            });
        });
    }
    group.finish();
}

/// Brute force vs HNSW on the same 50k x 128-dim field, plus the index-build
/// cost the graph adds.
///
/// The vectors are **clustered** (500 centroids, tight Gaussian-ish spread),
/// not uniform noise. That matters: at 128 dimensions of uniform noise all
/// distances concentrate, there is no neighbourhood structure for a graph to
/// exploit, and both this port and Lucene recover ~15% of the true top-10 --
/// a real property of the data, but a misleading thing to benchmark, because
/// the search terminates early for the wrong reason. Clustered data is the
/// shape a real embedding field has.
///
/// Three arms:
/// - `brute_force_50k_dim128_k10_x25`: the exhaustive `O(n*d)` scan, which is
///   what `Lucene99HnswVectorsReader.search` itself falls back to below its
///   `HNSW_GRAPH_THRESHOLD`. 25 queries per iteration.
/// - `hnsw_50k_dim128_k10_x25`: the same 25 queries through a graph built at
///   Lucene's defaults (`M = 16`, `beamWidth = 100`).
/// - `hnsw_build_50k_dim128`: one whole graph construction, i.e. what the
///   graph costs at flush/merge time to buy the query-side win.
fn bench_vectors_search(c: &mut Criterion) {
    let seg_id = [7u8; 16];
    let dimension = 128usize;
    let count = 50_000i32;
    let clusters = 500usize;
    let mut state = 12_345u64;
    let mut next = move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((state >> 40) as f32 / (1u32 << 24) as f32) - 0.5
    };
    let centroids: Vec<f32> = (0..clusters * dimension).map(|_| next()).collect();
    let data: Vec<f32> = (0..count as usize)
        .flat_map(|i| {
            let base = ((i * 7919) % clusters) * dimension;
            (0..dimension)
                .map(|d| centroids[base + d] + next() * 0.15)
                .collect::<Vec<f32>>()
        })
        .collect();
    // 25 distinct queries per iteration, each a perturbed data point. A single
    // repeated query would sit entirely in cache and converge from the same
    // entry point every time, which flatters the graph by roughly 5x and is
    // not what a query workload looks like.
    const QUERIES: usize = 25;
    let queries: Vec<Vec<f32>> = (0..QUERIES)
        .map(|q| {
            let base = ((q * 1_493) % count as usize) * dimension;
            (0..dimension)
                .map(|d| data[base + d] + next() * 0.2)
                .collect()
        })
        .collect();

    let field = vectors::FlatVectorsField {
        field_number: 0,
        similarity: field_infos::VectorSimilarityFunction::Euclidean,
        dimension: dimension as i32,
        docs: (0..count).collect(),
        values: vectors::FieldVectorData::Float32(data),
    };
    let (vec_bytes, vemf_bytes) =
        vectors::write_flat_vectors(&[field], count, &seg_id, "").unwrap();
    let reader = vectors::FlatVectorsReader::open(&vemf_bytes, &vec_bytes, &seg_id, "").unwrap();
    let values = reader.float_vector_values(0).unwrap();

    let graph = hnsw::HnswGraphBuilder::new(
        values.ord_scorer(),
        hnsw::DEFAULT_MAX_CONN,
        hnsw::DEFAULT_BEAM_WIDTH,
        hnsw::DEFAULT_RAND_SEED,
    )
    .unwrap()
    .build(count)
    .unwrap();

    // The merge's first step on each source graph: the join set.
    c.bench_function("vectors/hnsw_join_set_50k", |b| {
        b.iter(|| black_box(hnsw::compute_join_set(&graph).unwrap().len()))
    });
    let mut group = c.benchmark_group("vectors");
    // Both arms run all 25 queries per iteration, so per-query cost is the
    // reported time / 25 and the two are directly comparable.
    group.bench_function("brute_force_50k_dim128_k10_x25", |b| {
        b.iter(|| {
            for query in &queries {
                black_box(values.exhaustive_search(black_box(query), 10).unwrap());
            }
        })
    });
    group.bench_function("hnsw_50k_dim128_k10_x25", |b| {
        b.iter(|| {
            for query in &queries {
                let mut scorer = values.scorer(black_box(query)).unwrap();
                black_box(
                    hnsw_vectors::search(
                        &mut scorer,
                        Some(&graph),
                        10,
                        u64::MAX,
                        hnsw_vectors::SearchOptions::default(),
                    )
                    .unwrap(),
                );
            }
        })
    });
    group.sample_size(10);
    group.bench_function("hnsw_build_50k_dim128", |b| {
        b.iter(|| {
            black_box(
                hnsw::HnswGraphBuilder::new(
                    values.ord_scorer(),
                    hnsw::DEFAULT_MAX_CONN,
                    hnsw::DEFAULT_BEAM_WIDTH,
                    hnsw::DEFAULT_RAND_SEED,
                )
                .unwrap()
                .build(count)
                .unwrap()
                .size(),
            )
        })
    });
    group.finish();
}

/// `IndexedDISI` cursor state, the way a sort/facet/range scan uses it: **one**
/// cursor walked forward over a whole field, not a fresh one per lookup.
///
/// This is the shape Lucene's `IndexedDISI` is built for -- `index`, `word`,
/// `wordIndex` and `numberOfOnes` all carry across `advanceExact` calls, so a
/// forward walk of a DENSE block reads each of its 1024 words exactly once for
/// the whole block. A cursor that recomputes the rank from the block start on
/// every call reads up to 1024 words *per lookup* instead, which is quadratic
/// in the block's cardinality.
///
/// Three arms, all Rust-only (the point is this port's own scaling):
/// - `dense_forward`: one cursor, every present doc of a DENSE block in order.
/// - `sparse_forward`: the same over a SPARSE block (<= 4095 docs/block).
/// - `dense_random`: a fresh cursor per lookup at a random target, which is the
///   worst case and the one a rank table exists to fix.
fn bench_indexed_disi_cursor(c: &mut Criterion) {
    use lucene_codecs::indexed_disi::{
        write, write_with_dense_rank_power, DisiCursor, DEFAULT_DENSE_RANK_POWER, NO_RANK,
    };

    let mut group = c.benchmark_group("indexed_disi/cursor");

    // 10,000 present docs inside one 65536-doc range: above MAX_ARRAY_LENGTH
    // (4095) and below BLOCK_SIZE, so genuinely DENSE.
    let dense_docs: Vec<i32> = (0..10_000).map(|i| i * 6).collect();
    let (dense_region, dense_jumps) = write(&dense_docs);
    group.bench_function("dense_forward/n10000", |b| {
        b.iter(|| {
            let mut cursor = DisiCursor::new(black_box(&dense_region), NO_RANK, dense_jumps);
            let mut sum = 0usize;
            for &doc in &dense_docs {
                sum += cursor.advance_exact(black_box(doc)).unwrap().unwrap();
            }
            black_box(sum)
        })
    });

    // 4,000 present docs in one range: SPARSE (explicit 16-bit doc ids).
    let sparse_docs: Vec<i32> = (0..4_000).map(|i| i * 16).collect();
    let (sparse_region, sparse_jumps) = write(&sparse_docs);
    group.bench_function("sparse_forward/n4000", |b| {
        b.iter(|| {
            let mut cursor = DisiCursor::new(black_box(&sparse_region), NO_RANK, sparse_jumps);
            let mut sum = 0usize;
            for &doc in &sparse_docs {
                sum += cursor.advance_exact(black_box(doc)).unwrap().unwrap();
            }
            black_box(sum)
        })
    });

    // A fresh cursor per lookup, deep inside the DENSE block: no incremental
    // state can help, so this is what the DENSE rank table is for. Without one
    // the cursor must popcount every word before the target (844 of them here);
    // with one it reads a single rank entry and at most 8 words.
    group.bench_function("dense_random/n10000", |b| {
        let target = dense_docs[9_000];
        b.iter(|| {
            let mut cursor = DisiCursor::new(black_box(&dense_region), NO_RANK, dense_jumps);
            black_box(cursor.advance_exact(black_box(target)).unwrap())
        })
    });
    let (ranked_region, ranked_jumps) =
        write_with_dense_rank_power(&dense_docs, DEFAULT_DENSE_RANK_POWER);
    group.bench_function("dense_random_rank9/n10000", |b| {
        let target = dense_docs[9_000];
        b.iter(|| {
            let mut cursor = DisiCursor::new(
                black_box(&ranked_region),
                DEFAULT_DENSE_RANK_POWER,
                ranked_jumps,
            );
            black_box(cursor.advance_exact(black_box(target)).unwrap())
        })
    });

    group.finish();
}

/// `NumericReader` over a **sparse** NUMERIC field, at three cardinalities.
///
/// The reader composes an `IndexedDISI` cursor with a `LongValues` and holds no
/// per-doc array, like Java's `Lucene90DocValuesProducer`.
///
/// Measured as a full forward walk including construction, which is what a sort
/// or a facet count does. The field is constant-encoded (`bits_per_value == 0`) on purpose so that the
/// value decode is free and what is left is the docs-with-field lookup.
fn bench_sparse_numeric_reader(c: &mut Criterion) {
    let mut group = c.benchmark_group("doc_values/sparse_numeric_reader");
    for n in [1_000i64, 10_000, 100_000] {
        let doc_ids: Vec<i32> = (0..n).map(|i| (i * 7) as i32).collect();
        let (data, data_jumps) = lucene_codecs::indexed_disi::write(&doc_ids);
        let entry = ndv::NumericEntry {
            disi: Default::default(),
            field_number: 0,
            docs_with_field_offset: 0,
            docs_with_field_length: data.len() as i64,
            jump_table_entry_count: data_jumps,
            dense_rank_power: 0xFF,
            num_values: n,
            table: None,
            bits_per_value: 0,
            min_value: 42,
            gcd: 1,
            values_offset: 0,
            values_length: 0,
            block_shift: None,
            value_jump_table_offset: 0,
            adaptive: None,
        };
        // A forward walk over every present doc, construction included.
        group.bench_function(format!("forward/n{n}"), |b| {
            b.iter(|| {
                let mut reader = ndv::NumericReader::new(black_box(&data), black_box(&entry));
                let mut sum = 0i64;
                for &doc in &doc_ids {
                    sum = sum.wrapping_add(reader.value(black_box(doc)).unwrap().unwrap());
                }
                black_box(sum)
            })
        });
        // One lookup, construction included -- the "open a reader, ask one
        // question" pattern, where an O(cardinality) constructor is worst.
        group.bench_function(format!("single/n{n}"), |b| {
            let target = doc_ids[doc_ids.len() / 2];
            b.iter(|| {
                let mut reader = ndv::NumericReader::new(black_box(&data), black_box(&entry));
                black_box(reader.value(black_box(target)).unwrap())
            })
        });
    }
    group.finish();
}

/// `SortedNumericReader::values` over a dense multi-valued field whose values
/// are split into varying-bits-per-value blocks (block magnitudes differ by
/// orders, so the writer picks per-block bit widths): each document's
/// values are read forward, as a sort or facet walks them.
fn bench_sorted_numeric_varying_bpv(c: &mut Criterion) {
    use lucene_codecs::field_infos::{
        DocValuesSkipIndexType, DocValuesType, FieldInfo, FieldInfos, IndexOptions, VectorEncoding,
        VectorSimilarityFunction,
    };
    const DOCS: usize = 60_000;
    let values: Vec<Vec<i64>> = (0..DOCS)
        .map(|d| {
            let block = (2 * d) >> 14;
            let span = 1i64 << (2 + (block * 9) % 40);
            let v = (d as i64 * 7919) % span;
            vec![v, v + 1]
        })
        .collect();
    let id = [3u8; 16];
    let (dvm, dvd, _) = ndv::write_single_dense_sorted_numeric_field(0, &values, &id, "").unwrap();
    let fis = FieldInfos {
        fields: vec![FieldInfo {
            name: "f".into(),
            number: 0,
            store_term_vectors: false,
            omit_norms: false,
            store_payloads: false,
            soft_deletes_field: false,
            parent_field: false,
            index_options: IndexOptions::None,
            doc_values_type: DocValuesType::SortedNumeric,
            doc_values_skip_index_type: DocValuesSkipIndexType::None,
            doc_values_gen: -1,
            attributes: Vec::new(),
            point_dimension_count: 0,
            point_index_dimension_count: 0,
            point_num_bytes: 0,
            vector_dimension: 0,
            vector_encoding: VectorEncoding::Float32,
            vector_similarity_function: VectorSimilarityFunction::Euclidean,
        }],
    };
    let (_, meta) = ndv::parse_meta(&dvm, &id, "", &fis).unwrap();
    let entry = meta.sorted_numeric_entry(0).unwrap();
    assert!(
        entry.numeric.block_shift.is_some(),
        "values did not split into varying-bits-per-value blocks"
    );
    c.bench_function("doc_values/sorted_numeric_varying_bpv_forward", |b| {
        let mut out = Vec::new();
        b.iter(|| {
            let mut r = ndv::SortedNumericReader::new(&dvd, entry);
            let mut sum = 0i64;
            for d in 0..DOCS as i32 {
                r.values(d, &mut out).unwrap();
                sum = sum.wrapping_add(out[0]);
            }
            black_box(sum)
        })
    });

    // A single-width field read a 512-document window at a time, as the
    // aggregations do.
    let narrow: Vec<Vec<i64>> = (0..DOCS as i64).map(|d| vec![d % 97, d % 97 + 3]).collect();
    let (dvm, dvd, _) = ndv::write_single_dense_sorted_numeric_field(0, &narrow, &id, "").unwrap();
    let (_, meta) = ndv::parse_meta(&dvm, &id, "", &fis).unwrap();
    let entry = meta.sorted_numeric_entry(0).unwrap();
    c.bench_function("doc_values/sorted_numeric_fill_window_512", |b| {
        let (mut offsets, mut values) = (Vec::new(), Vec::new());
        b.iter(|| {
            let mut r = ndv::SortedNumericReader::new(&dvd, entry);
            let mut n = 0usize;
            for start in (0..DOCS).step_by(512) {
                let len = 512.min(DOCS - start);
                assert!(r
                    .fill_window(start as i32, len, &mut offsets, &mut values)
                    .unwrap());
                n += values.len();
            }
            black_box(n)
        })
    });
}

/// A dense NUMERIC field under Lucene90's encoding and under `Adaptive90`'s
/// blocks: a full in-order scan (`for_each_value`, as an aggregation over
/// all documents), 512-document windows (`fill_window`) and scattered
/// single-document reads (`value`, as a sort's competitive check), for
/// timestamps (delta blocks) and two-decimal prices (decimal blocks).
fn bench_adaptive_numeric(c: &mut Criterion) {
    use lucene_codecs::field_infos::{
        DocValuesSkipIndexType, DocValuesType, FieldInfo, FieldInfos,
    };
    const DOCS: usize = 1 << 20;
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let mut rnd = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    let mut t = 1_700_000_000_000i64;
    let timestamps: Vec<i64> = (0..DOCS)
        .map(|_| {
            t += (rnd() % 3000) as i64;
            t
        })
        .collect();
    let prices: Vec<i64> = (0..DOCS)
        .map(|_| {
            let bits = ((rnd() % 100_000) as f64 / 100.0).to_bits() as i64;
            bits ^ ((bits >> 63) & 0x7fff_ffff_ffff_ffff)
        })
        .collect();
    let fis = FieldInfos {
        fields: vec![FieldInfo::new("f", 0).with_doc_values(
            DocValuesType::Numeric,
            DocValuesSkipIndexType::None,
            -1,
        )],
    };
    let id = [4u8; 16];
    let mut group = c.benchmark_group("doc_values/adaptive");
    group.sample_size(20);
    for (column, values) in [("timestamp", &timestamps), ("price", &prices)] {
        for format in [
            ndv::Lucene90DocValuesFormat::default(),
            ndv::Lucene90DocValuesFormat::rust_adaptive(),
        ] {
            let suffix = format!("{}_0", format.name());
            let fields = [ndv::DenseField::Numeric(0, values)];
            let (dvm, dvd, _) =
                ndv::write_fields_with_format(&fields, &[], DOCS as i32, &id, &suffix, format)
                    .unwrap();
            let (_, meta) = ndv::parse_meta(&dvm, &id, &suffix, &fis).unwrap();
            let entry = meta.numeric_entry(0).unwrap().clone();
            assert_eq!(entry.adaptive.is_some(), format.is_adaptive());
            let name = format.name();
            group.bench_function(format!("{column}/{name}/scan"), |b| {
                b.iter(|| {
                    let mut sum = 0i64;
                    ndv::NumericReader::new(&dvd, &entry)
                        .for_each_value(0, DOCS as i32, |_, v| sum = sum.wrapping_add(v))
                        .unwrap();
                    black_box(sum)
                })
            });
            group.bench_function(format!("{column}/{name}/fill_window_512"), |b| {
                let mut window = vec![0i64; 512];
                let mut present = vec![0u64; 8];
                b.iter(|| {
                    let mut r = ndv::NumericReader::new(&dvd, &entry);
                    let mut sum = 0i64;
                    for start in (0..DOCS).step_by(512) {
                        r.fill_window(start as i32, &mut window, &mut present)
                            .unwrap();
                        sum = sum.wrapping_add(window[511]);
                    }
                    black_box(sum)
                })
            });
            group.bench_function(format!("{column}/{name}/random_value_64k"), |b| {
                let mut y = 7u64;
                let docs: Vec<i32> = (0..65_536)
                    .map(|_| {
                        y = y.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                        ((y >> 33) % DOCS as u64) as i32
                    })
                    .collect();
                b.iter(|| {
                    let mut r = ndv::NumericReader::new(&dvd, &entry);
                    let mut sum = 0i64;
                    for &d in &docs {
                        sum = sum.wrapping_add(r.value(d).unwrap().unwrap());
                    }
                    black_box(sum)
                })
            });
        }
    }
    group.finish();
}

/// Flushing a dense NUMERIC field whose values share a large GCD (timestamps
/// rounded to the second, in millis): the GCD pass touches every value.
fn bench_numeric_write_gcd(c: &mut Criterion) {
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let values: Vec<i64> = (0..200_000)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            1_700_000_000_000 + (x % 86_400_000) as i64 / 1000 * 1000
        })
        .collect();
    let id = [5u8; 16];
    c.bench_function("doc_values/write_dense_numeric_gcd_200k", |b| {
        b.iter(|| {
            black_box(
                ndv::write_single_dense_numeric_field(0, &values, values.len() as i32, &id, "")
                    .unwrap(),
            )
        })
    });
}

/// Writing one positions-indexed field's postings and terms dictionary:
/// 30k terms with Zipf-like document frequencies (most terms in a handful
/// of documents, a few in thousands), as a text field's flush produces.
fn bench_postings_write(c: &mut Criterion) {
    use field_infos::IndexOptions;
    const DOCS: i32 = 20_000;
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    let mut rnd = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    let mut terms: Vec<postings_writer::TermPostings> = (0..30_000u32)
        .map(|t| {
            let df = (DOCS as u32 / (t + 1)).max(1 + (t % 3)) as usize;
            let step = (DOCS as usize / df).max(1);
            let docs: Vec<(i32, i32)> = (0..df)
                .map(|k| ((k * step) as i32, 1 + (rnd() % 3) as i32))
                .collect();
            let positions = docs
                .iter()
                .map(|&(_, f)| (0..f).map(|p| p * 5 + (rnd() % 5) as i32).collect())
                .collect();
            postings_writer::TermPostings {
                term: format!("term{:06}{}", rnd() % 1_000_000, t).into_bytes(),
                docs,
                positions,
                ..Default::default()
            }
        })
        .collect();
    terms.sort_by(|a, b| a.term.cmp(&b.term));
    let input = postings_writer::FieldPostingsInput {
        field_number: 0,
        index_options: IndexOptions::DocsAndFreqsAndPositions,
        doc_count: DOCS,
        has_payloads: false,
        terms: &terms,
    };
    let id = [9u8; 16];
    let mut group = c.benchmark_group("postings_write");
    group.sample_size(20);
    group.bench_function("text_field_30k_terms", |b| {
        b.iter(|| black_box(postings_writer::write_single_field(&input, &id, "").unwrap()))
    });
    group.finish();

    // The same dictionary, read: exact seeks of every 7th term from 1 and
    // from 4 threads at once on one shared field, as concurrent searches
    // over one segment do.
    use field_infos::{
        DocValuesSkipIndexType, DocValuesType, FieldInfo, FieldInfos, VectorEncoding,
        VectorSimilarityFunction,
    };
    let out = postings_writer::write_single_field(&input, &id, "").unwrap();
    let fis = FieldInfos {
        fields: vec![FieldInfo {
            name: "f".to_string(),
            number: 0,
            store_term_vectors: false,
            omit_norms: false,
            store_payloads: false,
            soft_deletes_field: false,
            parent_field: false,
            index_options: IndexOptions::DocsAndFreqsAndPositions,
            doc_values_type: DocValuesType::None,
            doc_values_skip_index_type: DocValuesSkipIndexType::None,
            doc_values_gen: -1,
            attributes: Vec::new(),
            point_dimension_count: 0,
            point_index_dimension_count: 0,
            point_num_bytes: 0,
            vector_dimension: 0,
            vector_encoding: VectorEncoding::Float32,
            vector_similarity_function: VectorSimilarityFunction::Euclidean,
        }],
    };
    let fields = blocktree::open(&out.tim, &out.tip, &out.tmd, &fis, &id, "", DOCS).unwrap();
    let field = fields.field("f").unwrap();
    let probes: Vec<&[u8]> = terms.iter().step_by(7).map(|t| t.term.as_slice()).collect();
    let mut group = c.benchmark_group("blocktree_seek");
    group.sample_size(20);
    for threads in [1usize, 4] {
        group.bench_function(format!("seek_exact_4k_terms_x{threads}_threads"), |b| {
            b.iter(|| {
                std::thread::scope(|s| {
                    for t in 0..threads {
                        let probes = &probes;
                        s.spawn(move || {
                            let mut found = 0usize;
                            for p in probes.iter().skip(t % 3) {
                                found += usize::from(field.try_seek_exact(p).unwrap().is_some());
                            }
                            black_box(found)
                        });
                    }
                })
            })
        });
    }
    group.finish();

    // `CompiledAutomaton.getTermsEnum` (NORMAL) over the same dictionary:
    // the block-tree walk stepping the compiled byte automaton.
    let compile = |pattern: &str| {
        use lucene_util::automaton::{operations, CompiledAutomaton, RegExp};
        let a = RegExp::with_flags(pattern, RegExp::ALL, 0)
            .unwrap()
            .to_automaton()
            .unwrap();
        let a = operations::determinize(&a, operations::DEFAULT_DETERMINIZE_WORK_LIMIT).unwrap();
        let finite = operations::is_finite(&a).unwrap();
        CompiledAutomaton::with_options(&a, finite, true, false).unwrap()
    };
    let mut group = c.benchmark_group("blocktree_compiled_terms");
    group.sample_size(20);
    for (name, pattern) in [
        ("prefix_digit", "term0[0-3][0-9]*"),
        ("wildcard_mid", "term.*7.*"),
    ] {
        let compiled = compile(pattern);
        group.bench_function(name, |b| {
            b.iter(|| black_box(field.compiled_terms(&compiled).count()))
        });
    }
    group.finish();

    // The whole-dictionary dump the alternate postings formats re-encode from.
    let mut group = c.benchmark_group("blocktree_dump");
    group.sample_size(20);
    group.bench_function("dictionary_fields_30k_terms", |b| {
        b.iter(|| black_box(fields.dictionary_fields(&fis).unwrap().len()))
    });
    group.finish();
}

/// Compiling a 200k-key FST with suffix sharing (`NodeHash`), as a
/// suggester or a memory/FST terms codec does at flush.
fn bench_fst_compile(c: &mut Criterion) {
    use lucene_codecs::fst::{InputType, PositiveIntOutputs};
    use lucene_codecs::fst_compiler::{FstCompiler, FstCompilerBuilder};
    let mut keys: Vec<Vec<i32>> = (0..200_000u32)
        .map(|i| {
            format!("{:x}-suffix{}", i.wrapping_mul(2_654_435_761), i % 97)
                .bytes()
                .map(i32::from)
                .collect()
        })
        .collect();
    keys.sort();
    keys.dedup();
    let mut group = c.benchmark_group("fst");
    group.sample_size(10);
    group.bench_function("compile_200k", |b| {
        b.iter(|| {
            let mut fc: FstCompiler<PositiveIntOutputs> =
                FstCompilerBuilder::new(InputType::Byte1).build();
            for (i, k) in keys.iter().enumerate() {
                fc.add(k, i as i64 % 1000).unwrap();
            }
            black_box(fc.compile())
        })
    });
    group.finish();
}

/// The wildcard/regexp n-gram index over a 100k-term dictionary: the build
/// (two map lookups per term byte) and a candidate query.
fn bench_term_ngram(c: &mut Criterion) {
    use lucene_codecs::term_ngram::{grams_of, padded, TermNgramIndex};
    let mut s = 0x2545_f491_4f6c_dd1du64;
    let mut terms: Vec<Vec<u8>> = (0..100_000)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let len = 4 + (s % 9) as usize;
            (0..len)
                .map(|i| b'a' + ((s >> (i * 5)) % 26) as u8)
                .collect()
        })
        .collect();
    terms.sort();
    terms.dedup();
    c.bench_function("term_ngram/build_100k", |b| {
        b.iter(|| black_box(TermNgramIndex::build(terms.iter().map(Vec::as_slice)).unwrap()))
    });
    let index = TermNgramIndex::build(terms.iter().map(Vec::as_slice)).unwrap();
    let (mut sym, mut keys) = (Vec::new(), Vec::new());
    padded(b"abc", &mut sym);
    grams_of(&sym, &mut keys);
    c.bench_function("term_ngram/candidates_abc", |b| {
        b.iter(|| black_box(index.candidates(&keys, usize::MAX)))
    });
}

/// `FuzzyMatch::edits` over 100k candidate terms, as a fuzzy scan tests
/// every term of a block.
fn bench_fuzzy_edits(c: &mut Criterion) {
    use lucene_codecs::fuzzy::FuzzyMatch;
    let mut s = 0x9e37_79b9_7f4a_7c15u64;
    let terms: Vec<Vec<u8>> = (0..100_000)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let len = 5 + (s % 6) as usize;
            (0..len)
                .map(|i| b'a' + ((s >> (i * 5)) % 6) as u8)
                .collect()
        })
        .collect();
    let m = FuzzyMatch::new(b"abcdef", 2, 1, true);
    c.bench_function("fuzzy/edits_100k", |b| {
        b.iter(|| terms.iter().filter(|t| m.edits(t).is_some()).count())
    });
}

/// The one-dimensional BKD merge (`BKDWriter.merge`) of 10 sorted 50k-point
/// sources, as an IntPoint/LongPoint merge runs it.
fn bench_bkd_merge_1d(c: &mut Criterion) {
    use lucene_codecs::bkd_writer::{
        BkdConfig, BkdError, BkdWriter, SortedPoints, VERSION_CURRENT,
    };
    struct Sorted<'a>(&'a [(Vec<u8>, i32)], usize);
    impl SortedPoints for Sorted<'_> {
        type Error = BkdError;
        fn advance(&mut self) -> Result<bool, BkdError> {
            self.1 += 1;
            Ok(self.1 <= self.0.len())
        }
        fn point(&self) -> (&[u8], i32) {
            let (value, doc) = &self.0[self.1 - 1];
            (value, *doc)
        }
    }
    const SOURCES: usize = 10;
    const PER: usize = 50_000;
    let segs: Vec<Vec<(Vec<u8>, i32)>> = (0..SOURCES)
        .map(|s| {
            let mut pts: Vec<(Vec<u8>, i32)> = (0..PER)
                .map(|i| {
                    let v = ((i * SOURCES + s) as u64).wrapping_mul(2_654_435_761) as u32;
                    (v.to_be_bytes().to_vec(), (s * PER + i) as i32)
                })
                .collect();
            pts.sort();
            pts
        })
        .collect();
    let config = BkdConfig::new(1, 1, 4, 512).unwrap();
    c.bench_function("points/merge_1d_10x50k", |b| {
        b.iter(|| {
            let sources: Vec<Sorted<'_>> = segs.iter().map(|s| Sorted(s, 0)).collect();
            let mut w = BkdWriter::new(
                SOURCES * PER,
                None,
                "_m",
                config,
                16.0,
                (SOURCES * PER) as u64,
                VERSION_CURRENT,
            )
            .unwrap();
            let mut data = lucene_codecs::spill_output::SpillOutput::default();
            black_box(w.merge(&mut data, sources).unwrap());
            black_box(data.len())
        })
    });
}

/// BYTE-encoded vector similarity over 384 dims, the per-candidate call of
/// `ByteVectorScorer` during an HNSW search or graph build.
fn bench_byte_similarity(c: &mut Criterion) {
    let a: Vec<u8> = (0..384u32)
        .map(|i| (i.wrapping_mul(37) % 256) as u8)
        .collect();
    let b: Vec<u8> = (0..384u32)
        .map(|i| (i.wrapping_mul(91) % 256) as u8)
        .collect();
    c.bench_function("vectors/byte_dot_384", |bch| {
        bch.iter(|| lucene_codecs::vectors::dot_product_bytes(black_box(&a), black_box(&b)))
    });
    c.bench_function("vectors/byte_square_384", |bch| {
        bch.iter(|| lucene_codecs::vectors::square_distance_bytes(black_box(&a), black_box(&b)))
    });
    c.bench_function("vectors/byte_cosine_384", |bch| {
        bch.iter(|| lucene_codecs::vectors::cosine_bytes(black_box(&a), black_box(&b)))
    });
}

/// A 2-D BKD build that spills: 300k points against a 0.05 MB heap budget, so
/// the radix partitions read their ranges back from the offline temp file.
fn bench_bkd_offline_2d(c: &mut Criterion) {
    use lucene_codecs::bkd_writer::{BkdConfig, BkdWriter, VERSION_CURRENT};
    const N: usize = 300_000;
    let points: Vec<[u8; 8]> = (0..N as u64)
        .map(|i| {
            let x = i.wrapping_mul(2_654_435_761) as u32;
            let y = i.wrapping_mul(40_503).rotate_left(7) as u32;
            let mut p = [0u8; 8];
            p[..4].copy_from_slice(&x.to_be_bytes());
            p[4..].copy_from_slice(&y.to_be_bytes());
            p
        })
        .collect();
    let config = BkdConfig::new(2, 2, 4, 512).unwrap();
    c.bench_function("points/offline_2d_300k", |b| {
        b.iter(|| {
            let temp = lucene_store::ByteBuffersDirectory::new();
            let mut w = BkdWriter::new(
                N,
                Some(&temp),
                "_t",
                config,
                0.05,
                N as u64,
                VERSION_CURRENT,
            )
            .unwrap();
            for (doc, p) in points.iter().enumerate() {
                w.add(p, doc as i32).unwrap();
            }
            let mut data = lucene_codecs::spill_output::SpillOutput::default();
            black_box(w.finish(&mut data).unwrap());
            black_box(data.len())
        })
    });
}

/// `decode_doc_ids` over 16 DENSE blocks (a third of each block's docs), the
/// segment-open decode of a sparse norms or soft-deletes field.
fn bench_indexed_disi_decode(c: &mut Criterion) {
    use lucene_codecs::indexed_disi::{decode_doc_ids, write, NO_RANK};
    let docs: Vec<i32> = (0..16 * 65_536).filter(|d| d % 3 == 0).collect();
    let (region, _) = write(&docs);
    c.bench_function("indexed_disi/decode_dense_16_blocks", |b| {
        b.iter(|| black_box(decode_doc_ids(black_box(&region), NO_RANK).unwrap().len()))
    });
}

/// Flushing a 20k x 256 COSINE field through the 7-bit scalar quantizer.
fn bench_scalar_quantized_flush(c: &mut Criterion) {
    use lucene_codecs::field_infos::VectorSimilarityFunction;
    use lucene_codecs::scalar_quantized_vectors::{
        QuantizedVectorsField, ScalarQuantizedVectorsWriter,
    };
    use lucene_util::quantization::ScalarEncoding;
    const N: usize = 20_000;
    const DIM: usize = 256;
    let mut x = 0x9E37_79B9u32;
    let vectors: Vec<f32> = (0..N * DIM)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x % 2001) as f32 / 1000.0 - 1.0
        })
        .collect();
    let docs: Vec<i32> = (0..N as i32).collect();
    let mut group = c.benchmark_group("scalar_quantized");
    group.sample_size(10);
    group.bench_function("flush_cosine_20k_x256", |b| {
        b.iter(|| {
            let mut w = ScalarQuantizedVectorsWriter::new(
                ScalarEncoding::SevenBit,
                N as i32,
                &[7u8; 16],
                "",
            );
            w.write_field(&QuantizedVectorsField {
                field_number: 0,
                similarity: VectorSimilarityFunction::Cosine,
                dimension: DIM as i32,
                docs: &docs,
                vectors: &vectors,
            })
            .unwrap();
            black_box(w.finish().1.len())
        })
    });
    group.finish();
}

/// Term-vector flush through the callback writer: 2,000 documents, one field
/// with positions and offsets, 60 terms of frequency 2 each.
fn bench_term_vectors_flush(c: &mut Criterion) {
    use lucene_codecs::field_infos::{
        DocValuesSkipIndexType, DocValuesType, FieldInfo, IndexOptions, VectorEncoding,
        VectorSimilarityFunction,
    };
    use lucene_codecs::term_vectors_writer::{
        NativeTermVectorsWriter, TermVectorsWriteSink, TermVectorsWriteState,
    };
    const DOCS: i32 = 2_000;
    let info = FieldInfo {
        name: "body".to_string(),
        number: 0,
        store_term_vectors: true,
        omit_norms: false,
        store_payloads: false,
        soft_deletes_field: false,
        parent_field: false,
        index_options: IndexOptions::DocsAndFreqsAndPositionsAndOffsets,
        doc_values_type: DocValuesType::None,
        doc_values_skip_index_type: DocValuesSkipIndexType::None,
        doc_values_gen: -1,
        attributes: Vec::new(),
        point_dimension_count: 0,
        point_index_dimension_count: 0,
        point_num_bytes: 0,
        vector_dimension: 0,
        vector_encoding: VectorEncoding::Float32,
        vector_similarity_function: VectorSimilarityFunction::Euclidean,
    };
    let terms: Vec<Vec<u8>> = (0..60)
        .map(|t| format!("term{t:03}").into_bytes())
        .collect();
    let id = [5u8; 16];
    c.bench_function("term_vectors/flush_2k_docs_60_terms", |b| {
        b.iter(|| {
            let dir = lucene_store::ByteBuffersDirectory::new();
            let mut w = NativeTermVectorsWriter::new(TermVectorsWriteState {
                directory: &dir,
                segment: "_0",
                id: &id,
                suffix: "",
                max_doc: DOCS,
                format: None,
            })
            .unwrap();
            for doc in 0..DOCS {
                w.start_document(1).unwrap();
                w.start_field(&info, terms.len() as i32, true, true, false)
                    .unwrap();
                for (t, term) in terms.iter().enumerate() {
                    w.start_term(term, 2).unwrap();
                    for k in 0..2 {
                        let pos = (t as i32) * 2 + k + doc % 3;
                        w.add_position(pos, pos * 6, pos * 6 + 5, None).unwrap();
                    }
                    w.finish_term().unwrap();
                }
                w.finish_field().unwrap();
                w.finish_document().unwrap();
            }
            w.finish(DOCS).unwrap();
            w.close().unwrap();
        })
    });
}

/// A completion field's flush: 20,000 suggestions over 10,000 analyzed
/// forms, each payload carrying its surface form, weight and type byte.
fn bench_completion_flush(c: &mut Criterion) {
    use lucene_codecs::completion::{CompletionFieldWriter, TermDoc};
    let mut terms: Vec<(Vec<u8>, Vec<TermDoc>)> = (0..10_000u32)
        .map(|t| {
            let term = format!("sugg{:05}", t).into_bytes();
            let docs = (0..2)
                .map(|d| {
                    let surface = format!("Suggestion {t} v{d}").into_bytes();
                    let mut p = vec![surface.len() as u8];
                    p.extend_from_slice(&surface);
                    p.push(((t * 7 + d) % 100 + 1) as u8);
                    p.push(0);
                    TermDoc {
                        doc_id: (t * 2 + d) as i32,
                        payloads: vec![p],
                    }
                })
                .collect();
            (term, docs)
        })
        .collect();
    terms.sort_by(|a, b| a.0.cmp(&b.0));
    let mut group = c.benchmark_group("completion");
    group.sample_size(20);
    group.bench_function("flush_10k_terms_20k_suggestions", |b| {
        b.iter(|| {
            let mut w = CompletionFieldWriter::new();
            for (term, docs) in &terms {
                w.write_term(term, docs).unwrap();
            }
            let mut out = Vec::new();
            black_box(w.finish(&mut out).unwrap());
            black_box(out.len())
        })
    });
    group.finish();
}

/// A field of 200 high-frequency terms over 20,000 docs (no positions):
/// almost all of its `.doc` bytes are full 256-doc blocks.
fn bench_postings_write_full_blocks(c: &mut Criterion) {
    use field_infos::IndexOptions;
    const DOCS: i32 = 20_000;
    let terms: Vec<postings_writer::TermPostings> = (0..200u32)
        .map(|t| {
            let step = 1 + (t % 3) as i32;
            postings_writer::TermPostings {
                term: format!("hot{t:04}").into_bytes(),
                docs: (0..DOCS / step)
                    .map(|k| (k * step, 1 + (k + t as i32) % 4))
                    .collect(),
                ..Default::default()
            }
        })
        .collect();
    let input = postings_writer::FieldPostingsInput {
        field_number: 0,
        index_options: IndexOptions::DocsAndFreqs,
        doc_count: DOCS,
        has_payloads: false,
        terms: &terms,
    };
    let id = [9u8; 16];
    let mut group = c.benchmark_group("postings_write");
    group.sample_size(20);
    group.bench_function("full_blocks_200_terms", |b| {
        b.iter(|| black_box(postings_writer::write_single_field(&input, &id, "").unwrap()))
    });
    group.finish();
}

/// `seek_exact` of every term through a 9.0 segment's retired FST terms
/// index (`Lucene90` postings): the per-arc walk older indexes take.
fn bench_lucene90_terms_index_seek(c: &mut Criterion) {
    let dir = format!("{}bwc/9.0.0/", fixtures_dir());
    let read = |n: &str| std::fs::read(format!("{dir}{n}")).unwrap();
    let tim = read("_0_Lucene90_0.tim");
    let name_len = tim[4] as usize;
    let mut id = [0u8; 16];
    id.copy_from_slice(&tim[9 + name_len..25 + name_len]);
    let fnm = field_infos::parse(&read("_0.fnm"), &id, "").unwrap();
    let (tip, tmd) = (read("_0_Lucene90_0.tip"), read("_0_Lucene90_0.tmd"));
    let fields = blocktree::open(&tim, &tip, &tmd, &fnm, &id, "Lucene90_0", 3000).unwrap();
    let mut probes = Vec::new();
    for (name, field) in fields.iter_fields() {
        let mut it = field.iter();
        while let Some(t) = it.try_next_term().unwrap() {
            probes.push((name.to_string(), t.to_vec()));
        }
    }
    c.bench_function("blocktree_seek/lucene90_fst_all_terms", |b| {
        b.iter(|| {
            let mut found = 0usize;
            for (name, t) in &probes {
                let field = fields.field(name).unwrap();
                found += usize::from(field.try_seek_exact(black_box(t)).unwrap().is_some());
            }
            black_box(found)
        })
    });
}

/// A BINARY doc-values update generation over 100,000 documents of 24
/// bytes each, as `IndexWriter.updateBinaryDocValue` flushes it.
fn bench_binary_update_generation(c: &mut Criterion) {
    use lucene_codecs::doc_values_updates::{write_binary_generation, MergedColumn};
    let column = MergedColumn {
        docs: (0..100_000).collect(),
        values: (0..100_000u32)
            .map(|d| format!("value-{d:018}").into_bytes())
            .collect(),
        max_doc: 100_000,
    };
    let mut group = c.benchmark_group("doc_values_updates");
    group.sample_size(20);
    group.bench_function("binary_generation_100k", |b| {
        b.iter_batched(
            || column.clone(),
            |column| {
                black_box(
                    write_binary_generation(0, column, &[3u8; 16], "1")
                        .unwrap()
                        .1
                        .len(),
                )
            },
            criterion::BatchSize::LargeInput,
        )
    });
    group.finish();
}

/// The UniformSplit terms writer over 100,000 single-doc terms: its block
/// lines, splits and dictionary, with the postings writer's work as small
/// as a term allows.
fn bench_uniformsplit_write(c: &mut Criterion) {
    use field_infos::{
        DocValuesSkipIndexType, DocValuesType, FieldInfo, FieldInfos, IndexOptions, VectorEncoding,
        VectorSimilarityFunction,
    };
    use lucene_codecs::segment_state::SegmentWriteState;
    use lucene_codecs::uniformsplit::UniformSplitPostingsFormat;
    let terms: Vec<postings_writer::TermPostings> = (0..100_000u32)
        .map(|t| {
            let term = format!("k{:07}", t.wrapping_mul(2_654_435_761) % 10_000_000).into_bytes();
            let postings = postings_writer::TermPostings {
                term: term.clone(),
                docs: vec![((t % 1000) as i32, 1)],
                ..Default::default()
            };
            (term, postings)
        })
        .collect::<std::collections::BTreeMap<_, _>>()
        .into_values()
        .collect();
    let fis = FieldInfos {
        fields: vec![FieldInfo {
            name: "f".to_string(),
            number: 0,
            store_term_vectors: false,
            omit_norms: true,
            store_payloads: false,
            soft_deletes_field: false,
            parent_field: false,
            index_options: IndexOptions::Docs,
            doc_values_type: DocValuesType::None,
            doc_values_skip_index_type: DocValuesSkipIndexType::None,
            doc_values_gen: -1,
            attributes: Vec::new(),
            point_dimension_count: 0,
            point_index_dimension_count: 0,
            point_num_bytes: 0,
            vector_dimension: 0,
            vector_encoding: VectorEncoding::Float32,
            vector_similarity_function: VectorSimilarityFunction::Euclidean,
        }],
    };
    let inputs = [postings_writer::FieldPostingsInput {
        field_number: 0,
        index_options: IndexOptions::Docs,
        doc_count: 1000,
        has_payloads: false,
        terms: &terms,
    }];
    let format = UniformSplitPostingsFormat::new(32, 3, None, None, false).unwrap();
    let state = SegmentWriteState {
        max_doc: 1000,
        segment_id: &[4u8; 16],
        segment_suffix: "",
        field_infos: &fis,
    };
    let mut group = c.benchmark_group("uniformsplit");
    group.sample_size(20);
    group.bench_function("write_100k_terms", |b| {
        b.iter(|| black_box(format.write(&inputs, &[], &state).is_ok()))
    });
    group.finish();
}

criterion_group!(
    benches,
    bench_uniformsplit_write,
    bench_binary_update_generation,
    bench_lucene90_terms_index_seek,
    bench_postings_write_full_blocks,
    bench_completion_flush,
    bench_term_vectors_flush,
    bench_scalar_quantized_flush,
    bench_indexed_disi_decode,
    bench_bkd_offline_2d,
    bench_byte_similarity,
    bench_fst_compile,
    bench_term_ngram,
    bench_fuzzy_edits,
    bench_bkd_merge_1d,
    bench_postings_write,
    bench_numeric_write_gcd,
    bench_adaptive_numeric,
    bench_sorted_numeric_varying_bpv,
    bench_direct_monotonic_get,
    bench_stored_fields_document,
    bench_points_decode_all,
    bench_doc_values_numeric_value,
    bench_sparse_doc_values_lookup,
    bench_indexed_disi_cursor,
    bench_sparse_numeric_reader,
    bench_varying_bpv_numeric,
    bench_postings_lazy_cursor,
    bench_vectors_search
);
criterion_main!(benches);
