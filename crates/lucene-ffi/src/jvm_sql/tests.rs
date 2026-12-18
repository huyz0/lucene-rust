#![cfg(test)]
#![allow(clippy::arithmetic_side_effects)]

use super::*;
use crate::jvm_reader::{ffi_close_jvm_reader, ffi_open_jvm_reader};
use lucene_index::document::{
    Document, KeywordField, NumericDocValuesField, Store, StringField, TextField,
};
use lucene_index::index_writer::IndexWriter;
use lucene_index::segment_info::LuceneVersion;
use lucene_store::FsDirectory;
use lucene_util::test_support::TempDir;

// The fixture encodes the Java wire format independently of the engine decoder.
const TABLE_VERSION: u32 = 1;
const KEY: u8 = 0;
const LONG: u8 = 1;
const KEYWORD: u8 = 2;
const TEXT: u8 = 3;
const VECTOR: u8 = 4;

const DOCS: usize = 60;

struct Shard {
    _dir: TempDir,
    handle: u64,
}

impl Drop for Shard {
    fn drop(&mut self) {
        ffi_close_jvm_reader(self.handle);
    }
}

fn put(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_bytes(out: &mut Vec<u8>, b: &[u8]) {
    put(out, u32::try_from(b.len()).unwrap());
    out.extend_from_slice(b);
}

fn analyzer() -> Vec<u8> {
    lucene_engine::analysis::test_support::spec(&[], ("standard", &[]), &[("lowercase", &[])], &[])
}

fn table_with(name: &str, version: u32) -> Vec<u8> {
    let mut b = Vec::new();
    put(&mut b, version);
    put_bytes(&mut b, name.as_bytes());
    put(&mut b, 4);
    for (kind, col, arg, analyzer) in [
        (KEY, "id", 0, Vec::new()),
        (LONG, "price", 0, Vec::new()),
        (KEYWORD, "cat", 0, Vec::new()),
        (TEXT, "body", 0, analyzer()),
    ] {
        b.push(kind);
        put_bytes(&mut b, col.as_bytes());
        put(&mut b, arg);
        put_bytes(&mut b, &analyzer);
    }
    b
}

fn table() -> Vec<u8> {
    table_with("t", TABLE_VERSION)
}

/// `DOCS` documents in three segments; `dead` are masked as the JVM's live
/// docs do (words per segment, in segment order).
fn shard(dead: &[usize]) -> Shard {
    shard_with(DOCS, 3, dead)
}

fn shard_of(docs: usize, segments: usize) -> Shard {
    shard_with(docs, segments, &[])
}

fn shard_with(docs: usize, segments: usize, dead: &[usize]) -> Shard {
    let dir = TempDir::new("ffi-sql");
    {
        let fs = FsDirectory::open(dir.path_str());
        let version = LuceneVersion {
            major: 10,
            minor: 5,
            bugfix: 0,
        };
        let mut w = IndexWriter::open(&fs, Vec::new(), "Lucene104", version).unwrap();
        for i in 0..docs {
            let mut doc = Document::new();
            doc.add(StringField::new("id", format!("doc-{i:03}"), Store::Yes));
            let body = if i % 2 == 0 { "Alpha beta" } else { "gamma" };
            doc.add(TextField::new("body", body.to_string(), Store::No));
            doc.add(NumericDocValuesField::new("price", i as i64));
            doc.add(KeywordField::new("cat", format!("c{}", i % 5), Store::No));
            w.add_fields_document(&doc).unwrap();
            if (i + 1) % (docs / segments) == 0 {
                w.commit().unwrap();
            }
        }
        w.commit().unwrap();
    }
    let path = dir.path_str().to_string();
    let reader =
        lucene_search::directory_reader::DirectoryReader::open(&FsDirectory::open(&path)).unwrap();
    let max_docs: Vec<i32> = reader.segment_readers().iter().map(|s| s.max_doc).collect();
    let generation = reader.segment_infos.generation;
    let infos = std::fs::read(format!("{path}/segments_{}", base36(generation))).unwrap();
    let mut counts = Vec::new();
    let mut words: Vec<u64> = Vec::new();
    let mut base = 0usize;
    for &m in &max_docs {
        let m = m as usize;
        let hit: Vec<usize> = dead
            .iter()
            .copied()
            .filter(|d| (base..base + m).contains(d))
            .map(|d| d - base)
            .collect();
        if hit.is_empty() {
            counts.push(0usize);
        } else {
            let mut w = vec![u64::MAX; m.div_ceil(64)];
            if !m.is_multiple_of(64) {
                *w.last_mut().unwrap() = (1u64 << (m % 64)) - 1;
            }
            for d in hit {
                w[d / 64] &= !(1u64 << (d % 64));
            }
            counts.push(w.len());
            words.extend(w);
        }
        base += m;
    }
    let mut handle = 0u64;
    // SAFETY: every pointer is to a live local buffer of the stated length.
    let rc = unsafe {
        ffi_open_jvm_reader(
            path.as_ptr().cast(),
            path.len(),
            infos.as_ptr(),
            infos.len(),
            generation,
            0,
            max_docs.as_ptr(),
            max_docs.len(),
            words.as_ptr(),
            counts.as_ptr(),
            &mut handle,
        )
    };
    assert_eq!(rc, 0, "{}", lucene_engine::status::last_error());
    Shard { _dir: dir, handle }
}

fn base36(mut n: i64) -> String {
    if n == 0 {
        return "0".into();
    }
    let mut digits = Vec::new();
    while n > 0 {
        digits.push(char::from_digit((n % 36) as u32, 36).unwrap());
        n /= 36;
    }
    digits.iter().rev().collect()
}

fn run(shard: &Shard, table: &[u8], sql: &str) -> Result<serde_json::Value, String> {
    let mut ptr = std::ptr::null_mut();
    let mut len = 0usize;
    // SAFETY: the buffers are live locals; the owned result is freed below.
    let rc = unsafe {
        ffi_jvm_sql_query(
            shard.handle,
            table.as_ptr(),
            table.len(),
            sql.as_ptr().cast(),
            sql.len(),
            &mut ptr,
            &mut len,
        )
    };
    if rc != 0 {
        assert!(ptr.is_null());
        return Err(lucene_engine::status::last_error());
    }
    // SAFETY: the library wrote `len` bytes at `ptr`.
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec();
    // SAFETY: the pair is the one the call returned.
    unsafe { crate::ffm_bridge::ffi_jvm_free_bytes(ptr, len) };
    Ok(serde_json::from_slice(&bytes).unwrap())
}

fn rows(v: &serde_json::Value) -> &Vec<serde_json::Value> {
    v["datarows"].as_array().unwrap()
}

#[test]
fn a_statement_reads_the_shard_through_the_table_blob() {
    let s = shard(&[]);
    let t = table();
    let v = run(&s, &t, "SELECT id, price FROM t WHERE id = 'doc-007'").unwrap();
    assert_eq!(v["schema"][0]["name"], "id");
    assert_eq!(v["schema"][1]["type"], "long");
    assert_eq!(rows(&v), &[serde_json::json!(["doc-007", 7])]);

    let v = run(
        &s,
        &t,
        "SELECT cat, count(*) AS n, sum(price) AS total FROM t GROUP BY cat ORDER BY cat",
    )
    .unwrap();
    assert_eq!(rows(&v).len(), 5);
    let n: i64 = rows(&v).iter().map(|r| r[1].as_i64().unwrap()).sum();
    assert_eq!(n, DOCS as i64);

    // The text column is analysed with the analyzer the blob carries.
    let v = run(
        &s,
        &t,
        "SELECT id, _score FROM t WHERE match_text(body, 'ALPHA') ORDER BY _score DESC LIMIT 5",
    )
    .unwrap();
    assert_eq!(rows(&v).len(), 5);
    assert!(rows(&v)
        .iter()
        .all(|r| r[0].as_str().unwrap()[4..].parse::<usize>().unwrap() % 2 == 0));
}

#[test]
fn the_jvm_s_live_docs_decide_which_documents_exist() {
    let dead = [3usize, 7, 42];
    let s = shard(&dead);
    let t = table();
    let v = run(&s, &t, "SELECT count(*) FROM t").unwrap();
    assert_eq!(rows(&v)[0][0], DOCS as i64 - 3);
    let v = run(&s, &t, "SELECT id FROM t WHERE id = 'doc-007'").unwrap();
    assert!(rows(&v).is_empty());
    assert_eq!(v["schema"][0]["name"], "id");
    let v = run(&s, &t, "SELECT id FROM t WHERE id = 'doc-008'").unwrap();
    assert_eq!(rows(&v).len(), 1);
}

#[test]
fn engines_are_kept_per_handle_and_dropped_when_it_closes() {
    let s = shard(&[]);
    let t = table();
    run(&s, &t, "SELECT count(*) FROM t").unwrap();
    assert!(lock(engines()).contains_key(&s.handle));
    let handle = s.handle;
    drop(s);
    assert!(!lock(engines()).contains_key(&handle));
}

#[test]
fn a_changed_table_replaces_the_engine() {
    let s = shard(&[]);
    run(&s, &table(), "SELECT count(*) FROM t").unwrap();
    let narrower = {
        let mut b = Vec::new();
        put(&mut b, TABLE_VERSION);
        put_bytes(&mut b, b"t");
        put(&mut b, 1);
        b.push(LONG);
        put_bytes(&mut b, b"price");
        put(&mut b, 0);
        put_bytes(&mut b, b"");
        b
    };
    let err = run(&s, &narrower, "SELECT cat FROM t").unwrap_err();
    assert!(err.contains("cat"), "{err}");
    let v = run(&s, &narrower, "SELECT max(price) FROM t").unwrap();
    assert_eq!(rows(&v)[0][0], DOCS as i64 - 1);
}

#[test]
fn invalid_mappings_do_not_leave_a_reader_with_a_cached_plan() {
    let s = shard(&[]);
    let mapping = |kind: u8, field: &[u8], dim| {
        let mut bytes = Vec::new();
        put(&mut bytes, TABLE_VERSION);
        put_bytes(&mut bytes, b"t");
        put(&mut bytes, 1);
        bytes.push(kind);
        put_bytes(&mut bytes, field);
        put(&mut bytes, dim);
        put_bytes(&mut bytes, b"");
        bytes
    };
    let vector = mapping(VECTOR, b"embedding", 8);
    let spec = decode_table(&vector).unwrap();
    assert_eq!(
        spec.columns()[0].kind,
        lucene_sql::spec::ColumnKind::Vector { dim: 8 }
    );
    let mut trailing = table();
    trailing.push(0);
    for (blob, expected) in [
        (mapping(KEY, &[0xff], 0), "UTF-8"),
        (mapping(99, b"id", 0), "kind 99"),
        (mapping(VECTOR, b"embedding", 0), "dimensions"),
        (trailing, "trailing bytes"),
    ] {
        let error = run(&s, &blob, "SELECT count(*) FROM t").unwrap_err();
        assert!(error.contains(expected), "{error}");
        assert!(!lock(engines()).contains_key(&s.handle));
        let result = run(&s, &table(), "SELECT count(*) FROM t").unwrap();
        assert_eq!(rows(&result)[0][0], DOCS);
    }
}

#[test]
fn host_can_supply_the_default_limits_explicitly() {
    // Use the same limits as concurrent readers in this process.
    let defaults = SqlConfig::default();
    assert_eq!(
        ffi_jvm_sql_configure(
            defaults.max_rows as u64,
            defaults.memory_limit as u64,
            u32::try_from(defaults.worker_threads).unwrap(),
        ),
        0
    );
    let actual = config();
    assert_eq!(actual.max_rows, defaults.max_rows);
    assert_eq!(actual.memory_limit, defaults.memory_limit);
    assert_eq!(actual.worker_threads, defaults.worker_threads);
    assert_eq!(actual.target_partitions, defaults.target_partitions);
    // SAFETY: a null output is rejected before either counter is written.
    let status = unsafe { ffi_jvm_sql_stats(std::ptr::null_mut()) };
    assert_eq!(status, FfiStatus::NullPointer.code());
}

#[test]
fn bad_input_is_a_status_with_a_message_never_a_panic() {
    let s = shard(&[]);
    let err = run(&s, &table_with("t", 9), "SELECT 1 FROM t").unwrap_err();
    assert!(err.contains("version"), "{err}");
    assert!(run(&s, &table()[..10], "SELECT 1 FROM t").is_err());
    let err = run(&s, &table(), "DELETE FROM t").unwrap_err();
    assert!(
        err.to_lowercase().contains("delete") || err.contains("DDL") || err.contains("DML"),
        "{err}"
    );
    assert!(run(&s, &table(), "SELEC").is_err());
    let err = run(&s, &table(), "SELECT nope FROM t").unwrap_err();
    assert!(err.contains("nope"), "{err}");

    let mut ptr = std::ptr::null_mut();
    let mut len = 0usize;
    // SAFETY: live locals.
    let rc = unsafe {
        ffi_jvm_sql_query(
            0xdead_beef,
            table().as_ptr(),
            0,
            b"x".as_ptr().cast(),
            1,
            &mut ptr,
            &mut len,
        )
    };
    assert_ne!(rc, 0);
}

#[test]
fn the_table_of_a_statement_is_named_before_anything_opens() {
    let name = |sql: &str| -> Result<String, String> {
        let mut ptr = std::ptr::null_mut();
        let mut len = 0usize;
        // SAFETY: live locals; the owned result is freed below.
        let rc = unsafe { ffi_jvm_sql_table(sql.as_ptr().cast(), sql.len(), &mut ptr, &mut len) };
        if rc != 0 {
            return Err(lucene_engine::status::last_error());
        }
        // SAFETY: `len` bytes at `ptr`, returned by the call.
        let out = String::from_utf8(unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec());
        // SAFETY: the pair the call returned.
        unsafe { crate::ffm_bridge::ffi_jvm_free_bytes(ptr, len) };
        Ok(out.unwrap())
    };
    assert_eq!(name("SELECT * FROM \"logs-1\" LIMIT 1").unwrap(), "logs-1");
    assert!(name("SELECT * FROM a JOIN b ON a.x = b.x").is_err());
}

#[test]
fn router_and_standard_statements_are_counted() {
    let s = shard(&[]);
    let t = table();
    let mut before = [0u64; 2];
    // SAFETY: room for two values.
    unsafe { ffi_jvm_sql_stats(before.as_mut_ptr()) };
    run(&s, &t, "SELECT id FROM t WHERE id = 'doc-001'").unwrap();
    run(&s, &t, "SELECT DISTINCT price FROM t").unwrap();
    let mut after = [0u64; 2];
    // SAFETY: room for two values.
    unsafe { ffi_jvm_sql_stats(after.as_mut_ptr()) };
    assert!(after[0] > before[0] && after[1] > before[1]);
}

/// What the bridge and the JSON writer add to a statement: the engine's own
/// batches against `query_json` and the whole exported call. Run with
/// `cargo test --release -p lucene-ffi --lib sql_overhead -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn sql_overhead() {
    use std::time::Instant;
    let s = shard_of(200_000, 4);
    let t = table();
    let engine = engine_for(s.handle, &t).unwrap();
    let statements = [
        ("point read", "SELECT id, price FROM t WHERE id = 'doc-123456'"),
        (
            "text top-10",
            "SELECT price, _score FROM t WHERE match_text(body, 'alpha') ORDER BY _score DESC LIMIT 10",
        ),
        (
            "group by",
            "SELECT cat, count(*), sum(price), min(price), max(price) FROM t GROUP BY cat",
        ),
        ("range count", "SELECT count(*) FROM t WHERE price > 150000 AND cat = 'c3'"),
    ];
    let p50 = |f: &mut dyn FnMut()| {
        for _ in 0..300 {
            f();
        }
        let mut us: Vec<f64> = (0..2000)
            .map(|_| {
                let t0 = Instant::now();
                f();
                t0.elapsed().as_secs_f64() * 1e6
            })
            .collect();
        us.sort_by(f64::total_cmp);
        us[us.len() / 2]
    };
    println!(
        "{:14} {:>10} {:>12} {:>12} {:>12}",
        "statement", "engine us", "json us", "ffi call us", "scoped us"
    );
    for (name, sql) in statements {
        let a = p50(&mut || {
            std::hint::black_box(engine.query_blocking(sql).unwrap());
        });
        let b = p50(&mut || {
            std::hint::black_box(query_json(s.handle, &t, sql).unwrap());
        });
        let c = p50(&mut || {
            run(&s, &t, sql).unwrap();
        });
        // The same call inside a request memory scope, as the plugin opens one.
        let d = p50(&mut || {
            // SAFETY: a label of 3 valid bytes; the end call has room for 4 values.
            unsafe {
                crate::memory::ffi_memory_scope_begin(1, 0, b"sql".as_ptr(), 3);
                run(&s, &t, sql).unwrap();
                let mut out = [0i64; 4];
                crate::memory::ffi_memory_scope_end(out.as_mut_ptr(), 4);
            }
        });
        println!("{name:14} {a:>10.1} {b:>12.1} {c:>12.1} {d:>12.1}");
    }
}

#[test]
fn arrow_stream_respects_host_visibility_and_rejects_invalid_requests() {
    use super::ipc::{ffi_jvm_sql_close, ffi_jvm_sql_next, ffi_jvm_sql_stream};
    use lucene_sql::arrow::array::Int64Array;
    use lucene_sql::arrow::ipc::reader::StreamReader;

    let s = shard(&[0, 7, 24, 59]);
    let t = table();
    let open = |handle: u64, sql: &str, out: *mut u64| {
        // SAFETY: inputs stay live and out is null or a fresh output slot below.
        unsafe {
            ffi_jvm_sql_stream(
                handle,
                t.as_ptr(),
                t.len(),
                sql.as_ptr().cast(),
                sql.len(),
                out,
            )
        }
    };
    let sql = "SELECT price FROM t ORDER BY price";
    let mut stream = 0;
    assert_eq!(
        open(s.handle, sql, std::ptr::null_mut()),
        FfiStatus::NullPointer.code()
    );
    assert_eq!(open(0, sql, &mut stream), FfiStatus::InvalidHandle.code());
    for invalid in ["DELETE FROM t", "SELECT price FROM other"] {
        assert_eq!(
            open(s.handle, invalid, &mut stream),
            FfiStatus::InvalidArgument.code()
        );
        assert_eq!(stream, 0);
    }
    assert_eq!(
        open(s.handle, sql, &mut stream),
        0,
        "{}",
        lucene_engine::status::last_error()
    );
    let mut bytes = Vec::new();
    let mut sizes = Vec::new();
    loop {
        let mut ptr = std::ptr::null_mut();
        let mut len = 0;
        // SAFETY: both output slots live until the buffer is returned.
        let rc = unsafe { ffi_jvm_sql_next(stream, &mut ptr, &mut len) };
        assert_eq!(rc, 0, "{}", lucene_engine::status::last_error());
        if len == 0 {
            assert!(ptr.is_null());
            break;
        }
        sizes.push(len);
        // SAFETY: only this call owns the returned bytes.
        unsafe {
            bytes.extend_from_slice(std::slice::from_raw_parts(ptr, len));
            crate::ffm_bridge::ffi_jvm_free_bytes(ptr, len);
        }
    }
    assert!(sizes.len() >= 3);
    assert_eq!(sizes.last(), Some(&8));
    assert_eq!(ffi_jvm_sql_close(stream), 0);
    assert_eq!(ffi_jvm_sql_close(stream), FfiStatus::InvalidHandle.code());
    let reader = StreamReader::try_new(bytes.as_slice(), None).unwrap();
    let mut prices = Vec::new();
    for batch in reader {
        let batch = batch.unwrap();
        let price = batch
            .column(0)
            .as_any()
            .downcast_ref::<Int64Array>()
            .unwrap();
        prices.extend_from_slice(price.values());
    }
    let expected: Vec<i64> = (0..DOCS as i64)
        .filter(|p| ![0, 7, 24, 59].contains(p))
        .collect();
    assert_eq!(prices, expected);
    // Closing before a pull must release the cursor without draining it.
    assert_eq!(open(s.handle, sql, &mut stream), 0);
    assert_eq!(ffi_jvm_sql_close(stream), 0);
    let pull_error = |stream| {
        let mut ptr = std::ptr::null_mut();
        let mut len = usize::MAX;
        // SAFETY: both outputs are valid and must be cleared on error.
        let rc = unsafe { ffi_jvm_sql_next(stream, &mut ptr, &mut len) };
        assert!(ptr.is_null());
        assert_eq!(len, 0);
        rc
    };
    assert_eq!(pull_error(stream), FfiStatus::InvalidHandle.code());
    assert_ne!(open(s.handle, "SELECT absent FROM t", &mut stream), 0);
    assert_eq!(stream, 0);
    assert_eq!(open(s.handle, sql, &mut stream), 0);
    // Expiry and cancellation also apply to the pending schema, before a batch is polled.
    for deadline in [true, false] {
        let token = 0x4152524f57;
        // SAFETY: the empty label has no bytes to read.
        let rc = unsafe { crate::memory::ffi_memory_scope_begin(token, 0, std::ptr::null(), 0) };
        assert_eq!(rc, 0);
        let rc = if deadline {
            crate::memory::ffi_memory_scope_set_deadline(token, -1)
        } else {
            crate::memory::ffi_memory_scope_cancel(token)
        };
        assert_eq!(rc, 0);
        let stopped = pull_error(stream);
        // SAFETY: no statistics requested.
        let rc = unsafe { crate::memory::ffi_memory_scope_end(std::ptr::null_mut(), 0) };
        assert_eq!(rc, 0);
        assert_eq!(stopped, FfiStatus::Cancelled.code());
        assert_eq!(pull_error(stream), FfiStatus::InvalidHandle.code());
        assert_eq!(ffi_jvm_sql_close(stream), 0);
        assert_eq!(open(s.handle, sql, &mut stream), 0);
    }
    // A withdrawn reader must prevent publication even of a buffered schema.
    drop(s);
    assert_ne!(pull_error(stream), 0);
    assert_eq!(pull_error(stream), FfiStatus::InvalidHandle.code());
    assert_eq!(ffi_jvm_sql_close(stream), 0);
}

#[test]
fn a_masked_stream_and_a_jvm_fetch_share_a_reader_without_sharing_visibility() {
    use crate::ffm_bridge::{ffi_jvm_free_bytes, ffi_jvm_reader_doc_values_alloc};
    use crate::jvm_reader::ffi_open_jvm_reader_view;
    use ipc::{ffi_jvm_sql_close, ffi_jvm_sql_next, ffi_jvm_sql_stream};
    use lucene_sql::arrow::array::StringArray;
    use lucene_sql::arrow::ipc::reader::StreamReader;

    // The first buffer is deliberately too short. Only the retry can return the value.
    unsafe extern "C" fn mask(
        _: *const u8,
        _: usize,
        _: *const u8,
        _: usize,
        out: *mut u8,
        capacity: usize,
    ) -> i64 {
        if capacity >= 512 {
            // SAFETY: the host contract gives us capacity writable bytes.
            unsafe { out.write_bytes(b'x', 512) };
        }
        512
    }

    let base = shard_of(4, 1);
    let held = lucene_engine::registry::lookup_jvm_reader(base.handle, "base").unwrap();
    let leaf = &held.reader.segment_readers()[0];
    let cat = leaf.field_infos().field_by_name("cat").unwrap().number;
    let names = |field: &[u8]| {
        let mut blob = Vec::new();
        put(&mut blob, 1);
        put_bytes(&mut blob, field);
        blob
    };
    let hidden = names(b"body");
    let masked = names(b"cat");
    let mut view = 0;
    let mut open = |fields: &[u8], callback| {
        // SAFETY: one segment of four documents, one live-doc word, and a static callback.
        unsafe {
            ffi_open_jvm_reader_view(
                base.handle,
                hidden.as_ptr(),
                hidden.len(),
                fields.as_ptr(),
                fields.len(),
                callback,
                &4,
                1,
                &0b1010,
                &1,
                &mut view,
            )
        }
    };
    assert_ne!(open(&masked, None), 0);
    assert_ne!(open(&masked[..6], Some(mask)), 0);
    assert_ne!(open(&names(&[0xff]), Some(mask)), 0);
    assert_ne!(open(&[0; 5], Some(mask)), 0);
    assert_eq!(open(&masked, Some(mask)), 0);
    let t = table();
    let sql = "SELECT cat FROM t";
    let mut stream = 0;
    // SAFETY: both inputs live through the call and stream is writable.
    let rc = unsafe {
        ffi_jvm_sql_stream(
            view,
            t.as_ptr(),
            t.len(),
            sql.as_ptr().cast(),
            sql.len(),
            &mut stream,
        )
    };
    assert_eq!(rc, 0, "{}", lucene_engine::status::last_error());
    let mut bytes = Vec::new();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for (handle, expected) in [(base.handle, "c1".to_owned()), (view, "x".repeat(512))] {
                let mut ptr = std::ptr::null_mut();
                let mut len = 0;
                // SAFETY: cat is one live field number and the output slots are writable.
                let rc = unsafe {
                    ffi_jvm_reader_doc_values_alloc(handle, 0, 1, &cat, 1, &mut ptr, &mut len)
                };
                assert_eq!(rc, 0);
                // SAFETY: copy the only owned result and return it to the host allocator.
                let blob = unsafe {
                    let data = std::slice::from_raw_parts(ptr, len).to_vec();
                    ffi_jvm_free_bytes(ptr, len);
                    data
                };
                assert!(blob.ends_with(expected.as_bytes()));
            }
        });
        loop {
            let mut ptr = std::ptr::null_mut();
            let mut len = 0;
            // SAFETY: the output slots are live until the owned bytes are consumed.
            let rc = unsafe { ffi_jvm_sql_next(stream, &mut ptr, &mut len) };
            assert_eq!(rc, 0, "{}", lucene_engine::status::last_error());
            if len == 0 {
                break;
            }
            // SAFETY: copy exactly the returned bytes and release once.
            unsafe {
                bytes.extend_from_slice(std::slice::from_raw_parts(ptr, len));
                ffi_jvm_free_bytes(ptr, len);
            }
        }
    });
    assert_eq!(ffi_jvm_sql_close(stream), 0);
    assert_eq!(ffi_close_jvm_reader(view), 0);
    let mut seen = 0;
    for batch in StreamReader::try_new(bytes.as_slice(), None).unwrap() {
        let batch = batch.unwrap();
        let cat = batch
            .column(0)
            .as_any()
            .downcast_ref::<StringArray>()
            .unwrap();
        for value in cat {
            assert_eq!(value.unwrap(), "x".repeat(512));
            seen += 1;
        }
    }
    assert_eq!(seen, 2);
    assert_eq!(
        rows(&run(&base, &t, "SELECT count(*) FROM t").unwrap())[0][0],
        4
    );
}

#[test]
fn a_mismatched_live_docs_list_cannot_become_a_sql_snapshot() {
    let s = shard(&[]);
    let base = lucene_engine::registry::lookup_jvm_reader(s.handle, "base").unwrap();
    let expected: Vec<_> = base
        .reader
        .segment_readers()
        .iter()
        .map(|r| r.max_doc)
        .collect();
    let mut held = lucene_engine::reader_handle::open_view(
        &base,
        &vec![Default::default(); expected.len()],
        &HashMap::new(),
        &expected,
        None,
        &[],
    )
    .unwrap();
    held.live_docs.clear();
    assert_eq!(snapshot_of(&held, &table()).err(), Some(FfiStatus::Decode));
}
