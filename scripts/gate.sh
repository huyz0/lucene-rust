#!/usr/bin/env bash
# Full verification for shared changes and explicit full runs.
#
# AGENTS.md's "Commands" table, `.githooks/pre-commit` and
# `scripts/docker-test.sh gate` all defer to this script, so the definition
# cannot drift between them. CI runs the same steps natively
# (.github/workflows/ci.yml) because its runners are already isolated.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

echo "gate: preflight (room under the target dir; runaway incremental dirs trimmed)"
scripts/preflight.sh container

python3 scripts/change-gate.py --skills
python3 scripts/test-change-gate.py
python3 scripts/test-smart-gate.py
python3 scripts/test-storage-checks.py
python3 scripts/test-digest.py

echo "gate: cargo fmt --check"
cargo fmt --all --check

echo "gate: cargo clippy -D warnings (includes the arithmetic gate)"
cargo clippy --workspace --all-targets -- -D warnings

# lucene-test-framework enables lucene-store's `test-util` seams, so every
# `--workspace` build compiles them in; the shipped build does not. Lint the
# feature-off library the way `-p lucene-ffi` builds it, so a defect only that
# configuration sees (a seam's import left ungated) cannot ship.
echo "gate: cargo clippy for lucene-store without test-util (the shipped seams)"
cargo clippy -p lucene-store --lib -- -D warnings

echo "gate: cargo clippy for aarch64 (c_char signedness differs by target)"
cargo clippy --workspace --all-targets --target aarch64-unknown-linux-gnu -- -D warnings

# `benchmarks/rust-runner` is deliberately outside the workspace (it depends on
# `test-support` features the shipped crates must not carry), so
# `clippy --workspace` above never compiles it. Twice now it has been left
# broken for several batches by an API reshape in a crate it consumes, while a
# stale binary under `target-docker/release/` kept producing plausible numbers
# from pre-change code -- which is worse than a red build, because a benchmark
# nobody can compile is at least obviously untrustworthy. `check`, not `build`:
# this is about the crate still type-checking against the current APIs, and a
# release build with fat LTO would cost minutes.
echo "gate: cargo check (benchmarks/rust-runner, outside the workspace)"
cargo check --manifest-path benchmarks/rust-runner/Cargo.toml --all-targets

# `cargo fmt --all` stops at the workspace too: twice a batch has left the
# runner unformatted and a later one had to reformat it by hand.
echo "gate: cargo fmt --check (benchmarks/rust-runner)"
cargo fmt --manifest-path benchmarks/rust-runner/Cargo.toml --check

echo "gate: check-arith-allows (every #[allow] carries an // ARITH: proof)"
python3 scripts/check-arith-allows.py

echo "gate: check-port-invariants (the defect shapes clippy cannot see)"
python3 scripts/check-port-invariants.py

echo "gate: benchmark report rejects malformed or incomplete paired results"
python3 scripts/test-bench-micro-report.py
python3 scripts/test-bench-gate.py
python3 benchmarks/ivf/test_faiss_bench.py
python3 scripts/test-quality-checks.py
python3 opensearch-plugin/e2e/test_compatibility.py
python3 scripts/test-check-ml-plugin.py
python3 opensearch-plugin/e2e/test_ml_rolling.py

echo "gate: fixture selection compiles source dependencies and preserves full checks"
python3 scripts/test-test-framework-fixture-selection.py

echo "gate: check-parity (the parity ledger: paths, items, index links, budgets)"
python3 scripts/check-parity.py

echo "gate: check-wire-constants (plugin wire numbers equal lucene-ffi's)"
python3 scripts/check-wire-constants.py

echo "gate: check-dev-notes (code comments carry no milestone, batch or task references)"
python3 scripts/check-dev-notes.py

echo "gate: check-rules (every standing rule and skill claim is enforced or marked judgment)"
python3 scripts/check-rules.py
python3 scripts/test-check-rules.py

echo "gate: api-contract guard (outside consumers' paths leave only through an approved exemption)"
python3 scripts/api-contract.py guard

echo "gate: check-user-names (user-facing names never say rust)"
python3 scripts/check-user-names.py

echo "gate: commit-check (the fast checks the commit hook runs, and which commands it intercepts)"
python3 scripts/test-commit-check.py

echo "gate: check-file-size (no source file over 3000 production lines grows)"
python3 scripts/check-file-size.py
echo "gate: check-test-targets (every tests/*.rs is in a test binary)"
python3 scripts/check-test-targets.py

echo "gate: check-java-size (no plugin Java file or method over its limit grows)"
python3 scripts/check-java-size.py

echo "gate: check-java-refs (comments cite Java that exists in the *pinned* tree)"
python3 scripts/check-java-refs.py
echo "gate: check-settings-docs (every setting of ours is documented)"
python3 scripts/check-settings-docs.py
echo "gate: check-fallbacks (no new Lucene fallback reason)"
python3 scripts/check-fallbacks.py

echo "gate: check-licences (every shipped dependency is under an allowed licence)"
# `cargo metadata --offline` needs every crate in the lock file, including
# target-specific ones no build here downloads (wasm-bindgen, windows-sys):
# on a fresh cargo registry volume, fetch them once instead of failing.
cargo metadata --format-version 1 --offline >/dev/null 2>&1 || cargo fetch --locked
python3 scripts/check-licences.py

echo "gate: check-vendored-licences (every embedded third-party file's licence ships in LICENSE)"
python3 scripts/check-vendored-licences.py

echo "gate: check-port-inventory (every lucene-core, lucene-backward-codecs, lucene-spatial3d, lucene-spatial-extras, lucene-join, lucene-grouping, lucene-queries, lucene-queryparser, lucene-analysis-common and other Lucene module class has a status; every 'ported' location exists)"
python3 scripts/check-port-inventory.py --require-jar
python3 scripts/check-port-inventory.py --module backward-codecs --require-jar
python3 scripts/check-port-inventory.py --module spatial3d --require-jar
python3 scripts/check-port-inventory.py --module spatial-extras --require-jar
python3 scripts/check-port-inventory.py --module join --require-jar
python3 scripts/check-port-inventory.py --module grouping --require-jar
python3 scripts/check-port-inventory.py --module queries --require-jar
python3 scripts/check-port-inventory.py --module queryparser --require-jar
for m in highlighter suggest facet monitor memory expressions classification misc replicator sandbox codecs demo luke benchmark test-framework; do
  python3 scripts/check-port-inventory.py --module "$m" --require-jar
done
python3 scripts/check-port-inventory.py --module analysis-common --require-jar
for m in icu kuromoji nori smartcn stempel morfologik phonetic opennlp; do
  python3 scripts/check-port-inventory.py --module "analysis-$m" --require-jar
done

# rustdoc's link lints are warn-by-default and are reported by none of `fmt`,
# `clippy`, `test` or `llvm-cov`, so a broken doc link ships through a fully
# green gate. `--document-private-items` is deliberate:
# the port's wire-format knowledge lives in the doc comments of private
# decoders, and a link that only breaks there is still a broken link.
# `private_intra_doc_links` is allowed (166 sites): a public module doc here
# routinely points at the private helper that implements the thing it is
# describing, and that is the documentation working, not failing. See
# `docs/mechanical-gates.md#rustdoc`.
echo "gate: cargo doc (rustdoc link lints)"
RUSTDOCFLAGS="-D warnings -A rustdoc::private_intra_doc_links" \
  cargo doc --workspace --no-deps --document-private-items

# Through scripts/coverage.sh, not `cargo llvm-cov` directly: it drops
# lucene-ffi's never-loaded cdylib from the report, whose phantom copy of every
# `#[no_mangle]` entry point otherwise hides the executed one. See
# docs/mechanical-gates.md#coverage-objects.
echo "gate: cargo llvm-cov (tests + >=95% line coverage)"
scripts/coverage.sh --workspace -- --fail-under-lines 95

# The plugin ships the release build, and the optimiser may change what debug
# arithmetic promised -- a NaN's bits, for one. lucene-search's fixtures compare
# doubles bit for bit, so they run in release too. See
# `docs/mechanical-gates.md#release-profile`.
echo "gate: lucene-search tests in release"
cargo test --release -p lucene-search

# The shipped library reads the language modules' dictionaries from data
# packs; the workspace build above compiles them in. See
# docs/mechanical-gates.md#data-packs.
echo "gate: language modules over data packs (no embedded dictionaries)"
scripts/make-data-packs.sh target/data-packs >/dev/null
ACCELERATED_PACKS="$PWD/target/data-packs" cargo test --no-default-features \
  -p lucene-analysis-kuromoji -p lucene-analysis-nori -p lucene-analysis-smartcn \
  -p lucene-analysis-morfologik -p lucene-analysis-stempel

echo "gate: ok"
