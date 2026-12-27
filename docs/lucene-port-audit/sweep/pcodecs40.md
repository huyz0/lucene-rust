# HNSW graph storage, collectors and traversal

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs40-pc40_visitcounter"></a>
## Pc40 visitcounter

Saturating u64 charge, then separate count and limit accessors track Java long counters.

Difference on overflow outside normal visit populations. Bulk charging remains caller controlled.

**Compared paths** · lucene-codecs/src/hnsw.rs:345–360 ↔ AbstractKnnCollector.java:49–62

**Commits** · `eb76a889c`

- hnsw.rs L345 (`crates/lucene-codecs/src/hnsw.rs#L345`) · M53376, M53377, M53378

<a id="pcodecs40-pc40_collectorheap"></a>
## Pc40 collectorheap

Overflow insert delegates heap tie handling. Competitive floor becomes top score at k, previously negative infinity.

No extra frontier copy per collect. Assumes positive k.

**Compared paths** · lucene-codecs/src/hnsw.rs:362–372 ↔ TopKnnCollector.java:49–56

**Commits** · `eb76a889c`

- hnsw.rs L362 (`crates/lucene-codecs/src/hnsw.rs#L362`) · M53379, M53380

<a id="pcodecs40-pc40_collectorpop"></a>
## Pc40 collectorpop

Clear resets count and queue. Pop and minimum read worst first. Trim to k copies heap nodes without sorting. Consuming results reverse drained tuples.

Rust combines build and query operations, exposes no Java total-hit relation here. Destructive materialization proportional to retained hits.

**Compared paths** · lucene-codecs/src/hnsw.rs:375–408 ↔ HnswGraphBuilder.java:847–870,TopKnnCollector.java:59–73

**Commits** · `eb76a889c`

- hnsw.rs L375 (`crates/lucene-codecs/src/hnsw.rs#L375`) · M53381, M53382, M53383, M53384, M53385

<a id="pcodecs40-pc40_collecttrait"></a>
## Pc40 collecttrait

Abstracts k, stop, charge, count and limit, insertion, floor and block hook. Result extraction and strategy selection live outside this trait.

Default block notification does nothing. Query collectors can override stop behavior without replacing traversal.

**Compared paths** · lucene-codecs/src/hnsw.rs:420–436 ↔ KnnCollector.java:39–94

**Commits** · `e795e7001`

- hnsw.rs L420 (`crates/lucene-codecs/src/hnsw.rs#L420`) · M53386, M53387, M53388, M53389, M53390, M53391, M53392, M53393

<a id="pcodecs40-pc40_collectforward"></a>
## Pc40 collectforward

Concrete forwarding preserves heap and counters. Delegated stop additionally consults request state only with finite limit.

Unlimited sentinel also used for builders. No implied cancellation on that path.

**Compared paths** · lucene-codecs/src/hnsw.rs:440–460 ↔ AbstractKnnCollector.java:44–75,TopKnnCollector.java:49–56

**Commits** · `e795e7001`, `41699113a`

- hnsw.rs L440 (`crates/lucene-codecs/src/hnsw.rs#L440`) · M53394, M53395, M53396, M53397, M53398, M53399, M53400

<a id="pcodecs40-pc40_neighborlayout"></a>
## Pc40 neighborlayout

Parallel i32 and f32 vectors reserve maximum degree immediately. Size, bound, active nodes slice and indexed score read in place.

Fewer list growths at high occupancy, more reserved slots than Java initial one eighth for light lists.

**Compared paths** · lucene-codecs/src/hnsw.rs:482–509 ↔ NeighborArray.java:48–63,NeighborArray.java:202–225,NeighborArray.java:335

**Commits** · `48a49e239`, `eb76a889c`

- hnsw.rs L482 (`crates/lucene-codecs/src/hnsw.rs#L482`) · M53401, M53402, M53403, M53404, M53405

<a id="pcodecs40-pc40_neighborappend"></a>
## Pc40 neighborappend

Ordered push checks order in debug, unordered appends extend tail. Clear retains storage. Paired removal adjusts sorted length.

Capacity assertion for invalid overfill. Interior removal shifts both arrays.

**Compared paths** · lucene-codecs/src/hnsw.rs:515–564 ↔ NeighborArray.java:68–101,NeighborArray.java:225–255

**Commits** · `eb76a889c`

- hnsw.rs L515 (`crates/lucene-codecs/src/hnsw.rs#L515`) · M53406, M53407, M53408, M53409

<a id="pcodecs40-pc40_neighborsort"></a>
## Pc40 neighborsort

Append until full then set owner scorer and discard worst. Sort records inserted positions, adjusts earlier positions and sorts the index list.

Quadratic bookkeeping in unchecked count also in Java. Rust usize scratch wider than int on 64 bit.

**Compared paths** · lucene-codecs/src/hnsw.rs:570–625 ↔ NeighborArray.java:119–163

**Commits** · `eb76a889c`

- hnsw.rs L570 (`crates/lucene-codecs/src/hnsw.rs#L570`) · M53410, M53411

<a id="pcodecs40-pc40_neighborinsert"></a>
## Pc40 neighborinsert

Resolve NaN score on demand. Ascending total ordering then rightmost tie and descending binary search locate insertion. Paired removes and inserts shift unchecked tail twice.

Extra movement scales quadratically with unchecked count. Common one-new-edge case avoids that tail.

**Compared paths** · lucene-codecs/src/hnsw.rs:628–691 ↔ NeighborArray.java:164–195,NeighborArray.java:257–285

**Commits** · `eb76a889c`

- hnsw.rs L628 (`crates/lucene-codecs/src/hnsw.rs#L628`) · M53412, M53413, M53414

<a id="pcodecs40-pc40_neighbordiversity"></a>
## Pc40 neighbordiversity

Visit candidates worst first. Newly unchecked candidates test all nearer neighbors, established ones test only newly inserted nearer positions. Reject at greater or equal similarity, fallback last.

Pair scoring can be quadratic at large M, constrained by per-level budgets.

**Compared paths** · lucene-codecs/src/hnsw.rs:697–768 ↔ NeighborArray.java:287–333

**Commits** · `eb76a889c`

- hnsw.rs L697 (`crates/lucene-codecs/src/hnsw.rs#L697`) · M53415, M53416

<a id="pcodecs40-pc40_graphview"></a>
## Pc40 graphview

Size, levels, entry and M parameterize traversal. Default max ID assumes dense numbering. Caller scratch replaces seek and next cursor, optional prefetch defaults empty. Sorted level API returns owned ordinals.

Separates mutable traversal from graph. Implementations may materialize full levels and neighbor lists.

**Compared paths** · lucene-codecs/src/hnsw.rs:785–819 ↔ HnswGraph.java:43–159

**Commits** · `eb76a889c`, `72d1c77fb`

- hnsw.rs L785 (`crates/lucene-codecs/src/hnsw.rs#L785`) · M53417, M53418, M53419, M53420, M53421, M53422, M53423, M53424

<a id="pcodecs40-pc40_graphconstruct"></a>
## Pc40 graphconstruct

Positive bounded M sets M+1 and 2M+1 capacities with an overflow slot. Empty sentinel entry with initial entry level one. Fixed constructor reserves empty level vectors per ordinal.

Fixed table scales with expected population before links. Growing table supports incremental indexing.

**Compared paths** · lucene-codecs/src/hnsw.rs:850–886 ↔ OnHeapHnswGraph.java:65–138

**Commits** · `eb76a889c`

- hnsw.rs L850 (`crates/lucene-codecs/src/hnsw.rs#L850`) · M53425, M53426

<a id="pcodecs40-pc40_graphadd"></a>
## Pc40 graphadd

Reject negative and out-of-table fixed ordinals, grow dynamic slots and count first use. Reserve levels, fill through target then replace target. Neighbor access indexes directly, existence uses level length.

Top-down construction creates and replaces lists. Caller must populate lower levels before treating slots as initialized.

**Compared paths** · lucene-codecs/src/hnsw.rs:894–950 ↔ OnHeapHnswGraph.java:138–201

**Commits** · `48a49e239`, `eb76a889c`

- hnsw.rs L894 (`crates/lucene-codecs/src/hnsw.rs#L894`) · M53427, M53428, M53429, M53430

<a id="pcodecs40-pc40_graphrenumber"></a>
## Pc40 graphrenumber

Validate dense permutation, move owned lists to new outer slots and translate endpoints and entry in place. Java exposes remapped graph view.

Linear in nodes plus edges. Outer tables overlap during move, existing inner buffers survive. Consumes original graph.

**Compared paths** · lucene-codecs/src/hnsw.rs:960–1004 ↔ Lucene99HnswVectorsWriter.java:327–400

**Commits** · `7cdaec8bc`

- hnsw.rs L960 (`crates/lucene-codecs/src/hnsw.rs#L960`) · M53431

<a id="pcodecs40-pc40_graphentry"></a>
## Pc40 graphentry

Set only absent entry, promote conditional on expected previous level. Exclusive mutable graph replaces Java atomic entry updates.

Same sequential stale-level rejection. No parallel mutation guarantee.

**Compared paths** · lucene-codecs/src/hnsw.rs:1007–1042 ↔ OnHeapHnswGraph.java:223–256

**Commits** · `eb76a889c`

- hnsw.rs L1007 (`crates/lucene-codecs/src/hnsw.rs#L1007`) · M53432, M53433

<a id="pcodecs40-pc40_graphstats"></a>
## Pc40 graphstats

Report population, entry level plus one, entry ordinal and M. Maximum tracks fixed extent or greatest added ordinal independently from count.

Construction holes require search scratch sized by maximum rather than count.

**Compared paths** · lucene-codecs/src/hnsw.rs:1046–1080 ↔ OnHeapHnswGraph.java:110–137,OnHeapHnswGraph.java:193–215

**Commits** · `eb76a889c`

- hnsw.rs L1046 (`crates/lucene-codecs/src/hnsw.rs#L1046`) · M53434, M53435, M53436, M53437, M53438

<a id="pcodecs40-pc40_graphread"></a>
## Pc40 graphread

Copy neighbor slice into reusable scratch. Prefetch level storage. Dense zero range and ascending upper membership scans materialize level IDs.

Assumes completed dense graph for level zero. Upper scans avoid persistent cache but repeat over all slots.

**Compared paths** · lucene-codecs/src/hnsw.rs:1082–1108 ↔ OnHeapHnswGraph.java:167–191,OnHeapHnswGraph.java:260–297,HnswGraph.java:149–159

**Commits** · `eb76a889c`, `72d1c77fb`

- hnsw.rs L1082 (`crates/lucene-codecs/src/hnsw.rs#L1082`) · M53439, M53440, M53441

<a id="pcodecs40-pc40_visitestimate"></a>
## Pc40 visitestimate

Natural log of graph size times k narrowed to i32 as in Java.

Heuristic omits degree and data distribution, determines routing rather than hard visit bound.

**Compared paths** · lucene-codecs/src/hnsw.rs:1118–1120 ↔ HnswGraphSearcher.java:56–58

**Commits** · `eb76a889c`

- hnsw.rs L1118 (`crates/lucene-codecs/src/hnsw.rs#L1118`) · M53442

<a id="pcodecs40-pc40_visitscratch"></a>
## Pc40 visitscratch

Fixed bits and logical length. Test directly, log first touch per word. Grow with slack or clear logged words, switching to full reset above one sixteenth.

Builder reuse avoids repeated whole clears for sparse touches. Fresh query still allocates dense bits as VEC01 documents.

**Compared paths** · lucene-codecs/src/hnsw.rs:1148–1204 ↔ HnswGraphSearcher.java:68–72,HnswGraphSearcher.java:369–381

**Commits** · `56efe64f5`

- hnsw.rs L1148 (`crates/lucene-codecs/src/hnsw.rs#L1148`) · M53443, M53444, M53445, M53446, M53447

<a id="pcodecs40-pc40_graphsearch"></a>
## Pc40 graphsearch

Construct max candidate heap with minimum one slot and dense visited set. Find entry then descend into level zero only with valid result.

Bulk scratch deferred until needed. No entry suppresses base search.

**Compared paths** · lucene-codecs/src/hnsw.rs:1219–1243 ↔ HnswGraphSearcher.java:77–84,AbstractHnswGraphSearcher.java:75–85

**Commits** · `56efe64f5`, `e795e7001`, `eb76a889c`

- hnsw.rs L1219 (`crates/lucene-codecs/src/hnsw.rs#L1219`) · M53448, M53449

<a id="pcodecs40-pc40_graphseed"></a>
## Pc40 graphseed

Reject empty slice and out-of-range ordinals, delegate directly to base search. Java materializes iterator into array and asserts upper bound.

Borrowed seeds save staging for ordinary seeded search. No duplicate elimination here.

**Compared paths** · lucene-codecs/src/hnsw.rs:1280–1303 ↔ SeededHnswGraphSearcher.java:38–76

**Commits** · `e795e7001`, `d82040f6e`

- hnsw.rs L1280 (`crates/lucene-codecs/src/hnsw.rs#L1280`) · M53450

<a id="pcodecs40-pc40_graphfilter"></a>
## Pc40 graphfilter

Validate filter size against capacity. Derive rounded exploration and score bounds from ratio and M. Copy nonempty seeds or descend for singleton. Helper checks seed bounds.

Seed storage proportional to supplied count. Dense visitation even where Java estimates sparse storage. Search loop separate.

**Compared paths** · lucene-codecs/src/hnsw.rs:1318–1370 ↔ FilteredHnswGraphSearcher.java:51–101,SeededHnswGraphSearcher.java:38–76

**Commits** · `eda59257b`

- hnsw.rs L1318 (`crates/lucene-codecs/src/hnsw.rs#L1318`) · M53451

<a id="pcodecs40-pc40_graphscratch"></a>
## Pc40 graphscratch

Widen max ID plus one and twice M. Clear candidates and visited, grow paired bulk buffers only when short.

Storage follows greatest capacity seen. Avoids signed width arithmetic on unusual graph metadata.

**Compared paths** · lucene-codecs/src/hnsw.rs:1530–1553 ↔ HnswGraphSearcher.java:229,HnswGraphSearcher.java:369–381

**Commits** · `eb76a889c`, `56efe64f5`

- hnsw.rs L1530 (`crates/lucene-codecs/src/hnsw.rs#L1530`) · M53453, M53454, M53455

<a id="pcodecs40-pc40_graphdescent"></a>
## Pc40 graphdescent

Empty and single-level shortcuts. Score entry once then skip visited friends across upper levels, check bounds and batch-score fresh neighbors. Strict improvements move entry. Stop returns unknown entry.

Both charge entire batch after scoring. Small remaining visit allowance can be exceeded before returning no entry.

**Compared paths** · lucene-codecs/src/hnsw.rs:1562–1653 ↔ HnswGraphSearcher.java:222–270

**Commits** · `eb76a889c`, `b6f54d6a1`, `e795e7001`, `d82040f6e`

- hnsw.rs L1562 (`crates/lucene-codecs/src/hnsw.rs#L1562`) · M53456

