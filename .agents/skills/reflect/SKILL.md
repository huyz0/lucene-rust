---
name: reflect
description: "WHAT: Turn a repeated correction or recurring procedure into a check first, a skill edit second, and a new skill last. USE WHEN: finishing a unit of work or a thread, after the owner corrects a mistake, or when the same fix lands twice (scripts/reflect-candidates.py lists them)."
---

# Reflect

Run this once a unit of work is done, before the final report. The goal is that
the next agent cannot repeat what went wrong here, and does not have to rediscover
what went right.

1. **Collect.** Run `python3 scripts/reflect-candidates.py`. Add the corrections
   the owner gave in this thread and any step you redid. A candidate counts once
   it has happened twice: two fixes in one scope, or a correction already in
   project memory.
2. **Pick the highest level that works**, one candidate at a time:
   1. **Remove the cause.** Give the state one owner, delete the second way of
      doing it, or replace a hand-synced list with a generated one.
   2. **A script check.** Add a rule to an existing checker
      (`check-port-invariants.py` for code shapes) or a small `scripts/check-*.py`.
      Its error names the fix. If existing code already breaks it, fail only on
      new violations. Wire it into `scripts/gate.sh`, and into
      `scripts/commit-check.py` if it runs in under a second.
   3. **An edit to an existing skill**, for a recurring procedure or a judgment
      call that no script can decide.
   4. **A new skill**, only when no skill covers the trigger and the procedure
      has been seen in two threads.
3. **Prove it.** Plant the past mistake, watch the new check fail, then revert
   the plant (AGENTS.md invariant 10). Add a row to `scripts/rules.tsv` with the
   enforcer and how it was seen to fail. A judgment row says why no check can
   decide it.
4. **Delete the prose the check replaces.** A rule a check enforces is stated in
   one line that names the check.

Prefer no change over a weak one. A check that cannot fail, or a skill line
nothing enforces, is worse than nothing, because it reads as coverage.

## Enforced by

- `python3 scripts/check-rules.py` (gate and commit hook): every rules.tsv row
  names an existing check that something runs, or is marked judgment with a
  reason. Every `scripts/` path in a skill's Enforced-by section runs, or its
  bullet says it does not.
- Whether a candidate was worth encoding, and whether the check is the right
  level, is a judgment call for review.
