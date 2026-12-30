# CI: how the run is shaped, and why

A pull request that changes only skills, documentation or workspace crates
runs the [selected checks](development-speed.md#gate-selection) in `focused`.
The workflow compares the PR merge tree with its first parent. Other PRs
and pushes use the job filters below. Relevant pushes to `main` retain
workspace coverage and release tests.

The cost estimates below come from the runs of 2026-10-28/29 (PR #51's run: 66 minutes end to end, ~216 runner
minutes, 10 jobs).

Heavy plugin runs split the [ML Commons and mixed-node checks](plugin-parity.md)
between two VMs. ML Commons compatibility runs in parallel with k-NN, which
keeps the Security and mixed-node scenarios. Both jobs must pass when selected.
`scripts/lr test full` runs the same checks locally. Each selected ML
and Neural Search section must compare at least one result. The mixed
test uses one worker per model to exercise both transport directions.
The separate ML recovery job interrupts workers and coordinators on
disposable stock, accelerated and mixed clusters. It checks overlapping
deployment requests, retries and predictions on the surviving nodes.

## The one required check: `ci-ok`

Jobs are skipped when a change cannot affect them, so no single job is
guaranteed to run. `ci-ok` runs last, always, and fails if any job failed or was
cancelled; skipped counts as passing. It is the check to require in branch
protection, and the only one: requiring an individual job would block every
change that legitimately skips it.

## What runs for which change

For broader runs, `changes` uses dorny/paths-filter to set job flags. `workflow_dispatch`
turns them all on.

| flag | turned on by | jobs |
|---|---|---|
| (baseline) | every broader run | `checks` |
| `rust` | `.github/actions/rust-static/`, `crates/`, `fixtures/`, `scripts/`, `benchmarks/rust-runner/`, the root manifest and lockfile, toolchain, `.cargo/`, `.config/nextest.toml`, `ci.yml` | `Rust static analysis (x64)` (PRs), `gate (x64)`, `gate (arm64)`, `lucene-search in release`, `write-path`, `write-path-release`, `fuzz` |
| `plugin` | the `rust` paths except the benchmarks and static analysis action, plus `opensearch-plugin/`, `docker/` (the optional capped test container) | `opensearch plugin`, `opensearch engine`, `opensearch YAML and highlights`, `opensearch 2.x upgrade` |
| `fixtures` | `fixtures/`, `scripts/`, `crates/lucene-analysis/`, `crates/lucene-test-framework/`, `ci.yml` | `fixtures are Java-produced` |
| `snowball` | `crates/lucene-util/`, `crates/lucene-analysis/`, `scripts/`, the root files | `snowball vocabularies` |

On a push to main, a change to `docs/`, a `*.md` file or the licence files runs `checks` only:
the parity ledger and its size budget, the port inventory, the licence table,
the arithmetic and port-invariant gates. A change only under
`opensearch-plugin/` runs `checks` and the selected OpenSearch jobs.

The filters err towards running: `scripts/` turns on everything that calls a
script, and any crate turns on the plugin jobs, because lucene-ffi links them
all. A path missing from a filter is a job that silently stops running for
that change, which is worse than a wasted run. Add new top-level directories
to the filters when they are created.

## Which run does what

GitHub's pool of hosted runners is shared by every open pull request and
`main`, and the wait for a free runner (50 to 80 minutes with several pull
requests open on 2026-11-13/14) was longer than any job. A full run is ~221
runner minutes, 60 of them arm64. So the runs are tiered:

| run | what runs |
|---|---|
| pull request push | the [light set](#tiers) the change touches, **x64 only**, tests plain (no coverage) |
| pull request labelled `full-ci`, and a merge-queue batch | every job the change touches (the queue: every job), x64 only, tests plain |
| push to `main` | `checks`, `gate (x64)` **with the coverage gate**, `lucene-search in release (x64)`, `fips`, FFI and Java cache warming for plugin changes and fuzz dependency warming for Rust changes |
| `workflow_dispatch` (manual) | every job, x64 and arm64, regardless of what changed |

What only a manual run covers: the arm64 jobs (gate, release tests,
plugin), and, after a merge, the write-path tests, fuzz runs, fixtures, snowball and
OpenSearch jobs, which a pull request has already run on its own head. Nothing
schedules it: run `ci` by hand from the Actions tab to check `main`, or a
pull request, on arm64 before a change that touches SIMD, atomics
or unsafe code; a manual run gets its own concurrency group.

## Tiers

A full pull request run is 22-23 jobs and about 221 runner-minutes, and it fills the
20-job pool of a free public repository by itself. On 2026-12-28, 42% of the
day's 9,227 runner-minutes went on runs cancelled by the next push or on
re-runs after merging main into a branch. So a pull request push runs only the
light set, and the full set runs once per merge candidate.

| set | when | jobs |
|---|---|---|
| light | every pull request push | `changes`, `checks`, Rust static analysis, `gate (x64)` or `focused`, lucene-search in release, the ffi library, `opensearch plugin` and `opensearch engine`, `js scripts`; about 66 runner-minutes |
| full | the merge queue, a manual run, a pull request with the `full-ci` label | the light set plus FIPS, fuzzing, fixtures, snowball, write-path, the OpenSearch YAML, FIPS, upgrade, k-NN and ML jobs |

The `ci-ok` summary names the set that ran. A `pull_request` run already
tests the merge with main, so merge main into a branch only when GitHub reports
a conflict. Without the queue, add `full-ci` when the work is done and the light
set is green (it takes effect on the next push: label events start no run, since
Mergify's queue labels would cancel the run in flight), and merge after the full run passes on that head.

### Merge queue

Mergify runs the queue (`.mergify.yml`). Add the `queue` label to a pull
request to queue it; it enters once its light run passed (a comment whose first
line is `@mergifyio queue` does the same, and `@mergifyio dequeue` takes it
out). Mergify tests up to 5 queued pull requests together:
it pushes main plus the batch to `mergify/merge-queue/*` and opens a draft
pull request for it, and that run is the full set. `queue-ok`, which only a
batch run has, is what lets the batch merge; the pull requests are then
squashed onto main one by one. Two batches run at once, the second on top of
the first.

| | per pull request |
|---|---|
| light run on the pull request | about 60 runner-minutes a push |
| full run on the batch | about 220 / batch size (45-55 in batches of 4-5) |
| main push run | about 70 / batch size |

A failing batch is split until the pull request that broke it leaves the queue
and the rest merge: a batch of 4 or 5 costs one or two more rounds, each about
one full run. Batches tested on top of it are rebuilt.

The instruction-count checks (`osb-counts.py`, `perf-counts.py`) take
`--fewer-ok` on a batch: each pull request refreshed the baseline for its own
change, so a combination can count fewer instructions than any committed
baseline. A count that rose still fails.

When the queue replaces a batch it deletes the batch's branch, but GitHub keeps
its run going (each batch has its own ref, so `concurrency` never replaces it);
the first step of every job checks the branch and cancels the run when it is
gone. GitHub's own merge queue (`merge_group`) is still handled the same way, so
switching back needs only the ruleset. It cannot batch: every entry gets its
own full run whatever its merge limit, about 5 pull requests an hour on the
20-job pool.

## Main runs are not cancelled

Pull request runs are cancelled by a newer push to the same branch, and so are
manual runs by nothing. A push to `main` is not cancelled by the next merge:
with merges every 6 to 15 minutes and a 40 minute gate, nearly every `main` run
was cancelled and the coverage bar never reported. GitHub keeps one running and
one pending run per group, so at most one older merge is skipped between them.

## Rust checks on x64

On broad Rust PRs, `Rust static analysis (x64)` runs formatting, both Clippy
configurations, the benchmark check and rustdoc on a separate VM while
`gate (x64)` runs workspace tests, doctests and language data-pack tests.
Both must pass. The static job only restores dependencies and fixture jars.

`query mix instruction counts` runs on every PR, focused or broad, that touches
`lucene-util`, `lucene-store`, `lucene-codecs`, `lucene-index`, `lucene-search`, the
query runner, the corpus generator or the count baselines. It counts each query's
instructions under Cachegrind and fails on a 3% move. It takes about 4 minutes on a
cached runner and corpus; see [instruction counts](benchmarks/perf-gate.md#instruction-counts).
Main and manual runs invoke the same [static checks](../.github/actions/rust-static/action.yml)
in `gate (x64)` before coverage. Focused PRs keep their existing selection.

## Coverage runs on main, not on pull requests

Instrumentation took ~15 of `gate (x64)`'s 39 minutes (the llvm-cov build and
the 4.5 minute report merging 513 test binaries) and made the heaviest tests
5 to 9 times slower. A pull request now runs every test plain, plus the
doctests and the data-pack tests; the `--fail-under-lines 95` coverage gate,
and the per-file report, run on every push to `main` and in a manual run. A
change that drops the workspace below 95% lines is therefore caught after the
merge, not before it, and the fix is a follow-up to main.

## One build of liblucene_ffi for the OpenSearch jobs

The OpenSearch plugin, engine, 2.x upgrade and k-NN jobs each ran Gradle's
`cargoBuild`, compiling the same x64 release `liblucene_ffi.so` (3.4 to 5.3
minutes apiece on 2026-11-14). The `ffi-lib` job builds it once and uploads it;
all eight x64 consumers download it into `target/release/` and set
`ORG_GRADLE_PROJECT_nativeLib` to it, which makes `cargoBuild` skip itself
(`opensearch-plugin/build.gradle`). The FIPS variant is a different build
(`-Pfips`) and the manual arm64 plugin job builds its own, so both are
unchanged. The library is the same bytes either way; the cost is one extra
job in the chain (all eight wait for it).

The x64 FFI build uses its own `ffi-release` dependency cache because the
search and aggregation release tests build a smaller set of dependencies.
On a plugin-related push to `main`, `ffi-lib` checks for an exact key without
downloading it. A miss builds the release library with mimalloc to populate
the cache. Pushes publish no library. Selected PR and manual runs always
build the library from their checkout and upload it for that run alone.
Only `main` saves dependencies. Workspace crates stay out of the cache.

## OpenSearch node isolation

On x64, each engine mode runs its lifecycle tests and Gradle `check` in one job.
A separate VM runs `scripts/verify-opensearch.sh --yaml-only` with the same
engine setting and native library. It packages the plugin and starts a fresh
plugin node and stock node for the REST comparisons, YAML suites, direct search
and highlight matrix. The two modes run independently and both must pass.
Local `--yaml` and manual arm64 runs still perform both stages in sequence.

## Write-path verification

When a change selects the Java write-path checks, `ci-ok` requires both jobs.
`write-path` runs the debug examples, Java verifiers and interop matrix.
`write-path-release` runs crash and operation-stream fuzzing and the four
test-framework suites on a separate VM. It restores the release dependency
cache and the pinned fixture jars. Each crash campaign keeps its complete
seed range in one process so the crash-window assertions still run.

## Jobs, and what changed

| job | before | now |
|---|---|---|
| gate (x64) | fmt, clippy, every Python gate, rustdoc, tests under llvm-cov through `cargo test`, then a release build and test of lucene-search: 47 min | PRs run static checks alongside plain nextest. Main and manual runs keep static checks with coverage. Python and release tests have their own jobs. |
| gate (arm64) | the same as x64, coverage included: 55 min | clippy, the tests through nextest *without* instrumentation, the doctests. The coverage figure is x64's; arm64 still runs every test |
| lucene-search in release | a step at the end of each gate (~10 min, ~9 of them building) | its own job per arch, beside the gates |
| checks | (inside the gates, twice) | every tree-reading gate, once, on every change; `check-port-invariants.py` went from ~85 s to ~20 s (one rule redid its per-file preprocessing once per declared sentinel) |
| write-path | 40 min with serial seed loops | Debug and release jobs run in parallel. The release job runs six crash campaigns concurrently and splits framework seeds with `scripts/lib-seed-shards.sh`. |
| fixtures | 17 min, 15 of them generating every fixture twice, one run after the other | the two generations run at once |
| fuzz | 18 min: `cargo install cargo-fuzz` from source, a cold ASan build of every target, then the six 60 s runs in turn | a prebuilt cargo-fuzz, a dated nightly with a dedicated ASan dependency cache, all nine 60 s runs three at a time |

## Timeouts

GitHub's default job timeout is six hours, and a hung test held the gate for
over three before anyone noticed. Now:

- every job has `timeout-minutes`, about twice its normal run;
- every test runs under nextest's `slow-timeout` (`.config/nextest.toml`): it
  is reported as slow at 60 s and killed, failing, at 10 minutes. The slowest
  test in the tree takes ~70 s in a debug build on a 4-core machine.

## Caching

The old `actions/cache` entry was keyed on the `Cargo.toml` hashes alone. An
exact hit is never re-saved, so the entry froze at whatever the first job to
finish after a manifest change had built (182 MB, mostly the registry) and
every job then rebuilt nearly everything; four job kinds also shared one key
while building different profiles. `Swatinem/rust-cache` replaces it, one key
per kind of build (`gate`, `release`, `ffi-release`, `write-path`), saved
only from `main` so pull requests read one shared entry instead of each filling
the repository's 10 GB cache quota with their own. It caches dependencies, not
the workspace's own crates: a fresh checkout's mtimes make cargo rebuild those
regardless.

The separate fuzz workspace resolves its ignored lockfile before cache lookup.
Its `actions/cache` key includes the dated nightly, target triple, cargo-fuzz
binary, resolved lockfile, fuzz manifest and Cargo configuration. On a Rust
push to `main`, an exact hit skips the cache download and build. A miss builds
the targets and strips all local path packages before saving only the fuzz
workspace's `target` directory. Only `main` writes the cache.

Selected PRs and manual runs always build all nine targets and run them
with AddressSanitizer for 60 seconds each, three at a time. Seeds come from
the checkout. Corpora, logs and crash artifacts stay outside the cache.

In CI, sccache reuses eligible Rust library compilations across fresh
checkouts. Only main writes compiler outputs. Check the sccache post-job
statistics for hits and misses. Test executables and final linking still
run locally on the runner. Fuzz builds keep their separate nightly cache.

The OpenSearch plugin enables Gradle's build cache. Look for `FROM-CACHE`
on compilation tasks. On main, `plugin-java-cache` runs
`compileJava` on a cache miss without building Rust. The plugin jobs restore
that cache across PRs. Gradle checks the sources, compiler and classpath
before reuse. Rust changes alone leave Java compilation inputs unchanged.
The plugin ZIP still takes the current native library as an input.
Native-backed unit tests always run, as do the engine and YAML tests.

## The test runner: nextest

`cargo test` runs the workspace's test binaries one after another, each using
all cores only while it has tests left, so a binary with one slow test leaves
three cores idle. `cargo nextest` schedules every test of every binary across
all cores (the whole debug suite: 9,814 tests, 1,770 s of test time, 449 s of
wall time on 4 cores) and gives each test the timeout above.
`scripts/coverage.sh` takes `COVERAGE_RUNNER=nextest` to use it under
llvm-cov; the coverage figure does not change, since doctests count under
neither runner. Locally, `cargo nextest run --workspace` is the fast way to
run the suite, and `scripts/ci-slowest-tests.py target/nextest/ci/junit.xml`
(after `--profile ci`) lists the slowest tests, as every CI test job's summary
does.

Each test runs in its own process under nextest, so a fixture shared through
a `static` is built again by every test: one-time fixtures only pay off under
plain `cargo test`.

## Test temp directories

The Rust test jobs set `TMPDIR=/dev/shm`, so `TempDir` and every other
`std::env::temp_dir()` user writes to tmpfs, where `fsync` costs nothing. Our
tests commit and flush on real directories (one hot-tier stream issues 9,142
`fsync` calls); Lucene's test framework skips most of its syncs instead
(`MockDirectoryWrapper`). On a 4-core box the summed test time fell from
1,436 s to 1,292-1,326 s, and the engine writer's NRT refresh test from 9.8 s
to 2.0 s. The temp files peak at about 25 MB, so the runner's RAM is not at
risk. Locally, `TMPDIR=/dev/shm cargo nextest run --workspace` does the same.
Crash and power-loss tests simulate the lost writes in `CrashingDirectory`, so
they do not depend on the operating system's `fsync`.

## Debug info and linker

CI builds tests with no debug info (`CARGO_PROFILE_*_DEBUG=0`); the
workspace's own default is line tables. Cold `cargo test --workspace --tests
--no-run` on a 4-core box, one test binary per crate:

| Setting | Wall | CPU | Target dir |
| --- | --- | --- | --- |
| Full debug info (the old local default) | did not finish: disk full at 58 GB | | |
| Line tables | 9m03-10m30 | 34-39 min | 17 GB |
| Line tables, split debuginfo (`unpacked`) | 9m16 | 34 min | 12 GB |
| Line tables, mold | 9m40 | 34 min | 18 GB |
| No debug info | 8m10 | 30 min | 5.9 GB |
| No debug info, mold | 8m20 | 30 min | 6.7 GB |

mold gains nothing over the default linker (rust-lld on x86_64 Linux), so it
is not used. A failing assertion still prints its file and line without debug
info (`#[track_caller]` locations); only backtrace frames lose theirs. The
shared compiler cache is sccache: in CI since #1010, and for local and Docker
builds through `scripts/enable-sccache.sh` and `scripts/docker-test.sh`.

## Stress tests

The heaviest seeded loops size themselves with
`lucene_util::test_support::stress(smoke, full)`: `TESTS_STRESS=full` (set
on a push to `main` and in a manual run) gives the full size, anything else
gives the slice. Every test still runs on a pull request.

| Test | Pull request | Full |
| --- | --- | --- |
| `lucene-mvcc` model: random histories, node takeover, built-from-rows | 10 seeds | 40 seeds |
| `block_join_merge_stress`, 24 seeds | 200 operations | 700 |
| `hot_tier_updates::hot_row_stream`, 11 seeds | 200 operations | 600 |
| `check_index` `.pos` byte-flip sweep | every 4th byte | every byte |

Together they take 38 s of test time instead of 160 s on a 4-core box. The
longest of them, the node takeover model, drops from 44 s to 12 s. Run
`TESTS_STRESS=full cargo nextest run --workspace` to get what `main` runs.

## Not done, and why

- **Committing `Cargo.lock`.** It is gitignored, so every job resolves the
  newest compatible dependency versions itself ("Locking 112 packages"). A
  committed lock file would make runs reproducible and give the cache a
  precise key; it is a project decision, not a CI one.
- **Skipping CI on `main` after a green pull request.** The merge commit was
  already tested, but `main` can move between a PR's run and its merge, so
  `main` still runs; `cancel-in-progress` already stops a superseded run.

## The documentation site

`.github/workflows/docs.yml` builds `site/` (Docusaurus, `site/build.sh`) and publishes it to GitHub Pages.
It runs on pushes to `main` that change `site/`, `docs/*.md` or `docs/benchmarks/*.md`, and on demand.
Documentation pull requests run `checks`. Use Node.js 24 and run `site/build.sh` locally to
verify the production site before merging.

If a check fails, [look up the rule it enforces](mechanical-gates.md) or [repeat the test locally](testing-without-docker.md).
