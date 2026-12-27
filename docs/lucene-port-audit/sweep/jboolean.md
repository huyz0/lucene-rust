# Java query composition and vector similarity

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="jboolean-jbool-binary-serialize"></a>
## Jbool binary serialize

The registered binary writer emits the field and integer reverse flag, then a 0, 1 or 2 marker for default, missing first or missing last. Rust selects the binary provider from the index sort kind.

Linear in encoded field length. The built-in provider is the comparison target.

**Compared paths** · BinarySortField.java:129–146 and lucene-index/segment_info.rs:1135–1165,1213–1217

**Commits** · `074781688`

- BinarySortField.java L129 (`java/core/src/java/org/apache/lucene/search/BinarySortField.java#L129`) · M19206, M19207

<a id="jboolean-jbool-binary-index"></a>
## Jbool binary index

Java passes a binary DV provider and unsigned byte comparator with configurable null ordering to BinarySorter. Rust reads present bytes, sorts and deduplicates borrowed byte slices, then binary searches for comparable ranks, keeping missing values distinct.

Rust ranking adds a sort over present values plus a search per present document. Applies to stored binary keys without custom subclass transformation.

**Compared paths** · BinarySortField.java:159–182 and lucene-index/index_sorter.rs:82–108,155–169, segment_info.rs:445–470

**Commits** · `ba8be87ee`, `074781688`

- BinarySortField.java L159 (`java/core/src/java/org/apache/lucene/search/BinarySortField.java#L159`) · M19208, M19209, M19210

<a id="jboolean-jbool-binary-search"></a>
## Jbool binary search

Java TermValComparator delegates binary retrieval to the sort-key hook. Rust maps this to StringVal, opens a binary reader, treats absent fields as missing and compares bytes with the configured missing placement.

Direct byte comparisons depend on common-prefix length. These search keys do not use ordinal skipping.

**Compared paths** · BinarySortField.java:184–194 and top_field.rs:752–767,796–802,1042–1059,2848–2874

**Commits** · `1b22f4b95`

- BinarySortField.java L184 (`java/core/src/java/org/apache/lucene/search/BinarySortField.java#L184`) · M19211, M19212

<a id="jboolean-jbool-binary-identity"></a>
## Jbool binary identity

Java includes the provider name and concrete type in equality, contributes the provider to the hash and prints the binary label, reverse and missing markers. Rust records binary identity through the index sort variant and formats it separately.

Search-time conversion uses a StringVal key. Index metadata and search display have separate representations.

**Compared paths** · BinarySortField.java:196–228 and lucene-index/segment_info.rs:360–379,1295–1325, top_field.rs:274,796–802

**Commits** · `074781688`, `1b22f4b95`

- BinarySortField.java L196 (`java/core/src/java/org/apache/lucene/search/BinarySortField.java#L196`) · M19213, M19214, M19215

<a id="jboolean-jbool-bitstream-window"></a>
## Jbool bitstream window

Java caps the unsigned offset plus length at the document sentinel, tracks an exclusive cursor and emits only newly covered bits with the offset restored. Rust exposes masked range iteration and keeps progress in consumers such as the competitive walk.

The Rust primitive requires valid explicit bounds. Remaining range does not guarantee a set bit.

**Compared paths** · BitSetDocIdStream.java:29–48 and lucene-util/fixed_bit_set.rs:894–930, top_field/walk/bits.rs:16–99

**Commits** · `aa3e879ae`, `f2aa49404`

- BitSetDocIdStream.java L29 (`java/core/src/java/org/apache/lucene/search/BitSetDocIdStream.java#L29`) · M19216, M19217, M19218

<a id="jboolean-jbool-bitstream-count"></a>
## Jbool bitstream count

Java advances the stream over the counted interval and returns zero for nonincreasing bounds. Rust uses word popcounts over explicit ranges and can include a live mask or stop at a requested number of hits.

Linear in words covered, with a final selection inside one word for bounded counting.

**Compared paths** · BitSetDocIdStream.java:50–60 and lucene-util/fixed_bit_set.rs:613–636, exec/bulk.rs:1344–1381

**Commits** · `aa3e879ae`, `bf7a187ff`

- BitSetDocIdStream.java L50 (`java/core/src/java/org/apache/lucene/search/BitSetDocIdStream.java#L50`) · M19219

<a id="jboolean-jbool-bitstream-array"></a>
## Jbool bitstream array

Both emit ascending offset-adjusted IDs up to buffer capacity. Java advances to one past the last copied ID on a full buffer and otherwise advances to the requested ceiling. Rust enumerates low bits of masked words and returns the count.

Rust callers manage the next range start. Word and emitted-bit work is bounded by the range and output room.

**Compared paths** · BitSetDocIdStream.java:62–74 and lucene-util/fixed_bit_set.rs:879–892,908–930

**Commits** · `aa3e879ae`, `690b512c4`

- BitSetDocIdStream.java L62 (`java/core/src/java/org/apache/lucene/search/BitSetDocIdStream.java#L62`) · M19220

<a id="jboolean-jbool-blend-build"></a>
## Jbool blend build

Java grows term, boost and optional TermStates arrays with per-add clause checks and copies used prefixes at build. Rust collects owned field, byte and boost tuples, checks the final length then sorts. Both offer DisMax with tie 0.01 as the default rewrite.

Rust takes explicit boosts and rewrite and has no per-tuple caller TermStates slot. Builder storage is linear in terms and payload.

**Compared paths** · BlendedTermQuery.java:59–114 and extended_query.rs:675–710

**Commits** · `b1446c567`

- BlendedTermQuery.java L59 (`java/core/src/java/org/apache/lucene/search/BlendedTermQuery.java#L59`) · M19221, M19222, M19223, M19224, M19225, M19226

<a id="jboolean-jbool-blend-mode"></a>
## Jbool blend mode

Java rewrite strategies create a SHOULD Boolean query or DisMax. Rust represents both as enum variants and composes the children directly, specializing empty and single-child DisMax cases and controlling competitive score propagation by tie and score mode.

Linear setup in child count. Java permits additional rewrite subclasses.

**Compared paths** · BlendedTermQuery.java:127–172 and extended_query.rs:666–679, exec/extended.rs:2175–2218

**Commits** · `b1446c567`, `d3f326980`

- BlendedTermQuery.java L127 (`java/core/src/java/org/apache/lucene/search/BlendedTermQuery.java#L127`) · M19227, M19228, M19229, M19230, M19231

<a id="jboolean-jbool-blend-mode-identity"></a>
## Jbool blend mode identity

Java compares the strategy class and tie value and hashes float bits. Rust uses derived enum partial equality and includes the tie digest on the DisMax branch.

Constant work. The comparison concerns semantics of the tie parameter, not matching hash integers.

**Compared paths** · BlendedTermQuery.java:174–186 and extended_query.rs:666–673, query/partial.rs:122–129

**Commits** · `b1446c567`, `3f59e1f06`

- BlendedTermQuery.java L174 (`java/core/src/java/org/apache/lucene/search/BlendedTermQuery.java#L174`) · M19232, M19233

<a id="jboolean-jbool-blend-order"></a>
## Jbool blend order

Java uses an in-place merge sorter comparing terms while swapping boosts and contexts in lockstep. Rust stable-sorts tuples by field and term bytes so boost movement follows the tuple.

Sort cost depends on term count and shared prefixes. Java field names use UTF-16 ordering and Rust strings use UTF-8.

**Compared paths** · BlendedTermQuery.java:197–229 and extended_query.rs:693–710

**Commits** · `b1446c567`

- BlendedTermQuery.java L197 (`java/core/src/java/org/apache/lucene/search/BlendedTermQuery.java#L197`) · M19234, M19235, M19236

<a id="jboolean-jbool-blend-identity"></a>
## Jbool blend identity

Java compares and hashes terms, contexts, boost arrays and rewrite. Rust derives structural equality for sorted boosted terms and rewrite, and hashes field, bytes, boost and applicable tie for query lookups.

Linear payload comparison. Java context identity has no direct field in the Rust value.

**Compared paths** · BlendedTermQuery.java:231–251 and extended_query.rs:685–691, query/partial.rs:122–129

**Commits** · `b1446c567`, `3f59e1f06`

- BlendedTermQuery.java L231 (`java/core/src/java/org/apache/lucene/search/BlendedTermQuery.java#L231`) · M19237, M19238, M19239

<a id="jboolean-jbool-blend-display"></a>
## Jbool blend display

Java renders a field-relative list of term queries with nonunit boosts inside Blended parentheses. The Rust generic extended-query description uses its variant name for this shape.

Java formatting scales with rendered payload. The Rust description is a type label.

**Compared paths** · BlendedTermQuery.java:253–268 and explain.rs:377–398, extended_query.rs:220

**Commits** · `b1446c567`

- BlendedTermQuery.java L253 (`java/core/src/java/org/apache/lucene/search/BlendedTermQuery.java#L253`) · M19240

<a id="jboolean-jbool-blend-stats"></a>
## Jbool blend stats

Java builds or reuses reader-compatible TermStates, folds maximum DF and summed TTF and registers each available leaf state with those artificial frequencies. Rust collects terms for global stats, repeats the fold when building leaf children and constructs per-term scorers using those stats and multiplied boosts.

Up to terms times leaves state work. Missing cursors are skipped. Non-scoring children need only documents.

**Compared paths** · BlendedTermQuery.java:270–302,314–332 and exec/extended.rs:152–156,2224–2288

**Commits** · `b1446c567`, `d3f326980`

- BlendedTermQuery.java L270 (`java/core/src/java/org/apache/lucene/search/BlendedTermQuery.java#L270`) · M19241, M19243

<a id="jboolean-jbool-blend-visit"></a>
## Jbool blend visit

Java filters terms by accepted field and issues one SHOULD subvisitor batch when nonempty. Rust has a statistics-specific extraction pass and a separate extended-query visitor whose default action is a leaf visit.

The statistics pass and public visitor serve separate consumers. TermCollector accumulates consume_terms callbacks.

**Compared paths** · BlendedTermQuery.java:304–312 and query_visitor.rs:180–190,215–222,509–585,733–737, exec/extended.rs:152–156

**Commits** · `2e0ed42ae`, `b1446c567`

- BlendedTermQuery.java L304 (`java/core/src/java/org/apache/lucene/search/BlendedTermQuery.java#L304`) · M19242

<a id="jboolean-jbool-occurrence-symbols"></a>
## Jbool occurrence symbols

The four occurrence prefixes agree. Required scoring gets plus, filter gets hash, optional is unmarked and prohibited gets minus. Rust attaches the prefix while describing each group.

The symbols encode occurrence. Cross-group insertion order is a separate representation issue.

**Compared paths** · BooleanClause.java:29–66 and explain.rs:438–456, query_visitor.rs:30–37

**Commits** · `eb76a889c`, `01ac19e45`

- BooleanClause.java L29 (`java/core/src/java/org/apache/lucene/search/BooleanClause.java#L29`) · M19267, M19268, M19269, M19270

<a id="jboolean-jbool-occurrence-roles"></a>
## Jbool occurrence roles

Java checks the query and occurrence are nonnull and exposes role predicates. Rust uses owned clauses in typed groups. Must and filter are required, must and should can score and must-not prohibits.

The group fixes the occurrence, avoiding a separate optional reference and role checks on each member.

**Compared paths** · BooleanClause.java:71–86 and query.rs:999–1053, exec/build.rs:1039–1074

**Commits** · `eb76a889c`, `1ed26e29b`

- BooleanClause.java L71 (`java/core/src/java/org/apache/lucene/search/BooleanClause.java#L71`) · M19271, M19272, M19273, M19274

<a id="jboolean-jbool-builder"></a>
## Jbool builder

Java checks capacity before individual or bulk appends, stores an integer minimum and snapshots a clause array at build. Rust initializes default clause vectors and a minimum, with a separate nested clause count on checked searcher rewrite.

Direct vector mutation has different validation timing from Java Builder. Storage grows with appended clauses.

**Compared paths** · BooleanQuery.java:48–121 and query.rs:999–1053,1461–1464, index_searcher.rs:1139–1211

**Commits** · `eb76a889c`, `c02282d5a`, `774c47c43`

- BooleanQuery.java L48 (`java/core/src/java/org/apache/lucene/search/BooleanQuery.java#L48`) · M19275, M19276, M19277, M19278, M19279, M19280

<a id="jboolean-jbool-storage"></a>
## Jbool storage

Java exposes an immutable ordered list and unmodifiable per-occurrence views built as two multisets and two sets. Rust exposes four occurrence vectors and the minimum directly. Group equality handles duplicate semantics separately from traversal.

Linear construction. Rust retains within-group order only, with no interleaved list to iterate.

**Compared paths** · BooleanQuery.java:129–159,207–210 and query.rs:988–1053, query/equality.rs:81–96

**Commits** · `eb76a889c`, `3f59e1f06`

- BooleanQuery.java L129 (`java/core/src/java/org/apache/lucene/search/BooleanQuery.java#L129`) · M19281, M19282, M19283, M19284, M19288

<a id="jboolean-jbool-disjunction-shape"></a>
## Jbool disjunction shape

Both identify all-optional clauses with a minimum of at most one. Java adds a two-term predicate for counting and Rust pattern matches the two optional operands before checking unscored forms.

Shape checks are constant time before examining wrappers.

**Compared paths** · BooleanQuery.java:165–175 and query.rs:1468–1473, weight_count.rs:720–741

**Commits** · `c02282d5a`, `170fa36f9`

- BooleanQuery.java L165 (`java/core/src/java/org/apache/lucene/search/BooleanQuery.java#L165`) · M19285, M19286

<a id="jboolean-jbool-disjunction-count"></a>
## Jbool disjunction count

Java creates two term queries with reusable states and their conjunction, using inclusion-exclusion without deletions when the smaller count is under one tenth of the larger. Rust opens two docs-only cursors and subtracts the intersection for an eligible unmasked leaf with smaller DF below maxDoc divided by 32.

The Rust density gate is leaf-relative. Live masks may select a direct merge and dense inputs may select bit windows. The Java helper builds queries for its caller.

**Compared paths** · BooleanQuery.java:181–199, IndexSearcher.java:512–526 and weight_count.rs:700–713,743–836

**Commits** · `170fa36f9`

- BooleanQuery.java L181 (`java/core/src/java/org/apache/lucene/search/BooleanQuery.java#L181`) · M19287

<a id="jboolean-jbool-unscored"></a>
## Jbool unscored

Both retain optional clauses when needed to match, convert required scoring clauses to filters, strip boost and constant wrappers and descend into nested booleans without invoking general rewrite. Rust mutates buckets in place and reports changes explicitly.

A traversal of the surviving subtree. Rust can clear redundant optional clauses before descending.

**Compared paths** · BooleanQuery.java:214–259 and query.rs:2442–2479

**Commits** · `3f59e1f06`

- BooleanQuery.java L214 (`java/core/src/java/org/apache/lucene/search/BooleanQuery.java#L214`) · M19289

<a id="jboolean-jbool-weight"></a>
## Jbool weight

Java allocates BooleanWeight with query, searcher, mode and boost. Rust stages per-leaf occurrence groups, propagates mode and boost and supplies child costs to scorer composition or specialized bulk dispatch.

The Java factory itself delegates. Scorer costs depend on the selected branch.

**Compared paths** · BooleanQuery.java:261–265 and exec/build.rs:1039–1074,1217–1251, exec/bulk.rs:1773–1794

**Commits** · `1ed26e29b`

- BooleanQuery.java L261 (`java/core/src/java/org/apache/lucene/search/BooleanQuery.java#L261`) · M19290

<a id="jboolean-jbool-visit"></a>
## Jbool visit

Both request an outer MUST visitor, send required scoring children to it directly, then request nested visitors for each nonempty filter, optional and prohibited group.

Rust walks stored vectors. Java walks occurrence sets, which collapse duplicate filters and exclusions before traversal.

**Compared paths** · BooleanQuery.java:659–676 and query_visitor.rs:451–472

**Commits** · `01ac19e45`

- BooleanQuery.java L659 (`java/core/src/java/org/apache/lucene/search/BooleanQuery.java#L659`) · M19292

<a id="jboolean-jbool-render"></a>
## Jbool render

Both parenthesize nested booleans and wrap the entire query with a minimum suffix when positive. Java visits insertion order. Rust joins formatted clauses in occurrence order.

Rendering scales with child text. The Rust helper builds intermediate strings.

**Compared paths** · BooleanQuery.java:679–716 and explain.rs:438–457,498–504

**Commits** · `eb76a889c`, `59f2e9b84`, `c49f72709`

- BooleanQuery.java L679 (`java/core/src/java/org/apache/lucene/search/BooleanQuery.java#L679`) · M19293

<a id="jboolean-jbool-equality"></a>
## Jbool equality

Both include minimum should match and compare scoring groups as multisets and non-scoring groups as sets. Rust has singleton and same-order shortcuts and otherwise indexes occurrences. For hashing it sorts child digests and deduplicates set digests. Java caches a nonzero hash on its immutable object.

Rust digest sorting can cost n log n per wide group plus subtree hashing. Actual equality resolves digest collisions.

**Compared paths** · BooleanQuery.java:738–763 and query/equality.rs:14–96

**Commits** · `3f59e1f06`

- BooleanQuery.java L738 (`java/core/src/java/org/apache/lucene/search/BooleanQuery.java#L738`) · M19295, M19296, M19297

<a id="jboolean-jbool-byte-adaptive"></a>
## Jbool byte adaptive

Java overloads forward a nonnull byte target, result threshold, decay, optional filter and strategy. Rust stores an owned byte vector in a generic query with optional traversal threshold, rejects NaN result or decay and enforces decay in the unit interval. Default decay is 0.5.

Rust supplies filters through leaf input and uses the default HNSW zero filtered-search threshold. The Java constructor also accepts another strategy.

**Compared paths** · ByteVectorSimilarityQuery.java:57–108,230–239, AbstractVectorSimilarityQuery.java:45–112 and vector_query.rs:2932–2950,2972–2998,3203–3231

**Commits** · `e795e7001`, `aca8c648f`

- ByteVectorSimilarityQuery.java L57 (`java/core/src/java/org/apache/lucene/search/ByteVectorSimilarityQuery.java#L57`) · M19364, M19365, M19366, M19367, M19377

<a id="jboolean-jbool-byte-text"></a>
## Jbool byte text

Java prints the supplied field argument, first signed target byte, result threshold, filter and either decay or traversal threshold. Rust derives Debug over a generic query carrying all target bytes.

Debug output grows with dimension. No Java-format renderer is declared on the Rust query.

**Compared paths** · ByteVectorSimilarityQuery.java:110–120,204–214 and vector_query.rs:2932–2945

**Commits** · `e795e7001`, `aca8c648f`

- ByteVectorSimilarityQuery.java L110 (`java/core/src/java/org/apache/lucene/search/ByteVectorSimilarityQuery.java#L110`) · M19368, M19374

<a id="jboolean-jbool-byte-explicit"></a>
## Jbool byte explicit

Fixed-threshold construction sets decay zero and rejects a traversal threshold greater than the result threshold. Java single-threshold overloads pass the same value twice, which Rust callers can express directly.

Both use a strict greater-than validation. The fixed strategy is deprecated in Java.

**Compared paths** · ByteVectorSimilarityQuery.java:144–195 and vector_query.rs:2951–2969

**Commits** · `aca8c648f`

- ByteVectorSimilarityQuery.java L144 (`java/core/src/java/org/apache/lucene/search/ByteVectorSimilarityQuery.java#L144`) · M19369, M19370, M19371, M19372

<a id="jboolean-jbool-byte-collector"></a>
## Jbool byte collector

Java supplies an explicit collector factory using both thresholds and the visit limit. Rust selects explicit or adaptive collectors by the optional traversal value, limits filtered graph visits by cardinality and uses exact fallback after early termination unless stopped.

Only the threshold-query path is covered here. Exact work depends on accepted vectors and ordinal enumeration.

**Compared paths** · ByteVectorSimilarityQuery.java:197–202, AbstractVectorSimilarityQuery.java:186–248 and vector_query.rs:3197–3254

**Commits** · `e795e7001`, `aca8c648f`, `0f0aa1e0c`

- ByteVectorSimilarityQuery.java L197 (`java/core/src/java/org/apache/lucene/search/ByteVectorSimilarityQuery.java#L197`) · M19373

<a id="jboolean-jbool-byte-identity"></a>
## Jbool byte identity

Java combines superclass and byte-array equality with Float.compare on the explicit traversal threshold and appends its hash. Rust derives PartialEq over field, target, result, decay and optional traversal threshold.

Rust filters are supplied separately. Ordinary float equality and Java Float.compare differ for signed zero and NaN.

**Compared paths** · ByteVectorSimilarityQuery.java:216–227,265–275 and vector_query.rs:2932–2945

**Commits** · `e795e7001`, `aca8c648f`

- ByteVectorSimilarityQuery.java L216 (`java/core/src/java/org/apache/lucene/search/ByteVectorSimilarityQuery.java#L216`) · M19375, M19376

<a id="jboolean-jbool-byte-scorer"></a>
## Jbool byte scorer

Java obtains leaf byte vectors and a target scorer or returns null. Rust checks field and encoding, maps ordinals to documents, creates the byte scorer and executes the leaf search. Exact matching retains scores at or above the threshold.

Java's exact supplier keeps the current score during traversal. Rust's leaf helper returns a vector of hit pairs.

**Compared paths** · ByteVectorSimilarityQuery.java:241–248, AbstractVectorSimilarityQuery.java:344–392 and vector_query.rs:3092–3113,3165–3177,3255–3291

**Commits** · `e795e7001`, `0f0aa1e0c`

- ByteVectorSimilarityQuery.java L241 (`java/core/src/java/org/apache/lucene/search/ByteVectorSimilarityQuery.java#L241`) · M19378

