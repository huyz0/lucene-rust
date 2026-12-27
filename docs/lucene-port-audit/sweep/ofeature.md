# Feature scoring, geo distance, geometry and 3D conversions

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="ofeature-feature_math"></a>
## Feature math

Decode feature frequency, then scale linearly, use log with float sum, saturation as one minus pivot fraction or double sigmoid powers. Unbound pivot errors mapped to document error, sim adapter falls back to zero but normal binding excludes missing pivot.

Per-frequency work. See EX197 for sigmoid.

**Compared paths** · document/feature.rs:23–76 and FeatureField.java LinearFunction, LogFunction, SaturationFunction, SigmoidFunction

**Commits** · `5d9edc366`, `2394df213`

- feature.rs L23 (`crates/lucene-search/src/document/feature.rs#L23`) · M73489, M73490, M73491

<a id="ofeature-feature_visit"></a>
## Feature visit

Resolve feature term and choose docs only or frequencies without impacts. Loop lazy postings with live mask or consume singleton arrays when no doc input. Java scored weight uses impact-aware term scorer.

The standalone loop reads all live postings. Integrated sim-term route differs.

**Compared paths** · document/feature.rs:80–127 and FeatureQuery.java:86–89,121–142

**Commits** · `774c47c43`, `5d9edc366`

- feature.rs L80 (`crates/lucene-search/src/document/feature.rs#L80`) · M73492, M73493

<a id="ofeature-feature_bind"></a>
## Feature bind

For saturation without pivot sum doc and total frequencies across leaves. Return one when absent else decode float average after double division. Replace query only when needed and expose bound scorer as variable-score term.

One metadata lookup per leaf for automatic pivot. Explicit pivot avoids pass.

**Compared paths** · document/feature.rs:139–214 and FeatureField.java:726–737, FeatureQuery.java:54–59

**Commits** · `5d9edc366`, `2394df213`, `6c7a227de`

- feature.rs L139 (`crates/lucene-search/src/document/feature.rs#L139`) · M73494, M73495, M73496, M73497, M73498, M73499

<a id="ofeature-feature_collect"></a>
## Feature collect

Standalone query delegates postings and sends function score or zero when scores unnecessary.

Avoids computing feature function for count-only collection.

**Compared paths** · document/feature.rs:218–240 and FeatureQuery.java:86–89,135–137

**Commits** · `5d9edc366`, `774c47c43`

- feature.rs L218 (`crates/lucene-search/src/document/feature.rs#L218`) · M73500

<a id="ofeature-feature_sort"></a>
## Feature sort

Reject missing override. Obtain every hit then walk leaves by doc base, assign feature value, sort descending with doc tie break and truncate.

Java comparator slots bounded by requested hits. EX195.

**Compared paths** · document/feature.rs:252–293 and FeatureSortField.java:48–53,97–133

**Commits** · `5d9edc366`

- feature.rs L252 (`crates/lucene-search/src/document/feature.rs#L252`) · M73501, M73502, M73503, M73504

<a id="ofeature-feature_values"></a>
## Feature values

Independent of score. Bind owned pairs or empty, walk monotonically to exact doc, decode frequency and use zero when absent for sort.

Java advances postings directly. EX196.

**Compared paths** · document/feature.rs:305–376 and FeatureDoubleValuesSource.java:62–71,111–121

**Commits** · `5d9edc366`

- feature.rs L305 (`crates/lucene-search/src/document/feature.rs#L305`) · M73505, M73506, M73507, M73508, M73509, M73510

<a id="ofeature-feature_factory"></a>
## Feature factory

Check positive bounded weights, finite log scale at least one and positive finite pivot and exponent. Wrap nonunit weights. Automatic saturation defers pivot. Expose sort and double source constructors.

Rust explicitly rejects NaN weight at factory. Java may reject at boost construction.

**Compared paths** · document/feature.rs:383–503 and FeatureField.java:590–710,755–769

**Commits** · `5d9edc366`

- feature.rs L383 (`crates/lucene-search/src/document/feature.rs#L383`) · M73511, M73512, M73513, M73514, M73515, M73516, M73517, M73518, M73519, M73520

<a id="ofeature-geo_distance_math"></a>
## Geo distance math

Validate coordinates and positive pivot. Choose first minimum haversine key and compute distance score. Binary search prior radius until one-metre interval remains, preserving score equality.

Linear comparisons in point count. Same score precision boundary as Java.

**Compared paths** · document/geo/distance_feature.rs:44–116 and LatLonPointDistanceFeatureQuery.java:54–77,145–171,279–307

**Commits** · `71b85606f`, `b13d57570`

- distance_feature.rs L44 (`crates/lucene-search/src/document/geo/distance_feature.rs#L44`) · M73521, M73522, M73523, M73524, M73525

<a id="ofeature-geo_distance_cells"></a>
## Geo distance cells

Classify integer latitude and longitude cells including split longitude around date line. Filter crossing points individually and exclude consumed IDs. Grow modeled builder cost.

Bounding rectangle can admit extra candidates. Final score computes actual distance.

**Compared paths** · document/geo/distance_feature.rs:142–203 and LatLonPointDistanceFeatureQuery.java:382–460

**Commits** · `71b85606f`, `4d57dbe00`

- distance_feature.rs L142 (`crates/lucene-search/src/document/geo/distance_feature.rs#L142`) · M73526, M73527, M73528, M73529, M73530

<a id="ofeature-geo_distance_leaf"></a>
## Geo distance leaf

Check point shape and sorted numeric input. Sample threshold after 256 updates at 32-call intervals. Replace candidate list when estimate below one eighth of lesser cost. Recheck live docs and nearest encoded value.

EX189 for initial sparse walk. Sorted vector stores qualifying point IDs before deduplication.

**Compared paths** · document/geo/distance_feature.rs:207–362 and LatLonPointDistanceFeatureQuery.java:211–228,351–471

**Commits** · `71b85606f`, `59663618e`, `b13d57570`

- distance_feature.rs L207 (`crates/lucene-search/src/document/geo/distance_feature.rs#L207`) · M73531, M73532, M73533

<a id="ofeature-geo_distance_tests"></a>
## Geo distance tests

Fixtures check invalid coordinates and pivot, score endpoints and radius, closest value order and date-line comparisons for cells and individual points.

Source assertions only.

**Compared paths** · document/geo/distance_feature.rs:371–452 and LatLonPointDistanceFeatureQuery.java:279–307,401–451

**Commits** · `71b85606f`

- distance_feature.rs L371 (`crates/lucene-search/src/document/geo/distance_feature.rs#L371`) · M73534, M73535

<a id="ofeature-geo_dv_scan"></a>
## Geo dv scan

Open sorted numeric values, iterate live document IDs, load all values into reused buffer and apply predicate only when nonempty.

Java uses populated IDs as approximation. EX198.

**Compared paths** · document/geo/doc_values.rs:21–50 and LatLonDocValuesBoxQuery.java:116–157

**Commits** · `71b85606f`, `688e584ff`

- doc_values.rs L21 (`crates/lucene-search/src/document/geo/doc_values.rs#L21`) · M73536, M73537

<a id="ofeature-geo_dv_box"></a>
## Geo dv box

Validate and round lower bounds up and upper bounds down. Compare latitude then ordinary or wrapped longitude. Any matching value qualifies. No term input and equality compares encoded query.

Predicate can exit on first success after values are loaded.

**Compared paths** · document/geo/doc_values.rs:72–126 and LatLonDocValuesBoxQuery.java

**Commits** · `71b85606f`, `4b0c58204`

- doc_values.rs L72 (`crates/lucene-search/src/document/geo/doc_values.rs#L72`) · M73538, M73539, M73540, M73541, M73542

<a id="ofeature-geo_dv_relation"></a>
## Geo dv relation

Reject lines for within and non-points for contains. Share predicate or per-geometry components. Intersects uses any, within all, disjoint none. Contains rejects NotWithin and requires a candidate. Debug names state variant, equality uses field, relation and geometries.

Containment may compare every point against every component. Rust prepares this state once.

**Compared paths** · document/geo/doc_values.rs:149–261 and LatLonDocValuesQuery.java:102–107,175–271

**Commits** · `71b85606f`, `4b0c58204`, `688e584ff`

- doc_values.rs L149 (`crates/lucene-search/src/document/geo/doc_values.rs#L149`) · M73543, M73544, M73545, M73546, M73547, M73548

<a id="ofeature-geo_xy"></a>
## Geo xy

Require nonempty geometries, prepare shared planar component and compare field and input geometries for equality. Decode upper and lower coordinate halves and accept any contained point without terms.

Same scan helper as box queries.

**Compared paths** · document/geo/doc_values.rs:279–314 and XYDocValuesPointInGeometryQuery.java

**Commits** · `71b85606f`, `4b0c58204`

- doc_values.rs L279 (`crates/lucene-search/src/document/geo/doc_values.rs#L279`) · M73549, M73550, M73551, M73552

<a id="ofeature-geo_dv_tests"></a>
## Geo dv tests

Fixtures cover split longitude, invalid coordinates, mixed values across relations, decoded exact point containment, unsupported shapes and empty XY geometry.

No sparse access assertion.

**Compared paths** · document/geo/doc_values.rs:324–372 and LatLonDocValuesQuery.java, LatLonDocValuesBoxQuery.java

**Commits** · `71b85606f`

- doc_values.rs L324 (`crates/lucene-search/src/document/geo/doc_values.rs#L324`) · M73553, M73554

<a id="ofeature-geo3d_bounds"></a>
## Geo3d bounds

Map geometry failures into query errors. Clamp encoded extrema to planet limits. Otherwise scale floor and take predecessor of next boundary for ceiling. Validate degrees before radian conversion.

Constant work per coordinate.

**Compared paths** · document/geo/geo3d.rs:43–76 and Geo3DUtil.java:42–63

**Commits** · `994176abe`, `5f8374bff`

- geo3d.rs L43 (`crates/lucene-search/src/document/geo/geo3d.rs#L43`) · M73555, M73556, M73557, M73558, M73559

<a id="ofeature-geo3d_polygon"></a>
## Geo3d polygon

Reverse rings excluding repeated endpoint. Recursively build holes, ignore degenerate components and return empty composite for degenerate singleton. Large polygons use nested descriptions before factory call. Reject empty inputs.

Linear vertex conversion before factory. Temporary trees depend on ring and hole counts.

**Compared paths** · document/geo/geo3d.rs:80–158 and Geo3DUtil.java:71–122,197–226

**Commits** · `994176abe`, `5f8374bff`

- geo3d.rs L80 (`crates/lucene-search/src/document/geo/geo3d.rs#L80`) · M73560, M73561, M73562, M73563, M73564

