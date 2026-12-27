# Vector query planning and leaf search

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pfour-pfour-reentry"></a>
## Pfour reentry

Compare each leaf's worst hit with the merged cutoff. Of two populated lists and an empty list only the first qualifies. A second check supplies no merged hits.

Tests leaf selection on constructed lists. No collector, timeout or equality-at-cutoff case exercised.

**Compared paths** · AbstractKnnVectorQuery.java:118–147 and vector_query/tests.rs:234–245

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L234 (`crates/lucene-search/src/vector_query/tests.rs#L234`) · M82603

<a id="pfour-pfour-seeded"></a>
## Pfour seeded

Count scalar calls and add batch length to the comparison count while delegating maximum ordinal and scoring. Open the dense fixture graph, seed with sorted ordinals of the first ten hits, compare output and comparison count, then cap visits at seed count and test a single distant seed.

The strict comparison reduction is asserted for that fixture and target only. Scoring work is counted, not measured latency.

**Compared paths** · RandomVectorScorer.java:35–59, SeededHnswGraphSearcher.java:37–76 and vector_query/tests.rs:251–369

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L257 (`crates/lucene-search/src/vector_query/tests.rs#L257`) · M82604, M82605, M82606, M82607

<a id="pfour-pfour-reentry-plan"></a>
## Pfour reentry plan

Check absent or empty per-leaf seeds mean no seeding. Reentry changes collector width from 24 to 10 or to 40 with an explicit wider beam. The pro-rata threshold stays 24 and filter and visit-limit state survive.

Rust plan and seed-slice checks are separate from graph execution. The explicit beam option is an extension.

**Compared paths** · AbstractKnnVectorQuery.java:268–297,440–468 and vector_query/tests.rs:378–411, vector_query.rs:2521–2526

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L378 (`crates/lucene-search/src/vector_query/tests.rs#L378`) · M82608, M82609

<a id="pfour-pfour-batches"></a>
## Pfour batches

Use a score table indexed by ordinal and build an exact accept bitset. With two full score batches and a tail, vary allowed batches from zero to three and compare complete hit order and early status. Contrast a normal three-batch scan with a pre-cancelled request.

Uses a simulated cutoff and Rust request scope. Choice of batch length is specific to the implementation.

**Compared paths** · AbstractKnnVectorQuery.java:356–410, RandomVectorScorer.java:35–59 and vector_query/tests.rs:413–486

**Commits** · `92d8abbb6`, `41699113a`, `77f76898c`

- tests.rs L416 (`crates/lucene-search/src/vector_query/tests.rs#L416`) · M82610, M82611, M82612, M82613, M82614

<a id="pfour-pfour-parent-exact"></a>
## Pfour parent exact

Map ordinal to even child ID. Use three closing parents, compare best children within blocks, ties across blocks, queue sizing, masks, empty cost, negative scores and propagation of a mapping error.

Document 20 follows the final parent at 19. This fixture also probes a trailing group beyond the valid block-join layout.

**Compared paths** · DiversifyingChildrenFloatKnnVectorQuery.java:106–156,233–253, CheckJoinIndex.java:37–54 and vector_query/tests.rs:488–537

**Commits** · `412267c52`, `cf85e49ba`

- tests.rs L488 (`crates/lucene-search/src/vector_query/tests.rs#L488`) · M82615, M82616, M82617

<a id="pfour-pfour-parent-collector"></a>
## Pfour parent collector

Probe updates within an existing group, full-heap rejection, replacement at a tie by a lower child, min competitive score, counters, visited limit and deferred mapping failure. Check best-first drain at two capacities.

Direct collector calls, including a child after the final parent. No valid-index construction asserted.

**Compared paths** · DiversifyingNearestChildrenKnnCollector.java:77–86,158–213,226–268 and vector_query/tests.rs:540–579

**Commits** · `412267c52`, `cf85e49ba`

- tests.rs L540 (`crates/lucene-search/src/vector_query/tests.rs#L540`) · M82618

<a id="pfour-pfour-parent-plans"></a>
## Pfour parent plans

Exercise absent parent bits, unfiltered exhaustive collection and ordered seed ordinals. With three accepted ordinals, vary pro-rata limit, empty graph results and complete scans to cover immediate exact, fallback and retained search output.

Uses ScanAll and Nothing reader doubles. It inspects hits and selected status flags without tracking comparison counts.

**Compared paths** · AbstractKnnVectorQuery.java:240–298, DiversifyingChildrenFloatKnnVectorQuery.java:106–126,165–179 and vector_query/tests.rs:582–665

**Commits** · `412267c52`, `cf85e49ba`

- tests.rs L582 (`crates/lucene-search/src/vector_query/tests.rs#L582`) · M82619

<a id="pfour-pfour-rank-check"></a>
## Pfour rank check

Compare rank-based filtering over an explicit ascending document list to a direct per-document predicate, with and without live bits. Check a shorter filter and truncated ordinal destination, then a shorter live mask.

One synthetic layout across several words. Short masks are Rust input cases.

**Compared paths** · KnnVectorValues.java:75–91, OffHeapFloatVectorValues.java:249–268 and vector_query/tests.rs:668–703

**Commits** · `ea3011c85`, `cf85e49ba`

- tests.rs L668 (`crates/lucene-search/src/vector_query/tests.rs#L668`) · M82620

<a id="pfour-pfour-mask-check"></a>
## Pfour mask check

On fixture sparse floats with a short live mask, assert accepted ordinals 0,2,3. Check removal of documents without vectors, missing fields, empty seed lists, dense byte bounds and mapping unsorted, duplicated and invalid seeds through live and filter masks.

Exercises mapping and filtering without a graph walk. Java seed mapping operates on scored document iterators.

**Compared paths** · AbstractKnnVectorQuery.java:445–466, KnnVectorValues.java:75–91,103–149 and vector_query/tests.rs:706–798

**Commits** · `94233c545`, `774c47c43`

- tests.rs L706 (`crates/lucene-search/src/vector_query/tests.rs#L706`) · M82621

<a id="pfour-pfour-deadline-check"></a>
## Pfour deadline check

Compare baseline and expired patient ScanAll collectors over three scores. Expect the same two hits and a partial flag for expiry. Zero requested hits returns an empty nonpartial result.

ScanAll does not poll the collector between visits. The check addresses status after collection.

**Compared paths** · TimeLimitingKnnCollectorManager.java:40–71, HnswQueueSaturationCollector.java:53–78 and vector_query/tests.rs:801–825

**Commits** · `94233c545`

- tests.rs L801 (`crates/lucene-search/src/vector_query/tests.rs#L801`) · M82622

<a id="pfour-pfour-filtered-graph-check"></a>
## Pfour filtered graph check

Create 2,048 documents with deterministic 16-dimensional vectors on even IDs only. Check missing fields, small filters, no vector overlap, complete vector overlap, hit ordering and the disk patience fallback using Faiss and disk graph helpers.

These are Rust graph extensions. The no-overlap expectation depends on whether the disk reader stores local nodes. No exact nearest-neighbor identity claimed.

**Compared paths** · AbstractKnnVectorQuery.java:253–298, Lucene99HnswVectorsReader.java:341–401 and vector_query/tests.rs:831–960

**Commits** · `94233c545`, `774c47c43`

- tests.rs L831 (`crates/lucene-search/src/vector_query/tests.rs#L831`) · M82623, M82624

<a id="pfour-pfour-reader-owner"></a>
## Pfour reader owner

Assemble per-leaf inputs for owner and alternate readers, including shared cores in unchanged order. Compare fixed-hit queries, reject mixed inputs and stale owners for float, byte, Boolean, nested filter and rewritten rescore cases. Exercise empty searcher and direct scorer construction separately.

The detached query check inspects absence of an additional rewrite. It does not establish unrestricted reuse of detached scores.

**Compared paths** · DocAndScoreQuery.java:90–95,216–222,235–257 and vector_query/tests.rs:963–1074

**Commits** · `d584d7192`

- tests.rs L963 (`crates/lucene-search/src/vector_query/tests.rs#L963`) · M82625, M82626

<a id="pfour-pfour-proportion"></a>
## Pfour proportion

Compute K times leaf share and variance in single precision, then add the scaled double-precision square root. Lower-bound at one and saturate at signed 32-bit maximum before truncation for ordinary positive shares.

Assumes valid proportions. A NaN proportion is handled by Rust max before conversion.

**Compared paths** · AbstractKnnVectorQuery.java:268–278,319–342 and vector_query.rs:112–132

**Commits** · `eb76a889c`

- vector_query.rs L112 (`crates/lucene-search/src/vector_query.rs#L112`) · M82627

<a id="pfour-pfour-reader-adapters"></a>
## Pfour reader adapters

Move the current graph reader, retired graph reader or older quantized reader into its corresponding enum variant. No per-vector conversion occurs in these adapters.

Rust type conversions model Java reader dispatch. Scoring is separate.

**Compared paths** · Lucene99HnswVectorsReader.java:320–338, Lucene90HnswVectorsReader.java:246–273, Lucene102BinaryQuantizedVectorsReader.java:302–320 and vector_query.rs:219–235

**Commits** · `7d2a9fec2`, `0f0aa1e0c`

- vector_query.rs L220 (`crates/lucene-search/src/vector_query.rs#L220`) · M82628, M82629, M82630

<a id="pfour-pfour-search"></a>
## Pfour search

Give patience and deadline decoration precedence over optional adaptive exploration. Otherwise dispatch current and retired readers or use the shared collector for empty and scan-only plans. Return ordered hits and termination state. Preserve the retired ordinal-as-document convention where indicated.

The adaptive collector is a Rust option. Collector width and visit limits are supplied by the caller.

**Compared paths** · Lucene99HnswVectorsReader.java:341–401, Lucene90HnswVectorsReader.java:246–273, TopKnnCollector.java:48–70 and vector_query.rs:294–352

**Commits** · `7d2a9fec2`, `0f0aa1e0c`, `5e1834e91`

- vector_query.rs L294 (`crates/lucene-search/src/vector_query.rs#L294`) · M82632, M82633

<a id="pfour-pfour-graph"></a>
## Pfour graph

Classify a missing graph metadata field separately from decoder errors. Resolve absent current graphs to exhaustive search, retain retired readers, select graph or no-search for older quantization, and allow a legacy binary scan only for float targets.

IVF and Faiss use separate float dispatch. A graph-less current field is distinct from an unknown field.

**Compared paths** · Lucene99HnswVectorsReader.java:320–369, Lucene102BinaryQuantizedVectorsReader.java:302–320 and vector_query.rs:357–412

**Commits** · `0f0aa1e0c`, `3b0b1c71a`, `debf2c167`, `38a938f4b`, `371eb698e`

- vector_query.rs L357 (`crates/lucene-search/src/vector_query.rs#L357`) · M82634, M82635

<a id="pfour-pfour-code-scorer"></a>
## Pfour code scorer

Only the current scalar-quantized variant with a nonempty code entry creates an owned quantized query scorer. Other cases return None for the caller to choose an alternative.

This method selects the code scorer. Final candidate rescoring depends on the outer search path.

**Compared paths** · Lucene104ScalarQuantizedVectorsReader.java:214–234,751–757 and vector_query.rs:417–433

**Commits** · `3b0b1c71a`

- vector_query.rs L417 (`crates/lucene-search/src/vector_query.rs#L417`) · M82636

<a id="pfour-pfour-doc-mask"></a>
## Pfour doc mask

Allocate a fixed bitmap for the nonnegative maxDoc, set each in-range ID and ignore negative or too-large IDs. Repetitions leave one bit. Storage follows maxDoc in words.

Explicit Rust helper for callers already holding IDs. Java iterator-based construction can select a representation by cost.

**Compared paths** · AcceptDocs.java:75–110 and vector_query.rs:443–451

**Commits** · `eb76a889c`

- vector_query.rs L443 (`crates/lucene-search/src/vector_query.rs#L443`) · M82637

<a id="pfour-pfour-query-trait"></a>
## Pfour query trait

The declarations expose field, K, borrowed float or byte target, beam width, visit limit, similarity constraint, filtered-search threshold, IVF probing and effort. The only default body disables exploration slack. Concrete query implementations return stored fields.

Trait requirements have no independent search bodies. Explicit effort, slack and IVF options extend the pinned Java interface.

**Compared paths** · AbstractKnnVectorQuery.java:54–72, KnnFloatVectorQuery.java:94–118, KnnByteVectorQuery.java:93–118, KnnSearchStrategy.java:57–83 and vector_query.rs:614–667

**Commits** · `eb76a889c`, `eda59257b`, `5d9dcc496`, `5e1834e91`, `09792c314`

- vector_query.rs L656 (`crates/lucene-search/src/vector_query.rs#L656`) · M82638, M82639, M82640, M82641, M82642, M82643, M82644, M82645, M82646, M82647

<a id="pfour-pfour-checks"></a>
## Pfour checks

Reject zero K. Convert Euclidean, dot product, cosine and maximum inner product to the pinned format ordinals 0 through 3 and back. Unknown reverse values produce None.

Rust K is unsigned. The conversion is independent of scorer or target validation.

**Compared paths** · AbstractKnnVectorQuery.java:64–70, Lucene94FieldInfosFormat.java:328–351 and vector_query.rs:676–708

**Commits** · `eb76a889c`

- vector_query.rs L676 (`crates/lucene-search/src/vector_query.rs#L676`) · M82648, M82649, M82650

<a id="pfour-pfour-resolution"></a>
## Pfour resolution

Look up the field by name, skip absent and non-vector fields, require codec metadata and matching encoding, requested similarity and target dimensions. Return field number and cloned flat entry. Name lookup traverses field metadata.

The preflight handles caller mistakes separately from decoder errors. A sparse entry can include monotonic block metadata.

**Compared paths** · FloatVectorValues.java:53–65, ByteVectorValues.java:53–65, KnnFloatVectorQuery.java:101–132 and vector_query.rs:719–779, codecs/field_infos.rs:557–559, codecs/vectors.rs:624–635

**Commits** · `eb76a889c`, `774c47c43`

- vector_query.rs L719 (`crates/lucene-search/src/vector_query.rs#L719`) · M82651

<a id="pfour-pfour-identity"></a>
## Pfour identity

Expose borrowed and owned ordinal masks uniformly. Skip masking without restrictions, borrow a sufficient live-only identity mask or intersect words with zero extension and a masked tail. Nonidentity mapping tries the document-side implementation before expanding ordinal IDs.

Allocation depends on identity, mask lengths and filter presence. The full-map fallback visits each vector ordinal.

**Compared paths** · AcceptDocs.java:75–108, KnnVectorValues.java:75–91, OffHeapFloatVectorValues.java:164–171 and vector_query.rs:802–896

**Commits** · `eb76a889c`, `db6423472`, `f272cb854`

- vector_query.rs L802 (`crates/lucene-search/src/vector_query.rs#L802`) · M82652, M82653, M82654

<a id="pfour-pfour-doc-ords"></a>
## Pfour doc ords

Select rank traversal at filter cardinality at least floor(vector count divided by 16), otherwise seek matching documents with a monotone cursor. Live-only mode starts with all ordinals and removes deletions unless the live mask is short. Rank traversal materializes field words, intersects filter and live bits and computes ordinal from preceding population.

Rank storage spans the larger of filter length and the final vector document in words, plus ordinal bits. The cursor path and lazy Java ordinal view have different costs.

**Compared paths** · OffHeapFloatVectorValues.java:249–268, KnnVectorValues.java:75–91 and vector_query.rs:919–1026

**Commits** · `f272cb854`, `ea3011c85`

- vector_query.rs L919 (`crates/lucene-search/src/vector_query.rs#L919`) · M82655, M82656

<a id="pfour-pfour-exact"></a>
## Pfour exact

Keep a queue bounded by min(K,cost), visit accepted ordinals in ascending batches, optionally read ahead and score before polling timeout. Discard a timed-out batch and skip collection if its maximum cannot improve the queue. Ascending ordinal order preserves earlier ties.

Assumes nonnegative finite scores and ordered document mapping. Cancellation boundaries depend on batch size.

**Compared paths** · AbstractKnnVectorQuery.java:356–410, RandomVectorScorer.java:47–54 and vector_query.rs:1041–1096

**Commits** · `eb76a889c`, `92d8abbb6`, `134b6e3d9`

- vector_query.rs L1041 (`crates/lucene-search/src/vector_query.rs#L1041`) · M82657

<a id="pfour-pfour-walk-cost"></a>
## Pfour walk cost

Estimate unfiltered visits as log of size times collector width. Compare to accepted scan cost divided by four with selectivity and gain factors. Return walk, scan or a probe with the estimated visit budget. Planning is constant-time.

Additional Rust model. A probe can be bypassed for decorated collectors. No measured recall or cost inference.

**Compared paths** · AbstractKnnVectorQuery.java:278–298, Lucene99HnswVectorsReader.java:353–369 and vector_query.rs:1102–1159

**Commits** · `5e1834e91`

- vector_query.rs L1145 (`crates/lucene-search/src/vector_query.rs#L1145`) · M82658

<a id="pfour-pfour-read-ahead"></a>
## Pfour read ahead

Count accepted bits in a bounded half-open ordinal span using masked first and final words. Issue a read hint only for at least 64 accepted ordinals and advance the covered limit either way. Work grows with words in the span.

Rust I/O hint. Java comparison covers scoring batches, without assuming an equivalent operating-system hint.

**Compared paths** · AbstractKnnVectorQuery.java:373–385, RandomVectorScorer.java:37–54 and vector_query.rs:1166–1207

**Commits** · `134b6e3d9`

- vector_query.rs L1174 (`crates/lucene-search/src/vector_query.rs#L1174`) · M82659, M82660

<a id="pfour-pfour-controls"></a>
## Pfour controls

Treat elapsed deadlines or cancellation as a stop. Accept positive finite nonunit effort overrides and scale counts upward by ceiling in double precision with a user floor and minimum of one.

Polling sites are caller-specific. Search effort is a Rust control separate from Java timeouts.

**Compared paths** · TimeLimitingKnnCollectorManager.java:40–71 and vector_query.rs:1261–1278

**Commits** · `e795e7001`, `41699113a`, `09792c314`

- vector_query.rs L1261 (`crates/lucene-search/src/vector_query.rs#L1261`) · M82661, M82662, M82663

<a id="pfour-pfour-decorators"></a>
## Pfour decorators

Short-circuit empty population or K. Wrap the bounded collector with patience, time limit, both in that order or neither. Unwrap after the graph operation and combine the delegated partial flag with deadline expiry where present.

A patience stop can have distinct completion semantics from visit exhaustion. Polling frequency is reader-dependent.

**Compared paths** · TimeLimitingKnnCollectorManager.java:40–71, HnswQueueSaturationCollector.java:53–92 and vector_query.rs:1287–1337

**Commits** · `e795e7001`, `92d8abbb6`

- vector_query.rs L1287 (`crates/lucene-search/src/vector_query.rs#L1287`) · M82664

<a id="pfour-pfour-dispatch"></a>
## Pfour dispatch

Select the parent-aware, general grouped or ordinary search implementation, forwarding mapping, mask, graph and leaf plan. The ordinary route supplies no second scorer here.

Group-by-field is an extension. This dispatch makes no independent copy of the vector array.

**Compared paths** · AbstractKnnVectorQuery.java:240–298, DiversifyingChildrenFloatKnnVectorQuery.java:106–156,165–179 and vector_query.rs:1361–1387

**Commits** · `7d2a9fec2`, `412267c52`, `c572ba2db`, `3b0b1c71a`

- vector_query.rs L1361 (`crates/lucene-search/src/vector_query.rs#L1361`) · M82665

<a id="pfour-pfour-scorer-proxy"></a>
## Pfour scorer proxy

Forward scalar and bulk score, ordinal limit, prefetch, read-ahead span and directional read hints to a borrowed dynamic scorer. Batch output is written to the caller's buffer.

Constant forwarding work per method beyond delegated behavior. Memory advice is an extension.

**Compared paths** · RandomVectorScorer.java:28–59 and vector_query.rs:1390–1419

**Commits** · `debf2c167`, `134b6e3d9`

- vector_query.rs L1393 (`crates/lucene-search/src/vector_query.rs#L1393`) · M82666, M82667, M82668, M82669, M82670, M82671

<a id="pfour-pfour-search-leaf"></a>
## Pfour search leaf

Resolve leaf similarity and graph first. Try IVF grouping or raw fallback, disk or Faiss where eligible. Build ordinal maps and mask for other float and byte routes. Retired quantization supplies a scorer directly. Current scalar codes and graph-backed extension codes can provide candidates to a second float scorer outside diversification.

The selected path depends on codec, target and grouping. An available raw vector is significant to candidate rescoring.

**Compared paths** · KnnFloatVectorQuery.java:101–132, KnnByteVectorQuery.java:100–130, Lucene104ScalarQuantizedVectorsReader.java:214–239,751–757 and vector_query.rs:1604–1799

**Commits** · `eb76a889c`, `3b0b1c71a`, `5d9dcc496`, `e6ef0dec7`, `38a938f4b`, `371eb698e`

- vector_query.rs L1604 (`crates/lucene-search/src/vector_query.rs#L1604`) · M82673

<a id="pfour-pfour-partitions"></a>
## Pfour partitions

Use the larger of leaf and search-wide passing counts to decide whether the partition qualifies for exact scoring at 32 times the accepted target. Extract at most 256 contiguous filter runs, binary search these for each inclusive cluster interval and retain intersecting clusters.

Rust IVF extension with Java filtered exact selection as the conceptual comparison. Too many runs disables cluster narrowing.

**Compared paths** · AbstractKnnVectorQuery.java:265–298 and vector_query.rs:1832–1890

**Commits** · `f438956af`, `0f1601a98`

- vector_query.rs L1846 (`crates/lucene-search/src/vector_query.rs#L1846`) · M82674, M82675

<a id="pfour-pfour-ivf"></a>
## Pfour ivf

Choose probes and rerank capacity using effort and expected group spread. For sparse vector filters, count directly or estimate coverage by stepping through accepted documents. Compare estimated probe and exact costs, optionally restrict clusters, and widen probes or group spread while short. Map results and rescore non-F32 hits in document order before score sorting.

Rust-only IVF. Exact delegation, widening and termination depend on filter, candidate and grouping parameters. Estimates do not prove nearest-neighbor recall.

**Compared paths** · AbstractKnnVectorQuery.java:240–298,356–410 and vector_query.rs:1908–2195

**Commits** · `5d9dcc496`, `0f1601a98`, `e6ef0dec7`, `c572ba2db`, `f438956af`, `09792c314`

- vector_query.rs L1908 (`crates/lucene-search/src/vector_query.rs#L1908`) · M82676

