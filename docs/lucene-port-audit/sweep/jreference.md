# Java query contracts, rescoring and reader management

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="jreference-point-metadata"></a>
## Point metadata

Java exposes field, dimensions and width, checks class and shape, compares a cached packed hash then actual values. Rust stores sorted deduplicated vectors and hashes the full query.

A fresh structural hash can revisit every packed byte. Java precomputes the packed part.

**Compared paths** · PointInSetQuery.java:510–543 and extended_query.rs:1343–1391, query/partial.rs:103

**Commits** · `b1446c567`, `f30361fa8`, `3f59e1f06`

- PointInSetQuery.java L510 (`java/core/src/java/org/apache/lucene/search/PointInSetQuery.java#L510`) · M21017, M21018, M21019, M21020, M21021, M21022

<a id="jreference-point-display"></a>
## Point display

Java iterates with reusable scratch and an abstract renderer and returns a cached byte estimate. Rust exposes owned byte vectors and debug formatting.

A byte dump differs from type-specific rendering. Payload estimates omit vector headers and per-point allocation.

**Compared paths** · PointInSetQuery.java:545–584 and extended_query.rs:1343–1391,233

**Commits** · `b1446c567`, `f30361fa8`

- PointInSetQuery.java L545 (`java/core/src/java/org/apache/lucene/search/PointInSetQuery.java#L545`) · M21023, M21024, M21025

<a id="jreference-positive-filter"></a>
## Positive filter

Both forward strictly positive scores. Java wraps the scorer to share scores. Rust receives scores directly, upgrades no-score modes and forwards the inner threshold.

Zero, negative and NaN fail. Scoreless inner consumers can still require scoring for filtering.

**Compared paths** · PositiveScoresOnlyCollector.java:28–52 and collectors.rs:208–248

**Commits** · `c0ac74bf5`

- PositiveScoresOnlyCollector.java L28 (`java/core/src/java/org/apache/lucene/search/PositiveScoresOnlyCollector.java#L28`) · M21071, M21072, M21073, M21074

<a id="jreference-prefix-shape"></a>
## Prefix shape

Java constructs a deterministic byte chain and accepting suffix loop. Rust constructs literal byte tokens with a trailing wildcard and disables UTF-8 matching. Blended dispatch delegates to the ordinary prefix builder.

Linear setup in prefix bytes. Short prefixes can expose large dictionaries. Wildcard characters inside the prefix remain literal.

**Compared paths** · PrefixQuery.java:32–58 and query.rs:129–144, codecs/wildcard.rs:137–144, exec/extended.rs:2674–2692

**Commits** · `2988c4e2d`, `2c2c56f54`, `956084f52`

- PrefixQuery.java L32 (`java/core/src/java/org/apache/lucene/search/PrefixQuery.java#L32`) · M21075, M21076, M21077

<a id="jreference-prefix-identity"></a>
## Prefix identity

Java returns the term, renders a star suffix and checks superclass and term identity. Rust stores field and bytes and renders a qualified star form. An extended wrapper adds rewrite policy to structural hashing.

Text rendering cannot substitute for arbitrary byte comparison.

**Compared paths** · PrefixQuery.java:61–100 and query.rs:129–144, explain.rs:476, query/partial.rs:118–121

**Commits** · `2988c4e2d`, `3f59e1f06`

- PrefixQuery.java L61 (`java/core/src/java/org/apache/lucene/search/PrefixQuery.java#L61`) · M21078, M21079, M21080, M21081

<a id="jreference-query-protocol"></a>
## Query protocol

Java declares rendering and visitation, defaults to identity rewrite and rejects missing weight creation. Rust distributes duties across enum dispatch, rewriting, description and scorer construction. Unchanged leaves survive rewrite.

Execution does not ensure visitor or explanation coverage. Some variants need reader-specific rewriting.

**Compared paths** · Query.java:51–93 and query.rs:742–877, exec/build.rs:260–363, query_visitor.rs:171–222, explain.rs:370–478

**Commits** · `774c47c43`, `01ac19e45`, `ac04e49f8`

- Query.java L51 (`java/core/src/java/org/apache/lucene/search/Query.java#L51`) · M21082, M21083, M21084, M21085, M21086

<a id="jreference-query-identity"></a>
## Query identity

Java supplies class checks and a cached class-name hash. Rust uses variant-specific equality and structural fingerprints to narrow candidate comparisons. Matching buckets require actual equality.

Hash values are implementation-specific. Clause multiplicity and floating-point identity have separate rules.

**Compared paths** · Query.java:106–140 and query/equality.rs:15–106, query/partial.rs:13–65

**Commits** · `3f59e1f06`

- Query.java L106 (`java/core/src/java/org/apache/lucene/search/Query.java#L106`) · M21087, M21088, M21089, M21090

<a id="jreference-query-rescore"></a>
## Query rescore

Both process candidates by id, bind the second pass once, advance within leaves, combine with a match flag, select N and sort by score then id. Rust groups local ids and requests scores at them. Java clones the reference array. Rust clones owned hit records.

Final ordering is bounded but first-pass sorting covers all candidates. Rust updates independent hit records.

**Compared paths** · QueryRescorer.java:36–128 and rescorer.rs:91–202, index_searcher.rs:1013–1063

**Commits** · `b50ad70cb`, `db6423472`

- QueryRescorer.java L36 (`java/core/src/java/org/apache/lucene/search/QueryRescorer.java#L36`) · M21094, M21095, M21096

<a id="jreference-query-rescore-detail"></a>
## Query rescore detail

Both weighted helpers combine in double precision and return a float, preserving first pass on a miss. Java explains the inner query. Rust uses a separate second_pass lookup then wraps a numeric score or miss.

Targeted scoring and explanation have different work profiles. Second-pass detail is shallower in the Rust helper.

**Compared paths** · QueryRescorer.java:130–179 and rescorer.rs:126–158,205–230

**Commits** · `b50ad70cb`, `db6423472`

- QueryRescorer.java L130 (`java/core/src/java/org/apache/lucene/search/QueryRescorer.java#L130`) · M21097, M21098, M21099

<a id="jreference-visitor-hooks"></a>
## Visitor hooks

Both default to accepting fields, ignoring explicit terms and leaves and sending pattern events to the leaf hook. Prohibited children use the empty visitor. Rust also supports a replacement visitor and a subtree hook.

The Rust matcher argument and Java supplier differ in construction timing. Empty visitation suppresses field callbacks.

**Compared paths** · QueryVisitor.java:39–85,104 and query_visitor.rs:171–212

**Commits** · `01ac19e45`, `774c47c43`

- QueryVisitor.java L39 (`java/core/src/java/org/apache/lucene/search/QueryVisitor.java#L39`) · M21100, M21101, M21102, M21103, M21104, M21107

<a id="jreference-term-set"></a>
## Term set

Java adds explicit terms to the caller’s set. Rust clones terms into an ordered BTreeSet for deterministic deduplication.

Memory depends on distinct term bytes. Repeated occurrences can incur clone work. Neither default collector expands arbitrary patterns here.

**Compared paths** · QueryVisitor.java:92–99 and query_visitor.rs:215–222,733

**Commits** · `01ac19e45`

- QueryVisitor.java L92 (`java/core/src/java/org/apache/lucene/search/QueryVisitor.java#L92`) · M21105, M21106

<a id="jreference-range-stream"></a>
## Range stream

Java requires a nonempty half-open interval, advances a cursor for callbacks, computes counts by subtraction and caps array output by capacity using unsigned arithmetic. Rust exposes range, hit-count and batch callbacks. The producer owns progress.

No standalone stream with the same partial-consumption API was found. Rust’s default range callback walks every id. A specialized collector can count a run directly.

**Compared paths** · RangeDocIdStream.java:27–76 and collector.rs:192–229, exec/mod.rs:191, exec/bulk.rs:1075

**Commits** · `482574045`, `7867edc49`

- RangeDocIdStream.java L27 (`java/core/src/java/org/apache/lucene/search/RangeDocIdStream.java#L27`) · M21108, M21109, M21110, M21111, M21112

<a id="jreference-reference-ownership"></a>
## Reference ownership

Java uses a volatile reference and retries failed increments, rejecting external reference-count damage. Rust clones an Arc under a read lock. Dropping a handle replaces explicit decrement. A write lock publishes replacements and refuses a closed slot.

Both keep acquired snapshots alive. The Rust read lock adds synchronization per acquire but prevents externally mismatched refcount operations.

**Compared paths** · ReferenceManager.java:47–116,145,262 and reference_manager.rs:63–132

**Commits** · `387fac0d5`

- ReferenceManager.java L47 (`java/core/src/java/org/apache/lucene/search/ReferenceManager.java#L47`) · M21113, M21114, M21115, M21116, M21117, M21118, M21120, M21126

<a id="jreference-reference-close"></a>
## Reference close

Java’s synchronized close checks, swaps to null and invokes afterClose. Rust uses an empty current slot and an after_close hook, returning early for sequential repeat closes.

Rust’s initial read and later write are separate. Thread-safe individual operations alone do not establish the same concurrent-close contract.

**Compared paths** · ReferenceManager.java:133–152 and reference_manager.rs:119–132,205–219

**Commits** · `387fac0d5`

- ReferenceManager.java L133 (`java/core/src/java/org/apache/lucene/search/ReferenceManager.java#L133`) · M21119, M21121

<a id="jreference-refresh"></a>
## Refresh

Both offer immediate lock attempt and blocking refresh. Lock acquisition does not imply replacement. Both retain the current snapshot across refresh and call a hook on normal completion. Rust rejects returning an identical Arc as replacement.

Java’s lock is reentrant. Rust holds a mutex during callbacks. Callback failures and nested refresh need separate consideration.

**Compared paths** · ReferenceManager.java:154–252 and reference_manager.rs:141–203

**Commits** · `387fac0d5`

- ReferenceManager.java L154 (`java/core/src/java/org/apache/lucene/search/ReferenceManager.java#L154`) · M21122, M21123, M21124, M21125

<a id="jreference-listener-order"></a>
## Listener order

Java uses copy-on-write iteration. Rust clones a vector of listener Arcs separately for before and after and removes by pointer. Callbacks execute outside the listener-list lock.

O(listener count) snapshot work per phase. Changes can affect the next snapshot. Repeated registration complicates removal.

**Compared paths** · ReferenceManager.java:267–305 and reference_manager.rs:58–61,134–165,218–237

**Commits** · `387fac0d5`

- ReferenceManager.java L267 (`java/core/src/java/org/apache/lucene/search/ReferenceManager.java#L267`) · M21127, M21128, M21129, M21130, M21131, M21132

<a id="jreference-commit-choice"></a>
## Commit choice

The default supplier requests no specific commit. Rust uses optional SegmentInfos where Java returns nullable IndexCommit.

Actual reopening belongs to the manager. This policy hook reads no index data.

**Compared paths** · RefreshCommitSupplier.java:36–38 and reference_manager.rs:270–283

**Commits** · `387fac0d5`

- RefreshCommitSupplier.java L36 (`java/core/src/java/org/apache/lucene/search/RefreshCommitSupplier.java#L36`) · M21133

<a id="jreference-regexp-options"></a>
## Regexp options

Java overloads configure syntax and match flags, provider, determinization budget, rewrite and optional determinization. Rust stores pattern text and syntax flags with ALL by default and uses an extended wrapper for rewrite.

Provider resolution and work limits do not map one-for-one. Flags must reach the compiler used by each route.

**Compared paths** · RegexpQuery.java:56–183 and query.rs:313–344, exec/extended.rs:2458–2465,2674–2690

**Commits** · `61e3308b4`, `8c7c2c6eb`, `b1446c567`

- RegexpQuery.java L56 (`java/core/src/java/org/apache/lucene/search/RegexpQuery.java#L56`) · M21134, M21135, M21136, M21137, M21138, M21139, M21140

<a id="jreference-regexp-compilation"></a>
## Regexp compilation

Java builds an automaton and optionally determinizes under the caller’s limit. Rust compiles on demand from stored flags with lazy or specialized codec paths. Descriptions show slash-delimited text.

Equivalent display does not prove identical options. Cost depends on expression shape.

**Compared paths** · RegexpQuery.java:185–214 and query.rs:330–344, codecs/regexp.rs:333–371,471–495, explain.rs:478

**Commits** · `61e3308b4`, `eb76a889c`

- RegexpQuery.java L185 (`java/core/src/java/org/apache/lucene/search/RegexpQuery.java#L185`) · M21141, M21142, M21143

