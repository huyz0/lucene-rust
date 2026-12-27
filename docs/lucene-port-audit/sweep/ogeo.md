# Geo3D shapes and geographic query factories

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="ogeo-geo3d_conversion"></a>
## Geo3d conversion

Check paired path lengths and coordinates. Path width divides by mean radius times XY scaling, circle by mean alone. Box passes north before south.

Path builds linear point storage. Circle and box have fixed argument counts.

**Compared paths** · document/geo/geo3d.rs:165–227 and Geo3DUtil.java:129–189

**Commits** · `994176abe`

- geo3d.rs L165 (`crates/lucene-search/src/document/geo/geo3d.rs#L165`) · M73565, M73566, M73567

<a id="ogeo-geo3d_identity"></a>
## Geo3d identity

Capture XYZ bounds, expose field and shape, combine wrapping class, field and geometry hashes. Diagnostic rendering distinguishes the default field. Concrete equality uses field and shape.

Aligned Java-style UTF16 and two unknown object estimates cannot measure deep Rust ownership. EX203 covers trait dispatch.

**Compared paths** · document/geo/geo3d.rs:241–337 and PointInGeo3DShapeQuery.java:56–165

**Commits** · `994176abe`, `ec328122e`

- geo3d.rs L241 (`crates/lucene-search/src/document/geo/geo3d.rs#L241`) · M73568, M73569, M73570, M73571, M73572, M73573, M73574, M73575, M73576

<a id="ogeo-geo3d_cells"></a>
## Geo3d cells

Decode floor and ceiling per dimension. A cell enclosing bounds crosses. Rust additionally excludes separated boxes above resolution before area construction. Contains maps inside, overlap and within cross, disjoint outside.

Saves geometry work for disjoint cells. Recorded area errors fail the completed walk. General shape bound precision requires separate geometry review.

**Compared paths** · document/geo/geo3d.rs:357–411 and PointInShapeIntersectVisitor.java:99–163

**Commits** · `994176abe`, `688e584ff`

- geo3d.rs L357 (`crates/lucene-search/src/document/geo/geo3d.rs#L357`) · M73577, M73578

<a id="ogeo-geo3d_visits"></a>
## Geo3d visits

Inside visits set bits directly. Crossing points decode XYZ and gate the exact predicate by rounded bounds. Runs share one predicate and aligned ranges and words update in bulk.

Benefits repeated values. Unaligned words can fall back to scalar visits.

**Compared paths** · document/geo/geo3d.rs:413–454 and PointInShapeIntersectVisitor.java:63–94

**Commits** · `994176abe`, `363a139b8`

- geo3d.rs L413 (`crates/lucene-search/src/document/geo/geo3d.rs#L413`) · M73579, M73580, M73581, M73582, M73583, M73584

<a id="ogeo-geo3d_leaf"></a>
## Geo3d leaf

Term-free field route skips absent points, checks 3 by 4 dimensions, rounds bounds, intersects, checks delayed errors and emits live constant scores.

EX202 covers dense storage before traversal.

**Compared paths** · document/geo/geo3d.rs:458–512 and PointInGeo3DShapeQuery.java:74–115

**Commits** · `994176abe`

- geo3d.rs L458 (`crates/lucene-search/src/document/geo/geo3d.rs#L458`) · M73585, M73586, M73587

<a id="ogeo-geo3d_factories"></a>
## Geo3d factories

Shape wrapper receives distance, box, polygon, large polygon or path conversions on supplied planet.

All share the visitor and boxed equality boundary EX203.

**Compared paths** · document/geo/geo3d.rs:523–604 and Geo3DPoint.java:129–242

**Commits** · `994176abe`

- geo3d.rs L523 (`crates/lucene-search/src/document/geo/geo3d.rs#L523`) · M73588, M73589, M73590, M73591, M73592, M73593

<a id="ogeo-geo3d_sorts"></a>
## Geo3d sorts

Circle and path support ordinary and outside sort. Box and both polygon builders route to outside distance with the supplied planet.

Construction scales with input vertices. Comparator behavior downstream.

**Compared paths** · document/geo/geo3d.rs:617–723 and Geo3DDocValuesField.java:191–373

**Commits** · `994176abe`

- geo3d.rs L617 (`crates/lucene-search/src/document/geo/geo3d.rs#L617`) · M73594, M73595, M73596, M73597, M73598, M73599, M73600

<a id="ogeo-geo3d_test"></a>
## Geo3d test

Closed square fixture, empty polygon and invalid coordinate checks, disjoint polygon membership, rendering and reversed cell error retention.

Read assertions only. Synthetic inverted cell does not establish normal BKD failure.

**Compared paths** · document/geo/geo3d.rs:731–785 and Geo3DUtil.java:74–160

**Commits** · `ec328122e`, `994176abe`

- geo3d.rs L731 (`crates/lucene-search/src/document/geo/geo3d.rs#L731`) · M73601, M73602, M73603

<a id="ogeo-geo_adapters"></a>
## Geo adapters

Wrap argument and geometry errors and render relation labels.

Diagnostic boundary only.

**Compared paths** · document/geo/mod.rs:84–116 and ShapeField.java QueryRelation

**Commits** · `71b85606f`, `d058d8e2b`

- mod.rs L84 (`crates/lucene-search/src/document/geo/mod.rs#L84`) · M73604, M73605, M73606

<a id="ogeo-geo_values"></a>
## Geo values

Cursor reports populated cost. Clear scratch and fetch singleton or full sorted row. Distinguish absent, incompatible and strict sorted-only field routes.

EX198 covers retained capacity and sparse probes.

**Compared paths** · document/geo/mod.rs:128–200 and DocValues.java getSortedNumeric

**Commits** · `b13d57570`, `71b85606f`

- mod.rs L128 (`crates/lucene-search/src/document/geo/mod.rs#L128`) · M73607, M73608, M73609, M73610, M73611

<a id="ogeo-geo_bitmap"></a>
## Geo bitmap

Iterate set bits through live collection. Checked single and range changes retain first bad ID, mapped to corruption. Aligned word updates use OR or AND NOT. Unaligned input declines bulk handling. Bounded reads guard conversion.

Cost scales with covered words. Index conversion fallback alone does not validate negative IDs.

**Compared paths** · document/geo/mod.rs:203–319 and PointValues.java IntersectVisitor

**Commits** · `363a139b8`, `71b85606f`

- mod.rs L203 (`crates/lucene-search/src/document/geo/mod.rs#L203`) · M73612, M73613, M73614, M73615, M73616, M73617, M73618, M73619, M73620

<a id="ogeo-geo_boolean"></a>
## Geo boolean

Match unused clauses ignoring order, require same connective and all children term-free for that shortcut. Collect each child at unit boost then combine bitmaps and apply outer boost once.

EX199 and EX201. Date-line OR has only two children.

**Compared paths** · document/geo/mod.rs:333–397 and LatLonPoint.java:249–263,345–356

**Commits** · `71b85606f`, `4b0c58204`

- mod.rs L333 (`crates/lucene-search/src/document/geo/mod.rs#L333`) · M73621, M73622, M73623, M73624, M73625

<a id="ogeo-geo_must"></a>
## Geo must

Unordered required children and term checks. Reuse cleared scratch and clone first bitmap then intersect. Sum child boosts in double precision before narrowing.

Date-line split has fixed width but temporary space proportional to leaf size.

**Compared paths** · document/geo/mod.rs:413–448 and LatLonShape.java newBoxQuery

**Commits** · `d058d8e2b`, `4b0c58204`

- mod.rs L413 (`crates/lucene-search/src/document/geo/mod.rs#L413`) · M73626, M73627, M73628

<a id="ogeo-geo_index"></a>
## Geo index

Handle excluded extrema and normalize crossing at 180. Encode ceiling lower and floor upper corners and split wrapped boxes. Specialize singleton intersect rectangles and circles. Polygon uses intersects. Contains requires every point and rejects nonpoints. Wrap nonunit distance weight.

EX199–201 and EX204. Constant-score split avoids double scoring.

**Compared paths** · document/geo/mod.rs:459–617 and LatLonPoint.java:232–378

**Commits** · `71b85606f`, `0e9a71232`

- mod.rs L459 (`crates/lucene-search/src/document/geo/mod.rs#L459`) · M73629, M73630, M73631, M73632, M73633, M73634

<a id="ogeo-geo_dv"></a>
## Geo dv

Construct distance sort or slow predicate. Same endpoint handling. Dispatch rectangle intersection to box, circle and polygons through geometry. Nonpoint contains gives no hits.

No BKD pruning implied by these factories.

**Compared paths** · document/geo/mod.rs:633–737 and LatLonDocValuesField.java:159–265

**Commits** · `71b85606f`

- mod.rs L633 (`crates/lucene-search/src/document/geo/mod.rs#L633`) · M73635, M73636, M73637, M73638, M73639

<a id="ogeo-geo_xy"></a>
## Geo xy

Wrap Cartesian rectangle, circle, polygons or supplied geometries in point intersection. Forward origin to XY sort.

Fixed scalar preparation except geometry lists. Sorting costs downstream.

**Compared paths** · document/geo/mod.rs:750–808 and XYPointField.java:161–207 and XYDocValuesField.java:152

**Commits** · `71b85606f`

- mod.rs L750 (`crates/lucene-search/src/document/geo/mod.rs#L750`) · M73640, M73641, M73642, M73643, M73644

