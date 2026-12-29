---
name: ffi-safety
description: "WHAT: The C-ABI/FFM boundary contract — handles, panics, unsafe scope. USE WHEN: touching crates/lucene-ffi, connectors/flight or AcceleratedArrow.java, adding an exported function, or writing any `unsafe` block anywhere in the workspace."
---

# FFI safety (the JVM-facing boundary)

A bug in `lucene-ffi` can crash the whole OpenSearch node, not just fail a
test. This boundary gets more scrutiny than anything else in the workspace.

## Rules

- **Opaque handles only.** No Rust pointers, references, or types cross the
  boundary — `u64` generation-tagged slotmap handles for `Directory`,
  `IndexReader`, `IndexSearcher`, `Query`, result buffers.
- **A panic must never unwind into the JVM.** Every exported function wraps
  its body in `catch_unwind`; a caught panic becomes an error code plus a
  last-error message in a TLS slot, never a propagated unwind.
- **All exported calls return a status code**, results via out-buffers/handles
  — no exceptions-as-control-flow across the boundary.
- **`unsafe` goes where a measurement says it pays.** `lucene-util` (SIMD),
  `lucene-store` (mmap, the `fcntl` write lock) and `lucene-ffi` (C ABI) hold it by
  design. Another crate may use it when a benchmark shows the gain: remove its
  `#![forbid(unsafe_code)]` and add an `// UNSAFE-REASON:` line to its `lib.rs`
  with the number. Remove `unsafe` that a benchmark shows gains nothing.
- **Validate handles before use.** A stale/unknown handle returns an error
  code, never a dereference — the slotmap's generation tag exists precisely
  to catch use-after-free/close races from the Java side.
- **`c_char` signedness is target-dependent — never `as`-cast it.** It is `i8`
  on `x86_64-unknown-linux-gnu` and `u8` on `aarch64-unknown-linux-gnu`, both
  of which this port supports. `ptr as *const u8` on a `*const c_char` is a
  genuine cast on x86_64 and a no-op on aarch64, so clippy's
  `unnecessary_cast` fails the build on exactly one architecture. Convert once,
  centrally, with `.cast::<u8>()` — a method call, not an `as` expression, so
  it is correct on both. `raw.rs`'s `str_from_raw`/`bytes_from_raw` are that
  central place; call sites pass their `*const c_char` through untouched.
- **No callbacks from Rust into Java in v1.** Collectors run entirely in Rust;
  keep the boundary one-directional until there's a concrete need otherwise.

## Enforced by

- `check-port-invariants.py --only=unsafe-scoped` (a crate with `unsafe` and no
  `// UNSAFE-REASON:` number, or without `unsafe` and no `forbid`, fails).
- `cargo clippy --workspace`, run by CI on **both** `x86_64` and `aarch64` —
  target-dependent defects like `c_char` signedness are invisible on one
  architecture alone. Reproduce locally before touching this crate with
  `cargo clippy --workspace --all-targets --target aarch64-unknown-linux-gnu
  -- -D warnings` — a check-only build, so no cross C compiler is needed.
- `[workspace.lints]` denies `clippy::undocumented_unsafe_blocks` and
  `clippy::missing_safety_doc` and `unsafe_op_in_unsafe_fn` (`lucene-util`
  repeats them in its own manifest): a `// SAFETY:` comment above every block,
  a `# Safety` section on every public `unsafe fn`.
- `check-port-invariants.py` reports the `unsafe` site count and does not cap it: a kernel that
  wins a benchmark adds sites with no number to edit (`docs/mechanical-gates.md#unsafe-sites`).
  Prefer a safe wrapper kernel (one small `unsafe` core with the contract
  stated once, safe callers) over another block at a call site, and remove an
  `unsafe` block that a benchmark shows gains nothing.
- Not in the gate yet: Miri. Run it by hand before landing a SIMD/mmap
  change: `MIRIFLAGS=-Zmiri-disable-isolation cargo +nightly miri test -p
  lucene-util --lib -- <module>` (proptest writes its failure file, which
  Miri's isolation refuses; six lucene-util modules take about 9 minutes).
- Code review: no exported `lucene-ffi` function without a `catch_unwind`
  wrapper and a handle-validation check.
- **The JVM side** (`opensearch-plugin/`'s `NativeBridge` and `Native*` classes) calls the C ABI
  directly through Panama FFM downcalls (JDK 25): it copies Java arrays into
  per-thread native scratch memory and results back out, never passing heap
  arrays (that needs a `critical` downcall, which holds off every JVM
  safepoint for the length of the call). Results whose size is known only
  afterwards come back as a buffer Rust allocated (`ffm_bridge.rs`), freed
  with `ffi_jvm_free_bytes` -- never a guessed capacity and a second run.
  Arguments Java refuses itself (null or short arrays) report through the same
  last-error slot (`ffi_jvm_set_last_error`). `NativeSelfTest` drives every
  error path (`gradle -p opensearch-plugin check`).
- `cargo-fuzz` targets over the C ABI under AddressSanitizer
  (`crates/lucene-ffi/fuzz/`, CI job `fuzz`): a *caught* panic counts as a
  finding, since every input must get a status the caller can act on.
- `scripts/verify-opensearch.sh` fails if the node's JVM crashes.
- For [managed Flight SQL](../../../site/src/guides/flight.md), keep the host
  searcher and memory scope alive until stream close. Bind the in-process service
  to secure-transport-grpc and run each pull through the authorized node action.
  Build with `-Pflight`. Run by hand `bash scripts/verify-arrow-flight.sh`
  for policy changes, refresh, merge and encrypted readers. Run
  `bash scripts/verify-arrow-flight-clients.sh` for disconnect cleanup.
  The disposable provider cannot verify cloud KMS behavior.

## Deep dive

The native crash blast radius: a fault in Rust takes the JVM with it, so the
boundary is narrow, guarded and fuzzed (`crates/lucene-ffi/fuzz`).
