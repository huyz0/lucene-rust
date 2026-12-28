#!/usr/bin/env bash
# Tests under coverage, then the report -- without lucene-ffi's cdylib.
#
#   scripts/coverage.sh <selection/test args...> [-- <report args...>]
#   scripts/coverage.sh --workspace -- --summary-only --fail-under-lines 95
#   scripts/coverage.sh -p lucene-index --no-fail-fast -- --summary-only
#   COVERAGE_RUNNER=nextest scripts/coverage.sh --workspace -- --summary-only
#
# COVERAGE_RUNNER=nextest runs the tests through `cargo llvm-cov nextest`
# (cargo-nextest: one process per test, all cores busy across binaries, a
# per-test timeout from .config/nextest.toml) instead of `cargo test`. CI uses
# it; the line counts are the same, since doctests count under neither.
#
# Why not plain `cargo llvm-cov`: lucene-ffi is built as an `rlib` *and* a
# `cdylib`, and cargo-llvm-cov hands every executable file under its target
# directory to `llvm-cov` as an object -- the `.so` included. Nothing ever
# loads that `.so` in a test run, but it carries a coverage record for every
# `#[no_mangle]` entry point under the *unmangled* name the executed copies
# also have. `llvm-cov` keeps the first record it loads for a name and drops
# the rest, and when the `.so`'s came first the report showed the never-run
# copy: lucene-ffi's results*.rs, directory.rs, explain.rs and ffm_bridge.rs
# read 90-95% while their executed code was 96-100% covered (crate 96.0%
# reported vs 98.2% real). Deleting the `.so` between the run and the report
# removes the phantom copy and nothing else -- no test binary links it.
#
# What this cannot fix: the same first-record-wins rule between two *executed*
# copies of a `#[no_mangle]` function -- lucene-ffi's unit-test binary and its
# `tests/resource_bounds.rs` binary (which links the rlib) both carry one, under
# different function hashes, and the report shows whichever loads first. See
# docs/mechanical-gates.md#coverage-objects.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

# Coverage maps are independent of DWARF. Keep the much larger instrumented
# test profile separate from normal debug and incremental build settings.
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0

run_args=()
report_args=()
seen_sep=0
for a in "$@"; do
  if [ "$seen_sep" = 0 ] && [ "$a" = "--" ]; then
    seen_sep=1
    continue
  fi
  if [ "$seen_sep" = 0 ]; then run_args+=("$a"); else report_args+=("$a"); fi
done

# The test run's package selection is also the report's; the test-only flags
# (`--no-fail-fast`, ...) are not report flags, so only selection is carried.
# `--workspace`/`--all` are not carried either: `cargo llvm-cov report`
# rejects them (CI's pinned 0.8.7: "--workspace is specific to [test, ...]"),
# and a report with no package selection already covers the whole workspace.
select_args=()
i=0
while [ $i -lt ${#run_args[@]} ]; do
  a="${run_args[$i]}"
  case "$a" in
    --workspace|--all) ;;
    -p|--package|--exclude|--exclude-from-report)
      select_args+=("$a" "${run_args[$((i + 1))]}")
      i=$((i + 1)) ;;
    -p*|--package=*|--exclude=*|--exclude-from-report=*) select_args+=("$a") ;;
  esac
  i=$((i + 1))
done

if [ "${COVERAGE_RUNNER:-test}" = nextest ]; then
  cargo llvm-cov nextest --no-report "${run_args[@]}"
else
  cargo llvm-cov --no-report "${run_args[@]}"
fi

target_dir="$(cargo metadata --format-version 1 --no-deps \
  | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
find "$target_dir/llvm-cov-target" \( -name 'liblucene_ffi*.so' -o -name 'liblucene_ffi*.dylib' \) -delete

cargo llvm-cov report "${select_args[@]}" "${report_args[@]}"

# A single coverage build can cross the budget after the entry preflight.
if [[ -n ${DOCKER_TARGET_VOLUME:-} && ${CARGO_TARGET_DIR:-} == /work/target-docker ]]; then
  scripts/preflight.sh after-coverage
fi
