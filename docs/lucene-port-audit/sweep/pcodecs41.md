# HNSW graph construction, merge and concurrent insertion

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs41-pc41_bounds"></a>
## Pc41 bounds

Validate bulk width and each ordinal before indexing. Native next_up supplies adjacent cutoff.

Linear pass over adjacency.

**Compared paths** · hnsw.rs:1813–1834 vs HnswGraphSearcher.java searchLevel

**Commits** · `eb76a889c`

- hnsw.rs L1813 (`crates/lucene-codecs/src/hnsw.rs#L1813`) · M53458, M53459

<a id="pcodecs41-pc41_construct"></a>
## Pc41 construct

Bound M and beam, seed split RNG, reciprocal log or one, wide and reduced beams.

Rust clamps reduced beam to one.

**Compared paths** · hnsw.rs:1867–1931 vs HnswGraphBuilder.java:139–216

**Commits** · `eb76a889c`

- hnsw.rs L1867 (`crates/lucene-codecs/src/hnsw.rs#L1867`) · M53460, M53461

<a id="pcodecs41-pc41_build"></a>
## Pc41 build

Add ascending ordinals, borrow graph, mutate scorer or consume graph.

Java finish also disables component joining.

**Compared paths** · hnsw.rs:1934–1949,2795–2797 vs HnswGraphBuilder.java:219–276,602–608

**Commits** · `eb76a889c`, `7cdaec8bc`

- hnsw.rs L1934 (`crates/lucene-codecs/src/hnsw.rs#L1934`) · M53462, M53463, M53464, M53485

<a id="pcodecs41-pc41_draw"></a>
## Pc41 draw

Retry zero then truncate scaled negative logarithm.

Same distribution, no bitwise math claim.

**Compared paths** · hnsw.rs:1952–1966 vs HnswGraphBuilder.java:594–600

**Commits** · `eb76a889c`

- hnsw.rs L1952 (`crates/lucene-codecs/src/hnsw.rs#L1952`) · M53465

<a id="pcodecs41-pc41_insert"></a>
## Pc41 insert

Create levels descending, single nearest above target, beam below. Nonempty supplied seeds trigger reduced base beam. Link upwards then promote.

Exclusive builder omits concurrent retries. Slice should contain distinct seeds.

**Compared paths** · hnsw.rs:1978–2081 vs HnswGraphBuilder.java:321–422

**Commits** · `eb76a889c`

- hnsw.rs L1978 (`crates/lucene-codecs/src/hnsw.rs#L1978`) · M53466, M53467, M53468

<a id="pcodecs41-pc41_diverse"></a>
## Pc41 diverse

Nearest first, skip self, reject if selected neighbor scores at least candidate similarity. Mask selects reciprocal links. Check duplicates on repair.

Twice M at base. Pair scoring grows with beam and degree.

**Compared paths** · hnsw.rs:2084–2198 vs HnswGraphBuilder.java:438–592

**Commits** · `eb76a889c`, `db5480c51`

- hnsw.rs L2084 (`crates/lucene-codecs/src/hnsw.rs#L2084`) · M53469, M53470, M53471

<a id="pcodecs41-pc41_join"></a>
## Pc41 join

Heap starts at coverage plus degree. Recompute stale gains and invalidate first and second neighbors. Reuse buffers and hash membership.

Wider counters and fewer temporary neighbor arrays.

**Compared paths** · hnsw.rs:2222–2324 vs UpdateGraphsUtils.java:41–119

**Commits** · `eb76a889c`, `e0f00a118`

- hnsw.rs L2222 (`crates/lucene-codecs/src/hnsw.rs#L2222`) · M53472

<a id="pcodecs41-pc41_gain"></a>
## Pc41 gain

Coverage limited to degree, two below nine else rounded up quarter. Negative gain high half plus ordinal low half orders heap.

Degree cap above codec limits.

**Compared paths** · hnsw.rs:2330–2369 vs UpdateGraphsUtils.java coverage and encode

**Commits** · `eb76a889c`

- hnsw.rs L2330 (`crates/lucene-codecs/src/hnsw.rs#L2330`) · M53473, M53474, M53475, M53476, M53477

<a id="pcodecs41-pc41_initialize"></a>
## Pc41 initialize

Allocate destination with source M. Copy then repair top down and rebalance only on deletes.

Work follows deletion distribution.

**Compared paths** · hnsw.rs:2382–2411 vs InitializedHnswGraphBuilder.java:300–315

**Commits** · `eb76a889c`

- hnsw.rs L2382 (`crates/lucene-codecs/src/hnsw.rs#L2382`) · M53478, M53479

<a id="pcodecs41-pc41_copy"></a>
## Pc41 copy

Skip mapped minus one, retain surviving neighbors with NaN scores. Check degree then track disconnected nodes by fractional loss or cumulative floor after loss.

Extra survivor pass.

**Compared paths** · hnsw.rs:2418–2530,2866–2871 vs InitializedHnswGraphBuilder.java:321–400

**Commits** · `eb76a889c`, `c612b166f`

- hnsw.rs L2418 (`crates/lucene-codecs/src/hnsw.rs#L2418`) · M53480, M53487

<a id="pcodecs41-pc41_repair"></a>
## Pc41 repair

Seed from remaining neighbors or descend from entry if none. Clear shared scratch and collector after each node.

Fresh connections allocate separate scratch.

**Compared paths** · hnsw.rs:2537–2606 vs HnswGraphBuilder.java:739–826

**Commits** · `eb76a889c`

- hnsw.rs L2537 (`crates/lucene-codecs/src/hnsw.rs#L2537`) · M53481, M53482

<a id="pcodecs41-pc41_balance"></a>
## Pc41 balance

Compare occupancy to population times inverse M to level power. Sample lower level and promote first entry or connect by search.

Guard against M one avoids nondecreasing target. Lower list copied.

**Compared paths** · hnsw.rs:2619–2699 vs InitializedHnswGraphBuilder.java:434–487

**Commits** · `eb76a889c`

- hnsw.rs L2619 (`crates/lucene-codecs/src/hnsw.rs#L2619`) · M53483

<a id="pcodecs41-pc41_merge"></a>
## Pc41 merge

Validate sources and map lengths, initialize first, update others then fill outside initialized set.

Secondary maps require nonnegative ordinals.

**Compared paths** · hnsw.rs:2726–2791,2873–2880 vs MergingHnswGraphBuilder.java:145–197

**Commits** · `eb76a889c`

- hnsw.rs L2726 (`crates/lucene-codecs/src/hnsw.rs#L2726`) · M53484, M53488

<a id="pcodecs41-pc41_update"></a>
## Pc41 update

Insert sorted join set then remaining nodes using earlier or join neighbors and their friends. Deduplicate via reused set and vector.

Discovery order may differ from Java set iteration.

**Compared paths** · hnsw.rs:2801–2861 vs MergingHnswGraphBuilder.java:197–235

**Commits** · `eb76a889c`, `e0f00a118`

- hnsw.rs L2801 (`crates/lucene-codecs/src/hnsw.rs#L2801`) · M53486

<a id="pcodecs41-pc41_drain"></a>
## Pc41 drain

Record minimum before popping each worst node into cleared scratch.

Reverse traversal yields nearest first.

**Compared paths** · hnsw.rs:2884–2891 vs HnswGraphBuilder.java:564–572

**Commits** · `ffdc0dafc`

- hnsw.rs L2884 (`crates/lucene-codecs/src/hnsw.rs#L2884`) · M53489

<a id="pcodecs41-pc41_threshold"></a>
## Pc41 threshold

Nonpositive threshold enables graph else require positive expected visits below population.

Writer separately checks vector count.

**Compared paths** · hnsw.rs:2895–2901 vs Lucene99HnswVectorsWriter.java:718–723

**Commits** · `eb76a889c`

- hnsw.rs L2895 (`crates/lucene-codecs/src/hnsw.rs#L2895`) · M53490

<a id="pcodecs41-pc41_testline"></a>
## Pc41 testline

Mutable scorer uses reciprocal one plus absolute distance on modular points. Snapshot node IDs by level.

Coordinates repeat every thousand. Scores excluded from edge comparison.

**Compared paths** · hnsw_concurrent/tests.rs:13–43 vs HnswGraphBuilder.java:321–422

**Commits** · `03b6c7c59`

- tests.rs L13 (`crates/lucene-codecs/src/hnsw_concurrent/tests.rs#L13`) · M53491, M53492, M53493, M53494, M53495

<a id="pcodecs41-pc41_testseq"></a>
## Pc41 testseq

Match 300 node single worker edges and entry. Cross chunk with 4596 growing nodes, verify prefix entry history, full copy and consuming conversion.

No earlier prefix adjacency comparison.

**Compared paths** · hnsw_concurrent/tests.rs:48–114 vs HnswConcurrentMergeBuilder.java:88–154

**Commits** · `03b6c7c59`, `185748520`

- tests.rs L48 (`crates/lucene-codecs/src/hnsw_concurrent/tests.rs#L48`) · M53496, M53497

<a id="pcodecs41-pc41_testread"></a>
## Pc41 testread

Two readers sample published snapshots during 3000 inserts. Require in-range hits and best score one.

Repeated coordinates permit equal best scores for different IDs. Scheduling may permit completed graph only.

**Compared paths** · hnsw_concurrent/tests.rs:121–157 vs HnswConcurrentMergeBuilder.java:334–353

**Commits** · `03b6c7c59`

- tests.rs L121 (`crates/lucene-codecs/src/hnsw_concurrent/tests.rs#L121`) · M53498

<a id="pcodecs41-pc41_testmany"></a>
## Pc41 testmany

Four workers build 2000 nodes in batches of 64. DFS from entry and check nonempty lists.

Strictly over 99 percent reachable required, no recall measurement.

**Compared paths** · hnsw_concurrent/tests.rs:160–188 vs HnswConcurrentMergeBuilder.java:88–154

**Commits** · `03b6c7c59`

- tests.rs L160 (`crates/lucene-codecs/src/hnsw_concurrent/tests.rs#L160`) · M53499

<a id="pcodecs41-pc41_testinit"></a>
## Pc41 testinit

Skip bit three and check remaining size. Reject worker, parameter, slot and mask errors. Check empty levels and stale promotion.

Marked slot left empty, unlike real initialized graph.

**Compared paths** · hnsw_concurrent/tests.rs:191–258 vs HnswConcurrentMergeBuilder.java:297–327

**Commits** · `03b6c7c59`

- tests.rs L191 (`crates/lucene-codecs/src/hnsw_concurrent/tests.rs#L191`) · M53500

<a id="pcodecs41-pc41_testpanic"></a>
## Pc41 testpanic

Wrapper delegates scoring ordinal and size, panics scoring node 50 or later. Expect worker error then build a separate healthy graph.

Requires unwinding. Separate graph avoids shared recovery assumptions.

**Compared paths** · hnsw_concurrent/tests.rs:264–309 vs HnswConcurrentMergeBuilder.java:136–154

**Commits** · `03b6c7c59`

- tests.rs L264 (`crates/lucene-codecs/src/hnsw_concurrent/tests.rs#L264`) · M53501, M53502, M53503, M53504

<a id="pcodecs41-pc41_testbad"></a>
## Pc41 testbad

Reject invalid beam and M and two extreme ordinals, verify no publication before valid zero.

Early errors only.

**Compared paths** · hnsw_concurrent/tests.rs:312–331 vs HnswGraphBuilder.java:195–205

**Commits** · `03b6c7c59`

- tests.rs L312 (`crates/lucene-codecs/src/hnsw_concurrent/tests.rs#L312`) · M53505

<a id="pcodecs41-pc41_conchunk"></a>
## Pc41 conchunk

Allocate once cells for chunks. Populate fixed levels, allocate growable chunks on demand, publish high water via atomic max. Flatten initialized chunks and truncate.

Dense increasing insertion assumed.

**Compared paths** · hnsw_concurrent.rs:85–160 vs OnHeapHnswGraph.java:105–176

**Commits** · `185748520`

- hnsw_concurrent.rs L85 (`crates/lucene-codecs/src/hnsw_concurrent.rs#L85`) · M53506, M53507, M53508, M53509, M53510, M53511, M53512

<a id="pcodecs41-pc41_conconvert"></a>
## Pc41 conconvert

Require fixed input, move levels to locks, preserve population and entry. Consume into fixed graph finding final occupied slot.

Moves outer storage. Entries are not rebuilt.

**Compared paths** · hnsw_concurrent.rs:166–201 vs OnHeapHnswGraph.java:105–176

**Commits** · `ffdc0dafc`, `185748520`

- hnsw_concurrent.rs L166 (`crates/lucene-codecs/src/hnsw_concurrent.rs#L166`) · M53513, M53514

<a id="pcodecs41-pc41_connode"></a>
## Pc41 connode

Bounds check then lock one node, increment population on first insert and initialize all levels with base capacity doubled plus spare.

Duplicate insertion clears levels.

**Compared paths** · hnsw_concurrent.rs:203–228 vs OnHeapHnswGraph.java:138–170

**Commits** · `ffdc0dafc`, `48a49e239`

- hnsw_concurrent.rs L203 (`crates/lucene-codecs/src/hnsw_concurrent.rs#L203`) · M53515, M53516

<a id="pcodecs41-pc41_conentry"></a>
## Pc41 conentry

Mutex pairs ordinal with height and guards first or expected-level replacement.

Java uses atomic reference. Pair accessor avoids split observations.

**Compared paths** · hnsw_concurrent.rs:231–248,680–682 vs OnHeapHnswGraph.java:223–257

**Commits** · `ffdc0dafc`, `185748520`

- hnsw_concurrent.rs L231 (`crates/lucene-codecs/src/hnsw_concurrent.rs#L231`) · M53517, M53518, M53536

<a id="pcodecs41-pc41_conview"></a>
## Pc41 conview

Report atomic population, locked entry and maximum slot. Copy neighbors under read lock. Materialize level IDs by checking occupied nodes in order.

Whole level scan takes individual locks, no single global snapshot.

**Compared paths** · hnsw_concurrent.rs:252–298 vs OnHeapHnswGraph.java:105–116,193–217,261–296 and HnswConcurrentMergeBuilder.java:334–353

**Commits** · `ffdc0dafc`, `185748520`

- hnsw_concurrent.rs L252 (`crates/lucene-codecs/src/hnsw_concurrent.rs#L252`) · M53519, M53520, M53521, M53522, M53523, M53524, M53525

<a id="pcodecs41-pc41_conwork"></a>
## Pc41 conwork

Claim disjoint batches via widened atomic progress, skip initialized ordinals, draw nonzero uniform for log levels.

Same seed per worker. Interleaving affects result.

**Compared paths** · hnsw_concurrent.rs:318–354 vs HnswConcurrentMergeBuilder.java:280–327

**Commits** · `ffdc0dafc`

- hnsw_concurrent.rs L318 (`crates/lucene-codecs/src/hnsw_concurrent.rs#L318`) · M53526, M53527

<a id="pcodecs41-pc41_coninsert"></a>
## Pc41 coninsert

Register levels, descend with one then beam search, reverse scratch to connect bottom up. Retry only unset levels after lost promotion.

Error if promotion fails without level change.

**Compared paths** · hnsw_concurrent.rs:360–423 vs HnswGraphBuilder.java:321–412

**Commits** · `ffdc0dafc`

- hnsw_concurrent.rs L360 (`crates/lucene-codecs/src/hnsw_concurrent.rs#L360`) · M53528

<a id="pcodecs41-pc41_conlink"></a>
## Pc41 conlink

Lock source during diverse selection then release before individual reverse writes. Validate target level on backlink.

Scorer work extends critical sections.

**Compared paths** · hnsw_concurrent.rs:430–488 vs HnswGraphBuilder.java:438–592

**Commits** · `ffdc0dafc`

- hnsw_concurrent.rs L430 (`crates/lucene-codecs/src/hnsw_concurrent.rs#L430`) · M53529

<a id="pcodecs41-pc41_conbuild"></a>
## Pc41 conbuild

Check workers, slots, beam, degree and mask. One scorer per scoped thread. Join all before propagating errors or consuming shared graph.

Java task executor handles workers. Panic conversion relies on unwinding.

**Compared paths** · hnsw_concurrent.rs:499–576 vs HnswConcurrentMergeBuilder.java:88–155

**Commits** · `ffdc0dafc`

- hnsw_concurrent.rs L499 (`crates/lucene-codecs/src/hnsw_concurrent.rs#L499`) · M53530

<a id="pcodecs41-pc41_congrow"></a>
## Pc41 congrow

Preallocate growable chunk directory, initialize empty entry and publication history. Configure individual inserter with independent beam, M and seeded generator.

Realtime extension beyond merge-only Java builder.

**Compared paths** · hnsw_concurrent.rs:591–601,687–706 vs HnswGraphBuilder.java:139–216

**Commits** · `185748520`

- hnsw_concurrent.rs L591 (`crates/lucene-codecs/src/hnsw_concurrent.rs#L591`) · M53531, M53537

<a id="pcodecs41-pc41_conpublish"></a>
## Pc41 conpublish

Under mutex record entry changes by ordinal limit. Clamp request and binary partition entry history to recover prefix start.

History stores entry metadata only, no old adjacency lists.

**Compared paths** · hnsw_concurrent.rs:606–639 vs OnHeapHnswGraph.java:193–242

**Commits** · `185748520`

- hnsw_concurrent.rs L606 (`crates/lucene-codecs/src/hnsw_concurrent.rs#L606`) · M53532, M53533, M53534

<a id="pcodecs41-pc41_concopy"></a>
## Pc41 concopy

Validate requested published count and clone each current level under individual read lock. Return growable graph with historical entry and requested extent.

Normal buffer copy serializes insertion and requires exact current count.

**Compared paths** · hnsw_concurrent.rs:647–677 vs OnHeapHnswGraph.java:105–176

**Commits** · `185748520`

- hnsw_concurrent.rs L647 (`crates/lucene-codecs/src/hnsw_concurrent.rs#L647`) · M53535

