#!/usr/bin/env bash
# Keep each run's raw line hits so the same source can be tested by several targets.
set -euo pipefail
cd "$(dirname "$0")/.."
out="${CARGO_TARGET_DIR:-target}/workspace.lcov"
mkdir -p "$(dirname "$out")"
# The split nextest/report workflow can retain profiles from older sources.
# Keep the compiled artifacts and start a new set of counters.
cargo llvm-cov clean --profraw-only
scripts/coverage.sh --workspace -- --no-default-ignore-filename-regex --include-build-script \
    --lcov --output-path "$out"
python3 scripts/check-rust-coverage.py --csv "${out%.lcov}.csv" "$out" "$@"
