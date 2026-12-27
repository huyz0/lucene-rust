# Live segments and in-memory terms

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="omlive-live_contract_test"></a>
## Live contract test

Reversed terms and invalid docs must fail. Harness varies corpus, fields, norms and positions over 20 builds.

Static review only.

**Compared paths** · live_segment/tests.rs:258–308 and IndexWriter.java:567–591

**Commits** · `3be66526f`

- tests.rs L258 (`crates/lucene-search/src/live_segment/tests.rs#L258`) · M78108, M78109

<a id="omlive-live_mix_test"></a>
## Live mix test

Chunk commits provide reference for mixed live hits with common average. Remove positions and norms. Reject invalid deletes and contradictory norms.

700 and 400 docs.

**Compared paths** · live_segment/tests.rs:311–438 and BM25Similarity.java:101–108

**Commits** · `3be66526f`

- tests.rs L311 (`crates/lucene-search/src/live_segment/tests.rs#L311`) · M78110, M78111, M78112, M78113

<a id="omlive-live_writer_test"></a>
## Live writer test

Compare concurrent buffer to committed index after term deletion. Check terms, positions and prefix refusal on live_request.

One buffer.

**Compared paths** · live_segment/tests.rs:443–544 and IndexWriter.java:581–591

**Commits** · `30a08ab4d`

- tests.rs L443 (`crates/lucene-search/src/live_segment/tests.rs#L443`) · M78114, M78115, M78116

<a id="omlive-live_columns_test"></a>
## Live columns test

Column and point filters omit postings, term adapter refused. Fixed vector hits request no points. Deletion bits retain dictionary. Tagged fixture provides unpositioned field.

Request checks only for filters.

**Compared paths** · live_segment/tests.rs:550–639 and IndexWriter.java:581–591

**Commits** · `42eb242fe`, `91026a552`, `94233c545`

- tests.rs L550 (`crates/lucene-search/src/live_segment/tests.rs#L550`) · M78117, M78118, M78119, M78120

<a id="omlive-live_positions_test"></a>
## Live positions test

Missing near component short circuits, OR probes all branches. Two-leaf prefix fixture asserts eight terms, three hits and absent-field count.

Prefix extension.

**Compared paths** · live_segment/tests.rs:642–723 and MultiPhraseQuery.java and SpanNearQuery.java

**Commits** · `94233c545`

- tests.rs L642 (`crates/lucene-search/src/live_segment/tests.rs#L642`) · M78121, M78122

<a id="omlive-live_stats_test"></a>
## Live stats test

Override statistics from surviving docs with explicit frequencies in nested queries. Compare full and top-five results to compacted reference.

Two parts, periodic deletion.

**Compared paths** · live_segment/tests.rs:728–880 and IndexSearcher.java:1142–1157

**Commits** · `92242ec6c`

- tests.rs L728 (`crates/lucene-search/src/live_segment/tests.rs#L728`) · M78123, M78124, M78125, M78126

<a id="omlive-live_skip_test"></a>
## Live skip test

Compare sparse columns with skip indexes on appended lean and committed readers for existence, range and first five string and numeric IDs.

5000 docs. No timings.

**Compared paths** · live_segment/tests.rs:885–987 and IndexWriter.java:581–591

**Commits** · `79bfc3867`

- tests.rs L885 (`crates/lucene-search/src/live_segment/tests.rs#L885`) · M78127

<a id="omlive-live_make"></a>
## Live make

Rust builds query-specific codec view. Check doc bounds and norms, count distinct encoded docs with temporary maxDoc bitmap, write impacts and reopen shared dictionary. Restore caller totals and mask deletions.

Supplied postings plus bitmap per nonempty field and dense norms. Java flushes threads.

**Compared paths** · live_segment.rs:35–277 and IndexWriter.java:567–610

**Commits** · `3be66526f`, `30a08ab4d`, `92242ec6c`

- live_segment.rs L35 (`crates/lucene-search/src/live_segment.rs#L35`) · M78128, M78129

<a id="omlive-live_access"></a>
## Live access

Expose maxDoc, live bits and full stats even without encoded terms. Transfer dictionary and postings while converting statistics. Capacity counts posting and norm buffers only.

Transfer omits norms and deletion state by design.

**Compared paths** · live_segment.rs:280–330 and IndexSearcher.java:1157–1178

**Commits** · `3be66526f`, `fbccf238c`

- live_segment.rs L280 (`crates/lucene-search/src/live_segment.rs#L280`) · M78130, M78131, M78132, M78133, M78134, M78135

<a id="omlive-live_inputs"></a>
## Live inputs

Open nonempty inputs and borrow with base, live mask and termless totals. Norm views use provided shared average or local totals.

No reader, points or cache attached.

**Compared paths** · live_segment.rs:337–416 and BM25Similarity.java:106–108

**Commits** · `3be66526f`, `92242ec6c`

- live_segment.rs L337 (`crates/lucene-search/src/live_segment.rs#L337`) · M78136, M78137, M78138, M78139

<a id="omlive-mem_lookup"></a>
## Mem lookup

Binary term lookup, skip empty fields. Check DV type, collect matching values by field number, sort longs and borrow binary slices. Sorted set already ordered by BTreeSet.

Reader field lookup binary. DV gather scans document.

**Compared paths** · memory/leaf.rs:71–127 and MemoryIndex.java:1551–1585,1666–1691

**Commits** · `17879c70d`

- leaf.rs L71 (`crates/lucene-search/src/memory/leaf.rs#L71`) · M78246, M78247, M78248, M78249, M78250

<a id="omlive-mem_matches"></a>
## Mem matches

One positioned doc. Resolve term occurrences by binary search. Compile predicate for present field and collect matching term copies, fuzzy delegates in memory and remaining fallback goes through codec.

Expansion cost follows full field and accepted bytes.

**Compared paths** · memory/leaf.rs:131–206 and MemoryIndex.java:1770–1817 and AbstractMultiTermQueryConstantScoreWrapper.java:203–212

**Commits** · `17879c70d`

- leaf.rs L131 (`crates/lucene-search/src/memory/leaf.rs#L131`) · M78251, M78252, M78253, M78254, M78255, M78256

<a id="omlive-mem_terms"></a>
## Mem terms

One doc per term, sum DF equals size, total frequency sums postings. Positions and frequencies always available. Offsets from field options and payloads from observed data.

Only nonempty fields exposed.

**Compared paths** · memory/leaf.rs:219–253 and MemoryIndex.java:1770–1817

**Commits** · `17879c70d`

- leaf.rs L219 (`crates/lucene-search/src/memory/leaf.rs#L219`) · M78257, M78258, M78259, M78260, M78261, M78262, M78263, M78264, M78265

<a id="omlive-mem_enum"></a>
## Mem enum

Bounded next, binary exact and ceiling seek with insertion point, DF one and TTF from posting. Save ordinal and restore by checked index like Java OrdTermState.

Undefined positions can give Rust errors. Postings outside current queue.

**Compared paths** · memory/leaf.rs:266–320,336–365 and MemoryIndex.java:1831–1940

**Commits** · `17879c70d`, `d9611e379`

- leaf.rs L266 (`crates/lucene-search/src/memory/leaf.rs#L266`) · M78266, M78267, M78268, M78269, M78270, M78271, M78272, M78273, M78275, M78276, M78277, M78278

<a id="omlive-mem_single"></a>
## Mem single

OneDoc starts at minus one, maps positive IDs to exhaustion. Single values need no rewind. Sorted ord zero, borrowed binary and owned lookup copy.

Compare valid doc and ordinal only.

**Compared paths** · memory/leaf.rs:379–478 and MemoryIndex.java:1340–1359,1407–1486

**Commits** · `17879c70d`

- leaf.rs L379 (`crates/lucene-search/src/memory/leaf.rs#L379`) · M78279, M78280, M78281, M78282, M78283, M78284, M78285, M78286, M78287, M78288, M78289, M78290

<a id="omlive-mem_many"></a>
## Mem many

Reset value indices on exact advance. Numeric count converted to i32, sequential values with explicit exhaustion error.

O(1) per value after setup.

**Compared paths** · memory/leaf.rs:489–520 and MemoryIndex.java:1363–1406,1487–1539

**Commits** · `17879c70d`

- leaf.rs L489 (`crates/lucene-search/src/memory/leaf.rs#L489`) · M78291, M78292, M78293, M78294

