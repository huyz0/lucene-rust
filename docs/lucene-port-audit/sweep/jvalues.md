# Query-backed rescore, explanations and field comparators

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="jvalues-query-source"></a>
## Query source

Java retains a query for equality, hash and description and rejects value access until weight rewrite. Rust retains original and rewritten clauses plus a Boolean form. It needs a searcher and declines incoming scores and cacheability.

Copying large trees raises setup cost. Trait objects lack the same general structural hash API.

**Compared paths** · DoubleValuesSource.java:659–700 and values_source.rs:703,755–768,828–849

**Commits** · `b50ad70cb`, `951494268`

- DoubleValuesSource.java L659 (`java/core/src/java/org/apache/lucene/search/DoubleValuesSource.java#L659`) · M19944, M19945, M19946, M19947, M19948, M19949, M19950, M19951

<a id="jvalues-bound-query-values"></a>
## Bound query values

Java advances a scorer or its approximation and caches two-phase answers until movement. Rust WeightScores mirrors this and widens the score. Missing scorers return empty values. Searcher-only contexts can instead collect and unzip all hits.

The execution-leaf path is incremental. Searcher-only costs scale with all inner hits even for one value. See EX92.

**Compared paths** · DoubleValuesSource.java:707–744 and values_source.rs:703–755,799–825

**Commits** · `951494268`, `b50ad70cb`

- DoubleValuesSource.java L707 (`java/core/src/java/org/apache/lucene/search/DoubleValuesSource.java#L707`) · M19952, M19953, M19954, M19955

<a id="jvalues-weight-metadata"></a>
## Weight metadata

Java delegates explanation to the bound weight, declines caching and incoming scores and uses weight identity. Rust uses leaf statistics or the searcher with global id. Description uses the original clause.

Weight equality has no direct general trait-object counterpart. Explanation requires a usable context.

**Compared paths** · DoubleValuesSource.java:746–783 and values_source.rs:755–797

**Commits** · `951494268`, `b50ad70cb`

- DoubleValuesSource.java L746 (`java/core/src/java/org/apache/lucene/search/DoubleValuesSource.java#L746`) · M19956, M19957, M19958, M19959, M19960, M19961, M19962

<a id="jvalues-values-rescore"></a>
## Values rescore

Both sort ids, combine with presence and zero for missing, select N and order survivors. Java requests values per hit. Rust takes a closure, computes local ids and reuses a source over increasing runs per leaf. Capable sources fill 512 at once.

Linear local-id storage buys fewer opens. Duplicate ids split runs. Source setup can dominate.

**Compared paths** · DoubleValuesSourceRescorer.java:30–86 and rescorer.rs:91–101,235–305

**Commits** · `b50ad70cb`, `eafb02994`

- DoubleValuesSourceRescorer.java L30 (`java/core/src/java/org/apache/lucene/search/DoubleValuesSourceRescorer.java#L30`) · M19963, M19964, M19965

<a id="jvalues-rescore-explanation"></a>
## Rescore explanation

Both locate the leaf, reject invalid ids, explain without incoming scores, preserve presence and combine. Rust clones subtrees and renders a source description.

Labels can differ from Java class names. Cloning scales with tree size.

**Compared paths** · DoubleValuesSourceRescorer.java:88–130 and rescorer.rs:307–351

**Commits** · `b50ad70cb`

- DoubleValuesSourceRescorer.java L88 (`java/core/src/java/org/apache/lucene/search/DoubleValuesSourceRescorer.java#L88`) · M19966

<a id="jvalues-explanation-nodes"></a>
## Explanation nodes

Java validates children, copies details and returns fresh arrays. Rust owns a child vector and exposes fields. Both distinguish zero matches from no-match. Rust retains optional long and double payloads beside the float projection.

Borrowing avoids a new details array. Use typed helpers for full precision. Owned nodes can be mutated.

**Compared paths** · Explanation.java:36–92,99–101 and explain.rs:67–84,247–333

**Commits** · `af844b272`, `951494268`, `eb76a889c`

- Explanation.java L36 (`java/core/src/java/org/apache/lucene/search/Explanation.java#L36`) · M19990, M19991, M19992, M19993, M19994, M19995, M19996, M19997, M19999

<a id="jvalues-explanation-format"></a>
## Explanation format

Both recursively emit two spaces per level and one line per node. Rust passes one formatter down. Java appends child strings at each parent. Java equality and hash traverse details. Rust derives PartialEq over fields.

Deep chains repeat string copies in Java. Both recurse and emit depth-dependent indentation. Primitive float equality differs from boxed equality for NaNs and signed zero.

**Compared paths** · Explanation.java:94–96,104–139 and explain.rs:66,289–308,335–363

**Commits** · `af844b272`, `951494268`, `bd10e7071`

- Explanation.java L94 (`java/core/src/java/org/apache/lucene/search/Explanation.java#L94`) · M19998, M20000, M20001, M20002, M20003

<a id="jvalues-explicit-vector"></a>
## Explicit vector

Both validate traversal versus result threshold, track the maximum seen, use the lesser of traversal bound and maximum for competition and append every passing pair. Rust transfers the vector and early flag directly. Java constructs TopDocs with visited count and relation.

Storage grows with passes, independent of the collector’s nominal k=1. Rust also checks a stop signal and saturates the visit counter.

**Compared paths** · ExplicitVectorSimilarityCollector.java:43–85 and knn_collectors.rs:105–187

**Commits** · `aca8c648f`, `774c47c43`

- ExplicitVectorSimilarityCollector.java L43 (`java/core/src/java/org/apache/lucene/search/ExplicitVectorSimilarityCollector.java#L43`) · M20004, M20005, M20006, M20007, M20008

<a id="jvalues-comparator-contract"></a>
## Comparator contract

Java defines slot comparison, paging boundary, retrieval and leaf binding with default null-first order and optional single-sort and skip controls. Rust specializes slot storage, delegates custom comparison and configures these controls in the collector.

Natural object order is not universal across custom keys. Missing policies and direction must survive merging.

**Compared paths** · FieldComparator.java:68–132 and top_field.rs:168–226,967–1036,1222,1305

**Commits** · `1b22f4b95`, `5ccf4761a`

- FieldComparator.java L68 (`java/core/src/java/org/apache/lucene/search/FieldComparator.java#L68`) · M20009, M20010, M20011, M20012, M20013, M20014, M20015

<a id="jvalues-score-slots"></a>
## Score slots

Java stores K floats with reversed Float.compare for slot ordering and compares candidates to bottom. Rust stores negated sortable integer encodings widened to i64 and uses the common slot machinery. Leaf state supplies a cached score.

O(K) slots in both. Rust trades wider score keys for uniform comparison. Consumer scores are expected to be valid.

**Compared paths** · FieldComparator.java:148–178 and top_field.rs:892,1016,4062–4148,4176–4248

**Commits** · `1ee67dcd9`, `4769ffd88`

- FieldComparator.java L148 (`java/core/src/java/org/apache/lucene/search/FieldComparator.java#L148`) · M20016, M20017, M20018, M20019, M20020, M20021

<a id="jvalues-score-boundaries"></a>
## Score boundaries

Paging stores the top float in Java and binds a scorer. Rust converts cursor bits to the same internal order as slots, obtains scores through leaf context and reverses encoding at output. Merge reuses score order.

Equal scores still require consistent document tie order, especially with sliced collection.

**Compared paths** · FieldComparator.java:180–201 and top_field.rs:1311,1379,4083,5154

**Commits** · `1ee67dcd9`, `db6423472`

- FieldComparator.java L180 (`java/core/src/java/org/apache/lucene/search/FieldComparator.java#L180`) · M20022, M20023, M20024, M20025

