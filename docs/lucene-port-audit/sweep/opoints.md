# Point and indexed shape visitors

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="opoints-sp_walk_single"></a>
## Sp walk single

Record predicate failures. Inverse modes transpose. Inside visits set forward and dense bits, clear inverse bits, exclude containment and ignore estimates. Grouped IDs hoist selection.

Existence prunes later branches.

**Compared paths** · document/geo/point_queries.rs:478–543 and SpatialQuery.java:399–750

**Commits** · `71b85606f`, `363a139b8`

- point_queries.rs L478 (`crates/lucene-search/src/document/geo/point_queries.rs#L478`) · M73725, M73726, M73727, M73728

<a id="opoints-sp_walk_value"></a>
## Sp walk value

Skip resolved singles. Dense misses exclude. Contains distinguishes candidate, disjoint and exclusion. Inverse clears failures, shallow skips packed values. Runs share predicate.

Errors retained until walk ends.

**Compared paths** · document/geo/point_queries.rs:545–639 and SpatialQuery.java:453–640,704–749

**Commits** · `71b85606f`, `363a139b8`

- point_queries.rs L545 (`crates/lucene-search/src/document/geo/point_queries.rs#L545`) · M73729, M73730

<a id="opoints-sp_walk_words"></a>
## Sp walk words

Dispatch ranges or words to set, clear or exclude. Existence checks count. Estimate accepts without writes.

Unaligned words signal fallback.

**Compared paths** · document/geo/point_queries.rs:643–679 and SpatialQuery.java IntersectVisitor

**Commits** · `363a139b8`

- point_queries.rs L643 (`crates/lucene-search/src/document/geo/point_queries.rs#L643`) · M73731, M73732

<a id="opoints-sp_plan"></a>
## Sp plan

Reject outside and fully inside CONTAINS. All-doc acceptance builds full set. Probe multi-value within and disjoint. Select full inverse, dual bitmap then shallow inverse, or contains exclusion. Single disjoint switches above half with full coverage.

Java can stream all documents and use sparse forward collection. Rust constructs a result before replacing it with initial bits. Elision depends on compiler.

**Compared paths** · document/geo/point_queries.rs:684–772 and SpatialQuery.java:157–203,290–380

**Commits** · `71b85606f`, `d058d8e2b`

- point_queries.rs L684 (`crates/lucene-search/src/document/geo/point_queries.rs#L684`) · M73733

<a id="opoints-ll_component"></a>
## Ll component

Debug prints component. Reject within-lines and contains-nonpoints. Build component and encoded predicate. Bound-check before relation. Use lat then lon for predicate and lon then lat for within-point.

Prepared state reused across leaves.

**Compared paths** · document/geo/point_queries.rs:797–884 and LatLonPointQuery.java:54–144

**Commits** · `71b85606f`

- point_queries.rs L797 (`crates/lucene-search/src/document/geo/point_queries.rs#L797`) · M73734, M73735, M73736, M73737, M73738

<a id="opoints-ll_component_score"></a>
## Ll component score

Term-free, equality by class, field, relation and ordered list. Validate actual tree and call spatial scorer with prepared visitor.

Separate representations for equality and traversal.

**Compared paths** · document/geo/point_queries.rs:888–922 and LatLonPointQuery.java:171 and SpatialQuery.java:157–203

**Commits** · `71b85606f`, `4b0c58204`

- point_queries.rs L888 (`crates/lucene-search/src/document/geo/point_queries.rs#L888`) · M73739, M73740, M73741

<a id="opoints-xy_component"></a>
## Xy component

Reject empty geometry and prepare tree. Decode sortable floats then widen. Compare cells and test points or runs. Accepted ranges and aligned bitsets write directly.

Java prepares at weighting. Runs save repeated work.

**Compared paths** · document/geo/point_queries.rs:942–1000 and XYPointInGeometryQuery.java:55–132

**Commits** · `71b85606f`, `363a139b8`

- point_queries.rs L942 (`crates/lucene-search/src/document/geo/point_queries.rs#L942`) · M73742, M73743, M73744, M73745, M73746, M73747, M73748, M73749

<a id="opoints-xy_component_score"></a>
## Xy component score

Term-free class, field and list equality. Check field and tree then intersect and verify IDs before live collection.

Bitmap even for sparse fields.

**Compared paths** · document/geo/point_queries.rs:1004–1036 and XYPointInGeometryQuery.java:134–207

**Commits** · `71b85606f`, `4b0c58204`

- point_queries.rs L1004 (`crates/lucene-search/src/document/geo/point_queries.rs#L1004`) · M73750, M73751, M73752

<a id="opoints-shape_fixture_test"></a>
## Shape fixture test

Build committed temporary reader, closed square, paired triangle and doc-values fields, project ID and score from all hits.

Fixture setup only.

**Compared paths** · document/geo/shape_queries/tests.rs:22–65 and LatLonShape.java createIndexableFields

**Commits** · `d058d8e2b`

- tests.rs L22 (`crates/lucene-search/src/document/geo/shape_queries/tests.rs#L22`) · M73753, M73754, M73755, M73756

<a id="opoints-shape_rect_test"></a>
## Shape rect test

Assert wrapped and normal point, line, box and triangle relations with edge flag permutations.

Accepts wrapped rectangle overlap after latitude check.

**Compared paths** · document/geo/shape_queries/tests.rs:68–174 and SpatialQuery.java EncodedRectangle

**Commits** · `d058d8e2b`

- tests.rs L68 (`crates/lucene-search/src/document/geo/shape_queries/tests.rs#L68`) · M73757

<a id="opoints-shape_end_test"></a>
## Shape end test

Check indexed and binary predicates, date-line split, boosted conjunction, missing and incompatible fields, Cartesian line and polygon, invalid coordinates and deleted junk payloads around one valid value.

Deleted fixture targets live filtering before decode.

**Compared paths** · document/geo/shape_queries/tests.rs:177–454 and LatLonShape.java:239–369, XYShape.java:205–272

**Commits** · `d058d8e2b`, `66c2b7c89`

- tests.rs L177 (`crates/lucene-search/src/document/geo/shape_queries/tests.rs#L177`) · M73758, M73759, M73760

<a id="opoints-shape_pack"></a>
## Shape pack

Decode sortable four-byte components. Require 28 bytes for a triangle, seven dimensions with four indexed. Skip absent points then delegate scoring.

Explicit layout validation.

**Compared paths** · document/geo/shape_queries.rs:45–87 and SpatialQuery.java:157–203, ShapeField.java decodeTriangle

**Commits** · `d058d8e2b`

- shape_queries.rs L45 (`crates/lucene-search/src/document/geo/shape_queries.rs#L45`) · M73761, M73762, M73763, M73764

<a id="opoints-shape_component"></a>
## Shape component

Report encoding and component. Decode extrema in Y X order and dispatch primitive type for intersection, containment and reverse containment. Preserve real edge flags.

Bounded decoding plus component cost.

**Compared paths** · document/geo/shape_queries.rs:100–196 and LatLonShapeQuery.java:69–193, XYShapeQuery.java:52–175

**Commits** · `d058d8e2b`

- shape_queries.rs L100 (`crates/lucene-search/src/document/geo/shape_queries.rs#L100`) · M73765, M73766, M73767, M73768, M73769

<a id="opoints-shape_latlon"></a>
## Shape latlon

Reject within-lines. Prepare geographic component and retain geometry copy. Term-free scorer passes cached visitor and relation.

Shared across leaves.

**Compared paths** · document/geo/shape_queries.rs:216–264 and LatLonShapeQuery.java:48–85

**Commits** · `d058d8e2b`

- shape_queries.rs L216 (`crates/lucene-search/src/document/geo/shape_queries.rs#L216`) · M73770, M73771, M73772

<a id="opoints-shape_cartesian"></a>
## Shape cartesian

Build Cartesian component without geographic within-line restriction. Retain geometry vector and call term-free scorer.

Same representation tradeoff as geographic component.

**Compared paths** · document/geo/shape_queries.rs:282–320 and XYShapeQuery.java:48–67

**Commits** · `d058d8e2b`

- shape_queries.rs L282 (`crates/lucene-search/src/document/geo/shape_queries.rs#L282`) · M73773, M73774, M73775

<a id="opoints-shape_overlap"></a>
## Shape overlap

Widen signed ints exactly. Handle wrapping, reject disjoint bounds, test vertices then enclosed corner and crossings. Wrapped rectangle intersection accepts Y overlap alone as Java does.

Fixed primitive comparison count.

**Compared paths** · document/geo/shape_queries.rs:327–440 and SpatialQuery.java:820–911

**Commits** · `d058d8e2b`

- shape_queries.rs L327 (`crates/lucene-search/src/document/geo/shape_queries.rs#L327`) · M73776, M73777, M73778, M73779, M73780, M73781

<a id="opoints-shape_containment"></a>
## Shape containment

Require vertices on same side for wrapped containment. Reverse tests distinguish boundary rejection from internal edge candidate and test corner inside triangle.

Fixed three-edge bound.

**Compared paths** · document/geo/shape_queries.rs:443–577 and SpatialQuery.java:912–1004

**Commits** · `d058d8e2b`

- shape_queries.rs L443 (`crates/lucene-search/src/document/geo/shape_queries.rs#L443`) · M73782, M73783, M73784, M73785

<a id="opoints-shape_edge"></a>
## Shape edge

Split wrapping box at encoded limits. Reject by extrema then test four sides including boundaries.

At most eight segment tests.

**Compared paths** · document/geo/shape_queries.rs:580–632 and SpatialQuery.java:1009–1030

**Commits** · `d058d8e2b`

- shape_queries.rs L580 (`crates/lucene-search/src/document/geo/shape_queries.rs#L580`) · M73786, M73787

<a id="opoints-shape_cell"></a>
## Shape cell

Decode four signed extrema per bound. Compare for disjoint or full containment. Intersection uses additional mixed extrema sufficient to accept all primitives.

Equivalent sortable comparisons at fixed cost.

**Compared paths** · document/geo/shape_queries.rs:652–723 and LatLonShapeBoundingBoxQuery.java:333–390

**Commits** · `d058d8e2b`

- shape_queries.rs L652 (`crates/lucene-search/src/document/geo/shape_queries.rs#L652`) · M73788, M73789, M73790, M73791

<a id="opoints-shape_wrap_cell"></a>
## Shape wrap cell

Normalize crossing minimum 180, ceil minima and floor maxima. Test east first then west only on outside for both relation functions.

At most two box comparisons.

**Compared paths** · document/geo/shape_queries.rs:737–802 and LatLonShapeBoundingBoxQuery.java:249–317

**Commits** · `d058d8e2b`

- shape_queries.rs L737 (`crates/lucene-search/src/document/geo/shape_queries.rs#L737`) · M73792, M73793, M73794, M73795

<a id="opoints-shape_box_visitor"></a>
## Shape box visitor

Intersection cell logic for intersects and disjoint. Dispatch primitive to encoded predicates. Inside point excludes reverse containment. Reject direct wrapped contains when requested.

Factory normally splits wrapped contains first.

**Compared paths** · document/geo/shape_queries.rs:813–881 and LatLonShapeBoundingBoxQuery.java:65–189

**Commits** · `d058d8e2b`

- shape_queries.rs L813 (`crates/lucene-search/src/document/geo/shape_queries.rs#L813`) · M73796, M73797, M73798, M73799, M73800

<a id="opoints-shape_box_query"></a>
## Shape box query

Encode rectangle once, bind relation to box visitor and use term-free scorer.

Visitor reused across leaves.

**Compared paths** · document/geo/shape_queries.rs:899–942 and LatLonShapeBoundingBoxQuery.java:46–78

**Commits** · `d058d8e2b`

- shape_queries.rs L899 (`crates/lucene-search/src/document/geo/shape_queries.rs#L899`) · M73801, M73802, M73803

<a id="opoints-shape_dv_relation"></a>
## Shape dv relation

Reject CONTAINS before binary matching.

Indexed path needed for reverse containment.

**Compared paths** · document/geo/shape_queries.rs:959–966 and BaseShapeDocValuesQuery.java:47–51

**Commits** · `d058d8e2b`

- shape_queries.rs L959 (`crates/lucene-search/src/document/geo/shape_queries.rs#L959`) · M73804

