# KNN search

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="oksearch-oksearch-radial"></a>
## Oksearch radial

Dispatch by vector type and index. Clamp top K and beam against leaf size. Float IVF or disk search increases K and probes geometrically until full coverage or stabilized count with a below-threshold hit. Check cap on retained hits. Try Faiss range for unfiltered floats and use threshold queries on ordinary readers.

Approximate thresholds differ from guaranteed exhaustive decay one. Native and Faiss routes extend core Lucene. Growth can require multiple searches.

**Compared paths** · AbstractKnnVectorQuery.java:240–299, AbstractVectorSimilarityQuery.java:144–223 and knn_search.rs:117–280

**Commits** · `6ed054b8c`, `0f6838bae`, `ab77e8edc`

- knn_search.rs L117 (`crates/lucene-search/src/knn_search.rs#L117`) · M77955, M77956, M77957

<a id="oksearch-oksearch-leaf-query"></a>
## Oksearch leaf query

Bind field and structural downcast equality. Request live documents and prefiltering. Require segment reader, forward score_leaf with absent filter, sort returned local hits by ID and multiply by boost. Declare variable scores and empty filter behavior.

Sorting H returned hits takes O(H log H). This is the direct leaf adapter. Wrapper forwarding and whole-reader TopDocs are separate concerns.

**Compared paths** · KnnFloatVectorQuery.java:103–151, KnnByteVectorQuery.java:103–151, AbstractKnnVectorQuery.java:240–264, DocAndScoreQuery.java:151–170 and knn_search.rs:283–334

**Commits** · `0f6838bae`

- knn_search.rs L283 (`crates/lucene-search/src/knn_search.rs#L283`) · M77958, M77959, M77960, M77961, M77962, M77963, M77964

<a id="oksearch-oksearch-reader"></a>
## Oksearch reader

Locate vector-bearing field, open flat values and available indexes, construct shared input with live and filter references. Dispatch priority is Faiss, IVF, scalar, HNSW codes, disk, ordinary graph.

The optional reader combinations extend Java core codec selection. No vector field yields no leaf input.

**Compared paths** · KnnFloatVectorQuery.java:108–131, KnnByteVectorQuery.java:109–130 and knn_search.rs:350–388,486–512

**Commits** · `0f6838bae`, `5d9dcc496`, `6ed054b8c`, `ab77e8edc`

- knn_search.rs L350 (`crates/lucene-search/src/knn_search.rs#L350`) · M77965, M77967

<a id="oksearch-oksearch-entry"></a>
## Oksearch entry

Route simple and probe-configured top hits into common execution. Buffered entry adds graph ranges and optional exploration slack, retaining separate K and candidate counts.

Buffer overlays and IVF tuning are Rust extensions to the Java leaf search and merge model.

**Compared paths** · AbstractKnnVectorQuery.java:82–155,227–263 and knn_search.rs:523–627

**Commits** · `0f6838bae`, `5d9dcc496`, `185748520`

- knn_search.rs L523 (`crates/lucene-search/src/knn_search.rs#L523`) · M77968, M77969, M77970

<a id="oksearch-oksearch-nested-entry"></a>
## Oksearch nested entry

Delegate nested retrieval with parent producer and flag for collecting additional children. Explicit probes and automatic mode share the dispatcher.

Java diversification keeps one child per selected parent. Expansion is additional work.

**Compared paths** · DiversifyingChildrenFloatKnnVectorQuery.java:91–180 and knn_search.rs:640–685

**Commits** · `91f56056b`, `e6ef0dec7`

- knn_search.rs L640 (`crates/lucene-search/src/knn_search.rs#L640`) · M77971, M77972

<a id="oksearch-oksearch-group-key"></a>
## Oksearch group key

Use total float score order with smaller global ID preferred on ties. Equality and partial order delegate to comparison, group interface exposes document ID.

Constant-time comparisons. This key belongs to the Rust grouping extension and is separate from shard tie order.

**Compared paths** · TopDocs.java:78–123, DiversifyingChildrenFloatKnnVectorQuery.java:118–160 and knn_search.rs:705–726

**Commits** · `c572ba2db`

- knn_search.rs L705 (`crates/lucene-search/src/knn_search.rs#L705`) · M77973, M77974, M77975, M77976

<a id="oksearch-oksearch-group-merge"></a>
## Oksearch group merge

Prepare filters and collapse columns, retrieve per-leaf candidates, map group keys across leaves and keep strongest groups. For additional hits per selected group revisit local members with a small-list route when member count fits one eighth of total documents.

General column grouping extends parent diversification. Workspace follows local candidates and groups. Multi-hit mode requires further retrieval.

**Compared paths** · AbstractKnnVectorQuery.java:106–155, DiversifyingChildrenFloatKnnVectorQuery.java:117–161 and knn_search.rs:744–918

**Commits** · `c572ba2db`

- knn_search.rs L744 (`crates/lucene-search/src/knn_search.rs#L744`) · M77977

<a id="oksearch-oksearch-fanout"></a>
## Oksearch fanout

Check buffer bounds. Build masks, reader and parent arrays, skip substituted leaves, clear index for exact mode. Scale beam or IVF effort and cap candidates by total documents. Dispatch by target and nesting. Merge buffer hits and truncate, with a separate sibling retrieval pass when requested.

Filter allocation includes leaves without vector hits. Recall controls, buffered search and secondary expansion go beyond Java core.

**Compared paths** · AbstractKnnVectorQuery.java:80–155,227–297, DiversifyingChildrenFloatKnnVectorQuery.java:95–181 and knn_search.rs:942–1125

**Commits** · `09792c314`, `185748520`, `e6ef0dec7`, `0f6838bae`

- knn_search.rs L942 (`crates/lucene-search/src/knn_search.rs#L942`) · M77978

<a id="oksearch-oksearch-buffer-map"></a>
## Oksearch buffer map

Project buffer ordinals through document starts and segment bases. When masks apply build accepted ordinals before graph retrieval and translate selected hits back to global IDs.

Rust writer graph spans segments. Masked work includes an ordinal scan and locating the segment for each checked document.

**Compared paths** · AbstractKnnVectorQuery.java:227–264 and knn_search.rs:1129–1186

**Commits** · `185748520`

- knn_search.rs L1129 (`crates/lucene-search/src/knn_search.rs#L1129`) · M77979

<a id="oksearch-oksearch-siblings"></a>
## Oksearch siblings

Restrict selected global hits to this leaf, locate surrounding parent markers and mark qualifying children, intersecting the original filter. Allocate a leaf mask only when a group needs expansion.

Optional extension. Repeats hit inspection per participating leaf and materializes accepted sibling ranges.

**Compared paths** · DiversifyingChildrenFloatKnnVectorQuery.java:115–161 and knn_search.rs:1191–1225

**Commits** · `91f56056b`

- knn_search.rs L1191 (`crates/lucene-search/src/knn_search.rs#L1191`) · M77980

<a id="oksearch-oksearch-segment-contract"></a>
## Oksearch segment contract

Expose score mode, reader transition, segment-local hit and end callback. Default half-open range dispatches one hit per ID with a supplied score until failure. Default finish succeeds.

Rust passes scores directly. Java range callbacks may consume an ID stream with no per-hit score guarantee.

**Compared paths** · Collector.java:48–64, LeafCollector.java:85–169 and leaf_collector.rs:30–50

**Commits** · `5c90b6bee`, `482574045`

- leaf_collector.rs L30 (`crates/lucene-search/src/leaf_collector.rs#L30`) · M77981, M77982, M77983, M77984, M77985

<a id="oksearch-oksearch-driver"></a>
## Oksearch driver

Materialize valid segment indices ordered by base. Advance finishes the current collector, resolves segment extent and enters the next. Seek the segment covering a global document. On success close visits remaining leaves, including empty ones.

O(L) index storage and at most O(L log L) sorting for L segment references. Requires maxDoc or an attached reader. Assumes hits in ascending order.

**Compared paths** · IndexSearcher.java:644–651,834–874 and leaf_collector.rs:74–120,150–172

**Commits** · `5c90b6bee`, `107b42380`

- leaf_collector.rs L74 (`crates/lucene-search/src/leaf_collector.rs#L74`) · M77986, M77987, M77988, M77991, M77992

<a id="oksearch-oksearch-translation"></a>
## Oksearch translation

Subtract base on singleton hits. Split global ranges at segment ends, dispatch local half-open ranges, and preserve score mode. Store the first failing callback in driver state and suppress further data callbacks.

Range transformation is linear in segment crossings. Scorer control flow and reporting of stored errors are separate operations.

**Compared paths** · LeafCollector.java:85–134, IndexSearcher.java:834–874 and leaf_collector.rs:123–146,176–196

**Commits** · `5c90b6bee`, `482574045`

- leaf_collector.rs L123 (`crates/lucene-search/src/leaf_collector.rs#L123`) · M77989, M77990, M77993, M77994, M77995

<a id="oksearch-oksearch-driver-search"></a>
## Oksearch driver search

Wrap a segment collector for full search or one selected slice. Drive ordinary scoring and close the adapter after successful search return.

The slice overload uses caller-specified segment indices. Neither wrapper owns a worker pool.

**Compared paths** · IndexSearcher.java:644–651,817–874 and leaf_collector.rs:204–228

**Commits** · `5c90b6bee`

- leaf_collector.rs L204 (`crates/lucene-search/src/leaf_collector.rs#L204`) · M77996, M77997

<a id="oksearch-oksearch-shared-weight"></a>
## Oksearch shared weight

Captured PreparedSlices reuses the query and reader-wide state for each checked slice. Reject out-of-range leaf indices before search_prepared. Segment variant adds the local-ID driver and closes after collection.

The methods are captured changes over the cited slice history. Validation is linear in slice length.

**Compared paths** · IndexSearcher.java:756–804,817–874 and leaf_collector.rs:231–273

**Commits** · `5c90b6bee`, `8cd26cfa2`

- leaf_collector.rs L251 (`crates/lucene-search/src/leaf_collector.rs#L251`) · M77999, M78000

<a id="oksearch-oksearch-dispatch"></a>
## Oksearch dispatch

Return one collector when no slices are present. Otherwise prepare shared state and construct a collector per slice. The concurrent entry requires Send collectors and uses estimated matches to choose parallelism, restoring slice order.

The common preparation path is a captured change. Planning cost and scheduling are platform dependent.

**Compared paths** · IndexSearcher.java:756–804 and leaf_collector.rs:283–329

**Commits** · `5c90b6bee`, `8cd26cfa2`

- leaf_collector.rs L283 (`crates/lucene-search/src/leaf_collector.rs#L283`) · M78001, M78002

<a id="oksearch-oksearch-segment-manager"></a>
## Oksearch segment manager

Factory and reducer use associated collector and output types. Search calls the serial slice helper, then transfers the completed collectors to reduce.

Separate API from IndexSearcher::search_manager. The reducer controls final output and allocation.

**Compared paths** · CollectorManager.java:44–57, IndexSearcher.java:756–804 and leaf_collector.rs:337–354

**Commits** · `39d12f5ed`, `5c90b6bee`

- leaf_collector.rs L337 (`crates/lucene-search/src/leaf_collector.rs#L337`) · M78003, M78004, M78005

<a id="oksearch-oksearch-live-request"></a>
## Oksearch live request

Plan a single supported clause or a lean union of requests. Visit wrappers and Boolean children to conservatively decide if points may be read. Convert ordered borrowed keys to owned request fields and terms.

The query-specific buffer projection is Rust-specific. Java near-real-time opening flushes writer buffers. Unknown clause families retain conservative point access.

**Compared paths** · QueryVisitor.java:39–67, BooleanQuery.java:660–674, DirectoryReader.java:122–145, IndexWriter.java:569–593 and live_segment/request.rs:18–86

**Commits** · `30a08ab4d`, `d6c27fa8f`, `42eb242fe`

- request.rs L18 (`crates/lucene-search/src/live_segment/request.rs#L18`) · M78077, M78078, M78079, M78080, M78081

<a id="oksearch-oksearch-live-terms"></a>
## Oksearch live terms

Accumulate fields and unique term bytes in ordered containers with sticky positions for phrases. Visit all occurrences and wrapper children. Lean mode covers fallback clauses, both index and doc-values alternatives, and supported automaton patterns. Decline unsupported requests.

O(log U) ordered insertion per term for U unique entries before byte comparisons. Automata require a compatible compiled matcher. This is planning for the writer view.

**Compared paths** · PhraseQuery.java:321–326, MultiPhraseQuery.java:197–205, TermInSetQuery.java:171–180, IndexOrDocValuesQuery.java:141–145, BooleanQuery.java:660–674 and live_segment/request.rs:98–190

**Commits** · `30a08ab4d`, `246fe2b4f`, `d6c27fa8f`

- request.rs L98 (`crates/lucene-search/src/live_segment/request.rs#L98`) · M78082, M78083, M78084

<a id="oksearch-oksearch-live-view"></a>
## Oksearch live view

Move selected dictionaries and field totals into live fields, pad missing norm prefixes with zero, build snapshot segments with their own deletion lists.

Preserve snapshot order. Padding costs space proportional to skipped norm positions. No Java projection API.

**Compared paths** · IndexWriter.java:569–593, IndexSearcher.java:1157–1173 and live_segment/request.rs:193–224

**Commits** · `30a08ab4d`, `42eb242fe`

- request.rs L193 (`crates/lucene-search/src/live_segment/request.rs#L193`) · M78085, M78086

<a id="oksearch-oksearch-live-partition"></a>
## Oksearch live partition

Move full buffers when the tail starts at zero. Otherwise restrict terms, rebase deletes, slice norms and subtract start totals, using document frequency for DOCS. Range overlays subtract endpoint totals and leave deletes and norms to the target segment.

Both representations expose retained dictionary size. Endpoint totals belong to the complete field. Costs include walking requested terms and copying retained postings.

**Compared paths** · IndexWriter.java:569–593, IndexSearcher.java:1157–1173, PostingsEnum.java:75–85 and live_segment/request.rs:234–332

**Commits** · `f276c09f1`, `d6c27fa8f`, `42eb242fe`

- request.rs L234 (`crates/lucene-search/src/live_segment/request.rs#L234`) · M78087, M78088

<a id="oksearch-oksearch-live-occurrences"></a>
## Oksearch live occurrences

Binary partition document bounds, derive occurrence bounds from cumulative ends and sum payload-length prefixes for byte bounds. Copy restricted docs, ends, positions, offsets, lengths and bytes and subtract document and occurrence bases.

Payload work includes prefix scans up to both occurrence endpoints. Absent optional slices use defaults. No analogous Java buffer-slicing operation.

**Compared paths** · PostingsEnum.java:75–103 and live_segment/request.rs:336–375

**Commits** · `fbccf238c`

- request.rs L336 (`crates/lucene-search/src/live_segment/request.rs#L336`) · M78089, M78090

<a id="oksearch-oksearch-live-request-fixtures"></a>
## Oksearch live request fixtures

Assertions exercise wrapped alternatives with shared terms, deduplication and required positions. Test strict refusal versus lean regex, wildcard, range and sorted fallback plans and point requirements.

Fixture expectations for the projection API, including two pattern samples. No external Java oracle.

**Compared paths** · MultiPhraseQuery.java:197–205, TermInSetQuery.java:171–180, QueryVisitor.java:39–67 and live_segment/request.rs:389–451

**Commits** · `579febbee`

- request.rs L389 (`crates/lucene-search/src/live_segment/request.rs#L389`) · M78091, M78092

<a id="oksearch-oksearch-live-window-fixtures"></a>
## Oksearch live window fixtures

Test endpoint subtraction on a five-document buffer, separate overlay and tail deletion policies, and occurrence-level rebasing with zero and variable payload lengths, offsets and a no-postings slice.

Synthetic data exercises partial windows. No concurrent writer or cost measurement.

**Compared paths** · IndexSearcher.java:1157–1173, PostingsEnum.java:75–103 and live_segment/request.rs:454–527

**Commits** · `579febbee`

- request.rs L454 (`crates/lucene-search/src/live_segment/request.rs#L454`) · M78093, M78094

<a id="oksearch-oksearch-live-data"></a>
## Oksearch live data

Construct positional body and docs-only tag fixtures. Generate deterministic skewed token frequencies. Use capped token counts for norms, ordered term inversion and positions only on the body.

Synthetic scalar norms and a fixed vocabulary. No claim about general analyzer semantics.

**Compared paths** · IndexOptions.java:34–49, PostingsEnum.java:75–103 and live_segment/tests.rs:22–78

**Commits** · `3be66526f`

- tests.rs L22 (`crates/lucene-search/src/live_segment/tests.rs#L22`) · M78095, M78096, M78097, M78098

<a id="oksearch-oksearch-live-reference"></a>
## Oksearch live reference

Build a committed noncompound Lucene104 memory index from explicit inverted documents. Parallel fixture construction retains collection statistics and norms while projecting selected postings and occurrence ends.

These are two Rust fixture routes. Manual inversion keeps docs-only frequency one and computes dictionary totals before projection.

**Compared paths** · DirectoryReader.java:60–62, IndexSearcher.java:1157–1173, PostingsEnum.java:75–103 and live_segment/tests.rs:80–164

**Commits** · `3be66526f`

- tests.rs L80 (`crates/lucene-search/src/live_segment/tests.rs#L80`) · M78099, M78100

<a id="oksearch-oksearch-live-query-fixture"></a>
## Oksearch live query fixture

Create term, disjunction, required plus optional and filter, phrase and prohibition cases with wanted-term lists. Collect total and top 25 ID-score pairs through ordinary or single live-segment input with norms.

These helpers compare returned prefixes and counts. They do not exhaustively compare every score.

**Compared paths** · BooleanQuery.java:660–674, PhraseQuery.java:321–326, IndexSearcher.java:593–631 and live_segment/tests.rs:166–211

**Commits** · `3be66526f`

- tests.rs L166 (`crates/lucene-search/src/live_segment/tests.rs#L166`) · M78101, M78102, M78103, M78104

<a id="oksearch-oksearch-live-search-fixture"></a>
## Oksearch live search fixture

Read assertions comparing 700-document projected and committed fixtures. Check lower count and exclusion of every third deleted ID over 300 documents and zero hits on a 50-document projection with no requested term present.

Test intent only. The committed baseline also uses Rust. No execution or observed throughput.

**Compared paths** · IndexSearcher.java:593–631,834–874,1157–1173 and live_segment/tests.rs:214–255

**Commits** · `3be66526f`

- tests.rs L214 (`crates/lucene-search/src/live_segment/tests.rs#L214`) · M78105, M78106, M78107

