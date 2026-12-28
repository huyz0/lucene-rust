# Resolution index at 1d63ce32b

These are the original 66 open comparisons against Lucene 10.6.1.
Look up the ID in the [ledger](search.tsv) for the Java and Rust symbols,
history, rationale and test still needed. The grouping records the result
of this review at the pin. Current decisions live in the ledger.

## Divergent (14)

* `vectors.seeds`
* `vectors.radius`
* `search.manager`
* `rewrite.reader`
* `scoring.indri`
* `join.multiple`
* `collector.after`
* `sort.page`
* `cache.eviction`
* `extension.monitor`
* `extension.named`
* `extension.profile`
* `cache.lifecycle`
* `boolean.window-helper`

## Inferior (8)

* `phrase.confirm`
* `bulk.dense`
* `span.expansion`
* `classification.nearest`
* `facet.ranges`
* `function.scale`
* `document.ord-set`
* `search.simpletext`

## Optimized (6)

* `points.density`
* `vectors.walk`
* `boolean.scored-minimum`
* `boolean.complete-or`
* `disjunction.partition`
* `positional.span`

## Exact (1)

* `cache.lead`

## Equivalent (9)

* `collector.shared`
* `vectors.retry`
* `phrase.single`
* `multiterm.rewrite`
* `vectors.legacy`
* `vectors.quantized-reader`
* `vectors.flat-dispatch`
* `span.payload`
* `spatial.planet`

## Extension (28)

* `vectors.ef`
* `rewrite.similar`
* `rewrite.prefix-phrase`
* `rewrite.late-join`
* `rewrite.highlight`
* `rewrite.assertions`
* `extension.document`
* `vectors.deadline`
* `vectors.adaptive-beam`
* `vectors.rabitq`
* `vectors.ivf`
* `vectors.disk`
* `vectors.faiss`
* `vectors.groups`
* `vectors.buffer`
* `vectors.siblings`
* `vectors.radial-host`
* `vectors.tuning`
* `sort.selectors`
* `interval.transform`
* `vectors.disk-beam`
* `vectors.ivf-stages`
* `vectors.faiss-index`
* `vectors.product`
* `vectors.planes`
* `collector.combine`
* `collector.collapse`
* `count.limit`

## Additional comparisons found in the sweep

* `join.sort`
* `vectors.bits`
* `vectors.host-formats`
* `vectors.simpletext`
* `vectors.sparse`
* `aggregation.columns`
* `cache.materialized`
* `facet.pages`
* `collector.diversified`
* `collector.large`
* `suggest.infix`
* `suggest.spell`
* `monitor.selection`
* `engine.request`
* `engine.hybrid`
* `vectors.wrappers`
