# AGENTS.md

Orientation for AI agents on **lucene-rust**. A router + invariants list; it
does **not** repeat the detail in [`.agents/skills/`](.agents/skills/),
[`docs/`](docs/) or the documentation site ([`site/`](site/), published at
<https://zeroio.github.io/lucene-rust/>). On conflict, the skill/doc wins for
its topic — fix the drift.

## What this is

A Rust port of Apache Lucene, exposed over an FFI (C ABI, reached from the JVM through Panama FFM) boundary
so OpenSearch (JVM) can use it as a native search and indexing engine. It ships as the OpenSearch 3.9.0
plugin `accelerated-search` (`opensearch-plugin/`); user-facing names say *accelerated* (our path),
*standard* or *fallback* (OpenSearch's), and the k-NN engine name is `extended` — never "rust". Pinned Lucene
version: **10.6.1** (OpenSearch `main`'s `gradle/libs.versions.toml`; the writer
defaults to the 10.5 index format and writes 10.6's on request -- see
`docs/parity.md` and `docs/lucene-port-anchor.md`). Scripts that read Lucene's Java source take a checkout path
(`LUCENE_CHECKOUT` or an argument); the OpenSearch distribution the end-to-end proofs use is a tarball that
`scripts/lr` downloads.

The port of Lucene's modules is delivered and OpenSearch serves search and
indexing from it. What of Lucene is ported, file by file, is the parity ledger
([`docs/parity.md`](docs/parity.md)) and the class inventory (`docs/inventory/`).
Crates are listed by `ls crates/`; the Java plugin lives in
[`opensearch-plugin/`](opensearch-plugin/).

## Data that is not tracked

Dictionaries, ICU packs, the tessellator corpus and the ml-commons tokenizer
data are built by `scripts/fetch-data.py` from pinned upstream sources (jars on
Maven Central, ml-commons) into git-ignored paths; the crates' `build.rs` runs it
when a file is missing (Python 3 and a JDK from 17 to 24: Gradle 8.14.3 cannot run on JDK 25). Every Maven jar is downloaded by
the `deps/` Gradle project (`deps/gradlew`: the Maven Central mirror, then
Central, checked against `deps/gradle/verification-metadata.xml`); a new jar is
added to a group in `deps/build.gradle`, then
`./gradlew --write-verification-metadata sha256 resolveAll` records its checksum. The Dockerfile, the check scripts, the old-Lucene fixture jars and the sources jars all use it; the one exception is the plugin's `LibTorch.java`, a runtime download that tries the mirror then Central itself, with its SHA-256 in Java. Do not commit
compiled or downloadable files: `scripts/check-binary-size.py` fails a tracked
binary above 64 KiB that is not in its shrink-only baseline. Java-written
differential fixtures cannot be regenerated (random segment ids that tests
hardcode) and stay tracked.

## Invariants (don't break)

1. **Downward-only crate deps.** `util ← store ← codecs ← index ← search ←
   {facet, grouping, aggs, highlighter, queryparser, suggest, sparse, tensor, ...} ← engine ← ffi`,
   with `analysis` beside `store`, `spatial3d` and `spatial4j` (geometry; `spatial3d`
   under `index`, `spatial4j` over it) beside `util`, and the vector crates
   (`vector-quant`, `ivf`, `disk-hnsw`) under `index` and `search`. There is no
   `lucene-core` crate: it is `util` to `search`. `lucene-engine` is safe Rust that
   decides what a request means; `lucene-ffi` is the only crate with an `extern "C"`
   surface. Siblings never depend on each other. See the **architecture** skill.
2. **Port by on-disk format, not by class hierarchy.** The Java class graph is
   not the target; the byte-level wire format is. See **architecture** and
   **rust-performance**.
3. **Port → benchmark → optimise, one area at a time.** Port each area as
   close to Java as possible first (the correctness baseline), benchmark it
   against Lucene on the same bytes, then optimise until it is not slower —
   and only then start the next area. A port left slower than Java is a bug;
   a redesign made before the faithful port and its benchmark exist is too.
   Before every optimisation, including changes to existing fast paths, trace
   the same case through the pinned Java source and measure its strategy as
   the baseline. Fixes and fast paths follow Java unless measured better,
   bracket every new constant on 1 and 16 segments with deletes, and measure
   the other shapes the changed code reaches; the PR body says so
   (`scripts/pr-evidence.py`). See **port-workflow**, then **rust-performance** for stage 3.
4. **`unsafe` anywhere, for a measured reason.** `lucene-util`, `lucene-store` and
   `lucene-ffi` hold it by design. Any other crate that uses it states the
   measurement on an `// UNSAFE-REASON:` line in its `lib.rs`; a crate without
   `unsafe` is `#![forbid(unsafe_code)]`. See **ffi-safety**.
5. **A Rust panic must never cross the FFI boundary into the JVM.** Every
   exported `lucene-ffi` function wraps in `catch_unwind`. See **ffi-safety**.
6. **No decoder ships without a Java-fixture differential test.** Byte-level
   assumptions get it wrong more often than intuition predicts — verify
   against real Lucene output, not just plausibility. See
   **differential-testing**.
7. **The parity ledger updates in the same commit** as any format that gets
   ported, partially ported, or deliberately deferred: a row in the area
   file under `docs/parity/` (index: `docs/parity.md`), current facts only.
   See **parity-tracking**.
8. **Docs say only what readers do not already know** (`site/`, `docs/`): say standard Lucene/OpenSearch
   behaviour works as stock in one line, then list only what is unique. See `site/src/learn/writing.md`.
8. **Over 95% line coverage, per file, from day one.** Differential fixture tests
   prove format fidelity; unit tests (inspired by Lucene's own JUnit tests,
   not transliterated from them) prove the decoder's own boundary/error
   handling. See **test-coverage**.
9. **Run the gate for the change.** Use `scripts/docker-test.sh gate`.
   Skills, docs and workspace crates have focused checks. Shared changes
   run the full gate. See [gate selection](docs/development-speed.md#gate-selection).
10. **A gate nobody has seen fail is a gate nobody should trust.** When you add
   one, introduce the defect it targets, watch it fail, revert — and write down
   what it *cannot* catch. This sweep found three checks that could not fail
   and one that reported "pass" over a segment it had never opened. See
   [`docs/mechanical-gates.md`](docs/mechanical-gates.md).
11. **Outside consumers' API is stable.** opensearch-serverless builds on these
   crates. "No caller in this repository" is not dead code: an item listed in
   `crates/lucene-api-contract` is changed or removed only by deprecating it
   first, and removed only with Huy's approval. See
   [`docs/public-api.md`](docs/public-api.md).

## Commands

For [native-first validation](docs/development-speed.md#native-first-feedback),
preview `scripts/gate --plan`. Use `scripts/gate --no-full` to refuse a full run.
Faster feedback tiers leave merge checks intact.

**Run tests in the container, or without Docker.** On a Linux box with no container
runtime (a cloud VM, a CI runner) nothing here needs one: `scripts/lr test quick|e2e|full`
runs the gate and every OpenSearch proof natively, with nodes as plain processes
([`docs/testing-without-docker.md`](docs/testing-without-docker.md)). Where the WSL2 VM has to be
protected from a runaway build, `scripts/docker-test.sh` is the official local
way to run anything that builds or tests this workspace:

```
scripts/docker-test.sh gate --plan              # preview selected checks
scripts/docker-test.sh gate                     # run selected checks
scripts/docker-test.sh gate --full              # force the whole gate
scripts/docker-test.sh cargo test -p lucene-codecs
scripts/docker-test.sh scripts/verify-write-path.sh
scripts/docker-test.sh bash                     # a shell inside it
```

It caps memory (16 GiB, swap disabled), CPUs, pids and `/tmp`, and pins both
toolchains the gate is defined against (Rust 1.101.0, JDK 21) with the Lucene
10.5.0 jars baked in — so fixture generation and write-path verification are
reproducible and offline. The cap is not bureaucracy: an unbounded local build
has repeatedly exhausted this project's WSL2 VM and killed the running session,
which only a manual `wsl --shutdown` recovers. Inside the container the kernel
kills the build instead, and the host never notices.

Every container run starts with `scripts/preflight.sh host`: it refuses (exit 1, with what to
do) when the docker engine does not answer in 30 s, when the drive holding
Docker's disk has under 25 GB free or Docker's virtual disk exceeds 300 GB while that drive has under 150 GB free (over 300 GB on a roomier drive only warns: compacting means stopping every project's containers), and
it prunes Docker's *build cache* above 40 GB. `gate.sh` repeats the check inside
the container for the target dir. **If it fails, stop and report it; do not set
`PREFLIGHT=0` to push through, and never run two heavy jobs at once.** The
script enforces that last rule itself: a machine-wide lock
(`~/.lucene-rust-docker-test.lock`, shared by every checkout, worktree and
session) makes a second run print "waiting for the other job to finish" and
start when the first exits -- wait for it, do not set `DOCKER_LOCK=0`. A run
that is never invoked through the script (a bare `docker run`) bypasses the
lock, so do not. Docker Desktop's virtual disk
never shrinks, and a full drive once killed rustc and then the engine. See
[`docs/mechanical-gates.md`](docs/mechanical-gates.md#preflight).

`.githooks/pre-commit` (install via `scripts/setup-hooks.sh`) selects checks
from staged paths. Manual runs include the branch and local edits. The
[selector](scripts/change-gate.py) and [runner](scripts/change-gate.sh)
also drive focused PR checks. [The full gate](scripts/gate.sh) includes
all the following checks.

| Step | Command |
|------|---------|
| **The gate** | `scripts/docker-test.sh gate` |
| Format | `cargo fmt --all --check` |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` (includes the arithmetic gate — see [`docs/arithmetic-gate.md`](docs/arithmetic-gate.md)) |
| Lint for arm64 (catches target-dependent defects) | `cargo clippy --workspace --all-targets --target aarch64-unknown-linux-gnu -- -D warnings` |
| Port invariants clippy cannot express | `python3 scripts/check-port-invariants.py` (FixedBitSet bounds, sentinel call sites, codec-suffix literals, blocktree `try_*`, per-document doc-values — see [`docs/mechanical-gates.md`](docs/mechanical-gates.md)) |
| Parity ledger (every Rust path/item exists, every source file has a row, index links and row counts, row/file/total budgets) | `python3 scripts/check-parity.py` |
| Port inventory (every class of each Lucene module's jar has a status in `docs/inventory/`; `--summary` counts them; `--module <name>` picks a module) | `python3 scripts/check-port-inventory.py` (and `--module backward-codecs`) |
| Rustdoc link lints | `RUSTDOCFLAGS="-D warnings -A rustdoc::private_intra_doc_links" cargo doc --workspace --no-deps --document-private-items` |
| Type-check the out-of-workspace benchmarks | `cargo check --manifest-path benchmarks/rust-runner/Cargo.toml --all-targets` |
| Format of the out-of-workspace benchmarks (`fmt --all` stops at the workspace) | `cargo fmt --manifest-path benchmarks/rust-runner/Cargo.toml --check` |
| Tests + coverage gate | `scripts/coverage.sh --workspace -- --fail-under-lines 95` (`cargo llvm-cov`, minus lucene-ffi's never-run cdylib -- see [`docs/mechanical-gates.md`](docs/mechanical-gates.md#coverage-objects)) |
| Strict coverage check, every repository Rust file | `scripts/coverage-repository.sh` (accepts additional LCOV traces from the same checkout) |
| `lucene-search`'s tests in release (bit-for-bit float fixtures under the profile the plugin ships) | `cargo test --release -p lucene-search` |
| Regenerate Java fixtures | `scripts/gen-fixtures.sh --only <Gen…>` (a full run rewrites every index with fresh segment ids — see [`fixtures/README.md`](fixtures/README.md)) |
| Check fixtures are still Java-produced | `scripts/gen-fixtures.sh --check`, `scripts/gen-bwc-fixtures.sh --check` and `scripts/gen-test-framework-fixtures.sh --check` |
| Hunspell charset tables match their generator (read off the JDK) | `java crates/lucene-analysis/tools/GenHunspellCharsets.java \| diff - crates/lucene-analysis/src/hunspell/charsets.rs` |
| Nori's `UnicodeScript` table matches its generator (read off JDK 25, which the capped container lacks; CI `fixtures`) | `java crates/lucene-analysis/tools/DumpUnicodeScripts.java \| diff - crates/lucene-analysis/src/java_unicode_script.rs` |
| The JDK-25-only date-locale fixture matches its generator (JDK 25 `java` on PATH; CI `fixtures`) | `scripts/check-date-locales-jdk25.sh` |
| Opt-in: Lucene 10.5.0's 97 Hunspell test dictionaries through `GenHunspell` and `hunspell_fixtures.rs` (fetched, SHA-256-pinned, never committed) | `scripts/check-hunspell-lucene-dictionaries.sh [LUCENE_CHECKOUT]` |
| Every Snowball stemmer reproduces snowball-data's `output.txt` (pinned, never committed; CI `snowball`) | `scripts/check-snowball-vocabulary.sh` |
| The generated Snowball stemmers are exactly `gen_snowball.sh`'s output (CI `snowball`) | `scripts/check-snowball-generated.sh` |
| Verify the write path (Lucene reads Rust bytes) | `scripts/verify-write-path.sh` |
| Interop matrix (both engines write, append, merge, delete one index) | `scripts/verify-interop.sh` |
| Crash fuzzing (power loss, kill -9, concurrent power loss; fixed seeds) | `scripts/crash-fuzz.sh` |
| I/O-fault run (`IndexWriter` through `MockDirectoryWrapper` at 10% I/O errors, 300 seeds; Lucene `CheckIndex` on 50) | `scripts/test-framework-faults.sh` |
| Crash campaign (all crash models in parallel, varied conditions, optional `--load`) | `scripts/crash-storm.sh --duration SECS` |
| Differential op-stream fuzzing vs Java `IndexWriter` (1000 seeds) | `scripts/op-stream-fuzz.sh` |
| Random queries and random text vs Java Lucene (fixed seeds in CI; `--seeds`, `--minutes` for a hunt) | `scripts/query-fuzz.py`, `scripts/analysis-fuzz.py` |
| Concurrent writer soak (threads + merges, every commit checked exactly; RSS/fds reported) | `cargo run --release -p lucene-search --example concurrent_soak -- --dir DIR --duration SECS` |
| OpenSearch plugin, whole proof (real 3.9.0 node: native-vs-Lucene matrix, force-merge release, SIGKILL, OpenSearch's YAML suites vs a stock node) | `scripts/verify-opensearch.sh --yaml` (nodes are plain processes, no Docker; see `opensearch-plugin/README.md`) |
| Accelerated engine, one node: it against OpenSearch's engine op for op, restart/SIGKILL/panic/breaker, YAML suites with every index on the accelerated engine | `scripts/verify-opensearch.sh --engine --yaml` (see `docs/opensearch-engine.md`) |
| Accelerated engine, three nodes: document replication, recovery, failover, Rust<->Java relocation | `scripts/verify-opensearch-cluster.sh` |
| OpenSearch's own `InternalEngineTests` on the accelerated engine | `scripts/opensearch-engine-tests.sh` (skips are listed with reasons in `opensearch-plugin/tools/derive_engine_tests.py`) |
| The derived engine tests are exactly `derive_engine_tests.py`'s output (no hand edits) | `scripts/check-derived-engine-tests.sh` (downloads OpenSearch's sources, pinned by SHA-256; CI `opensearch engine`) |
| OpenSearch plugin, JVM-side self test only (native path vs Lucene `IndexSearcher`, the bridge's error paths) | `scripts/opensearch-dist.sh && gradle -p opensearch-plugin check` (needs a JDK 25 for Gradle's toolchain, which the capped container lacks: run it on the host) |
| FFI fuzzing (libFuzzer + ASan; nightly, outside the workspace) | `cd crates/lucene-ffi/fuzz && cargo +nightly fuzz run <target> corpus/<target> seeds/<target>` |

Prefix any of the individual commands with `scripts/docker-test.sh` to run it
capped. **CI does not use the container** — GitHub Actions runners are already
isolated VMs, so containing them again would only cost build time; CI runs the
same commands natively.

The gate runs in CI ([`.github/workflows/ci.yml`](.github/workflows/ci.yml)) in tiers, because the
project is public and has no build budget: a pull request runs what the change touches on x64 only,
with tests plain; a push to `main` adds the coverage gate and the release-profile tests; ARM and the
heavy post-merge jobs (write-path, fuzz, fixtures, OpenSearch matrices) run by hand from the Actions
tab (`workflow_dispatch`) and are run before a release. CI skips the jobs a change cannot affect (a
docs-only PR runs only documentation checks). Broader Rust jobs use `cargo nextest` with a
10-minute per-test limit. CI reports one required check, `ci-ok`; see
[`docs/ci.md`](docs/ci.md). The documentation site is published by
[`.github/workflows/docs.yml`](.github/workflows/docs.yml) on pushes to `main`. The arm64 lint is worth running locally before
touching `lucene-ffi`: `c_char` signedness differs by target, so a whole class of
defect is invisible on x86_64 alone (see the **ffi-safety** skill). It is a
check-only build, so it needs no cross C compiler and no linker. The toolchain is pinned in
[`rust-toolchain.toml`](rust-toolchain.toml) — bump it deliberately, never
implicitly.

Two caveats about the coverage gate. `--fail-under-lines` enforces the **workspace total**, not
invariant #8's per-file bar; CI reports the per-file view in its job summary without failing on it.
Run coverage through `scripts/coverage.sh`, never bare `cargo llvm-cov`: lucene-ffi's cdylib is handed
to `llvm-cov` as an object although no test loads it, and its zero-count copy of each `#[no_mangle]`
function hid the executed one. The per-file view also under-reports a file whose lines are split
between a crate's unit-test build and its integration-test build (`llvm-cov` takes each function's
best single copy, not their union). Both are in
[`docs/mechanical-gates.md`](docs/mechanical-gates.md#coverage-objects).

`cargo llvm-cov --summary-only` prints three `Cover` columns — Regions, Functions, then **Lines**. Only
the third is what `--fail-under-lines` and invariant #8 mean.

**Commits**: `commit-msg` allows only `feat|fix|docs|test|chore|refactor|
perf|build|ci` + optional `(scope)` + lowercase description, and refuses AI
attribution: no `Co-Authored-By` for an agent, no `Claude-Session` or session link, no
"Generated with" footer, in commits or PR bodies (the owner's rule). Work on a branch and open a pull request against `main`. See the
**git-workflow** skill.

**Keep cargo output small.** Pass `-q` to `cargo test`, `cargo build`,
`cargo check` and `cargo clippy` when you only need the result: failures and
warnings still print in full, but the per-test lines go. On `lucene-util` a
passing `cargo test -q` prints 772 bytes against 29 KB without it. Search the
saved output of a long run rather than reading all of it.

## Finding code (cheapest first)

Each tool gives the answer to a different kind of lookup for the fewest
tokens (measured on this workspace):

- **Java class → Rust file::symbol:** `docs/inventory/*.tsv`, one line.
- **A unique name (type, Java class name, error variant):** ripgrep, through
  the Grep tool or `rg -n -w Name crates`.
- **Callers of a method with a common name (`add`, `get`, `next`, `read`,
  `seek`) or a type question:** [lsp-cli](https://github.com/huyz0/lsp-cli)
  over rust-analyzer. `lsp reference <file> --scope Type.method -p .
  --output markdown` gave 19 exact hits for about 350 tokens, where
  `rg '\.add\('` gave about 40k tokens. `lsp doc` returns the signature
  without a Read, and `lsp outline <file> -p . --output markdown` costs
  about 1.4k tokens for a 10k-line file.
  - Always pass `-p <repo root>`: until huyz0/lsp-cli#1 ships, each crate
    otherwise gets its own rust-analyzer, at about 4 GB each.
  - The first query takes 20 to 40 s while rust-analyzer loads; later ones
    take under 3 s.
  - It needs `rustup component add rust-analyzer`.

## Where to look (task → skill)

Skills are the process source of truth; `docs/` has the deep-dives.

| Task | Skill |
|------|-------|
| Starting or resuming multi-step work, choosing tests, or preparing a gate run | [`development-speed`](.agents/skills/development-speed/SKILL.md) |
| Repeating commands, batching source reads, monitoring jobs or reducing token use | [`agent-efficiency`](.agents/skills/agent-efficiency/SKILL.md) |
| Crates / module boundaries / where code belongs | `architecture` |
| Starting to port any Java class/format/algorithm, or deciding an area is done | `port-workflow` |
| New decoder for a Lucene file format | `differential-testing` |
| Optimising a ported module (stage 3, after its benchmark) | `rust-performance` |
| Anything in `lucene-ffi`, any `unsafe` block | `ffi-safety` |
| The OpenSearch plugin (`opensearch-plugin/`), its native (FFM) surface | `ffi-safety` + [`opensearch-plugin/README.md`](opensearch-plugin/README.md) |
| Finished a format, need to record it (which `docs/parity/` file, row format) | `parity-tracking` + [`docs/parity.md`](docs/parity.md) |
| Committing / finishing a unit of work | `git-workflow`, `code-review` |
| Writing tests for a new/changed module | `test-coverage` |
| Arithmetic on a length/count read off disk | `code-review` + [`docs/arithmetic-gate.md`](docs/arithmetic-gate.md) |
| Indexing a `FixedBitSet`, returning a `-1` sentinel | [`docs/mechanical-gates.md`](docs/mechanical-gates.md) |
| Editing skills | `manage-skills` |
| Finishing a unit of work, after a correction, or when the same fix lands twice | [`reflect`](.agents/skills/reflect/SKILL.md) |

## Workflow

- **Read the matching skill before acting** — it encodes the rule and names
  the gate that enforces it.
- **Port → benchmark → optimise, per area** (the **port-workflow** skill):
  closest-to-Java port that passes its differential tests, then a
  `scripts/bench-micro.sh` pair against Lucene 10.5.0, then optimisation to a
  ratio ≥ 1.0 (or a written-up reason) — before the next area starts.
- **Fixture-first for new decoders**: write the `Gen*.java` generator, run it,
  write the Rust parser against real bytes, write the differential test —
  don't hand-roll expected bytes from reading the Java source alone.
- **Before declaring work done**, after the gate is green, run the Tier 2
  semantic review: spawn the `quality-reviewer` subagent or run
  `/quality-review`.
- **Then reflect** (the **reflect** skill): a correction or fix seen twice
  becomes a script check with a row in `scripts/rules.tsv`, not more prose.
- **Commits run fast checks.** `.claude/settings.json` runs
  `scripts/commit-check.py` before every agent `git commit` (about 2 s). Fix what
  it reports; `--no-verify` skips it and needs a reason in the PR.
- **Update the parity ledger, the docs (`docs/`, `site/`) and the skills in the same change** —
  drift is a bug. A new setting must be named in the docs (`scripts/check-settings-docs.py`).
