# Directory readers, doc values and sets

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="odocs-odocs-suffix"></a>
## Odocs suffix

Recognize exact unsuffixed names before stripping a segment or compound prefix. Reconstruct an extension. Copy archive or loose filenames, filter by extension, sort and deduplicate suffixes.

Java constructs each filename from a supplied group suffix.

**Compared paths** · IndexFileNames.java:90–107,137–144 and directory_reader.rs:2467–2510

**Commits** · `eb76a889c`, `e9d673cb5`, `4ba88df68`

- directory_reader.rs L2467 (`crates/lucene-search/src/directory_reader.rs#L2467`) · M73159, M73160, M73161

<a id="odocs-odocs-input"></a>
## Odocs input

Look up the first filename ending in the requested extension. The ordinary opener supplies default alignment. Delegate alignment to the advised opener and return only its compound member or loose input.

Requires an unambiguous extension. Alignment is a backend hint.

**Compared paths** · Lucene90CompoundReader.java:173–186,220–224 and directory_reader.rs:2523–2525,2577–2622

**Commits** · `c727b84d3`, `318279793`, `8708ab6d1`, `cff22d59c`

- directory_reader.rs L2523 (`crates/lucene-search/src/directory_reader.rs#L2523`) · M73162, M73164, M73165, M73166

<a id="odocs-odocs-diagnostic"></a>
## Odocs diagnostic

Debug formatting reads the initialization state of term vector metadata once without decoding it.

Rust diagnostic only.

**Compared paths** · SegmentCoreReaders.java:105–134 and directory_reader.rs:2677–2681

**Commits** · `a7852e477`

- directory_reader.rs L2677 (`crates/lucene-search/src/directory_reader.rs#L2677`) · M73168

<a id="odocs-odocs-discovery"></a>
## Odocs discovery

Try the latest generation and preserve the first failure unless a later generation succeeds. Each retry requires generation progress. Rust uses one listing per attempt to reduce remote round trips.

Java first compares two sorted listings for consistency.

**Compared paths** · SegmentInfos.java:838–899 and directory_reader.rs:2747–2783

**Commits** · `92d8abbb6`, `c727b84d3`

- directory_reader.rs L2747 (`crates/lucene-search/src/directory_reader.rs#L2747`) · M73169, M73170

<a id="odocs-odocs-commit"></a>
## Odocs commit

Delegate commit enumeration and parse explicit commits by name. Fresh opens supply no old leaves. Reopens offer current leaves and reapply the wrapper. Equal generation suppresses reopening.

Assumes the same index. Java validates explicit commit directory identity and checks currency for latest.

**Compared paths** · DirectoryReader.java:445–485, StandardDirectoryReader.java:478–511 and directory_reader.rs:2787–2818,3010–3038

**Commits** · `e6d70c00c`, `c28dde965`, `92d8abbb6`, `2066cf8ba`, `464cd2fb9`

- directory_reader.rs L2787 (`crates/lucene-search/src/directory_reader.rs#L2787`) · M73171, M73172, M73173, M73174, M73179, M73180

<a id="odocs-odocs-reuse"></a>
## Odocs reuse

Index readers by name and ID. Compare deletion, metadata and DocValues generations to choose clone, live mask reload or fresh open. Collect parallel results in commit order, assign checked bases and create a new context and reader caches.

Java also considers compound status and NRT state. Reuse costs depend on the update.

**Compared paths** · StandardDirectoryReader.java:189–232,262–360, SegmentReader.java:126–163 and directory_reader.rs:2829–2913

**Commits** · `c28dde965`, `a7852e477`, `eb76a889c`, `774c47c43`

- directory_reader.rs L2829 (`crates/lucene-search/src/directory_reader.rs#L2829`) · M73175

<a id="odocs-odocs-norm-table"></a>
## Odocs norm table

Cache 256 inverse norm factors under a mutex keyed by average length float bits. Return a shared handle.

Default BM25 parameters. Java builds the factors as scorer state.

**Compared paths** · BM25Similarity.java:179–185 and directory_reader.rs:2920–2926

**Commits** · `4cc060492`

- directory_reader.rs L2920 (`crates/lucene-search/src/directory_reader.rs#L2920`) · M73176

<a id="odocs-odocs-ordinals"></a>
## Odocs ordinals

Check the per-view map before sharing across views or merging locally. The run-aware path scans leaves for buffered keyword runs. It can keep terms for remapping or fall back to a full map.

The run path supports Rust aggregation over buffered documents. Java builds ordinals for the named field.

**Compared paths** · MultiDocValues.java:594–628,640–674, OrdinalMap.java:127–167, directory_reader.rs:2933–2979 and global_ords.rs:406–485

**Commits** · `1651c7133`, `17285d739`, `baebcd38f`

- directory_reader.rs L2933 (`crates/lucene-search/src/directory_reader.rs#L2933`) · M73177, M73178

<a id="odocs-odocs-reader-access"></a>
## Odocs reader access

Borrow the reader cache helper and ordered leaf slice in constant time.

References are tied to the reader.

**Compared paths** · StandardDirectoryReader.java:508–511,678–680 and directory_reader.rs:3042–3049

**Commits** · `2066cf8ba`, `c727b84d3`

- directory_reader.rs L3042 (`crates/lucene-search/src/directory_reader.rs#L3042`) · M73181, M73182

<a id="odocs-odocs-soft-view"></a>
## Odocs soft view

Reapply soft deletion wrapping on reopen when configured. Rebase replacement leaves and set fresh context, caches and reader identity while retaining the lifetime hold.

Linear leaf walk. Deletion mask construction is delegated.

**Compared paths** · FilterDirectoryReader.java:91–124, SoftDeletesDirectoryReaderWrapper.java:102–128 and directory_reader.rs:3058–3090

**Commits** · `464cd2fb9`, `774c47c43`

- directory_reader.rs L3058 (`crates/lucene-search/src/directory_reader.rs#L3058`) · M73183, M73184

<a id="odocs-odocs-append"></a>
## Odocs append

Chain cloned old readers with owned new readers, check total maxDoc in wide arithmetic, assign bases and recompute cache policy. Retain the parent ordinal cache and NRT hold.

Rust buffered view extension. Java composite construction supplies the document-base comparison.

**Compared paths** · BaseCompositeReader.java:74–112 and directory_reader.rs:3097–3132

**Commits** · `616674dec`, `85049e9a5`, `7b249a977`

- directory_reader.rs L3097 (`crates/lucene-search/src/directory_reader.rs#L3097`) · M73185

<a id="odocs-odocs-view"></a>
## Odocs view

Field-only convenience call delegates to the combined view. Validate the per-leaf hidden-field list length, derive a view per leaf and attach separate context and caches.

Per-leaf transformations are delegated.

**Compared paths** · FilterDirectoryReader.java:58–78,91–93 and directory_reader.rs:3140–3179

**Commits** · `80e1059c1`, `60169da32`

- directory_reader.rs L3140 (`crates/lucene-search/src/directory_reader.rs#L3140`) · M73186, M73187

<a id="odocs-odocs-permutation"></a>
## Odocs permutation

Apply a supplied permutation, clone and rebase each selected leaf and bind a fresh reader context. Retain soft-delete policy and NRT hold.

Assumes a valid permutation. Java can apply a comparator during construction.

**Compared paths** · BaseCompositeReader.java:74–112 and directory_reader.rs:3181–3205

**Commits** · `50ac82f4b`, `464cd2fb9`

- directory_reader.rs L3181 (`crates/lucene-search/src/directory_reader.rs#L3181`) · M73188

<a id="odocs-odocs-totals"></a>
## Odocs totals

Each total folds leaves with saturating addition. maxDoc includes deletions and numDocs reads live counts. Checked totals remain within the document limit.

Java stores maxDoc during construction and lazily remembers numDocs.

**Compared paths** · BaseCompositeReader.java:83–112,142–166 and directory_reader.rs:2160–2165,3211–3222

**Commits** · `e6d70c00c`

- directory_reader.rs L3211 (`crates/lucene-search/src/directory_reader.rs#L3211`) · M73189, M73190

<a id="odocs-odocs-statistics"></a>
## Odocs statistics

Accumulate frequency and document counts before deriving average length. Return absence for an unseen field. Sum term document frequencies with error propagation.

Reader statistics visit each leaf. Live-hit filtering occurs separately.

**Compared paths** · IndexSearcher.java:1157–1181, BM25Similarity.java:107–109, BaseCompositeReader.java:197–208 and directory_reader.rs:3235–3256

**Commits** · `eb76a889c`, `ac04e49f8`, `aed5129f2`

- directory_reader.rs L3235 (`crates/lucene-search/src/directory_reader.rs#L3235`) · M73191, M73192

<a id="odocs-odocs-norm-plans"></a>
## Odocs norm plans

Build a plan per present field with average, inverse table and source per segment. Compute outside the lock and use the published winner. Transpose plans to leaf maps. The extra-statistics variant adds callback counts, builds fresh tables and returns leaf maps and field averages.

Field-by-leaf work remains for map assembly. Absent sources are omitted, extra statistics uncached.

**Compared paths** · BM25Similarity.java:107–109,179–185, IndexSearcher.java:1157–1181 and directory_reader.rs:3284–3407

**Commits** · `aed5129f2`, `ac04e49f8`, `30a08ab4d`

- directory_reader.rs L3284 (`crates/lucene-search/src/directory_reader.rs#L3284`) · M73194, M73195, M73196

<a id="odocs-odocs-points"></a>
## Odocs points

Inspect each leaf, publish metadata once per segment when present and install an empty reader for absent files. Reuse inputs when the vector is nonempty.

Java opens the points producer with its core. Rust defers assembly until points are requested.

**Compared paths** · SegmentCoreReaders.java:130–134, CodecReader.java:223–238 and directory_reader.rs:868–883,3494–3524

**Commits** · `6c3eb8f69`, `7a3d917f3`, `80e1059c1`

- directory_reader.rs L3494 (`crates/lucene-search/src/directory_reader.rs#L3494`) · M73198

<a id="odocs-odocs-fixture"></a>
## Odocs fixture

Resolve fixture paths and parse manifest properties, IDs, suffixes, field numbers and nonmissing indexes. Load metadata and data, attach separate presence bytes by version, then parse the requested skipper.

Assumes generated manifests. Setup reads full files.

**Compared paths** · IndexFileNames.java:90–107, FieldExistsQuery.java:53–80 and doc_value_query/tests.rs:10–89,230–273,974–980

**Commits** · `cf85e49ba`, `539a5dcf3`

- tests.rs L10 (`crates/lucene-search/src/doc_value_query/tests.rs#L10`) · M73200, M73201, M73202, M73203, M73204, M73205, M73206, M73207, M73215, M73216, M73217, M73258

<a id="odocs-odocs-presence"></a>
## Odocs presence

Check five column types against manifest and literal IDs, one deletion, absent metadata and pointwise presence against iteration.

Five-document fixtures.

**Compared paths** · FieldExistsQuery.java:53–80,178–216 and doc_value_query/tests.rs:92–175

**Commits** · `cf85e49ba`

- tests.rs L92 (`crates/lucene-search/src/doc_value_query/tests.rs#L92`) · M73208, M73209, M73210, M73211

<a id="odocs-odocs-plan-tests"></a>
## Odocs plan tests

Check the one-eighth cutoff using 800, 807 and 808 at lead 100. Include maximum, absent and negative estimates.

Absent and negative estimates cover Rust policy.

**Compared paths** · IndexOrDocValuesQuery.java:183–193 and doc_value_query/tests.rs:180–228

**Commits** · `cf85e49ba`

- tests.rs L180 (`crates/lucene-search/src/doc_value_query/tests.rs#L180`) · M73212, M73213, M73214

<a id="odocs-odocs-range"></a>
## Odocs range

Traverse values with inclusive bounds and live checks. Fixtures cover endpoints, gaps, missing and deleted IDs. Adapt a synthetic constant entry to empty, zero-length and malformed byte cases.

Presence traversal and decoding are delegated to NumericReader.

**Compared paths** · SortedNumericDocValuesRangeQuery.java:136–157, DocValuesRangeIterator.java:49–60 and doc_value_query.rs:114–135, doc_value_query/tests.rs:451–581

**Commits** · `4eb28a01b`, `7867edc49`, `cf85e49ba`, `3dca853f7`

- doc_value_query.rs L114 (`crates/lucene-search/src/doc_value_query.rs#L114`) · M73291
- tests.rs L451 (`crates/lucene-search/src/doc_value_query/tests.rs#L451`) · M73226, M73227, M73228, M73229, M73230, M73231, M73232, M73233, M73234, M73235

<a id="odocs-odocs-skipping"></a>
## Odocs skipping

Compare finest interval bounds, clip document limits and probe live candidates. Compare to a full sweep, bound narrow-range decodes, check all, none, deleted, empty and malformed inputs.

Visit each base interval. Decode counts exclude missing-value probes. Java supports block decisions.

**Compared paths** · DocValuesRangeIterator.java:49–60,277–320,427–455 and doc_value_query.rs:172–208, doc_value_query/tests.rs:278–445

**Commits** · `dda9c158d`, `b6f54d6a1`, `cf85e49ba`

- doc_value_query.rs L172 (`crates/lucene-search/src/doc_value_query.rs#L172`) · M73292
- tests.rs L278 (`crates/lucene-search/src/doc_value_query/tests.rs#L278`) · M73218, M73219, M73220, M73221, M73222, M73223, M73224, M73225

<a id="odocs-odocs-ordinal-range"></a>
## Odocs ordinal range

Collect live documents inside inclusive ordinal limits. Test equality, two ordinals, out-of-range bounds and deletion.

Caller supplies local ordinals.

**Compared paths** · SortedSetDocValuesRangeQuery.java:117–169, DocValuesRangeIterator.java:96–109 and doc_value_query.rs:216–234, doc_value_query/tests.rs:588–636

**Commits** · `4eb28a01b`, `7867edc49`, `cf85e49ba`

- doc_value_query.rs L216 (`crates/lucene-search/src/doc_value_query.rs#L216`) · M73293
- tests.rs L588 (`crates/lucene-search/src/doc_value_query/tests.rs#L588`) · M73236, M73237, M73238, M73239

<a id="odocs-odocs-full-sort"></a>
## Odocs full sort

Look up each candidate, exclude missing values or substitute a default, sort retained pairs by signed value and ID. Check fixture order, constant ties, both missing policies, empty input and errors.

Complete result retains up to all candidates.

**Compared paths** · LongComparator.java:79–106, TopFieldCollector.java:93–126 and doc_value_query.rs:282–301, doc_value_query/tests.rs:641–698,937–944

**Commits** · `4eb28a01b`, `cf85e49ba`

- doc_value_query.rs L282 (`crates/lucene-search/src/doc_value_query.rs#L282`) · M73294
- tests.rs L641 (`crates/lucene-search/src/doc_value_query/tests.rs#L641`) · M73240, M73241, M73242, M73243, M73244, M73254

<a id="odocs-odocs-bounded-sort"></a>
## Odocs bounded sort

Reuse one reader and offer candidates to a sorted vector bounded by K. Assertions cover directions, truncation, lower ID ties, missing policies and bad bytes.

Bounded storage permits linear insertion moves. Java updates heap slots.

**Compared paths** · TopFieldCollector.java:93–126,447–451, LongComparator.java:79–106 and doc_value_query.rs:324–345, collector.rs:1355–1418, doc_value_query/tests.rs:703–872

**Commits** · `e0966859a`, `7867edc49`, `cf85e49ba`

- doc_value_query.rs L324 (`crates/lucene-search/src/doc_value_query.rs#L324`) · M73295
- tests.rs L703 (`crates/lucene-search/src/doc_value_query/tests.rs#L703`) · M73245, M73246, M73247, M73248, M73249, M73250, M73251, M73252

<a id="odocs-odocs-sort-range"></a>
## Odocs sort range

Stream range matches into a collector with document base. Reuse identical column values and skip noncompetitive values on that path. Otherwise decode the second key, retaining its first error. Wrapper uses base zero. Tests filter one column and rank by another both ways and at K two.

Tie shortcut assumes globally ascending visits.

**Compared paths** · TopFieldCollector.java:93–126, LongComparator.java:79–106 and doc_value_query.rs:369–472, doc_value_query/tests.rs:875–934

**Commits** · `e0966859a`, `7867edc49`, `cf85e49ba`

- doc_value_query.rs L369 (`crates/lucene-search/src/doc_value_query.rs#L369`) · M73296, M73297
- tests.rs L875 (`crates/lucene-search/src/doc_value_query/tests.rs#L875`) · M73253

<a id="odocs-odocs-selector"></a>
## Odocs selector

Min or max reduce a decoded slice to one optional value per live document before inclusive filtering. Check singleton, empty and multiple inputs, differing selected matches, endpoints, missing, deletion and truncated bytes.

Selector range is a Rust convenience operation. Java selectors are the reduction comparison.

**Compared paths** · SortedNumericSelector.java:117–141,166–202 and doc_value_query.rs:496–543, doc_value_query/tests.rs:949–966,1110–1227,1347–1362

**Commits** · `0f4bb2722`, `cf85e49ba`

- doc_value_query.rs L496 (`crates/lucene-search/src/doc_value_query.rs#L496`) · M73298, M73299
- tests.rs L949 (`crates/lucene-search/src/doc_value_query/tests.rs#L949`) · M73255, M73256, M73257, M73265, M73266, M73267, M73268, M73269, M73270, M73277

<a id="odocs-odocs-any-value"></a>
## Odocs any value

Reject inverted ranges. For each live ID decode an ordered value vector and stop comparisons at the first value meeting the lower bound. Tests cover a non-extreme hit, differences from each selector, missing values, deletion and errors.

The comparison loop and value decoding have separate costs. Java tests values through nextValue.

**Compared paths** · SortedNumericDocValuesRangeQuery.java:124–164, DocValuesRangeIterator.java:70–88 and doc_value_query.rs:573–603, doc_value_query/tests.rs:985–1107

**Commits** · `eb76a889c`, `cf85e49ba`, `3dca853f7`

- doc_value_query.rs L573 (`crates/lucene-search/src/doc_value_query.rs#L573`) · M73300
- tests.rs L985 (`crates/lucene-search/src/doc_value_query/tests.rs#L985`) · M73259, M73260, M73261, M73262, M73263, M73264

<a id="odocs-odocs-selector-sort"></a>
## Odocs selector sort

Reduce each candidate column by min or max. Apply exclusion or a default, sort pairs by selected value and then ID. Cases cover both choices, missing policies, ties, empty input, bad bytes and sorted-set ordinals for filtering and ranking.

Full-result sort stores the retained pairs. Ordinal tests use a single local dictionary.

**Compared paths** · SortedNumericSelector.java:117–141,166–202, SortedSetSelector.java:120–160 and doc_value_query.rs:608–629, doc_value_query/tests.rs:1230–1344,1365–1447

**Commits** · `0f4bb2722`, `cf85e49ba`

- doc_value_query.rs L608 (`crates/lucene-search/src/doc_value_query.rs#L608`) · M73301
- tests.rs L1230 (`crates/lucene-search/src/doc_value_query/tests.rs#L1230`) · M73271, M73272, M73273, M73274, M73275, M73276, M73278, M73279, M73280

<a id="odocs-odocs-source-tests"></a>
## Odocs source tests

Construct fixture metadata, manifests and segment IDs. Test precedence of norms, vectors and DocValues, unsupported indexed-only input and leaf completeness for each source via terms, vector count, points and skipper counts.

These checks supply statistics directly. No reader-wide rewrite is executed here.

**Compared paths** · FieldExistsQuery.java:129–154,178–210 and doc_value_query/tests.rs:1453–1540,1737–1815

**Commits** · `cf85e49ba`

- tests.rs L1453 (`crates/lucene-search/src/doc_value_query/tests.rs#L1453`) · M73281, M73282, M73283, M73284, M73290

<a id="odocs-odocs-presence-tests"></a>
## Odocs presence tests

Compare norm hits to dense and sparse manifest values. Compare sorted vector hits to size and ordinal samples. Check masked deletions, negative and oversized IDs and a failed vector lookup.

Vector fixture uses float values and selected ordinal checks.

**Compared paths** · FieldExistsQuery.java:178–186 and doc_value_query/tests.rs:1546–1732

**Commits** · `cf85e49ba`

- tests.rs L1546 (`crates/lucene-search/src/doc_value_query/tests.rs#L1546`) · M73285, M73286, M73287, M73288, M73289

<a id="odocs-odocs-conjunction"></a>
## Odocs conjunction

Box sorted streams with lookahead. Find the greatest head and consume lower IDs until all agree, then consume all matching heads. Tests cover no, partial, full and three-way overlap, empty legs and zero or one input.

This helper advances sequentially through decoded lists. Java supports targeted advance and chooses lead iterators.

**Compared paths** · ConjunctionDISI.java:167–213 and docid_set.rs:67–109, docid_set/tests.rs:351–357,499–546

**Commits** · `cda79655a`, `cf85e49ba`

- docid_set.rs L67 (`crates/lucene-search/src/docid_set.rs#L67`) · M73353, M73354
- tests.rs L351 (`crates/lucene-search/src/docid_set/tests.rs#L351`) · M73326, M73327, M73335, M73336, M73337, M73338, M73339, M73340, M73341

<a id="odocs-odocs-disjunction"></a>
## Odocs disjunction

Peek at all inputs for the minimum ID, consume every tied head and emit once. Cases check disjoint, identical, partial, empty-leg and zero-leg unions.

Two clause scans per emitted ID. Java splits between a priority queue and other clauses. This is a standalone iterator.

**Compared paths** · DisjunctionDISIApproximation.java:47–78,121–152 and docid_set.rs:126–152, docid_set/tests.rs:359–361,549–580

**Commits** · `cda79655a`, `cf85e49ba`

- docid_set.rs L126 (`crates/lucene-search/src/docid_set.rs#L126`) · M73355, M73356
- tests.rs L359 (`crates/lucene-search/src/docid_set/tests.rs#L359`) · M73328, M73342, M73343, M73344, M73345, M73346

<a id="odocs-odocs-window"></a>
## Odocs window

Keep offsets into sorted lists. Choose the minimum remaining head, align to 4096, use a wide exclusive bound and gather bits and optional counts. Replay and clear the touched word span in order, skipping windows with no survivors.

All clauses are inspected per occupied window. Java uses head and tail queues. Captured changes widen the vote counters to usize.

**Compared paths** · BooleanScorer.java:104–146,226–305 and docid_set.rs:221–346

**Commits** · `eb76a889c`

- docid_set.rs L221 (`crates/lucene-search/src/docid_set.rs#L221`) · M73357, M73358, M73359, M73360

<a id="odocs-odocs-window-tests"></a>
## Odocs window tests

Use a sorted map vote oracle and a worker timeout. Compare zero to three required votes across empty, sparse, dense, adjacent-window and signed-limit lists. Verify reset, shape gate and 65536-way voting with one missing vote in the middle window.

The final boundary case belongs to the captured changes. Standalone inputs can exceed usual query clause and document limits.

**Compared paths** · BooleanScorer.java:104–146,226–305 and docid_set/tests.rs:363–496,623–628

**Commits** · `cf85e49ba`, `eb76a889c`

- tests.rs L363 (`crates/lucene-search/src/docid_set/tests.rs#L363`) · M73329, M73330, M73331, M73332, M73333, M73334, M73352

<a id="odocs-odocs-exclusion"></a>
## Odocs exclusion

Hold one excluded head, consume earlier IDs as the base advances and suppress equal IDs. Tests cover shared, absent, complete, irrelevant and empty-base cases.

Linear in consumed inputs, assuming ascending duplicate-free streams. No two-phase scoring here.

**Compared paths** · ReqExclScorer.java:148–185 and docid_set.rs:361–382, docid_set/tests.rs:583–620

**Commits** · `cda79655a`, `cf85e49ba`

- docid_set.rs L361 (`crates/lucene-search/src/docid_set.rs#L361`) · M73361, M73362
- tests.rs L583 (`crates/lucene-search/src/docid_set/tests.rs#L583`) · M73347, M73348, M73349, M73350, M73351

<a id="odocs-odocs-block-representation"></a>
## Odocs block representation

Compare variants and payloads structurally, including dense length and words. Read stored cardinality or emptiness in constant time. Sum all block slots and payloads on demand. Tests compare sparse footprint, payload classes and equality.

Java precomputes the byte charge. Logical accounting excludes allocator overhead.

**Compared paths** · RoaringDocIdSet.java:69–110,372–389 and docid_set.rs:454–533, docid_set/tests.rs:166–181,273–324

**Commits** · `eb76a889c`, `cf85e49ba`

- docid_set.rs L454 (`crates/lucene-search/src/docid_set.rs#L454`) · M73364, M73365, M73366, M73367, M73368
- tests.rs L166 (`crates/lucene-search/src/docid_set/tests.rs#L166`) · M73318, M73322, M73323

<a id="odocs-odocs-block-read"></a>
## Odocs block read

Split IDs into 16-bit blocks and local offsets. Membership uses endpoint tests, binary search or a bounded bit lookup. Iteration skips empty blocks and merges local ranges, arrays, complements or masked trailing-zero scans back to global IDs. Builders in tests exercise all encodings and the short final block.

Rust adds direct membership. Iteration assumes unused high bits are clear.

**Compared paths** · RoaringDocIdSet.java:237–324,399–460 and docid_set.rs:404–424,540–570,607–686, docid_set/tests.rs:9–74,140–150

**Commits** · `eb76a889c`, `b6f54d6a1`, `cf85e49ba`

- docid_set.rs L404 (`crates/lucene-search/src/docid_set.rs#L404`) · M73363, M73369, M73370, M73371, M73372, M73373
- tests.rs L9 (`crates/lucene-search/src/docid_set/tests.rs#L9`) · M73310, M73311, M73312, M73316

<a id="odocs-odocs-block-build"></a>
## Odocs block build

Require strictly increasing bounded IDs. Buffer up to 4096 local shorts, promote to a bounded bitset and flush on block transition or finish. Prefer full and contiguous blocks, then short arrays, inverse arrays with fewer than 4096 holes in a full-width block or dense bits.

Tests check density boundaries, duplicate and invalid IDs. The inverse case checks all 65536 positions for holes. Java flips and enumerates set bits.

**Compared paths** · RoaringDocIdSet.java:59–128,176–195,230–235 and docid_set.rs:707–830, docid_set/tests.rs:86–135,156–160

**Commits** · `eb76a889c`, `b6f54d6a1`, `cf85e49ba`

- docid_set.rs L707 (`crates/lucene-search/src/docid_set.rs#L707`) · M73374, M73375, M73376, M73377, M73378
- tests.rs L86 (`crates/lucene-search/src/docid_set/tests.rs#L86`) · M73313, M73314, M73315, M73317

<a id="odocs-odocs-cached"></a>
## Odocs cached

Dispatch counts, byte estimates, checked membership and ordered iteration to the stored bitmap or Roaring set. Test both sides of the one-percent threshold, agreement with input bits, bounds of short blocks and emptiness including zero maxDoc.

The fixture converts materialized bits by cardinality. Java chooses a representation using estimated cost before collection.

**Compared paths** · LRUQueryCache.java:523–534,598–626, RoaringDocIdSet.java:372–418 and docid_set.rs:875–932, docid_set/tests.rs:187–265,329–349

**Commits** · `eb76a889c`, `cf85e49ba`

- docid_set.rs L875 (`crates/lucene-search/src/docid_set.rs#L875`) · M73380, M73381, M73382, M73383, M73384, M73385
- tests.rs L187 (`crates/lucene-search/src/docid_set/tests.rs#L187`) · M73319, M73320, M73321, M73324, M73325

<a id="odocs-odocs-dense-choice"></a>
## Odocs dense choice

Select windows when maxDoc reaches 2048 and cost reaches one thirty-second of maxDoc. Choose live-first confirmation for scored sparse fallback or optional leapfrog at cost at most one quarter. Test saturation by comparing the competitive threshold with the constant score.

Models candidate and termination behavior. Caller supplies the approximation cost and score requirements.

**Compared paths** · ConstantScoreScorerSupplier.java:78–107, DenseConjunctionBulkScorer.java:127–151,223–250 and document/dense_bulk.rs:23–90

**Commits** · `f43920cdd`, `4d140fcda`, `539a5dcf3`

- dense_bulk.rs L23 (`crates/lucene-search/src/document/dense_bulk.rs#L23`) · M73386, M73387, M73388, M73389

<a id="odocs-odocs-dense-window"></a>
## Odocs dense window

A candidate without a run supplies an empty interval. At a new window, check saturation and choose a 4096-document end or a qualifying half-window run, extending unmasked runs. Pass over rejected spans while advancing window boundaries. Mask live hits and check immediate saturation outside windows.

Window scheduling only. Caller determines how values and hits are decoded.

**Compared paths** · DenseConjunctionBulkScorer.java:127–151,170–215 and document/dense_bulk.rs:94–171

**Commits** · `f43920cdd`, `aca8c648f`

- dense_bulk.rs L94 (`crates/lucene-search/src/document/dense_bulk.rs#L94`) · M73390, M73391, M73392, M73393

<a id="odocs-odocs-skip-blocks"></a>
## Odocs skip blocks

Start at minus one. Return base-level bounds and allow the caller to move within the block. Increment locally when inside a positioned block, otherwise advance the skipper by document and value range and clamp to its minimum ID.

skip_to assumes a position inside the current block. Iterator advancement uses saturating arithmetic.

**Compared paths** · SkipBlockRangeIterator.java:50–88 and document/dense_bulk.rs:184–221

**Commits** · `f43920cdd`, `df6ad5a8a`

- dense_bulk.rs L184 (`crates/lucene-search/src/document/dense_bulk.rs#L184`) · M73394, M73395, M73396, M73397

<a id="odocs-odocs-skip-runs"></a>
## Odocs skip runs

Prove an interval by value containment and full document coverage. Extend the approximation boundary through enclosing proven intervals. Return an empty confirmed run for uncertain or exhausted state.

Classification is recomputed when requested. Work is bounded by the number of levels.

**Compared paths** · SkipBlockRangeIterator.java:90–138, DocValuesRangeIterator.java:332–346 and document/dense_bulk.rs:224–260

**Commits** · `f43920cdd`, `aca8c648f`

- dense_bulk.rs L224 (`crates/lucene-search/src/document/dense_bulk.rs#L224`) · M73398, M73399, M73400

<a id="odocs-odocs-distance"></a>
## Odocs distance

Require positive pivot. Compare wrapped unsigned distances across the origin, stop at the first straddling pair and saturate overflowing absolute distances to signed maximum. Both compute the weighted ratio in double precision and return float.

Both select the higher endpoint at equal distance despite the local lower-tie comment. Equal distances give equal scores.

**Compared paths** · LongDistanceFeatureQuery.java:50–57,115–154,265–267,297–309 and document/distance_feature.rs:38–85

**Commits** · `5d9edc366`

- distance_feature.rs L38 (`crates/lucene-search/src/document/distance_feature.rs#L38`) · M73401, M73402, M73403, M73404

