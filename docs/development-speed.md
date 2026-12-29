# Shorten the development cycle

## Plan around one result

Write a short checklist in the session. For each requested behaviour, name
the test that proves it and mark it pending, passed or blocked. On resume,
check the latest diff and test results before repeating work.

Group fixes that share a regression test, setup or rollback boundary and
can be reviewed together. For example, test a cross-node request, its
response and its permission denial in the same cluster run. Keep unrelated
findings separate. A newly found failure that breaks an acceptance check
stays in scope. For ports, finish the benchmark and optimisation for one
area before starting another.

## Native-first feedback

From a Linux checkout, use `scripts/gate --plan` to see the backend, missing
native tools and exact commands. The default follows the repository selector.
Explicit feedback modes supplement the required gate. Hooks and CI retain their
existing selection rules. A fast or affected result never certifies a merge.

| Command | Scope |
| --- | --- |
| `scripts/gate --fast -p lucene-search` | Library tests for one package. Repeat `-p` to batch packages. |
| `scripts/gate --fast` | Changed crates’ library tests, plus integration tests when test files change |
| `scripts/gate --affected` | Clippy and tests for changed crates plus transitive workspace consumers |
| `scripts/gate --perf --index benchmarks/.corpus/merged --baseline benchmarks/baseline/local/merged.tsv` | Existing paired Java/Rust benchmark, recall and regression checks |
| `scripts/gate --full` | Complete repository gate including workspace coverage, ARM lint and release tests |
| `scripts/gate --report` | Latest local record, commands, logs and elapsed times |
| `scripts/gate --resume` | Reattach to the latest recorded job, verifying its tree on completion |

For automatic feedback, the scope includes the branch delta from the
merge base with origin/main plus staged, unstaged and non-ignored new files.
Only Rust files in a known crate's src or tests directories qualify.
Unknown changes, shared inputs or missing graph information escalate to full.
Use `--plan` first on mixed changes. Explicit `--fast -p` is independent
of this inference. Cargo metadata includes optional, dev and build edges.
External consumers, generated code and Java behavior need their own checks.
Inspect the actual test counts and keep required differential and performance
reviews. The selector has no method-level coverage oracle.

### Native prerequisites

Run `sdk env install` from the root with SDKMAN to install the versions in
[.sdkmanrc](../.sdkmanrc). The runner also locates those versions when a shell
has not initialized SDKMAN. Install the [Rust toolchain](../rust-toolchain.toml),
a C compiler, and for full validation, the ARM64 Rust target, ARM64 cross
compiler and headers on x86, and cargo-llvm-cov. Set `LUCENE_JAVA_SRC` to the
pinned checkout, or put it in `target/lucene-10.6.1` for Java citation checks.

Choose `--native` to require a ready native toolchain or `--docker` for isolation.
Automatic fallback occurs before execution. Test failures, unavailable data and
build errors stay visible. Native jobs use the Docker runner's lock and
disk checks. Choose Docker for constrained hosts that need memory and PID caps.
Do not disable the shared lock to run benchmarks alongside builds.

### Evidence and profiling

Keep the workload and baseline inside the repo. Docker mounts separate volumes
over benchmarks/.corpus and target-docker. Use other paths for host inputs.
For native hardware counts add `--counters` to the performance command. Linux
perf records both pinned runners independently, including JVM startup and
warmup. Use those totals for diagnosis only. Compare latency with uninstrumented
runs on a quiet, equivalent machine. Keep allocation and peak-memory measurements
for the affected workload separate.

Logs and JSON live under target/smart-gate. A completed record identifies HEAD
and a digest of local edits. Ignored inputs, external data and the runtime
environment can change, so the runner never substitutes a past pass for a new
validation. Resume only monitors a job. Cargo handles compilation reuse.

## Changes to the gate itself

Use `scripts/gate --no-full` to run the selected checks with a hard limit.
If a full run is necessary the command stops with exit 2 before starting it.
Use `--plan` to inspect the selection. A refusal leaves validation outstanding.
The dispatcher checks again if the selection changes between planning and launch.

The `tooling` plan runs on the host without acquiring the heavy job lock. It
checks shell syntax and entry points, dependency selection, backend dispatch,
receipts, synthetic benchmark comparisons, hardware-counter handling and
failure propagation. The benchmark tests run the real comparison shell with
fixture runners. They cannot establish actual throughput or memory usage.

Only the explicit harness paths in [the selector](../scripts/change-gate.py)
qualify, alone or with docs and skills. The additional smart-gate test
registration in the full script is checked against the base byte for byte.
Other changes to the full script, coverage enforcement, compiler settings,
Docker isolation, other SDK pins, or combinations with product code retain
the full requirement. The hooks and PR dispatcher use the same selector.

## Gate selection

Preview with `scripts/docker-test.sh gate --plan`, then run
`scripts/docker-test.sh gate`. The selector combines these checks.

| Changed paths | Checks |
| --- | --- |
| `AGENTS.md`, `.agents/skills/*/SKILL.md` | Validate skill names, descriptions, length, enforcement sections, relative links and router references |
| Markdown in `docs/`, `site/src/`, the root or a package README | Check changed pages for missing relative link targets and conflict markers, then check the parity ledger and documented settings |
| `docs/inventory/lucene-*.tsv` | Compare each changed inventory with its module jar |
| Store, store-crypto, codecs, index, search, replicator, test framework, tokenizer corpus test, crate manifests and examples | Full gate. On PRs the Java write-path job must succeed. |
| Other workspace crates | Run `cargo test --locked -p <package> --tests` for the affected packages together. Cargo builds required dependencies and runs only the selected packages’ unit and integration tests. |
| Gate and benchmark harnesses listed above | Host tooling checks plus any changed docs and skills |
| Shared inputs, unknown paths or no reliable comparison | Run the full gate |

Manual runs include branch changes since the merge base with `origin/main`,
staged and unstaged changes, and non-ignored untracked files. The hook uses
staged paths and stops if a staged path also has unstaged edits. Tests read
the working tree, so unrelated local edits may still affect the result.
Renames count as a deletion and an addition. The PR compares the merged
tree with its base parent.

For example, a change to `crates/lucene-facet/src/` and `docs/parity/`
runs the docs checks and `lucene-facet` tests. A change to the root
`Cargo.toml` expands that run to the full workspace. Force this explicitly
with `scripts/docker-test.sh gate --full` when downstream behaviour is at
risk. On a native Linux runner use `bash scripts/change-gate.sh native` or
`scripts/gate.sh` for a full run.

## Find cheap failures first

| Change | First check |
| --- | --- |
| Parity row or new Rust source file | `python3 scripts/check-parity.py` checks paths, counts and byte budgets |
| Plugin setting | `python3 scripts/check-settings-docs.py` checks documentation |
| Rust behaviour | Run the smallest relevant test with `scripts/docker-test.sh cargo test -p <crate> <filter>`. Confirm the intended test actually ran. |
| Plugin behaviour | Reproduce the failing case with the relevant [plugin test](../opensearch-plugin/README.md) before expanding to the required matrix |

Repeat affected checks after fixes. Include docs and fixtures in the diff
before starting expensive verification. Resolve any required base update
before the run so a predictable rebase does not invalidate it.

## Run and recover the gate

Aim for one successful selected gate on the finished change. Follow the
[repository commands](../AGENTS.md#commands) for the environment, preflight
and machine-wide lock. Stop and report a preflight failure. Keep one heavy
job running at a time. Focused tests leave all gate, hook, CI, review and
release requirements in place.

Record the revision, any uncommitted changes, command and job or log location
in the session. Use completion notifications or longer waits while the job
is healthy. Review the diff or plan remaining cases without changing the
files under test. If monitoring disconnects, check the process and log.
Reconnect to a live run. If the result is missing, treat it as unverified.

After a failure, reproduce the failing check first, fix it and run the selected
gate again. A pass on an earlier tree cannot certify changed inputs.
After a green gate, complete the [semantic review](../AGENTS.md#workflow).
For a handoff, report the tested revision, completed checks, outstanding
failures and next action so another session can pick up the work.

## Repeated agent work

Use [agent-efficiency](../.agents/skills/agent-efficiency/SKILL.md) when a
session starts spending turns on the same operation with different arguments.
A second expensive operation deserves scrutiny even when the command is short.

| Pattern | First change | Evidence to keep |
| --- | --- | --- |
| Repeated source lookups | Group ranges by file and snapshot, merge overlaps and print numbered lines once | Unmapped IDs, source revision, paths and spans |
| Repeated history queries | Deduplicate revisions, use one history query for related paths, open relevant diffs | Commit IDs, rationale and unknowns |
| Growing checkpoint command | Generate a stable manifest from the ledger and validate it before use | Missing or duplicate IDs, failed batches and last successful checkpoint |
| Repeated Docker setup | Use the repo runner, factor shared options into a local wrapper if needed | Working directory, environment differences, command and result |
| Repeated log reads | Wait for completion and extract the decisive lines locally | Full log, exit status, failed case and count actually run |

### Digest cargo output

`scripts/digest.py` shrinks cargo output to what decides the next step. It
keeps every error diagnostic, failing test output and panic in full, lists
each distinct warning once with its location, folds the `test result:` lines
into one total, and drops progress lines and passing tests. It keeps lines it
does not recognise, capped at the first and last 20, and leaves other commands
alone. The full output always goes to a log file named in the last line.

`.claude/settings.json` runs it as a `PostToolUse` hook on Bash. Claude Code
lets a hook replace only the output of a command that succeeded, so the hook
digests a successful cargo command that printed over 2 KB
(`DIGEST_MIN_BYTES`), at about 50 ms per Bash call. A command that fails reaches the agent unchanged. To
digest a run that may fail, run it through the script, which keeps the exit
code:

```bash
scripts/digest.py cargo test -p lucene-util
```

Prefix a command with `DIGEST=0` to read its raw output. On `lucene-util`:

| Run | Raw | Digest |
| --- | --- | --- |
| `cargo test`, passing | 27,464 bytes | 207 bytes |
| `cargo test`, one failing test | 26,073 bytes | 494 bytes |
| `cargo build`, one error and one warning | 883 bytes | 537 bytes |

### Batch discovery, then inspect the algorithm

From the repo root, locate both implementations in one pass. Set
`LUCENE_CHECKOUT` to the pinned Java checkout. An absent checkout is a setup
failure. A missing symbol could mean the implementation has a different name.

```bash
rg -n --stats 'class CompositeReader|struct CompositeReader|getSequentialSubReaders|sequential_sub_readers' \
  "${LUCENE_CHECKOUT:?set the Java checkout}/lucene/core/src/java/org/apache/lucene/index" \
  crates/lucene-search/src/reader
```

For larger batches, consume an existing mapping table directly. Check requested
IDs against returned IDs. Keep ambiguous matches visible. Read both call paths,
invariants, fast paths and relevant history before judging a difference. If a
summary hides a branch or conflicts with a trace, inspect the raw evidence.
Automated matches alone earn no review credit.

### Run once and retain the result

For a noisy foreground command, define this function once in a persistent
Bash session or save it in a task-local helper. Use a fresh log directory.
Keep one command per invocation and pass its arguments directly.

```bash
run_with_evidence() (
    log_dir=$(mktemp -d) || exit 1
    printf 'Log directory %s\n' "$log_dir"
    status=0
    "$@" >"$log_dir/output" 2>&1 || status=$?
    printf '%s\n' "$status" >"$log_dir/exit" || exit 1
    printf 'Exit %s\n' "$status"
    tail -n 12 "$log_dir/output" || exit 1
    exit "$status"
)
run_with_evidence scripts/docker-test.sh gate --plan
```

Wait on the original job handle. A missing exit file leaves the result unknown.
On failure, search the saved output for the first diagnostic before retrying.
A successful plan only selects checks. For a filtered test verify that the
expected case ran. For a benchmark retain the workload, build flags, machine,
samples and baseline. Never discard a slow sample because it changes the result.

### Decide whether to keep a helper

Compare the same workload before and after. Count calls and output bytes,
time the run, and separate setup from steady-state cost. Check a normal case,
an empty match, a malformed input and a child command that fails after printing
a success-looking line. Expand summaries when they obscure failures. Reuse a
cached result only when its inputs match, including dirty files, configuration,
toolchain and data. Unknown inputs require fresh evidence.

Keep task-specific helpers outside tracked paths. Promote a recurring helper
with a stable interface, tests and a documented owner when in scope. Never
put personal checkout paths, private logs or credentials in shared tooling.

## Compiler caches and disk budgets

Docker builds share the `lucene-rust-sccache` volume across worktrees.
Each checkout keeps its own Cargo target volume. The compiler cache defaults
to 10 GiB (`SCCACHE_CACHE_SIZE=10G`). To troubleshoot with plain Cargo, run
`RUSTC_WRAPPER= CARGO_INCREMENTAL=1 scripts/docker-test.sh cargo build`.

For native builds, install sccache on PATH. On x86-64 or ARM64 Linux,
`deps/install-sccache.sh` installs the checksum-verified release into
Cargo's bin directory. Run `scripts/enable-sccache.sh` once per checkout.
This writes an ignored `.cargo/sccache.toml` that disables incremental builds
and enables the wrapper for ordinary Cargo commands. Remove that file to
opt out. Native worktrees share the user's disk cache, separate from Docker.
Run `sccache --show-stats` to check hits and size. Cargo can reuse fresh
outputs directly without calling the compiler.

The Docker wrapper checks a combined target budget of 200 GiB
(`DOCKER_TARGETS_MAX_GB`) before and after builds under its machine lock.
It evicts the largest detached target volumes first. Only volumes created
with the `lucene-rust.cache=target` label are eligible. The current target,
attached volumes and older unlabelled targets count toward the budget but
are protected. Set `DOCKER_AUTO_PRUNE=0` to disable cross-worktree eviction
and Docker builder pruning. The registry, corpus and sccache have separate
storage and are excluded from the target budget.

The per-checkout threshold is 160 GiB (`TARGET_MAX_GB`). Under pressure,
preflight trims older Cargo outputs, including superseded build variants
older than 14 days on Cargo 1.101. If still over budget it drops the
regenerable coverage tree. Coverage runs without debug information or
incremental state and checks the threshold again after reporting in Docker.
These are cleanup thresholds. A running build or protected volumes can
temporarily exceed them. Inspect usage with `docker system df -v`.
