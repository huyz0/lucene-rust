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
