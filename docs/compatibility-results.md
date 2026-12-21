# Compatibility evidence

The baseline is `f9296f058`. Java fixture and file-format checks target
Lucene 10.6.1. OpenSearch 3.9.0 bundles Lucene 10.5.1, so its stock
distribution is a separate behavioral reference. The accelerated side
explicitly requests `index.engine.accelerated=true`.

## Changes and checks

| Change | Evidence | Limits |
|---|---|---|
| #913 sparse updates | Java reads all four columns after Rust updates and merge. CheckIndex level 3 and damaged-layer tests cover integrity. | Resolving an updated field materializes its column in memory. |
| #914 term vectors | Seven mapping variants, repeated fields, insert, bulk, refresh, merge, reopen and replacement. | The writer duplicates inverted data for term vectors. |
| #915 completion | Exact, fuzzy and category-filtered suggestions with weights, merge, reopen and replacement. | Uses the supported completion formats. Arbitrary codecs remain outside the writer contract. |
| #916 deletes | Java and Rust compare six sets of surviving IDs, including point, doc-values, phrase, wildcard and cutoff cases. | Search predicates can open additional segment readers. |
| #917 syntax | Parser fixtures and a direct Java probe for escapes, fuzzy edits, wildcards and per-field analysis. | Use the classic parser for strict syntax and date ranges. The search helper keeps its permissive wildcard default. |
| #918 inventory | Four outstanding classes implemented. All 32 jar inventories checked, including a negative test for deferred entries. | Inventory membership does not establish every method's behavior. |
| #919 plugin coverage | Three restored index-sort cases passed three iterations each. Lucene HNSW mappings compared with stock. | One Java-only merge fault injector still bypasses the native path. |
| #920 deployment race | Harness tests require a distinct failed duplicate task for the same worker and model, a winning task, retry and prediction. | A generic 500 still fails. |
| Readers | Compare metadata, 80 direct top-k searches, a masked search and early termination with Java. Run 240 query-level filtered and control cases separately. | Bounded searches can scan raw values on optional backends. No visited-count API. |
| Parent fields | Compare field registration and import with FieldInfos.FieldNumbers.verifyParentFieldName. Test matching, missing and conflicting names. | The Rust writer configures its parent field after open. |

## Sparse update integrity after #924

Lucene 10.6.1 rejects an absent `.dvs` at open and reports checksum
damage in `checkIntegrity`. Rust now checks both at open because resolving
an overlay replaces the original bytes. The overlay fixture tests cover
missing files, unlisted generation files, corrupt checksums and mismatched
data or skip-index versions with valid checksums. Java reads all four
columns after Rust updates and merges the two 12-document segments.

OpenSearch 3.9.0 uses Lucene 10.5.1 and cannot exercise the 10.6 overlay
format. A separate stock comparison checked late mappings before and
after replacement and deletion, then after flush and merge. The stored
and doc-values-only variants covered existence, field retrieval, ranges
and terms buckets across 11 field types where applicable.

## Stored fields and date histograms after #925

Java Lucene 10.6.1 read Rust-written stored fields in both compression
modes with signed long limits and binary payloads of 262,145 and 524,289
bytes. On stock and accelerated OpenSearch 3.9.0, seven documents per
codec retained their stored values across force merge.

On the baseline, 45 of 60 extended-date histogram requests differed from
stock. Region time zones could use a 1970 offset for ancient dates or a
single winter offset for future dates. The reader now uses the earliest
offset before recorded history and looks up recurring rules in a matching
400-year Gregorian cycle for dates beyond the time library's upper limit.
The correction applies to zone lookups and transition instants. Bucket
keys stay on the original timeline.

The rebuilt plugin matched stock on those 60 requests, 60 more around
year 10021 transitions, 60 with fixed intervals from 7 to 30,000 days,
and two 167-request runs using default date
parsing and explicit epoch milliseconds. The runs included fixed and
calendar intervals in UTC, New York, Lord Howe and Kathmandu. Historical
offsets still depend on the time-zone database installed on each side.

## Segment reporting after #926

After replacements, deletes and a merge, the accelerated primary reported
16 live documents and no deletions in `_segments`. Stock and both nodes'
index statistics reported six live documents and ten retained deletions.
`EngineAccess.segmentInfo` now takes counts from the leaf that applies soft
deletes. The external reader takes precedence over the internal reader,
and the commit supplies counts for segments present only in the commit.

`compare_segment_counts.py` checks both segment APIs, index statistics,
live hits and two point-in-time snapshots against stock OpenSearch 3.9.0.
The derived `testSegments` checks counts by segment. Lucene 10.6.1's
`GenTestFrameworkSoftDeletes` supplies 1,045 reader snapshots for the
separate Rust soft-delete comparison.

## Baseline reconciliation

Number the 65 rows from zero in the output of
`git grep -F '**partial**' f9296f058 -- docs/parity` in file order.
The table records which tests or limits apply. A reference to an existing
suite describes its coverage. It does not imply that every variation
was compared on a live cluster in this pass.

| Rows | Area | Disposition |
|---|---|---|
| 0–1 | Analysis | Streaming synonym rules, keep-original flags and n-grams have analysis_synonym_fixtures and ngram tests. The convenience analyzer supports a narrower set of rules. |
| 2–5 | Codecs and suggestions | Direct monotonic reads and floor lookup, term-vector chunks, WFST and wildcard intersection have round-trip or Java fixtures. Java bounds helpers, block sharing, compression ratio, ranked traversal and intersection start/suffix optimizations differ. |
| 6 | Grouping | Binary keys and custom long and byte comparators now have grouping tests over four Java segments. See the sort follow-up below. |
| 7–11 | Writer | Document, norms, points, directory tracking and postings paths have flush and merge tests. Java producer lifetimes, IOContext, panic recovery and adapter memory differ. |
| 12 | Blocks | Parent name validation now precedes copies. The pre-10 sorted-block exemption and constructor timing remain different. |
| 13–14 | k-NN | check-knn-plugin.py and the MMR cases in check-neural-plugin.py cover supported routes. Other scoring scripts can use Java. Cross-cluster MMR remains unverified. |
| 15 | Monitor | monitor_fixtures and facade cover batch matching. Partitioned matching replaces the separate parallel matcher type. |
| 16–20 | Neural | check-hybrid.py, check-sparse-plugin.py and check-neural-plugin.py cover hybrid, stats, neural queries, reranking and semantic fields. Model and processor support is limited to the plugin matrix. |
| 21–25 | Scripts | The IR, allowlisted methods, lookups, time zones and expressions have a restricted execution subset. Region zones, formatters, source and special lookups require Java where available. |
| 26–32 | Query scripts | Score, filter, sort, aggregation, terms-set, interval and similarity contexts use native eligibility checks. Nested and string sorts, some score readers and unsupported aggregations stay in Java. |
| 33–38 | Other scripts | Ingest, grouping and metric contexts have context-specific tests. Memory limits, constant folding and error details can differ from the JVM. |
| 39–43 | Collection | Sort and aggregation fast paths cover subsets of orders and types. See terminate_after_fixtures and the REST matrix for thresholds. Breaker accounting and some date resolutions differ. |
| 44–49 | Collapse, facets and highlighting | Collapse keys and facet associations are limited. Range counts, passage scoring, offsets and sentence breaks have fixtures. Java locale tailoring and all offset strategies are not covered. |
| 50–53 | Scoring and cache | Searcher, matches and explanation fixtures cover common similarities, fuzzy and multi-phrase matches. Production caches follow segment cores. Standalone caches need explicit invalidation. Named clauses and negative Indri scores have limited coverage. |
| 54–58 | Queries | Boolean, span, multi-valued doc-values and parser fixtures cover query results. Rewrite shape, span transport and selector or multi-key optimizations differ. See #917. |
| 59–63 | Readers | CheckIndex corruption cases, direct vectors, cache lifecycle and reopen tests. DirectoryReader already retries via find_segments_file. Merge wrappers that transform values and global skipper helpers remain limited. |
| 64 | Store | Mock directory tests cover durability and injected failures. The full Java test framework is outside the production API. |

## Fallbacks

Use [the feature matrix](feature-matrix.md) for routing and
[plugin parity](plugin-parity.md) for individual suites. Query rewrites,
phrase gaps, vector existence, scoring scripts, scrolls, approximate
post-filters, sort keys and aggregation shapes can delegate to OpenSearch.
Compare values and errors on the stock node when testing those routes.
An acceleration counter alone cannot establish correctness.

For global ordinals the stock and accelerated nodes returned five identical
buckets of 18 documents across three segments. Stock reported 168 bytes of
fielddata and the accelerated node reported zero. The existing exception in
`opensearch-plugin/e2e/yaml-known-differences.txt` covers that allocation
difference. The plugin does not synthesize a JVM allocation.

## Sort follow-up

Starting from `a58af35c6`, compare both grouping passes with Java Lucene
10.6.1. Use the four segments in `fixtures/data/function/index`, group by
`k`, and order both groups and their hits by the tested key then document ID.
Request five groups with four hits each. The cases in `grouping_fixtures.rs`
cover missing and empty bytes, both directions, an absent field, a wrong
column type and the two comparator sources from `GenSortVal.java`.

Run `python3 opensearch-plugin/e2e/compare_sort_modes.py STOCK_URL PLUGIN_URL`
on dedicated OpenSearch 3.9.0 nodes. Each mode checks 408 combinations of
field, direction, reduction, missing order, collapse and refresh or merge.
Uncollapsed cases request a second page when the first succeeds.

On the baseline, 57 cases differed even with `index.search.approximation.exact=false`.
Stock can skip documents using an individual point when the sort key is
the sum, average or median of several values. Its iterator can also throw
`unsupported_operation_exception`. With the setting off, ordinary top-hit
requests use stock collection for these leading sorts. All 408 comparisons
matched, including 44 errors. The default exact path matched all 408
doc-values-only controls without errors. The controls disable indexing
on the three numeric sort fields on stock, preserving their doc values.
