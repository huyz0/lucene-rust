# Parent alignment, scored joins and term sets

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pjoin4-align"></a>
## Align

Align child to previous parent plus one or advance and validate the parent. Stop at either exhausted iterator. Cost is child cost or capped by parent cost times limit.

Rust saturates multiplication. See EX436 on repeated boundary scans.

**Compared paths** · ParentsChildrenBlockJoinQuery.java:384–429 and exec/join.rs:850–951

**Commits** · `e54b44e37`

- ParentsChildrenBlockJoinQuery.java L384 (`java/join/src/java/org/apache/lucene/search/join/ParentsChildrenBlockJoinQuery.java#L384`) · M29533, M29534, M29535, M29536

<a id="pjoin4-score"></a>
## Score

Expose child and parent IDs, cache scores at landing, combine only in scored mode, otherwise return one with unbounded maximum.

Combiner identity and rewrite separate.

**Compared paths** · ParentsChildrenBlockJoinQuery.java:431–451 and exec/join.rs:855–905,953–962

**Commits** · `e54b44e37`

- ParentsChildrenBlockJoinQuery.java L431 (`java/join/src/java/org/apache/lucene/search/join/ParentsChildrenBlockJoinQuery.java#L431`) · M29537, M29538, M29539, M29540

<a id="pjoin4-rewrite"></a>
## Rewrite

Java rewrites both children and reconstructs on change. Rust preserves configured combination and relies on separate preparation passes.

See EX435 and EX439.

**Compared paths** · ParentsChildrenBlockJoinQuery.java:454–464 and join/query.rs:204–252, query.rs:869–895, rescorer.rs:832–919

**Commits** · `e54b44e37`, `aa6b74bca`

- ParentsChildrenBlockJoinQuery.java L454 (`java/join/src/java/org/apache/lucene/search/join/ParentsChildrenBlockJoinQuery.java#L454`) · M29541

<a id="pjoin4-identity"></a>
## Identity

Compare parent producer, selectors and limit. Rust compares combiner name, omits it from structural fingerprint and adds details to debug rendering.

Java compares actual combiner. See EX257.

**Compared paths** · ParentsChildrenBlockJoinQuery.java:466–498 and join/query.rs:255–277, query/partial.rs:181–185

**Commits** · `e54b44e37`, `3f59e1f06`

- ParentsChildrenBlockJoinQuery.java L466 (`java/join/src/java/org/apache/lucene/search/join/ParentsChildrenBlockJoinQuery.java#L466`) · M29542, M29543, M29544, M29545

<a id="pjoin4-point-construction"></a>
## Point construction

Validate width, reject duplicates or descending values, pair each key with a score. Java prefix-codes sorted bytes while Rust keeps individual vectors and parallel scores.

See EX250 for wide sets.

**Compared paths** · PointInSetIncludingScoreQuery.java:90–147 and join/query_time.rs:1265–1334

**Commits** · `5c90b6bee`

- PointInSetIncludingScoreQuery.java L90 (`java/join/src/java/org/apache/lucene/search/join/PointInSetIncludingScoreQuery.java#L90`) · M29546

<a id="pjoin4-point-visit"></a>
## Point visit

Java guards the leaf callback by target field. Rust uses the extended fallback.

See EX437.

**Compared paths** · PointInSetIncludingScoreQuery.java:149–154 and query_visitor.rs:509–585

**Commits** · `5c90b6bee`, `2e0ed42ae`

- PointInSetIncludingScoreQuery.java L149 (`java/join/src/java/org/apache/lucene/search/join/PointInSetIncludingScoreQuery.java#L149`) · M29547

<a id="pjoin4-point-weight"></a>
## Point weight

Validate one dimension and matching width, allocate dense bit and float arrays, intersect then advance to explain. Both ignore weight boost at scorer level.

Rust needs explicit points input. EX438 covers surrounding boost explanation.

**Compared paths** · PointInSetIncludingScoreQuery.java:156–232 and exec/query_join.rs:261–324,809–817

**Commits** · `5c90b6bee`

- PointInSetIncludingScoreQuery.java L156 (`java/join/src/java/org/apache/lucene/search/join/PointInSetIncludingScoreQuery.java#L156`) · M29548, M29549, M29550

<a id="pjoin4-point-scorer"></a>
## Point scorer

Use a set-bit iterator with cost ten, score by current ID and expose infinite maximum. Java declares cacheability, Rust routes through separate cache checks.

Dense per-leaf memory even for sparse hits is shared by both.

**Compared paths** · PointInSetIncludingScoreQuery.java:211–237 and exec/query_join.rs:41–86,311–324, exec/cache.rs:616

**Commits** · `5c90b6bee`

- PointInSetIncludingScoreQuery.java L211 (`java/join/src/java/org/apache/lucene/search/join/PointInSetIncludingScoreQuery.java#L211`) · M29551, M29552, M29553, M29554, M29555

<a id="pjoin4-point-merge"></a>
## Point merge

Advance sorted keys below cell minimum and reject cells past next key, crossing otherwise. First score wins for multi-valued documents, last for single. Value-less visitation is invalid.

Rust flags misuse for later error. Requires sorted one-dimensional visitation.

**Compared paths** · PointInSetIncludingScoreQuery.java:252–325 and exec/query_join.rs:175–256

**Commits** · `5c90b6bee`

- PointInSetIncludingScoreQuery.java L252 (`java/join/src/java/org/apache/lucene/search/join/PointInSetIncludingScoreQuery.java#L252`) · M29556, M29557, M29558, M29559

<a id="pjoin4-point-metadata"></a>
## Point metadata

Java caches point hash and memory estimate and renders numeric values incrementally. Rust renders a temporary string list and compares multiplicity and score bits as well as keys and query.

No corresponding per-query RAM accessor identified. EX434 covers content hashing.

**Compared paths** · PointInSetIncludingScoreQuery.java:328–383 and join/query_time.rs:1060,1338–1369, query/partial.rs:191–195

**Commits** · `5c90b6bee`, `3f59e1f06`

- PointInSetIncludingScoreQuery.java L328 (`java/join/src/java/org/apache/lucene/search/join/PointInSetIncludingScoreQuery.java#L328`) · M29560, M29561, M29562, M29563, M29564, M29565

<a id="pjoin4-producer"></a>
## Producer

Keep query and optional cached mask by segment identity. Cold Rust lookup constructs an uncached leaf context without live filtering. Java prepares at top reader level and uses core keys.

EX253 through EX256 cover preparation, staging and lifetime.

**Compared paths** · QueryBitSetProducer.java:47–89 and join/mod.rs:81–176

**Commits** · `e54b44e37`, `baebcd38f`

- QueryBitSetProducer.java L47 (`java/join/src/java/org/apache/lucene/search/join/QueryBitSetProducer.java#L47`) · M29566, M29567, M29568

<a id="pjoin4-producer-key"></a>
## Producer key

Java uses query equality and hash. Rust derives producer key from formatted debug output.

See EX258 for predicate identity.

**Compared paths** · QueryBitSetProducer.java:91–108 and join/mod.rs:105–134

**Commits** · `e54b44e37`

- QueryBitSetProducer.java L91 (`java/join/src/java/org/apache/lucene/search/join/QueryBitSetProducer.java#L91`) · M29569, M29570, M29571

<a id="pjoin4-seek"></a>
## Seek

Initialize first seek, consume pending target once, end above final term, skip behind keys and return matching seek status. Rust holds sorted bytes rather than indirect ordinals.

Execution copies seek targets and current term into vectors. Java reuses BytesRef views.

**Compared paths** · SeekingTermSetTermsEnum.java:44–100 and join/query_time.rs:773–875, exec/extended.rs:2502–2541

**Commits** · `5c90b6bee`

- SeekingTermSetTermsEnum.java L44 (`java/join/src/java/org/apache/lucene/search/join/SeekingTermSetTermsEnum.java#L44`) · M29572, M29573, M29574

<a id="pjoin4-terms-collect"></a>
## Terms collect

Choose sorted or sorted-set values by multiplicity, collect without scores and expose ordered terms. Rust drains seen ordinals in segment order rather than assigning all IDs on first document encounter.

Consumers must respect the supplied permutation. Collection bodies outside these keys.

**Compared paths** · TermsCollector.java:32–61,80–82,96–99 and join/query_time.rs:343–457

**Commits** · `5c90b6bee`, `107b42380`

- TermsCollector.java L32 (`java/join/src/java/org/apache/lucene/search/join/TermsCollector.java#L32`) · M29575, M29576, M29577, M29578, M29580, M29582

<a id="pjoin4-term-metadata"></a>
## Term metadata

Java retains reader identity and sorted ordinals with precomputed memory estimate. Rust shares sorted arrays, uses array identity then content, includes multiplicity and prints a pointer. Field visitation differs.

No direct RAM accessor identified. See EX251, EX434 and EX437.

**Compared paths** · TermsIncludingScoreQuery.java:61–126 and join/query_time.rs:884–946,982–1002, query/partial.rs:186–190

**Commits** · `5c90b6bee`, `3f59e1f06`

- TermsIncludingScoreQuery.java L61 (`java/join/src/java/org/apache/lucene/search/join/TermsIncludingScoreQuery.java#L61`) · M29583, M29584, M29585, M29586, M29587, M29588, M29589

<a id="pjoin4-term-weight"></a>
## Term weight

No-score requests use a terms query. Otherwise seek each key and estimate cost from maxDoc times dictionary size. Explanation selects the first matching key. A single boosted term join has equivalent value via outer product.

Java reports cacheability directly. Rust cache policy separate. Requires postings input.

**Compared paths** · TermsIncludingScoreQuery.java:128–198 and exec/query_join.rs:149–173,782–807

**Commits** · `5c90b6bee`, `8f84e60f4`

- TermsIncludingScoreQuery.java L128 (`java/join/src/java/org/apache/lucene/search/join/TermsIncludingScoreQuery.java#L128`) · M29590, M29591, M29592, M29593

<a id="pjoin4-term-scorer"></a>
## Term scorer

Both allocate per-document bits and scores, seek sorted terms and walk docs-only postings. Single-value overwrites and multi-value keeps first. Iterate ascending IDs and multiply by boost with infinite upper bound.

Rust reuses non-singleton postings separately. Allocation scales with maxDoc.

**Compared paths** · TermsIncludingScoreQuery.java:207–290 and exec/query_join.rs:41–147

**Commits** · `5c90b6bee`, `8f84e60f4`

- TermsIncludingScoreQuery.java L207 (`java/join/src/java/org/apache/lucene/search/join/TermsIncludingScoreQuery.java#L207`) · M29594, M29595, M29596, M29597, M29598, M29599, M29600, M29601

<a id="pjoin4-term-set"></a>
## Term set

Constant-score blended rewrite over sorted keys. Empty enumeration returns early and visitor gets a leaf. Rust uses slice length and binary search for direct membership.

Seeking enumeration distinct from direct membership.

**Compared paths** · TermsQuery.java:60–100 and join/query_time.rs:721–772, exec/extended.rs:2502–2541

**Commits** · `5c90b6bee`

- TermsQuery.java L60 (`java/join/src/java/org/apache/lucene/search/join/TermsQuery.java#L60`) · M29602, M29603, M29604, M29605

<a id="pjoin4-term-set-key"></a>
## Term set key

Java includes reader context in equality and reports cached memory. Rust compares shared key identity or contents and formats address and count, avoiding full term printing.

Structural hashing still reads contents. See EX434.

**Compared paths** · TermsQuery.java:102–134 and join/query_time.rs:739–760, query/partial.rs:89–92

**Commits** · `5c90b6bee`, `3f59e1f06`

- TermsQuery.java L102 (`java/join/src/java/org/apache/lucene/search/join/TermsQuery.java#L102`) · M29606, M29607, M29608, M29609

<a id="pjoin4-score-collect"></a>
## Score collect

Select single or multivalue reader and average counting by mode. Initialize min and max with infinities, accumulate in host-dependent precision and emit floats truncated to actual term count. Scores passed into collection rather than retaining Java Scorable.

Pinned Java uses double sums. Older host behavior is selectable.

**Compared paths** · TermsWithScoreCollector.java:41–103 and join/query_time.rs:492–524,605–635

**Commits** · `5c90b6bee`, `8f84e60f4`, `765f4159c`

- TermsWithScoreCollector.java L41 (`java/join/src/java/org/apache/lucene/search/join/TermsWithScoreCollector.java#L41`) · M29610, M29611, M29612, M29613, M29614

