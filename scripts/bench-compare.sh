#!/usr/bin/env bash
# Run both engines over the same index and query set, join on query id, and
# report the ratio per query plus the gate verdict.
#
# Cross-checks recall BEFORE comparing timings: if the two engines disagree on
# hit counts or top-50 doc ids, the timings are measuring different work and the
# ratio is meaningless. A speedup obtained by returning fewer results is a bug
# report, not a benchmark result.
#
# Usage: scripts/bench-compare.sh [--index DIR] [--queries F] [--warmup-ms N] [--measure-ms N]
#                                 [--pin CPUS] [--tsv FILE]
# --tsv writes the joined results (id, qps both sides, ratio, recall verdict)
# for scripts/bench-gate.py.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

INDEX="$PWD/benchmarks/.corpus/merged"
QUERIES="$PWD/benchmarks/queries.tsv"
WARMUP=2000     # ms of warmup per query
ITERS=3000      # ms of measurement per query
JARS="$PWD/fixtures/.jars"
# i5-13600KF is a hybrid part: P-cores 0-11 (SMT), E-cores 12-19. Pin to a
# single P-core pair so the scheduler cannot migrate a run onto an E-core
# mid-measurement, which would otherwise dominate the variance.
PIN="0,1"
TSV=""

while [ $# -gt 0 ]; do
  case "$1" in
    --index)   INDEX="$2";   shift 2 ;;
    --queries) QUERIES="$2"; shift 2 ;;
    --warmup-ms) WARMUP="$2"; shift 2 ;;
    --measure-ms) ITERS="$2"; shift 2 ;;
    --pin)     PIN="$2";     shift 2 ;;
    --jars)    JARS="$2";    shift 2 ;;
    --tsv)     TSV="$2";     shift 2 ;;
    -h|--help) sed -n '2,15p' "$0"; exit 0 ;;
    *) echo "bench-compare: unknown argument: $1" >&2; exit 2 ;;
  esac
done

# shellcheck source=scripts/lib-lucene-jars.sh
source "$(dirname "$0")/lib-lucene-jars.sh"
CP=$(lucene_classpath lucene-core lucene-analysis-common)

OUT=$(mktemp -d); trap 'rm -rf "$OUT"' EXIT

echo "bench-compare: building runners"
if [[ -z "${BENCH_RUNNER:-}" ]]; then
  # Use the executable Cargo actually built, even with a relative target dir.
  BENCH_RUNNER=$(
    cd benchmarks/rust-runner || exit 1
    cargo build --release --quiet --bin bench-runner --message-format=json-render-diagnostics |
      python3 -c '
import json, sys
paths = [row["executable"] for row in map(json.loads, sys.stdin)
         if row["reason"] == "compiler-artifact" and row.get("executable")
         and row["target"]["name"] == "bench-runner"]
if len(paths) != 1:
    sys.exit("bench-compare: expected one bench-runner executable")
print(paths[0])'
  )
fi
javac -nowarn -cp "$CP" -d "$OUT/classes" benchmarks/java-runner/src/BenchRunner.java

# Refuse to measure on a busy machine. the own risk section named "measuring
# the wrong thing" as the dominant risk, and this has now bitten twice: a run
# reporting 56.8 qps where three quiet runs gave 102-105, and an LTO comparison
# spanning 59-131 qps, both with an unrelated build saturating the CPU. A
# contaminated benchmark is worse than no benchmark, because it gets written
# down.
LOAD=$(cut -d' ' -f1 /proc/loadavg)
MAXLOAD="${BENCH_MAX_LOAD:-1.5}"
if awk "BEGIN{exit !($LOAD > $MAXLOAD)}"; then
  echo "bench-compare: refusing to measure -- 1-minute load average is $LOAD (limit $MAXLOAD)." >&2
  echo "  Something else is using the CPU; results would not be reproducible." >&2
  ps -eo pcpu,comm --sort=-pcpu | head -4 | sed 's/^/    /' >&2
  echo "  Wait for the machine to settle, or override with BENCH_MAX_LOAD=<n>." >&2
  exit 3
fi

command -v taskset >/dev/null && PINCMD=(taskset -c "$PIN") || PINCMD=()

echo "bench-compare: index=$INDEX warmup=${WARMUP}ms measure=${ITERS}ms pinned=${PIN:-none}"
# Record each side separately, including retries. Counters span the whole
# process (including JVM startup), never the build or the other runner.
measure() {
  local side=$1
  shift
  if [[ -z ${SMART_GATE_COUNTERS:-} ]]; then
    "${PINCMD[@]}" "$@"
    return
  fi
  local report
  report=$(mktemp "$SMART_GATE_COUNTERS/$side.XXXXXX")
  "${PINCMD[@]}" perf stat -x ';' -o "$report" \
    -e cycles,instructions,branches,branch-misses,cache-misses -- "$@" || return $?
  # Hybrid CPUs also emit rows for the unused core type.
  awk -F';' '$1 ~ /^[0-9]+$/ {
    for (i=1; i<=5; i++) if ($3 ~ ("(^|/)" events[i] "(/|$)")) seen[i]=1
  } BEGIN {split("cycles instructions branches branch-misses cache-misses", events, " ")}
  END {if (length(seen) != 5) exit 1}' "$report" || {
    echo "bench-compare: missing hardware counters in $report" >&2
    return 1
  }
}
echo "bench-compare: running Rust"
measure rust "$BENCH_RUNNER" \
    "$INDEX" "$QUERIES" "$WARMUP" "$ITERS" > "$OUT/rust.tsv"
echo "bench-compare: running Java"
measure java java --enable-native-access=ALL-UNNAMED --add-modules jdk.incubator.vector \
    -Xmx4g -cp "$OUT/classes:$CP" BenchRunner \
    "$INDEX" "$QUERIES" "$WARMUP" "$ITERS" > "$OUT/java.tsv" 2>"$OUT/java.err" || {
      echo "bench-compare: java runner failed"; cat "$OUT/java.err"; exit 1; }

python3 scripts/bench-join.py "$OUT/rust.tsv" "$OUT/java.tsv" "$TSV" "$QUERIES"
