# HNSW merge fixtures and filtered search

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs39-pc39_visit_budget"></a>
## Pc39 visit budget

For a 200-node line with M=8 and the even nodes accepted, request five hits at a range of visit limits and check the counted visits against each limit.

Uses automatic entry selection and this one graph. The assertions concern counts, without ranking or seeded entry checks.

**Compared paths** · hnsw/tests.rs:597–616 ↔ FilteredHnswGraphSearcher.java:119–138,190–216

**Commits** · `9f565b464`, `eda59257b`

- tests.rs L597 (`crates/lucene-codecs/src/hnsw/tests.rs#L597`) · M53296

<a id="pcodecs39-pc39_entry_points"></a>
## Pc39 entry points

Check the -1 entry and absent search hits on the empty graph, and exercise a two-visit cutoff on the upper levels of a populated graph.

The cutoff case checks the entry sentinel only.

**Compared paths** · hnsw/tests.rs:619–650 ↔ HnswGraphSearcher.java:222–272

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L619 (`crates/lucene-codecs/src/hnsw/tests.rs#L619`) · M53297, M53298

<a id="pcodecs39-pc39_minimum_degree"></a>
## Pc39 minimum degree

Build a 40-node graph at M=1 and require one hit.

Limited to usability at minimum connectivity. No recall bound.

**Compared paths** · hnsw/tests.rs:655–665 ↔ HnswGraphBuilder.java:195–215, Lucene99HnswVectorsFormat.java:271–277

**Commits** · `03b6c7c59`, `15e7c6fc0`, `f52e66566`

- tests.rs L655 (`crates/lucene-codecs/src/hnsw/tests.rs#L655`) · M53299

<a id="pcodecs39-pc39_diversity"></a>
## Pc39 diversity

Compare candidate distance with a selected neighbor for rejection, acceptance and empty-set controls. Separately check graph size after two insertions.

Admission and partial access only. No replacement-order oracle.

**Compared paths** · hnsw/tests.rs:670–698 ↔ HnswGraphBuilder.java:264,414–422,521–546

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L670 (`crates/lucene-codecs/src/hnsw/tests.rs#L670`) · M53300, M53301

<a id="pcodecs39-pc39_next_float"></a>
## Pc39 next float

Check successors of negative infinity and zero exactly and a strict increase from one.

No bit-exact assertion at one.

**Compared paths** · hnsw/tests.rs:701–705 ↔ HnswGraphSearcher.java:304–319

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L701 (`crates/lucene-codecs/src/hnsw/tests.rs#L701`) · M53302

<a id="pcodecs39-pc39_structure_helpers"></a>
## Pc39 structure helpers

Read ordered adjacency into per-level records. Check dense base membership, nesting of upper node lists, degree budgets, ranges, self-edges and duplicate links.

The tests materialize adjacency for comparison. Structural checks alone cannot establish search recall.

**Compared paths** · hnsw/tests.rs:713–774 ↔ OnHeapHnswGraph.java:116–165,259–285, InitializedHnswGraphBuilder.java:341–392

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L713 (`crates/lucene-codecs/src/hnsw/tests.rs#L713`) · M53303, M53304

<a id="pcodecs39-pc39_join_set"></a>
## Pc39 join set

Compute a join set on 400 line points. Check small size and coverage of non-isolated outsiders, six degree boundaries and packed gain ordering with four round trips.

Checking at least one selected neighbor is weaker than rederiving all requested multiplicities.

**Compared paths** · hnsw/tests.rs:777–828 ↔ UpdateGraphsUtils.java:42–128

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L777 (`crates/lucene-codecs/src/hnsw/tests.rs#L777`) · M53305, M53306, M53307

<a id="pcodecs39-pc39_copy_map"></a>
## Pc39 copy map

Compare the entry, levels and adjacency lists on an identity copy. Relabel arcs by the permutation in a second copy and compare node records while preserving neighbor order.

No deletion or reconnection in these cases.

**Compared paths** · hnsw/tests.rs:835–900 ↔ InitializedHnswGraphBuilder.java:341–379

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L835 (`crates/lucene-codecs/src/hnsw/tests.rs#L835`) · M53308, M53309

<a id="pcodecs39-pc39_removal_merge"></a>
## Pc39 removal merge

Remove every third ordinal via the map, compact survivors and require structural validity and no isolated nodes.

No exact post-repair graph comparison.

**Compared paths** · hnsw/tests.rs:907–939 ↔ InitializedHnswGraphBuilder.java:303–315,381–414

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L907 (`crates/lucene-codecs/src/hnsw/tests.rs#L907`) · M53310

<a id="pcodecs39-pc39_multiple_graphs"></a>
## Pc39 multiple graphs

Combine 300 and 200 disjoint ordinals, check membership and four target lookups within ten hits. Exercise uninitialized ordinal insertion with 200 of 250 nodes prebuilt.

Only four targets and a contiguous uninitialized tail.

**Compared paths** · hnsw/tests.rs:946–1020 ↔ MergingHnswGraphBuilder.java:167–179,197–230

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L946 (`crates/lucene-codecs/src/hnsw/tests.rs#L946`) · M53311, M53312

<a id="pcodecs39-pc39_merge_inputs"></a>
## Pc39 merge inputs

Exercise missing sources or maps, short primary and secondary maps, and a short initialized bitset. The length-50 identity control expects success.

Tests input shape separately from value bounds.

**Compared paths** · hnsw/tests.rs:1023–1081,1222–1263 ↔ MergingHnswGraphBuilder.java:136–179, InitializedHnswGraphBuilder.java:347–360

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L1023 (`crates/lucene-codecs/src/hnsw/tests.rs#L1023`) · M53313, M53329, M53330

<a id="pcodecs39-pc39_overfull"></a>
## Pc39 overfull

Use a 64-node two-level view with entry zero, M=8, and nine upper-level arcs. Expect a corrupt metadata error during copy.

Injected graph view tests the level-specific limit outside byte decoding.

**Compared paths** · hnsw/tests.rs:1087–1135 ↔ InitializedHnswGraphBuilder.java:365–389

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L1087 (`crates/lucene-codecs/src/hnsw/tests.rs#L1087`) · M53314, M53315, M53316, M53317, M53318, M53319, M53320

<a id="pcodecs39-pc39_wild_arcs"></a>
## Pc39 wild arcs

Supply a 16-node one-level view at M=4 with configurable destinations and counts. Require errors for negative and out-of-range IDs and a list exceeding the bulk buffer.

Checks the ordinary graph walk using synthetic adjacency.

**Compared paths** · hnsw/tests.rs:1147–1214 ↔ HnswGraphSearcher.java:322–340

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L1147 (`crates/lucene-codecs/src/hnsw/tests.rs#L1147`) · M53321, M53322, M53323, M53324, M53325, M53326, M53327, M53328

<a id="pcodecs39-pc39_one_link_merge"></a>
## Pc39 one link merge

Remove odd ordinals from an M=1 graph of size 64 and require merge completion with 32 survivors.

Size and return only. No separate deadline or topology assertions.

**Compared paths** · hnsw/tests.rs:1275–1300 ↔ InitializedHnswGraphBuilder.java:305–313,434–482

**Commits** · `eb76a889c`, `03b6c7c59`, `f52e66566`

- tests.rs L1275 (`crates/lucene-codecs/src/hnsw/tests.rs#L1275`) · M53331

<a id="pcodecs39-pc39_builder_inputs"></a>
## Pc39 builder inputs

Check oversized M and beam widths of zero and above the format maximum when constructing with a graph.

The Java format and builder validate at different layers.

**Compared paths** · hnsw/tests.rs:1308–1337 ↔ Lucene99HnswVectorsFormat.java:271–279, HnswGraphBuilder.java:195–200

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L1308 (`crates/lucene-codecs/src/hnsw/tests.rs#L1308`) · M53332

<a id="pcodecs39-pc39_partial_space"></a>
## Pc39 partial space

Copy 300 nodes into 340 slots and compare entry, levels and arcs. Distinguish occupied count from the last fixed slot and highest ID of a growing graph.

Partial graphs need scratch addressability beyond the number of occupied nodes.

**Compared paths** · hnsw/tests.rs:1343–1364,1566–1575 ↔ InitializedHnswGraphBuilder.java:186–220, OnHeapHnswGraph.java:116–125

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L1343 (`crates/lucene-codecs/src/hnsw/tests.rs#L1343`) · M53333, M53346

<a id="pcodecs39-pc39_repair_floor"></a>
## Pc39 repair floor

Use reciprocal one-plus-squared-distance on 128 deterministic 16D points with a mutable query ordinal. Force one lost link from degree ten, check disconnection despite nine surviving links, then require recovery to at least ten.

Isolates the cumulative floor at base degree budget 32 from the proportional loss rule.

**Compared paths** · hnsw/tests.rs:1376–1464 ↔ RandomVectorScorer.java:32–59, InitializedHnswGraphBuilder.java:381–414

**Commits** · `db5480c51`, `03b6c7c59`

- tests.rs L1376 (`crates/lucene-codecs/src/hnsw/tests.rs#L1376`) · M53334, M53335, M53336, M53337

<a id="pcodecs39-pc39_promote"></a>
## Pc39 promote

Delete upper-level members except the entry on a 600-node graph with M=16. Check majority survival and level-one growth above a singleton.

No assertion of exact promotion set or distribution.

**Compared paths** · hnsw/tests.rs:1471–1516 ↔ InitializedHnswGraphBuilder.java:434–482

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L1471 (`crates/lucene-codecs/src/hnsw/tests.rs#L1471`) · M53338

<a id="pcodecs39-pc39_bad_node"></a>
## Pc39 bad node

A four-node synthetic view reports ordinal 999 in its node listing. Require an error when remapping this source node.

Targets the source side of the ordinal map.

**Compared paths** · hnsw/tests.rs:1521–1559 ↔ InitializedHnswGraphBuilder.java:347–360

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L1521 (`crates/lucene-codecs/src/hnsw/tests.rs#L1521`) · M53339, M53340, M53341, M53342, M53343, M53344, M53345

<a id="pcodecs39-pc39_cancellation_fixture"></a>
## Pc39 cancellation fixture

Compare the early termination flags of a finite and an unlimited collector before and after cancellation of an entered Rust scope.

Tests collector predicates directly. No graph walk or query construction.

**Compared paths** · hnsw/tests.rs:1578–1593 ↔ AbstractKnnCollector.java:30–67

**Commits** · `41699113a`

- tests.rs L1578 (`crates/lucene-codecs/src/hnsw/tests.rs#L1578`) · M53347

<a id="pcodecs39-pc39_connection_bound"></a>
## Pc39 connection bound

Accept 1 through 512 inclusive. Make the diagnostic lazily on an invalid value.

The later pin reinstates acceptance of one.

**Compared paths** · hnsw.rs:87–97 ↔ Lucene99HnswVectorsFormat.java:102,271–277

**Commits** · `15e7c6fc0`, `f52e66566`

- hnsw.rs L91 (`crates/lucene-codecs/src/hnsw.rs#L91`) · M53348

<a id="pcodecs39-pc39_read_ahead"></a>
## Pc39 read ahead

Default random prefetch and sequential advice hooks do nothing. Opt-in row helpers target about one MiB with at least one row, clamp ordinals, saturate byte offsets and advise only a valid subslice.

Rust-specific I/O hints outside the scoring contract. Benefit depends on the scorer, mapping and workload.

**Compared paths** · hnsw.rs:116–135,151–169 ↔ RandomVectorScorer.java:34–59

**Commits** · `72d1c77fb`, `134b6e3d9`, `66fde3b4d`

- hnsw.rs L122 (`crates/lucene-codecs/src/hnsw.rs#L122`) · M53349, M53350, M53353, M53354, M53355

<a id="pcodecs39-pc39_scorer"></a>
## Pc39 scorer

Expose per-node scoring, ordinal extent and a mutable scoring origin. Default bulk scoring prefetches multiple requests, fills scores in order and reduces from negative infinity in one pass.

Caller supplies sufficient output space. Floating-point max behavior on NaN differs. The ordinary comparison assumes finite similarities.

**Compared paths** · hnsw.rs:145–149,171–199 ↔ RandomVectorScorer.java:34–59, UpdateableRandomVectorScorer.java:37

**Commits** · `eb76a889c`, `72d1c77fb`

- hnsw.rs L146 (`crates/lucene-codecs/src/hnsw.rs#L146`) · M53351, M53352, M53356, M53357

<a id="pcodecs39-pc39_queue_order"></a>
## Pc39 queue order

Choose min or max ordering, pair sortable float bits with the complemented node ID and invert the packed key for reversed ordering. Decode fields after undoing the transformation.

Equal scores favor the lower node ID. Heap ordering is separate from any earlier competitive gate.

**Compared paths** · hnsw.rs:221–255 ↔ NeighborQueue.java:30–79

**Commits** · `eb76a889c`

- hnsw.rs L221 (`crates/lucene-codecs/src/hnsw.rs#L221`) · M53358, M53359, M53360, M53361, M53362

<a id="pcodecs39-pc39_queue_ops"></a>
## Pc39 queue ops

Delegate size, growing insertion, bounded competitive insertion, pop and root access to the packed heap. Snapshot node IDs by walking the heap and clear for reuse.

Snapshot costs linear time and fresh output storage. Heap order does not imply sorted hits.

**Compared paths** · hnsw.rs:257–295 ↔ NeighborQueue.java:79–176

**Commits** · `eb76a889c`

- hnsw.rs L257 (`crates/lucene-codecs/src/hnsw.rs#L257`) · M53363, M53364, M53365, M53366, M53367, M53368, M53369, M53370

<a id="pcodecs39-pc39_collector_state"></a>
## Pc39 collector state

Store requested K, heap capacity of at least one, zero visited count and visit limit. The unlimited constructor supplies the maximum u64. Check the numerical cap and poll request cancellation only for finite limits.

The visit counter and the number of retained hits are independent. The constructor accepts zero K at this layer.

**Compared paths** · hnsw.rs:315–343 ↔ AbstractKnnCollector.java:30–67, TopKnnCollector.java:44–71

**Commits** · `eb76a889c`, `41699113a`

- hnsw.rs L315 (`crates/lucene-codecs/src/hnsw.rs#L315`) · M53371, M53372, M53373, M53374, M53375

