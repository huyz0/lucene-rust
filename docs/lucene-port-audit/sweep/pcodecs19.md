# Realtime IVF and HNSW buffers

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs19-buffer_routes"></a>
## Buffer routes

External router supplies cluster count, assignment or outlier, nearest-first probing and default depth. Buffer does no training.

Rust live IVF extension. Java comparison at query policy level only.

**Compared paths** · buffer_lists.rs:30–45 vs AbstractKnnVectorQuery.java:242–301

**Commits** · `da2f79d08`

- buffer_lists.rs L33 (`crates/lucene-codecs/src/buffer_lists.rs#L33`) · M51697, M51698, M51699, M51700

<a id="pcodecs19-buffer_probe_target"></a>
## Buffer probe target

Accepted target is 2000 times the square root of max(k,10) over ten, rounded up. Filtered probing also caps by eligible count and probe coverage.

Empirical policy. Java uses filter cost and per-leaf k for exact search.

**Compared paths** · buffer_lists.rs:50–65,309–324 vs AbstractKnnVectorQuery.java:266–287

**Commits** · `59eff8bd0`

- buffer_lists.rs L62 (`crates/lucene-codecs/src/buffer_lists.rs#L62`) · M51701

<a id="pcodecs19-buffer_list_setup"></a>
## Buffer list setup

Allocates one lock and empty list per cluster plus an outlier list. Separate atomics track assigned and appended counts. Outlier length reads the final list under lock, also used for diagnostics.

Live IVF extension with external centroids. No HNSW builder in this path.

**Compared paths** · buffer_lists.rs:87–146 vs Lucene99HnswVectorsWriter.java:775–816

**Commits** · `da2f79d08`

- buffer_lists.rs L88 (`crates/lucene-codecs/src/buffer_lists.rs#L88`) · M51702, M51703, M51704, M51705, M51706, M51707

<a id="pcodecs19-buffer_list_charge"></a>
## Buffer list charge

Multiplies appended count by one vector slot, document slot and i32 list entry. Documents share vector data.

Estimate excludes directory and chunk slack, cluster table and excess list capacity.

**Compared paths** · buffer_lists.rs:148–157 and concurrent_writer/live.rs:579–590 vs Lucene99HnswVectorsWriter.java:857–868

**Commits** · `da2f79d08`

- buffer_lists.rs L152 (`crates/lucene-codecs/src/buffer_lists.rs#L152`) · M51708

<a id="pcodecs19-buffer_list_append"></a>
## Buffer list append

Requires a float vector matching field dimension, publishes document before vector and maps ordinal to optional document by checked indexing. Trait delegates.

Assumes one ordered appender. Writer duplicate validation is separate.

**Compared paths** · buffer_lists.rs:159–178,248–254,400–403 vs Lucene99HnswVectorsWriter.java:818–839

**Commits** · `da2f79d08`

- buffer_lists.rs L165 (`crates/lucene-codecs/src/buffer_lists.rs#L165`) · M51709, M51714, M51716

<a id="pcodecs19-buffer_list_scheduling"></a>
## Buffer list scheduling

Routing serializes batches, sends unassigned or invalid cluster IDs to outliers, and publishes count after pushing to the locked list. Rechecks after clearing scheduled flag and fencing. Retirement or poisoned lock stops routing.

Realtime extension. Positive batch required for progress, ordinary caller uses 256.

**Compared paths** · buffer_lists.rs:180–246 vs Lucene99HnswVectorsWriter.java:811–835

**Commits** · `da2f79d08`

- buffer_lists.rs L182 (`crates/lucene-codecs/src/buffer_lists.rs#L182`) · M51710, M51711, M51712, M51713

<a id="pcodecs19-buffer_list_filter"></a>
## Buffer list filter

Snapshot bounds assigned prefix. Plans filtered depth from share, skips revisits, doubles probes on shortage, copies list prefixes under lock and scores accepted ordinals in groups of sixteen. Scores outliers and pending ordinals exactly, or scans all for small inputs, sparse filters or full probing. Document ID resolves score ties.

Java exact fallback is a policy comparison. Rust work depends on list skew, accepted density and pending suffix.

**Compared paths** · buffer_lists.rs:256–415 vs AbstractKnnVectorQuery.java:242–301,356–398

**Commits** · `da2f79d08`, `59eff8bd0`

- buffer_lists.rs L276 (`crates/lucene-codecs/src/buffer_lists.rs#L276`) · M51715, M51717

<a id="pcodecs19-buffer_test_inputs"></a>
## Buffer test inputs

Regenerates unit vectors from fixed xorshift state, assigns every other document, copies graph neighbor IDs by level, and ranks retained IDs by dot product with lower document tie break.

Local reference shares Rust similarity implementation. Static test intent only.

**Compared paths** · buffer_vectors/tests.rs:8–67 vs HnswGraphBuilder.java:114–132,220–231 and AbstractKnnVectorQuery.java:356–398

**Commits** · `185748520`, `03b6c7c59`

- tests.rs L9 (`crates/lucene-codecs/src/buffer_vectors/tests.rs#L9`) · M51718, M51719, M51720, M51721

<a id="pcodecs19-buffer_test_float_graph"></a>
## Buffer test float graph

Compares partially inserted then completed 1500-vector graph to a flat-backed build under equal parameters and seed. Checks edges, entry, levels and scheduling for three similarities.

Reference is another Rust builder. No cross-language bit parity established.

**Compared paths** · buffer_vectors/tests.rs:69–109 vs Lucene99HnswVectorsWriter.java:802–834 and HnswGraphBuilder.java:220–231

**Commits** · `185748520`, `03b6c7c59`

- tests.rs L72 (`crates/lucene-codecs/src/buffer_vectors/tests.rs#L72`) · M51722

<a id="pcodecs19-buffer_test_recall"></a>
## Buffer test recall

Compares 30 top-ten queries on 6000 vectors to exhaustive IDs across four view and filter conditions. Checks score order, membership bounds, count and aggregate recall above 0.95.

Fixed-seed queries recur in the indexed input. Both reader counts exceed the 4500 inserted prefix. No per-condition recall threshold.

**Compared paths** · buffer_vectors/tests.rs:111–150 vs AbstractKnnVectorQuery.java:266–301,356–398

**Commits** · `185748520`, `03b6c7c59`

- tests.rs L114 (`crates/lucene-codecs/src/buffer_vectors/tests.rs#L114`) · M51723

<a id="pcodecs19-buffer_test_arguments"></a>
## Buffer test arguments

Checks small search, empty view, ordinal mapping, wrong dimension and encoding rejection, graph count, parameters and diagnostics. Byte fixture checks nearest distance and lower document tie resolution.

Both searches remain below graph traversal threshold.

**Compared paths** · buffer_vectors/tests.rs:152–207 vs DefaultFlatVectorScorer.java:55–83,185–208

**Commits** · `185748520`, `03b6c7c59`

- tests.rs L155 (`crates/lucene-codecs/src/buffer_vectors/tests.rs#L155`) · M51724, M51725

<a id="pcodecs19-buffer_test_byte_graph"></a>
## Buffer test byte graph

Builds 800 byte patterns from unit vectors and compares edges to a serialized flat-data build for Euclidean and dot product. Checks shape metadata.

Internal graph consistency for two similarities.

**Compared paths** · buffer_vectors/tests.rs:209–256 vs DefaultFlatVectorScorer.java:91–118 and HnswGraphBuilder.java:220–231

**Commits** · `185748520`, `03b6c7c59`

- tests.rs L212 (`crates/lucene-codecs/src/buffer_vectors/tests.rs#L212`) · M51726

<a id="pcodecs19-buffer_test_flush_build"></a>
## Buffer test flush build

Float and byte fixtures compare graphs to flat-backed builds, check document mapping, charge, entry and shape, and require single handover. Rejects wrong shape, invalid connectivity, post-retirement adds and graph access.

Direct builders only. Segment eligibility decisions separate.

**Compared paths** · buffer_vectors/tests.rs:258–383 vs Lucene99HnswVectorsWriter.java:795–868

**Commits** · `7cdaec8bc`, `03b6c7c59`

- tests.rs L261 (`crates/lucene-codecs/src/buffer_vectors/tests.rs#L261`) · M51727, M51728

<a id="pcodecs19-buffer_test_failed_insert"></a>
## Buffer test failed insert

Explicit failure suppresses scheduling, insertion and graph handover while preserving exact search of appended rows. Interrupted lock owner tests conversion to a failed graph.

Rust failure injection without published-prefix traversal.

**Compared paths** · buffer_vectors/tests.rs:385–401,451–464 vs Lucene99HnswVectorsWriter.java:845–854

**Commits** · `185748520`, `03b6c7c59`, `8d85cb797`

- tests.rs L388 (`crates/lucene-codecs/src/buffer_vectors/tests.rs#L388`) · M51729, M51732

<a id="pcodecs19-buffer_test_insertion_reads"></a>
## Buffer test insertion reads

Fixture starts a worker inserting batches of 32 while issuing fifty searches, asserting five hits each and requesting completed graph after joining.

5000 times 64 components stays below 400000. Search can see publication state but uses exact scan even after insertion.

**Compared paths** · buffer_vectors/tests.rs:403–419 and buffer_vectors.rs:39–42,571–615 vs HnswGraphSearcher.java:68–82

**Commits** · `185748520`, `03b6c7c59`

- tests.rs L405 (`crates/lucene-codecs/src/buffer_vectors/tests.rs#L405`) · M51730

<a id="pcodecs19-buffer_test_scorer_limits"></a>
## Buffer test scorer limits

Checks reported bounds, prefetch and errors on missing ordinals for each column encoding. Byte list fixture verifies score after invalid update following valid target assignment.

Invalid target preservation is asserted for list scorer only.

**Compared paths** · buffer_vectors/tests.rs:421–449,466–480 vs DefaultFlatVectorScorer.java:103–117,144–157

**Commits** · `8d85cb797`

- tests.rs L422 (`crates/lucene-codecs/src/buffer_vectors/tests.rs#L422`) · M51731, M51733

<a id="pcodecs19-buffer_table"></a>
## Buffer table

Single append thread addresses 4096-slot chunks through a fixed directory. A OnceLock initializes each chunk and slot before release-store of length. Readers acquire length and test indices. Excess capacity and duplicate slot assignments return errors.

Bound of 2^24 vectors. Concurrent publication and chunk layout are Rust extensions.

**Compared paths** · buffer_vectors.rs:33–96 vs Lucene99HnswVectorsWriter.java:811–834

**Commits** · `185748520`

- buffer_vectors.rs L55 (`crates/lucene-codecs/src/buffer_vectors.rs#L55`) · M51734, M51735, M51736, M51737

<a id="pcodecs19-buffer_column"></a>
## Buffer column

Ordinal lookup checks range and vector encoding before borrowing. Prefetch skips missing rows and dispatches byte hints or one hint per sixteen floats.

Cache effects and alignment not measured.

**Compared paths** · buffer_vectors.rs:114–153 vs DefaultFlatVectorScorer.java:185–208

**Commits** · `185748520`

- buffer_vectors.rs L115 (`crates/lucene-codecs/src/buffer_vectors.rs#L115`) · M51738, M51739, M51740, M51741

<a id="pcodecs19-buffer_column_query"></a>
## Buffer column query

Checks query encoding and dimension. Stores float norm and caller bound. Float cosine consumes cached norm and maps to a unit interval, other comparisons delegate to field similarity.

Reported max ordinal applies to traversal. Lookup can also score pending rows outside the published prefix.

**Compared paths** · buffer_vectors.rs:172–220 vs DefaultFlatVectorScorer.java:55–83,171–209

**Commits** · `185748520`

- buffer_vectors.rs L173 (`crates/lucene-codecs/src/buffer_vectors.rs#L173`) · M51742, M51743, M51744

<a id="pcodecs19-buffer_column_batch"></a>
## Buffer column batch

Column prefetch precedes batches of more than one. Zipped nodes and outputs delegate per-node scoring and accumulate maximum from negative infinity.

Assumes paired buffers. No speed inference for hints.

**Compared paths** · buffer_vectors.rs:222–236 vs DefaultFlatVectorScorer.java:185–208

**Commits** · `185748520`

- buffer_vectors.rs L222 (`crates/lucene-codecs/src/buffer_vectors.rs#L222`) · M51745, M51746

<a id="pcodecs19-buffer_column_update"></a>
## Buffer column update

Clears target and copies the requested row into reusable storage, recomputing norm for floats. Java copies into a fixed array.

Internal insertion scorer. Missing ordinal lookup can fail after clearing.

**Compared paths** · buffer_vectors.rs:239–253 vs DefaultFlatVectorScorer.java:104–117,145–157

**Commits** · `185748520`

- buffer_vectors.rs L240 (`crates/lucene-codecs/src/buffer_vectors.rs#L240`) · M51747

<a id="pcodecs19-buffer_search_surface"></a>
## Buffer search surface

Trait receives query, top count, reader prefix, optional accepted ordinal bitset and IVF probe count. Graph implementation delegates ordinal mapping and search while ignoring probe depth.

Rust realtime abstraction. Java leaf queries operate on published readers.

**Compared paths** · buffer_vectors.rs:283–326 vs AbstractKnnVectorQuery.java:242–301

**Commits** · `185748520`, `da2f79d08`

- buffer_vectors.rs L291 (`crates/lucene-codecs/src/buffer_vectors.rs#L291`) · M51749, M51750, M51751, M51752

<a id="pcodecs19-buffer_graph_state"></a>
## Buffer graph state

Builds typed column, zero target, growing graph and one serialized inserter with connectivity, beam width and seed. Parameters and shape are fixed. Appended length is distinct from published length, both used in diagnostics.

Java field writer can delay initialization until field population reaches graph threshold.

**Compared paths** · buffer_vectors.rs:272–281,328–381,398–401,532–539 vs Lucene99HnswVectorsWriter.java:775–809 and HnswGraphBuilder.java:114–132

**Commits** · `185748520`, `7cdaec8bc`

- buffer_vectors.rs L273 (`crates/lucene-codecs/src/buffer_vectors.rs#L273`) · M51748, M51753, M51754, M51755, M51756, M51758, M51767

<a id="pcodecs19-buffer_graph_charge"></a>
## Buffer graph charge

Per-row estimate uses two slot sizes, a lock and level header, and paired level-zero neighbor arrays with capacity twice maximum connections plus one. Multiplies by appended length.

Approximation omits fixed tables and partially populated chunk overhead and does not separately price upper levels.

**Compared paths** · buffer_vectors.rs:383–396 vs Lucene99HnswVectorsWriter.java:857–868

**Commits** · `185748520`, `48a49e239`

- buffer_vectors.rs L388 (`crates/lucene-codecs/src/buffer_vectors.rs#L388`) · M51757

<a id="pcodecs19-buffer_graph_rows"></a>
## Buffer graph rows

Checks vector encoding and dimensions, then appends document before shared vector. Checked ordinal conversion returns optional document.

Requires one writer with document-ordered input. Separate writer validation governs duplicate fields.

**Compared paths** · buffer_vectors.rs:403–423,541–547 vs Lucene99HnswVectorsWriter.java:818–839

**Commits** · `185748520`

- buffer_vectors.rs L409 (`crates/lucene-codecs/src/buffer_vectors.rs#L409`) · M51759, M51768

<a id="pcodecs19-buffer_graph_jobs"></a>
## Buffer graph jobs

One scheduled job inserts consecutive unpublished ordinals up to batch bound. Fences pair work detection with scheduled flag reset. Insert error marks failure and returns immediately.

One task may drain multiple positive batches. Java adds synchronously.

**Compared paths** · buffer_vectors.rs:425–435,451–468,486–500 vs Lucene99HnswVectorsWriter.java:811–834 and HnswGraphBuilder.java:414–438

**Commits** · `185748520`

- buffer_vectors.rs L427 (`crates/lucene-codecs/src/buffer_vectors.rs#L427`) · M51760, M51763, M51765

<a id="pcodecs19-buffer_graph_failure"></a>
## Buffer graph failure

Retirement and explicit failure set a shared flag. Acquiring the inserter converts poison to failure and rejects an already failed graph.

Rust live reader may continue searching published ordinals. Flush fallback is external.

**Compared paths** · buffer_vectors.rs:437–449,470–484 vs Lucene99HnswVectorsWriter.java:845–854

**Commits** · `185748520`, `48a49e239`, `8d85cb797`

- buffer_vectors.rs L440 (`crates/lucene-codecs/src/buffer_vectors.rs#L440`) · M51761, M51762, M51764

<a id="pcodecs19-buffer_graph_handover"></a>
## Buffer graph handover

Checks requested size, holds the inserter through completing pending nodes and copying every node’s levels to a standalone graph. Checks final count and latches insertion errors.

Snapshot cost scales with graph plus edges. Separate flush-only implementation transfers ownership.

**Compared paths** · buffer_vectors.rs:502–530 and hnsw_concurrent.rs:647–670 vs Lucene99HnswVectorsWriter.java:845–854 and HnswGraphBuilder.java:256–264

**Commits** · `185748520`, `48a49e239`

- buffer_vectors.rs L507 (`crates/lucene-codecs/src/buffer_vectors.rs#L507`) · M51766

<a id="pcodecs19-buffer_graph_query"></a>
## Buffer graph query

Caps visible rows and graph publication by reader count. Small component totals or few accepted ordinals lead to exact scan. Otherwise search uses accepted count plus one as visit bound and retries exactly on early exit or too few hits. Pending rows are always scored if accepted. Results map ordinal to document and sort by score then document.

Previously pruned neighbors can limit older views. No selective graph-search variant in this buffer.

**Compared paths** · buffer_vectors.rs:549–623 vs AbstractKnnVectorQuery.java:242–301,356–398

**Commits** · `185748520`

- buffer_vectors.rs L564 (`crates/lucene-codecs/src/buffer_vectors.rs#L564`) · M51769

<a id="pcodecs19-buffer_prefix_popcount"></a>
## Buffer prefix popcount

Whole-mask requests use cardinality. A shorter graph prefix loops over individual set bits until the bound or exhaustion to estimate eligible ordinals.

Cost depends on set density and words traversed. Java obtains cost from accepted documents.

**Compared paths** · buffer_vectors.rs:626–641 vs AbstractKnnVectorQuery.java:264–287

**Commits** · `185748520`, `da2f79d08`

- buffer_vectors.rs L627 (`crates/lucene-codecs/src/buffer_vectors.rs#L627`) · M51770

<a id="pcodecs19-buffer_list_scorer"></a>
## Buffer list scorer

Checks ordinal against the append owner's vector list, dispatches by paired encodings and uses cached norm for float cosine. Bound follows current list length with saturating i32 conversion.

Flush-only ownership. Missing or mismatched vectors fail.

**Compared paths** · buffer_vectors.rs:654–685 vs DefaultFlatVectorScorer.java:103–118,144–158

**Commits** · `7cdaec8bc`

- buffer_vectors.rs L655 (`crates/lucene-codecs/src/buffer_vectors.rs#L655`) · M51771, M51772, M51773

<a id="pcodecs19-buffer_list_scorer_batch"></a>
## Buffer list scorer batch

Prefetches valid float or byte rows for multi-node batches. Scores zipped pairs and returns the maximum, propagating lookup errors.

Assumes matching output length. Hint benefit depends on workload.

**Compared paths** · buffer_vectors.rs:687–707 vs DefaultFlatVectorScorer.java:114–116,149–151

**Commits** · `7cdaec8bc`

- buffer_vectors.rs L687 (`crates/lucene-codecs/src/buffer_vectors.rs#L687`) · M51774, M51775

<a id="pcodecs19-buffer_list_scorer_update"></a>
## Buffer list scorer update

Validates ordinal and encoding before clearing and copying into target storage. Float targets refresh the norm. Invalid updates preserve previous query.

Only the flush-only list scorer follows this exact update order.

**Compared paths** · buffer_vectors.rs:710–730 vs DefaultFlatVectorScorer.java:109–111,154–156

**Commits** · `7cdaec8bc`, `8d85cb797`

- buffer_vectors.rs L711 (`crates/lucene-codecs/src/buffer_vectors.rs#L711`) · M51776

