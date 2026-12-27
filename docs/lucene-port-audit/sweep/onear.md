# Geographic factories, nearest neighbors and distance traversal

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="onear-xy_slow"></a>
## Xy slow

Validate rectangle or circle then construct one geometry predicate. Polygon adapter clones into tagged elements. Generic route forwards geometry slice.

Intermediate polygon vector grows with input.

**Compared paths** · document/geo/mod.rs:814–860 and XYDocValuesField.java:163–217

**Commits** · `71b85606f`

- mod.rs L814 (`crates/lucene-search/src/document/geo/mod.rs#L814`) · M73645, M73646, M73647, M73648

<a id="onear-shape_split"></a>
## Shape split

Wrapped CONTAINS requires east and west in a scored conjunction. Even slow doc-values route splits through indexed queries in both ports. Otherwise use box or rectangle doc-values predicate.

Two fixed children. A doc-values-only field cannot supply indexed triangles.

**Compared paths** · document/geo/mod.rs:877–962 and LatLonShape.java:239–286

**Commits** · `d058d8e2b`, `f7705fc12`

- mod.rs L877 (`crates/lucene-search/src/document/geo/mod.rs#L877`) · M73649, M73650, M73651

<a id="onear-shape_wrap"></a>
## Shape wrap

Turn lines, polygons and circles into owned tagged lists. Validate point latitude then longitude and propagate failure.

Java passes existing geometry references. Rust builds an intermediate vector.

**Compared paths** · document/geo/mod.rs:968–1027 and LatLonShape.java:290–318

**Commits** · `d058d8e2b`

- mod.rs L968 (`crates/lucene-search/src/document/geo/mod.rs#L968`) · M73652, M73653, M73654, M73655

<a id="onear-shape_geo"></a>
## Shape geo

Specialize singleton rectangle. Multi CONTAINS requires all children under constant score. Rectangle children retain date-line handling.

EX199 and EX200 apply to multi-point shapes.

**Compared paths** · document/geo/mod.rs:1036–1090 and LatLonShape.java:325–369

**Commits** · `d058d8e2b`

- mod.rs L1036 (`crates/lucene-search/src/document/geo/mod.rs#L1036`) · M73656

<a id="onear-shape_xy_wrap"></a>
## Shape xy wrap

Validate Cartesian rectangle before geometry or direct doc-values predicate. Assemble line, polygon, validated x then y point and circle lists.

Input-sized vectors. No longitude wrapping.

**Compared paths** · document/geo/mod.rs:1103–1191 and XYShape.java:205–254

**Commits** · `d058d8e2b`

- mod.rs L1103 (`crates/lucene-search/src/document/geo/mod.rs#L1103`) · M73657, M73658, M73659, M73660, M73661, M73662

<a id="onear-shape_xy_multi"></a>
## Shape xy multi

Multi CONTAINS recurses on singletons and requires all under constant score. Others use XYShapeQuery.

One recursive level. EX199 and EX200 apply.

**Compared paths** · document/geo/mod.rs:1199–1219 and XYShape.java:261–272

**Commits** · `d058d8e2b`

- mod.rs L1199 (`crates/lucene-search/src/document/geo/mod.rs#L1199`) · M73663

<a id="onear-near_heap"></a>
## Near heap

Order cells by distance only. Sift up stops on equality and poll prefers left on ties. Max hit heap orders by distance then global ID and uses same comparison for equality.

Logarithmic queue operations. Equal cell order affects traversal.

**Compared paths** · document/geo/nearest.rs:58–135 and NearestNeighbor.java Cell and NearestHitQueue

**Commits** · `71b85606f`

- nearest.rs L58 (`crates/lucene-search/src/document/geo/nearest.rs#L58`) · M73664, M73665, M73666, M73667, M73668, M73669

<a id="onear-near_bounds"></a>
## Near bounds

After replacement update bounds on first 1024 calls then one per 64. Split wrapped longitudes. Reject invalid IDs, deleted and out-of-box points before distance and ID ties. Cells only outside or crossing.

Rust ignores unvalued callbacks where Java asserts. Value-only traversal avoids that case. Saturation changes refresh at extreme replacement counts.

**Compared paths** · document/geo/nearest.rs:162–250 and NearestNeighbor.java NearestVisitor

**Commits** · `71b85606f`, `0e9a71232`

- nearest.rs L162 (`crates/lucene-search/src/document/geo/nearest.rs#L162`) · M73670, M73671, M73672, M73673

<a id="onear-near_walk"></a>
## Near walk

Zero key for enclosing cell else minimum of four corners. Use approximation only for scheduling. Seed each root, reject by bounds, offer children or visit leaf, sort retained hits.

Initial hit reservation capped at 65536. Arena outlives popped cells.

**Compared paths** · document/geo/nearest.rs:254–350 and NearestNeighbor.java nearest and approxBestDistance

**Commits** · `71b85606f`, `9cadb54e4`

- nearest.rs L254 (`crates/lucene-search/src/document/geo/nearest.rs#L254`) · M73674, M73675

<a id="onear-near_public"></a>
## Near public

Validate origin and positive k. Gather readers, bases and masks with shape checks. Sum point doc counts before live filtering and convert keys to metres.

Totals can include deletions. Hits per point can repeat documents.

**Compared paths** · document/geo/nearest.rs:359–410 and LatLonPoint.java:409–444

**Commits** · `71b85606f`, `59663618e`

- nearest.rs L359 (`crates/lucene-search/src/document/geo/nearest.rs#L359`) · M73676

<a id="onear-near_test"></a>
## Near test

Check tied queue order, zero and corner estimates, validation and empty search. Replacement near 180 checks wrapping and retention of first invalid ID.

Small fixtures do not constrain full-walk memory.

**Compared paths** · document/geo/nearest.rs:416–531 and NearestNeighbor.java Cell and NearestVisitor

**Commits** · `71b85606f`, `0e9a71232`

- nearest.rs L416 (`crates/lucene-search/src/document/geo/nearest.rs#L416`) · M73677, M73678, M73679, M73680, M73681

<a id="onear-point_walk_test"></a>
## Point walk test

Fixed relation and predicate stubs supply candidate, exclusion and error cases. Assertions cover dense, forward, inverse, estimate and existence modes, invalid IDs, grouped writes and transposition.

Synthetic packed data isolates visitor state.

**Compared paths** · document/geo/point_queries/tests.rs:13–161 and SpatialQuery.java:97–132,262–272,599–639

**Commits** · `cf85e49ba`, `363a139b8`

- tests.rs L13 (`crates/lucene-search/src/document/geo/point_queries/tests.rs#L13`) · M73682, M73683, M73684, M73685, M73686

<a id="onear-point_validation_test"></a>
## Point validation test

Check radius and coordinates, dateline membership, unsupported relations, decoded candidate, empty geometry and dimension errors. Bulk set and clear cross a word boundary and decline misalignment.

Static assertions only.

**Compared paths** · document/geo/point_queries/tests.rs:164–256 and LatLonPointDistanceQuery.java:58–70,175–320 and LatLonPoint.java:179–198

**Commits** · `cf85e49ba`, `363a139b8`

- tests.rs L164 (`crates/lucene-search/src/document/geo/point_queries/tests.rs#L164`) · M73687, M73688, M73689, M73690

<a id="onear-point_metadata"></a>
## Point metadata

Read sortable ints at offsets zero and four. Metadata permits absent dimensions. Require two data and index dimensions of four bytes on actual tree. Skip fields without available reader points.

Additional shape guard avoids short buffer decoding. EX207 caveat.

**Compared paths** · document/geo/point_queries.rs:28–98 and LatLonPoint.java:179–198 and LatLonPointDistanceQuery.java:124–138

**Commits** · `71b85606f`, `59663618e`

- point_queries.rs L28 (`crates/lucene-search/src/document/geo/point_queries.rs#L28`) · M73691, M73692, M73693, M73694, M73695, M73696

<a id="onear-point_transpose"></a>
## Point transpose

Exchange inside and outside and preserve crossing.

Constant time shared by disjoint and inverse.

**Compared paths** · document/geo/point_queries.rs:101–107 and SpatialQuery.java:262–272

**Commits** · `71b85606f`

- point_queries.rs L101 (`crates/lucene-search/src/document/geo/point_queries.rs#L101`) · M73697

<a id="onear-point_distance_setup"></a>
## Point distance setup

Reject nonfinite or negative radii and invalid origins. Prepare encoded intervals, axis, sort key and grid at construction. Reject cells and points by bounding box first. Relation error conservatively crosses.

Preparation reused across calls. Java prepares at weighting.

**Compared paths** · document/geo/point_queries.rs:145–240 and LatLonPointDistanceQuery.java:58–115,175–216

**Commits** · `71b85606f`

- point_queries.rs L145 (`crates/lucene-search/src/document/geo/point_queries.rs#L145`) · M73698, M73699, M73700, M73701

<a id="onear-point_forward"></a>
## Point forward

Forward relation. Record accepted IDs or test once per packed run, then set singles, ranges or aligned words. Check bad IDs after intersection.

Bulk callbacks reduce per-ID work.

**Compared paths** · document/geo/point_queries.rs:252–274 and LatLonPointDistanceQuery.java getIntersectVisitor

**Commits** · `71b85606f`, `363a139b8`

- point_queries.rs L252 (`crates/lucene-search/src/document/geo/point_queries.rs#L252`) · M73702, M73703, M73704, M73705, M73706, M73707

<a id="onear-point_inverse"></a>
## Point inverse

Transpose cells and clear rejected singles or runs. Apply range clears or aligned AND NOT. Java tracks reduced iterator cost.

Clearing on one miss assumes one point per document.

**Compared paths** · document/geo/point_queries.rs:287–309 and LatLonPointDistanceQuery.java getInverseIntersectVisitor

**Commits** · `71b85606f`, `363a139b8`

- point_queries.rs L287 (`crates/lucene-search/src/document/geo/point_queries.rs#L287`) · M73708, M73709, M73710, M73711, M73712, M73713

<a id="onear-point_dispatch"></a>
## Point dispatch

Term-free. Compare class, field and exact coordinate and radius bits. Estimate only with full single coverage. Above half use all-set inverse, otherwise forward. Validate IDs and collect live bits at boost.

Matches inverse threshold. Both Rust branches request full bitmaps.

**Compared paths** · document/geo/point_queries.rs:313–375 and LatLonPointDistanceQuery.java:124–170,360–366

**Commits** · `71b85606f`, `4b0c58204`, `0e9a71232`

- point_queries.rs L313 (`crates/lucene-search/src/document/geo/point_queries.rs#L313`) · M73714, M73715, M73716

<a id="onear-point_spatial_contract"></a>
## Point spatial contract

Provide cell, intersection and containment operations. Default within to intersection and validation to success. Disjoint negates intersection and transposes cells. Require candidate for contains and propagate errors.

Shapes can override within.

**Compared paths** · document/geo/point_queries.rs:385–418 and SpatialQuery.java:97–132

**Commits** · `d058d8e2b`, `71b85606f`

- point_queries.rs L385 (`crates/lucene-search/src/document/geo/point_queries.rs#L385`) · M73717, M73718, M73719, M73720, M73721, M73722, M73723

<a id="onear-point_walk_new"></a>
## Point walk new

Create result bitmap except for estimate and existence. Dense and dense containment add exclusions. Reset found, error and bad ID.

Zero, one or two leaf-sized bitmap payloads.

**Compared paths** · document/geo/point_queries.rs:455–476 and SpatialQuery.java visitors

**Commits** · `71b85606f`, `d058d8e2b`

- point_queries.rs L455 (`crates/lucene-search/src/document/geo/point_queries.rs#L455`) · M73724

