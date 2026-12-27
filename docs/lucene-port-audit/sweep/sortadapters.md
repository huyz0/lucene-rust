# Field sort adapters and newest documents

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="sortadapters-sortadapt-eligibility"></a>
## Sortadapt eligibility

Rust attempts a preliminary bound search for one direct Long or Int key selecting an actual value. It excludes nested and rewritten keys, tracked or minimum scores, partial ranges, forced scorer mode, global state, zero size and aligned index sorting.

Assumes indexed data represents the column. Checks segment sort flags.

**Compared paths** · NumericComparator.java:104–143,241–259, TopFieldCollector.java:55–89 and top_field/newest_n.rs:69–91

**Commits** · `e6ac5af36`

- newest_n.rs L69 (`crates/lucene-search/src/top_field/newest_n.rs#L69`) · M82053

<a id="sortadapters-sortadapt-encoding"></a>
## Sortadapt encoding

Reverses the sign-bit flip in big-endian four or eight byte points. Larger ranks always win, using i128 negation for ascending keys to preserve the minimum long.

Constant-time conversion. Unsupported widths return no value.

**Compared paths** · NumericUtils.java:188–215, LongComparator.java:61–66 and top_field/newest_n.rs:95–101,133–141

**Commits** · `e6ac5af36`

- newest_n.rs L95 (`crates/lucene-search/src/top_field/newest_n.rs#L95`) · M82054, M82055

<a id="sortadapters-sortadapt-source"></a>
## Sortadapt source

For each paired segment and reader Rust omits sources with zero estimated matches or disjoint required ranges. It prefers matching one-dimensional points, then the DV skip index, tracking whether point ranges cover all participating segments with doc values.

One source per segment plus range and term checks. Coverage controls the later restriction type.

**Compared paths** · NumericComparator.java:117–143, PointRangeQuery.java:252–279 and top_field/newest_n.rs:147–192

**Commits** · `e6ac5af36`

- newest_n.rs L147 (`crates/lucene-search/src/top_field/newest_n.rs#L147`) · M82056

<a id="sortadapters-sortadapt-roots"></a>
## Sortadapt roots

Point roots and nonempty skip-index roots yield best and worst ranks and a saturating total of point occurrences or skip-index documents.

Linear root pass. This estimates values before filtering and deletions. Java initializes separate leaf comparator state.

**Compared paths** · NumericComparator.java:345–399,508–533 and top_field/newest_n.rs:195–230

**Commits** · `e6ac5af36`

- newest_n.rs L195 (`crates/lucene-search/src/top_field/newest_n.rs#L195`) · M82057

<a id="sortadapters-sortadapt-frontier"></a>
## Sortadapt frontier

Creates a resumable max heap of cell ranks and indices. Disjoint cells are ignored and children decode fixed-width extrema. Each accepted cell gets a new vector slot.

Up to logarithmic insertion time. Cell storage includes previous slots whose contents have been taken.

**Compared paths** · NumericComparator.java:399–461, NumericUtils.java:188–215 and top_field/newest_n.rs:250–289

**Commits** · `e6ac5af36`

- newest_n.rs L250 (`crates/lucene-search/src/top_field/newest_n.rs#L250`) · M82058, M82059, M82060

<a id="sortadapters-sortadapt-descent"></a>
## Sortadapt descent

The best bound drives descent. BKD nodes expand into two children or contribute leaf size. A skip root offers each positive level-zero interval as a block. Taken leaves and blocks accumulate count and minimum rank until k or exhaustion.

The frontier resumes across larger k. Costs depend on cells visited and blocks offered. Java uses intersect or a forward skipper after threshold.

**Compared paths** · NumericComparator.java:399–461,508–533, SkipBlockRangeIterator.java:67–89 and top_field/newest_n.rs:294–351

**Commits** · `e6ac5af36`

- newest_n.rs L294 (`crates/lucene-search/src/top_field/newest_n.rs#L294`) · M82061

<a id="sortadapters-sortadapt-restriction"></a>
## Sortadapt restriction

The range includes the current boundary and excludes the previous one by a saturating step. A fully covered Long key uses points, otherwise a numeric DV range. A proven single-valued field allows intersecting an overlapping required point range directly.

Other shapes retain both filters, allowing distinct values of one document to meet separate predicates.

**Compared paths** · PointRangeQuery.java:252–296, SortedNumericDocValuesRangeQuery.java:90–160 and top_field/newest_n.rs:359–401

**Commits** · `e6ac5af36`, `6d59695a0`

- newest_n.rs L359 (`crates/lucene-search/src/top_field/newest_n.rs#L359`) · M82062

<a id="sortadapters-sortadapt-slices"></a>
## Sortadapt slices

Bounds use the page cursor, required ranges and missing rank. Above 16 leaves fewer than 1024 estimated matches per leaf disables slicing. Budget is the greater of estimated matches and one eighth of values. Search each leaf per slice, retaining leading selected values meeting the bound. Grow k at least twofold or eightfold after an empty slice.

A first unusable bound declines the path. Later exhaustion searches the remainder. Selectivity and multiplicity affect passes.

**Compared paths** · TopFieldCollector.java:55–118,268–294, NumericComparator.java:241–259 and top_field/newest_n.rs:414–529

**Commits** · `e6ac5af36`, `3fc8e43d9`, `6d59695a0`, `684375a42`

- newest_n.rs L414 (`crates/lucene-search/src/top_field/newest_n.rs#L414`) · M82063

<a id="sortadapters-sortadapt-tail"></a>
## Sortadapt tail

The residual no-score scan checks live and two-phase matches and reads numeric keys. It compares rank and inverse global ID with cursor and bar, partitions at n whenever the buffer reaches max of 256 and 4n, then sorts survivors. Unsupported cursor or column shapes use ordinary search.

Expected linear partition work over candidates and final n log n ordering. Java maintains a competitive queue during traversal.

**Compared paths** · FieldValueHitQueue.java:75–88, TopFieldCollector.java:268–294 and top_field/newest_n.rs:542–627

**Commits** · `3fc8e43d9`

- newest_n.rs L542 (`crates/lucene-search/src/top_field/newest_n.rs#L542`) · M82064, M82065

<a id="sortadapters-sortadapt-anchor"></a>
## Sortadapt anchor

The next slice uses whichever falls later in the sort order, the user cursor or a synthetic previous bound with maximum document ID. Reverse document rank resolves equal values.

Constant rank comparisons. The synthetic cursor excludes all prior-bound ties.

**Compared paths** · TopFieldCollector.java:241–294, FieldValueHitQueue.java:75–88 and top_field/newest_n.rs:641–663

**Commits** · `e6ac5af36`, `f4a116665`

- newest_n.rs L641 (`crates/lucene-search/src/top_field/newest_n.rs#L641`) · M82067

<a id="sortadapters-sortadapt-total"></a>
## Sortadapt total

Final hits receive a separate original-query count and NaN max score. Try whole-leaf counts first. Compound queries without exclusions may use exact counting when all remaining documents fit. Otherwise exact iteration stops once the count exceeds max of n and threshold.

Cache keys exclude the added range. Whole-leaf contributions may overshoot by more than one. Java counts during collection.

**Compared paths** · TopFieldCollector.java:76–89,268–294,331–350 and top_field/newest_n.rs:630–636,668–751

**Commits** · `e6ac5af36`, `f47fefa1e`, `6d59695a0`

- newest_n.rs L630 (`crates/lucene-search/src/top_field/newest_n.rs#L630`) · M82066, M82068

<a id="sortadapters-sortadapt-required"></a>
## Sortadapt required

Collect borrowed point ranges through required clauses, nested booleans, constant score, boosts, index-side dual queries and a sole optional clause without other positives and minimum at most one.

Work tracks the required subtree. Both sides of the dual query must match the same documents.

**Compared paths** · PointRangeQuery.java:252–279, IndexOrDocValuesQuery.java:70–125 and top_field/newest_n.rs:756–787

**Commits** · `e6ac5af36`, `638e842c1`

- newest_n.rs L756 (`crates/lucene-search/src/top_field/newest_n.rs#L756`) · M82069, M82070, M82071

<a id="sortadapters-sortadapt-disjoint"></a>
## Sortadapt disjoint

With points open, a missing field or disjoint one-dimensional eight-byte root rules out a matching range. Without points or with incompatible shape the helper declines to rule out the segment.

One extrema comparison per supported required range. This is a bound-source decision.

**Compared paths** · PointRangeQuery.java:252–279 and top_field/newest_n.rs:792–812

**Commits** · `e6ac5af36`

- newest_n.rs L792 (`crates/lucene-search/src/top_field/newest_n.rs#L792`) · M82072

<a id="sortadapters-sortadapt-shard"></a>
## Sortadapt shard

The custom source copies a shard prefix and leaf base. Value extraction widens the wrapping sum of local ID and document base, combines it with the prefix and compares signed longs.

Constant work. The prefix encoding extends Lucene's global document ordering for OpenSearch.

**Compared paths** · FieldComparatorSource.java:32–33, FieldComparator.java:85–116, DocComparator.java:91–118 and top_field/opensearch.rs:32–61

**Commits** · `28119ed99`

- opensearch.rs L32 (`crates/lucene-search/src/top_field/opensearch.rs#L32`) · M82087, M82088, M82089, M82090

<a id="sortadapters-sortadapt-half-scaled"></a>
## Sortadapt half scaled

Two custom factories retain field and pick configuration. Formatting decodes a sortable float or double before invoking the respective Java-style number formatter.

Scaling and half-float source semantics are OpenSearch extensions. No competitive iterator in these custom sources.

**Compared paths** · FieldComparatorSource.java:32–33, NumericUtils.java:47–82, HalfFloatPoint.java:101–113 and top_field/opensearch.rs:78–87,133–142

**Commits** · `28119ed99`, `ad8a0d572`

- opensearch.rs L78 (`crates/lucene-search/src/top_field/opensearch.rs#L78`) · M82091, M82092, M82095, M82096

<a id="sortadapters-sortadapt-unsigned-factory"></a>
## Sortadapt unsigned factory

The unsigned source creates a field-bound comparator with selector and missing key. Rendering reinterprets signed storage as a u64 before decimal formatting.

Lucene supplies the custom comparator interface. Unsigned interpretation belongs to this adapter.

**Compared paths** · FieldComparatorSource.java:32–33, FieldComparator.java:95–116 and top_field/opensearch.rs:103–112

**Commits** · `28119ed99`

- opensearch.rs L103 (`crates/lucene-search/src/top_field/opensearch.rs#L103`) · M82093, M82094

<a id="sortadapters-sortadapt-pick"></a>
## Sortadapt pick

Single or absent values encode directly. Multiple half values decode sortable shorts, scaled longs multiply by the inverse, and each resulting comparable key goes into reusable scratch before selection. Unsigned picks use stored longs directly.

Linear conversion work in values. Lucene supplies MIN and MAX and singleton unwrapping. Additional modes are adapter semantics.

**Compared paths** · SortedNumericSelector.java:35–100, NumericUtils.java:47–82, HalfFloatPoint.java:107–113 and top_field/opensearch.rs:154–209

**Commits** · `28119ed99`, `ad8a0d572`, `e443e4f93`

- opensearch.rs L154 (`crates/lucene-search/src/top_field/opensearch.rs#L154`) · M82097, M82098, M82099

<a id="sortadapters-sortadapt-unsigned-picks"></a>
## Sortadapt unsigned picks

Over signed-sorted longs, unsigned extrema inspect the sign transition. Minimum scans past an initial zero for multiple inputs. Median rotates the index at the first nonnegative value. Sum wraps and average uses unsigned quotient correction plus rounded remainder.

Nonempty input. Worst-case linear work with constant extra storage. Unsigned modes have no direct Lucene selector counterpart.

**Compared paths** · SortedNumericSelector.java:35–75 and top_field/opensearch.rs:215–275

**Commits** · `28119ed99`, `e443e4f93`

- opensearch.rs L215 (`crates/lucene-search/src/top_field/opensearch.rs#L215`) · M82100, M82101

<a id="sortadapters-sortadapt-custom-compare"></a>
## Sortadapt custom compare

Creates a leaf reader and reusable buffers. Long keys compare in signed or unsigned order according to the selected source. A pair outside the expected Long variant returns equal.

Constant comparison, requiring consistent sort value types.

**Compared paths** · FieldComparator.java:85–116 and top_field/opensearch.rs:277–305

**Commits** · `28119ed99`

- opensearch.rs L277 (`crates/lucene-search/src/top_field/opensearch.rs#L277`) · M82102, M82103, M82104

<a id="sortadapters-sortadapt-custom-column"></a>
## Sortadapt custom column

Looks up field and metadata, accepting sorted numeric or numeric columns, representing missing columns explicitly and rejecting binary and sorted string types. Singleton readers bypass both buffers. Multi-value reading clears and reuses vectors.

Metadata lookup scans field infos. Scratch follows maximum observed multiplicity in that leaf.

**Compared paths** · NumericComparator.java:104–146, SortedNumericSelector.java:47–75 and top_field/opensearch.rs:316–370

**Commits** · `28119ed99`, `e443e4f93`

- opensearch.rs L316 (`crates/lucene-search/src/top_field/opensearch.rs#L316`) · M82105, M82106, M82107

<a id="sortadapters-sortadapt-id-decode"></a>
## Sortadapt id decode

The OpenSearch ID adapter strips a UTF-8 marker, expands decimal nibble pairs with odd-length padding or emits unpadded URL-safe base64 from three-byte chunks, stripping the escape marker where present.

Linear construction for valid encoded IDs. Lucene compares byte sequences without this ID transform.

**Compared paths** · BytesRef.java:159–170, FieldComparator.java:300–315 and top_field/opensearch.rs:378–413

**Commits** · `2776af8a5`, `fe1398d96`

- opensearch.rs L378 (`crates/lucene-search/src/top_field/opensearch.rs#L378`) · M82108, M82109

<a id="sortadapters-sortadapt-skip-warmup"></a>
## Sortadapt skip warmup

Like Java, warmup counts only crossings past the previous level-zero end. One effective skip activates permanently and 16 ineffective crossings disable skipping. Disabled advance passes targets through until maxDoc.

Constant bookkeeping per advance plus skipper work. Java replaces the enclosing iterator when disabling.

**Compared paths** · TermOrdValComparator.java:664–750 and top_field/skip_iter.rs:43–66

**Commits** · `766cd4aa9`

- skip_iter.rs L43 (`crates/lucene-search/src/top_field/skip_iter.rs#L43`) · M82110

<a id="sortadapters-sortadapt-skip-advance"></a>
## Sortadapt skip advance

An already checked level-zero block accepts an in-block target immediately. Outside the block advance the skipper, then seek the requested value range and return the later of target and next covered document.

Only a competitive superset is required. Java also classifies blocks for its other consumers.

**Compared paths** · SkipBlockRangeIterator.java:67–102 and top_field/skip_iter.rs:71–83

**Commits** · `766cd4aa9`

- skip_iter.rs L71 (`crates/lucene-search/src/top_field/skip_iter.rs#L71`) · M82111

<a id="sortadapters-sortadapt-os-fixture"></a>
## Sortadapt os fixture

Fixture helpers open a local index and its points, build a body term or match-all, search with exhaustive total threshold and optional anchor, then project global IDs.

The fixture runner compares hits, without norm maps or timing.

**Compared paths** · TopFieldCollector.java:241–294,331–350 and top_field/opensearch/tests.rs:10–56

**Commits** · `cf85e49ba`

- tests.rs L10 (`crates/lucene-search/src/top_field/opensearch/tests.rs#L10`) · M82073, M82074, M82075, M82076

<a id="sortadapters-sortadapt-os-scaled-tests"></a>
## Sortadapt os scaled tests

Examples check multiplication by inverse before selection, both median parities, missing infinity and formatting. Direct comparator assertions cover negative versus positive zero and infinity versus a finite key.

Static fixture review. Signed zero is supplied as a pre-encoded key.

**Compared paths** · NumericUtils.java:47–82, FieldComparator.java:105–116 and top_field/opensearch/tests.rs:59–93,423–439

**Commits** · `cf85e49ba`, `8d85cb797`

- tests.rs L59 (`crates/lucene-search/src/top_field/opensearch/tests.rs#L59`) · M82077, M82086

<a id="sortadapters-sortadapt-os-single-test"></a>
## Sortadapt os single test

Compares singleton selection against the general path for three adapter kinds, five selector modes and absent, zero, positive and negative inputs.

Both sides use Rust logic. Tests path consistency.

**Compared paths** · SortedNumericSelector.java:47–75 and top_field/opensearch/tests.rs:96–133

**Commits** · `cf85e49ba`

- tests.rs L96 (`crates/lucene-search/src/top_field/opensearch/tests.rs#L96`) · M82078

<a id="sortadapters-sortadapt-os-unsigned-test"></a>
## Sortadapt os unsigned test

Explicit cases cover unsigned extrema across the sign transition, leading zero, wrapping sum, rotated median and rounded averages. A widened u128 formula checks unsigned division.

Custom expected semantics are pinned by this fixture. No external OpenSearch implementation is claimed.

**Compared paths** · SortedNumericSelector.java:35–75 and top_field/opensearch/tests.rs:136–186

**Commits** · `cf85e49ba`

- tests.rs L136 (`crates/lucene-search/src/top_field/opensearch/tests.rs#L136`) · M82079

<a id="sortadapters-sortadapt-os-shard-test"></a>
## Sortadapt os shard test

Compares shard-prefixed order to global doc order for a body query and checks the encoded prefix, descending reversal, next page and a cursor in another shard.

The other shard is represented by an artificial cursor.

**Compared paths** · DocComparator.java:91–118, TopFieldCollector.java:268–294 and top_field/opensearch/tests.rs:189–223

**Commits** · `cf85e49ba`, `f4a116665`

- tests.rs L189 (`crates/lucene-search/src/top_field/opensearch/tests.rs#L189`) · M82080

<a id="sortadapters-sortadapt-os-unsigned-search"></a>
## Sortadapt os unsigned search

Compares small unsigned keys with signed sorting across four modes and both missing encodings. Checks page continuation, IDs, non-Min value equality and unsigned maximum formatting.

Small values permit a signed reference. Leading-zero minimum differences are expressly excluded from value assertions.

**Compared paths** · TopFieldCollector.java:268–294, LongComparator.java:80–111 and top_field/opensearch/tests.rs:226–277

**Commits** · `cf85e49ba`

- tests.rs L226 (`crates/lucene-search/src/top_field/opensearch/tests.rs#L226`) · M82081

<a id="sortadapters-sortadapt-os-half-search"></a>
## Sortadapt os half search

Compares selected half-float order with signed shorts, converts returned keys and checks missing infinity. Direct cases cover formatting, empty input and mean of two decoded values.

Limited fixture domain, intended to preserve sortable-short order.

**Compared paths** · HalfFloatPoint.java:101–113, NumericUtils.java:69–82 and top_field/opensearch/tests.rs:280–332

**Commits** · `cf85e49ba`

- tests.rs L280 (`crates/lucene-search/src/top_field/opensearch/tests.rs#L280`) · M82082

<a id="sortadapters-sortadapt-os-column-test"></a>
## Sortadapt os column test

A keyword field under the unsigned reader must yield an error naming the field. An absent half-float field supplies the configured missing key on returned hits.

Distinguishes absent from incompatible metadata.

**Compared paths** · NumericComparator.java:104–146 and top_field/opensearch/tests.rs:335–388

**Commits** · `cf85e49ba`

- tests.rs L335 (`crates/lucene-search/src/top_field/opensearch/tests.rs#L335`) · M82083

<a id="sortadapters-sortadapt-os-id-tests"></a>
## Sortadapt os id tests

Checks opposite end ordering for uninverted body terms and concrete decoded IDs for raw, packed decimal, escaped and unescaped base64 and empty input.

Endpoint assertions are separate from the decoder examples.

**Compared paths** · BytesRef.java:159–170, FieldComparator.java:300–315 and top_field/opensearch/tests.rs:391–420

**Commits** · `cf85e49ba`

- tests.rs L391 (`crates/lucene-search/src/top_field/opensearch/tests.rs#L391`) · M82084, M82085

<a id="sortadapters-sortadapt-child-test"></a>
## Sortadapt child test

Compares singleton and vector half conversion and checks identity, scaled doubles and signed half values before child selection.

Conversion is tested independently of parent grouping.

**Compared paths** · HalfFloatPoint.java:101–113, NumericUtils.java:47–82 and top_field/tests.rs:7–36

**Commits** · `cf85e49ba`

- tests.rs L7 (`crates/lucene-search/src/top_field/tests.rs#L7`) · M82112

<a id="sortadapters-sortadapt-byte-test"></a>
## Sortadapt byte test

Generates short strings over five representative bytes and longer prefix cases around eight bytes. Every pair is compared with the unsigned lexicographic order of Rust slices.

Quadratic fixture comparisons over a finite alphabet.

**Compared paths** · BytesRef.java:159–170 and top_field/tests.rs:39–61

**Commits** · `cf85e49ba`

- tests.rs L39 (`crates/lucene-search/src/top_field/tests.rs#L39`) · M82113

<a id="sortadapters-sortadapt-queue-test"></a>
## Sortadapt queue test

Reads the actual comparator direction and exercises queue add, replacement and pop over 500 deterministic documents at five capacities with extreme integer keys. A full sort resolves ties by smaller ID.

Score construction always uses the default score direction. Long and Int explicitly vary direction.

**Compared paths** · FieldValueHitQueue.java:75–115 and top_field/tests.rs:66–141

**Commits** · `cf85e49ba`

- tests.rs L66 (`crates/lucene-search/src/top_field/tests.rs#L66`) · M82114, M82115

<a id="sortadapters-sortadapt-render-test"></a>
## Sortadapt render test

Checks built-in key labels, reverse suffixes, decoded comparable values, byte hex and missing text. A forwarding comparator source exercises default formatting alongside values-source keys and an unknown registry ID.

The fixture expects a field-only default custom label. Java also renders the comparator source for CUSTOM.

**Compared paths** · SortField.java:418–477, FieldComparatorSource.java:32–33, BytesRef.java:145–156 and top_field/tests.rs:144–222

**Commits** · `cf85e49ba`

- tests.rs L144 (`crates/lucene-search/src/top_field/tests.rs#L144`) · M82116, M82117

<a id="sortadapters-sortadapt-mode-test"></a>
## Sortadapt mode test

Checks integer extrema, wrapping sums, rounded average and median, empty input, decoded double arithmetic and double accumulation before float narrowing. Rounding cases include ties, NaN and saturation.

The aggregate modes extend the Java core selector set.

**Compared paths** · SortedNumericSelector.java:35–100, NumericUtils.java:47–82 and top_field/tests.rs:225–268

**Commits** · `cf85e49ba`

- tests.rs L225 (`crates/lucene-search/src/top_field/tests.rs#L225`) · M82118

<a id="sortadapters-sortadapt-search-fixture"></a>
## Sortadapt search fixture

Helpers open named index fixtures with points, construct match-all and run the same sorted entry with exhaustive or supplied thresholds and an optional cursor.

No norm maps supplied. Shared harness for comparisons between Rust execution paths.

**Compared paths** · TopFieldCollector.java:241–294,331–350 and top_field/tests.rs:272–318

**Commits** · `cf85e49ba`

- tests.rs L272 (`crates/lucene-search/src/top_field/tests.rs#L272`) · M82119, M82120, M82121, M82122

<a id="sortadapters-sortadapt-skip-test"></a>
## Sortadapt skip test

Disables numeric slicing and compares skip-index activation with a scan across numeric and keyword sorts, including missing-last and score tiebreaks. Assertions require identical top ten and less than half the reported count at threshold 100.

Reported lower-bound totals proxy visited matches for these fixtures, not wall time.

**Compared paths** · NumericComparator.java:508–533, TermOrdValComparator.java:664–750 and top_field/tests.rs:326–375

**Commits** · `cf85e49ba`

- tests.rs L326 (`crates/lucene-search/src/top_field/tests.rs#L326`) · M82123, M82124

<a id="sortadapters-sortadapt-doc-test"></a>
## Sortadapt doc test

Exercises prethreshold all-doc traversal, full-queue exhaustion and global cursor translation into a local start and cost. An earlier segment is skipped entirely.

No actual collector involved. The cursor document is included by the competitive iterator.

**Compared paths** · DocComparator.java:133–163 and top_field/tests.rs:381–398

**Commits** · `cf85e49ba`

- tests.rs L381 (`crates/lucene-search/src/top_field/tests.rs#L381`) · M82125

<a id="sortadapters-sortadapt-nested-test"></a>
## Sortadapt nested test

A reference scan materializes each column and groups eligible children strictly between synthetic parent boundaries. It checks four selectors across five fields, two child caps, missing fallback and repeated reads. A second check runs through the sorted collector.

Reference storage grows with fixture values. Java block join supplies min and max. Sums, averages and the child cap are extension cases.

**Compared paths** · ToParentBlockJoinSortField.java:245–302 and top_field/tests.rs:402–612

**Commits** · `cf85e49ba`

- tests.rs L402 (`crates/lucene-search/src/top_field/tests.rs#L402`) · M82126, M82127

<a id="sortadapters-sortadapt-keyword-test"></a>
## Sortadapt keyword test

Crosses keyword shape, missing position, direction and optional doc tiebreak. Top one and seven and their next pages compare exhaustive with threshold-zero hits. Absent fields also check missing terms, document order and continuation from a supplied term.

Both comparison paths share Rust sorting. The fixture checks hit consistency separately from lower-bound totals.

**Compared paths** · TermOrdValComparator.java:664–750, TopFieldCollector.java:268–294 and top_field/tests.rs:614–680

**Commits** · `cf85e49ba`, `f4a116665`

- tests.rs L614 (`crates/lucene-search/src/top_field/tests.rs#L614`) · M82128, M82129

