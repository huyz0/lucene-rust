# Port gaps and their causes

Use [search.tsv](search.tsv) for behavior and [routes.tsv](routes.tsv) for
entry points. Run `python3 scripts/check-algorithms.py` to list unsupported
classes, missing rules and the reports below. Paths in this section are under
`target/algorithm-inventory/`. The baseline is the [pinned pair](README.md).

## What is missing

Three reviewed omissions affect native behavior even though the encompassing
Java classes have ports.

| Decision | Java | Native Rust and history | Consequence |
|---|---|---|---|
| vectors.exists | FieldExistsQuery iterates byte or float vectors when the field has vectors and lacks norms. | The binary SegmentReader rejects that source. 41507a9c4 explicitly left it to the plugin's Java fallback because this path did not open vector values. | A direct native filter can fail. Confirm fallback in the deployed caller. SimpleText iterates ordinals and count shortcuts can use known sizes. Neither proves binary collection works. |
| cache.average | The default LRU policy requires the leaf to meet the minimum size **and** twice its size to exceed the reader's integer mean. | 2f9c6853d attaches a cache to each segment. get_or_build sees a local minimum of 10,000 without the relative test. 7995cf37d added cacheability checks. | An uneven reader can admit additional small leaves. Test memory, reuse and churn around equality. |
| span.explain | SpanWeight asks the similarity scorer to explain the score using frequency and norm. | The span explanation code builds a detailed breakdown for default BM25 only (4f1a01cc0, c49f72709). The reason for stopping there is undocumented. | A custom similarity can show a top-level match without child explanations. Verify numeric scores separately. |

The separate vector ordinal helper can enumerate a supplied mapping
(eb76a889c). Its existence does not establish that the binary reader passes
it a mapping. See `vectors.exists-helper` and `vectors.exists-text`.

Other boundaries matter. The standalone cache takes explicit invalidation
instead of listening to reader closure (243baf4b8). The ordinal map uses input
order for its representative because it uses vectors instead of weight-sorted
packed deltas (eb76a889c). The materialized disjunction helper omits Java's
sparse minimum-match gate because its original fallback also read all postings.
See `cache.lifecycle`, `ordinal.order` and `boolean.window-helper` before
generalizing these findings to the scorer tree.

## Classes without a direct port

The class inventory has 3,089 ported entries, 14 explicitly unsupported
entries and 602 marked not needed. Another 42 top-level declarations have
no entry. These categories are independent of the algorithm findings above.

| Explicitly unsupported | Reason recorded in the inventory | Revision |
|---|---|---|
| ThaiAnalyzer, ThaiTokenizer, ThaiTokenizerFactory | The tokenizer lacks the JDK Thai segmentation dictionary. The analyzer can still normalize and use stop words. The factory cannot create a functioning tokenizer. | e540ea1f5 |
| CollationAttributeFactory, CollationDocValuesField, CollationKeyAnalyzer, CollatedTermAttributeImpl | The port excludes JDK collation rules and locale tailoring data. ICU does not promise the same JDK sort keys. | e540ea1f5 |
| AnyQueryNode, OpaqueQueryNode, PathQueryNode, PhraseSlopQueryNode, ProximityQueryNode | The supported syntaxes do not produce these nodes. The Rust parser has a closed node tree. | f2cb25179 |
| AnyQueryNodeBuilder, QueryNodeOperation | The standard builder does not register the former. The latter is for callers manually composing node trees. | f2cb25179 |

The original reasons are in the [analysis](../inventory/lucene-analysis-common.tsv)
and [parser](../inventory/lucene-queryparser.tsv) inventories. The class
report carries the complete rationale and the revision that last changed
that inventory line. That revision can differ from the commit that introduced
the implementation. Unknown reasons stay unknown.

* **port-gaps.tsv** lists all 658 declarations outside the ported class set
  with Java paths and lines. Of the 42 without a status, 40 belong to JMH,
  one to core.tests and one to spatial-test-fixtures. Absence of a mapping
  alone cannot establish a feature gap.
* **algorithm-gaps.tsv** isolates missing, divergent, inferior and unverified
  decisions with both implementations, revisions, rationale and next test.
  A result difference and a scaling concern have different evidence burdens.
* **extensions.tsv** records host-specific decisions with their nearest Java
  baseline. Compare these with the host contract or an explicit oracle.
* **omission-signals.tsv** lists source text worth checking, including tests,
  stale comments and expected exceptions. Compare Java first and check the
  current call path and history. For example, the comment near the document
  sort's point-pruning switch predates the separate competitive iterator
  added by dfdea3ca9. The flat vector prefetch wrapper is marked unnecessary,
  yet prefetch exists in the scorers (72d1c77fb, c766d5b1f).
* **other-enums.tsv** keeps Rust enum variants outside the guarded families
  visible for follow-up. These include storage details, error codes, tests,
  reader adapters, parser states and additional dispatch. The method and
  syntax reports retain branches outside the named entry points.

## Vector review order

1. Compare each caller on missing, empty, incompatible and vector-only leaves.
   The direct planner can reject missing fields where Java skips them. Check
   mixed leaves, deletions and filters in both encodings. Exercise fixed
   doc-and-score hits with a different same-sized reader. Rust bounds checks
   are weaker than Java's reader identity check.
2. Force scan, graph, probe, seeded and filtered traversal around the routing
   cutoffs. Rust trims a filtered neighbor batch to the remaining visit budget
   (eda59257b, 9f565b464). Compare visited counts, exact fallback, timeout,
   recall and scores separately. Measure dense visited storage per worker.
3. Compare ordinary float and byte, legacy, quantized, scalar, IVF, disk HNSW,
   Faiss and compressed graph routes. For Rust extensions without a matching
   Java codec, use the same raw vectors with exact scoring as the oracle.
   Keep compression error, candidate recall and final reranking distinct.
4. Vary K, dimension, segment count, selectivity, seed density, group skew,
   buffered hits, siblings, radius, late interaction token counts and rescore
   depth. Count ordinal-map work for tiny rescore windows. Compare cold and
   warm reads separately. Run performance comparisons one at a time.

These are checks to run. The ledger records source evidence. Latency and
recall still need measurement.
