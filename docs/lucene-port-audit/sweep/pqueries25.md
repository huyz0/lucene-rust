# Frequent terms and span proximity

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries25-frequent-heap"></a>
## Frequent heap

Use strict improvement for overflow, least-first pop into OR and no local clause ceiling.

EX483 covers collection before bounded selection.

**Compared paths** · SpanMultiTermQueryWrapper.java:306–356 PriorityQueue.java:203–213 and spans/frequent_terms.rs:60–130 and java_priority_queue.spans/rs.rs:86–102

**Commits** · `847767c22`

- SpanMultiTermQueryWrapper.java L306 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanMultiTermQueryWrapper.java#L306`) · M33871, M33872, M33873, M33874, M33875, M33876, M33877, M33878

<a id="pqueries25-frequent-object"></a>
## Frequent object

Size plus comparator identity in equality.

Function address comparison differs from arbitrary comparator equality. No corresponding Hash impl here.

**Compared paths** · SpanMultiTermQueryWrapper.java:358–369 and spans/frequent_terms.rs:131–139

**Commits** · `847767c22`

- SpanMultiTermQueryWrapper.java L358 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanMultiTermQueryWrapper.java#L358`) · M33879, M33880

<a id="pqueries25-near-builder"></a>
## Near builder

Pass ordered flag, slop and child vector directly, constructing gaps explicitly.

EX484 covers missing builder guard. No separate builder field constraint.

**Compared paths** · SpanNearQuery.java:57–99 and spans/mod.rs:1999–2007,2097–2104

**Commits** · `3d126e452`

- SpanNearQuery.java L57 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanNearQuery.java#L57`) · M33881, M33882, M33883, M33884, M33885, M33886, M33887

<a id="pqueries25-near-fields"></a>
## Near fields

Validate named fields and preserve clause order, slop and ordering for display and execution.

EX169 covers field projection through a leading fieldless child.

**Compared paths** · SpanNearQuery.java:119–171 and spans/mod.rs:1932–1942,2000–2007,2124–2127,2293–2309,2384–2398

**Commits** · `4f1a01cc0`

- SpanNearQuery.java L119 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanNearQuery.java#L119`) · M33888, M33889, M33890, M33891, M33892, M33893

<a id="pqueries25-near-weight"></a>
## Near weight

Gather terms recursively for similarity and select field norms with scoring. Use combined near cursor.

Java checks every child for caching. No equivalent per-node cache decision here.

**Compared paths** · SpanNearQuery.java:173–208,235–252 and spans/mod.rs:1744–1765,1845–1850 and exec/spans.spans/rs.rs:217–240,367–371

**Commits** · `4f1a01cc0`

- SpanNearQuery.java L173 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanNearQuery.java#L173`) · M33894, M33895, M33896, M33898, M33899

<a id="pqueries25-near-rewrite-visit"></a>
## Near rewrite visit

Map rewrites in order. Gate MUST visits by field. Equality covers slop, ordering and clauses.

Java reuses unchanged query. See EX181 for visitor subtree copies.

**Compared paths** · SpanNearQuery.java:255–304 and spans/mod.rs:1932–1942,2219–2229 and query_visitor.spans/rs.rs:655–669

**Commits** · `aa6b74bca`

- SpanNearQuery.java L255 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanNearQuery.java#L255`) · M33900, M33901, M33902, M33903, M33904

<a id="pqueries25-gap-node"></a>
## Gap node

Store field and width, compare both, visit as leaf.

Java prints caller field argument. Rust uses stored field.

**Compared paths** · SpanNearQuery.java:311–329,357–371 and spans/mod.rs:1932–1934,1981,2097–2104,2122,2418 and query_visitor.spans/rs.rs:728

**Commits** · `3d126e452`

- SpanNearQuery.java L311 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanNearQuery.java#L311`) · M33905, M33906, M33907, M33908, M33914, M33915, M33916

<a id="pqueries25-gap-weight"></a>
## Gap weight

Build gap cursor without term statistics.

Java explicitly marks weight cacheable. Cursor holds no index data.

**Compared paths** · SpanNearQuery.java:331–354 and spans/mod.rs:1701,1860

**Commits** · `3d126e452`

- SpanNearQuery.java L331 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanNearQuery.java#L331`) · M33909, M33910, M33911, M33912, M33913

<a id="pqueries25-gap-positions"></a>
## Gap positions

Increment or assign position, wrap end addition, no collection.

Constant per position, no finite posting list bounds the cursor.

**Compared paths** · SpanNearQuery.java:380–409 and spans/mod.rs:514–569

**Commits** · `3d126e452`

- SpanNearQuery.java L380 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanNearQuery.java#L380`) · M33917, M33918, M33919, M33920, M33921, M33922, M33923

<a id="pqueries25-gap-documents"></a>
## Gap documents

Reset position on doc movement. Advance directly or increment. Zero costs.

Requires other clauses for finite document bounds.

**Compared paths** · SpanNearQuery.java:411–436 and spans/mod.rs:524–549

**Commits** · `3d126e452`

- SpanNearQuery.java L411 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanNearQuery.java#L411`) · M33924, M33925, M33926, M33927, M33928

<a id="pqueries25-not-arguments"></a>
## Not arguments

Validate two present fields, expose include field, preserve signed pre and post including symmetric distance.

Zero distance via explicit parameters. Display recurses without default field argument.

**Compared paths** · SpanNotQuery.java:47–107 and spans/mod.rs:1952–1959,2040–2064,2128,2402–2407

**Commits** · `4f1a01cc0`

- SpanNotQuery.java L47 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanNotQuery.java#L47`) · M33929, M33930, M33931, M33932, M33933, M33934, M33935

<a id="pqueries25-not-weight"></a>
## Not weight

Use only include terms for scoring. Exclude cursor used for filtering.

Java requires both weights cacheable. No corresponding pair cacheability hook.

**Compared paths** · SpanNotQuery.java:109–147,219–222 and spans/mod.rs:1657–1678,1855

**Commits** · `4f1a01cc0`

- SpanNotQuery.java L109 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanNotQuery.java#L109`) · M33936, M33937, M33938, M33941

<a id="pqueries25-not-filter"></a>
## Not filter

Missing include ends execution. Missing exclude passes through. Cache two-phase exclusion per doc and advance past ends at or before start minus pre, then compare start minus post against candidate end.

Signed subtraction wraps. Forward cursor reuses work across candidates.

**Compared paths** · SpanNotQuery.java:149–217 and spans/mod.rs:1494–1536,1657–1678

**Commits** · `4f1a01cc0`

- SpanNotQuery.java L149 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanNotQuery.java#L149`) · M33939, M33940

<a id="pqueries25-not-tree"></a>
## Not tree

Rewrite both operands retaining distances. Visit as MUST then MUST_NOT. Compare ordered values and distances.

Rust rebuilds variant directly. Java re-enters constructor on change.

**Compared paths** · SpanNotQuery.java:225–268 and spans/mod.rs:1932–1959,2246–2257 and query_visitor.spans/rs.rs:677–689

**Commits** · `4f1a01cc0`

- SpanNotQuery.java L225 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanNotQuery.java#L225`) · M33942, M33943, M33944, M33945, M33946

<a id="pqueries25-or-fields"></a>
## Or fields

Allow empty list and check named fields, recursively rewrite in order.

Java rebuild recomputes first named field. EX169 covers leading empty projection.

**Compared paths** · SpanOrQuery.java:41–82 and spans/mod.rs:2013–2016,2124–2127,2229–2235,2293–2309

**Commits** · `4f1a01cc0`

- SpanOrQuery.java L41 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanOrQuery.java#L41`) · M33947, M33948, M33949, M33950, M33951

