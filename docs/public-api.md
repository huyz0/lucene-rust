# Public API

lucene-rust is a library with outside consumers, not only the engine behind the
OpenSearch plugin. This page says which of its Rust API those consumers can
rely on, how that API changes, and what enforces it.

## Consumers

| Consumer | Repository | How it depends |
|---|---|---|
| opensearch-serverless | [zeroio/opensearch-serverless](https://github.com/zeroio/opensearch-serverless) (public) | git dependencies pinned at one `rev` for every crate |

The OpenSearch plugin is in this repository and talks to `lucene-ffi` over the
C ABI, which `JVM_ABI_VERSION` versions; it moves in lockstep and is not
covered here. On-disk formats and OpenSearch settings follow the stock
compatibility rule instead (`scripts/rules.tsv`, `stock-compat`).

## What is public

- **Stable:** every item a consumer names, with the signature and behaviour it
  relies on. `crates/lucene-api-contract` holds the list: one generated module
  per consumer with every path it names (`*_paths.rs`), and a hand-written
  module pinning the signatures and calls it depends on. Methods called on a
  value (`writer.commit()`) are not paths; the nightly downstream build covers
  them.
- **Everything else `pub` is internal.** Crates expose items to each other
  across the layering, and those may change in any commit.
- **"No caller in this repository" never makes an item dead code.** Before
  removing or renaming a `pub` item, check the contract and the downstream
  build.

## Changing a stable item

1. **Adding is free:** new items, new methods, new enum variants on a
   `#[non_exhaustive]` enum.
2. **Changing or removing** a stable item (signature, path, behaviour a
   consumer relies on):
   - add the replacement first;
   - mark the old item `#[deprecated(since = "<date>", note = "use <new>")]`
     and keep it working, forwarding to the new code where it can;
   - say so in the PR body under `## Public API`, and tell the consumer;
   - remove it after **14 days**, or once the consumer says it has moved off,
     whichever comes later.
3. **The removal needs Huy's explicit approval.** It lands with the path in the
   consumer's exempt list (`crates/lucene-api-contract/<consumer>-exempt.txt`),
   its reason ending `(approved YYYY-MM-DD)`, and the workspace version's minor
   number bumped.
4. **A correctness or security fix** may change a stable item's behaviour at
   once, without the window (as checked adds did, #1050). Keep the signature
   where possible, and say what changed under `## Public API`.

## Versions

The workspace version (`[workspace.package] version`) is `0.MINOR.PATCH`, and
consumers pin a git `rev`. Until 1.0, a removal of a stable item bumps MINOR in
the PR that removes it; nothing else bumps it. After 1.0, normal semver
applies to the stable items.

## Enforcement

| Check | Runs | Catches |
|---|---|---|
| `cargo test -p lucene-api-contract` | the gate, every PR that touches a crate a consumer uses, the merge queue | a stable path or pinned signature removed, moved or made private |
| `scripts/api-contract.py guard` | `checks` job on PRs, the gate | a path dropped from a generated contract, when its item is gone from our source, without an approved exemption (a path the consumer stopped naming passes) |
| `downstream` workflow (nightly, and by hand) | the consumer's `main` type-checked against our `main` (`scripts/downstream-check.sh`) | method calls and anything else the path list misses; reports paths the contract does not have yet |
| AGENTS.md invariant 11 | review | the judgment calls: what counts as behaviour a consumer relies on |

To refresh a consumer's contract after it starts using more of the API:

```
git clone --depth 1 https://github.com/zeroio/opensearch-serverless ../serverless
python3 scripts/api-contract.py --exempt crates/lucene-api-contract/serverless-exempt.txt \
  write ../serverless crates/lucene-api-contract/tests/serverless_paths.rs
```

A generic function or a trait method cannot be named as a value without its
types; such a path goes in the exempt list with a reason starting `generic: `
or `trait method: `, and the downstream build covers it.
