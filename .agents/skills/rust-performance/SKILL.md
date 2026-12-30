---
name: rust-performance
description: "WHAT: Rust-first design rules for stage 3 of port-workflow -- optimising a ported area once its closest-to-Java port passes and its benchmark against Lucene exists. USE WHEN: optimising a hot decode/search/write loop after measuring it, redesigning a ported module's in-memory representation, or reviewing an optimisation."
---

# Rust-first design (stage 3: optimise)

The on-disk **format** is the compatibility contract; the in-memory **design**
is ours to change -- **after** the area has a closest-to-Java port that passes
its differential tests and a benchmark against Lucene (stages 1 and 2 of the
`port-workflow` skill). These rules are the toolbox for stage 3: apply the one
the profile implicates, re-run the same tests and benchmark, repeat until the
ratio is at least 1.0. A port left slower than Java is a bug, not a milestone.

## Rules

- **Trace Java first, including for regressions.** Follow the
  [baseline checklist](../../../docs/porting-workflow.md#before-every-optimisation)
  before tuning an existing Rust path or adding a shortcut. Record the
  pinned Java methods, the chosen branch, and measurements against the
  equivalent Rust path and current Rust. For filtered terms and expansions,
  [vary density and top K](../../../docs/benchmarks/perf-gate.md#filtered-terms-and-expansions)
  on both sides of the switch to competitive scoring.

- **Run performance comparisons sequentially.** Finish builds, indexing,
  tests and gates before measuring. Run one suite at a time on an idle
  host, even when separate cores are available. Pin Java, Rust baseline
  and candidate to the same CPU for single-threaded comparisons. Warm
  each measured query and threshold, then alternate engine order with
  only one active request at a time. Keep intentional concurrency inside
  a workload identical across engines. Record revisions, CPU, warmup,
  rounds and dispersion. Prefer retired instructions and report elapsed
  time separately. Repeat noisy comparisons and suspected regressions in
  isolation. If noise persists, flag the result and ask for a quiet rerun
  before drawing conclusions.

- **No GC-shaped object graphs.** Skip Java's allocation-avoidance machinery
  (ByteBlockPool, parallel arrays, AttributeSource reuse) — Rust gets
  deterministic memory for free. Use arenas (`bumpalo`) per-DWPT/per-query
  where lifetimes are scoped; choose struct-of-arrays for cache behavior, not
  to dodge a garbage collector that doesn't exist here.
- **Monomorphize per-doc loops.** `dyn` only at Query/Weight level; scorers
  and `DocIdSetIterator`s are enums or generics so `collect()` inner loops
  inline with zero virtual calls.
- **Zero-copy end-to-end.** `IndexInput` over mmap yields `&[u8]` views
  (`SliceInput` is `Copy`-cheap — that's how `IndexInput.clone()` maps here);
  copy only at true ownership boundaries.
- **SIMD from the start** for decode-heavy kernels (PFOR, bitset ops, BKD
  compares), `std::simd` + runtime dispatch, scalar fallback kept for
  correctness testing. Java's generated code (`ForUtil`, Panama vector code)
  is a spec to read, not a source to transliterate.
- **Every SIMD kernel has an ARM twin.** x86 (AVX2/AVX-512) and aarch64 land
  together: NEON always (Apple M-series has nothing more), plus `dotprod`/
  `i8mm` for int8 and SVE/SVE2 where it measures better (Graviton 3 SVE
  256-bit, Graviton 4 and Google Axion SVE2 128-bit), runtime-detected in
  `lucene_util::cpu`. SVE intrinsics are not stable: use `#[target_feature(
  enable = "sve2")]` on autovectorised loops. Until a real ARM box runs it,
  cross-build plus `qemu-aarch64` results and the reasoning are the evidence.
  List what still lacks a twin: `scripts/pr-evidence.py --simd-inventory`.
- **Ownership over locks.** Immutable segment readers (`Arc`, lock-free), one
  owner per DWPT, rayon leaf-slices for query concurrency. `Mutex` only on
  control-plane state (commits, merge scheduling).
- **Async-free core.** No async runtime in the library — CPU-bound work uses
  blocking + rayon; FFI callers get plain blocking calls.
- **Skip Java's abstraction taxes wholesale**: AttributeSource reflection
  (plain token structs), boxed autoboxing in collectors (doesn't exist),
  `ThreadLocal` pools (scoped ownership), finalizers (`Drop`).

## Enforced by

- `scripts/pr-evidence.py` (workflow `pr-evidence`) refuses a PR that adds x86
  SIMD to a file with no aarch64 path, or without a `## ARM` section naming NEON.

- The reviewer checks the Java trace and benchmark evidence manually.
  CI cannot determine which Java branch ran from a result alone.

- For a deterministic regression, add a [work budget](../../../benchmarks/on-demand/README.md#unit-test-work-budgets)
  to `cargo test -p lucene-search --lib`. Verify it catches the original
  excess work. Profile against Java with the manual replay. Work budgets
  cover instrumented operations only.
- Code review: an area finished with a ratio below 1.0 and no written-up
  cause, or a redesign that landed before the area's faithful port and
  benchmark existed, is a review failure (`port-workflow`).

## Deep dive

[docs/porting-workflow.md](../../../docs/porting-workflow.md), `docs/benchmarks/`.
