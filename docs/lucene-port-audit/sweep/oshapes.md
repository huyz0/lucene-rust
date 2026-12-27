# Shape doc values and distance sorting

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="oshapes-oshapes_relation"></a>
## Oshapes relation

Relate the encoded shape tree to the query component once. Require full containment for WITHIN, use non-outside for intersection and invert that result for DISJOINT.

Traversal depends on the shape tree and component pruning. CONTAINS is excluded during validation.

**Compared paths** · document/geo/shape_queries.rs:969–989 ↔ BaseShapeDocValuesQuery.java:101–128

**Commits** · `d058d8e2b`

- shape_queries.rs L969 (`crates/lucene-search/src/document/geo/shape_queries.rs#L969`) · M73805, M73806

<a id="oshapes-oshapes_binary"></a>
## Oshapes binary

Resolve a binary entry, visit document IDs in order, check live bits before loading a value and borrow its bytes for the selected geographic or Cartesian shape reader. A successful relation emits the supplied boost. Java uses the binary cursor as two-phase approximation.

Rust loops to maxDoc with a reused cursor. Shape traversal occurs for present live values.

**Compared paths** · document/geo/shape_queries.rs:992–1047 ↔ BaseShapeDocValuesQuery.java:57–96

**Commits** · `d058d8e2b`, `66c2b7c89`

- shape_queries.rs L992 (`crates/lucene-search/src/document/geo/shape_queries.rs#L992`) · M73807

<a id="oshapes-oshapes_latlon"></a>
## Oshapes latlon

Validate relation, build the latitude/longitude component and retain a copy of the geometry list. Expose field and relation, declare no terms needed and score via the shared binary matcher.

Geometry setup precedes leaf traversal. Query-level shape data is reused.

**Compared paths** · document/geo/shape_queries.rs:1066–1108 ↔ LatLonShapeDocValuesQuery.java:30–57, BaseShapeDocValuesQuery.java:42–51

**Commits** · `d058d8e2b`, `00ede6fac`

- shape_queries.rs L1066 (`crates/lucene-search/src/document/geo/shape_queries.rs#L1066`) · M73808, M73809, M73810, M73811, M73812

<a id="oshapes-oshapes_xy"></a>
## Oshapes xy

Build a Cartesian component after relation validation, copy source geometries and bind XY decoding. Field and relation delegate to the shared matcher. Scoring requires no terms.

Setup follows geometry volume. XY coordinates use distinct decoding.

**Compared paths** · document/geo/shape_queries.rs:1126–1168 ↔ XYShapeDocValuesQuery.java:29–47, BaseShapeDocValuesQuery.java:42–51

**Commits** · `d058d8e2b`, `00ede6fac`

- shape_queries.rs L1126 (`crates/lucene-search/src/document/geo/shape_queries.rs#L1126`) · M73813, M73814, M73815, M73816, M73817

<a id="oshapes-oshapes_distance_contract"></a>
## Oshapes distance contract

The shared trait defines bottom update, candidate comparison, sort-key extraction, display conversion and field validation. The default checked variant wraps the ordinary key.

Five declarations define obligations without executable bodies. Three-dimensional implementations specialize error handling.

**Compared paths** · document/geo/sort.rs:57–71 ↔ LatLonPointDistanceComparator.java:88–112,136–203,208–236, XYPointDistanceComparator.java:82–98,122–208

**Commits** · `71b85606f`, `994176abe`

- sort.rs L57 (`crates/lucene-search/src/document/geo/sort.rs#L57`) · M73826, M73827, M73828, M73829, M73830, M73831

<a id="oshapes-oshapes_distance_order"></a>
## Oshapes distance order

Use total floating-point ordering then document ID for queue slots. Minimum selection explicitly propagates NaN and favors negative zero. Partial order and equality use the same comparator.

The intended domain is finite distances plus positive infinity. Rust total ordering distinguishes NaN payloads.

**Compared paths** · document/geo/sort.rs:76–78,208–220,467–482 ↔ FieldValueHitQueue.java:70–86, LatLonPointDistanceComparator.java:83–84,208–226

**Commits** · `71b85606f`

- sort.rs L76 (`crates/lucene-search/src/document/geo/sort.rs#L76`) · M73832, M73841, M73866, M73867, M73868

<a id="oshapes-oshapes_distance_field"></a>
## Oshapes distance field

Look up the field by name and check doc-values type for each distance family. Missing and NONE pass this preliminary check, while a nonempty type must be sorted numeric.

Rust searches the descriptor array per lookup. Column retrieval is a separate step.

**Compared paths** · document/geo/sort.rs:81–95,201–203,301–303,386–388,440–442,454–456 ↔ LatLonPointDistanceComparator.java:185–193, XYPointDistanceComparator.java:169–177, Geo3DPointDistanceComparator.java:142–149, Geo3DPointOutsideDistanceComparator.java:112–119

**Commits** · `71b85606f`, `994176abe`

- sort.rs L81 (`crates/lucene-search/src/document/geo/sort.rs#L81`) · M73833, M73840, M73848, M73855, M73862, M73865

<a id="oshapes-oshapes_latlon_bounds"></a>
## Oshapes latlon bounds

Start with unrestricted encoded bounds. Update the bottom rectangle for the first 1024 changes and every 64th thereafter, splitting longitude at the dateline. Reject encoded points outside the box and stop comparing at the first strictly competitive key.

Worst-case comparison visits every value in the row. Bounding boxes save distance arithmetic.

**Compared paths** · document/geo/sort.rs:111–122,134–180 ↔ LatLonPointDistanceComparator.java:57–76,88–112,136–176

**Commits** · `71b85606f`

- sort.rs L111 (`crates/lucene-search/src/document/geo/sort.rs#L111`) · M73834, M73836, M73837

<a id="oshapes-oshapes_latlon_key"></a>
## Oshapes latlon key

Decode packed latitude and longitude, minimize haversine sort keys over the row and convert returned keys to metres, retaining infinity for absent values.

Exact key computation examines every supplied point.

**Compared paths** · document/geo/sort.rs:126–131,183–199 ↔ LatLonPointDistanceComparator.java:197–203,208–236

**Commits** · `71b85606f`

- sort.rs L126 (`crates/lucene-search/src/document/geo/sort.rs#L126`) · M73835, M73838, M73839

<a id="oshapes-oshapes_xy_bounds"></a>
## Oshapes xy bounds

Initialize widened Cartesian origin and unbounded encoded axes. Sample bottom rectangle updates only below the finite float bound, reject outside coordinates and stop comparison when a closer value is found.

Work follows row length and candidates within the current rectangle.

**Compared paths** · document/geo/sort.rs:235–245,256–288 ↔ XYPointDistanceComparator.java:55–70,82–98,122–160

**Commits** · `71b85606f`

- sort.rs L235 (`crates/lucene-search/src/document/geo/sort.rs#L235`) · M73842, M73844, M73845

<a id="oshapes-oshapes_xy_key"></a>
## Oshapes xy key

Widen decoded coordinates, compute Euclidean distance with a square root per point and retain the row minimum. The key is also the returned distance.

Empty rows give infinity.

**Compared paths** · document/geo/sort.rs:248–252,291–299 ↔ XYPointDistanceComparator.java:181–208

**Commits** · `71b85606f`

- sort.rs L248 (`crates/lucene-search/src/document/geo/sort.rs#L248`) · M73843, M73846, M73847

<a id="oshapes-oshapes_3d_bounds"></a>
## Oshapes 3d bounds

Decode XYZ using the planet model and periodically rebuild ARC distance bounds. Fill absent bounds with infinities. Compare the bottom against in-bounds distances and retain the greatest comparison result.

Comparison processes every supplied point even after a competitive one.

**Compared paths** · document/geo/sort.rs:318–368 ↔ Geo3DPointDistanceComparator.java:77–133

**Commits** · `994176abe`

- sort.rs L318 (`crates/lucene-search/src/document/geo/sort.rs#L318`) · M73849, M73850, M73851, M73852

<a id="oshapes-oshapes_3d_key"></a>
## Oshapes 3d key

Minimize ARC distance over decoded coordinates, then multiply the retained distance by the mean radius when returning results.

Cost includes a shape evaluation per supplied point.

**Compared paths** · document/geo/sort.rs:370–384 ↔ Geo3DPointDistanceComparator.java:153–181

**Commits** · `994176abe`

- sort.rs L370 (`crates/lucene-search/src/document/geo/sort.rs#L370`) · M73853, M73854

<a id="oshapes-oshapes_outside"></a>
## Oshapes outside

Outside sorting decodes the three coordinates and uses ARC outside distance. Bottom changes require no geometry updates. Compare all values, retain the minimum key for a copied row and convert via mean radius.

No bounding-box shortcut in this comparator.

**Compared paths** · document/geo/sort.rs:404–438 ↔ Geo3DPointOutsideDistanceComparator.java:65–103,123–151

**Commits** · `994176abe`

- sort.rs L404 (`crates/lucene-search/src/document/geo/sort.rs#L404`) · M73857, M73858, M73859, M73860, M73861

<a id="oshapes-oshapes_3d_errors"></a>
## Oshapes 3d errors

Wrap three-dimensional minimum-key evaluation in the crate’s error boundary and convert geometry failures to argument errors.

Rust-specific error transport. Both underlying distance functions remain unchanged.

**Compared paths** · document/geo/sort.rs:390–392,444–451 ↔ Geo3DPointDistanceComparator.java:163–181, Geo3DPointOutsideDistanceComparator.java:133–151

**Commits** · `994176abe`, `5f8374bff`

- sort.rs L390 (`crates/lucene-search/src/document/geo/sort.rs#L390`) · M73856, M73863, M73864

<a id="oshapes-oshapes_nearest_queue"></a>
## Oshapes nearest queue

Count every hit, fill a max heap and compare against its worst key when full. Replace only on strict improvement, refresh bounds and return ascending converted keys with document ties. Missing values use infinity.

Queue storage O(K) and heap changes O(log K). Tied rejections assume ascending document order.

**Compared paths** · document/geo/sort.rs:495–556 ↔ TopFieldCollector.java:93–129,205–220, FieldValueHitQueue.java:70–86

**Commits** · `71b85606f`

- sort.rs L495 (`crates/lucene-search/src/document/geo/sort.rs#L495`) · M73869, M73870, M73871, M73872

<a id="oshapes-oshapes_distance_leaf"></a>
## Oshapes distance leaf

Reject zero hit capacity, rewrite once and obtain each segment’s compatible column. Exhaustively gather hits without scores, reuse a value buffer, add document base and remember the first error for propagation after leaf scoring.

Initial reservation is capped at 65536 slots. Scratch capacity follows the largest row seen on that leaf.

**Compared paths** · document/geo/sort.rs:568–633 ↔ TopFieldCollector.java:178–222, LatLonPointDistanceComparator.java:120–144, Geo3DPointDistanceComparator.java:137–181

**Commits** · `71b85606f`, `0e9a71232`

- sort.rs L568 (`crates/lucene-search/src/document/geo/sort.rs#L568`) · M73873, M73874, M73875

<a id="oshapes-oshapes_latlon_factory"></a>
## Oshapes latlon factory

Check geographic origin, restrict missing values to positive infinity, then supply either the dedicated distance collector or a comparator source holding a clone.

The two entry points use different collection infrastructure.

**Compared paths** · document/geo/sort.rs:650–692 ↔ LatLonPointSortField.java:29–57

**Commits** · `71b85606f`

- sort.rs L650 (`crates/lucene-search/src/document/geo/sort.rs#L650`) · M73876, M73877, M73878, M73879

<a id="oshapes-oshapes_xy_factory"></a>
## Oshapes xy factory

Store the Cartesian origin directly, validate the missing sentinel and route either to dedicated search or a cloned custom source.

This wrapper does not validate coordinates at construction, matching the Java constructor.

**Compared paths** · document/geo/sort.rs:707–746 ↔ XYPointSortField.java:28–54

**Commits** · `71b85606f`

- sort.rs L707 (`crates/lucene-search/src/document/geo/sort.rs#L707`) · M73880, M73881, M73882, M73883

<a id="oshapes-oshapes_3d_label"></a>
## Oshapes 3d label

Rust debug formatting names the field. Java also includes shape information in its textual representation.

Diagnostic display only.

**Compared paths** · document/geo/sort.rs:762–764 ↔ Geo3DPointSortField.java:83–95

**Commits** · `994176abe`

- sort.rs L762 (`crates/lucene-search/src/document/geo/sort.rs#L762`) · M73884

<a id="oshapes-oshapes_test_order"></a>
## Oshapes test order

Assertions cover invalid geographic origins, accepted and rejected missing sentinels, ordinary floating comparisons, NaN and signed zero in minima and infinity conversion.

Test intent only.

**Compared paths** · document/geo/sort/tests.rs:6–28 ↔ LatLonPointSortField.java:29–57, XYPointSortField.java:28–54, LatLonPointDistanceComparator.java:232–236

**Commits** · `cf85e49ba`, `71b85606f`

- tests.rs L6 (`crates/lucene-search/src/document/geo/sort/tests.rs#L6`) · M73818, M73819

<a id="oshapes-oshapes_test_nearest"></a>
## Oshapes test nearest

Exercise nearest hit selection, ties, missing rows, multivalued points, empty internal queue finalization, a dateline split and sampled update counter.

Test intent only. Empty queue finalization does not call the public zero-hit search.

**Compared paths** · document/geo/sort/tests.rs:31–73,354–367 ↔ LatLonPointDistanceComparator.java:88–112,136–176, XYPointDistanceComparator.java:122–160, FieldValueHitQueue.java:70–86

**Commits** · `cf85e49ba`, `71b85606f`

- tests.rs L31 (`crates/lucene-search/src/document/geo/sort/tests.rs#L31`) · M73820, M73825

<a id="oshapes-oshapes_test_3d"></a>
## Oshapes test 3d

Use a WGS84 circle and polygon to check sample bounds, close and distant point comparisons, minimum and outside distances, sentinels, debug formatting and error translation.

Test intent only.

**Compared paths** · document/geo/sort/tests.rs:76–122 ↔ Geo3DPointDistanceComparator.java:77–133,163–181, Geo3DPointOutsideDistanceComparator.java:133–151

**Commits** · `cf85e49ba`, `994176abe`

- tests.rs L76 (`crates/lucene-search/src/document/geo/sort/tests.rs#L76`) · M73821

<a id="oshapes-oshapes_test_host"></a>
## Oshapes test host

Construct the point-origin distance product in kilometres to check aggregation modes and medians. Segment fixture checks missing rows and fields, ordered comparable longs, incompatible sort values and a wrong column type.

Test intent only. Multiple origins and aggregation modes extend core Lucene.

**Compared paths** · document/geo/sort/tests.rs:127–257 ↔ LatLonPointDistanceComparator.java:185–226

**Commits** · `cf85e49ba`

- tests.rs L127 (`crates/lucene-search/src/document/geo/sort/tests.rs#L127`) · M73822, M73823

<a id="oshapes-oshapes_test_column"></a>
## Oshapes test column

A 10050-document fixture checks repeated leaf values across decoded-column admission for geographic minimum and host average sorting, sampled bottom comparisons, unrecognized bottom type and absent XY field fallback.

Test intent only. It compares local paths without a Java execution.

**Compared paths** · document/geo/sort/tests.rs:264–351 ↔ LatLonPointDistanceComparator.java:120–176,208–226, XYPointDistanceComparator.java:122–160

**Commits** · `cf85e49ba`

- tests.rs L264 (`crates/lucene-search/src/document/geo/sort/tests.rs#L264`) · M73824

