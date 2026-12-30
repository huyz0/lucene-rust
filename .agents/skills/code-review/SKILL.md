---
name: code-review
description: "WHAT: The self-review checklist run before declaring a change done. USE WHEN: finishing a unit of work, before committing, or reviewing a diff."
---

# Code review / self-review

Development is LLM-driven; the implementing agent self-reviews before
declaring work done. A change that cannot truthfully tick these boxes is not
ready.

## Checklist

- **Correctness vs Java semantics**: decoded values match Lucene's actual wire
  format (endianness, vint vs BE-int — don't assume, verify against a fixture;
  see the `differential-testing` skill). Float/scoring math matches Java's
  order of operations where applicable (see `rust-performance`).
- **Structure**: dependency direction intact (see `architecture`); no `unsafe`
  outside `lucene-util`/`lucene-store`/`lucene-ffi` (see `ffi-safety`); one
  Java format/concept per module.
- **Arithmetic on values read off disk**: a length/count/offset/width from a
  file never reaches `+`/`<<`/an index/an allocation unbounded — panics and
  aborts cross the FFI as a dead JVM. Enforced in the gated crates by
  `clippy::arithmetic_side_effects`; every `#[allow]` of it carries an
  `// ARITH:` proof. See [`docs/arithmetic-gate.md`](../../../docs/arithmetic-gate.md).
- **Indexing a `FixedBitSet`, or returning a sentinel**: the bound comes from
  *that bitset's* `len()`, and an out-of-domain `-1` is declared with
  `// SENTINEL:` and tested at every call site. Enforced by
  `python3 scripts/check-port-invariants.py`; the blind spots each rule leaves
  are in [`docs/mechanical-gates.md`](../../../docs/mechanical-gates.md), and
  reading them is part of this checklist, not optional colour.
- **Doc links resolve**: `[`links`]` in doc comments are gated
  (`rustdoc::broken_intra_doc_links`), but a symbol in *plain backticks* is
  not. When a change removes a `fn` or a `struct`, grep `crates/`,
  and `docs/parity/` for its name; stale references have been found that way.
- **Port → benchmark → optimise** (see `port-workflow`): new ported code is
  the closest-to-Java port, citing the Java methods it ports; a diff that
  finishes an area states its benchmark ratio against Lucene and, if below
  1.0, why; optimisations cite the measurement that motivated them (see
  `rust-performance`).
- **Java first, at scale, nothing else slower** (see `port-workflow`,
  "Changing existing code"): the change follows Lucene's mechanism or a
  number shows ours is better; every new constant is bracketed on 1 and 16
  segments with deletes; the shapes the changed code reaches were measured
  before and after, not only the case being fixed.
- **Tests**: a new decoder ships with a fixture generator and a differential
  test (see `differential-testing`) *and* unit tests for its own error/
  boundary paths (see `test-coverage`); at least one negative/corruption
  case; round-trip or cross-module consistency checks where two modules
  should agree (e.g. `segments_N`'s doc count vs the segment's own `.si`);
  per-file line coverage ≥95% (`scripts/coverage.sh -- --summary-only`).
- **Docs**: the parity ledger (`docs/parity/<area>.md`) updated in the same
  change, as current facts rather than an appended history (see
  `parity-tracking`); module-level doc comments describe the wire format,
  not "what the code does."
- **No stray scratch files**: throwaway debug binaries/examples used to
  diagnose a decode mismatch are deleted before the change is done.

## Enforced by

- [Change selection](../../../docs/development-speed.md#gate-selection)
  determines which checks run locally and on PRs. The full gate includes
  the checks below.

- `cargo fmt --all --check`, `cargo clippy --workspace -- -D warnings`,
  `scripts/coverage.sh --workspace -- --fail-under-lines 95` (see `git-workflow`,
  `test-coverage`).
- `python3 scripts/check-port-invariants.py` and the gate's rustdoc pass, both
  in `scripts/gate.sh` — see
  [`docs/mechanical-gates.md`](../../../docs/mechanical-gates.md).
- Nothing mechanical yet checks "new decoder has a fixture" or "the ledger
  row was updated" (`check-parity.py` checks only that rows name real
  paths and items, that every source file has one, and the ledger's
  layout) — self-review + the `quality-reviewer` subagent
  (`/quality-review`) cover it until this repo has an `xtask`-style gate worth building.

## Deep dive

No separate deep-dive doc yet; this file is the whole checklist.
