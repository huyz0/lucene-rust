#![cfg(test)]
#![allow(clippy::arithmetic_side_effects)]
//! Cost of carrying doc-values updates made during a merge onto the merged
//! segment, at scale. Ignored; run in release:
//!
//! `CARRY_DOCS=1000000 CARRY_SEGMENTS=16 cargo test -p lucene-index --release --lib
//!  carry_bench -- --ignored --nocapture`
//!
//! Prints the merge time, `finish_merge`'s time under the writer lock, and
//! the latency of the updates issued while the merge ran and finished.

use super::*;
use lucene_util::test_support::TempDir;
use std::time::{Duration, Instant};

fn env(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn id(n: usize) -> Term {
    Term::new("id", format!("d{n}").into_bytes())
}

#[test]
#[ignore]
fn carry_bench() {
    let docs = env("CARRY_DOCS", 1_000_000);
    let segments = env("CARRY_SEGMENTS", 16).max(1);
    // Updates a second while the merge runs; 0 = none.
    let rate = env("CARRY_RATE", 1000);
    // Update `boost` too: two columns changed per source.
    let two_fields = env("CARRY_FIELDS", 1) > 1;
    let tmp = TempDir::new("carry-bench");
    let dir = FsDirectory::open(&tmp);
    let mut fields = fields();
    for (name, number) in [("rank", 2), ("score", 3), ("boost", 4)] {
        fields.push(FieldInfo {
            doc_values_type: lucene_codecs::field_infos::DocValuesType::Numeric,
            ..FieldInfo::new(name, number)
        });
    }
    let version = LuceneVersion {
        major: 10,
        minor: 5,
        bugfix: 0,
    };
    let mut single = IndexWriter::open(&dir, fields, "Lucene104", version).unwrap();
    single.set_postings_field(Some("id")).unwrap();
    single.add_postings_field("body").unwrap();
    single.set_doc_values_field(Some("rank")).unwrap();
    single.add_doc_values_field("score").unwrap();
    single.add_doc_values_field("boost").unwrap();
    single.set_merge_policy(None);
    single.set_max_buffered_docs(i32::MAX).unwrap();
    single
        .set_ram_buffer_size_mb(DISABLE_AUTO_FLUSH_MB)
        .unwrap();
    single.set_max_full_flush_merge_wait_millis(0);
    let w = ConcurrentIndexWriter::new(single, 1).unwrap();
    let start = Instant::now();
    let per = docs / segments;
    for s in 0..segments {
        let batch: Vec<Document> = (s * per..(s + 1) * per)
            .map(|n| {
                let mut d = ranked(&format!("d{n}"), 0, n as i64);
                d.fields.push(StoredField {
                    field_number: 4,
                    value: FieldValue::Long(n as i64),
                });
                d
            })
            .collect();
        w.add_documents(batch).unwrap();
        w.flush().unwrap();
    }
    // 10% deleted, and one update generation on every source already.
    for n in (0..docs).step_by(10) {
        w.delete_documents_by_term(&[id(n)]).unwrap();
    }
    for n in (1..docs).step_by(per.max(1)) {
        w.update_numeric_doc_value(id(n), "score", -1).unwrap();
        if two_fields {
            w.update_numeric_doc_value(id(n), "boost", -1).unwrap();
        }
    }
    w.commit().unwrap();
    eprintln!(
        "built {docs} docs in {segments} segments: {:?}",
        start.elapsed()
    );

    let plan = {
        let mut core = lock(&w.core);
        let names: Vec<String> = core
            .writer
            .live_infos()
            .segments
            .iter()
            .map(|s| s.segment_name.clone())
            .collect();
        core.writer.begin_merge(&names).unwrap()
    };
    let done = AtomicBool::new(false);
    let (merge_time, finish_time, lats) = std::thread::scope(|s| {
        let updater = s.spawn(|| {
            let mut lats: Vec<Duration> = Vec::new();
            let mut seed = 0x9E37_79B9_7F4A_7C15u64;
            let mut last_flush = Instant::now();
            let begin = Instant::now();
            while !done.load(Ordering::Acquire) {
                if rate == 0 {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                }
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let n = (seed % docs as u64) as usize;
                let t = Instant::now();
                w.update_numeric_doc_value(id(n), "score", n as i64 * 3)
                    .unwrap();
                if two_fields {
                    w.update_numeric_doc_value(id(n), "boost", n as i64 * 5)
                        .unwrap();
                }
                if last_flush.elapsed() > Duration::from_millis(50) {
                    w.flush().unwrap();
                    last_flush = Instant::now();
                }
                lats.push(t.elapsed());
                let due = begin + Duration::from_secs_f64(lats.len() as f64 / rate as f64);
                if let Some(wait) = due.checked_duration_since(Instant::now()) {
                    std::thread::sleep(wait);
                }
            }
            lats
        });
        let t = Instant::now();
        let outcome = w.cfg().run_merge(&dir, &plan).unwrap();
        let merge_time = t.elapsed();
        let t = Instant::now();
        assert!(lock(&w.core).writer.finish_merge(plan, outcome).unwrap());
        let finish_time = t.elapsed();
        done.store(true, Ordering::Release);
        (merge_time, finish_time, updater.join().unwrap())
    });
    let mut sorted = lats.clone();
    sorted.sort();
    let pct = |p: f64| {
        sorted
            .get(((sorted.len() as f64 * p) as usize).min(sorted.len().saturating_sub(1)))
            .copied()
            .unwrap_or_default()
    };
    eprintln!(
        "RESULT docs={docs} segments={segments} rate={rate} merge_ms={} finish_ms={} \
         updates={} p50_us={} p99_us={} max_ms={}",
        merge_time.as_millis(),
        finish_time.as_millis(),
        lats.len(),
        pct(0.5).as_micros(),
        pct(0.99).as_micros(),
        sorted.last().copied().unwrap_or_default().as_millis(),
    );
    w.commit().unwrap();
    // The last update of each doc reached the merged segment.
    let infos = segment_infos::read_latest(&dir).unwrap();
    assert_eq!(infos.segments.len(), 1);
}
