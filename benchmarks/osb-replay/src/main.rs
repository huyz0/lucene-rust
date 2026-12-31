//! Replays native calls a plugin node recorded (`ACCELERATED_CAPTURE`, see
//! `crates/lucene-ffi/src/capture.rs`) through the same C ABI, with no JVM.
//!
//! ```text
//! osb-replay list   CAPTURE                 # operations and their native calls
//! osb-replay build  CAPTURE OUT [--docs N]  # the index writes, into OUT/<index uuid>
//! osb-replay check  CAPTURE OUT             # every operation once, statuses vs the capture
//! osb-replay search CAPTURE OUT OPERATION   # one operation: once to warm, once counted
//! ```
//!
//! `build` and `search` bracket the work they measure with Cachegrind's
//! start/stop client requests, so under
//! `valgrind --tool=cachegrind --instr-at-start=no` the count covers the index
//! writes (`build`) or the second run of one operation's native calls
//! (`search`): no process start-up, capture parsing or reader opening. Outside
//! Valgrind the requests are no-ops. Caches that would answer the second run
//! from the first (the query cache, the per-segment aggregation cache) are
//! given no memory. See `benchmarks/osb-replay/README.md`.

use std::collections::HashMap;
use std::ffi::c_char;
use std::path::Path;

type CommitDataUpcall = unsafe extern "C" fn(u64, *mut u8, usize, *mut usize) -> i32;

extern "C" {
    fn ffi_jvm_last_error(out_ptr: *mut *mut u8, out_len: *mut usize) -> i32;
    fn ffi_jvm_free_bytes(ptr: *mut u8, len: usize);
    fn ffi_engine_set_commit_data_upcall(upcall: Option<CommitDataUpcall>) -> i32;
    fn ffi_query_cache_set_budget(bytes: i64) -> i32;
    fn ffi_agg_segment_cache_set_budget(budget_bytes: u64) -> i32;
    fn ffi_jvm_analysis_register(blob: *const u8, blob_len: usize, out_id: *mut i32) -> i32;
    fn ffi_engine_writer_open_codec(
        path: *const c_char,
        path_len: usize,
        ram_buffer_mb: f64,
        flags: u8,
        index_sort: *const u8,
        index_sort_len: usize,
        parent_field: *const c_char,
        parent_field_len: usize,
        max_docs: i32,
        stored_fields: u8,
        compression_level: i32,
        out_handle: *mut u64,
    ) -> i32;
    fn ffi_engine_writer_set_index_format(handle: u64, format: i32) -> i32;
    fn ffi_engine_writer_set_adaptive_auto(handle: u64) -> i32;
    fn ffi_engine_writer_set_options(
        handle: u64,
        use_compound_file: u8,
        no_cfs_ratio: f64,
        max_cfs_segment_bytes: i64,
        check_pending_flush: u8,
        shuffle_forced_merges: u8,
    ) -> i32;
    fn ffi_engine_writer_set_bp_reorder(
        handle: u64,
        enabled: u8,
        min_doc_freq: i32,
        max_doc_freq: f32,
        min_partition_size: i32,
        max_iters: i32,
        ram_budget_mb: f64,
        min_merge_docs: i32,
        min_merge_ratio: f32,
        fields: *const u8,
        fields_len: usize,
    ) -> i32;
    fn ffi_engine_writer_register_field(
        handle: u64,
        spec: *const u8,
        spec_len: usize,
        out_number: *mut i32,
    ) -> i32;
    fn ffi_engine_writer_apply(handle: u64, op: *const u8, op_len: usize) -> i32;
    fn ffi_engine_prepare(op: *const u8, op_len: usize, out_id: *mut u64) -> i32;
    fn ffi_engine_writer_apply_prepared(handle: u64, id: u64) -> i32;
    fn ffi_jvm_ingest_register(blob: *const u8, blob_len: usize, out_id: *mut i32) -> i32;
    fn ffi_jvm_ingest_prepare(
        plan: i32,
        src: *const u8,
        src_len: usize,
        id: *const u8,
        id_len: usize,
        out: *mut i64,
        out_cap: usize,
    ) -> i32;
    fn ffi_engine_writer_apply_ingested(
        handle: u64,
        token: u64,
        kind: u8,
        soft_field: *const u8,
        soft_len: usize,
        soft_value: i64,
        seq_no: i64,
        primary_term: i64,
        version: i64,
    ) -> i32;
    fn ffi_engine_writer_commit(handle: u64, context: u64, out_generation: *mut i64) -> i32;
    fn ffi_engine_writer_force_merge(
        handle: u64,
        max_segments: i32,
        only_deletes: u8,
        out_generation: *mut i64,
    ) -> i32;
    fn ffi_engine_writer_close(handle: u64) -> i32;
    fn ffi_open_jvm_reader(
        path: *const c_char,
        path_len: usize,
        infos: *const u8,
        infos_len: usize,
        generation: i64,
        previous: u64,
        expected_max_docs: *const i32,
        segment_count: usize,
        live_words: *const u64,
        live_word_counts: *const usize,
        out_handle: *mut u64,
    ) -> i32;
    fn ffi_jvm_reader_search(
        handle: u64,
        query: *const u8,
        query_len: usize,
        top_n: usize,
        count_limit: i64,
        out_docs: *mut i32,
        out_scores: *mut f32,
        buf_len: usize,
        out_hit_count: *mut usize,
        out_total: *mut i64,
        out_total_is_lower_bound: *mut bool,
    ) -> i32;
    fn ffi_jvm_reader_search_sliced(
        handle: u64,
        query: *const u8,
        query_len: usize,
        slices: *const u8,
        slices_len: usize,
        top_n: usize,
        count_limit: i64,
        out_docs: *mut i32,
        out_scores: *mut f32,
        buf_len: usize,
        out_hit_count: *mut usize,
        out_total: *mut i64,
        out_total_is_lower_bound: *mut bool,
    ) -> i32;
    fn ffi_jvm_reader_search_sorted_alloc(
        handle: u64,
        query: *const u8,
        query_len: usize,
        sort: *const u8,
        sort_len: usize,
        top_n: usize,
        count_limit: i64,
        out_docs: *mut i32,
        docs_cap: usize,
        out_values: *mut i64,
        values_cap: usize,
        out_counts: *mut i64,
        out_terms: *mut *mut u8,
        out_terms_len: *mut usize,
    ) -> i32;
    fn ffi_jvm_reader_aggregate_alloc(
        handle: u64,
        query: *const u8,
        query_len: usize,
        aggs: *const u8,
        aggs_len: usize,
        count_limit: i64,
        out_counts: *mut i64,
        counts_cap: usize,
        out_values: *mut f64,
        values_cap: usize,
        out_total: *mut i64,
        out_seg_counts: *mut i64,
        seg_cap: usize,
        out_terms: *mut *mut u8,
        out_terms_len: *mut usize,
    ) -> i32;
    fn ffi_jvm_reader_aggregate_tree_alloc(
        handle: u64,
        query: *const u8,
        query_len: usize,
        tree: *const u8,
        tree_len: usize,
        out_ptr: *mut *mut u8,
        out_len: *mut usize,
    ) -> i32;
    fn ffi_jvm_reader_aggregate_tree_cached_alloc(
        handle: u64,
        query: *const u8,
        query_len: usize,
        tree: *const u8,
        tree_len: usize,
        out_ptr: *mut *mut u8,
        out_len: *mut usize,
    ) -> i32;
    fn ffi_jvm_reader_search_collapsed_alloc(
        handle: u64,
        query: *const u8,
        query_len: usize,
        sort: *const u8,
        sort_len: usize,
        collapse: *const u8,
        collapse_len: usize,
        top_n: usize,
        out_ptr: *mut *mut u8,
        out_len: *mut usize,
    ) -> i32;
    fn ffi_jvm_reader_search_hybrid_alloc(
        handle: u64,
        blob: *const u8,
        blob_len: usize,
        out_ptr: *mut *mut u8,
        out_len: *mut usize,
    ) -> i32;
    fn ffi_jvm_reader_count_terminates(
        handle: u64,
        query: *const u8,
        query_len: usize,
        spec: *const u8,
        spec_len: usize,
        out_terminated: *mut bool,
    ) -> i32;
    fn ffi_jvm_reader_knn(
        handle: u64,
        request: *const u8,
        request_len: usize,
        out_docs: *mut i32,
        out_scores: *mut f32,
        buf_len: usize,
        out_count: *mut usize,
    ) -> i32;
    fn ffi_jvm_reader_documents(
        handle: u64,
        segment: i32,
        docs: *const i32,
        count: usize,
        flags: u32,
        filter: *const u8,
        filter_len: usize,
        out: *mut u8,
        cap: usize,
    ) -> i32;
    fn ffi_jvm_reader_document_alloc(
        handle: u64,
        segment: i32,
        doc: i32,
        flags: u32,
        out_ptr: *mut *mut u8,
        out_len: *mut usize,
    ) -> i32;
    fn ffi_jvm_reader_doc_values_alloc(
        handle: u64,
        segment: i32,
        doc: i32,
        fields: *const i32,
        count: usize,
        out_ptr: *mut *mut u8,
        out_len: *mut usize,
    ) -> i32;
    fn ffi_jvm_reader_doc_freq(
        handle: u64,
        field: *const u8,
        field_len: usize,
        term: *const u8,
        term_len: usize,
        out: *mut i64,
    ) -> i32;
    fn ffi_jvm_analyze_alloc(
        spec: *const u8,
        spec_len: usize,
        field: *const u8,
        field_len: usize,
        text: *const u8,
        text_len: usize,
        out_ptr: *mut *mut u8,
        out_len: *mut usize,
    ) -> i32;
    fn ffi_jvm_reader_prefetch_documents(
        handle: u64,
        segment: i32,
        docs: *const i32,
        count: usize,
    ) -> i32;
}

/// Cachegrind's client requests (`cachegrind.h`, Valgrind 3.22): start and
/// stop counting. The special instruction sequence is a no-op on real hardware
/// (four rotations of `rdi` by 128 bits in all, then `xchg rbx, rbx`).
fn cachegrind(request: u64) {
    #[cfg(target_arch = "x86_64")]
    {
        let args: [u64; 6] = [request, 0, 0, 0, 0, 0];
        // SAFETY: Valgrind's documented client-request sequence: it reads the
        // six words at `rax`, writes its answer to `rdx`, and leaves `rdi`
        // (rotated by 128 bits) and `rbx` (exchanged with itself) unchanged.
        unsafe {
            std::arch::asm!(
                "rol rdi, 3",
                "rol rdi, 13",
                "rol rdi, 61",
                "rol rdi, 51",
                "xchg rbx, rbx",
                in("rax") args.as_ptr(),
                inout("rdx") 0u64 => _,
                inout("rdi") 0u64 => _,
                options(nostack),
            );
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    let _ = request;
}

const CG_START: u64 = (b'C' as u64) << 24 | (b'G' as u64) << 16;
const CG_STOP: u64 = CG_START + 1;

#[derive(Debug, Clone)]
enum Arg {
    U(u64),
    I(i64),
    F(f64),
    B(Vec<u8>),
}

#[derive(Debug, Clone)]
struct Rec {
    name: String,
    rc: i32,
    args: Vec<Arg>,
    outs: Vec<i64>,
}

impl Rec {
    fn u(&self, i: usize) -> u64 {
        match &self.args[i] {
            Arg::U(v) => *v,
            Arg::I(v) => *v as u64,
            a => panic!("{}: argument {i} is {a:?}, not an integer", self.name),
        }
    }
    fn i(&self, i: usize) -> i64 {
        self.u(i) as i64
    }
    fn f(&self, i: usize) -> f64 {
        match &self.args[i] {
            Arg::F(v) => *v,
            a => panic!("{}: argument {i} is {a:?}, not a float", self.name),
        }
    }
    fn b(&self, i: usize) -> &[u8] {
        match &self.args[i] {
            Arg::B(v) => v,
            a => panic!("{}: argument {i} is {a:?}, not bytes", self.name),
        }
    }
}

fn parse(data: &[u8]) -> Vec<Rec> {
    fn take<'a>(d: &'a [u8], at: &mut usize, n: usize) -> &'a [u8] {
        let s = &d[*at..*at + n];
        *at += n;
        s
    }
    fn u64_at(d: &[u8], at: &mut usize) -> u64 {
        u64::from_le_bytes(take(d, at, 8).try_into().unwrap())
    }
    let mut out = Vec::new();
    let mut at = 0;
    while at < data.len() {
        let len = u32::from_le_bytes(take(data, &mut at, 4).try_into().unwrap()) as usize;
        let r = take(data, &mut at, len);
        let mut j = 0;
        let nl = take(r, &mut j, 1)[0] as usize;
        let name = String::from_utf8(take(r, &mut j, nl).to_vec()).unwrap();
        let _tid = u64_at(r, &mut j);
        let rc = i32::from_le_bytes(take(r, &mut j, 4).try_into().unwrap());
        let na = take(r, &mut j, 1)[0];
        let mut args = Vec::with_capacity(na as usize);
        for _ in 0..na {
            let tag = take(r, &mut j, 1)[0];
            args.push(match tag {
                0 => Arg::U(u64_at(r, &mut j)),
                1 => Arg::I(u64_at(r, &mut j) as i64),
                2 => Arg::F(f64::from_bits(u64_at(r, &mut j))),
                3 => {
                    let n = u32::from_le_bytes(take(r, &mut j, 4).try_into().unwrap()) as usize;
                    Arg::B(take(r, &mut j, n).to_vec())
                }
                t => panic!("record {name}: unknown argument tag {t}"),
            });
        }
        let no = take(r, &mut j, 1)[0];
        let outs = (0..no).map(|_| u64_at(r, &mut j) as i64).collect();
        out.push(Rec {
            name,
            rc,
            args,
            outs,
        });
    }
    out
}

fn last_error() -> String {
    let (mut ptr, mut len) = (std::ptr::null_mut(), 0usize);
    // SAFETY: live out-pointers; the message stays the library's.
    unsafe {
        ffi_jvm_last_error(&mut ptr, &mut len);
        if ptr.is_null() {
            String::new()
        } else {
            String::from_utf8_lossy(std::slice::from_raw_parts(ptr, len)).into_owned()
        }
    }
}

fn check(rc: i32, what: &str) {
    if rc != 0 {
        eprintln!("{what}: status {rc}: {}", last_error());
        std::process::exit(2);
    }
}

/// The commit user data the JVM would supply: none.
unsafe extern "C" fn empty_commit_data(_: u64, out: *mut u8, cap: usize, len: *mut usize) -> i32 {
    let empty = 0i32.to_le_bytes();
    // SAFETY: the library passes `len` valid for one write and `out` for `cap` bytes.
    unsafe {
        *len = empty.len();
        if cap < empty.len() {
            return 1;
        }
        std::ptr::copy_nonoverlapping(empty.as_ptr(), out, empty.len());
    }
    0
}

/// The index a captured shard path belongs to: the directory after `indices/`.
fn index_of(path: &[u8]) -> String {
    let p = String::from_utf8_lossy(path);
    let parts: Vec<&str> = p.split('/').collect();
    match parts.iter().position(|s| *s == "indices") {
        Some(i) if i + 1 < parts.len() => parts[i + 1].to_string(),
        _ => p.replace('/', "_"),
    }
}

/// The operations: each `op` marker and the calls up to the next one.
fn operations(recs: &[Rec]) -> Vec<(String, Vec<Rec>)> {
    let mut ops: Vec<(String, Vec<Rec>)> = Vec::new();
    for r in recs {
        if r.name == "op" {
            let name = String::from_utf8_lossy(r.b(0)).into_owned();
            ops.push((name, Vec::new()));
        } else if let Some(last) = ops.last_mut() {
            if is_search(&r.name) {
                last.1.push(r.clone());
            }
        }
    }
    ops.retain(|(n, _)| n != "end");
    ops
}

fn is_search(name: &str) -> bool {
    name.starts_with("ffi_jvm_reader_") || name == "ffi_jvm_analyze_alloc"
}

fn is_write(name: &str) -> bool {
    name.starts_with("ffi_engine_")
        || name.starts_with("ffi_jvm_ingest_")
        || name == "ffi_jvm_analysis_register"
}

fn setup() {
    // SAFETY: plain setters; the upcall is a valid function for the process's life.
    unsafe {
        check(
            ffi_engine_set_commit_data_upcall(Some(empty_commit_data)),
            "commit upcall",
        );
        check(ffi_query_cache_set_budget(0), "query cache");
        check(ffi_agg_segment_cache_set_budget(0), "aggregation cache");
    }
}

/// Replays the captured index writes into `out`, at most `docs` documents per index.
/// `segments`: the segments each index ends with. Above one, a writer commits
/// (so flushes a segment) after each `1/segments` of its documents, the
/// capture's own force merges are skipped, and the final force merge stops at
/// `segments`.
fn build(recs: &[Rec], out: &Path, docs: Option<usize>, counted: bool, segments: usize) {
    if out.exists() {
        // A writer over an existing index would append to it.
        eprintln!("{} exists; build writes a fresh index", out.display());
        std::process::exit(2);
    }
    std::fs::create_dir_all(out).unwrap();
    let mut writers: HashMap<u64, u64> = HashMap::new();
    let mut written: HashMap<u64, usize> = HashMap::new();
    let mut prepared: HashMap<u64, u64> = HashMap::new();
    let mut plans: HashMap<i64, i32> = HashMap::new();
    let mut ingested: HashMap<u64, (i32, Vec<u8>, Vec<u8>, usize)> = HashMap::new();
    let mut skipped = 0usize;
    let full = |w: &HashMap<u64, usize>, h: u64| {
        docs.is_some_and(|n| w.get(&h).copied().unwrap_or(0) >= n)
    };
    // The prepared operations that will be applied, so a cut-down build prepares no others.
    let mut wanted = std::collections::HashSet::new();
    let mut per: HashMap<u64, usize> = HashMap::new();
    for r in recs.iter().filter(|r| r.rc == 0) {
        let key = match r.name.as_str() {
            "ffi_engine_writer_apply_prepared" | "ffi_engine_writer_apply_ingested" => r.u(1),
            _ => continue,
        };
        let n = per.entry(r.u(0)).or_default();
        if docs.is_none_or(|d| *n < d) {
            wanted.insert(key);
        }
        *n += 1;
    }
    // Documents each writer applies, for splitting it into `segments`.
    let mut applies: HashMap<u64, usize> = HashMap::new();
    for r in recs.iter().filter(|r| r.rc == 0) {
        if matches!(
            r.name.as_str(),
            "ffi_engine_writer_apply"
                | "ffi_engine_writer_apply_prepared"
                | "ffi_engine_writer_apply_ingested"
        ) {
            *applies.entry(r.u(0)).or_default() += 1;
        }
    }
    let flush_every = |h: &u64| {
        (segments > 1).then(|| {
            applies
                .get(h)
                .copied()
                .unwrap_or(0)
                .div_ceil(segments)
                .max(1)
        })
    };
    if counted {
        cachegrind(CG_START);
    }
    for r in recs {
        if !is_write(&r.name) || r.rc != 0 {
            continue;
        }
        // SAFETY: each call gets live slices of the captured bytes and live out-pointers.
        unsafe {
            match r.name.as_str() {
                "ffi_jvm_analysis_register" => {
                    let mut id = 0;
                    let b = r.b(0);
                    check(
                        ffi_jvm_analysis_register(b.as_ptr(), b.len(), &mut id),
                        &r.name,
                    );
                    if i64::from(id) != r.outs[0] {
                        eprintln!("analysis id {id} where the capture had {}", r.outs[0]);
                    }
                }
                "ffi_engine_writer_open_codec" => {
                    let dir = out.join(index_of(r.b(0)));
                    std::fs::create_dir_all(&dir).unwrap();
                    let path = dir.to_str().unwrap();
                    let (sort, parent) = (r.b(3), r.b(4));
                    let mut h = 0;
                    check(
                        ffi_engine_writer_open_codec(
                            path.as_ptr().cast(),
                            path.len(),
                            r.f(1),
                            r.u(2) as u8,
                            sort.as_ptr(),
                            sort.len(),
                            parent.as_ptr().cast(),
                            parent.len(),
                            r.i(5) as i32,
                            r.u(6) as u8,
                            r.i(7) as i32,
                            &mut h,
                        ),
                        &r.name,
                    );
                    writers.insert(r.outs[0] as u64, h);
                }
                "ffi_engine_writer_set_index_format" => check(
                    ffi_engine_writer_set_index_format(writers[&r.u(0)], r.i(1) as i32),
                    &r.name,
                ),
                "ffi_engine_writer_set_adaptive_auto" => check(
                    ffi_engine_writer_set_adaptive_auto(writers[&r.u(0)]),
                    &r.name,
                ),
                "ffi_engine_writer_set_options" => check(
                    ffi_engine_writer_set_options(
                        writers[&r.u(0)],
                        r.u(1) as u8,
                        r.f(2),
                        r.i(3),
                        r.u(4) as u8,
                        r.u(5) as u8,
                    ),
                    &r.name,
                ),
                "ffi_engine_writer_set_bp_reorder" => {
                    let fields = r.b(9);
                    check(
                        ffi_engine_writer_set_bp_reorder(
                            writers[&r.u(0)],
                            r.u(1) as u8,
                            r.i(2) as i32,
                            r.f(3) as f32,
                            r.i(4) as i32,
                            r.i(5) as i32,
                            r.f(6),
                            r.i(7) as i32,
                            r.f(8) as f32,
                            fields.as_ptr(),
                            fields.len(),
                        ),
                        &r.name,
                    )
                }
                "ffi_engine_writer_register_field" => {
                    let (b, mut n) = (r.b(1), 0);
                    check(
                        ffi_engine_writer_register_field(
                            writers[&r.u(0)],
                            b.as_ptr(),
                            b.len(),
                            &mut n,
                        ),
                        &r.name,
                    );
                    if i64::from(n) != r.outs[0] {
                        eprintln!("field number {n} where the capture had {}", r.outs[0]);
                    }
                }
                "ffi_engine_writer_apply" => {
                    let h = r.u(0);
                    if full(&written, h) {
                        skipped += 1;
                        continue;
                    }
                    *written.entry(h).or_default() += 1;
                    if flush_every(&h).is_some_and(|f| written[&h] % f == 0) {
                        let mut g = 0;
                        check(ffi_engine_writer_commit(writers[&h], 0, &mut g), "flush");
                    }
                    let b = r.b(1);
                    check(
                        ffi_engine_writer_apply(writers[&h], b.as_ptr(), b.len()),
                        &r.name,
                    )
                }
                "ffi_engine_prepare" => {
                    if !wanted.contains(&(r.outs[0] as u64)) {
                        continue;
                    }
                    let (b, mut id) = (r.b(0), 0);
                    check(ffi_engine_prepare(b.as_ptr(), b.len(), &mut id), &r.name);
                    prepared.insert(r.outs[0] as u64, id);
                }
                "ffi_engine_writer_apply_prepared" => {
                    let h = r.u(0);
                    let Some(id) = prepared.remove(&r.u(1)) else {
                        skipped += 1;
                        continue;
                    };
                    if full(&written, h) {
                        skipped += 1;
                        continue;
                    }
                    *written.entry(h).or_default() += 1;
                    if flush_every(&h).is_some_and(|f| written[&h] % f == 0) {
                        let mut g = 0;
                        check(ffi_engine_writer_commit(writers[&h], 0, &mut g), "flush");
                    }
                    check(ffi_engine_writer_apply_prepared(writers[&h], id), &r.name)
                }
                "ffi_jvm_ingest_register" => {
                    let (b, mut id) = (r.b(0), 0);
                    check(
                        ffi_jvm_ingest_register(b.as_ptr(), b.len(), &mut id),
                        &r.name,
                    );
                    plans.insert(r.outs[0], id);
                }
                "ffi_jvm_ingest_prepare" => {
                    // Held per thread until its apply: prepared again right before it.
                    if r.outs[0] != 0 && wanted.contains(&(r.outs[0] as u64)) {
                        ingested.insert(
                            r.outs[0] as u64,
                            (
                                plans[&r.i(0)],
                                r.b(1).to_vec(),
                                r.b(2).to_vec(),
                                r.u(3) as usize,
                            ),
                        );
                    }
                }
                "ffi_engine_writer_apply_ingested" => {
                    let h = r.u(0);
                    let Some((plan, src, id, cap)) = ingested.remove(&r.u(1)) else {
                        skipped += 1;
                        continue;
                    };
                    if full(&written, h) {
                        skipped += 1;
                        continue;
                    }
                    *written.entry(h).or_default() += 1;
                    if flush_every(&h).is_some_and(|f| written[&h] % f == 0) {
                        let mut g = 0;
                        check(ffi_engine_writer_commit(writers[&h], 0, &mut g), "flush");
                    }
                    let mut held = vec![0i64; cap.max(3)];
                    check(
                        ffi_jvm_ingest_prepare(
                            plan,
                            src.as_ptr(),
                            src.len(),
                            id.as_ptr(),
                            id.len(),
                            held.as_mut_ptr(),
                            held.len(),
                        ),
                        "ffi_jvm_ingest_prepare",
                    );
                    let soft = r.b(3);
                    check(
                        ffi_engine_writer_apply_ingested(
                            writers[&h],
                            held[0] as u64,
                            r.u(2) as u8,
                            soft.as_ptr(),
                            soft.len(),
                            r.i(4),
                            r.i(5),
                            r.i(6),
                            r.i(7),
                        ),
                        &r.name,
                    )
                }
                "ffi_engine_writer_commit" => {
                    let mut g = 0;
                    check(
                        ffi_engine_writer_commit(writers[&r.u(0)], r.u(1), &mut g),
                        &r.name,
                    )
                }
                "ffi_engine_writer_force_merge" if segments == 1 => {
                    let mut g = 0;
                    let h = writers[&r.u(0)];
                    check(
                        ffi_engine_writer_force_merge(h, r.i(1) as i32, r.u(2) as u8, &mut g),
                        &r.name,
                    );
                }
                _ => {}
            }
        }
    }
    // `segments` segments per index (one unless asked), committed, whatever the
    // capture's last state was.
    for &h in writers.values() {
        let mut g = 0;
        // SAFETY: live writer handles and out-pointers.
        unsafe {
            check(
                ffi_engine_writer_force_merge(h, segments as i32, 0, &mut g),
                "final force merge",
            );
            check(ffi_engine_writer_commit(h, 0, &mut g), "final commit");
        }
    }
    if counted {
        cachegrind(CG_STOP);
    }
    for &h in writers.values() {
        // SAFETY: a live writer handle, closed once.
        unsafe { check(ffi_engine_writer_close(h), "close") };
    }
    let total: usize = written.values().sum();
    eprintln!(
        "built {} indices: {total} documents written, {skipped} left out",
        writers.len()
    );
}

/// The newest commit of a Lucene directory: its generation and `segments_N` bytes.
fn last_commit(dir: &Path) -> Option<(i64, Vec<u8>)> {
    let generation = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| {
            let name = e.ok()?.file_name().into_string().ok()?;
            i64::from_str_radix(name.strip_prefix("segments_")?, 36).ok()
        })
        .max()?;
    let bytes = std::fs::read(dir.join(format!("segments_{}", to_base36(generation)))).ok()?;
    Some((generation, bytes))
}

/// FNV-1a over a result's bytes: equal results, equal digests.
fn fnv(bytes: &[u8]) -> i64 {
    let h = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    h as i64
}

fn to_base36(mut v: i64) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = Vec::new();
    loop {
        out.push(DIGITS[(v % 36) as usize]);
        v /= 36;
        if v == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).unwrap()
}

/// Opens one reader per replayed index under `out`, keyed by index name. Each
/// replayed index is one segment holding every document, so its `maxDoc` is the
/// sum of the segments' the node's last reader over that index had (no deletes).
/// With `delete_every` `Some(k)`, every `k`-th document of each segment
/// (doc ids 0, k, 2k, ...) is masked as deleted, as an NRT reader's in-memory
/// deletes would be.
/// Also says whether any index has other segments than the node's reader had.
fn open_readers(
    recs: &[Rec],
    out: &Path,
    delete_every: Option<usize>,
) -> (HashMap<String, u64>, bool) {
    let mut max_docs: HashMap<String, i32> = HashMap::new();
    for r in recs
        .iter()
        .filter(|r| r.name == "ffi_open_jvm_reader" && r.rc == 0)
    {
        let docs = r
            .b(2)
            .chunks_exact(4)
            .map(|c| i32::from_le_bytes(c.try_into().unwrap()))
            .sum();
        max_docs.insert(index_of(r.b(0)), docs);
    }
    let mut readers = HashMap::new();
    let mut differ = false;
    for (index, docs) in max_docs {
        let root = out.join(&index);
        let Some((generation, infos)) = last_commit(&root) else {
            eprintln!("no replayed commit for index {index}");
            std::process::exit(2);
        };
        let path = root.to_str().unwrap();
        let open = |expected: &[i32], live: Option<(&[u64], &[usize])>, h: &mut u64| {
            let (words, counts) = live.map_or((std::ptr::null(), std::ptr::null()), |(w, c)| {
                (w.as_ptr(), c.as_ptr())
            });
            // SAFETY: live slices and out-pointer; `counts` has one entry per
            // segment and `words` their sum.
            unsafe {
                ffi_open_jvm_reader(
                    path.as_ptr().cast(),
                    path.len(),
                    infos.as_ptr(),
                    infos.len(),
                    generation,
                    0,
                    expected.as_ptr(),
                    expected.len(),
                    words,
                    counts,
                    h,
                )
            }
        };
        let mut h = 0u64;
        let expected: Vec<i32> = if docs > 0 { vec![docs] } else { vec![] };
        let mut segs = expected.clone();
        let mut rc = open(&expected, None, &mut h);
        if rc != 0 {
            // A build with `--segments` above one: the library names the
            // segments' maxDocs it found; open over those.
            let msg = last_error();
            let found: Option<Vec<i32>> = msg
                .split_once("segment maxDocs [")
                .and_then(|(_, rest)| rest.split_once(']'))
                .map(|(list, _)| list.split(", ").filter_map(|v| v.parse().ok()).collect());
            match found {
                Some(found) if found.iter().sum::<i32>() == docs => {
                    rc = open(&found, None, &mut h);
                    segs = found;
                    differ = true;
                }
                _ => eprintln!("{msg}"),
            }
        }
        if let (0, Some(k)) = (rc, delete_every) {
            let (mut words, mut counts) = (Vec::new(), Vec::new());
            for &max_doc in &segs {
                let n = (max_doc as usize).div_ceil(64);
                let start = words.len();
                words.resize(start + n, u64::MAX);
                if max_doc % 64 != 0 {
                    words[start + n - 1] = (1u64 << (max_doc % 64)) - 1;
                }
                for d in (0..max_doc as usize).step_by(k) {
                    words[start + d / 64] &= !(1u64 << (d % 64));
                }
                counts.push(n);
            }
            rc = open(&segs, Some((&words, &counts)), &mut h);
        }
        check(rc, &format!("open reader over {index}"));
        readers.insert(index, h);
    }
    (readers, differ)
}

/// Captured reader handle -> the index it reads.
fn reader_indices(recs: &[Rec]) -> HashMap<u64, String> {
    recs.iter()
        .filter(|r| r.name == "ffi_open_jvm_reader" && r.rc == 0)
        .map(|r| (r.outs[0] as u64, index_of(r.b(0))))
        .collect()
}

fn free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        // SAFETY: a buffer the library allocated and handed over, freed once.
        unsafe { ffi_jvm_free_bytes(ptr, len) };
    }
}

/// Runs one captured search call; its status and a small digest of what it returned.
fn run(r: &Rec, h: u64) -> (i32, i64) {
    let mut p: *mut u8 = std::ptr::null_mut();
    let mut len = 0usize;
    // SAFETY: each call gets live slices of the captured bytes and live
    // out-buffers of the capacities the capture recorded.
    unsafe {
        match r.name.as_str() {
            "ffi_jvm_reader_search" => {
                let (q, n) = (r.b(1), r.u(4) as usize);
                let (mut docs, mut scores) = (vec![0i32; n], vec![0f32; n]);
                let (mut hits, mut total, mut lower) = (0usize, 0i64, false);
                let rc = ffi_jvm_reader_search(
                    h,
                    q.as_ptr(),
                    q.len(),
                    r.u(2) as usize,
                    r.i(3),
                    docs.as_mut_ptr(),
                    scores.as_mut_ptr(),
                    n,
                    &mut hits,
                    &mut total,
                    &mut lower,
                );
                (rc, total)
            }
            "ffi_jvm_reader_search_sliced" => {
                let (q, sl, n) = (r.b(1), r.b(2), r.u(5) as usize);
                let (mut docs, mut scores) = (vec![0i32; n], vec![0f32; n]);
                let (mut hits, mut total, mut lower) = (0usize, 0i64, false);
                let rc = ffi_jvm_reader_search_sliced(
                    h,
                    q.as_ptr(),
                    q.len(),
                    sl.as_ptr(),
                    sl.len(),
                    r.u(3) as usize,
                    r.i(4),
                    docs.as_mut_ptr(),
                    scores.as_mut_ptr(),
                    n,
                    &mut hits,
                    &mut total,
                    &mut lower,
                );
                (rc, total)
            }
            "ffi_jvm_reader_search_sorted_alloc" => {
                let (q, s) = (r.b(1), r.b(2));
                let (dc, vc) = (r.u(5) as usize, r.u(6) as usize);
                let (mut docs, mut values, mut counts) =
                    (vec![0i32; dc], vec![0i64; vc], [0i64; 16]);
                let rc = ffi_jvm_reader_search_sorted_alloc(
                    h,
                    q.as_ptr(),
                    q.len(),
                    s.as_ptr(),
                    s.len(),
                    r.u(3) as usize,
                    r.i(4),
                    docs.as_mut_ptr(),
                    dc,
                    values.as_mut_ptr(),
                    vc,
                    counts.as_mut_ptr(),
                    &mut p,
                    &mut len,
                );
                free(p, len);
                (rc, counts[0])
            }
            "ffi_jvm_reader_aggregate_alloc" => {
                let (q, a) = (r.b(1), r.b(2));
                let (cc, vc, sc) = (r.u(4) as usize, r.u(5) as usize, r.u(6) as usize);
                let (mut counts, mut values, mut segs) =
                    (vec![0i64; cc], vec![0f64; vc], vec![0i64; sc]);
                // `[counted, total, lower bound, per-segment counts written]`:
                // the library's AGGREGATE_TOTAL slots.
                let mut total = [0i64; 4];
                let rc = ffi_jvm_reader_aggregate_alloc(
                    h,
                    q.as_ptr(),
                    q.len(),
                    a.as_ptr(),
                    a.len(),
                    r.i(3),
                    counts.as_mut_ptr(),
                    cc,
                    values.as_mut_ptr(),
                    vc,
                    total.as_mut_ptr(),
                    segs.as_mut_ptr(),
                    sc,
                    &mut p,
                    &mut len,
                );
                let digest = if p.is_null() {
                    total[1]
                } else {
                    fnv(std::slice::from_raw_parts(p, len))
                };
                free(p, len);
                (rc, digest)
            }
            "ffi_jvm_reader_aggregate_tree_alloc"
            | "ffi_jvm_reader_aggregate_tree_cached_alloc" => {
                let (q, t) = (r.b(1), r.b(2));
                let f = if r.name.ends_with("cached_alloc") {
                    ffi_jvm_reader_aggregate_tree_cached_alloc
                } else {
                    ffi_jvm_reader_aggregate_tree_alloc
                };
                let rc = f(
                    h,
                    q.as_ptr(),
                    q.len(),
                    t.as_ptr(),
                    t.len(),
                    &mut p,
                    &mut len,
                );
                free(p, len);
                (rc, len as i64)
            }
            "ffi_jvm_reader_search_collapsed_alloc" => {
                let (q, s, c) = (r.b(1), r.b(2), r.b(3));
                let rc = ffi_jvm_reader_search_collapsed_alloc(
                    h,
                    q.as_ptr(),
                    q.len(),
                    s.as_ptr(),
                    s.len(),
                    c.as_ptr(),
                    c.len(),
                    r.u(4) as usize,
                    &mut p,
                    &mut len,
                );
                free(p, len);
                (rc, len as i64)
            }
            "ffi_jvm_reader_search_hybrid_alloc" => {
                let b = r.b(1);
                let rc =
                    ffi_jvm_reader_search_hybrid_alloc(h, b.as_ptr(), b.len(), &mut p, &mut len);
                free(p, len);
                (rc, len as i64)
            }
            "ffi_jvm_reader_count_terminates" => {
                let (q, s) = (r.b(1), r.b(2));
                let mut t = false;
                let rc = ffi_jvm_reader_count_terminates(
                    h,
                    q.as_ptr(),
                    q.len(),
                    s.as_ptr(),
                    s.len(),
                    &mut t,
                );
                (rc, i64::from(t))
            }
            "ffi_jvm_reader_knn" => {
                let (b, n) = (r.b(1), r.u(2) as usize);
                let (mut docs, mut scores, mut count) = (vec![0i32; n], vec![0f32; n], 0usize);
                let rc = ffi_jvm_reader_knn(
                    h,
                    b.as_ptr(),
                    b.len(),
                    docs.as_mut_ptr(),
                    scores.as_mut_ptr(),
                    n,
                    &mut count,
                );
                (rc, count as i64)
            }
            "ffi_jvm_reader_documents" => {
                let (docs, filter, cap) = (r.b(2), r.b(4), r.u(5) as usize);
                let docs: Vec<i32> = docs
                    .chunks_exact(4)
                    .map(|c| i32::from_le_bytes(c.try_into().unwrap()))
                    .collect();
                let mut buf = vec![0u8; cap];
                let rc = ffi_jvm_reader_documents(
                    h,
                    r.i(1) as i32,
                    docs.as_ptr(),
                    docs.len(),
                    r.u(3) as u32,
                    filter.as_ptr(),
                    filter.len(),
                    buf.as_mut_ptr(),
                    cap,
                );
                (rc, 0)
            }
            "ffi_jvm_reader_document_alloc" => {
                let rc = ffi_jvm_reader_document_alloc(
                    h,
                    r.i(1) as i32,
                    r.i(2) as i32,
                    r.u(3) as u32,
                    &mut p,
                    &mut len,
                );
                free(p, len);
                (rc, len as i64)
            }
            "ffi_jvm_reader_doc_values_alloc" => {
                let fields: Vec<i32> = r
                    .b(3)
                    .chunks_exact(4)
                    .map(|c| i32::from_le_bytes(c.try_into().unwrap()))
                    .collect();
                let rc = ffi_jvm_reader_doc_values_alloc(
                    h,
                    r.i(1) as i32,
                    r.i(2) as i32,
                    fields.as_ptr(),
                    fields.len(),
                    &mut p,
                    &mut len,
                );
                free(p, len);
                (rc, len as i64)
            }
            "ffi_jvm_reader_doc_freq" => {
                let (f, t) = (r.b(1), r.b(2));
                let mut n = 0i64;
                let rc =
                    ffi_jvm_reader_doc_freq(h, f.as_ptr(), f.len(), t.as_ptr(), t.len(), &mut n);
                (rc, n)
            }
            "ffi_jvm_reader_prefetch_documents" => {
                let docs: Vec<i32> = r
                    .b(2)
                    .chunks_exact(4)
                    .map(|c| i32::from_le_bytes(c.try_into().unwrap()))
                    .collect();
                (
                    ffi_jvm_reader_prefetch_documents(h, r.i(1) as i32, docs.as_ptr(), docs.len()),
                    0,
                )
            }
            "ffi_jvm_analyze_alloc" => {
                let (s, f, t) = (r.b(0), r.b(1), r.b(2));
                let rc = ffi_jvm_analyze_alloc(
                    s.as_ptr(),
                    s.len(),
                    f.as_ptr(),
                    f.len(),
                    t.as_ptr(),
                    t.len(),
                    &mut p,
                    &mut len,
                );
                free(p, len);
                (rc, len as i64)
            }
            other => panic!("no replay for {other}"),
        }
    }
}

struct Searcher {
    readers: HashMap<String, u64>,
    indices: HashMap<u64, String>,
    /// The index is laid out otherwise than on the node (more segments, or
    /// deletes): the captured fetches name doc ids of the node's layout, so
    /// only the searches run.
    searches_only: bool,
}

impl Searcher {
    fn new(recs: &[Rec], out: &Path, delete_every: Option<usize>) -> Self {
        // Analyzers the capture registered, in the same order, so ids match.
        for r in recs
            .iter()
            .filter(|r| r.name == "ffi_jvm_analysis_register" && r.rc == 0)
        {
            let (b, mut id) = (r.b(0), 0);
            // SAFETY: a live slice and out-pointer.
            unsafe {
                check(
                    ffi_jvm_analysis_register(b.as_ptr(), b.len(), &mut id),
                    &r.name,
                )
            };
        }
        let (readers, segments_differ) = open_readers(recs, out, delete_every);
        Searcher {
            readers,
            searches_only: delete_every.is_some() || segments_differ,
            indices: reader_indices(recs),
        }
    }

    fn handle(&self, r: &Rec) -> u64 {
        if r.name == "ffi_jvm_analyze_alloc" {
            return 0;
        }
        let index = self.indices.get(&r.u(0)).unwrap_or_else(|| {
            panic!(
                "{}: reader handle {} was never opened in the capture",
                r.name,
                r.u(0)
            )
        });
        *self
            .readers
            .get(index)
            .unwrap_or_else(|| panic!("no replayed index {index}"))
    }

    /// Runs `calls`; how many returned another status than in the capture.
    fn run_all(&self, calls: &[Rec], verbose: bool) -> usize {
        let mut differ = 0;
        for r in calls {
            if self.searches_only
                && matches!(
                    r.name.as_str(),
                    "ffi_jvm_reader_documents"
                        | "ffi_jvm_reader_document_alloc"
                        | "ffi_jvm_reader_doc_values_alloc"
                        | "ffi_jvm_reader_prefetch_documents"
                )
            {
                continue;
            }
            let (rc, digest) = run(r, self.handle(r));
            if rc != r.rc {
                differ += 1;
                if verbose {
                    eprintln!(
                        "  {}: status {rc} (capture {}): {}",
                        r.name,
                        r.rc,
                        last_error()
                    );
                }
            } else if verbose {
                let captured = r
                    .outs
                    .first()
                    .map(|v| format!(" capture {v}"))
                    .unwrap_or_default();
                eprintln!("  {}: ok, digest {digest}{captured}", r.name);
            }
        }
        differ
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let usage =
        "osb-replay list|build|check|search|time CAPTURE [OUT] [OPERATION] [--docs N] [--segments N] [--count] [--delete-every K] [--reps N] [-v]";
    let cmd = args.get(1).expect(usage).as_str();
    let data = std::fs::read(args.get(2).expect(usage)).unwrap();
    let recs = parse(&data);
    let flag = |f: &str| args.iter().position(|a| a == f);
    let verbose = flag("-v").is_some();
    let delete_every: Option<usize> = flag("--delete-every").map(|i| args[i + 1].parse().unwrap());
    match cmd {
        "list" => {
            for (name, calls) in operations(&recs) {
                println!("{name}\t{}", calls.len());
            }
        }
        "build" => {
            setup();
            let docs = flag("--docs").map(|i| args[i + 1].parse().unwrap());
            let segments = flag("--segments").map_or(1, |i| args[i + 1].parse().unwrap());
            build(
                &recs,
                Path::new(&args[3]),
                docs,
                flag("--count").is_some(),
                segments,
            );
        }
        "check" => {
            setup();
            let s = Searcher::new(&recs, Path::new(&args[3]), delete_every);
            let mut bad = 0;
            for (name, calls) in operations(&recs) {
                if verbose {
                    eprintln!("{name}");
                }
                let differ = s.run_all(&calls, verbose);
                println!(
                    "{name}\t{}\t{}",
                    calls.len(),
                    if differ == 0 { "ok" } else { "DIFFERS" }
                );
                bad += usize::from(differ > 0);
            }
            if bad > 0 {
                std::process::exit(1);
            }
        }
        "search" => {
            setup();
            let want = args.get(4).expect(usage);
            let ops = operations(&recs);
            let (_, calls) = ops
                .iter()
                .find(|(n, _)| n == want)
                .unwrap_or_else(|| panic!("no operation {want}"));
            let s = Searcher::new(&recs, Path::new(&args[3]), delete_every);
            s.run_all(calls, false);
            cachegrind(CG_START);
            let differ = s.run_all(calls, verbose);
            cachegrind(CG_STOP);
            if differ > 0 {
                eprintln!("{want}: {differ} calls returned another status than in the capture");
                std::process::exit(1);
            }
        }
        "time" => {
            setup();
            let want = args.get(4).expect(usage);
            let reps: usize = flag("--reps").map_or(50, |i| args[i + 1].parse().unwrap());
            let ops = operations(&recs);
            let (_, calls) = ops
                .iter()
                .find(|(n, _)| n == want)
                .unwrap_or_else(|| panic!("no operation {want}"));
            let s = Searcher::new(&recs, Path::new(&args[3]), delete_every);
            for _ in 0..3 {
                s.run_all(calls, false);
            }
            let mut us: Vec<f64> = (0..reps)
                .map(|_| {
                    let t = std::time::Instant::now();
                    s.run_all(calls, false);
                    t.elapsed().as_secs_f64() * 1e6
                })
                .collect();
            us.sort_by(f64::total_cmp);
            println!(
                "{want}\tmin_us {:.0}\tmedian_us {:.0}",
                us[0],
                us[us.len() / 2]
            );
        }
        _ => panic!("{usage}"),
    }
}
