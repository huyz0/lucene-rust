# aarch64 build floor and NEON kernels (2026-12-30)

Emulated evidence only: no ARM machine was available. Timing on Graviton,
Axion and Apple silicon is still to do (`kernel-bench.yml` runs the criterion
benches on GitHub's arm64 runners, Azure Cobalt 100 = Neoverse N2).

## Method

- Instructions: each kernel called 2,000 times on fixed inputs (768-byte
  int8 vectors, 1,024-word bit sets, 256-entry postings blocks, 768 halves,
  256 hits at 50% kept) in an aarch64 binary run under `qemu-aarch64 9.2`
  with the `libinsn` plugin; a zero-iteration run is subtracted. Same counts
  (within 2%) under `-cpu neoverse-n1`, `neoverse-v1` and `max`: the binary
  takes no SVE path.
- Cycles: the hot loop of each kernel, from the N1 build's assembly, through
  `llvm-mca` 18 with its Neoverse N1, V1 and V2 models (Graviton 2, 3 and 4 /
  Axion). A model, not a measurement: it shows issue limits and dependency
  chains, not cache misses.

## Build floor alone (`target-cpu=neoverse-n1` instead of armv8.0)

Instructions per call: int8 dot 494 to 248, int8 cosine 1,237 to 360 (LLVM
emits `sdot`/`udot`), prefix sum 1,526 to 1,039. Every other kernel within 2%.
It also turns contended atomics into LSE `ldadd`/`cas` instead of
load/store-exclusive loops; that part is not in these numbers.

## Kernels (instructions per call, N1 emulation)

| kernel | armv8.0 | N1 floor | NEON | vs armv8.0 |
|---|---|---|---|---|
| int8 dot / uint8 dot | 494 / 483 | 248 / 254 | 249 / 253 | 2.0x |
| int8 / uint8 square distance | 501 / 501 | 495 / 501 | 293 / 318 | 1.7x / 1.6x |
| int4 single-packed dot | 603 | 607 | 323 | 1.9x |
| bit-set cardinality | 4,373 | 4,501 | 1,694 | 2.6x |
| intersection count | 4,139 | 4,148 | 2,526 | 1.6x |
| prefix sum (256) | 1,526 | 1,039 | 762 | 2.0x |
| find_next_geq | 750 | 751 | 222 | 3.4x |
| find_next_geq_v1 (postings advance) | 555 | 569 | 346 | 1.6x |
| count_less_than | 586 | 565 | 291 | 2.0x |
| half to float (768) | 7,584 | 6,911 | 803 | 9.4x |
| compact_by_score | 3,261 | 3,261 | 2,453 | 1.3x |
| copy_by_score | 4,388 | 4,361 | 2,314 | 1.9x |

## Cycles per element (`llvm-mca`, N1 / V1 / V2)

| kernel | N1 floor loop | NEON loop |
|---|---|---|
| int8 dot (per byte) | 0.064 / 0.063 / 0.043 | 0.063 / 0.042 / 0.042 |
| int8 square distance (per byte) | 0.251 / 0.126 / 0.126 | 0.063 / 0.042 / 0.042 |
| int4 dot (per packed byte) | 0.566 / 0.503 / 0.284 | 0.128 / 0.128 / 0.065 |
| intersection count (per word) | 1.26 / 1.01 / 0.69 | 0.75 / 0.38 / 0.39 |
| count_less_than | 0.88 / 0.44 / 0.44 | 0.25 / 0.13 / 0.13 |
| prefix sum | 1.01 / 1.01 / 1.01 | 1.07 / 0.51 / 0.57 |
| compact_by_score | 3.03 / 3.03 / 3.03 | 2.69 / 1.65 / 1.75 |

Prefix sum gains nothing on N1 (two vector pipes) and 2x on V1/V2; carrying
the running total through a vector lane was 1.0 cycle a lane on all three,
so it is carried in a general register.

## Left on the autovectorised loop

- `or_words`: LLVM's `ldp`/`orr`/`stp` loop is 1.0 / 0.43 / 0.43 cycles a
  word; an unrolled NEON form modelled at 1.6 / 1.2 / 1.25.
- `cosine_sums_i8`: the N1 build already makes three `sdot` chains (360
  instructions); a hand kernel was 349 to 423.
- `expand_bitset`: the byte-table path already widens with `uxtl`; the x86
  AVX-512 path's `vpcompressd` has no NEON equivalent, and SVE `compact` is
  four lanes wide on Graviton 4 and Axion, no more than one table row.

## SVE

Not used. Graviton 3 runs SVE on two 256-bit pipes and NEON on four 128-bit
ones; Graviton 4 and Axion have 128-bit SVE: a NEON loop issues as many lanes
a cycle. SVE intrinsics are unstable in Rust 1.101, and LLVM did not
vectorise the compaction loops with `compact` under `target_feature(sve2)`.
`cpu::{sve, sve2, i8mm}` detect the extensions for a kernel that needs an
instruction NEON lacks.

## Not covered

Wall time; Apple silicon (macOS builds and passes clippy, nothing ran); the
f32 vector kernels (separate work); end-to-end query or indexing effects.
Under emulation an armv8.0 core (`-cpu cortex-a72`) stops with `SIGILL`,
as an x86 host without AVX2 does; `cpu::check_baseline` names the missing
features for a startup check.
