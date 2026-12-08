# Lucene port anchor

What upstream Apache Lucene state the port is based on, and how to list what
landed upstream since. Machine-readable form: [`lucene-port-anchor.json`](lucene-port-anchor.json).

## Anchor

| | |
|---|---|
| **Base (the pin)** | Lucene **10.6.0**, tag `releases/lucene/10.6.0`, commit `4ae946e5a9b99d1e22c23865c99e561b8dcc9d71` (2026-10-26). Fixtures, jars (`LUCENE_VERSION` in `scripts/lib-lucene-jars.sh`), `Version::LATEST` and `docs/parity.md` are pinned here; the pin moved from 10.5.2 on 2026-11-17 after every one of the 326 changed fixture files was triaged and the port matched on the Rust side. `ported_prs` and `skipped_prs` in the JSON list the 10.5.2..10.6.0 changes taken by hand or rejected. |
| **Index formats** | Reads and writes both: 10.5 (`Lucene104` codec, doc values VERSION 2, `segments_N` of 10.5, the default) and 10.6 (`.dvp`, doc-values VERSION 3, `SegmentInfos` VERSION_10_6). The plugin picks the newest format the host Lucene reads and a setting overrides it (PRs #493, #495). The sandbox Faiss codec (`lucene-faiss`, opt-in) targets Lucene `main` (11.0), whose format may change without notice. |
| **Host version** | Behaviour that changed between 10.5.1 and 10.6.0 follows the Lucene of the node, not the pin: the plugin passes `Version.LATEST` to `ffi_set_host_lucene_version` at start and components read `lucene_util::version::Version::host()` (compound subword type, `FixedShingleFilter`, Thai analyzer and stop words, `DistributionSPL`, join score precision; see `docs/parity/plugin.md`). A change that alters results gets a `host` gate in the PR that ports it. Lucene 10.6.1 fixes are carried ahead of the pin (its jars are not published yet): `Version::NEWEST_KNOWN_HOST` is 10.6.1, `Version::LATEST` stays 10.6.0; the block-join sort fix (#17096) is gated on it. |
| **OpenSearch** | The plugin targets OpenSearch **3.9.0**, which ships Lucene **10.5.1**. OpenSearch `main` (3.11.0) already ships **10.6.0**. Checked 2026-11-17. |

How sure: the base is certain (named in `AGENTS.md`, `docs/parity.md`, `scripts/lib-lucene-jars.sh`, and the pin commit #50). The ported list for the 10.5.2..10.6.0 range is a best reconstruction: the ported list comes from the PR numbers in the commit messages of #56 to #60 and the triage in the project files (`plan/lucene-10.6-triage.md`), not from a per-commit ledger, so `scripts/lucene-upstream-diff.py` also reports PR numbers merely mentioned in the repo as `referenced` for a human to confirm.

## Listing what is new upstream

```
git clone --filter=blob:none --no-checkout https://github.com/apache/lucene   # commits and trees only
scripts/lucene-upstream-diff.py --lucene ./lucene                       # branch_10_6 vs the anchor
scripts/lucene-upstream-diff.py --lucene ./lucene --pending             # only what is not ported/skipped/in the pin
scripts/lucene-upstream-diff.py --lucene ./lucene --target origin/main --line 11.0 --pending   # the 11.0 line
scripts/lucene-upstream-diff.py --lucene ./lucene --summary --format md
```

Commits are grouped by area (vectors, codecs-formats, search-query, index, analysis, util-simd) and kind
(bugfix, format?, perf, feature/refactor); test-only and build/docs commits are counted but hidden. Status is
`ported`, `skipped` (with the reason), `in-pin` (the same PR number is in the pinned release's history, so a
backport), `referenced` (mentioned in the repo, unconfirmed) or `pending`. The grouping is a heuristic on paths and
subjects: read the commit before acting on its bucket.

## Keeping it current

The PR that ports or rejects an upstream change adds its PR number to `ported_prs` or `skipped_prs` (with the
measured reason). The PR that moves the pin changes `base`, `LUCENE_VERSION`, `Version::LATEST` and the
`opensearch` block together, and re-runs the script as the worklist.
