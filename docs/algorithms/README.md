# Search algorithm audit

The [decision ledger](search.tsv) compares specific choices in Java and Rust,
including shortcuts on paths where Rust already wins. The [port ledger](../parity.md)
tracks implementation status separately. A ported class can contain many
different decisions.

Initial baseline is Rust [1d63ce32b](https://github.com/huyz0/lucene-rust/commit/1d63ce32bc8af79207d457aa84233da6fbfdfa7d)
and Apache Lucene 10.6.1 [e9bf7d4ff](https://github.com/apache/lucene/commit/e9bf7d4ff571ccd9271c8c7d24943418f5c2ad52).
The [port gaps report](ports.md) lists what is missing and why, including
partial vector support and deliberately excluded classes. [Route links](routes.tsv)
track dispatch independently of source anchors.

| Tree | Files | Method declarations | Linked to one or more decisions | Without a decision |
|---|---:|---:|---:|---:|
| Java | 4,105 | 43,177 | 421 | 42,756 |
| Rust | 2,177 | 52,784 | 516 | 52,268 |

The scan recorded 192,352 control-flow sites. All 3,705 existing inventory
keys have a corresponding declaration. The 42 additional top-level
declarations are in benchmark-jmh (40), core.tests (1) and spatial-test-fixtures (1).
They remain visible in the queue.

## Coverage of search execution

The **250 decisions** include 9 exact rules, 101 equivalent rules, 56 intentional
optimizations, 33 extensions, 22 cases of extra work, 26 divergent rules and
3 missing behaviors. Of these, 60 cover vectors or HNSW. All 66 previously
unverified comparisons now have a scoped source finding. An extension has
no identical Java contract. Its baseline is the closest relevant Java operation.
The validation column describes outstanding work.

The checker requires a link for **1,599 routes**.

| Surface | Routes | Selection |
|---|---:|---|
| Java | 446 | Search, paging, rescoring, query rewrite, weight creation, scorer suppliers, bulk scorers and selected counts. Includes nearest-vector reader overloads, vector query search and graph traversal. |
| Rust methods | 332 | Search crate entry points, engine requests, facets, suggestions, monitor selection, segment matching, grouping, workspace leaf scoring callbacks and vector backend searches including scan, range and rerank. |
| Rust enum variants | 821 | Search and selected vector crates and codec modules, excluding 164 entries with reasons in other-enums.tsv. |

[The selection predicates](../../scripts/check-algorithms.py) define the boundary.
New enum families in scope require links by default. Routes identify the
relevant comparison, not proof of all behavior in that function. Only explicit
source selectors in search.tsv contribute to method counts. Indirect calls,
other entry names, macros and combinations of runtime conditions can escape
this inventory. No claim of exhaustive branch coverage follows from the counts.

### Findings from the 66 comparisons

The original set yielded one exact rule, nine equivalent rules, six deliberate
optimizations, eight cases of extra work, 14 divergent rules and 28 host
extensions. The [resolution index](resolutions.md) lists all 66 IDs.
The wider scan added 16 separate comparisons.

* **Extra work.** The facet range callback visits the leaf even with a
  selective sibling filter. Classification grouping can perform 44,850
  failed group comparisons for 300 distinct source terms. The document
  ordinal set uses binary search even when Java can collapse a contiguous set.
* **Different results or validation.** Check nonmember seeds on sparse
  fields, page anchors at maxDoc, nested clause limits and Indri score modes.
  These need correctness fixtures before timing.
* **Apparent gaps.** Both legacy binary readers scan accepted ordinals
  without a per-ordinal stop check. The old flat scalar reader can collect
  nothing. Neither fact generalizes to current scalar formats. Java's
  planet-model exception is commented out.
* **Additional routes found during reconciliation.** Parent sort selection,
  standalone cache density, aggregation columns, SimpleText vector validation,
  normalized bit scoring, host half and binary formats and native sparse ANN
  have separate rows. A one-bit distance in eight scores 0.875 in the bit
  codec and 0.5 in the host binary codec. Use the correct threshold oracle.

* **Reader wrappers.** Java delegates filtered and parallel reader kNN
  searches. Rust can scan wrapped values in ordinal order instead. A visit
  budget of one with the best hit late in the field is a useful test.
  Sorting and slow composite Java codec readers reject searches at that
  boundary. The corresponding Rust wrappers can expose remapped values.
* **Sorted facets.** Java combines top hits and facets during collection.
  Rust can schedule two searches concurrently. Measure total work separately
  from latency and compare with the combined unsorted path.

## What to investigate first

1. **Empty fuzzy input changes expansion.** See the reproduction below.
2. **Boolean rewrite scales poorly with width.** At 1,024 distinct FILTER
   clauses the growing unique vector requires 523,776 element comparisons.
   MUST_NOT uses the same helper. Cross-list membership can also multiply
   widths. The term boost grouping change in 681dbc9c4 covers a different
   path. Check filters, exclusions, promotions and mixed non-term groups
   independently before changing equality or order.
3. **Term state retrieval scales with segment count.** Java looks up by
   ordinal. For one saved state per leaf, one lookup per leaf and 128 leaves,
   Rust scans 8,256 entries per term in aggregate. Check missing states,
   segment identity, reused readers and seeks avoided. This alone cannot
   explain a measured end-to-end gap.
4. **Minimum-should-match planning sorts every cost.** Compare both Rust
   helpers to Java's bounded queue when only a few cheapest costs matter.
   Include the opposite extreme where a full sort may be competitive.
5. **Rescoring retains excess work.** Compare the bounded Java queue in
   rewrite.rescore and partial selection in collector.rescore and
   collector.values-rescore to full Rust sorts. Field rescoring also retains
   all candidates. Keep N fixed while scaling first-pass hits and key widths.
6. **Wide disjunctions and feature scoring.** Check sparse DisMaxOf child
   scans against the Java queue. Count document and frequency pairs
   materialized by the feature callback before the first collected hit.
7. **Vector paths.** Prioritize reader identity, missing fields, visit-budget
   boundaries and eager ordinal materialization for tiny rescore windows.
   See the [vector checklist](ports.md#vector-review-order).

These are source-level findings. No new latency ratios were measured.

### Empty fuzzy reproduction

On the pinned Java jar, create one non-compound segment with an
`IndexWriterConfig` and three documents. Give each one a single indexed
`StringField("f", value, Field.Store.NO)` with values `a`, `ab`, `abc`, respectively.
Use `IndexSearcher.rewrite` and `count` on `new FuzzyQuery(new Term("f", text), edits)`.
Open that same dictionary with the loader in
[`fuzzy_pruning.rs`](../../crates/lucene-search/examples/fuzzy_pruning.rs).
Call `bench_only_fuzzy_expansion(field, &query, true)` with
`FuzzyQuery::new("f".to_owned(), text.as_bytes().to_vec()).with_max_edits(edits)`.
This invokes the production expansion routine with pruning enabled.

| Text | Edits | Java rewrite terms | Java hits | Rust expansion terms |
|---|---:|---|---:|---|
| empty | 1 | none | 0 | a |
| empty | 2 | none | 0 | a, ab |
| a | 1 | a, ab | 2 | a, ab |
| a | 2 | a, ab, abc | 3 | a, ab, abc |

With no published bottom, Java starts at negative infinity. For zero term
length the maximum boost at each positive edit distance is also negative
infinity. The null bottom term breaks the tie in favor of reducing edits.
Rust returns early and keeps the initial edit limit. Its two boost helpers give
one to the resulting non-exact matches. A lower clamp at zero preserves one.
The probe verified term selection and raw Rust boosts. Full Rust hit counts,
multiple leaves, empty indexed terms and the in-memory path remain to check.

## Run on demand

Use a full Rust history, Python 3.11+, Cargo and a clean Java Git checkout
at the revision above. Java compilation is unnecessary. The default checkout
is `target/lucene-10.6.1`. Set `LUCENE_JAVA_SRC` or pass `--java PATH` for another
location. The standalone [extractor](../../scripts/algorithm-inventory) uses
locked Tree-sitter grammars outside the engine workspace. No PR or scheduled
job runs this scan.

```sh
python3 scripts/test-check-algorithms.py
python3 scripts/check-algorithms.py --require-resolved
python3 scripts/check-algorithms.py --strict
```

The default checks integrity. Add `--require-resolved` to reject any unverified ledger row. Strict mode deliberately fails while methods
lack any decision or rows remain unverified, missing or divergent. Even a
green strict run would establish only that every method has an anchor.
Inspect branches and callers separately.

Reports appear in `target/algorithm-inventory` or `--out DIR`.

| File | Use |
|---|---|
| summary.tsv | Per-module counts in both trees |
| files.tsv | Every selected file, including files without methods, with filename hints or reverse Rust candidates |
| classes.tsv, class-gaps.tsv | Actual top-level Java declarations by module and legacy hint keys without declarations |
| routes.tsv | Validated entry points with decision IDs and classifications |
| extensions.tsv | Rust policies without an identical Java contract |
| other-enums.tsv | Explicit exclusions and their reasons |
| port-gaps.tsv | Unsupported, unnecessary and unmapped classes with inventory reasons and revisions |
| algorithm-gaps.tsv | Missing, divergent, inferior or unresolved decisions with validation plans |
| omission-signals.tsv | Textual candidates for review, including false positives |
| methods.tsv | Review queue by path and line. OPEN means no decision references it |
| syntax.tsv | Declarations, control flow, closures and macros with owner, lines and half-open byte ranges |
| parse-errors.tsv | Files whose syntax failed to parse |
| sources.tsv, anchors.tsv | Compare to [source fingerprints](sources.tsv) and [reviewed spans](anchors.tsv) |

For example, start at both sides of the search boundary.

```sh
awk -F '\t' '$5=="OPEN" && $1 ~ /^(java\/core\/src\/java\/org\/apache\/lucene\/search\/|crates\/lucene-search\/src\/)/' target/algorithm-inventory/methods.tsv
git diff --name-status 1d63ce32b -- crates
```

The scanner reads Lucene modules under `lucene/**/src/java*` (java and
numbered variants) and `src/generated`, and every `crates/*/src/**/*.rs`.
That includes embedded Rust tests, feature alternatives and Java test-support
modules. Separate test, tool, benchmark runner, build output and external
dependency trees are outside these patterns. Macros are recorded as source
sites without expansion. Anonymous Java bodies inherit enclosing names.
Control-flow counts are syntax counts, including short-circuit operators,
loops and Rust error propagation. They cannot detect every implicit dispatch,
allocation, generated method, intrinsic or data-dependent behavior. Hints
come from the existing class inventories and can be many-to-many or stale.

## Extend the audit

1. Pick a Java entry point and trace callers, branches, thresholds, data
   structures and fallbacks at the pin. Follow the Rust path independently,
   including specialized bulk, count-only, cached, concurrent and generic
   routes. Check Rust-only helpers by reversing the walk. Sample wins as well
   as losses. Follow each decision down to postings, norms or the relevant
   storage implementation.
2. Use `git blame`, `git log -S`, `git log -G` and `git show` to trace introduction,
   moves and later changes. Record commit IDs and separate documented motivation
   from inference. Say when no rationale was found. The checker validates
   ancestry and that each revision touched a cited Rust path, following
   file renames when needed. Reading the
   actual diff and checking causality remain manual.
3. Add one tab-separated row per decision with a stable unique ID. Use
   semicolon-separated `path#owner::symbol` anchors from syntax.tsv, with
   `@line` for overloads. For a missing counterpart cite the nearest dispatch
   site and explain the absence. Use comma-separated commit hashes. Keep
   evidence and outstanding validation distinct. Link the relevant decisions
   in routes.tsv, including Java overload line numbers. Check other-enums.tsv
   for new families and extend ROUTE_ENUMS when adding dispatch. Removing an
   entire guarded family, a stale link or a missing decision fails even
   during a refresh. Every decision needs a route link. A directly anchored
   method route must list every decision that cites that method.
4. Run the checker and inspect source and anchor diffs. For reviewed edits,
   update the ledger, then use `--accept-review` to record the reviewed spans
   and `--refresh` to record module snapshots. Both flags can be combined
   after inspecting both diffs. A refresh alone cannot approve changed anchors.
   Rerun the default check. Module snapshots hash paths, source bytes and
   syntax, so an added file, changed threshold or lost declaration can surface
   outside the reviewed spans.
5. For each proposed optimization compare exact IDs, scores, ordering,
   total-hit relations and exceptions against Java first. Use deterministic
   work budgets before timing. Vary width, K, leaf count, density, skew,
   duplicates, field type, deletions and cache state on both sides of each
   boundary. Replay representative real corpora and adversarial inputs.
   Follow the [performance gate](../benchmarks/perf-gate.md) for isolated,
   sequential instruction comparisons and noise handling.

| Status | Scope of the claim |
|---|---|
| exact | Same scoped rule for the stated inputs |
| equivalent | Different representation or mechanics with the stated equivalent outcome |
| optimized | Deliberate shortcut with a rationale. Speed and regression risk still require measurement |
| inferior | Identifiable extra work or worse scaling for a stated case |
| divergent | Different behavior in a demonstrated case or rule |
| extension | Extra host feature or policy with no identical Java contract |
| unverified | A material difference still needs evidence |
| missing | Counterpart absent after tracing the dispatch path |

For deeper review, use the validation column and unanchored methods
together. Start with skips and impacts, nested two-phase confirmation,
collector cutoffs and storage-specific query callbacks. Keep the remaining
module queues available as independent checks on the search-first traversal.
