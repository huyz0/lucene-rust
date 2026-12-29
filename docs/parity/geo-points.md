# lucene-index / lucene-search -- geo points (M9 T9.2)

[Index](../parity.md). Point half of Lucene's geo `document` classes
(four fields, queries, sorts, `nearest`). Tests
(`GenGeoPoints` -> `geo_points_fixtures.rs`, ~1,180 queries, both
engines' indexes; `VerifyGeoPoints`), bench (`--bench geo_points`,
0.98x-3.95x, the two < 1.0 in noise):
M9 evidence.

| Java | Rust | Status |
|---|---|---|
| `document/LatLonPoint` (fields, `newBoxQuery`, `newDistanceQuery`, `newPolygonQuery`, `newGeometryQuery`, `newDistanceFeatureQuery`, `nearest`) | `lucene-index/src/document/geo.rs::LatLonPoint`, `lucene-search/src/document/geo/mod.rs::lat_lon_point` (edge tests: `lucene-search/src/document/geo/tests.rs`) | **ported**: two 4-byte dims (`encodeCeil` for box lower corner); `newBoxQuery`'s special cases (dateline box = two ranges); `newGeometryQuery`'s single-shape shortcuts. Bitset visitors fail `Corrupted` on an out-of-segment doc. |
| `document/LatLonPointDistanceQuery` | `lucene-search/src/document/geo/point_queries.rs::LatLonPointDistanceQuery` | **ported**: encoded bbox (two lon ranges over the dateline), `GeoUtils.relate` with radius sort key and `axisLat`, `DistancePredicate` per point, inverse walk if every doc has one point and cost > half segment. |
| `document/LatLonPointQuery` (+ the point half of `SpatialQuery`) | `lucene-search/src/document/geo/point_queries.rs::{LatLonPointQuery, SpatialVisitor}`, `lucene-search/src/document/geo/hits.rs` | **ported**, all four relations, `SpatialQuery`'s scorer choice of visitors. `QueryRelation` in `geo/mod.rs`; shape half in [geo-shapes.md](geo-shapes.md). Differs: a field not two indexed 4-byte dims errors (`check_points_shape`). |
| `document/XYPointField`, `document/XYPointInGeometryQuery` | `lucene-index/src/document/geo.rs::XYPointField`, `lucene-search/src/document/geo/point_queries.rs::XYPointInGeometryQuery`, `lucene-search/src/document/geo/mod.rs::xy_point_field` | **ported**: `XYEncodingUtils` per dim; every factory is an `XYPointInGeometryQuery`, `checkCompatible` messages. |
| `document/LatLonDocValuesField`, `document/XYDocValuesField` | `lucene-index/src/document/geo.rs::{LatLonDocValuesField, XYDocValuesField}`, `lucene-search/src/document/geo/mod.rs::{lat_lon_doc_values_field, xy_doc_values_field}` | **ported**: a `SORTED_NUMERIC` long per point (lat high, lon low); `LatLonPoint` factory special cases. |
| `document/LatLonDocValuesBoxQuery`, `document/LatLonDocValuesQuery`, `document/XYDocValuesPointInGeometryQuery` | `lucene-search/src/document/geo/doc_values.rs::{LatLonDocValuesBoxQuery, LatLonDocValuesQuery, XYDocValuesPointInGeometryQuery}` | **ported**: two-phase `matches()` (any/all/none/`withinPoint` per relation); another doc-values type matches nothing. |
| `document/LatLonPointDistanceFeatureQuery` | `lucene-search/src/document/geo/distance_feature.rs::LatLonPointDistanceFeatureQuery` | **ported**: `weight * pivot / (pivot + haversinMeters)`. Tests: also `GenDistanceFeaturePruning`. |
| `document/LatLonPointSortField`, `document/LatLonPointDistanceComparator`, `document/XYPointSortField`, `document/XYPointDistanceComparator` | `lucene-search/src/document/geo/sort.rs::{LatLonPointSortField, LatLonDistance, XYPointSortField, XYDistance}` | **ported**: `TopFieldCollector` + comparator (`compareBottom`'s box rejection as Java), value `haversin2` of min key, missing last, ties by doc; also `FieldComparatorSource` (`comparator_source`). `setMissingValue` only `+Infinity`; `n == 0` refused as Java. |
| `document/NearestNeighbor` | `lucene-search/src/document/geo/nearest.rs::{nearest, NearestHit, NearestHits}` | **ported**: best-first by `approxBestDistance` in a ported `java.util.PriorityQueue` (Java tie order), `maybeUpdateBBox` sampled past 1024, deletions skipped, one hit per matching point; `total_hits` = field's doc count. Walks `lucene_codecs::points::PointTreeNode`. Differs: a field not two 4-byte dims, or an out-of-segment leaf doc (corrupt `.kdd`), errors. |
