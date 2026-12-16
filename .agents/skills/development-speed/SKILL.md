---
name: development-speed
description: "WHAT: Reduce repeated builds and verification across a unit of work. USE WHEN: starting or resuming multi-step changes in crates/ or opensearch-plugin/, choosing focused tests, or preparing or retrying scripts/docker-test.sh gate."
---

# Development speed

Use the [development guide](../../../docs/development-speed.md) to plan
one reviewable change, choose cheap checks first and recover interrupted runs.

- Define the acceptance checks and group fixes that share them.
- Run focused regressions and affected document checks before the selected gate.
- While waiting, review the diff or prepare test cases. Keep the tested tree stable.
- On resume, inspect the running job, revision and log before restarting anything.
- Finish with [git-workflow](../git-workflow/SKILL.md) and
  [code-review](../code-review/SKILL.md).

## Enforced by

`scripts/docker-test.sh` runs preflight and serializes heavy jobs.
`scripts/docker-test.sh gate --plan` previews the checks selected by
`scripts/change-gate.py`. Drop `--plan` to run them.
Batch size, check ordering during development and polling frequency rely on
self-review.
