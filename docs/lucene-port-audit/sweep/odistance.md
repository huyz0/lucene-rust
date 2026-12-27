# Long distance, document ranges and keyword queries

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="odistance-distance_bound"></a>
## Distance bound

Keep prior radius if competitive else binary search last passing distance using unsigned midpoint.

At most 63 steps.

**Compared paths** · document/distance_feature.rs:89–103 and LongDistanceFeatureQuery.java:274–293

**Commits** · `5d9edc366`, `4d57dbe00`

- distance_feature.rs L89 (`crates/lucene-search/src/document/distance_feature.rs#L89`) · M73405

<a id="odistance-distance_cells"></a>
## Distance cells

Intersect inclusive sortable longs. Ignore consumed docs. Inside cells forward IDs, crossing cells filter. Track additions and capacity.

Rust appends before sorting. Java builder can switch to bitmap.

**Compared paths** · document/distance_feature.rs:132–169 and LongDistanceFeatureQuery.java:381–448

**Commits** · `5d9edc366`, `4d57dbe00`

- distance_feature.rs L132 (`crates/lucene-search/src/document/distance_feature.rs#L132`) · M73406, M73407, M73408, M73409, M73410

<a id="odistance-distance_cost"></a>
## Distance cost

Model capacity through maxDoc shifted seven. Grow or append buffers based on spare space. Promotion cost starts with used lengths and adds requested counts. Sparse cost uses distinct IDs.

Models cost only. Promotion does not change actual storage.

**Compared paths** · document/distance_feature.rs:188–260 and DocIdSetBuilder.java:187,220–229,249–317

**Commits** · `4d57dbe00`

- distance_feature.rs L188 (`crates/lucene-search/src/document/distance_feature.rs#L188`) · M73411, M73412, M73413, M73414, M73415, M73416, M73417

<a id="odistance-distance_schedule"></a>
## Distance schedule

After 256 calls halve bounded interval on success. Double after fourth failure and reset count.

Same adaptive policy.

**Compared paths** · document/distance_feature.rs:275–291 and LongDistanceFeatureQuery.java:464–480

**Commits** · `4d57dbe00`

- distance_feature.rs L275 (`crates/lucene-search/src/document/distance_feature.rs#L275`) · M73418

<a id="odistance-distance_leaf"></a>
## Distance leaf

Variable score without terms. Require points and values. Shrink on rising floor, clamp overflow and replace candidates below one eighth of lower cost. Filter live docs and score nearest value.

Java starts with populated values. See EX189.

**Compared paths** · document/distance_feature.rs:295–477 and LongDistanceFeatureQuery.java:203–258,297–360,450–462

**Commits** · `5d9edc366`, `4d57dbe00`, `b13d57570`

- distance_feature.rs L295 (`crates/lucene-search/src/document/distance_feature.rs#L295`) · M73419, M73420, M73421

<a id="odistance-distance_tests"></a>
## Distance tests

Fixtures cover upper tie despite lower-tie prose, overflow, pivot, binary search, interval, visitor bounds, sparse capacity and promotion cost.

No sparse probe bound asserted.

**Compared paths** · document/distance_feature.rs:485–578 and LongDistanceFeatureQuery.java:131–154, DocIdSetBuilder.java:220–317

**Commits** · `4d57dbe00`, `5d9edc366`

- distance_feature.rs L485 (`crates/lucene-search/src/document/distance_feature.rs#L485`) · M73422, M73423

<a id="odistance-column_bind"></a>
## Column bind

Map field and store errors. Select numeric or sorted numeric metadata by field, count populated docs, recognize singletons by absent addresses, clear output before each read and request skipper separately.

Missing type treated as absent. Multi-value helper extends from an owned temporary.

**Compared paths** · document/doc_values_queries.rs:39–132 and DocValues.java getSortedNumeric

**Commits** · `5d9edc366`, `00ede6fac`

- doc_values_queries.rs L39 (`crates/lucene-search/src/document/doc_values_queries.rs#L39`) · M73424, M73425, M73426, M73427, M73428, M73429, M73430, M73431, M73432

<a id="odistance-sort_eligibility"></a>
## Sort eligibility

Require all docs populated, first sort field matching and no block structure before assuming monotone column.

Avoids inferring order for children sorted by parent.

**Compared paths** · document/doc_values_queries.rs:142–166 and SortedNumericDocValuesRangeQuery.java:230–254

**Commits** · `539a5dcf3`, `5d9edc366`

- doc_values_queries.rs L142 (`crates/lucene-search/src/document/doc_values_queries.rs#L142`) · M73433

<a id="odistance-numeric_range"></a>
## Numeric range

Own inclusive endpoints. Full domain rewrites to existence and inverted range to no hits. Use skipper extrema to reject or cover leaf, sorted singleton shortcut or buffered scan of possible blocks. Check competitive saturation.

Full-domain rewrite can need terms. Skipper can save decoding. See EX191 for multi-value buffering.

**Compared paths** · document/doc_values_queries.rs:179–300 and SortedNumericDocValuesRangeQuery.java:123–226

**Commits** · `5d9edc366`, `d728362f5`

- doc_values_queries.rs L179 (`crates/lucene-search/src/document/doc_values_queries.rs#L179`) · M73434, M73435, M73436, M73437

<a id="odistance-range_decode"></a>
## Range decode

Numeric and ordinal readers share single and multi variants. Decode inclusive values or first sorted value reaching lower bound. Exhaustive collectors replay live hits. Others pass gaps and runs through bulk policy.

Single windows cap at 4096. Multi windows extend to input end. EX191.

**Compared paths** · document/doc_values_queries.rs:324–438 and DocValuesRangeIterator.java:70–127

**Commits** · `d728362f5`

- doc_values_queries.rs L324 (`crates/lucene-search/src/document/doc_values_queries.rs#L324`) · M73438, M73439, M73440, M73441, M73442, M73443

<a id="odistance-range_advance"></a>
## Range advance

Start no earlier than retained cursor and requested start then scan until passing value or exhaustion.

Linear in examined boundary docs.

**Compared paths** · document/doc_values_queries.rs:445–462 and SortedNumericDocValuesRangeQuery.java:198–226

**Commits** · `5d9edc366`

- doc_values_queries.rs L445 (`crates/lucene-search/src/document/doc_values_queries.rs#L445`) · M73444

<a id="odistance-long_table"></a>
## Long table

Power of two from 1.5 times input. XOR halves as Java long hash and probe linearly. Track signed minimum separately as sentinel. Count unique entries, iterate sentinel then occupied slots and cache sorted extrema.

Capacity follows input including duplicates. Expected constant membership with well distributed hashes.

**Compared paths** · document/doc_values_queries.rs:481–562 and DocValuesLongHashSet.java:46–112

**Commits** · `5d9edc366`

- doc_values_queries.rs L481 (`crates/lucene-search/src/document/doc_values_queries.rs#L481`) · M73445, M73446, M73447, M73448, M73449, M73450

<a id="odistance-long_set"></a>
## Long set

Sort keys, build table, rewrite empty to no hits. Scan populated values in order using bounds then membership. Respect bulk stop and live-doc policy.

Full doc loop before presence filter. See EX192.

**Compared paths** · document/doc_values_queries.rs:574–646 and SortedNumericDocValuesSetQuery.java:85–155

**Commits** · `5d9edc366`, `4d140fcda`

- doc_values_queries.rs L574 (`crates/lucene-search/src/document/doc_values_queries.rs#L574`) · M73451, M73452, M73453, M73454

<a id="odistance-ordinal_bind"></a>
## Ordinal bind

Adapt sorted, singleton sorted-set and multiple ordinals to dictionary, populated count and value access. Reject unrelated declared types. Open dictionary per lookup and return ordinal or encoded insertion position.

Temporary multi-value arrays. Each independent lookup starts a new dictionary cursor.

**Compared paths** · document/doc_values_queries.rs:658–719 and DocValues.java getSortedSet, SortedSetDocValuesRangeQuery.java:246–277

**Commits** · `5d9edc366`, `00ede6fac`

- doc_values_queries.rs L658 (`crates/lucene-search/src/document/doc_values_queries.rs#L658`) · M73455, M73456, M73457, M73458, M73459

<a id="odistance-ordinal_range"></a>
## Ordinal range

Normalize unbounded flags. Translate misses via insertion point, adjust exact exclusive bounds, rewrite two open ends to existence. Use dense sorted shortcut or skipper and common scan.

Empty ord intervals rejected by supplier or fallback. See EX191.

**Compared paths** · document/doc_values_queries.rs:735–884 and SortedSetDocValuesRangeQuery.java:121–164,246–303

**Commits** · `5d9edc366`, `d728362f5`

- doc_values_queries.rs L735 (`crates/lucene-search/src/document/doc_values_queries.rs#L735`) · M73460, M73461, M73462, M73463, M73464, M73465

<a id="odistance-ordinal_set"></a>
## Ordinal set

Sort unique keys then look up ords independently. Empty query rewrites to no hits. Deduplicate found ords and omit set for contiguous range, otherwise use hash membership. Skip outside extrema and stop above maximum.

Extra membership storage proportional to selected ords only for noncontiguous sets. Initial ord list still materialized. See EX192.

**Compared paths** · document/doc_values_queries.rs:899–940,959–1035 and DocValuesRewriteMethod.java:151–174

**Commits** · `5d9edc366`, `774c47c43`

- doc_values_queries.rs L899 (`crates/lucene-search/src/document/doc_values_queries.rs#L899`) · M73466, M73467, M73468, M73470, M73471, M73472

<a id="odistance-ordinal_test"></a>
## Ordinal test

Exercise duplicates, empty set and stride-two membership through 65,536 ordinals, checking when table omitted.

Tests helper only.

**Compared paths** · document/doc_values_queries.rs:944–956 and DocValuesRangeIterator.java forOrdinalSet

**Commits** · `774c47c43`

- doc_values_queries.rs L944 (`crates/lucene-search/src/document/doc_values_queries.rs#L944`) · M73469

<a id="odistance-skipper_range"></a>
## Skipper range

Cache skipper boundaries, mark full or disjoint as exact. Reverse swaps upper and lower comparisons. Refine uncertain ends via monotone predicate callbacks. Cost includes final block when upper end uncertain.

Computes half-open doc interval under dense sorted preconditions.

**Compared paths** · document/doc_values_queries.rs:1059–1183 and SortedSkipperScorerSupplier.java:97–187

**Commits** · `5d9edc366`

- doc_values_queries.rs L1059 (`crates/lucene-search/src/document/doc_values_queries.rs#L1059`) · M73473, M73474, M73475, M73476

<a id="odistance-bulk_range"></a>
## Bulk range

Require nonempty range, clip to request, honor live mask and return next doc or sentinel. Convenience helper skips empty intervals. Cost is width.

Scalar dispatch for every accepted ID. See EX193.

**Compared paths** · document/doc_values_queries.rs:1198–1258 and RangeBulkScorer.java:59–104

**Commits** · `5d9edc366`

- doc_values_queries.rs L1198 (`crates/lucene-search/src/document/doc_values_queries.rs#L1198`) · M73477, M73478, M73479, M73480

<a id="odistance-keyword_postings"></a>
## Keyword postings

Buffer exact term IDs before constant scoring. Empty set rewrites to no hits. Set route checks doc values presence then concatenates posting lists, sorts and deduplicates.

Peak follows posting sum. See EX194.

**Compared paths** · document/doc_values_queries.rs:1269–1336 and KeywordField.java:147–177, TermInSetQuery.java:97–102

**Commits** · `5d9edc366`

- doc_values_queries.rs L1269 (`crates/lucene-search/src/document/doc_values_queries.rs#L1269`) · M73481, M73482, M73483, M73484

<a id="odistance-keyword_factories"></a>
## Keyword factories

Copy byte inputs into owned queries, sort and deduplicate sets, map minimum and maximum to string sort selectors preserving reverse flag.

Copies before deduplication.

**Compared paths** · document/doc_values_queries.rs:1339–1341,1438–1465 and KeywordField.java:147–202

**Commits** · `5d9edc366`

- doc_values_queries.rs L1339 (`crates/lucene-search/src/document/doc_values_queries.rs#L1339`) · M73485, M73486, M73487, M73488

