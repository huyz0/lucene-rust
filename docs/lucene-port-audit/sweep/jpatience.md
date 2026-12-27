# Java phrase rewrites, named matches and patience search

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="jpatience-multiplicity-identity"></a>
## Multiplicity identity

Java checks membership by key and compares total size then occurrence counts. Rust compares vector lengths for multiset groups, indexes occurrences as needed and consumes matching counts. It sorts structural child hashes to remove order dependence.

Only set groups deduplicate. Hash representation need not match across languages. Java’s map is retained while Rust can rebuild an index for separate comparisons.

**Compared paths** · Multiset.java:101–119 and query/equality.rs:15–106, query/partial.rs:13–57

**Commits** · `3f59e1f06`

- Multiset.java L101 (`java/core/src/java/org/apache/lucene/search/Multiset.java#L101`) · M20849, M20850, M20851

<a id="jpatience-gram-rewrite"></a>
## Gram rewrite

Both require exact slop, n at least two, three or more terms and adjacent positions for thinning. They retain each nth term and the last with its original index. Rust checks adjacency after widening and clones the phrase on fallback. Java asks the original phrase to rewrite.

Rust builds the resulting phrase in a later step. The optimization assumes actual overlapping grams. Short or gapped phrases retain the full term list.

**Compared paths** · NGramPhraseQuery.java:39–75 and extended_query.rs:451–497, exec/extended.rs:200

**Commits** · `b1446c567`

- NGramPhraseQuery.java L39 (`java/core/src/java/org/apache/lucene/search/NGramPhraseQuery.java#L39`) · M20852, M20853

<a id="jpatience-gram-metadata"></a>
## Gram metadata

Identity includes n and the underlying phrase. Java delegates rendering and access to original terms and positions, visiting the original as a required child. Rust exposes the stored fields, includes both in the structural key and uses generic extended visitor dispatch here.

Separate original-query introspection from term selection for scoring. The reduced phrase need not have the same term count.

**Compared paths** · NGramPhraseQuery.java:77–117 and extended_query.rs:454–464, query/partial.rs:117, query_visitor.rs:509–585

**Commits** · `b1446c567`, `3f59e1f06`, `2e0ed42ae`

- NGramPhraseQuery.java L77 (`java/core/src/java/org/apache/lucene/search/NGramPhraseQuery.java#L77`) · M20854, M20855, M20856, M20857, M20858, M20859, M20860, M20861

<a id="jpatience-named-results"></a>
## Named results

Both carry a name, delegate field access, expose the inner result as a single child and discover names breadth first. Rust uses borrowed nodes in a deque. Java uses a linked work list.

Traversal cost is linear in visited nodes with a frontier bounded by breadth. Rust fields and submatches return vectors.

**Compared paths** · NamedMatches.java:43–86 and matches.rs:237–284

**Commits** · `4f0de322b`

- NamedMatches.java L43 (`java/core/src/java/org/apache/lucene/search/NamedMatches.java#L43`) · M20862, M20863, M20864, M20865, M20866, M20868

<a id="jpatience-named-wrapper"></a>
## Named wrapper

Java keeps names through query rewrite, visitor delegation, string form, equality and hash. A filtering weight wraps only successful matches. Rust’s helper takes named clause pairs at match time and wraps successful leaf results in input order.

The Rust helper covers the flat named optional-clause case. It supplies no general named query identity for arbitrary rewrite trees.

**Compared paths** · NamedMatches.java:93–145 and matches.rs:36–40,1157–1173

**Commits** · `4f0de322b`

- NamedMatches.java L93 (`java/core/src/java/org/apache/lucene/search/NamedMatches.java#L93`) · M20869, M20871, M20872, M20873, M20874, M20875, M20876

<a id="jpatience-range-bounds"></a>
## Range bounds

Both store the field and signed lower and upper bounds directly. Rust owns the field string and exposes the endpoints as fields.

No normalization or traversal occurs here. Bounds validation and range execution belong to the concrete routes.

**Compared paths** · NumericDocValuesRangeQuery.java:29–54 and extended_query.rs:949–963

**Commits** · `b1446c567`

- NumericDocValuesRangeQuery.java L29 (`java/core/src/java/org/apache/lucene/search/NumericDocValuesRangeQuery.java#L29`) · M20877, M20878, M20879, M20880

<a id="jpatience-patience-factories"></a>
## Patience factories

Explicit construction wraps query, saturation threshold and patience. Float and byte helpers mirror threshold 0.995 and maximum of seven and truncated 30 percent of K. Rust retains the delegate directly.

The Rust patience count is unsigned. Ordinary positive Java K fits in the shared domain. Queue saturation is a policy for approximate walks.

**Compared paths** · PatienceKnnVectorQuery.java:56–97,125–137,151–177 and vector_query.rs:2742–2780

**Commits** · `e795e7001`

- PatienceKnnVectorQuery.java L56 (`java/core/src/java/org/apache/lucene/search/PatienceKnnVectorQuery.java#L56`) · M20881, M20882, M20883, M20884, M20887, M20889, M20890, M20891

<a id="jpatience-seeded-patience"></a>
## Seeded patience

Java can wrap a seeded delegate and refresh the seed weight during rewrite. Rust’s internal driver accepts separate seed and collector settings. The inspected public patience helpers supply no first-pass seeds, and the seeded helpers use default collector extras.

Do not confuse user-supplied first-pass seeds with ordinary optimistic re-entry. These public routes alone do not demonstrate combined seeded-patience support.

**Compared paths** · PatienceKnnVectorQuery.java:108–149,297–313 and vector_query.rs:2785–2846,2864,2544–2565

**Commits** · `e795e7001`, `412267c52`

- PatienceKnnVectorQuery.java L108 (`java/core/src/java/org/apache/lucene/search/PatienceKnnVectorQuery.java#L108`) · M20885, M20886, M20888, M20908

<a id="jpatience-delegate-metadata"></a>
## Delegate metadata

Java delegates visits, field, K and filter while including the wrapper settings in equality, hash and description. Rust derives partial equality and debug formatting over its query and settings. Search passes the inner query and segment inputs.

A separate filter mask on a segment is external execution state. Wrapper equality alone does not identify those inputs.

**Compared paths** · PatienceKnnVectorQuery.java:179–189,218–252 and vector_query.rs:2741–2759,2785–2807

**Commits** · `e795e7001`

- PatienceKnnVectorQuery.java L179 (`java/core/src/java/org/apache/lucene/search/PatienceKnnVectorQuery.java#L179`) · M20892, M20897, M20898, M20899, M20900, M20901, M20902

<a id="jpatience-delegate-search"></a>
## Delegate search

Java decorates the collector manager and delegates approximate and exact execution, leaf merge and scorer creation. Rust threads optional patience through the ordinary multi-segment driver into graph collection and retains separate exact scoring.

Only graph work can benefit from the saturation policy. Exact fallback can still visit all accepted vectors.

**Compared paths** · PatienceKnnVectorQuery.java:191–216,254–257 and vector_query.rs:1281–1325,1475–1560,2544–2615

**Commits** · `e795e7001`, `412267c52`

- PatienceKnnVectorQuery.java L191 (`java/core/src/java/org/apache/lucene/search/PatienceKnnVectorQuery.java#L191`) · M20893, M20894, M20895, M20896, M20903

<a id="jpatience-collector-decoration"></a>
## Collector decoration

Java decorates non-null collectors and forwards optimistic support. Rust wraps the chosen top collector at graph execution, optionally under a deadline. It counts saturated steps and distinguishes patience completion from a delegate visit-limit stop.

An optimistic second pass can revisit leaves. The stopping rule is local to a collector and does not prove exhaustive recall.

**Compared paths** · PatienceKnnVectorQuery.java:262–294 and vector_query.rs:1300–1326,2577–2615, knn_collectors.rs:202–279

**Commits** · `e795e7001`, `412267c52`

- PatienceKnnVectorQuery.java L262 (`java/core/src/java/org/apache/lucene/search/PatienceKnnVectorQuery.java#L262`) · M20904, M20905, M20906, M20907

<a id="jpatience-position-advance"></a>
## Position advance

Java resets remaining frequency and reads raw positions from postings. Rust resets an index into decoded positions. Both subtract the query offset, preserve slot order and track repeat group and index. Rust widens position differences to i64.

A cursor advance is constant work after decoding. Position storage belongs to the earlier decoding stage. The Java debugging string reports the remaining count rather than the Rust cursor index.

**Compared paths** · PhrasePositions.java:36–70 and sloppy_phrase.rs:249–274,474–503

**Commits** · `074781688`, `2c5bdad1c`

- PhrasePositions.java L36 (`java/core/src/java/org/apache/lucene/search/PhrasePositions.java#L36`) · M20921, M20922, M20923, M20924

