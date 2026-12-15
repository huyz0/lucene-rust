"""Build a separate allocation probe in a disposable sbx checkout, restoring source on exit."""
import subprocess
import sys
from pathlib import Path
from shutil import copyfile

COUNTERS = """
thread_local! {
    static BENCH: std::cell::Cell<(u64, u64, i64, i64)> =
        const { std::cell::Cell::new((0, 0, 0, 0)) };
}
fn bench_delta(bytes: usize, freed: usize, allocation: bool) {
    let _ = BENCH.try_with(|cell| {
        let (calls, traffic, live, peak) = cell.get();
        let next = live.saturating_sub(freed as i64).saturating_add(bytes as i64);
        cell.set((calls.saturating_add(u64::from(allocation)),
            traffic.saturating_add(bytes as u64), next, peak.max(next)));
    });
}
#[no_mangle]
pub extern "C" fn ffi_sparse_bench_probe(which: i32) -> i64 {
    std::panic::catch_unwind(|| BENCH.with(|c| {
        let (calls, bytes, _, peak) = c.get();
        match which {
            0 => { c.set((0, 0, 0, 0)); 0 }
            1 => calls as i64,
            2 => bytes as i64,
            3 => peak,
            _ => -1,
        }
    })).unwrap_or(-1)
}
"""
def main():
    output = Path(sys.argv[1])
    path = Path("crates/lucene-ffi/src/lib.rs")
    original = path.read_bytes()
    source = original.decode()
    changes = [
        ("lucene_util::memory::on_alloc(layout.size());", "bench_delta(layout.size(), 0, true);", 2),
        ("lucene_util::memory::on_free(layout.size());", "bench_delta(0, layout.size(), false);", 1),
        ("if new_size >= layout.size() {", "bench_delta(new_size, layout.size(), true);", 1),
    ]
    for needle, insert, count in changes:
        if source.count(needle) != count:
            raise ValueError(needle)
        source = source.replace(needle, insert + "\n            " + needle)
    try:
        path.write_bytes((source + COUNTERS).encode())
        subprocess.run(["cargo", "build", "--release", "--locked", "-p", "lucene-ffi",
                        "--no-default-features", "--features", "crypto,mimalloc"], check=True)
        copyfile("target/release/liblucene_ffi.so", output)
    finally:
        path.write_bytes(original)


if __name__ == "__main__":
    main()
