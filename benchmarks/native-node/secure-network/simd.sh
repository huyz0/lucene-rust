set -eu
for cpu in x86-64 x86-64-v3; do
  rustc --edition=2021 -O -Ctarget-cpu="$cpu" repo/crates/lucene-util/tools/search_kernels.rs -o range-bench
  ./range-bench > "$cpu.csv"
  rustc --edition=2021 -O -Ctarget-cpu="$cpu" repo/benchmarks/native-node/experiments/byte_bench.rs -o byte-bench
  ./byte-bench > "$cpu-byte.csv"
done
