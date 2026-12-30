---
name: port-workflow
description: "WHAT: The order every ported area goes through — closest-to-Java port, then a benchmark against Lucene, then optimisation — and the rule that an area is not done until all three are. USE WHEN: starting to port any Java class, format or algorithm (a new file under crates/*/src/, a new writer/reader/query in lucene-codecs/lucene-index/lucene-search), or deciding whether an area is finished and the next may start."
---

# Port → benchmark → optimise

Every area is worked in three stages, **in order**, and the next area does not
start until the current one has finished stage 3.

1. **Port, as close to Java as possible.** Same algorithm, same control flow,
   same data structures, same constants and thresholds, same method
   boundaries — Java method names cited in doc comments (`// Java:
   Class.method`). No redesign yet, however obvious it looks. Rust-only
   changes are limited to what the language forces (ownership, `Result`
   instead of exceptions, arithmetic under `docs/arithmetic-gate.md`), and
   each one is named in the module doc. This stage is the correctness
   baseline: it must pass the differential tests (`differential-testing`)
   before stage 2 begins.
2. **Benchmark against Lucene 10.5.0** on the same bytes / same inputs: a
   component case in `benchmarks/rust-runner/src/micro.rs` with its Java twin
   in `benchmarks/micro/java/`, run through `scripts/bench-micro.sh --bench
   <area>` (queries: `scripts/bench-compare.sh`). Record the ratio.
3. **Optimise until not slower than Lucene** (and not larger in memory),
   now applying the Rust-first design rules in `rust-performance` — each
   change driven by what the stage-2 profile shows, re-verified by the same
   differential tests, re-measured by the same benchmark. A case left below
   1.0 is written up with its cause (see `docs/benchmarks/sweep-2026-09.md`,
   "Below 1.0, and why each is left").

Why this order: a faithful port is the cheapest way to be *right*, and a
measured baseline is the only way to know which redesign is worth its risk.
Redesigning before either exists has repeatedly produced code that was both
wrong and not measurably faster.

## Changing existing code (fixes and fast paths)

The area is ported; a fix or a faster path changes it. Java is still the
default: **follow Lucene's mechanism unless ours is measured better**, and
prove the change holds at scale and costs nothing elsewhere.

1. **Trace Java first.** Find what Lucene does for the same case (cite the
   class and method). A correctness fix ports Java's general mechanism (one
   clause-count visitor, `equals`/`hashCode` cache keys) rather than adding a
   special case to our own path, which leaves its siblings wrong.
2. **Deviate only on a number.** Measure Java's strategy as the baseline on
   our code; keep ours only where it wins.
3. **Bracket every constant.** A threshold, ratio or cap is swept below, at
   and above its value, on 1 segment and on 16 segments with deletes, at two
   index sizes (e.g. 1M and 10M). Prefer Java's rule where the sweep says equal.
4. **Measure what the code reaches, not just the case you fixed.** List the
   callers and shapes the changed code serves (top-k and count, dense and
   sparse, many segments, deletes, index sort, cache on if a cache key
   changed, concurrency and lock hold for writer code, peak memory). Run them
   before and after; fill every Before cell. The query-mix and OSB instruction
   counts (`scripts/perf-counts.py`) are the floor, not the whole answer.
5. **Keep the contract you sit inside.** A fast path inside a generic Java
   mechanism (`ReqExclBulkScorer`'s acceptDocs, `IndexOrDocValuesQuery`'s
   lead cost, `BooleanWeight.count`) keeps that mechanism's rule or ships a
   differential test over every sibling variant. Limits are never the
   benchmark's own sizes; memory built on a query thread is accounted; no
   parallelism the caller did not ask for, measured on throughput too.
6. **Write it in the PR body** under `## Java approach` (follows / deviates /
   no Java counterpart), `## Scale` and `## Other areas`, naming each new
   constant.

Past misses this prevents: a lead rule regressed two-term counts on 8-16
segments with deletes; a span window mode tuned on one 400k corpus decodes
whole lists under a rare lead; a cache-key change measured with the cache off;
a block cache gated to exactly the fixture sizes (131,072..=1,048,576 docs);
schema checks that only debug builds run.

## Enforced by

- Nothing mechanical checks the order or that a benchmark exists — say so
  rather than pretend. The `quality-reviewer` agent and the `code-review`
  checklist ask for the stage-2 ratio and stage-3 result on any diff that
  finishes an area; the area's `docs/parity/*.md` row records the current
  ratio (`parity-tracking`).
- `scripts/pr-evidence.py` (workflow `pr-evidence`) refuses a PR that
  changes production code under `crates/*/src/` without the three sections,
  with a deviation and no number, with a new constant the body does not
  name, or with an empty Before cell. Whether the evidence is enough is the
  reviewer's judgment (`quality-reviewer`).
- Stage 1 correctness is enforced by the differential and unit tests
  (`scripts/gate.sh`, `scripts/verify-write-path.sh`).

## Deep dive

[`docs/porting-workflow.md`](../../../docs/porting-workflow.md) — what "as
close as possible" allows, how to add a benchmark pair, what counts as done.
