# Published HNSW views, graph diagnostics and vector fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs42-pc42_publish"></a>
## Pc42 publish

Check ordinal increment and ensure storage, insert before publishing prefix. Borrow graph or exclusively access scorer.

Realtime publication extends Java builder. Assumes sequential ordinals as discussed in EX740.

**Compared paths** · hnsw_concurrent.rs:710–731 vs HnswGraphBuilder.java:414–423

**Commits** · `185748520`

- hnsw_concurrent.rs L710 (`crates/lucene-codecs/src/hnsw_concurrent.rs#L710`) · M53538, M53539, M53540

<a id="pcodecs42-pc42_extent"></a>
## Pc42 extent

Report stored prefix limit and entry height plus one, delegate M and cap maximum ID at limit minus one.

Empty prefix reports minus one maximum.

**Compared paths** · hnsw_concurrent.rs:747–780 vs OnHeapHnswGraph.java:105–116,193–213

**Commits** · `185748520`

- hnsw_concurrent.rs L747 (`crates/lucene-codecs/src/hnsw_concurrent.rs#L747`) · M53541, M53542, M53543, M53544, M53545, M53546, M53547

<a id="pcodecs42-pc42_prefix"></a>
## Pc42 prefix

Read current neighbors or whole level then filter away ordinals above snapshot bound.

ID bounds preserved. Historical edges are not stored.

**Compared paths** · hnsw_concurrent.rs:782–792 vs HnswConcurrentMergeBuilder.java:334–353

**Commits** · `185748520`

- hnsw_concurrent.rs L782 (`crates/lucene-codecs/src/hnsw_concurrent.rs#L782`) · M53548, M53549

<a id="pcodecs42-pc42_rooted"></a>
## Pc42 rooted

Check ordinal conversion and extent. Reject multiple components on any level. Size wrappers project counts for requested or base level.

Directed reachability, not strong connectivity.

**Compared paths** · hnsw_util.rs:26–55 vs HnswUtil.java:51–77

**Commits** · `aa3e879ae`

- hnsw_util.rs L26 (`crates/lucene-codecs/src/hnsw_util.rs#L26`) · M53550, M53551, M53552, M53553

<a id="pcodecs42-pc42_components"></a>
## Pc42 components

Union roots reached from upper level or top entry in one bitset. Walk remaining clear base bits or upper level IDs separately.

Invalid level rejected. Mask affects reported starting node.

**Compared paths** · hnsw_util.rs:63–138 vs HnswUtil.java:80–151

**Commits** · `aa3e879ae`

- hnsw_util.rs L63 (`crates/lucene-codecs/src/hnsw_util.rs#L63`) · M53554

<a id="pcodecs42-pc42_dfs"></a>
## Pc42 dfs

Explicit stack and hash membership avoid duplicate pushes. Mark visited on pop, record low-degree nodes under threshold.

Scratch set survives until component ends.

**Compared paths** · hnsw_util.rs:142–186 vs HnswUtil.java:160–201

**Commits** · `aa3e879ae`

- hnsw_util.rs L142 (`crates/lucene-codecs/src/hnsw_util.rs#L142`) · M53555

<a id="pcodecs42-pc42_model"></a>
## Pc42 model

Two-level graph fixture returns listed IDs, finds neighbors by scanning tuples and defaults missing nodes to empty.

Linear fixture lookup. Stored order assumed sorted.

**Compared paths** · hnsw_util.rs:202–239 vs OnHeapHnswGraph.java:105–213

**Commits** · `aa3e879ae`

- hnsw_util.rs L202 (`crates/lucene-codecs/src/hnsw_util.rs#L202`) · M53556, M53557, M53558, M53559, M53560, M53561, M53562

<a id="pcodecs42-pc42_cases"></a>
## Pc42 cases

Check connected path and endpoint mask, aggregate two pairs reached via upper seeds, separate singleton and top orphan. Reject invalid level and neighbor.

Small graphs, no saturated mask case.

**Compared paths** · hnsw_util.rs:242–307 vs HnswUtil.java:51–151

**Commits** · `aa3e879ae`

- hnsw_util.rs L242 (`crates/lucene-codecs/src/hnsw_util.rs#L242`) · M53563, M53564, M53565

<a id="pcodecs42-pc42_line"></a>
## Pc42 line

One dimensional ordinal coordinates with reciprocal squared distance score. Seeded M eight beam 32, default search options and float field.

Exact distances predictable, limited geometric diversity.

**Compared paths** · hnsw_vectors/tests.rs:18–65 vs Lucene99HnswVectorsWriter.java:265–279

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L18 (`crates/lucene-codecs/src/hnsw_vectors/tests.rs#L18`) · M53566, M53567, M53568, M53569, M53570, M53571, M53572

<a id="pcodecs42-pc42_file"></a>
## Pc42 file

Resign edited body and open copied index. Check 300 node metadata and every level against sorted deduplicated adjacency. Cursor locates variable metadata after offsets.

Logical edge equality leaves ordering and duplicate multiplicity outside comparison.

**Compared paths** · hnsw_vectors/tests.rs:67–115,517–541 vs Lucene99HnswVectorsReader.java:199–278,584–660

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L67 (`crates/lucene-codecs/src/hnsw_vectors/tests.rs#L67`) · M53573, M53574, M53575, M53591, M53592

<a id="pcodecs42-pc42_prefetch"></a>
## Pc42 prefetch

Probe valid and extreme level and node pairs on both representations. Try truncated region only if construction succeeds.

No timing or cache assertion.

**Compared paths** · hnsw_vectors/tests.rs:120–139 vs Lucene99HnswVectorsReader.java:584–592

**Commits** · `72d1c77fb`, `03b6c7c59`

- tests.rs L120 (`crates/lucene-codecs/src/hnsw_vectors/tests.rs#L120`) · M53576

<a id="pcodecs42-pc42_fields"></a>
## Pc42 fields

Distinguish graphless field from missing one and check sizes of two encoded fields sharing files plus a sample adjacency.

Second field changes metadata without exercising cosine scoring.

**Compared paths** · hnsw_vectors/tests.rs:145–183 vs Lucene99HnswVectorsReader.java:406–423

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L145 (`crates/lucene-codecs/src/hnsw_vectors/tests.rs#L145`) · M53577, M53578

<a id="pcodecs42-pc42_writechecks"></a>
## Pc42 writechecks

Reject count mismatch, zero dimension, negative count and invalid M. Seek rejects absent top member and impossible level.

Writer and off-heap validation checked separately.

**Compared paths** · hnsw_vectors/tests.rs:186–254 vs Lucene99HnswVectorsWriter.java:562–650 and Lucene99HnswVectorsReader.java:584–660

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L186 (`crates/lucene-codecs/src/hnsw_vectors/tests.rs#L186`) · M53579, M53580, M53581

<a id="pcodecs42-pc42_routes"></a>
## Pc42 routes

Small K graph and graphless examples check three IDs. Large K compares expected visits to population and checks count and best ID.

No direct traversal counter.

**Compared paths** · hnsw_vectors/tests.rs:259–296 vs Lucene99HnswVectorsReader.java:347–402

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L259 (`crates/lucene-codecs/src/hnsw_vectors/tests.rs#L259`) · M53582, M53583, M53584

<a id="pcodecs42-pc42_mask"></a>
## Pc42 mask

Reject short masks, negative count and insufficient graph extent. Empty mask yields none. Two accepted ordinals and hundred accepted ordinals exercise opposite routing conditions.

Expectations constrain returned IDs, not visit sequences.

**Compared paths** · hnsw_vectors/tests.rs:305–429 vs Lucene99HnswVectorsReader.java:356–384

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L305 (`crates/lucene-codecs/src/hnsw_vectors/tests.rs#L305`) · M53585, M53586

<a id="pcodecs42-pc42_seeds"></a>
## Pc42 seeds

Supply three winners as seeds then request entire population. Empty or zero K yields no hits. Exhaustive limit tests one block, collector checks descending scores and winner.

No strict per-vector budget assertion.

**Compared paths** · hnsw_vectors/tests.rs:436–513 vs Lucene99HnswVectorsReader.java:347–402

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L436 (`crates/lucene-codecs/src/hnsw_vectors/tests.rs#L436`) · M53587, M53588, M53589, M53590

<a id="pcodecs42-pc42_sizes"></a>
## Pc42 sizes

Patch dimension, count, M, membership and levels. Maximal total and upper count isolate remaining byte check.

Recomputed checksums.

**Compared paths** · hnsw_vectors/tests.rs:544–645 vs Lucene99HnswVectorsReader.java:199–290

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L544 (`crates/lucene-codecs/src/hnsw_vectors/tests.rs#L544`) · M53593, M53594, M53595, M53596

<a id="pcodecs42-pc42_walk"></a>
## Pc42 walk

Flip low and high bit per body byte, recompute footer, walk levels and search. Require rejection above one quarter.

Successful decode need not match original graph.

**Compared paths** · hnsw_vectors/tests.rs:658–713 vs Lucene99HnswVectorsReader.java:199–290,584–660

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L658 (`crates/lucene-codecs/src/hnsw_vectors/tests.rs#L658`) · M53597, M53598

<a id="pcodecs42-pc42_reject"></a>
## Pc42 reject

Oversized region, negative field ID and file truncation fail. Invalid neighbor fails on lazy access.

Metadata checks separate from adjacency.

**Compared paths** · hnsw_vectors/tests.rs:716–788 vs Lucene99HnswVectorsReader.java:199–290,584–619

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L716 (`crates/lucene-codecs/src/hnsw_vectors/tests.rs#L716`) · M53599, M53600, M53601, M53602

<a id="pcodecs42-pc42_count"></a>
## Pc42 count

Count line scores. Merge 1200 plus 120, require below one third rebuild scores and sample five targets across seam.

Excludes allocation and remap cost.

**Compared paths** · hnsw_vectors/tests.rs:800–907 vs IncrementalHnswGraphMerger.java:100–180

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L800 (`crates/lucene-codecs/src/hnsw_vectors/tests.rs#L800`) · M53603, M53604, M53605, M53606, M53607, M53608

<a id="pcodecs42-pc42_graphless"></a>
## Pc42 graphless

Check 600 graph plus 300 graphless occupancy. Two graphless 400 sources compare entry, height and adjacency with rebuild.

Only all-graphless case compares lists.

**Compared paths** · hnsw_vectors/tests.rs:919–1017 vs MergingHnswGraphBuilder.java:145–197

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L919 (`crates/lucene-codecs/src/hnsw_vectors/tests.rs#L919`) · M53609, M53610

<a id="pcodecs42-pc42_threshold"></a>
## Pc42 threshold

Empty and forty skip graph. Delete sixty percent and compare rebuilt base edges. Twenty percent accepted with one worker but rejected with four.

Selection only for worker case. See EX736.

**Compared paths** · hnsw_vectors/tests.rs:1023–1132 vs Lucene99HnswVectorsWriter.java:715–723 and IncrementalHnswGraphMerger.java:138–140

**Commits** · `5fbefcd9e`, `8f84e60f4`, `03b6c7c59`

- tests.rs L1023 (`crates/lucene-codecs/src/hnsw_vectors/tests.rs#L1023`) · M53611, M53612, M53613

<a id="pcodecs42-pc42_invalid"></a>
## Pc42 invalid

Reject bad degree, beam, inconsistent graph and document count or short map.

No oversized destination here. See EX720.

**Compared paths** · hnsw_vectors/tests.rs:1137–1209 vs HnswGraphBuilder.java:195–205

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L1137 (`crates/lucene-codecs/src/hnsw_vectors/tests.rs#L1137`) · M53614, M53615

<a id="pcodecs42-pc42_recall"></a>
## Pc42 recall

Merge flat values and graphs from 900 and 700 rows. Compare ten top-ten searches with exhaustive results at 0.9 recall for serialized serial and in-memory concurrent graph. Check no sources, zero workers and empty output.

Aggregate recall only.

**Compared paths** · hnsw_vectors/tests.rs:1214–1451 vs Lucene99HnswVectorsWriter.java:437–531 and HnswConcurrentMergeBuilder.java:88–155

**Commits** · `ffdc0dafc`, `03b6c7c59`

- tests.rs L1214 (`crates/lucene-codecs/src/hnsw_vectors/tests.rs#L1214`) · M53616

<a id="pcodecs42-pc42_filterdata"></a>
## Pc42 filterdata

Modular line values and default seed M eight beam fifty.

Values repeat after one thousand.

**Compared paths** · hnsw_vectors/tests.rs:1454–1469 vs HnswGraphBuilder.java:219–228

**Commits** · `eda59257b`, `03b6c7c59`

- tests.rs L1454 (`crates/lucene-codecs/src/hnsw_vectors/tests.rs#L1454`) · M53617

