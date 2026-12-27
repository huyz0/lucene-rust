# Join construction and parent-child scoring

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pjoin3-pjoin3-weight"></a>
## Pjoin3 weight

Both select the membership path when scores are unnecessary and counts unrestricted, otherwise prepare an unscored target with boost one. Java tests reader identity upfront. Rust validates the leaf against a saved segment table and clones the bitset on conversion.

Reader scope and bitset lifetime differ. See EX53 and EX259.

**Compared paths** · GlobalOrdinalsWithScoreQuery.java:96–122 and join/query_time.rs:1471–1491,1877–1885, exec/query_join.rs:550–560,705–726

**Commits** · `5c90b6bee`, `e36f1e0b8`

- GlobalOrdinalsWithScoreQuery.java L96 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsWithScoreQuery.java#L96`) · M29452

<a id="pjoin3-pjoin3-identity"></a>
## Pjoin3 identity

Compare score mode, join field, both subqueries and occurrence limits. Java keys by top reader identity. Rust uses the collected state Arc identity and structural hashing of subqueries and bounds.

The Rust partial hash can collide across modes and equality still checks the mode. Separately collected state has a different address.

**Compared paths** · GlobalOrdinalsWithScoreQuery.java:124–150 and join/query_time.rs:1905–1915, query/partial.rs:201–205

**Commits** · `5c90b6bee`

- GlobalOrdinalsWithScoreQuery.java L124 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsWithScoreQuery.java#L124`) · M29453, M29454, M29455

<a id="pjoin3-pjoin3-diagnostics"></a>
## Pjoin3 diagnostics

Java reports field, limits and source and returns a cached memory estimate. Rust Debug also emits the target, mode and collection address and keeps shared state in Arcs.

No equivalent per-query ramBytesUsed method on this Rust type. Debug text is not a stable key across executions.

**Compared paths** · GlobalOrdinalsWithScoreQuery.java:81–88,152–169 and join/query_time.rs:1863–1873,1889–1903

**Commits** · `5c90b6bee`

- GlobalOrdinalsWithScoreQuery.java L152 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsWithScoreQuery.java#L152`) · M29456, M29457

<a id="pjoin3-pjoin3-explanation"></a>
## Pjoin3 explanation

The Java weight stores approximation and boost. Explanation looks up a document's key, optionally maps the ordinal, checks membership and applies the boost. Rust dispatch checks reader availability before ordinal explanation.

Java's explanation checks membership without independently testing the target query. Rust reader availability is tracked in EX52.

**Compared paths** · GlobalOrdinalsWithScoreQuery.java:175–209 and exec/join.rs:1125–1152, exec/query_join.rs:819–826, join/query_time.rs:1659–1684

**Commits** · `5c90b6bee`, `e54b44e37`

- GlobalOrdinalsWithScoreQuery.java L175 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsWithScoreQuery.java#L175`) · M29458, M29459

<a id="pjoin3-pjoin3-supplier"></a>
## Pjoin3 supplier

Absent sorted values or target scorer end the leaf. Java selects a local or mapped iterator, returns unknown count and disables caching. Rust also disables result caching and may choose a relation column, dictionary translation or document lookups.

Column reuse is separate from caching a complete query result. The scoped-map branch avoids upfront translation.

**Compared paths** · GlobalOrdinalsWithScoreQuery.java:211–247 and exec/query_join.rs:715–766, segment_cacheable.rs:64–66

**Commits** · `5c90b6bee`, `faebd37bb`, `1651c7133`

- GlobalOrdinalsWithScoreQuery.java L211 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsWithScoreQuery.java#L211`) · M29460, M29461, M29462

<a id="pjoin3-pjoin3-mapped"></a>
## Pjoin3 mapped

Java advances sorted values at each target candidate and translates to a global ordinal before acceptance. Rust can do the same or translate a full ordinary dictionary when four times the target estimate reaches its size. Both advertise match cost 100.

Per-key scores and membership occupy separate arrays in the translation path. See EX54.

**Compared paths** · GlobalOrdinalsWithScoreQuery.java:255–288 and exec/query_join.rs:364–375,402–437,490–525,737–758

**Commits** · `5c90b6bee`, `faebd37bb`, `1651c7133`

- GlobalOrdinalsWithScoreQuery.java L255 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsWithScoreQuery.java#L255`) · M29463, M29464, M29465, M29466

<a id="pjoin3-pjoin3-local"></a>
## Pjoin3 local

For local ordinals, reject missing values before checking collected counts. Cache the matching score for the caller. Rust multiplies by boost there and supports batching for constant target scores. Match cost is 100.

Describes direct confirmation when the optional target column is bypassed.

**Compared paths** · GlobalOrdinalsWithScoreQuery.java:295–325 and exec/query_join.rs:384–401,490–542,727–737

**Commits** · `5c90b6bee`, `107b42380`, `35fed5e71`

- GlobalOrdinalsWithScoreQuery.java L295 (`java/join/src/java/org/apache/lucene/search/join/GlobalOrdinalsWithScoreQuery.java#L295`) · M29467, M29468, M29469, M29470

<a id="pjoin3-pjoin3-entry"></a>
## Pjoin3 entry

Java hides the utility constructor and chooses a sorted or sorted-set collector. Rust exposes a free function, splits first by score mode, then binds the column type from the multiplicity flag.

Requires reader-backed source leaves. Single and multi-valued missing-key semantics differ.

**Compared paths** · JoinUtil.java:59,91–119 and join/query_time.rs:353–364,493–509,954–984

**Commits** · `5c90b6bee`, `e36f1e0b8`

- JoinUtil.java L59 (`java/join/src/java/org/apache/lucene/search/join/JoinUtil.java#L59`) · M29471, M29472

<a id="pjoin3-pjoin3-numeric-build"></a>
## Pjoin3 numeric build

Collect unique signed long keys plus optional score state, sort the keys, then encode a one-dimensional point stream. Java uses a set and auxiliary maps. Rust co-locates sum and count in a hash entry and materializes encoded keys. Both require ordered output.

Packing can change order for raw floating bits or narrowing casts. The scored stream requires strict increase and the unscored path coalesces equal neighbors. See EX250.

**Compared paths** · JoinUtil.java:142–422 and join/query_time.rs:1110–1202,1265–1327,1385–1442

**Commits** · `5c90b6bee`, `e36f1e0b8`, `8f84e60f4`, `765f4159c`

- JoinUtil.java L142 (`java/join/src/java/org/apache/lucene/search/join/JoinUtil.java#L142`) · M29473

<a id="pjoin3-pjoin3-number-many"></a>
## Pjoin3 number many

Bind sorted numeric values on transition. Skip absent rows, then process each value, including repeated occurrences within a row. Java calls the scorer per value when required. Rust receives the document score once and reuses it.

Complete collection with or without scores. Aggregation sees all occurrences before key deduplication.

**Compared paths** · JoinUtil.java:228–264 and join/query_time.rs:1204–1232

**Commits** · `5c90b6bee`, `8f84e60f4`

- JoinUtil.java L235 (`java/join/src/java/org/apache/lucene/search/join/JoinUtil.java#L235`) · M29474, M29475, M29476, M29477

<a id="pjoin3-pjoin3-number-one"></a>
## Pjoin3 number one

The single numeric collector binds a fresh accessor and substitutes zero on an absent row. Java also resets an assertion-only ordering check per leaf. Rust receives local IDs and optional scoring by the segment collector interface.

A missing value and a real zero share one join key. Java asserts nondecreasing IDs only when assertions run.

**Compared paths** · JoinUtil.java:266–314 and join/query_time.rs:1204–1223,1233–1243

**Commits** · `5c90b6bee`

- JoinUtil.java L273 (`java/join/src/java/org/apache/lucene/search/join/JoinUtil.java#L273`) · M29478, M29479, M29480, M29481, M29482

<a id="pjoin3-pjoin3-int-pack"></a>
## Pjoin3 int pack

Exhaust an ascending long-key stream, optionally attaching each key's score. Int truncates to 32 bits and Long keeps 64. Flip the sign bit before big-endian packing.

Java reuses an encoded buffer. Rust returns an owned byte vector for each value.

**Compared paths** · JoinUtil.java:316–359 and join/query_time.rs:1023–1039,1090–1096,1398–1405

**Commits** · `5c90b6bee`

- JoinUtil.java L328 (`java/join/src/java/org/apache/lucene/search/join/JoinUtil.java#L328`) · M29483, M29484

<a id="pjoin3-pjoin3-float-pack"></a>
## Pjoin3 float pack

Reinterpret the low 32 bits as float or the whole word as double. Canonicalize NaNs, map negative bit patterns to sortable order and attach the source score.

Iteration order is signed raw long order. The stream consumers validate packed order separately.

**Compared paths** · JoinUtil.java:360–396 and join/query_time.rs:1039–1057,1398–1405

**Commits** · `5c90b6bee`

- JoinUtil.java L364 (`java/join/src/java/org/apache/lucene/search/join/JoinUtil.java#L364`) · M29485, M29486

<a id="pjoin3-pjoin3-point-text"></a>
## Pjoin3 point text

Java overrides value display in both point query variants using the selected numeric type. Rust scored Debug reverses sortable encoding and joins rendered values, while the unscored constructor returns a generic packed point set.

Formatting parity, including float exponents, does not follow from equivalent numeric decoding.

**Compared paths** · JoinUtil.java:405–421, PointInSetIncludingScoreQuery.java:58–68 and join/query_time.rs:1060–1087,1338–1355,1438–1441

**Commits** · `5c90b6bee`

- JoinUtil.java L409 (`java/join/src/java/org/apache/lucene/search/join/JoinUtil.java#L409`) · M29487, M29488

<a id="pjoin3-pjoin3-term-finalize"></a>
## Pjoin3 term finalize

Search the source exhaustively and return a term set or terms paired with aggregate scores. Rust visits marked ordinals in word order without scores and stably sorts pending ordinal-score pairs when scoring. The final permutation keeps scores aligned to sorted term bytes.

Dictionary size, unique keys and values in a single row control different allocations. See JOIN01, JOIN02 and EX251.

**Compared paths** · JoinUtil.java:424–460, TermsCollector.java:58–96 and join/query_time.rs:393–457,619–704,954–1003

**Commits** · `5c90b6bee`, `e36f1e0b8`, `8f84e60f4`

- JoinUtil.java L424 (`java/join/src/java/org/apache/lucene/search/join/JoinUtil.java#L424`) · M29489

<a id="pjoin3-pjoin3-global-create"></a>
## Pjoin3 global create

The short overload supplies zero and maximum integer bounds. Empty readers or absent singleton values yield no matches. Multiple leaves require a map. Use the membership collector manager only for unbounded None, otherwise collect scores or counts. Java rewrites both inputs, Rust searches a source Boolean and stores target clauses.

Rust also supports scoped maps on one segment. Later reader-dependent preparation is a separate stage.

**Compared paths** · JoinUtil.java:477–487,521–605 and join/query_time.rs:1456–1491,1928–2013

**Commits** · `5c90b6bee`, `e36f1e0b8`, `b105b771a`, `1651c7133`

- JoinUtil.java L477 (`java/join/src/java/org/apache/lucene/search/join/JoinUtil.java#L477`) · M29490, M29491

<a id="pjoin3-pjoin3-aggregate-read"></a>
## Pjoin3 aggregate read

The functional interface reads a score by long key. At 10.6 precision both divide the double sum by occurrences for Avg and cast once to float. Other scored modes return the accumulated value.

Rust maps entries to scored pairs before sorting. Java calls the function as each encoded point is requested.

**Compared paths** · JoinUtil.java:215–225,617–620 and join/query_time.rs:133–140,1183–1201

**Commits** · `5c90b6bee`, `8f84e60f4`, `765f4159c`

- JoinUtil.java L619 (`java/join/src/java/org/apache/lucene/search/join/JoinUtil.java#L619`) · M29492

<a id="pjoin3-pjoin3-aggregate-write"></a>
## Pjoin3 aggregate write

The long-key float update procedure initializes the first score directly and applies extrema, sum or sum plus count on subsequent values. Rust carries score and count in the same entry. None records membership only.

Assumes the pinned precision mode. Earlier host compatibility can round sums earlier.

**Compared paths** · JoinUtil.java:157–213,623–625 and join/query_time.rs:78–140,1141–1181

**Commits** · `5c90b6bee`, `e36f1e0b8`, `8f84e60f4`, `765f4159c`

- JoinUtil.java L625 (`java/join/src/java/org/apache/lucene/search/join/JoinUtil.java#L625`) · M29493

<a id="pjoin3-pjoin3-one-metadata"></a>
## Pjoin3 one metadata

Identity includes producer, child and absolute parent ID. Java hashes these inputs and displays only the child. Rust uses a producer key and displays all three. Both expose an opaque query leaf to the visitor.

Producer equality in Rust depends on the supplied key. Display and semantic identity have different roles.

**Compared paths** · ParentChildrenBlockJoinQuery.java:53–88 and join/query.rs:132–169, query_visitor.rs:585

**Commits** · `e54b44e37`

- ParentChildrenBlockJoinQuery.java L53 (`java/join/src/java/org/apache/lucene/search/join/ParentChildrenBlockJoinQuery.java#L53`) · M29494, M29495, M29496, M29497, M29498

<a id="pjoin3-pjoin3-one-rewrite"></a>
## Pjoin3 one rewrite

Java rewrites the child and rebuilds the wrapper when the child changes. Rust exposes the child for detection and constructs a scorer from the stored clause. The reader rewrite dispatch has a specific arm for ToParent.

Detection of a nested reader-dependent clause and resolution of that clause are separate operations.

**Compared paths** · ParentChildrenBlockJoinQuery.java:90–98 and extended_query.rs:274–277, rescorer.rs:865–869,913–919,989–1002, exec/join.rs:739

**Commits** · `e54b44e37`, `42b0f900b`, `aa6b74bca`

- ParentChildrenBlockJoinQuery.java L90 (`java/join/src/java/org/apache/lucene/search/join/ParentChildrenBlockJoinQuery.java#L90`) · M29499

<a id="pjoin3-pjoin3-one-weight"></a>
## Pjoin3 one weight

Java resolves the leaf by subIndex. Rust compares the global parent with each segment's base and length. Both skip an empty block, use the preceding parent boundary and require a child scorer. The weight disables caching and provides a placeholder explanation.

Rust requires a reader and explicitly treats an absent parent mask as no hits. Intended inputs are valid parent IDs.

**Compared paths** · ParentChildrenBlockJoinQuery.java:100–141,201–208 and exec/join.rs:711–747,1093–1095, segment_cacheable.rs:58

**Commits** · `e54b44e37`

- ParentChildrenBlockJoinQuery.java L100 (`java/join/src/java/org/apache/lucene/search/join/ParentChildrenBlockJoinQuery.java#L100`) · M29500, M29501, M29502, M29511

<a id="pjoin3-pjoin3-one-clip"></a>
## Pjoin3 one clip

Start before the first document. Step by advancing to at least the block start. Stop on a target or returned child at or beyond the parent. Cap the iterator estimate by block length.

Bounds are local and half-open. Child confirmation uses the exact iterator.

**Compared paths** · ParentChildrenBlockJoinQuery.java:142–177 and exec/join.rs:752–785

**Commits** · `e54b44e37`

- ParentChildrenBlockJoinQuery.java L147 (`java/join/src/java/org/apache/lucene/search/join/ParentChildrenBlockJoinQuery.java#L147`) · M29503, M29504, M29505, M29506

<a id="pjoin3-pjoin3-one-score"></a>
## Pjoin3 one score

Read the clipped iterator's document, forward child score and expose an infinite upper bound. Rust combines scorer and iteration state in one object.

No finite competitive bound is derived from block length.

**Compared paths** · ParentChildrenBlockJoinQuery.java:181–199 and exec/join.rs:759–764,786–791

**Commits** · `e54b44e37`

- ParentChildrenBlockJoinQuery.java L181 (`java/join/src/java/org/apache/lucene/search/join/ParentChildrenBlockJoinQuery.java#L181`) · M29507, M29508, M29509, M29510

<a id="pjoin3-pjoin3-many-options"></a>
## Pjoin3 many options

Store parent and child clauses, parent mask supplier, positive per-parent limit and score combiner. The default combiner adds. Rust uses an explicit limit and optional combiner builder. Both dispatch the wrapper as a visitor leaf.

Java exposes getters and an unlimited default overload. Rust exposes fields and the default-limit constant.

**Compared paths** · ParentsChildrenBlockJoinQuery.java:71–118,135–142 and join/query.rs:171–252, query_visitor.rs:585

**Commits** · `e54b44e37`

- ParentsChildrenBlockJoinQuery.java L71 (`java/join/src/java/org/apache/lucene/search/join/ParentsChildrenBlockJoinQuery.java#L71`) · M29512, M29513, M29514, M29515, M29517, M29518

<a id="pjoin3-pjoin3-many-weight"></a>
## Pjoin3 many weight

Pass the incoming boost and mode to both sides and retain a score-needed flag, combiner and child limit. Rust builds both per leaf and keeps counters in the scorer.

Java tracks supplier contexts in weight state. The port documents a separate per-call scorer lifetime.

**Compared paths** · ParentsChildrenBlockJoinQuery.java:120–132,153–168 and exec/join.rs:804–848, join/query.rs:209–220

**Commits** · `e54b44e37`

- ParentsChildrenBlockJoinQuery.java L120 (`java/join/src/java/org/apache/lucene/search/join/ParentsChildrenBlockJoinQuery.java#L120`) · M29516, M29519

<a id="pjoin3-pjoin3-many-explain"></a>
## Pjoin3 many explain

Build a fresh scorer and advance to the requested child. On exact landing return the combined score, parent and child global IDs, and recursively explained sides. Otherwise report no match.

The Rust explanation context takes base and length from the current leaf. Access to columns depends on the reader context.

**Compared paths** · ParentsChildrenBlockJoinQuery.java:170–188 and exec/join.rs:1096–1117,1125–1152

**Commits** · `e54b44e37`

- ParentsChildrenBlockJoinQuery.java L170 (`java/join/src/java/org/apache/lucene/search/join/ParentsChildrenBlockJoinQuery.java#L170`) · M29520

<a id="pjoin3-pjoin3-many-cost"></a>
## Pjoin3 many cost

Java forwards lead cost and top-level status to both suppliers and caches the lesser of child cost and parent cost times limit. Rust constructs nested scorers directly and uses saturating multiplication for finite limits.

Unlimited Rust cost is the child estimate. Supplier estimates are planning inputs rather than exact hit counts.

**Compared paths** · ParentsChildrenBlockJoinQuery.java:213–239 and exec/join.rs:810–831,944–952

**Commits** · `e54b44e37`

- ParentsChildrenBlockJoinQuery.java L213 (`java/join/src/java/org/apache/lucene/search/join/ParentsChildrenBlockJoinQuery.java#L213`) · M29522, M29523, M29524

<a id="pjoin3-pjoin3-many-matches"></a>
## Pjoin3 many matches

Cacheability requires both subqueries to qualify. Gather matches for each side on the requested ID and combine nonempty results, at most two submatches.

The match API combines clause-level evidence on one ID independently of scorer traversal through the block.

**Compared paths** · ParentsChildrenBlockJoinQuery.java:243–262 and segment_cacheable.rs:86–93, matches.rs:1111–1122, extended_query.rs:274–277

**Commits** · `e54b44e37`

- ParentsChildrenBlockJoinQuery.java L243 (`java/join/src/java/org/apache/lucene/search/join/ParentsChildrenBlockJoinQuery.java#L243`) · M29525, M29526

<a id="pjoin3-pjoin3-many-init"></a>
## Pjoin3 many init

Initialize parent and child state, running count and score slots. Java exposes both scorers as BLOCK_JOIN children. Rust holds two boxed scorers and uses exact stepping helpers.

Scorer introspection and query-tree visitation are separate interfaces.

**Compared paths** · ParentsChildrenBlockJoinQuery.java:281–303 and exec/join.rs:819–848

**Commits** · `e54b44e37`

- ParentsChildrenBlockJoinQuery.java L281 (`java/join/src/java/org/apache/lucene/search/join/ParentsChildrenBlockJoinQuery.java#L281`) · M29527, M29528

<a id="pjoin3-pjoin3-many-step"></a>
## Pjoin3 many step

Step the child below the limit, reset on cap or crossing the parent and skip an initial parent at zero. Verify parent membership, align to the previous boundary and end when either side exhausts. Score both only if requested and increment count on landing.

Each ordinary next call rechecks the boundary. The cost depends on distance to the preceding parent and mask representation.

**Compared paths** · ParentsChildrenBlockJoinQuery.java:305–347,384–404 and exec/join.rs:69–79,850–926

**Commits** · `e54b44e37`, `ad27f3605`

- ParentsChildrenBlockJoinQuery.java L305 (`java/join/src/java/org/apache/lucene/search/join/ParentsChildrenBlockJoinQuery.java#L305`) · M29529, M29530, M29531

<a id="pjoin3-pjoin3-many-advance"></a>
## Pjoin3 many advance

Return the current child for a non-increasing target. Otherwise seek the child and reposition the parent if capped or outside the current block. Validate the parent, align when repositioned and count the returned child.

The cap counts emitted children. Jumping to a target does not enumerate skipped children.

**Compared paths** · ParentsChildrenBlockJoinQuery.java:349–382 and exec/join.rs:872–905,927–943

**Commits** · `e54b44e37`

- ParentsChildrenBlockJoinQuery.java L349 (`java/join/src/java/org/apache/lucene/search/join/ParentsChildrenBlockJoinQuery.java#L349`) · M29532

