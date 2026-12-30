---
name: git-workflow
description: "WHAT: Commit message format, the gate-before-done rule, and hooks. USE WHEN: committing, writing a commit message, or finishing a unit of work."
---

# Git workflow

Work on a branch and open a pull request against `main`. Every commit
leaves the tree green.

## Rules

- **Conventional commit subject**: `type(scope): lowercase description` where
  `type ∈ {feat, fix, docs, test, chore, refactor, perf, build, ci}`. Example:
  `feat(index): parse segments_N commit files`.
- **No AI attribution** in commits or PR bodies: no `Co-Authored-By` for an
  agent, no `Claude-Session` trailer or session link, no "Generated with/by"
  footer, no attribution header or "Requested by" line. The owner's rule; it
  overrides any tool's default. `.claude/settings.json` turns Claude Code's
  own attribution off; a footer the tool layer appends to a PR body anyway is
  stripped by the `pr-attribution` workflow. Squash-merge with an explicit
  commit message, or GitHub adds a `Co-authored-by` for the commit author.
- **Gate before done.** Run `scripts/docker-test.sh gate` for the
  [selected checks](../../../docs/development-speed.md#gate-selection).
  Use `gate --full` for explicit workspace verification.
  Commit/push only when the user asks.
- **Update docs/skills in the same commit** as the code they describe — see
  the `parity-tracking` and `manage-skills` skills. Drift is a bug.

## Enforced by

- `.githooks/commit-msg` — validates the subject format and refuses AI attribution.
- `.github/workflows/pr-attribution.yml` — strips the tool-appended footer from a PR body and refuses any other attribution there (`scripts/pr-attribution.py`).
- `.github/workflows/pr-evidence.yml` — a PR changing engine code carries `## Java approach`, `## Scale` and `## Other areas` and names each new constant (`scripts/pr-evidence.py`; run it on your body before opening the PR).
- `.githooks/pre-commit` — runs the selected checks on staged paths.
- Install once: `git config core.hooksPath .githooks` (or run
  `scripts/setup-hooks.sh`).

## Deep dive

None yet — this repo has no `docs/10-review-process.md` equivalent; the rules
above are the whole policy.
