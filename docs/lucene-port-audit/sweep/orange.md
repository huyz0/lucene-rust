# Document point and range queries, fixtures and drill scoring mode

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="orange-doc_live"></a>
## Doc live

Collect only if unmasked or live bit set.

Assumes valid IDs.

**Compared paths** · document/mod.rs:459–468 and Weight.java DefaultBulkScorer

**Commits** · `5d9edc366`

- mod.rs L459 (`crates/lucene-search/src/document/mod.rs#L459`) · M73966

<a id="orange-doc_point_checks"></a>
## Doc point checks

Map errors, skip absent points, check index dimensions and width. Build local input and invoke bulk scorer with mode, live mask and maxDoc.

EX35 and EX207.

**Compared paths** · document/point_queries.rs:31–96 and PointRangeQuery.java scorerSupplier, PointInSetQuery.java scorerSupplier

**Commits** · `5d9edc366`, `f30361fa8`, `1bffda0b7`

- point_queries.rs L31 (`crates/lucene-search/src/document/point_queries.rs#L31`) · M73967, M73968, M73969

<a id="orange-doc_point_paths"></a>
## Doc point paths

Term-free range and set check metadata before delegating. Range implements value equality.

Inherits EX39 and EX120.

**Compared paths** · document/point_queries.rs:102–159 and PointRangeQuery.java and PointInSetQuery.java

**Commits** · `f30361fa8`, `4b0c58204`

- point_queries.rs L102 (`crates/lucene-search/src/document/point_queries.rs#L102`) · M73970, M73971, M73972, M73973, M73974

<a id="orange-doc_index_dv"></a>
## Doc index dv

Both children must be term-free for shortcut. When both structures declared run index side. Java builds both suppliers then favors index for bulk.

Presence differs from supplier validation.

**Compared paths** · document/point_queries.rs:174–212 and IndexOrDocValuesQuery.java:113–205

**Commits** · `5d9edc366`

- point_queries.rs L174 (`crates/lucene-search/src/document/point_queries.rs#L174`) · M73975, M73976, M73977

<a id="orange-doc_binary_points"></a>
## Doc binary points

Numeric helper checks lengths. Binary exact wraps range, range packs bounds. Empty set matches nothing. Validate uniform width then sort and deduplicate via extended_query.rs:1354–1388.

Java prefix-compresses. Rust retains key allocations.

**Compared paths** · document/point_queries.rs:215–224,295–334 and BinaryPoint.java:172–265

**Commits** · `5d9edc366`

- point_queries.rs L215 (`crates/lucene-search/src/document/point_queries.rs#L215`) · M73978, M73979, M73980, M73981, M73982

<a id="orange-doc_inet"></a>
## Doc inet

Equal endpoints for exact. Delegate prefix bounds, encode single dimension for ranges and sets. Generic set sorts encoded values.

One vector per key.

**Compared paths** · document/point_queries.rs:342–379 and InetAddressPoint.java:205–317

**Commits** · `5d9edc366`

- point_queries.rs L342 (`crates/lucene-search/src/document/point_queries.rs#L342`) · M73983, M73984, M73985, M73986

<a id="orange-doc_numeric_factory"></a>
## Doc numeric factory

Install numeric type, direction, selector and missing value. Only nonunit weights use Boosted.

EX204.

**Compared paths** · document/point_queries.rs:389–403,508–514 and LongField.java:175–206

**Commits** · `5d9edc366`

- point_queries.rs L389 (`crates/lucene-search/src/document/point_queries.rs#L389`) · M73987, M73988

<a id="orange-range_index"></a>
## Range index

Check nonempty packed bounds and dimension count. Derive width, compare cells and test crossing values. Term-free scorer skips missing fields, checks half-dimension count and streams all when fully covered. Otherwise sort and deduplicate accepted IDs.

Dimension count alone does not validate packed width. Buffer follows point count.

**Compared paths** · document/range_queries.rs:25–161 and RangeFieldQuery.java:346–492

**Commits** · `5d9edc366`

- range_queries.rs L25 (`crates/lucene-search/src/document/range_queries.rs#L25`) · M73989, M73990, M73991, M73992, M73993, M73994, M73995

<a id="orange-range_binary"></a>
## Range binary

Expose packed length in Debug. Derive doubled width and borrow a checked prefix. Only intersections allowed. Term-free path validates binary type, probes every ID and checks live status after matching.

Java copies populated entries into reusable scratch. Rust avoids copying plain bytes but loses sparse iteration.

**Compared paths** · document/range_queries.rs:172–291 and BinaryRangeDocValues.java:38–109, BinaryRangeFieldRangeQuery.java:58–147

**Commits** · `5d9edc366`

- range_queries.rs L172 (`crates/lucene-search/src/document/range_queries.rs#L172`) · M73996, M73997, M73998, M73999, M74000, M74001

<a id="orange-range_inet"></a>
## Range inet

Numeric helper rejects empty or unequal bounds. IP wrappers encode endpoints into a single dimension and select intersects, contains, within or crosses.

Fixed IP width. All share range visitor.

**Compared paths** · document/range_queries.rs:294–302,392–420 and InetAddressRange.java:95–170

**Commits** · `5d9edc366`

- range_queries.rs L294 (`crates/lucene-search/src/document/range_queries.rs#L294`) · M74002, M74003, M74004, M74005, M74006, M74007

<a id="orange-doc_setup_test"></a>
## Doc setup test

Commit supplied segments, open reader, project all hit IDs or error text, box fields and parse addresses.

Test scaffolding only.

**Compared paths** · document/tests.rs:24–59 and IndexWriter.java, IndexSearcher.java

**Commits** · `5d9edc366`

- tests.rs L24 (`crates/lucene-search/src/document/tests.rs#L24`) · M74008, M74009, M74010, M74011, M74012

<a id="orange-doc_args_test"></a>
## Doc args test

Check packed dimensions, widths, address prefixes, valid and missing structures, selector settings, incorrect DV types, empty sets and reversed ranges. Two-dimensional examples separate within and crosses.

Fixtures do not test every mixed schema.

**Compared paths** · document/tests.rs:62–238 and PointInSetQuery.java, DocValues.java, RangeFieldQuery.java

**Commits** · `5d9edc366`, `f30361fa8`

- tests.rs L62 (`crates/lucene-search/src/document/tests.rs#L62`) · M74013, M74014, M74015

<a id="orange-doc_feature_test"></a>
## Doc feature test

Check finite weight and parameter bounds, missing pivot and missing sort rejection. Advance over absent IDs and compare feature order and decoded mean via pivot helper.

Forward cursor fixture with two values.

**Compared paths** · document/tests.rs:241–314 and FeatureField.java

**Commits** · `5d9edc366`

- tests.rs L241 (`crates/lucene-search/src/document/tests.rs#L241`) · M74016, M74017, M74018

<a id="orange-doc_generic_test"></a>
## Doc generic test

Check all, none, existence, direct boost and absent reader. Check minimum sentinel, duplicates and large hash keys. Verify cost and continuation on masked, empty and clipped windows.

Direct boost differs from EX231 adapter.

**Compared paths** · document/tests.rs:317–416 and FieldExistsQuery.java, RangeBulkScorer.java, DocValuesLongHashSet.java

**Commits** · `5d9edc366`

- tests.rs L317 (`crates/lucene-search/src/document/tests.rs#L317`) · M74019, M74020, M74021

<a id="orange-doc_skip_test"></a>
## Doc skip test

Synthetic ascending and descending runs test endpoints and cost. Compare pruned top results with exhaustive scoring. Distinguish missing structures, whole segment acceptance, set bounds and cursor exhaustion.

Small cases establish expected results without measuring skipped work.

**Compared paths** · document/tests.rs:421–691 and SortedNumericDocValuesRangeQuery.java, LongDistanceFeatureQuery.java

**Commits** · `5d9edc366`

- tests.rs L421 (`crates/lucene-search/src/document/tests.rs#L421`) · M74022, M74023, M74024, M74025

<a id="orange-doc_range_test"></a>
## Doc range test

Check four interval relations, binary parity and short packed input. Compare extreme origins and rising competitive scores to exhaustive ranking. Missing points or doc values give empty ordinary set queries.

No full-domain long rewrite case.

**Compared paths** · document/tests.rs:694–813 and RangeFieldQuery.java, LongDistanceFeatureQuery.java

**Commits** · `5d9edc366`

- tests.rs L694 (`crates/lucene-search/src/document/tests.rs#L694`) · M74026, M74027, M74028

<a id="orange-doc_run_test"></a>
## Doc run test

Separate approximation and proven runs across three blocks. Reject a trailing in-range ordinal absent from set. Same-name point encoding cannot decide raw double-bit DV membership.

Exercises dense and partial blocks.

**Compared paths** · document/tests.rs:821–949 and TestSkipBlockRangeIterator.java, TestDocValuesOrdinalSetIterator.java, TestDocValuesQueries.java

**Commits** · `aca8c648f`

- tests.rs L821 (`crates/lucene-search/src/document/tests.rs#L821`) · M74029, M74030, M74031

<a id="orange-doc_parent_test"></a>
## Doc parent test

Build ordinal predicates and enumerate bounds on parent-sorted child blocks in both directions. Expected membership follows actual nonmonotone values.

Prevents treating parent order as global value order.

**Compared paths** · document/tests.rs:956–1068 and TestDocValuesQueries.java dense skipper primary sort with blocks

**Commits** · `44f1daa17`

- tests.rs L956 (`crates/lucene-search/src/document/tests.rs#L956`) · M74032, M74033

<a id="orange-doc_clause_test"></a>
## Doc clause test

Segment eligibility at two docs, delegate constancy and scoring. Verify fallback on small leaf, tag filtering, empty-filter bypass and clause identity.

Rust adapter semantics. No exact Java wrapper assumed.

**Compared paths** · document/tests.rs:1075–1172 and exec/ranges.rs document

**Commits** · `2394df213`

- tests.rs L1075 (`crates/lucene-search/src/document/tests.rs#L1075`) · M74034, M74035, M74036, M74037

<a id="orange-doc_impact_test"></a>
## Doc impact test

Capture ordered scores or only IDs. Compare feature impact pruning to exhaustive single and combined scoring. No-score path bypasses pivot evaluation.

Finite synthetic postings and top ten comparison.

**Compared paths** · document/tests.rs:1179–1313 and FeatureQuery.java

**Commits** · `2394df213`

- tests.rs L1179 (`crates/lucene-search/src/document/tests.rs#L1179`) · M74038, M74039, M74040, M74041

<a id="orange-doc_rewrite_test"></a>
## Doc rewrite test

Verify reader-wide saturation pivot under nesting, direct boosted fieldless score and infinite fuzzy boost rejection versus prefix exclusion.

Direct collection does not verify wrapper composition.

**Compared paths** · document/tests.rs:1319–1412 and FeatureQuery.java, BoostQuery.java, FuzzyLikeThisQuery.java

**Commits** · `6c7a227de`, `8d85cb797`, `774c47c43`

- tests.rs L1319 (`crates/lucene-search/src/document/tests.rs#L1319`) · M74042, M74043, M74044

<a id="orange-drill_mode"></a>
## Drill mode

Map complete without scores to no scores, other exhaustive to complete, remainder to top scores. Java passes main mode to base weight.

Dimension filters have a separate no-score path.

**Compared paths** · drill_sideways_query.rs:36–42 and DrillSidewaysQuery.java:127–134

**Commits** · `5135a5f8d`

- drill_sideways_query.rs L36 (`crates/lucene-search/src/drill_sideways_query.rs#L36`) · M74045

