# Span disjunctions and position filters

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries26-span_or_visit"></a>
## Span or visit

Accepted fields obtain a SHOULD visitor for all children. Rust requires a present field and wraps each cloned child as a Clause.

Rust derives the field from the first child.

**Compared paths** · SpanOrQuery.java:84–93 vs spans/mod.rs:2124–2126 and query_visitor.rs:646–669

**Commits** · `4f1a01cc0`, `2e0ed42ae`

- SpanOrQuery.java L84 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanOrQuery.java#L84`) · M33952

<a id="pqueries26-span_or_shape"></a>
## Span or shape

Display prints the bracketed list. Variant and ordered sequence define equality. The Rust structural hash visits children after the length and variant.

Display corresponds to the default empty display field. Structural hashing selects candidates.

**Compared paths** · SpanOrQuery.java:95–119 vs spans/mod.rs:1932–1943,2377–2397 and query/partial.rs:348–367

**Commits** · `4f1a01cc0`, `3f59e1f06`

- SpanOrQuery.java L95 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanOrQuery.java#L95`) · M33953, M33954, M33955

<a id="pqueries26-span_or_weight"></a>
## Span or weight

Java builds child weights and extracts term states for scored use. Rust gathers weight terms recursively, sorts and deduplicates key pairs and resolves inputs for the leaf scorer.

Only positive span-exclusion terms supply statistics. Unscored requests skip similarity setup.

**Compared paths** · SpanOrQuery.java:121–149,159–164 vs spans/mod.rs:1842–1862 and exec/spans.rs:31–65,222–244,367–387

**Commits** · `4f1a01cc0`, `847767c22`

- SpanOrQuery.java L121 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanOrQuery.java#L121`) · M33956, M33957, M33959

<a id="pqueries26-span_child_cacheability"></a>
## Span child cacheability

Java requires every OR child or the sole position child to be cacheable. Rust classifies built-in spans through its default postings branch.

Cache admission is separate. Restricted to immutable span sources.

**Compared paths** · SpanOrQuery.java:151–157 and SpanPositionCheckQuery.java:89–92 vs segment_cacheable.rs:35–94,108–110

**Commits** · `e54b44e37`, `4f1a01cc0`

- SpanOrQuery.java L151 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanOrQuery.java#L151`) · M33958
- SpanPositionCheckQuery.java L89 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanPositionCheckQuery.java#L89`) · M33984

<a id="pqueries26-span_or_leaf_dispatch"></a>
## Span or leaf dispatch

Both open all child spans and discard absent ones. Zero children yield no spans, one passes through, multiple children get document and position heaps.

Per-child state scales with participating children. This compares extended SpanNode.

**Compared paths** · SpanOrQuery.java:166–395 vs spans/mod.rs:1030–1074,1636–1648

**Commits** · `4f1a01cc0`, `b97c527f0`, `8cd26cfa2`

- SpanOrQuery.java L166 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanOrQuery.java#L166`) · M33960

<a id="pqueries26-span_or_document_heap"></a>
## Span or document heap

Clear the position head on movement. Next advances all ties at the current document. Advance repeats on the minimum until it reaches target. Reading the root is constant work.

Each affected child incurs posting movement and at most logarithmic heap repair.

**Compared paths** · SpanOrQuery.java:196–223 vs spans/mod.rs:1098–1143,1227–1255

**Commits** · `4f1a01cc0`

- SpanOrQuery.java L196 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanOrQuery.java#L196`) · M33961, M33962, M33963

<a id="pqueries26-span_or_costs"></a>
## Span or costs

Both derive weighted means over approximate children or over all child position costs when none are approximate. Each weight is at least one. Rust sums child document costs at construction while Java sums lazily once.

Linear setup with constant reads afterward. These are estimates.

**Compared paths** · SpanOrQuery.java:225–277,384–393 vs spans/mod.rs:1054–1096,1256–1258,1285–1290

**Commits** · `4f1a01cc0`

- SpanOrQuery.java L225 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanOrQuery.java#L225`) · M33964, M33966, M33967, M33968, M33977

<a id="pqueries26-span_or_confirmation"></a>
## Span or confirmation

Minimum-document children are examined until an exact child or successful confirmation. Approximate outcomes are stamped with the document ID. Rust reuses a vector reconstructed from heap links.

List construction depends on tied children. Confirmation can stop early.

**Compared paths** · SpanOrQuery.java:246–249,281–301 vs spans/mod.rs:1145–1187,1259–1284

**Commits** · `4f1a01cc0`, `8cd26cfa2`

- SpanOrQuery.java L246 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanOrQuery.java#L246`) · M33965, M33969

<a id="pqueries26-span_or_queue_fill"></a>
## Span or queue fill

First position access gets the tied children again. Previously failed children are excluded and remaining approximations verified. Each retained child moves to its first position and enters the queue.

Work depends on active children and their verification costs.

**Compared paths** · SpanOrQuery.java:303–335 vs spans/mod.rs:1145–1167,1202–1224

**Commits** · `4f1a01cc0`, `8cd26cfa2`

- SpanOrQuery.java L303 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanOrQuery.java#L303`) · M33970

<a id="pqueries26-span_or_position_queue"></a>
## Span or position queue

Both compare starts and break ties by smaller end. The heap is populated on first use and then advances and repairs only the winning child.

Exact positional ties are retained. Heap repair costs at most logarithmic work per emitted position.

**Compared paths** · SpanOrQuery.java:337–348 and SpanPositionQueue.java:22–33 vs spans/mod.rs:1054–1063,1189–1200,1291–1309 and intervals/iterators.rs:254–300

**Commits** · `4f1a01cc0`

- SpanOrQuery.java L337 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanOrQuery.java#L337`) · M33971
- SpanPositionQueue.java L22 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanPositionQueue.java#L22`) · M33992, M33993

<a id="pqueries26-span_or_position_access"></a>
## Span or position access

Position getters and collection delegate to the current child. Before selection start and end report minus one and collection does nothing.

Rust returns zero width without a head. Java expects width access while positioned.

**Compared paths** · SpanOrQuery.java:350–368 vs spans/mod.rs:1310–1326

**Commits** · `4f1a01cc0`

- SpanOrQuery.java L350 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanOrQuery.java#L350`) · M33972, M33973, M33974, M33975

<a id="pqueries26-span_or_cursor_display"></a>
## Span or cursor display

Java formats the current document and boundaries alongside the query. Rust exposes cursor values to the spans implementation and formats the query node separately.

No corresponding stateful cursor display identified. Diagnostic scope.

**Compared paths** · SpanOrQuery.java:370–380 vs spans/mod.rs:1030–1051,1227–1327,2393–2397

**Commits** · `4f1a01cc0`

- SpanOrQuery.java L370 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanOrQuery.java#L370`) · M33976

<a id="pqueries26-span_position_structure"></a>
## Span position structure

Position wrappers hold an inner span and delegate field resolution. The range node stores signed lower and upper bounds alongside its boxed child.

Rust provides variants and constructors where Java has accessors. Construction accepts the supplied bounds.

**Compared paths** · SpanPositionCheckQuery.java:36–50 and SpanPositionRangeQuery.java:32–36,53–62 vs spans/mod.rs:1944–1951,2018–2033,2127

**Commits** · `4f1a01cc0`

- SpanPositionCheckQuery.java L36 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanPositionCheckQuery.java#L36`) · M33978, M33979, M33980
- SpanPositionRangeQuery.java L32 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanPositionRangeQuery.java#L32`) · M33994, M33996, M33997

<a id="pqueries26-span_position_weight"></a>
## Span position weight

Java wraps one child weight and forwards term state extraction. Rust passes a range sink into the child and forwards weight-term gathering. Scoring receives the outer boost.

Scored weight construction differs in lifetime. This comparison concerns the source of statistics.

**Compared paths** · SpanPositionCheckQuery.java:65–97 vs spans/mod.rs:1649–1656,1849–1855 and exec/spans.rs:222–244,367–387

**Commits** · `4f1a01cc0`, `1561bf12a`

- SpanPositionCheckQuery.java L65 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanPositionCheckQuery.java#L65`) · M33982, M33983, M33985

<a id="pqueries26-span_position_filter"></a>
## Span position filter

Missing child spans propagate. A start at or past the end stops work on the current document. Otherwise acceptance requires start at least the lower bound and end at most the upper bound. Rejection advances the child.

The filter may inspect every earlier position. Rust uses an internal predicate trait for these variants.

**Compared paths** · SpanPositionCheckQuery.java:63,99–111 and SpanPositionRangeQuery.java:38–48 vs spans/mod.rs:1333–1406,1413–1432,1471–1485,1649–1656

**Commits** · `4f1a01cc0`, `1561bf12a`

- SpanPositionCheckQuery.java L63 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanPositionCheckQuery.java#L63`) · M33981, M33986, M33987
- SpanPositionRangeQuery.java L38 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanPositionRangeQuery.java#L38`) · M33995

<a id="pqueries26-span_position_rewrite"></a>
## Span position rewrite

Java replaces a changed child on a shallow clone. Rust identifies multi-term descendants and recursively rebuilds the wrapper while preserving bounds and tracking expanded terms.

Direct explicit rewriting returns an owned tree. The searcher gates rewriting on the need for expansion.

**Compared paths** · SpanPositionCheckQuery.java:114–128 vs spans/mod.rs:2136–2141,2201–2218,2237–2245 and rescorer.rs:864–869

**Commits** · `4f1a01cc0`, `aa6b74bca`

- SpanPositionCheckQuery.java L114 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanPositionCheckQuery.java#L114`) · M33988

<a id="pqueries26-span_position_visit"></a>
## Span position visit

For an accepted field the position wrapper delegates through one MUST child visitor. Rust builds a Clause by cloning the descendant.

This is visitor traversal and does not itself score positions.

**Compared paths** · SpanPositionCheckQuery.java:130–135 vs query_visitor.rs:646–649,670–676

**Commits** · `2e0ed42ae`

- SpanPositionCheckQuery.java L130 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanPositionCheckQuery.java#L130`) · M33989

<a id="pqueries26-span_position_identity"></a>
## Span position identity

Concrete type, child and range bounds establish identity. Rust structural hashes include the variant and bounds before recursively hashing the child. Display includes the child and both signed endpoints.

The hash algorithms need not emit the same integer. Equality still checks the full node.

**Compared paths** · SpanPositionCheckQuery.java:138–146 and SpanPositionRangeQuery.java:64–89 vs spans/mod.rs:1932–1951,2398–2401 and query/partial.rs:348–375

**Commits** · `4f1a01cc0`, `3f59e1f06`

- SpanPositionCheckQuery.java L138 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanPositionCheckQuery.java#L138`) · M33990, M33991
- SpanPositionRangeQuery.java L64 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanPositionRangeQuery.java#L64`) · M33998, M33999, M34000

<a id="pqueries26-span_query_contract"></a>
## Span query contract

The abstract field and weight methods map to variant-specific field resolution and scorer dispatch over the leaf context. Payload handling and plain spans have separate scorer branches.

Field resolution can produce no field. The comparison concerns the extended span tree.

**Compared paths** · SpanQuery.java:33–37 vs spans/mod.rs:1932–1972,2117–2134 and exec/extended.rs:244, exec/spans.rs:329–387

**Commits** · `4f1a01cc0`, `80d7887d5`

- SpanQuery.java L33 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanQuery.java#L33`) · M34001, M34002

<a id="pqueries26-span_query_term_maps"></a>
## Span query term maps

Java collection and varargs helpers both build ordered maps by forwarding state extraction. Rust gathers owned field and term keys, sorts and deduplicates them and attaches bytes to positive-frequency statistics.

Java states can supply per-leaf postings. Rust resolves statistics through the context and opens postings separately.

**Compared paths** · SpanQuery.java:44–63 and SpanWeight.java:103–130 vs spans/mod.rs:1842–1862, exec/spans.rs:31–65 and global_stats.rs:54–60

**Commits** · `4f1a01cc0`, `847767c22`, `3d1a25bae`

- SpanQuery.java L44 (`java/queries/src/java/org/apache/lucene/queries/spans/SpanQuery.java#L44`) · M34003, M34004

