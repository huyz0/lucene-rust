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
