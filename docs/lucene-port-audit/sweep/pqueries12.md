# Vector functions and interval conjunctions

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries12-pqueries12-vector-xy"></a>
## Pqueries12 vector xy

Java initializes two independent component cursors and writes short, int, long, float, double or string into fixed slots zero and one. Rust zips the child views with destination slots and invokes the corresponding getter in order, with the same two calls for full-size slices.

This Java adapter is deprecated. The result buffer is caller-owned and dimension is available separately.

**Compared paths** · VectorValueSource.java:60–105 and function/valuesource/vectors.rs:446–468,478–486

**Commits** · `951494268`

- VectorValueSource.java L71 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/VectorValueSource.java#L71`) · M32908, M32909, M32910, M32911, M32912, M32913

<a id="pqueries12-pqueries12-vector-n"></a>
## Pqueries12 vector n

Java indexes the destination for each element of its child array. Rust generates all seven typed slice methods from a single loop over the shorter of the child and destination lengths. Strings carry Option to preserve missing values.

Full-width time scales with dimension and child access costs. Extra destination slots remain untouched in both.

**Compared paths** · VectorValueSource.java:114–167 and function/valuesource/vectors.rs:442–468,478–486

**Commits** · `951494268`

- VectorValueSource.java L120 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/VectorValueSource.java#L120`) · M32915, M32916, M32917, M32918, M32919, M32920, M32921

<a id="pqueries12-pqueries12-vector-document"></a>
## Pqueries12 vector document

Both emit vector followed by parenthesized comma-separated child document text in order. Java specializes the two-coordinate concatenation and appends general coordinates to a builder. Rust collects each child String and joins the parts.

This display path retains temporary strings proportional to total child output. No numeric vector computation is implied.

**Compared paths** · VectorValueSource.java:107–110,169–184 and function/valuesource/vectors.rs:469–475

**Commits** · `951494268`

- VectorValueSource.java L107 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/VectorValueSource.java#L107`) · M32914, M32922

<a id="pqueries12-pqueries12-vector-weight"></a>
## Pqueries12 vector weight

Java walks the stored sources to create weights. The Rust trait default iterates a freshly collected list of borrowed child references in input order and propagates errors.

This traversal is per component occurrence. Child preparation may have its own reader-wide costs.

**Compared paths** · VectorValueSource.java:188–193 and function/valuesource/vectors.rs:492–494, function/mod.rs:1250–1254

**Commits** · `951494268`

- VectorValueSource.java L188 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/VectorValueSource.java#L188`) · M32923

<a id="pqueries12-pqueries12-vector-description"></a>
## Pqueries12 vector description

Java builds a comma-delimited source list using child toString. Rust collects descriptions before joining under the same vector name. Both visit every component and preserve order.

Displays source descriptions independent of document selection.

**Compared paths** · VectorValueSource.java:195–210 and function/valuesource/vectors.rs:436–438,488–491

**Commits** · `951494268`

- VectorValueSource.java L195 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/VectorValueSource.java#L195`) · M32924

<a id="pqueries12-pqueries12-vector-identity"></a>
## Pqueries12 vector identity

Java compares and hashes the ordered sources list after identity and type checks. Rust uses the generic source identity shortcut and otherwise compares complete descriptions.

This does not define the Java list hash or validate the semantics of component labels.

**Compared paths** · VectorValueSource.java:212–225 and function/valuesource/vectors.rs:422–424,488–494, function/mod.rs:52–58,1286–1288

**Commits** · `951494268`

- VectorValueSource.java L212 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/VectorValueSource.java#L212`) · M32925, M32926

<a id="pqueries12-pqueries12-block-factory"></a>
## Pqueries12 block factory

A single argument passes through. Both implementations expand ordered alternatives before building blocks, splice nested blocks without increasing gaps and simplify by OR. Rust moves a nested block vector into the result after building owned combinations.

Expansion size depends on disjunction products after one-position alternatives are combined. The factory has a distinct singleton path.

**Compared paths** · BlockIntervalsSource.java:30–52 and intervals/mod.rs:704–755,797–807,1205–1215

**Commits** · `e6a886daa`

- BlockIntervalsSource.java L30 (`java/queries/src/java/org/apache/lucene/queries/intervals/BlockIntervalsSource.java#L30`) · M32927, M32928, M32929

<a id="pqueries12-pqueries12-block-combine"></a>
## Pqueries12 block combine

Both construct the ordered positional block on the conjunction of all child documents. Rust shares a generic constructor between boxed children, direct term children and the mixed term-disjunction specialization.

The root scorer dispatch varies with shape. Match extraction uses the boxed path.

**Compared paths** · BlockIntervalsSource.java:54–57,96–98 and intervals/iterators.rs:1148–1169,1211–1219,2229–2255,2290–2302

**Commits** · `e6a886daa`, `f68e9613f`, `2f17d2e7f`

- BlockIntervalsSource.java L54 (`java/queries/src/java/org/apache/lucene/queries/intervals/BlockIntervalsSource.java#L54`) · M32930, M32936

<a id="pqueries12-pqueries12-block-extent"></a>
## Pqueries12 block extent

Both sum child minimum extents in wrapping signed 32-bit arithmetic. Expansion already occurred during construction, so pull-up exposes a single block. Java returns its reference and Rust clones the block.

The extent walk visits children. Rust ownership cost on the singleton return depends on subtree size.

**Compared paths** · BlockIntervalsSource.java:59–71 and intervals/mod.rs:564–573,614–624,699–701

**Commits** · `e6a886daa`

- BlockIntervalsSource.java L59 (`java/queries/src/java/org/apache/lucene/queries/intervals/BlockIntervalsSource.java#L59`) · M32931, M32932

<a id="pqueries12-pqueries12-block-identity"></a>
## Pqueries12 block identity

Java uses ordered list equality and hash and renders BLOCK with child text. Rust compares like variants in sequence and structurally hashes the variant, length and ordered children for partial query indexing. The rendering joins child strings in order.

The hash serves local grouping. Exact equality remains necessary and cross-runtime hash values are unrelated.

**Compared paths** · BlockIntervalsSource.java:73–90 and intervals/mod.rs:324–336,470–487, query/partial.rs:412–422

**Commits** · `e6a886daa`, `3f59e1f06`

- BlockIntervalsSource.java L73 (`java/queries/src/java/org/apache/lucene/queries/intervals/BlockIntervalsSource.java#L73`) · M32933, M32934, M32935

<a id="pqueries12-pqueries12-block-state"></a>
## Pqueries12 block state

Block reset restores both positions to minus one. Accessors read the stored start and end and always report zero gaps, with no subiterator rescans.

The outer block gap count is independent of a child's internal gaps.

**Compared paths** · BlockIntervalsSource.java:100–113,138–141 and intervals/iterators.rs:1158–1178

**Commits** · `e6a886daa`, `f68e9613f`

- BlockIntervalsSource.java L100 (`java/queries/src/java/org/apache/lucene/queries/intervals/BlockIntervalsSource.java#L100`) · M32937, M32938, M32939, M32941

<a id="pqueries12-pqueries12-block-next"></a>
## Pqueries12 block next

Both advance the first child, skip each following start past the prior end, require exact adjacency and restart at the second child after shifting the first on a gap. Exhaustion writes both terminal sentinels. Success spans from the first start through the final end.

Child cursors advance monotonically. A late mismatch can repeat earlier adjacency checks on the next candidate.

**Compared paths** · BlockIntervalsSource.java:115–136 and intervals/iterators.rs:1179–1208

**Commits** · `e6a886daa`, `f68e9613f`

- BlockIntervalsSource.java L115 (`java/queries/src/java/org/apache/lucene/queries/intervals/BlockIntervalsSource.java#L115`) · M32940

<a id="pqueries12-pqueries12-cache-populate"></a>
## Pqueries12 cache populate

A callback snapshots the current tuple before minimization moves cursors. Both cache either one leaf or the full child submatch sequence, with four integers and query data per entry. Java grows parallel arrays. Rust clears a reusable vector of records, sharing direct queries and wrapping cloned nested clauses in Arc.

The cache is refreshed for each callback. Work depends on intermediate matches, nested match count and owned query sizes.

**Compared paths** · CachingMatchesIterator.java:28–60 and intervals/matches.rs:415–458,537–545,1147–1167

**Commits** · `e6a886daa`

- CachingMatchesIterator.java L32 (`java/queries/src/java/org/apache/lucene/queries/intervals/CachingMatchesIterator.java#L32`) · M32942, M32943

<a id="pqueries12-pqueries12-cache-access"></a>
## Pqueries12 cache access

Next, gap and width calls delegate to the wrapped iterator. The first cached start offset, final end offset and first query provide the saved view after minimization.

Java expects a populated cache for offset and query access. Rust maps absent offsets to minus one and can consult the inner query.

**Compared paths** · CachingMatchesIterator.java:62–75,125–138 and intervals/matches.rs:460–475,482–493

**Commits** · `e6a886daa`

- CachingMatchesIterator.java L62 (`java/queries/src/java/org/apache/lucene/queries/intervals/CachingMatchesIterator.java#L62`) · M32944, M32945, M32946, M32955, M32956, M32957

<a id="pqueries12-pqueries12-cache-replay"></a>
## Pqueries12 cache replay

Both return a submatch iterator even for one saved record and advance a private index through the cached count. Java references existing arrays while Rust copies the record vector and shares each query via Arc.

Rust replay construction costs linear record copies and keeps a snapshot independent of future cache changes.

**Compared paths** · CachingMatchesIterator.java:77–91 and intervals/matches.rs:476–481,496–515

**Commits** · `e6a886daa`

- CachingMatchesIterator.java L77 (`java/queries/src/java/org/apache/lucene/queries/intervals/CachingMatchesIterator.java#L77`) · M32947, M32948

<a id="pqueries12-pqueries12-cache-coordinates"></a>
## Pqueries12 cache coordinates

The replay index selects the same four slots for start and end positions and offsets. Java offsets into a packed array, while Rust accesses a fixed array inside each record.

Constant work per call on a positioned iterator. Rust supplies sentinel coordinates outside the valid range.

**Compared paths** · CachingMatchesIterator.java:93–111 and intervals/matches.rs:502–508,516–527

**Commits** · `e6a886daa`

- CachingMatchesIterator.java L93 (`java/queries/src/java/org/apache/lucene/queries/intervals/CachingMatchesIterator.java#L93`) · M32949, M32950, M32951, M32952

<a id="pqueries12-pqueries12-cache-leaf"></a>
## Pqueries12 cache leaf

Cached rows expose no deeper submatches. Each positioned row returns the saved query, via a Java reference or a Rust borrow of its shared clause.

Consumers must position the iterator successfully before reading query data.

**Compared paths** · CachingMatchesIterator.java:113–121 and intervals/matches.rs:511–535, matches.rs:46–89

**Commits** · `e6a886daa`

- CachingMatchesIterator.java L113 (`java/queries/src/java/org/apache/lucene/queries/intervals/CachingMatchesIterator.java#L113`) · M32953, M32954

<a id="pqueries12-pqueries12-conjunction-setup"></a>
## Pqueries12 conjunction setup

Both build a document intersection and sum the positional costs in child order. Rust stably sorts indices by document cost, taking the two cheapest to lead.

Source order remains significant for positional conditions and the intersection presupposes children.

**Compared paths** · ConjunctionIntervalIterator.java:31–39, ConjunctionDISI.java:127–134 and intervals/iterators.rs:553–572,615–618,1066–1083

**Commits** · `e6a886daa`, `f68e9613f`

- ConjunctionIntervalIterator.java L31 (`java/queries/src/java/org/apache/lucene/queries/intervals/ConjunctionIntervalIterator.java#L31`) · M32958

<a id="pqueries12-pqueries12-conjunction-position"></a>
## Pqueries12 conjunction position

The document ID follows the lead. Both next and targeted advance align the two cheapest cursors, advance any lagging remainder and restart on overshoot. Only a real document invokes the type-specific reset callback.

The document intersection remains approximate until the caller advances positions. Reset work depends on the operator.

**Compared paths** · ConjunctionIntervalIterator.java:41–64, ConjunctionDISI.java:166–199 and intervals/iterators.rs:574–613,1085–1089,1107–1124

**Commits** · `e6a886daa`, `f68e9613f`

- ConjunctionIntervalIterator.java L41 (`java/queries/src/java/org/apache/lucene/queries/intervals/ConjunctionIntervalIterator.java#L41`) · M32959, M32960, M32961, M32962

<a id="pqueries12-pqueries12-conjunction-cost"></a>
## Pqueries12 conjunction cost

Document cost delegates to the approximation, which reads the lead cursor. Positional match cost returns the precomputed sum of child costs. Neither accessor repeats the sum.

Both are estimates used for planning.

**Compared paths** · ConjunctionIntervalIterator.java:66–74 and intervals/iterators.rs:578–580,615–618,1125–1127,1143–1145

**Commits** · `e6a886daa`, `f68e9613f`

- ConjunctionIntervalIterator.java L66 (`java/queries/src/java/org/apache/lucene/queries/intervals/ConjunctionIntervalIterator.java#L66`) · M32963, M32964

<a id="pqueries12-pqueries12-conjunction-children"></a>
## Pqueries12 conjunction children

Java stores the children, asserts a multi-child conjunction and visits them through a required subvisitor of an interval query. Rust represents this state in the block and paired variants. Its general query visitor falls back to visiting the interval leaf.

The visitor and the separate execution tree walk have distinct behavior. Single-child phrases are simplified by the factory.

**Compared paths** · ConjunctionIntervalsSource.java:32–44 and intervals/mod.rs:222–236,279–287,797–807, query_visitor.rs:580–586

**Commits** · `e6a886daa`

- ConjunctionIntervalsSource.java L32 (`java/queries/src/java/org/apache/lucene/queries/intervals/ConjunctionIntervalsSource.java#L32`) · M32965, M32966

<a id="pqueries12-pqueries12-conjunction-intersection"></a>
## Pqueries12 conjunction intersection

Both require a child iterator from every source and abandon construction on the first missing iterator. Java invokes the abstract combine hook. Rust classifies the root first, selects term, mixed or boxed vectors and calls the matching constructor, using a dedicated path for paired relations.

Shape inspection can precede cursor creation. Child order is preserved during opening.

**Compared paths** · ConjunctionIntervalsSource.java:46–59 and intervals/iterators.rs:2229–2277,2430–2434,2611–2680

**Commits** · `e6a886daa`, `f68e9613f`, `2f17d2e7f`

- ConjunctionIntervalsSource.java L46 (`java/queries/src/java/org/apache/lucene/queries/intervals/ConjunctionIntervalsSource.java#L46`) · M32967, M32968

<a id="pqueries12-pqueries12-conjunction-matches"></a>
## Pqueries12 conjunction matches

Java requests child matches in order, wraps one-document cursors and validates the target and first interval before returning the wrapper. Rust gathers occurrence data into an owned map first and then runs this validation over newly built cursors.

Occurrence gathering and matching are separate phases in Rust. A missing child terminates the latter phase. EX165 and EX166 confirmed by disjunction and cache. For phrase(absent,payloadFiltered(a)) on positional a with no payloads, matches.rs:923–926,874–877 gathers the second child and errors. Java ConjunctionIntervalsSource:74–78 and Rust scoring iterators.rs:2658–2662 stop on the missing first child. With a million ordinary a positions instead, all are gathered needlessly.

**Compared paths** · ConjunctionIntervalsSource.java:65–90 and intervals/matches.rs:923–926,1097–1103,1251–1284,1316–1336

**Commits** · `e6a886daa`

- ConjunctionIntervalsSource.java L65 (`java/queries/src/java/org/apache/lucene/queries/intervals/ConjunctionIntervalsSource.java#L65`) · M32969, M32970

<a id="pqueries12-pqueries12-conjunction-replay"></a>
## Pqueries12 conjunction replay

Both keep a prepositioned interval with child views. The first next consumes the cached flag and subsequent calls advance intervals. The position getters expose the combined start and end directly.

This assumes that source construction already tested the first interval.

**Compared paths** · ConjunctionMatchesIterator.java:34–57 and intervals/matches.rs:549–569,1275–1283

**Commits** · `e6a886daa`

- ConjunctionMatchesIterator.java L34 (`java/queries/src/java/org/apache/lucene/queries/intervals/ConjunctionMatchesIterator.java#L34`) · M32971, M32972, M32973, M32974

<a id="pqueries12-pqueries12-conjunction-offsets"></a>
## Pqueries12 conjunction offsets

Both reduce child offsets by minimum start and maximum end, immediately returning minus one if any consulted child lacks that coordinate. Each call scans at most the number of exposed children.

Some relations intentionally expose only a subset of their children. Positions remain separately available.

**Compared paths** · ConjunctionMatchesIterator.java:59–83 and intervals/matches.rs:570–595

**Commits** · `e6a886daa`

- ConjunctionMatchesIterator.java L59 (`java/queries/src/java/org/apache/lucene/queries/intervals/ConjunctionMatchesIterator.java#L59`) · M32975, M32976

<a id="pqueries12-pqueries12-conjunction-submatches"></a>
## Pqueries12 conjunction submatches

Both obtain every child's nested iterator or supply a one-entry wrapper and merge in position order. Rust returns the single child directly or uses the shared heap disjunction for multiple children.

Repeated calls construct new wrapper lists. The heap traversal cost depends on the number of active children.

**Compared paths** · ConjunctionMatchesIterator.java:85–96 and intervals/matches.rs:136–150,596–602, matches.rs:224–230,478–520

**Commits** · `e6a886daa`

- ConjunctionMatchesIterator.java L85 (`java/queries/src/java/org/apache/lucene/queries/intervals/ConjunctionMatchesIterator.java#L85`) · M32977

<a id="pqueries12-pqueries12-conjunction-metadata"></a>
## Pqueries12 conjunction metadata

Java's internal conjunction rejects query access and Rust returns Unsupported. Public interval match adapters supply the enclosing query. Both internal gap and width getters delegate to the combined iterator.

Java's outer wrapper constructs a query from field and source. Rust keeps a shared clause. Internal and external accessors are distinct.

**Compared paths** · ConjunctionMatchesIterator.java:98–111, IntervalQuery.java:171–185 and intervals/matches.rs:603–611,1329–1334

**Commits** · `e6a886daa`

- ConjunctionMatchesIterator.java L98 (`java/queries/src/java/org/apache/lucene/queries/intervals/ConjunctionMatchesIterator.java#L98`) · M32978, M32979, M32980

<a id="pqueries12-pqueries12-singleton-current"></a>
## Pqueries12 singleton current

The singleton view exposes the child's current match once without advancing it. One flag distinguishes the first next from subsequent exhaustion. Rust shares the cursor and stores a query reference for the view.

The wrapper does not snapshot all positional data. It is intended for the current child position.

**Compared paths** · ConjunctionMatchesIterator.java:113–127 and intervals/matches.rs:100–150

**Commits** · `e6a886daa`

- ConjunctionMatchesIterator.java L117 (`java/queries/src/java/org/apache/lucene/queries/intervals/ConjunctionMatchesIterator.java#L117`) · M32981, M32982

<a id="pqueries12-pqueries12-containedby-factory"></a>
## Pqueries12 containedby factory

Both pull alternatives out of the enclosing source, combine unit-extent alternatives, create pairs in small then big order and simplify via OR. Java retains the same small source by reference. Rust constructs an owned clone per surviving outer alternative.

This uses the single-source pull-up path. Its expansion count follows the enclosing alternatives and equality is checked during final simplification. EX167 confirmed by disjunction and cache. With 128 distinct 1 KiB terms as small OR and 512 distinct two-term blocks as big OR, 64 MiB cloned small payload is retained. Comparing small first invokes 130816 pair checks times 16512 term comparisons in same_set, over two billion logical comparisons. Constructor only.

**Compared paths** · ContainedByIntervalsSource.java:28–39, Disjunctions.java:66–94 and intervals/mod.rs:706–721,757–766,1150–1157

**Commits** · `e6a886daa`

- ContainedByIntervalsSource.java L28 (`java/queries/src/java/org/apache/lucene/queries/intervals/ContainedByIntervalsSource.java#L28`) · M32983, M32984

<a id="pqueries12-pqueries12-containedby-match"></a>
## Pqueries12 containedby match

The outer cursor is primed at reset. For each small interval, both move the enclosing cursor until its end reaches the small end, then accept when its start is no later than the small start. Exhaustion clears the active flag.

Inclusive boundaries allow equal extents. Monotone child movement avoids restarting the enclosing search for each candidate.

**Compared paths** · ContainedByIntervalsSource.java:41–67, FilteringIntervalIterator.java:30–60 and intervals/iterators.rs:1477–1506,1518–1528,1542–1567,2271–2274

**Commits** · `e6a886daa`, `f68e9613f`

- ContainedByIntervalsSource.java L41 (`java/queries/src/java/org/apache/lucene/queries/intervals/ContainedByIntervalsSource.java#L41`) · M32985, M32986

<a id="pqueries12-pqueries12-containedby-report"></a>
## Pqueries12 containedby report

Both children constrain the combined interval, but only the small iterator participates in reported offsets and submatches. Rust passes owned copies of both child sources into the all-matches helper before retaining the shared small cursor.

Cloning concerns source construction during match inspection. The ordinary scoring path builds a pair from references.

**Compared paths** · ContainedByIntervalsSource.java:69–75, ConjunctionIntervalsSource.java:70–90 and intervals/matches.rs:1117–1130,1253–1283

**Commits** · `e6a886daa`

- ContainedByIntervalsSource.java L69 (`java/queries/src/java/org/apache/lucene/queries/intervals/ContainedByIntervalsSource.java#L69`) · M32987

