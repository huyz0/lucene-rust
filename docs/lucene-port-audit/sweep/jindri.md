# Java Indri scoring and vector queries

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="jindri-jindri_supply"></a>
## Jindri supply

Both build unit boost children, remove absent scorers, pass a singleton through and otherwise construct a composite. Rust also permits a docs-only union when at least two plain terms are present and scores are requested.

Per-leaf setup is linear in clauses plus child builds. The singleton can score normally.

**Compared paths** · IndriAndWeight.java:108–115 ↔ exec/extended/fusion.rs:88–108, exec/bulk.rs:1665–1683

**Commits** · `b1446c567`, `671e4f439`, `e9bee5e6a`

- IndriAndWeight.java L108 (`java/core/src/java/org/apache/lucene/search/IndriAndWeight.java#L108`) · M20356

<a id="jindri-jindri_iter"></a>
## Jindri iter

Both build a disjunction approximation with maximum signed long lead cost. Doc identity follows the approximation. The scorer retains all children and advertises a zero maximum score.

Linear child state. The sub-match list is not restricted to matching positions.

**Compared paths** · IndriDisjunctionScorer.java:33–56,72–75 ↔ exec/extended/fusion.rs:15–36,58–79

**Commits** · `b1446c567`, `671e4f439`

- IndriDisjunctionScorer.java L33 (`java/core/src/java/org/apache/lucene/search/IndriDisjunctionScorer.java#L33`) · M20357, M20358, M20359, M20360, M20365

<a id="jindri-jindri_fold"></a>
## Jindri fold

Base contracts carry boost, cursor, score, bound and smoothing. Java dispatches to overloads over all children. Rust records indices and boosts of Indri children at construction and visits that subset per score. Composite smoothing and score use the same weighted mean with zero for zero denominator.

The fold visits nested Indri children recursively. Ordinary terms supply no weight to the mean.

**Compared paths** · IndriDisjunctionScorer.java:58–70, IndriScorer.java:29–50, IndriAndScorer.java:33–69 ↔ exec/extended/fusion.rs:15–85

**Commits** · `b1446c567`, `671e4f439`

- IndriDisjunctionScorer.java L58 (`java/core/src/java/org/apache/lucene/search/IndriDisjunctionScorer.java#L58`) · M20361, M20362, M20363, M20364
- IndriScorer.java L29 (`java/core/src/java/org/apache/lucene/search/IndriScorer.java#L29`) · M20375, M20376, M20377, M20378, M20379, M20380, M20381

<a id="jindri-jindri_query"></a>
## Jindri query

Java exposes an ordered BooleanClause list, renders occurrences and Boolean parentheses, compares class and clauses, protects a zero hash and visits a leaf. Rust owns an ordered Vec of bare clauses with structural identity and debug output. Child occurrences are unused in scoring. The visitor defaults to leaf dispatch.

Linear comparison and formatting. Java abstract weight factories and list mutability have no separate Rust API here.

**Compared paths** · IndriQuery.java:32–96 ↔ extended_query.rs:718–732, query/partial.rs:130, query_visitor.rs:585, exec/extended/fusion.rs:91–108

**Commits** · `b1446c567`, `3f59e1f06`, `671e4f439`

- IndriQuery.java L32 (`java/core/src/java/org/apache/lucene/search/IndriQuery.java#L32`) · M20366, M20367, M20368, M20369, M20370, M20371, M20372, M20373, M20374

<a id="jindri-jindri_knn_ctor"></a>
## Jindri knn ctor

Java overloads delegate with optional filter and default HNSW strategy. The float overload runs a finite-component pass. Rust instantiates one constructor for byte and float targets, checks k, takes vector ownership and initializes tuning fields. Filters enter through leaf inputs.

Java float validation scales with dimension. Rust moves an allocated vector. Signed byte interpretation is in the codec.

**Compared paths** · KnnByteVectorQuery.java:62–97, KnnFloatVectorQuery.java:63–98 ↔ vector_query.rs:459–558,648–684

**Commits** · `eb76a889c`

- KnnByteVectorQuery.java L62 (`java/core/src/java/org/apache/lucene/search/KnnByteVectorQuery.java#L62`) · M20382, M20383, M20384
- KnnFloatVectorQuery.java L63 (`java/core/src/java/org/apache/lucene/search/KnnFloatVectorQuery.java#L63`) · M20410, M20411, M20412

<a id="jindri-jindri_knn_search"></a>
## Jindri knn search

Java acquires a collector and typed values, handles missing or empty inputs and delegates to the reader with accepted docs. Rust resolves encoding and dimension per leaf, bounds capacity by vector count and routes HNSW or a batched exhaustive scan through the codec.

Walk work depends on visits and filtering. Exhaustive raw scanning takes dimension-linear work per accepted vector. Other formats have separate dispatch.

**Compared paths** · KnnByteVectorQuery.java:99–120, KnnFloatVectorQuery.java:100–121 ↔ vector_query.rs:719–780,1428–1474,1604–1618,2413–2457, lucene-codecs/src/hnsw_vectors.rs:1490–1595

**Commits** · `eb76a889c`, `3b0b1c71a`

- KnnByteVectorQuery.java L99 (`java/core/src/java/org/apache/lucene/search/KnnByteVectorQuery.java#L99`) · M20385
- KnnFloatVectorQuery.java L100 (`java/core/src/java/org/apache/lucene/search/KnnFloatVectorQuery.java#L100`) · M20413

<a id="jindri-jindri_knn_scorer"></a>
## Jindri knn scorer

Typed values supply a scorer or a missing-field result with encoding checks. Rust routes targets separately and constructs flat scorers with an owned target. Code-based float branches can select quantized scores and rescoring.

Per-target storage scales with dimension. Precision across formats is a separate question.

**Compared paths** · KnnByteVectorQuery.java:122–131, KnnFloatVectorQuery.java:123–132 ↔ vector_query.rs:719–780,1699–1789, lucene-codecs/src/vectors.rs:2452–2509

**Commits** · `eb76a889c`, `f272cb854`, `3b0b1c71a`

- KnnByteVectorQuery.java L122 (`java/core/src/java/org/apache/lucene/search/KnnByteVectorQuery.java#L122`) · M20386
- KnnFloatVectorQuery.java L123 (`java/core/src/java/org/apache/lucene/search/KnnFloatVectorQuery.java#L123`) · M20414

<a id="jindri-jindri_knn_identity"></a>
## Jindri knn identity

Java describes field, first component, k and optional filter, combines superclass identity with array comparison and hash and returns a copy. Rust exposes the owned vector and derives Debug, PartialEq and Clone including tuning options.

Comparison and copying are linear in dimension. Derived float equality and Java array semantics differ for signed zero. Debug can print every component.

**Compared paths** · KnnByteVectorQuery.java:133–163, KnnFloatVectorQuery.java:134–166 ↔ vector_query.rs:459–539

**Commits** · `eb76a889c`

- KnnByteVectorQuery.java L133 (`java/core/src/java/org/apache/lucene/search/KnnByteVectorQuery.java#L133`) · M20387, M20388, M20389, M20390
- KnnFloatVectorQuery.java L134 (`java/core/src/java/org/apache/lucene/search/KnnFloatVectorQuery.java#L134`) · M20415, M20416, M20417, M20418

<a id="jindri-jindri_knn_contract"></a>
## Jindri knn contract

The walk asks for k, visit count and limit, termination, acceptance and the competitive floor. Rust puts those hooks in KnnCollect. The top-k implementation saturates visit accumulation, inserts with overflow, returns negative infinity before filling and drains in descending score order.

O(k) heap state and O(k log k) drain for a full heap. Strategy is split across options and a per-block hook. Top-doc production is concrete.

**Compared paths** · KnnCollector.java:39–94 ↔ lucene-codecs/src/hnsw.rs:312–460, vector_query.rs:294–347

**Commits** · `eb76a889c`, `e795e7001`

- KnnCollector.java L39 (`java/core/src/java/org/apache/lucene/search/KnnCollector.java#L39`) · M20391, M20392, M20393, M20394, M20395, M20396, M20397, M20398, M20399

<a id="jindri-jindri_knn_decorate"></a>
## Jindri knn decorate

Java stores a delegate and forwards all nine operations. Rust typed wrappers forward walk operations, permit altered termination for time or patience and expose the inner collector for results. The patience wrapper updates queue-change counters and forwards block notifications.

Constant forwarding work per wrapper and event. The generic trait does not itself expose topDocs or the Java strategy object.

**Compared paths** · KnnCollector.java:105–152 ↔ knn_collectors.rs:204–336, lucene-codecs/src/hnsw.rs:417–438

**Commits** · `e795e7001`

- KnnCollector.java L105 (`java/core/src/java/org/apache/lucene/search/KnnCollector.java#L105`) · M20400, M20401, M20402, M20403, M20404, M20405, M20406, M20407, M20408, M20409

<a id="jindri-jindri_late_ctor"></a>
## Jindri late ctor

Java defaults cosine and sum of maxima and validates non-null inputs and nonempty, equal-width query tokens. Rust takes a function explicitly, offers the sum-of-maxima default and validates row lengths while taking ownership.

Linear in query token count to inspect lengths. Non-null vectors follow from owned types.

**Compared paths** · LateInteractionFloatValuesSource.java:45–80 ↔ values_source.rs:1527–1579

**Commits** · `b50ad70cb`

- LateInteractionFloatValuesSource.java L45 (`java/core/src/java/org/apache/lucene/search/LateInteractionFloatValuesSource.java#L45`) · M20484, M20485, M20486, M20487

<a id="jindri-jindri_late_values"></a>
## Jindri late values

Both retrieve binary doc values or an empty source, position on advance, decode the current payload when asked for a value and score independently of document score. Cacheability is true. Rust keeps a borrowed payload and copies query rows into each populated leaf cursor.

Decoding allocates proportional to payload size per value read. Query copying scales with populated cursors and query components.

**Compared paths** · LateInteractionFloatValuesSource.java:82–113,145–148 ↔ values_source.rs:1462–1491,1582–1643

**Commits** · `b50ad70cb`

- LateInteractionFloatValuesSource.java L82 (`java/core/src/java/org/apache/lucene/search/LateInteractionFloatValuesSource.java#L82`) · M20488, M20489, M20490, M20491, M20492, M20496

<a id="jindri-jindri_late_identity"></a>
## Jindri late identity

Java combines field, deep query vectors, similarity and scoring function in equality and describes the selection. Rust formats field, similarity and query vectors and inherits the description-based key.

Linear in query components to render. This is a source identity comparison only.

**Compared paths** · LateInteractionFloatValuesSource.java:115–143 ↔ values_source.rs:302–308,1644–1651

**Commits** · `b50ad70cb`, `9622ab516`

- LateInteractionFloatValuesSource.java L115 (`java/core/src/java/org/apache/lucene/search/LateInteractionFloatValuesSource.java#L115`) · M20493, M20494, M20495

<a id="jindri-jindri_late_max"></a>
## Jindri late max

Both return the smallest positive float subnormal for empty document rows, initialize each row maximum to that same value, check dimensions and sum the best document-token similarities in float precision. Rust supplies Java max semantics for NaN and signed zero.

For Q query rows and D document rows of width L the built-in similarities take O(QDL) work.

**Compared paths** · LateInteractionFloatValuesSource.java:155–180 ↔ values_source.rs:1398–1461

**Commits** · `b50ad70cb`

- LateInteractionFloatValuesSource.java L155 (`java/core/src/java/org/apache/lucene/search/LateInteractionFloatValuesSource.java#L155`) · M20497

<a id="jindri-jindri_late_rescore"></a>
## Jindri late rescore

Java factories and Rust constructors supply a late-interaction source to a double-values rescorer. Present values replace the original score after float conversion. Absent values contribute zero or the first-pass score according to factory.

Constant combine cost after computing the value. Rust passes similarity explicitly.

**Compared paths** · LateInteractionRescorer.java:34–89 ↔ rescorer.rs:355–402

**Commits** · `b50ad70cb`

- LateInteractionRescorer.java L34 (`java/core/src/java/org/apache/lucene/search/LateInteractionRescorer.java#L34`) · M20498, M20499, M20500, M20501, M20502, M20503

<a id="jindri-jindri_leaf_collect"></a>
## Jindri leaf collect

Java accepts a scorer, dispatches a half-open range through a document stream and otherwise iterates per doc, with no default competitive iterator and no-op finish. Rust passes a score with each local doc, loops over ranges by default and allows specialization and per-segment finish.

Default work is linear in emitted docs. Rust sorted competitive iteration is supplied in the sorted collector path.

**Compared paths** · LeafCollector.java:71–159 ↔ collector.rs:130–230, leaf_collector.rs:28–51, top_field.rs:4273–4283

**Commits** · `e75511dd2`, `482574045`, `5c90b6bee`

- LeafCollector.java L71 (`java/core/src/java/org/apache/lucene/search/LeafCollector.java#L71`) · M20504, M20505, M20506, M20507, M20508, M20509

<a id="jindri-jindri_leaf_field"></a>
## Jindri leaf field

Java separates bottom notification, bottom and paging comparisons, slot copy and scorer binding. Rust passes scorer state through comparison calls, reads built-in or custom values, applies sort direction, stops at the first differing key and updates every copied slot or bottom key.

Worst case visits every key. Variable-width keys add copy and comparison costs.

**Compared paths** · LeafFieldComparator.java:52–97 ↔ top_field.rs:165–210,4103–4248

**Commits** · `1ee67dcd9`, `5ccf4761a`

- LeafFieldComparator.java L52 (`java/core/src/java/org/apache/lucene/search/LeafFieldComparator.java#L52`) · M20510, M20511, M20512, M20513, M20514

<a id="jindri-jindri_leaf_skip"></a>
## Jindri leaf skip

Java default skipping hooks return no iterator or do nothing. Rust updates competitive state for supported leading keys on threshold and bottom changes. Document, numeric and string paths can expose an iterator, otherwise none.

Availability depends on first key and how pruning state was opened. Custom keys do not receive the Java default hook API.

**Compared paths** · LeafFieldComparator.java:105–122 ↔ top_field.rs:4217–4284

**Commits** · `1ee67dcd9`, `15b7bc82c`

- LeafFieldComparator.java L105 (`java/core/src/java/org/apache/lucene/search/LeafFieldComparator.java#L105`) · M20515, M20516, M20517

<a id="jindri-jindri_live_lifecycle"></a>
## Jindri live lifecycle

Both register a refresh listener and permit explicit removal. Before refresh the current map becomes old and a fresh one receives updates. After refresh old is replaced regardless of didRefresh. Rust shares two maps via an Arc and one mutex.

Rotation moves the current table. Retirement cost depends on entries and their destructors. No concurrency timing measured.

**Compared paths** · LiveFieldValues.java:43–73 ↔ reference_manager.rs:142–165,879–927,960–964

**Commits** · `387fac0d5`

- LiveFieldValues.java L43 (`java/core/src/java/org/apache/lucene/search/LiveFieldValues.java#L43`) · M20518, M20519, M20520, M20521

<a id="jindri-jindri_live_updates"></a>
## Jindri live updates

Both replace the current entry for an id, use a distinct deletion marker and total both map lengths even when an id appears twice. Rust copies the string key and represents deletion with None, Java uses its caller-provided sentinel.

Expected constant table operations plus key length and ownership costs. Size counts buffered entries rather than distinct live documents.

**Compared paths** · LiveFieldValues.java:79–91 ↔ reference_manager.rs:929–954

**Commits** · `387fac0d5`

- LiveFieldValues.java L79 (`java/core/src/java/org/apache/lucene/search/LiveFieldValues.java#L79`) · M20522, M20523, M20524

