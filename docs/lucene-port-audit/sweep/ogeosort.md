# Sort adapters and document queries

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="ogeosort-ogeosort-3d"></a>
## Ogeosort 3d

Store shared model and shape, create distance state with no initial bounds and a zero update counter. Expose either a cloned custom source or the direct bounded heap search. The latter takes the minimum arc and returns distances scaled by mean radius.

Direct collection holds a document buffer in addition to the queue. Missing points order last.

**Compared paths** · Geo3DPointSortField.java:30–58, Geo3DPointDistanceComparator.java:72–181 and document/geo/sort.rs:568–632,769–816

**Commits** · `994176abe`

- sort.rs L769 (`crates/lucene-search/src/document/geo/sort.rs#L769`) · M73885, M73886, M73887, M73888, M73889

<a id="ogeosort-ogeosort-outside"></a>
## Ogeosort outside

Outside distance shares the model and shape, reports the field in Debug, validates missing order and builds either a direct search or cloned source. Minimum outside arc has no sampled XYZ bounds.

Debug does not encode the complete geometry. The heap and custom keys have different output conventions.

**Compared paths** · Geo3DPointOutsideSortField.java:30–88, Geo3DPointOutsideDistanceComparator.java:75–152 and document/geo/sort.rs:568–632,830–881

**Commits** · `994176abe`

- sort.rs L830 (`crates/lucene-search/src/document/geo/sort.rs#L830`) · M73890, M73891, M73892, M73893, M73894, M73895

<a id="ogeosort-ogeosort-errors"></a>
## Ogeosort errors

Route spatial3d failures through its catch adapter and map to search errors. Accept only positive infinity as missing, formatting invalid numbers with the Java conversion.

Separate the Rust error boundary from Java exception propagation.

**Compared paths** · Geo3DPointSortField.java:54–61, Geo3DPointOutsideSortField.java:54–61 and document/geo/sort.rs:886–898

**Commits** · `5f8374bff`, `71b85606f`

- sort.rs L886 (`crates/lucene-search/src/document/geo/sort.rs#L886`) · M73896, M73897

<a id="ogeosort-ogeosort-source"></a>
## Ogeosort source

Clone custom source and field per comparator. Select a checked leaf implementation for four coordinate models. Compare encoded long keys directly and handle a LatLon paging boundary as metres by converting the new candidate.

The collector owns queue size and reverse order. Mixed key variants fall through as equal. Check paging units at the caller.

**Compared paths** · FieldComparatorSource.java:32, FieldComparator.java:68–110, LatLonPointDistanceComparator.java:185–204 and document/geo/sort.rs:910–969

**Commits** · `994176abe`, `5ccf4761a`, `ad8a0d572`

- sort.rs L910 (`crates/lucene-search/src/document/geo/sort.rs#L910`) · M73898, M73899, M73900, M73901

<a id="ogeosort-ogeosort-column"></a>
## Ogeosort column

Open a live sorted numeric reader or an absent column. On cache admission attempt collect maxDoc plus one offsets and every packed value. Reuse a document buffer, clearing it before live reads or copying one range from the decoded column.

Cache admission and retention are separate decisions. Java resolves sorted numeric values on the leaf.

**Compared paths** · LatLonPointDistanceComparator.java:120–135,185–193, Geo3DPointDistanceComparator.java:142–151 and document/geo/sort.rs:981–1049

**Commits** · `5ccf4761a`

- sort.rs L981 (`crates/lucene-search/src/document/geo/sort.rs#L981`) · M73902, M73903, M73904

<a id="ogeosort-ogeosort-threshold"></a>
## Ogeosort threshold

Encode a checked minimum or positive infinity as a sortable long. Decode the bottom only for numeric keys. The bounded LatLon source updates the distance threshold and checks candidate values against it.

Other custom sources decline this shortcut and let the collector compare a materialized key. Dedicated distance collectors have their own bounds.

**Compared paths** · LatLonPointDistanceComparator.java:116–183, XYPointDistanceComparator.java:102–167, Geo3DPointDistanceComparator.java:92–139 and document/geo/sort.rs:1053–1095

**Commits** · `71b85606f`, `994176abe`, `5ccf4761a`

- sort.rs L1053 (`crates/lucene-search/src/document/geo/sort.rs#L1053`) · M73905, M73906, M73907, M73908

<a id="ogeosort-ogeosort-origins"></a>
## Ogeosort origins

For every packed point and origin compute haversine metres or a planar distance with longitude scaled by the cosine of mean latitude. Convert units, order the cross product, then select min, max, sum, mean or median with an even midpoint. Empty documents return infinity.

OpenSearch extensions exceed the Lucene single-origin minimum contract. Requires nonempty origins. Scratch length scales as values times origins.

**Compared paths** · SloppyMath.java:47–73, LatLonPointDistanceComparator.java:207–227 and document/geo/sort.rs:1133–1196

**Commits** · `c32f54288`, `eb19e13c3`, `e443e4f93`

- sort.rs L1133 (`crates/lucene-search/src/document/geo/sort.rs#L1133`) · M73909, M73910, M73911

<a id="ogeosort-ogeosort-openleaf"></a>
## Ogeosort openleaf

Clone the sort at comparator and leaf creation. Cache the single arc origin and use it directly for a singleton value. Otherwise reuse the aggregate scratch. Compare encoded longs, obtaining a full candidate key for bottom comparison.

Plane or multiple origins bypass this specialization. No direct stock Lucene equivalent for the extra modes.

**Compared paths** · FieldComparatorSource.java:32, FieldComparator.java:95–110, LatLonPointDistanceComparator.java:136–183 and document/geo/sort.rs:1200–1282

**Commits** · `c32f54288`, `5ccf4761a`, `fe1398d96`

- sort.rs L1200 (`crates/lucene-search/src/document/geo/sort.rs#L1200`) · M73912, M73913, M73914, M73915, M73916

<a id="ogeosort-ogeosort-index-fixture"></a>
## Ogeosort index fixture

Create Lucene104 fixtures by committing each supplied group. Pair point and packed doc values at the same coordinates. Reduce complete collected hits to global IDs.

Static fixture review only. No assertion of physical segment count after merges.

**Compared paths** · IndexWriter.java:1500, LatLonPoint.java:115–123, LatLonDocValuesField.java:98–105, IndexSearcher.java:644–652 and document/geo/tests.rs:24–54

**Commits** · `71b85606f`

- tests.rs L24 (`crates/lucene-search/src/document/geo/tests.rs#L24`) · M73917, M73918, M73919

<a id="ogeosort-ogeosort-schema-fixture"></a>
## Ogeosort schema fixture

Exercise incompatible dimensions and field types, missing and unindexed fields, invalid K, nearest point errors, missing distances and singleton numeric feature scoring versus strict sort validation. Binary values exercise reader rejection.

Several checks depend on error text or a Rust schema guard. Fixtures use small indexes.

**Compared paths** · LatLonPoint.java:179–204, XYPointField.java:121–147, LatLonDocValuesField.java:107–121, XYDocValuesField.java:100–113 and document/geo/tests.rs:57–135,407–442

**Commits** · `71b85606f`, `0e9a71232`, `59663618e`

- tests.rs L57 (`crates/lucene-search/src/document/geo/tests.rs#L57`) · M73920, M73925

<a id="ogeosort-ogeosort-relations-fixture"></a>
## Ogeosort relations fixture

Compare dense single-valued radius and box results with explicit predicates. Compare two multivalued groups with missing fields against slow geometry doc values, including within, disjoint, intersects and contains, then inspect top distances and comparator sources.

Fixture intent covers inverse and dense paths. Assertions concern results and do not instrument path selection.

**Compared paths** · LatLonPointDistanceQuery.java:123–187, SpatialQuery.java:150–206, LatLonDocValuesField.java:248–276 and document/geo/tests.rs:140–313

**Commits** · `71b85606f`

- tests.rs L140 (`crates/lucene-search/src/document/geo/tests.rs#L140`) · M73921, M73922

<a id="ogeosort-ogeosort-factories-fixture"></a>
## Ogeosort factories fixture

Review degenerate pole and dateline boxes, geometry specialization, feature boosts, invalid coordinates, radii and relations. A 100-point XY diagonal checks the box oracle against slow values and probes nearest and remote sort origins.

Factory cases partly inspect Debug output. The XY distance checks only constrain selected positions.

**Compared paths** · LatLonPoint.java:220–375, LatLonDocValuesField.java:158–263, XYPointField.java:160–212, XYDocValuesField.java:151–219 and document/geo/tests.rs:316–404

**Commits** · `71b85606f`

- tests.rs L316 (`crates/lucene-search/src/document/geo/tests.rs#L316`) · M73923, M73924

<a id="ogeosort-ogeosort-3d-fixture"></a>
## Ogeosort 3d fixture

Construct two WGS84 points and one missing document. Verify a radius cutoff, wrong dimensions, then ascending packed custom keys for inside and outside distance.

Orders do not assert exact output units or paging behavior.

**Compared paths** · Geo3DPoint.java:122–137, Geo3DPointDistanceComparator.java:142–181, Geo3DPointOutsideDistanceComparator.java:112–151 and document/geo/tests.rs:445–492

**Commits** · `994176abe`, `5f8374bff`

- tests.rs L445 (`crates/lucene-search/src/document/geo/tests.rs#L445`) · M73926

<a id="ogeosort-ogeosort-tree-fixture"></a>
## Ogeosort tree fixture

Exercise two segments, direct radius hits, DocumentClause key identity, outer Boolean boost, live-mask filtering, absent hits and a missing reader error.

The boosted wrapper is a Boolean tree node outside the document adapter.

**Compared paths** · BoostQuery.java:121–123, Weight.java:293–316, LatLonPointDistanceQuery.java:123–173 and document/geo/tests.rs:498–562

**Commits** · `b0b8da1d5`

- tests.rs L498 (`crates/lucene-search/src/document/geo/tests.rs#L498`) · M73927

<a id="ogeosort-ogeosort-equality-fixture"></a>
## Ogeosort equality fixture

Check symmetry on paired point boxes, dateline, distance, polygon, geometry relation, conjunction multiplicity, doc values, XY types, empty queries, boosts and boxed equality. Include address-sensitive existence comparisons.

Assertions characterize these Rust examples only. Concrete equality and trait-object equality use different dispatch.

**Compared paths** · SpatialQuery.java:247–255, LatLonPointDistanceQuery.java:358–369, FieldExistsQuery.java:102–104, BoostQuery.java:57–64 and document/geo/tests.rs:565–665

**Commits** · `4b0c58204`

- tests.rs L565 (`crates/lucene-search/src/document/geo/tests.rs#L565`) · M73928

<a id="ogeosort-ogeosort-identity"></a>
## Ogeosort identity

Use a blanket Any conversion and reference downcast to perform the runtime type test. The default compares data addresses and the dynamic equality operator calls the virtual method.

Structural comparison is supplied separately by individual implementations.

**Compared paths** · Query.java:107–127 and document/mod.rs:80–92,210–212,237–239

**Commits** · `4b0c58204`

- mod.rs L80 (`crates/lucene-search/src/document/mod.rs#L80`) · M73929, M73930, M73931, M73945, M73947

<a id="ogeosort-ogeosort-verify"></a>
## Ogeosort verify

Expose a leaf-bound fallible predicate for increasing candidate IDs. The query opts out by default. The execution adapter chooses between an approximation plus predicate and full leaf scoring.

These are contract and selection methods. Actual candidate enumeration lives in the scorer tree.

**Compared paths** · TwoPhaseIterator.java:66–102, Weight.java:303–316 and document/mod.rs:98–112

**Commits** · `daf328d9e`

- mod.rs L98 (`crates/lucene-search/src/document/mod.rs#L98`) · M73932, M73933

<a id="ogeosort-ogeosort-planning"></a>
## Ogeosort planning

Default to allowing term dependencies, no field constraint, no replacement and no required searcher rewrite. These flags let Rust route termless segments and reader-dependent clauses.

Java encodes field checks in visit and detects stable rewrites by reference.

**Compared paths** · Query.java:67–93, IndexSearcher.java:883–898 and document/mod.rs:117–140

**Commits** · `00ede6fac`, `ec328122e`, `5d9edc366`, `6c7a227de`

- mod.rs L117 (`crates/lucene-search/src/document/mod.rs#L117`) · M73934, M73935, M73936, M73937

<a id="ogeosort-ogeosort-filter"></a>
## Ogeosort filter

A leaf callback emits ordered local live IDs and scores at the supplied boost. With no filter delegate directly. Otherwise a collector wrapper tests bitmap membership before forwarding each pair.

The default still scores candidates before the filter. Approximate implementations can override it.

**Compared paths** · Weight.java:252–316, IndexSearcher.java:837–874 and document/mod.rs:144–170,229–233

**Commits** · `5d9edc366`, `2394df213`

- mod.rs L144 (`crates/lucene-search/src/document/mod.rs#L144`) · M73938, M73939, M73946

<a id="ogeosort-ogeosort-routing"></a>
## Ogeosort routing

The default scores the current leaf, has no similarity term, requires no early deletion mask, does not treat an absent filter scorer as an empty result and advertises the incoming boost as constant score.

These are Rust dispatch defaults across query families. Specialized queries must opt into other semantics.

**Compared paths** · Weight.java:129–170, MatchAllDocsQuery.java:39–50 and document/mod.rs:174–206

**Commits** · `2394df213`, `0f6838bae`, `95a02e19d`

- mod.rs L174 (`crates/lucene-search/src/document/mod.rs#L174`) · M73940, M73941, M73942, M73943, M73944

<a id="ogeosort-ogeosort-allhits"></a>
## Ogeosort allhits

Iterate owned replacements until the query returns None. Reuse the final query across ordered leaves, add document bases through the leaf collector and append every ID and score.

Storage scales with returned hits. The convenience collector requests all results without top K pruning.

**Compared paths** · IndexSearcher.java:644–652,837–892 and document/mod.rs:243–258,291–311

**Commits** · `5d9edc366`

- mod.rs L243 (`crates/lucene-search/src/document/mod.rs#L243`) · M73948, M73950, M73951

<a id="ogeosort-ogeosort-boost-definition"></a>
## Ogeosort boost definition

Store a boxed child and scalar directly. Compare child values and boost bits. Delegate term and rewrite flags and wrap any child replacement with the same scalar.

Java also validates boost and simplifies unit, nested, empty and zero cases in its query path.

**Compared paths** · BoostQuery.java:38–44,57–100 and document/mod.rs:323–337,347–357

**Commits** · `5d9edc366`, `00ede6fac`, `4b0c58204`, `6c7a227de`

- mod.rs L323 (`crates/lucene-search/src/document/mod.rs#L323`) · M73952, M73953, M73954, M73957, M73958

<a id="ogeosort-ogeosort-boost-scores"></a>
## Ogeosort boost scores

Delegate the constant flag to the child. Pass the product of outer and local factors to similarity-term construction or direct scoring.

The tree adapter decides whether to retain individual scores. Direct collection and tree materialization are distinct consumers.

**Compared paths** · BoostQuery.java:121–123, MatchAllDocsQuery.java:39–49 and document/mod.rs:339–345,359–366

**Commits** · `5d9edc366`, `2394df213`

- mod.rs L339 (`crates/lucene-search/src/document/mod.rs#L339`) · M73955, M73956, M73959

<a id="ogeosort-ogeosort-empty-all"></a>
## Ogeosort empty all

The empty query uses class identity and completes without calls. The all-documents query obtains maxDoc and forwards each live ID at the requested score.

Java can expose an all-documents scorer or a direct count. Rust direct execution enumerates the leaf.

**Compared paths** · MatchNoDocsQuery.java:55–93, MatchAllDocsQuery.java:39–70 and document/mod.rs:375–405

**Commits** · `4b0c58204`, `5d9edc366`

- mod.rs L375 (`crates/lucene-search/src/document/mod.rs#L375`) · M73960, M73961, M73962

<a id="ogeosort-ogeosort-exists"></a>
## Ogeosort exists

Dispatch reader existence data to no results, a full live scan or an ID scan testing a membership bit before the live mask and collector. The latter two loops span maxDoc.

Java selects a populated iterator by field metadata. Reader construction of the Rust representation occurs before collection.

**Compared paths** · FieldExistsQuery.java:115–157,169–216, directory_reader.rs:2273–2386 and document/mod.rs:416–439

**Commits** · `5d9edc366`

- mod.rs L416 (`crates/lucene-search/src/document/mod.rs#L416`) · M73963

<a id="ogeosort-ogeosort-reader"></a>
## Ogeosort reader

Require an attached reader or return a query error. Search its field list until a name matches and return an optional borrowed descriptor.

Rust work scales with the position in the field array, while Java looks up by name in a map.

**Compared paths** · FieldInfos.java:330–332, FieldExistsQuery.java:169–176 and document/mod.rs:443–455

**Commits** · `5d9edc366`, `c03e0ac35`, `df6ad5a8a`

- mod.rs L443 (`crates/lucene-search/src/document/mod.rs#L443`) · M73964, M73965

