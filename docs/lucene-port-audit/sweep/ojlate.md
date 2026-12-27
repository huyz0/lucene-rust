# Ordinal joins, scoped maps and parent sorting

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="ojlate-join_bits_collect"></a>
## Join bits collect

Open sorted ords per leaf, skip absent keys and translate before setting bits without scores.

EX249 covers reduction.

**Compared paths** · join/query_time.rs:1616–1640 and GlobalOrdinalsCollectorManager.java:58–99

**Commits** · `b105b771a`

- query_time.rs L1616 (`crates/lucene-search/src/join/query_time.rs#L1616`) · M77715, M77716, M77717, M77718

<a id="ojlate-join_state"></a>
## Join state

Membership precedes inclusive bounds. Average divides total by occurrences. Reject excess cardinality. Select score and count directories by mode.

Arithmetic follows host.

**Compared paths** · join/query_time.rs:1661–1765 and GlobalOrdinalsWithScoreCollector.java:45–80,227–232

**Commits** · `e36f1e0b8`, `765f4159c`

- query_time.rs L1661 (`crates/lucene-search/src/join/query_time.rs#L1661`) · M77719, M77720, M77721, M77722, M77723

<a id="ojlate-join_accumulate"></a>
## Join accumulate

Present keys update extrema or sum and optional count. None bypasses scores. Negative scoped sentinel cannot address blocks.

Storage grows with touched blocks.

**Compared paths** · join/query_time.rs:1769–1810 and GlobalOrdinalsWithScoreCollector.java:90–151,245–293

**Commits** · `8f84e60f4`

- query_time.rs L1769 (`crates/lucene-search/src/join/query_time.rs#L1769`) · M77724, M77725, M77726

<a id="ojlate-join_ordinal_identity"></a>
## Join ordinal identity

Debug includes addresses. Unscored compares bits and scoped map identity. Scored compares shared state and configuration. Java uses reader and query components. Conversion preserves predicates.

Independent scored builds can compare unequal. See EX53.

**Compared paths** · join/query_time.rs:1829–1914 and GlobalOrdinalsQuery.java:95–129 and GlobalOrdinalsWithScoreQuery.java:100–145

**Commits** · `5c90b6bee`, `1651c7133`

- query_time.rs L1829 (`crates/lucene-search/src/join/query_time.rs#L1829`) · M77727, M77728, M77729, M77730, M77731

<a id="ojlate-join_factory"></a>
## Join factory

Empty and missing single columns return no hits. Ordinary single leaf uses local ords. Multiple leaves require map. Unrestricted None uses manager, others segment search.

Scoped single leaf retains offsets.

**Compared paths** · join/query_time.rs:1928–2013 and JoinUtil.java:532–595

**Commits** · `b105b771a`

- query_time.rs L1928 (`crates/lucene-search/src/join/query_time.rs#L1928`) · M77732

<a id="ojlate-join_late_walk"></a>
## Join late walk

Detect nested late joins across four Boolean lists and wrappers. Verify ordered segment pointers before supplying reader maps.

Linear reader check. Rust extension.

**Compared paths** · join/query_time.rs:2035–2104 and JoinUtil.java:532–555

**Commits** · `1651c7133`

- query_time.rs L2035 (`crates/lucene-search/src/join/query_time.rs#L2035`) · M77733, M77734, M77735, M77736

<a id="ojlate-join_late_build"></a>
## Join late build

Resolve nested sides first. Scoped joins require completion. Missing multi-leaf maps or empty scope return no hits. Rebuild Boolean, dismax, constant and boosted wrappers. Unsupported extended nesting errors.

Changed trees can clone unchanged subtrees repeatedly.

**Compared paths** · join/query_time.rs:2106–2234 and JoinUtil.java:550–595

**Commits** · `1651c7133`

- query_time.rs L2106 (`crates/lucene-search/src/join/query_time.rs#L2106`) · M77737, M77738, M77739, M77740, M77741, M77742

<a id="ojlate-join_scope"></a>
## Join scope

Prefix extension seeks each dictionary, streams matching runs and records local bases. Reject empty prefix and masked terms. Poll timeout across leaves and every 256 ordinals. Reader reuses one field and prefix.

400000 mapped entries and 4096 leaves plus prefix and field caps limit admission only.

**Compared paths** · join/scoped.rs:33–154 and JoinUtil.java:532–550

**Commits** · `1651c7133`

- scoped.rs L33 (`crates/lucene-search/src/join/scoped.rs#L33`) · M77743, M77744, M77745

<a id="ojlate-join_sort_config"></a>
## Join sort config

Validate missing types, encode floats for signed comparison. Clone producer handles. Child reversal selects maximum independently of result order.

Requires sortable encoding.

**Compared paths** · join/sort.rs:64–218 and ToParentBlockJoinSortField.java:213–269

**Commits** · `e54b44e37`, `9f565b464`

- sort.rs L64 (`crates/lucene-search/src/join/sort.rs#L64`) · M77746, M77747, M77748, M77749, M77750, M77751, M77752, M77753

<a id="ojlate-join_sort_leaf"></a>
## Join sort leaf

Open masks and DV per leaf. Numeric keys use integer ordering. Bytes position absent parent explicitly. Default missing child loses and winning missing child marks parent absent.

Legacy sentinel gated by host.

**Compared paths** · join/sort.rs:226–335 and ToParentBlockJoinSortField.java:230–241,302–333

**Commits** · `9f565b464`

- sort.rs L226 (`crates/lucene-search/src/join/sort.rs#L226`) · M77754, M77755, M77756, M77757

<a id="ojlate-join_sort_fold"></a>
## Join sort fold

Locate previous boundary, accumulate selected children, substitute only for partial absence. Memoize last parent, absent ordinal minus one.

Older mode counts entire block.

**Compared paths** · join/sort.rs:362–477 and ToParentDocValues.java:195–201,267–311

**Commits** · `ea3011c85`, `9f565b464`

- sort.rs L362 (`crates/lucene-search/src/join/sort.rs#L362`) · M77758, M77759, M77760

<a id="ojlate-join_sort_keys"></a>
## Join sort keys

Cache one term and compare bottom by placement then bytes. Own returned bytes. Numeric path defers to normal comparison.

Repeated ord avoids lookup.

**Compared paths** · join/sort.rs:481–557 and ToParentDocValues.java:106–123,189–201

**Commits** · `ea3011c85`, `688e584ff`

- sort.rs L481 (`crates/lucene-search/src/join/sort.rs#L481`) · M77761, M77762, M77763, M77764

<a id="ojlate-join_sort_columns"></a>
## Join sort columns

Recognize absent, singleton and multi numeric or sorted columns, reject incompatible declared types. Choose first or last. Ord reader clears output at codecs/doc_values.rs:2945.

Scratch tracks widest child.

**Compared paths** · join/sort.rs:568–697 and BlockJoinSelector.java:106–109,156–161

**Commits** · `e54b44e37`

- sort.rs L568 (`crates/lucene-search/src/join/sort.rs#L568`) · M77765, M77766, M77767, M77768, M77769, M77770

<a id="ojlate-join_sort_fold_test"></a>
## Join sort fold test

Synthetic blocks exercise invalid parents, short masks, errors, extrema, filtered missing and legacy sentinels.

Read only.

**Compared paths** · join/sort.rs:704–825 and ToParentDocValues.java:267–311

**Commits** · `9f565b464`

- sort.rs L704 (`crates/lucene-search/src/join/sort.rs#L704`) · M77771, M77772, M77773, M77774, M77775

<a id="ojlate-join_sort_absent_test"></a>
## Join sort absent test

Absent numeric default, missing byte order, invalid ordinal and absent column helpers.

No actual dictionary.

**Compared paths** · join/sort.rs:827–895 and ToParentBlockJoinSortField.java:230–241

**Commits** · `9f565b464`

- sort.rs L827 (`crates/lucene-search/src/join/sort.rs#L827`) · M77776, M77777

<a id="ojlate-join_index_test"></a>
## Join index test

Write child-first blocks, reopen committed segments, assert valid blocks, missing terminal parent, absent parents and both partial deletion directions.

Read only.

**Compared paths** · join/tests.rs:20–139 and CheckJoinIndex.java:39–66

**Commits** · `ad27f3605`

- tests.rs L20 (`crates/lucene-search/src/join/tests.rs#L20`) · M77778, M77779, M77780, M77781, M77782, M77783, M77784, M77785, M77786

<a id="ojlate-join_producer_test"></a>
## Join producer test

Assert deleted parent bits, pointer reuse, rebuild on clear, absent query and match all.

Single producer.

**Compared paths** · join/tests.rs:145–188 and QueryBitSetProducer.java:66–84

**Commits** · `ad27f3605`

- tests.rs L145 (`crates/lucene-search/src/join/tests.rs#L145`) · M77787

<a id="ojlate-join_query_test"></a>
## Join query test

Mixed blocks, norms and hit helper. Check identity by mode, formatting, limits, combiner, cacheability and child enumeration.

Small fixture.

**Compared paths** · join/tests.rs:201–319 and ToParentBlockJoinQuery.java:100–103

**Commits** · `e54b44e37`

- tests.rs L201 (`crates/lucene-search/src/join/tests.rs#L201`) · M77788, M77789, M77790, M77791, M77792, M77793, M77794

