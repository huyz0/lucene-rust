# Point and sorted ranges

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="ranges-range-iodv-identity"></a>
## Range iodv identity

The index and random-access clauses form an ordered pair. Rust boxes each clause and derives equality, with structural hashing visiting both children in order. Java exposes accessors and formats each child, Rust exposes fields and uses a short description in explain.

Construction stores two children. Equality and hashing depend on their structures and assume equivalent match sets.

**Compared paths** · IndexOrDocValuesQuery.java:68–110 and extended_query.rs:1418–1432, query/partial.rs:155–158, explain.rs:385–397

**Commits** · `1ed26e29b`, `3f59e1f06`

- IndexOrDocValuesQuery.java L68 (`java/core/src/java/org/apache/lucene/search/IndexOrDocValuesQuery.java#L68`) · M20225, M20226, M20227, M20228, M20229, M20230

<a id="ranges-range-iodv-rewrite"></a>
## Range iodv rewrite

Java rewrites both children and checks for match-all, match-none, field-exists and identical queries in order. In the Rust routes inspected, native long-range rewrites recurse through selected clause kinds and the extended wrapper chooses a supplier per leaf.

Global simplification depends on which query representation reached the reader and whether an upstream caller rewrote it first.

**Compared paths** · IndexOrDocValuesQuery.java:112–138 and multi_segment.rs:2359–2419, exec/extended.rs:331–410

**Commits** · `6c3eb8f69`, `1ed26e29b`

- IndexOrDocValuesQuery.java L112 (`java/core/src/java/org/apache/lucene/search/IndexOrDocValuesQuery.java#L112`) · M20231

<a id="ranges-range-iodv-visitor"></a>
## Range iodv visitor

Both visit the index side first and the doc-values side second using one required subvisitor. The cost includes both accepted subtrees even though execution picks a side.

Visitor pruning is separate from ordinary Boolean execution.

**Compared paths** · IndexOrDocValuesQuery.java:140–145 and query_visitor.rs:531–537

**Commits** · `30e11744e`

- IndexOrDocValuesQuery.java L140 (`java/core/src/java/org/apache/lucene/search/IndexOrDocValuesQuery.java#L140`) · M20232

<a id="ranges-range-iodv-document"></a>
## Range iodv document

Java forwards a single-document request to the doc-values weight. Rust uses the general scorer to advance for Matches and resolves a vector of live scored hits before searching for the target in the general extended explanation.

The two operations have distinct allocation costs. A scorer used for membership need not expose positions.

**Compared paths** · IndexOrDocValuesQuery.java:153–163 and matches.rs:590–629,665–671, explain.rs:665–674, exec/extended.rs:2772–2823

**Commits** · `1ed26e29b`

- IndexOrDocValuesQuery.java L153 (`java/core/src/java/org/apache/lucene/search/IndexOrDocValuesQuery.java#L153`) · M20234, M20235

<a id="ranges-range-iodv-count"></a>
## Range iodv count

Java asks the index weight for an exact count and consults the second weight on unknown. Rust unwraps the index child for lone-leaf shortcuts and unscored operands, including exact tree counts when applicable.

Unknown shortcut results require the caller to continue counting. Live masks and operand shape affect eligibility.

**Compared paths** · IndexOrDocValuesQuery.java:165–172 and lib.rs:2421–2433,2465–2508, weight_count.rs:317–331

**Commits** · `1dde5d0c8`

- IndexOrDocValuesQuery.java L165 (`java/core/src/java/org/apache/lucene/search/IndexOrDocValuesQuery.java#L165`) · M20236

<a id="ranges-range-iodv-supplier"></a>
## Range iodv supplier

Both use the index path for standalone bulk scoring. Rust can estimate the point-range cost without a scorer, or carry an unknown cost for other index kinds. Java uses index weight cacheability, while Rust checks the wrapper children recursively.

Separate cache-eligibility checks can matter for updateable values. The lead-cost choice inside Boolean scoring is a different branch.

**Compared paths** · IndexOrDocValuesQuery.java:196–215 and exec/extended.rs:331–410, segment_cacheable.rs:81–95

**Commits** · `1ed26e29b`, `d584d7192`

- IndexOrDocValuesQuery.java L196 (`java/core/src/java/org/apache/lucene/search/IndexOrDocValuesQuery.java#L196`) · M20239, M20240, M20241

<a id="ranges-range-point-arguments"></a>
## Range point arguments

Both constructors require positive dimensions and equal nonempty packed corners divisible by dimension count. Java clones corners in getters. Rust moves vectors into public fields and packs typed inputs in sortable byte order.

Length checks are constant time. Packing or copying scales with total bytes. Rust struct literals can bypass constructor checks.

**Compared paths** · PointRangeQuery.java:72–116,459–477 and extended_query.rs:1265–1340

**Commits** · `f670b99cf`

- PointRangeQuery.java L72 (`java/core/src/java/org/apache/lucene/search/PointRangeQuery.java#L72`) · M21026, M21027, M21056, M21057, M21058, M21059, M21060

<a id="ranges-range-point-identification"></a>
## Range point identification

Both treat a point range as a field-filtered leaf over immutable points. Field, shape and packed bytes participate in identity. Java also tests the concrete class and formats each dimension separately, while Rust derives equality and hash on one packed struct and describes its class in explain.

Byte comparisons and dimension formatting grow with packed length. The human-readable names are separate from matching.

**Compared paths** · PointRangeQuery.java:118–123,452–455,479–541 and extended_query.rs:1265–1275, query_visitor.rs:545–547, segment_cacheable.rs:81–95, explain.rs:385–397

**Commits** · `f670b99cf`, `30e11744e`

- PointRangeQuery.java L118 (`java/core/src/java/org/apache/lucene/search/PointRangeQuery.java#L118`) · M21028, M21055, M21061, M21062, M21063, M21064, M21065

<a id="ranges-range-point-global"></a>
## Range point global

Java validates leaves and relates global extrema, using document coverage for match-all and existence metadata for field-exists. Rust's native one-dimensional long range can reduce global bounds to all or none when points are open. The extended packed range has separate per-leaf dispatch.

Global bounds cost a pass over leaves. Full coverage of indexed points does not imply every document carries a value.

**Compared paths** · PointRangeQuery.java:543–592 and multi_segment.rs:2359–2419, exec/ranges.rs:1787–1852

**Commits** · `6c3eb8f69`, `1ed26e29b`

- PointRangeQuery.java L543 (`java/core/src/java/org/apache/lucene/search/PointRangeQuery.java#L543`) · M21066, M21067, M21068

<a id="ranges-range-point-field"></a>
## Range point field

Rust requires points and segment size, then resolves the field number and metadata. Missing fields produce no scorer. Java validates the number of indexed dimensions and byte width. Rust uses the metadata num_dims field followed by width for ranges, and a combined check for sets.

Indexed and stored dimension counts are separate metadata. Validation is independent of the number of points.

**Compared paths** · PointRangeQuery.java:621–646, PointInSetQuery.java:163–186 and exec/ranges.rs:1697–1742, lucene-codecs/src/points.rs:254–255,287–295

**Commits** · `f670b99cf`, `d8347d3d8`

- PointRangeQuery.java L621 (`java/core/src/java/org/apache/lucene/search/PointRangeQuery.java#L621`) · M21070
- ranges.rs L1697 (`crates/lucene-search/src/exec/ranges.rs#L1697`) · M75309

<a id="ranges-range-point-weight"></a>
## Range point weight

A disjoint axis can rule out a leaf before the tree walk. Java returns an all-documents supplier for complete coverage and otherwise memoizes its estimate. Rust checks full coverage in the supplier-cost path, maps point estimates to document estimates and constructs a constant scorer from range_docs in the extended scoring path.

Bounding-box checks cost one comparison pair per dimension. Cost estimation and actual scorer construction are separate calls.

**Compared paths** · PointRangeQuery.java:125–133,251–304,331–342 and exec/ranges.rs:1747–1767,1787–1852

**Commits** · `f670b99cf`, `be472d984`, `1ed26e29b`, `ed0f96664`

- PointRangeQuery.java L125 (`java/core/src/java/org/apache/lucene/search/PointRangeQuery.java#L125`) · M21029, M21046, M21048
- ranges.rs L1747 (`crates/lucene-search/src/exec/ranges.rs#L1747`) · M75310, M75312, M75313

<a id="ranges-range-point-predicates"></a>
## Range point predicates

Point comparison uses unsigned sortable bytes and inclusive lower and upper bounds. A single outside dimension rejects a cell even after a previous dimension crossed. Complete containment requires every dimension inside.

Worst case traverses all indexed axes. Value comparison and cell classification use different inputs.

**Compared paths** · PointRangeQuery.java:134–147,594–619 and lucene-codecs/src/points.rs:2001–2052, exec/ranges.rs:1564–1575,1686–1692

**Commits** · `ed0f96664`

- PointRangeQuery.java L134 (`java/core/src/java/org/apache/lucene/search/PointRangeQuery.java#L134`) · M21030, M21069

<a id="ranges-range-dv-values"></a>
## Range dv values

Rust opens numeric or sorted numeric metadata. A sorted column lacking addresses represents at most one value per document. The single-value helper selects its first value, while reusable readers clear and refill the caller's buffer.

A singleton may be sparse. Multi-value scratch scales with the largest row visited.

**Compared paths** · SortedNumericDocValuesRangeQuery.java:137–164 and exec/ranges.rs:35–79

**Commits** · `f670b99cf`

- ranges.rs L35 (`crates/lucene-search/src/exec/ranges.rs#L35`) · M75198, M75199, M75200, M75201, M75202

<a id="ranges-range-dv-two-phase"></a>
## Range dv two phase

The generic Rust approximation advances by document ID, saturates at exhaustion, advertises maxDoc cost and calls a verifier for each candidate. The inner score and upper bound are zero before constant wrapping. Without a skipper Java passes the values iterator to the two-phase predicate.

Candidate counts depend on field density and whether another clause supplies advance targets. This describes the fallback without adaptive statistics.

**Compared paths** · DocValuesRangeIterator.java:49–85,551–572 and exec/ranges.rs:95–127,565–606

**Commits** · `f670b99cf`

- ranges.rs L95 (`crates/lucene-search/src/exec/ranges.rs#L95`) · M75203, M75204, M75205, M75206, M75207, M75208, M75209, M75210, M75211

<a id="ranges-range-dv-skip"></a>
## Range dv skip

Both reuse a positioned block, seek past non-overlap and distinguish full coverage with dense documents from coverage requiring presence checks. Only dense fully included parents extend a guaranteed run. Rust delegates partial checks, exposes match cost two and returns the document sentinel as its cost estimate.

A skip-index estimate influences planning separately from verification work. Java reports the skipper document count.

**Compared paths** · SkipBlockRangeIterator.java:55–137, DocValuesRangeIterator.java:277–315 and exec/ranges.rs:158–261

**Commits** · `3900ee231`, `183b4e54f`

- ranges.rs L158 (`crates/lucene-search/src/exec/ranges.rs#L158`) · M75212, M75213, M75214, M75215, M75216, M75217, M75218, M75219, M75220, M75221, M75222, M75223

<a id="ranges-range-dv-zones"></a>
## Range dv zones

Rust adds an adaptive 1024-document window path. Disjoint windows are skipped, complete windows extend a run, and a partial window is decoded once into reusable storage. Repeated probes index the decoded values. The cost estimate is the sentinel.

The adaptive route depends on dense window statistics. Ordered values help whole-window decisions, while mixed windows require decoding. Boundary arithmetic is signed document arithmetic.

**Compared paths** · DocValuesRangeIterator.java:277–321,427–456 and exec/ranges.rs:284–378

**Commits** · `05b0145df`

- ranges.rs L284 (`crates/lucene-search/src/exec/ranges.rs#L284`) · M75224, M75225, M75226, M75227, M75228, M75229, M75230, M75231, M75232, M75233, M75234

<a id="ranges-range-dv-dense-mask"></a>
## Range dv dense mask

Rust requires a dense singleton and declines reversed or universal ranges and a skipper without zones. It fills a segment bitmap by setting whole contained windows, ignoring disjoint ones and decoding the rest. Java's bulk iterator also handles classified ranges and partial blocks.

Output occupies one bit per document plus word padding. Without window statistics the accepted route decodes each value.

**Compared paths** · DocValuesRangeIterator.java:320–456 and exec/ranges.rs:390–445

**Commits** · `05b0145df`

- ranges.rs L390 (`crates/lucene-search/src/exec/ranges.rs#L390`) · M75235

<a id="ranges-range-constant"></a>
## Range constant

The reader helper turns missing segment context into a named error. Constant wrapping carries the boost and enables competitive skipping only in top-score mode.

Constant setup and one wrapper. The caller decides whether a missing field produces no scorer.

**Compared paths** · ConstantScoreScorer.java:98–133,144–153 and exec/ranges.rs:447–458

**Commits** · `f670b99cf`

- ranges.rs L447 (`crates/lucene-search/src/exec/ranges.rs#L447`) · M75236, M75237

<a id="ranges-range-index-sort"></a>
## Range index sort

Both check for blocks and require eligible primary integer or long singleton sort keys on the binary-search route. Two inclusive comparisons locate a half-open interval, accounting for reverse and missing substitution. Rust uses DocRange when missing sorts outside, otherwise gathers present IDs in the interval. Java can bound a values iterator or use points.

The searches take logarithmic probes. Gathering checks each ID and stores each present hit. This comparison excludes the separate Boolean sort-prefix optimization.

**Compared paths** · IndexSortSortedNumericDocValuesRangeQuery.java:517–617,675–713 and exec/ranges.rs:616–737

**Commits** · `f670b99cf`, `44f1daa17`, `ed0f96664`

- ranges.rs L616 (`crates/lucene-search/src/exec/ranges.rs#L616`) · M75239

<a id="ranges-range-doc-iterator"></a>
## Range doc iterator

The dense half-open range advances by clamping to its minimum and returns exhaustion at its maximum. Length supplies cost. Rust exposes constant-time membership and the exclusive run end, with zero score before wrapping.

Constant state and time to seek within a valid interval. No value reads are needed after its bounds are established.

**Compared paths** · DocIdSetIterator.java:47–105 and exec/ranges.rs:740–742,820–849

**Commits** · `ed0f96664`, `e8cd4b8fa`

- ranges.rs L740 (`crates/lucene-search/src/exec/ranges.rs#L740`) · M75240, M75249, M75250, M75251, M75252, M75253, M75254, M75255, M75256

<a id="ranges-range-bits-iterator"></a>
## Range bits iterator

Rust counts the selected interval in a borrowed bit set, elides empty results and seeks the next set bit between the clamped target and exclusive maximum. It supports direct membership and zero inner scores. Java's sparse interval instead seeks its delegate.

Initial work scales with interval words. Point membership is constant time and a gap can span several words.

**Compared paths** · IndexSortSortedNumericDocValuesRangeQuery.java:675–713 and exec/ranges.rs:746–808

**Commits** · `f3276236e`

- ranges.rs L746 (`crates/lucene-search/src/exec/ranges.rs#L746`) · M75241, M75242, M75243, M75244, M75245, M75246, M75247, M75248

<a id="ranges-range-hit-representation"></a>
## Range hit representation

Rust retains an existing mask and cardinality or converts collected IDs. Above maxDoc divided by 128 it uses get-and-set to count unique docs, otherwise it sorts and deduplicates. Range execution may build words directly from the estimate. Java can promote while growing the builder.

Temporary capacity depends on whether the caller supplied raw IDs or words and how many occurrences share a document.

**Compared paths** · PointRangeQuery.java:301–329, DocIdSetBuilder.java:187–188,220–244 and exec/ranges.rs:859–943

**Commits** · `ed0f96664`, `170fa36f9`, `f670b99cf`

- ranges.rs L859 (`crates/lucene-search/src/exec/ranges.rs#L859`) · M75257, M75258, M75259, M75260

<a id="ranges-range-probe"></a>
## Range probe

Rust counts BKD candidates against a second dense singleton numeric range after removing boost or constant wrappers. One point per indexed document permits unordered visits without deduplication. Scalar, batch, repeated and suffix visits fill 128 inline slots with spill. Chunks of 1024 check cancellation, live membership and polarity.

The candidate list is collected before chunking. Memory depends on matches. Multivalued points or unsuitable secondary columns decline the shortcut.

**Compared paths** · PointRangeQuery.java:149–193, IndexOrDocValuesQuery.java:183–194 and exec/ranges.rs:948–1057

**Commits** · `bb48f5495`

- ranges.rs L948 (`crates/lucene-search/src/exec/ranges.rs#L948`) · M75261, M75262, M75263, M75264, M75265, M75266, M75267

<a id="ranges-range-point-dense-selection"></a>
## Range point dense selection

Rust elects words when point estimate exceeds maxDoc divided by 128. Both allow inverse traversal past half the leaf only when every document has exactly one point. Java flips the complement at completion. Rust initializes the mask full and clears nonmatches.

The estimate selects a representation and is separate from exact result cardinality. A multivalued field uses forward matching.

**Compared paths** · PointRangeQuery.java:305–329 and exec/ranges.rs:1061–1080,1138–1195

**Commits** · `170fa36f9`, `ed0f96664`, `4defc30d8`

- PointRangeQuery.java L305 (`java/core/src/java/org/apache/lucene/search/PointRangeQuery.java#L305`) · M21047
- ranges.rs L1061 (`crates/lucene-search/src/exec/ranges.rs#L1061`) · M75268

<a id="ranges-range-point-blocks"></a>
## Range point blocks

Rust builds sixteen depth-four subtree masks only for a complete level. The fill visitor accepts unordered IDs and treats the node as inside. Reuse combines consecutive masks for a covered ancestor. Eligible cache callers require dense single values, 131072 through 1048576 docs, at least sixteen leaves and sufficient estimated work.

Storage is sixteen rounded segment bit sets. Construction visits every indexed ID, with reuse depending on cache admission and later queries.

**Compared paths** · PointRangeQuery.java:149–193 and exec/ranges.rs:1087–1133,1156–1172,1577–1601

**Commits** · `4defc30d8`, `cea55bc79`

- ranges.rs L1087 (`crates/lucene-search/src/exec/ranges.rs#L1087`) · M75269, M75270, M75271, M75272, M75273, M75274

<a id="ranges-range-point-scratch"></a>
## Range point scratch

The Rust forward visitor takes a pooled or zeroed mask, a matcher and optional block masks. Thread-local traversal storage is taken out during the callback and returned for one-dimensional points up to eight bytes with at most 1024 points per leaf.

Other shapes get fresh scratch. Per-thread reuse changes allocation frequency independently of the output mask size.

**Compared paths** · PointRangeQuery.java:301–329 and exec/ranges.rs:1199–1216,1229–1253

**Commits** · `170fa36f9`, `4defc30d8`

- ranges.rs L1199 (`crates/lucene-search/src/exec/ranges.rs#L1199`) · M75276, M75278

<a id="ranges-range-count-live"></a>
## Range count live

Java defers the deleted-leaf count. Rust adds a masked one-dimensional long path. It deduplicates multi-value matches in a bitmap up to 262144 docs and uses mask intersection for single-value estimates over one eighth up to 2^23 docs. Other single-value cases can count live bits for full coverage or visit candidates.

The two temporary-mask caps are 32 KiB and 1 MiB. An ineligible branch can decline the count, which differs from an exact zero.

**Compared paths** · PointRangeQuery.java:344–368 and lib.rs:2465–2478, exec/ranges.rs:1256–1295,1377–1412

**Commits** · `170fa36f9`

- ranges.rs L1260 (`crates/lucene-search/src/exec/ranges.rs#L1260`) · M75279

<a id="ranges-range-count-visible"></a>
## Range count visible

The single-value live visitor counts selected IDs against the live mask, uses cardinality over consecutive IDs, aligns bitsets against adjacent mask words and tests accepted suffixes or matching runs. Per-value visits require both the packed test and visibility.

Word work scales with encoded runs and mask overlap. One point per document prevents repeated counting in this visitor.

**Compared paths** · PointRangeQuery.java:344–368 and exec/ranges.rs:1296–1375

**Commits** · `170fa36f9`

- ranges.rs L1296 (`crates/lucene-search/src/exec/ranges.rs#L1296`) · M75280, M75281, M75282, M75283, M75284, M75285, M75286

<a id="ranges-range-count-tree"></a>
## Range count tree

With no deletions full containment yields document count. Partial one-dimensional singleton fields add inside-node sizes and inspect only crossing leaves. Java rejects unexpected doc-only callbacks in its leaf comparator. Rust supplies scalar, batch, suffix and repeated-value counting to the codec traversal.

The size shortcut requires unique documents per point. Partial multi-value or multidimensional boxes fall back. Outside or absent fields can return zero.

**Compared paths** · PointRangeQuery.java:344–450 and exec/ranges.rs:1422–1491, lib.rs:2479–2508

**Commits** · `ed0f96664`, `170fa36f9`

- PointRangeQuery.java L344 (`java/core/src/java/org/apache/lucene/search/PointRangeQuery.java#L344`) · M21049, M21050, M21051, M21052, M21053, M21054
- ranges.rs L1422 (`crates/lucene-search/src/exec/ranges.rs#L1422`) · M75287, M75288, M75289, M75290, M75291, M75292, M75293

<a id="ranges-range-point-word-ops"></a>
## Range point word ops

Rust sets or clears bounded words and masks final padding once after a forward traversal. The inverse path masks its full starting words. A multiple of 64 preserves the whole final word. The result counts set bits after all updates.

One popcount pass over output words. Clearing assumes the caller already established the inverse traversal preconditions.

**Compared paths** · PointRangeQuery.java:196–231,313–319 and exec/ranges.rs:1494–1560

**Commits** · `ed0f96664`, `24bb281ae`, `4defc30d8`

- ranges.rs L1494 (`crates/lucene-search/src/exec/ranges.rs#L1494`) · M75294, M75295, M75296, M75297, M75298

<a id="ranges-range-point-forward"></a>
## Range point forward

Java obtains an adder with grow and forwards individual IDs, iterators or integer slices. Rust can process unordered arrays, consecutive intervals, aligned bitsets, unaligned set bits and one-byte suffix groups. A run sharing a packed value needs one predicate evaluation.

Bulk paths require the corresponding codec visit. A rejected fast path uses individual values. Set operations deduplicate repeated IDs.

**Compared paths** · PointRangeQuery.java:149–193 and exec/ranges.rs:1603–1692

**Commits** · `ed0f96664`, `4defc30d8`, `170fa36f9`, `d58091e01`

- PointRangeQuery.java L149 (`java/core/src/java/org/apache/lucene/search/PointRangeQuery.java#L149`) · M21031, M21032, M21033, M21034, M21035, M21036, M21037, M21038
- ranges.rs L1603 (`crates/lucene-search/src/exec/ranges.rs#L1603`) · M75301, M75302, M75303, M75304, M75305, M75306, M75307, M75308

<a id="ranges-range-point-inverse"></a>
## Range point inverse

Both reverse inside and outside while leaving crossing cells unchanged. Java adds nonmatching IDs and counts additions before flipping. Rust clears nonmatching IDs and can clear cached subtree masks directly for tree IDs 1 through 31.

The inside-node cache shortcut depends on a complete cached level. Missing or deeper nodes use the ordinary traversal.

**Compared paths** · PointRangeQuery.java:196–249,305–319 and exec/ranges.rs:1564–1601,1678–1692

**Commits** · `ed0f96664`, `4defc30d8`

- PointRangeQuery.java L196 (`java/core/src/java/org/apache/lucene/search/PointRangeQuery.java#L196`) · M21039, M21040, M21041, M21042, M21043, M21044, M21045
- ranges.rs L1564 (`crates/lucene-search/src/exec/ranges.rs#L1564`) · M75299, M75300

<a id="ranges-range-set-route"></a>
## Range set route

Both use the first and last sorted packed points for leaf bounds and merge one-dimensional values in tree order. Multiple dimensions cause a traversal per distinct query point. Rust normalizes the input by sorting and deduplicating, then collects ID vectors before choosing the final set representation.

The bounds are taken from lexicographic endpoints. Query-point count and matched occurrences are separate contributors to temporary space.

**Compared paths** · PointInSetQuery.java:110–135,188–253 and exec/ranges.rs:1772–1784,1855–1890, extended_query.rs:1354–1389

**Commits** · `be472d984`, `faebd37bb`, `f670b99cf`

- ranges.rs L1772 (`crates/lucene-search/src/exec/ranges.rs#L1772`) · M75311, M75314

<a id="ranges-range-set-merge"></a>
## Range set merge

The merge cursor advances only past keys below the incoming value or cell minimum, so tied values can match repeatedly. A key above the maximum rejects the cell. Equality with both extrema accepts it. Rust can preconvert four- or eight-byte values into unsigned big-endian keys.

Monotone tree order permits one forward walk of query keys. Converted keys occupy one u64 per value. Other widths compare byte slices.

**Compared paths** · PointInSetQuery.java:287–381 and exec/ranges.rs:1912–2000

**Commits** · `faebd37bb`, `e6d623afb`

- ranges.rs L1912 (`crates/lucene-search/src/exec/ranges.rs#L1912`) · M75315, M75316, M75317, M75318, M75319

<a id="ranges-range-set-batches"></a>
## Range set batches

Bulk visits reserve or append IDs, evaluating repeated packed values once. For eligible suffix runs Rust builds a four-word mask of keys sharing the prefix, tests each byte and advances past smaller prefixes only.

The 256-value mask is fixed size. Output grows with occurrences. Malformed lengths and unsupported key widths decline the mask route.

**Compared paths** · PointInSetQuery.java:287–381 and exec/ranges.rs:2002–2070

**Commits** · `faebd37bb`, `e33fb6064`

- ranges.rs L2002 (`crates/lucene-search/src/exec/ranges.rs#L2002`) · M75320, M75321, M75322, M75323, M75324, M75325

<a id="ranges-range-verifier"></a>
## Range verifier

Java uses a fast-match iterator before consulting the values source. Rust calls exact_next or exact_advance on the approximation to confirm any inner two-phase candidates, then exposes the outer predicate with declared match cost 100 and zero inner score.

The wrapped scorer supplies cost. The verifier runs only for candidates that survived the wrapped query.

**Compared paths** · facet/range/LongRange.java:167–190,266–295 and exec/ranges.rs:2081–2107

**Commits** · `daf328d9e`

- ranges.rs L2081 (`crates/lucene-search/src/exec/ranges.rs#L2081`) · M75326, M75327, M75328, M75329, M75330, M75331, M75332, M75333, M75334

<a id="ranges-range-document-dispatch"></a>
## Range document dispatch

Rust builds a leaf view with live docs only for implementations requesting them, checks fallback eligibility and can verify a filter in place when exact and at least one eighth as costly as maxDoc. Other verifier paths iterate. General filters can materialize live bits before constant or scored collection.

DocumentClause spans several query families. The empty-filter contract is query specific. This comparison covers the adapter and excludes the underlying nearest-neighbor traversal.

**Compared paths** · facet/range/LongRange.java:167–190, AbstractKnnVectorQuery.java:76–111, LatLonPointDistanceQuery.java:138–160 and exec/ranges.rs:2114–2249

**Commits** · `daf328d9e`, `2394df213`, `b0b8da1d5`, `0f6838bae`

- ranges.rs L2114 (`crates/lucene-search/src/exec/ranges.rs#L2114`) · M75335

<a id="ranges-range-document-mask"></a>
## Range document mask

Set collection checks document bounds, sets each ID once and increments cardinality only on a new hit. Empty bitsets return to the pool. Nonempty results wrap the shared mask in a constant scorer.

One bit per document plus padding, irrespective of hit count. This storage sits outside the query-specific traversal.

**Compared paths** · LatLonPointDistanceQuery.java:138–160,222–266 and exec/ranges.rs:2251–2265,2354–2364

**Commits** · `b0b8da1d5`, `daf328d9e`

- ranges.rs L2251 (`crates/lucene-search/src/exec/ranges.rs#L2251`) · M75336, M75346

<a id="ranges-range-document-scores"></a>
## Range document scores

Rust accepts strictly increasing IDs into parallel score and ID arrays. It seeks by partitioning the remaining IDs and then skips scores strictly below the threshold in top-score mode. It exposes a shared maximum. Java's distance scorer can narrow its candidates using competitive distance.

The arrays scale with collected hits. A threshold acts after collection here. Source ordering is part of the adapter contract.

**Compared paths** · LongDistanceFeatureQuery.java:216–246,297–309,348–368 and exec/ranges.rs:2275–2281,2303–2344

**Commits** · `95a02e19d`

- ranges.rs L2275 (`crates/lucene-search/src/exec/ranges.rs#L2275`) · M75337, M75338, M75339, M75340, M75341, M75342, M75343, M75344, M75345

<a id="ranges-range-dv-rewrite"></a>
## Range dv rewrite

Rust seeks a dictionary lower bound, walks terms while eligible and gathers distinct accepted ordinals. Both reduce a contiguous set to endpoints. Java uses a LongHashSet otherwise. Rust represents offsets within the ordinal span as bits, then probes singleton or multi-value rows with reusable scratch.

The initial ordinal vector scales with accepted terms. The span and number of candidates examined by the approximation depend on term distribution and value density.

**Compared paths** · DocValuesRewriteMethod.java:149–183, DocValuesRangeIterator.java:151–205 and exec/ranges.rs:2370–2486

**Commits** · `f670b99cf`, `f272cb854`, `183b4e54f`

- ranges.rs L2370 (`crates/lucene-search/src/exec/ranges.rs#L2370`) · M75347

<a id="ranges-range-dv-bounds"></a>
## Range dv bounds

Rust narrows scanning to a literal prefix for prefix, wildcard and compiled regexp sources. Intervals apply the upper bound with its inclusion flag. Sorted sets supply first and last term bounds. General automata start at the beginning.

A prefixless source can enumerate the whole dictionary. A lower seek is only a candidate bound and acceptance remains separate.

**Compared paths** · DocValuesRewriteMethod.java:94–104,159–174 and exec/ranges.rs:2495–2530

**Commits** · `f272cb854`, `61e3308b4`, `5c90b6bee`

- ranges.rs L2495 (`crates/lucene-search/src/exec/ranges.rs#L2495`) · M75348

<a id="ranges-range-dv-accept"></a>
## Range dv accept

The acceptance closure tests prefix, wildcard, regexp, interval or set membership, and dispatches automata by none, all, singleton or byte runner. Java reuses the query terms enumeration. Rust builds the regexp predicate from pattern bytes separately from the range prefix.

This is per-enumerated-term work. Syntax configuration and the distinction between binary and code-point automata matter when comparing predicates.

**Compared paths** · DocValuesRewriteMethod.java:94–104, RegexpQuery.java:168–182 and exec/ranges.rs:2533–2567, query.rs:313–342

**Commits** · `f670b99cf`, `5c90b6bee`, `61e3308b4`

- ranges.rs L2533 (`crates/lucene-search/src/exec/ranges.rs#L2533`) · M75349

<a id="ranges-range-set-fixtures"></a>
## Range set fixtures

The source fixtures compare suffix masks with scalar merging, assert cursor movement on outside and crossing cells, and compare integer keys to byte ordering for widths four and eight including the high bit.

Static reading only. Fixtures use small hand-picked sorted runs and unsupported-width fallbacks.

**Compared paths** · PointInSetQuery.java:287–381 and exec/ranges.rs:2577–2700

**Commits** · `faebd37bb`, `e6d623afb`, `e33fb6064`

- ranges.rs L2577 (`crates/lucene-search/src/exec/ranges.rs#L2577`) · M75350, M75351, M75352

<a id="ranges-range-zone-fixtures"></a>
## Range zone fixtures

The adaptive and skip tests expect a run to stop at 4096 before partial verification and to include a final complete tail. A second fixture expects ends 128 and 16 for adjacent upper bounds and rejects several dense-mask shortcuts.

Read only. The fixtures cover selected boundaries with small dense data and a single sparse gap.

**Compared paths** · SkipBlockRangeIterator.java:90–137 and exec/ranges.rs:2714–2750,2958–2999

**Commits** · `a16e2084a`

- ranges.rs L2714 (`crates/lucene-search/src/exec/ranges.rs#L2714`) · M75353, M75359

<a id="ranges-range-live-fixtures"></a>
## Range live fixtures

The fixtures compare masked multi-value counting with complete and partial unmasked cases, missing fields and dimension errors. A 131-bit result exercises forward and inverse runs, ranges, unaligned maps, invalid IDs and unused tail bits.

Read only. These examples concern deduplication and word boundaries, with a tiny live mask.

**Compared paths** · PointRangeQuery.java:344–368 and exec/ranges.rs:2753–2845

**Commits** · `a16e2084a`, `d58091e01`

- ranges.rs L2753 (`crates/lucene-search/src/exec/ranges.rs#L2753`) · M75354, M75355

<a id="ranges-range-cache-fixture"></a>
## Range cache fixture

The fixture constructs an unbalanced tree with 131101 documents, compares cached and direct materialization for several ranges and inspects the expected sixteen masks via the cache key.

Read only. Repeated ranges check admission for this tree shape and size.

**Compared paths** · PointRangeQuery.java:301–329 and exec/ranges.rs:2848–2893

**Commits** · `4defc30d8`

- ranges.rs L2848 (`crates/lucene-search/src/exec/ranges.rs#L2848`) · M75356

<a id="ranges-range-score-fixture"></a>
## Range score fixture

The fixture exercises both pruning modes, two rising score thresholds, an equal competitor, seek past the end, total candidate count and the global maximum.

Read only. It checks the prepared ID and score arrays independently of source scoring.

**Compared paths** · LongDistanceFeatureQuery.java:348–368 and exec/ranges.rs:2896–2918

**Commits** · `a16e2084a`

- ranges.rs L2896 (`crates/lucene-search/src/exec/ranges.rs#L2896`) · M75357

<a id="ranges-range-iterator-fixture"></a>
## Range iterator fixture

A range spanning a word boundary compares dense, masked and verified iteration on IDs 62 through 65, including zero inner score and repeated membership checks. The empty-mask case has no scorer.

Read only. This checks one short interval.

**Compared paths** · DocIdSetIterator.java:47–105 and exec/ranges.rs:2921–2955

**Commits** · `a16e2084a`

- ranges.rs L2921 (`crates/lucene-search/src/exec/ranges.rs#L2921`) · M75358

