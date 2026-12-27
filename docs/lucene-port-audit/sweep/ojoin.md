# Term, numeric and global ordinal join construction

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="ojoin-join_precision_test"></a>
## Join precision test

Cancellation expects zero on 10.5.1 and two on 10.6. Invalid ordinals retain marked bits.

Read only.

**Compared paths** · join/query_time/tests.rs:499–529 and TermsWithScoreCollector.java:37–39

**Commits** · `765f4159c`, `8d85cb797`

- tests.rs L499 (`crates/lucene-search/src/join/query_time/tests.rs#L499`) · M77629, M77630

<a id="ojoin-join_float"></a>
## Join float

NaN propagation, signed zero extrema, positive zero sentinel. Switch sum and division precision at 10.6.

Target uses double.

**Compared paths** · join/query_time.rs:78–144 and TermsWithScoreCollector.java:135–151,188–203,236–244

**Commits** · `8f84e60f4`, `765f4159c`

- query_time.rs L78 (`crates/lucene-search/src/join/query_time.rs#L78`) · M77631, M77632, M77633, M77634, M77635, M77636

<a id="ojoin-join_terms_hash"></a>
## Join terms hash

Require reader, translate errors, decode existing IDs from negative returns. Copy terms then sort ordinals.

Copies all keys.

**Compared paths** · join/query_time.rs:147–183 and TermsCollector.java:64–94, TermsQuery.java:68

**Commits** · `5c90b6bee`

- query_time.rs L147 (`crates/lucene-search/src/join/query_time.rs#L147`) · M77637, M77638, M77639, M77640

<a id="ojoin-join_blocks"></a>
## Join blocks

Optional 4096-value blocks. Missing reads return unset. Allocate on write. Reset retains pair capacity and replaces ID blocks.

JOIN02.

**Compared paths** · join/query_time.rs:200–285 and GlobalOrdinalsWithScoreCollector.java Scores

**Commits** · `e36f1e0b8`

- query_time.rs L200 (`crates/lucene-search/src/join/query_time.rs#L200`) · M77641, M77642, M77643, M77644, M77645

<a id="ojoin-join_no_score"></a>
## Join no score

Initialize hash and mask, reject invalid ordinals and request unscored traversal. Lookup marked ordinals once in ascending order.

JOIN01. History targets repeated decompression.

**Compared paths** · join/query_time.rs:355–396,439–457 and TermsCollector.java:64–97

**Commits** · `faebd37bb`, `e36f1e0b8`, `8d85cb797`

- query_time.rs L355 (`crates/lucene-search/src/join/query_time.rs#L355`) · M77648, M77649, M77650, M77651, M77654

<a id="ojoin-join_score_init"></a>
## Join score init

Select host precision or override. Initialize extrema to opposite infinities. Grow sums and counts to hash slot.

Rust maintains counts even outside average.

**Compared paths** · join/query_time.rs:495–540 and TermsWithScoreCollector.java:34–47,120–131

**Commits** · `5c90b6bee`, `765f4159c`

- query_time.rs L495 (`crates/lucene-search/src/join/query_time.rs#L495`) · M77655, M77656, M77657, M77658, M77659

<a id="ojoin-join_score_combine"></a>
## Join score combine

Single-value positive-zero sentinel restarts assignment including average count. Multi-value extrema use Java semantics. Divide at finish then narrow. Require exhaustive scoring.

Same zero behavior as Java single-value path.

**Compared paths** · join/query_time.rs:542–622 and TermsWithScoreCollector.java:135–205,236–295

**Commits** · `8f84e60f4`, `765f4159c`

- query_time.rs L542 (`crates/lucene-search/src/join/query_time.rs#L542`) · M77660, M77661, M77662, M77663

<a id="ojoin-join_score_drain"></a>
## Join score drain

Bind sorted or sorted-set reader. Merge missing singles with true empty ordinal when present. Drain sorted pairs using cached IDs or dictionary lookup, restoring state on failure.

Stable groups retain per-key score order.

**Compared paths** · join/query_time.rs:624–640,668–710 and TermsWithScoreCollector.java:113–120,218–221

**Commits** · `faebd37bb`, `e36f1e0b8`

- query_time.rs L624 (`crates/lucene-search/src/join/query_time.rs#L624`) · M77664, M77666, M77667

<a id="ojoin-join_source"></a>
## Join source

Binary search sorted keys. Debug identifies shared array. Compare metadata then pointer or term contents. Build constant-score blended rewrite.

Java uses reader identity. Rust can compare all keys across allocations.

**Compared paths** · join/query_time.rs:731–771 and TermsQuery.java:44–123

**Commits** · `5c90b6bee`

- query_time.rs L731 (`crates/lucene-search/src/join/query_time.rs#L731`) · M77668, M77669, M77670, M77671

<a id="ojoin-join_seek"></a>
## Join seek

Seed seek at zero and stop beyond last. Advance linearly to equal or next greater, consuming pending seek once. Forward status through filtered enumeration.

Rust owns next seek bytes where Java reuses scratch. Monotone traversal assumed.

**Compared paths** · join/query_time.rs:789–875 and SeekingTermSetTermsEnum.java:55–99

**Commits** · `5c90b6bee`

- query_time.rs L789 (`crates/lucene-search/src/join/query_time.rs#L789`) · M77672, M77673, M77674, M77675, M77676, M77677, M77678

<a id="ojoin-join_terms_scored"></a>
## Join terms scored

Zip stored terms with scores and share terms in scoreless rewrite. Debug identifies array. Compare mode, fields, source and multiplicity, then shared terms or contents and score bits.

Java uses reader identity. Cloning paired arrays keeps fast equality.

**Compared paths** · join/query_time.rs:898–942 and TermsIncludingScoreQuery.java:106–154

**Commits** · `5c90b6bee`

- query_time.rs L898 (`crates/lucene-search/src/join/query_time.rs#L898`) · M77679, M77680, M77681, M77682

<a id="ojoin-join_numeric_codec"></a>
## Join numeric codec

Select four or eight bytes. Canonicalize NaNs then sign-transform and encode big endian. Reverse for debug and format invalid keys in hex.

Shared raw numeric ordering before encoding. Rust debug formatting can differ.

**Compared paths** · join/query_time.rs:1025–1102 and JoinUtil.java:318–413, PointInSetIncludingScoreQuery.java:60–66

**Commits** · `5c90b6bee`

- query_time.rs L1025 (`crates/lucene-search/src/join/query_time.rs#L1025`) · M77684, M77685, M77686, M77687, M77688, M77689

<a id="ojoin-join_numeric_state"></a>
## Join numeric state

One map stores score and count by signed key. First score initializes. Apply extrema or versioned sums and averages, narrow then sort by raw key.

Avoids separate score lookup. Unscored keys still have tuple payload.

**Compared paths** · join/query_time.rs:1123–1201 and JoinUtil.java:152–224,318

**Commits** · `8f84e60f4`, `765f4159c`, `e36f1e0b8`

- query_time.rs L1123 (`crates/lucene-search/src/join/query_time.rs#L1123`) · M77690, M77691, M77692, M77693, M77694

<a id="ojoin-join_numeric_collect"></a>
## Join numeric collect

No scores only for None. Bind sorted numeric for multi and numeric for single. Aggregate all occurrences. Missing single contributes zero, absent multi contributes nothing.

Duplicates can contribute repeatedly in both.

**Compared paths** · join/query_time.rs:1205–1243 and JoinUtil.java:232–289

**Commits** · `5c90b6bee`

- query_time.rs L1205 (`crates/lucene-search/src/join/query_time.rs#L1205`) · M77695, M77696, M77697

<a id="ojoin-join_point_result"></a>
## Join point result

Check width and strict packed order, reject duplicates. Zip arrays and render decoded values. Compare score bits and multiplicity as well as query and points.

Java equality omits scores and multiplicity.

**Compared paths** · join/query_time.rs:1272–1370 and PointInSetIncludingScoreQuery.java:108–141,344–350

**Commits** · `5c90b6bee`

- query_time.rs L1272 (`crates/lucene-search/src/join/query_time.rs#L1272`) · M77698, M77699, M77700, M77701

<a id="ojoin-join_numeric_build"></a>
## Join numeric build

Collect required source, encode signed-sorted keys and attach scores or discard consecutive duplicates in unscored stream. Both reject descending encoded values.

Additional vector staging before final query.

**Compared paths** · join/query_time.rs:1385–1442 and JoinUtil.java:315–417

**Commits** · `5c90b6bee`

- query_time.rs L1385 (`crates/lucene-search/src/join/query_time.rs#L1385`) · M77702

<a id="ojoin-join_map"></a>
## Join map

Build map in leaf order. Index by segment name and ID. Validate mapped ordinals, pass through local IDs without map. Prefix-restricted maps subtract per-segment start and return minus one outside selected slice.

Java uses leaf context index. Rust prefix selection is an extension.

**Compared paths** · join/query_time.rs:1456–1537 and JoinUtil.java:532–550, GlobalOrdinalsCollectorManager.java

**Commits** · `e36f1e0b8`, `1651c7133`

- query_time.rs L1456 (`crates/lucene-search/src/join/query_time.rs#L1456`) · M77703, M77704, M77705, M77706, M77707, M77708

<a id="ojoin-join_bits"></a>
## Join bits

Guard conversion and range. Invalid and negative ordinals do not read or update bits.

Supports out-of-prefix sentinel.

**Compared paths** · join/query_time.rs:1540–1552 and GlobalOrdinalsCollectorManager.java:94–104

**Commits** · `1651c7133`, `5c90b6bee`

- query_time.rs L1540 (`crates/lucene-search/src/join/query_time.rs#L1540`) · M77709, M77710

<a id="ojoin-join_manager"></a>
## Join manager

Share map and clone field into collectors. Allocate full ordinal bitset per collector and OR into fresh result. Java updates shared atomic words and copies once.

Separate local sets avoid atomic writes at cost proportional to slice count.

**Compared paths** · join/query_time.rs:1575–1613 and GlobalOrdinalsCollectorManager.java:47–103

**Commits** · `b105b771a`

- query_time.rs L1575 (`crates/lucene-search/src/join/query_time.rs#L1575`) · M77711, M77712, M77713, M77714

