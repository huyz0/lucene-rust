# Response buffer ownership on accelerated-core-3.9

One segment, 5,000,000 live documents. Every comparison uses the existing accelerated path or the named control in the same JVM. The first column gives the approximate original source size or the exact padded JSON length per hit.

A negative latency or allocation change is a reduction. An asterisk means the exploratory paired 95% interval for mean time excludes zero. The interval is based on twelve rounds. Read it as a guide to variability. Heap counts cover Java allocations across JVM threads and exclude direct memory and Rust allocations.

## Interpretation

- For HTTPS, the first clear pool improvements against the default occurred at 8 KiB for 100 hits and 16 KiB for 10. The original small sources regressed. With Security absent, no tested size showed a clear mean latency improvement for the pool.
- Across all twenty direct comparisons of the Netty pool with a Rust-owned batch in the aligned experiment, the paired intervals included zero. The evidence favors preserving direct response components. It does not establish that a new allocator is needed.
- Keep the two Netty libraries in Security compatible with the fork. Replacing only opensearch-netty4 left 10,928,038 tracked bytes after the disconnect test. Both checks using the matching transport-netty4-client as well ended at zero. Security's own implementation JAR was unchanged.

## Matching transport dependencies and a dedicated Netty pool

The trial is **Netty pool**. The additional control is **native batch**. All changes except the final column compare the trial with the default.

### Security enabled with HTTPS and read-only access

| Source | Hits | Default ms | Trial ms | Mean change | p95 change | Heap KiB before → after | Trial vs native batch |
|---|---:|---:|---:|---:|---:|---:|---:|
| ~400 B | 10 | 0.873 | 0.979 | +12.1%\* | +19.1% | 122 → 132 | -7.5% |
| ~400 B | 100 | 1.399 | 1.540 | +10.1% | +35.8% | 260 → 350 | +10.7% |
| 4 KiB | 10 | 0.841 | 0.923 | +9.8% | +12.5% | 165 → 134 | +3.2% |
| 4 KiB | 100 | 1.604 | 1.435 | -10.5% | -4.7% | 684 → 386 | -3.4% |
| 8 KiB | 10 | 1.224 | 1.156 | -5.5% | +8.2% | 221 → 139 | +6.1% |
| 8 KiB | 100 | 2.739 | 1.875 | -31.5%\* | -31.1% | 1,188 → 426 | -7.4% |
| 16 KiB | 10 | 1.550 | 1.328 | -14.4%\* | -17.6% | 319 → 148 | -10.6% |
| 16 KiB | 100 | 4.298 | 2.985 | -30.5%\* | -41.9% | 2,103 → 513 | -0.7% |
| 64 KiB | 10 | 2.367 | 2.065 | -12.8%\* | -24.4% | 905 → 202 | +6.9% |
| 64 KiB | 100 | 18.774 | 13.652 | -27.3%\* | -16.4% | 9,558 → 3,085 | +10.0% |

### Security absent with HTTP

| Source | Hits | Default ms | Trial ms | Mean change | p95 change | Heap KiB before → after | Trial vs native batch |
|---|---:|---:|---:|---:|---:|---:|---:|
| ~400 B | 10 | 0.516 | 0.612 | +18.6%\* | +27.5% | 48 → 56 | +9.2% |
| ~400 B | 100 | 1.143 | 1.267 | +10.9% | +53.2% | 162 → 250 | -6.3% |
| 4 KiB | 10 | 0.695 | 0.640 | -8.0% | -4.5% | 135 → 56 | +6.6% |
| 4 KiB | 100 | 1.320 | 1.098 | -16.8% | -26.5% | 880 → 252 | +0.8% |
| 8 KiB | 10 | 0.699 | 0.700 | +0.1% | +0.4% | 57 → 56 | +5.9% |
| 8 KiB | 100 | 1.648 | 1.371 | -16.8% | -15.3% | 261 → 261 | -21.8% |
| 16 KiB | 10 | 0.576 | 0.644 | +11.8% | +26.6% | 57 → 57 | +6.6% |
| 16 KiB | 100 | 2.072 | 1.578 | -23.8% | -47.2% | 267 → 270 | -0.8% |
| 64 KiB | 10 | 1.044 | 0.985 | -5.6% | -13.6% | 59 → 59 | -3.6% |
| 64 KiB | 100 | 5.684 | 5.695 | +0.2% | -19.9% | 294 → 282 | +11.3% |


## Original transport dependencies

The trial is **native batch**. The additional control is **per hit**. All changes except the final column compare the trial with the default.

### Security enabled with HTTPS and read-only access

| Source | Hits | Default ms | Trial ms | Mean change | p95 change | Heap KiB before → after | Trial vs per hit |
|---|---:|---:|---:|---:|---:|---:|---:|
| ~400 B | 10 | 0.664 | 0.715 | +7.6% | +18.4% | 122 → 130 | -0.9% |
| ~400 B | 100 | 1.490 | 1.561 | +4.7% | +15.9% | 277 → 354 | +0.1% |
| 4 KiB | 10 | 0.850 | 1.084 | +27.4%\* | +20.0% | 164 → 169 | +16.1% |
| 4 KiB | 100 | 1.988 | 1.660 | -16.5%\* | -25.6% | 676 → 753 | -26.4%\* |
| 8 KiB | 10 | 0.805 | 0.837 | +4.1% | +12.6% | 219 → 213 | -5.0% |
| 8 KiB | 100 | 2.225 | 2.070 | -7.0% | -4.4% | 1,187 → 1,184 | -4.8% |
| 16 KiB | 10 | 0.969 | 0.941 | -2.8% | -7.4% | 316 → 300 | +5.7% |
| 16 KiB | 100 | 3.151 | 3.399 | +7.9% | +42.6% | 2,081 → 2,060 | +6.4% |
| 64 KiB | 10 | 2.144 | 2.126 | -0.9% | +4.3% | 903 → 831 | +2.7% |
| 64 KiB | 100 | 12.566 | 12.313 | -2.0% | -3.0% | 9,539 → 9,400 | -6.0% |

### Security absent with HTTP

| Source | Hits | Default ms | Trial ms | Mean change | p95 change | Heap KiB before → after | Trial vs per hit |
|---|---:|---:|---:|---:|---:|---:|---:|
| ~400 B | 10 | 0.483 | 0.561 | +16.2%\* | +28.0% | 48 → 57 | -0.4% |
| ~400 B | 100 | 1.026 | 1.103 | +7.5%\* | +23.3% | 167 → 260 | -7.3% |
| 4 KiB | 10 | 0.411 | 0.494 | +20.2%\* | +24.5% | 134 → 56 | +5.4% |
| 4 KiB | 100 | 1.001 | 1.018 | +1.7% | +3.2% | 879 → 264 | -13.9% |
| 8 KiB | 10 | 0.507 | 0.532 | +4.9% | +6.3% | 55 → 56 | +2.9% |
| 8 KiB | 100 | 1.230 | 1.121 | -8.8% | +2.0% | 257 → 263 | -10.7%\* |
| 16 KiB | 10 | 0.502 | 0.572 | +14.0%\* | +13.8% | 55 → 57 | -1.7% |
| 16 KiB | 100 | 1.683 | 1.587 | -5.7% | -10.0% | 257 → 267 | -18.5% |
| 64 KiB | 10 | 0.956 | 0.895 | -6.5% | -8.5% | 57 → 58 | -2.7% |
| 64 KiB | 100 | 4.457 | 4.560 | +2.3% | +8.2% | 278 → 284 | -0.1% |

## Validation and scope

The checked hit hashes agree across modes, protocols and experiments. The larger sources use compressible padding. Only one persistent client was timed. The disconnect exercise used 120 connections with 40 early closes per experiment. Restricted term and vector queries, field masking and source exclusions were tested separately. These are targeted checks, not a security audit. See [method.md](method.md) for experimental controls and limits.
