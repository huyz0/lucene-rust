"""Build a separate allocation-counting library in a disposable sbx checkout."""
from pathlib import Path
from shutil import copyfile
import subprocess
import sys

COUNTER = """
static BENCH_TRAFFIC: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
fn bench_allocate(bytes: usize) {
    BENCH_TRAFFIC.fetch_add(bytes as u64, std::sync::atomic::Ordering::Relaxed);
}
"""


def main():
    root = Path("crates/lucene-ffi/src")
    lib, memory = root / "lib.rs", root / "memory.rs"
    originals = {p: p.read_bytes() for p in (lib, memory)}
    body = originals[lib].decode()
    for needle, call, count in [
        ("lucene_util::memory::on_alloc(layout.size());", "bench_allocate(layout.size());", 2),
        ("if new_size >= layout.size() {", "bench_allocate(new_size);", 1),
    ]:
        if body.count(needle) != count:
            raise ValueError(needle)
        body = body.replace(needle, call + "\n            " + needle)
    counters = originals[memory].decode()
    needle = "            s.timed_out,"
    if counters.count(needle) != 1:
        raise ValueError(needle)
    counters = counters.replace(needle, needle + """
            crate::BENCH_TRAFFIC.load(std::sync::atomic::Ordering::Relaxed) as i64,""")
    try:
        lib.write_bytes((body + COUNTER).encode())
        memory.write_bytes(counters.encode())
        subprocess.run(["cargo", "build", "--locked", "--release", "-p", "lucene-ffi",
                        "--no-default-features", "--features", "crypto,mimalloc"], check=True)
        copyfile("target/release/liblucene_ffi.so", sys.argv[1])
    finally:
        for path, original in originals.items():
            path.write_bytes(original)


if __name__ == "__main__":
    main()
