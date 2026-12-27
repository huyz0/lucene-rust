# Inventory and resumption guide

**Continuing review** · [Current coverage](sweep/README.md) · [Additional findings](sweep/findings.md). The counts below preserve the original sweep. Use the SQLite views `sweep_remaining` and `all_findings` for current totals.

[Overview](README.md) · [Review queue](queue.md) · [Module detail](modules.md) · [Validation record](validation.txt)

## Evidence model

Use the stable review ID when proposing a correction. The [findings](findings.tsv) contain the trigger and proof, challenge and boundary, history interpretation, next step and reviewers. [Other comparisons](comparisons.tsv) include scope-only rows as well as aligned and adapted algorithms. [Evidence](evidence.tsv) expands shorthand into file names and lines with excerpts. The Rust short form starts with the crate suffix. Java uses a class basename, resolved to its actual module and source path in the evidence table. The line is a starting point for reading the surrounding branch.

Reviewers were independent code-reading agents. `search_challenge` examined search routing and counterexamples, `index_review` examined index, storage, codecs and tools, and `analysis_review` examined analysis and specialized modules. They also challenged one another's cases. A review can confirm a branch or resource bound without establishing production exposure. The source trace, limiting cases and suggested discriminating input are the saved rationale. Only changes backed by history or explicit comments are treated as stated motives. A commit may provide nearby context without explaining the precise decision. Read the [revision table](history.tsv) and [verified paths](history-links.tsv) together. WT denotes working tree context. The old directory layout grouped several modules under search or util. Some founding commits reference 10.5.0. The comparison baseline remains the pinned 10.6.1 checkout. The version policy (`docs/lucene-port-anchor.md#L11`) also documents host-dependent behavior and separate index-format defaults. Check that policy before treating a deployed difference as a defect.

## Scope and provenance

- Fingerprints (local inventory) use SHA-256 on actual file bytes. Resolve `java/` under the sibling `lucene-rust/target/lucene-10.6.1/lucene/` and `crates/` under the sibling `lucene-rust/`. The local patch is relative to Rust HEAD and covers selected source files. Keep the original checkout or a separate copy at these revisions for future verification.
- The repository's prebuilt source parser read Java files in Lucene module src/java, numbered Java and generated roots, plus Rust files in crates/*/src. All syntax (local inventory) includes 457,071 records and 193,294 branches. No files reported parse errors. Macros are inventoried without expansion. Configuration choices, generated build output, JNI behavior and runtime dispatch are not proven by a syntax tree.
- [Outside source roots](outside.tsv) lists 1,945 Java tests and three Java tools, plus 561 Rust test paths, 230 benchmark or example paths and 20 other Rust files under crates. These have fingerprints only. The product inventory includes 458 Rust paths marked as test or example by name. Inline test functions and mixed files may remain under their parent role. Repository scripts, dependencies, data assets and consumer projects are outside the comparison.
- Thirty crates have reverse class hints. Seventeen crates without such hints are separated as extensions or integrations, and search-integration is test infrastructure. Some extensions have cited boundary behavior, such as the direct Arrow reader. Faiss targets a later Lucene baseline. The crate documentation (`crates/lucene-faiss/src/lib.rs#L2`) and port anchor (`docs/lucene-port-anchor.md#L10`) explain this distinction. Spatial4j is mixed and has a pinned prefix-tree comparison. No end-to-end OpenSearch, external library or Rust-only extension parity is claimed.
- The original algorithm inventory is an input. Class hints (local inventory) contain 3,089 marked ported, 602 marked not-needed, 14 marked not-supported and 42 without a hint. The 14 include Thai, collation and flexible parser classes. Port gap reasons (local inventory), 634 textual signals (local inventory), prior algorithm rows (local inventory), extensions (local inventory) and routes (local inventory) are inherited context. They do not constitute new confirmed findings. Prefix-free labels in source/summary.tsv (local inventory) and source/methods.tsv (local inventory) refer to that older ledger.
- The fresh scan found drift against the repository ledger (local inventory) in lucene-search. Four direct_terms.rs anchors moved and the windows body fingerprint changed. The archived comparison [S16](comparisons.md#s16) uses the current local code. The scanner records this discrepancy without approving the old ledger or modifying it.

## Continue the sweep

1. Select a row in [units.tsv](units.tsv) or a finding in [queue.md](queue.md). Open [file coverage](file-coverage.tsv) and [method coverage](coverage.tsv). Key M numbers identify declarations in this snapshot only. Keep the file digest, symbol and source span when porting a note forward.
2. [Pair hints](pair-hints.tsv) start from the repository's declared file candidates and compare the last symbol component case-insensitively after removing underscores. Of 43,177 Java declarations, 8,670 have one matching Rust name, 4,075 have several, 23,993 have a file only and 6,439 lack a candidate. All are unverified. Overloads, constructors, trait methods, split modules and fused loops require manual tracing. The Rust queue also contains unmatched code.
3. Read the Java caller, contract, hot path, fallbacks and guard thresholds. Trace ordinary and specialized Rust entry points through their consumers. Vary document count, term count, values per doc, density, segment count, deletes, score mode, cache temperature and concurrency independently. Include a case favorable to each implementation.
4. Check the commit diff and comments for motivation. Record unknown motives as unknown. Ask a separate reviewer to attempt to disprove the trace before promoting a finding. Preserve reviewer identity, caveats, expected observable difference and a minimal input. Store follow-up work in a new snapshot if product files changed.
5. Use the SQLite inventory (local inventory) in read-only mode. The view `queue` selects methods without a citation. Review `coverage` as well for incomplete methods with a cited line. Example queries follow.

```sql
SELECT id,priority,title,reviewers FROM findings ORDER BY priority,id;
SELECT * FROM evidence WHERE id IN ('S25','S36');
SELECT unit,open_methods,"next" FROM units ORDER BY open_methods DESC;
SELECT path,line,symbol FROM queue WHERE unit='java/core'
  AND path LIKE '%/search/%' ORDER BY path,line LIMIT 50;
SELECT * FROM pair_hints WHERE java_key='M00001';
SELECT * FROM history_links WHERE id='PHR01';
SELECT * FROM unsupported;
```

## Reproduce or verify

Run `python3 tools/validate.py` from the audit directory for a read-only verification of the published inventory against this checkout. The snapshot helper (local inventory) uses the existing repository parser and pins. The publisher (local inventory) builds the database and renders the review tables from the local review inputs under `reviews/` and raw inventory. These are regeneration tools for the pinned state. Run them only in a disposable sibling copy with unchanged inputs, in the order snapshot, publish, validate. They overwrite the generated audit outputs. The original Java and Rust source trees are only read. Validation checks structural consistency, reviewer metadata and source integrity. It does not execute Lucene or establish result equivalence.

**Preserve the continuation.** The original publisher rebuilds the SQLite file from the initial review only. Run it in a separate disposable copy. New review records live in the sweep directory and in the additional SQLite tables. The original validation script checks the pinned baseline. See the [continuation validation record](sweep/validation.txt) for the new tables.
