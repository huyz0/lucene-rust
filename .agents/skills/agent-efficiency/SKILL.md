---
name: agent-efficiency
description: "WHAT: Reduce tool calls, context usage and elapsed time without losing evidence. USE WHEN: batching Java/Rust comparisons, repeating rg, sed, git show or Docker commands, polling logs, resuming audits or publishing checkpoints."
---

# Agent efficiency

Before repeating a sequence, name the next decision and what evidence could
change it. Follow [the worked examples](../../../docs/development-speed.md#repeated-agent-work)
when choosing a command, batch or helper.

1. **Reuse first.** Look for a repo command or existing job. On the second
   similar request, consider one parameterized batch. Script a recurring loop
   when another use will repay writing and checking it. Leave cheap one-offs alone.
2. **Keep intermediate data local.** Pass paths, IDs and manifests between
   commands. Return distinct results, counts, omissions and evidence locations.
   Expand only the context needed to decide, including counterexamples.
3. **Wait once.** Save raw output and exit status. Use completion events or a
   blocking wait. Use `scripts/gate --resume` for the latest smart gate job.
   Inspect changes on failure, a missed deadline or a real stall.
4. **Prove equivalence.** Compare a sample against the original command, including
   a failure and an empty result. Preserve scope, exit codes and source revisions.
   Never infer review coverage or a passing test from a summary.
5. **Script the extraction, not the read.** When you need a few facts from
   bulk output or data (a log, a diff, test results, a TSV, JSON), first write
   the smallest deterministic script that prints only those facts, the counts
   and where the full data is, then run it. Check the first unit by hand and
   rerun the script on it to prove it. Make it safe to rerun. If a handoff
   rests on bulk output read raw, say why no script fit. Cargo output is
   already scripted: [`scripts/digest.py`](../../../scripts/digest.py) runs
   as a hook on every successful cargo command and as
   `scripts/digest.py <command>` for a run that may fail.
6. **Keep what pays off.** For recurring work compare calls, output bytes and
   elapsed time on equal inputs. Record the reusable invocation and remaining
   gaps in the handoff. Label estimates and avoid claiming token savings from bytes.

Use [development-speed](../development-speed/SKILL.md) for gate selection and
[code-review](../code-review/SKILL.md) for judgment. Keep required checks intact.

## Enforced by

`python3 scripts/change-gate.py --skills` validates this skill and its links.
`python3 scripts/test-digest.py` tests what the digest keeps and drops.
Review efficiency, evidence completeness and helper behavior require manual checks.
