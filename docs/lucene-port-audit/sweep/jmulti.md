# Java collector composition, norms and multi-term policies

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="jmulti-fanout-construction"></a>
## Fanout construction

Both filter missing children, reject an empty set and preserve child order. Equal modes survive. Mixed modes request exhaustive scoring when any child needs scores. Java returns a singleton unwrapped and opts into caching when two children score. Rust stores a wrapper with the combined mode and receives the score as an argument.

The Rust mode is captured at construction. Java’s conditional score cache has no separate lookup cost in the score-by-value interface.

**Compared paths** · MultiCollector.java:38–121,170 and collectors.rs:81–138

**Commits** · `c0ac74bf5`, `ed0f96664`

- MultiCollector.java L38 (`java/core/src/java/org/apache/lucene/search/MultiCollector.java#L38`) · M20713, M20714, M20715, M20716, M20719

<a id="jmulti-leaf-lifecycle"></a>
## Leaf lifecycle

Java omits terminated leaves, forwards weights, controls threshold propagation at scorer installation and can unwrap a safe singleton. Rust uses search state outside the collector. Each callback targets a fixed child list and reads a shared scalar score.

This trait lacks Java’s separate per-leaf termination and weight callbacks. Collectors relying on these hooks require route-specific handling.

**Compared paths** · MultiCollector.java:123–167,180–212 and collectors.rs:14–29,138–205

**Commits** · `c0ac74bf5`

- MultiCollector.java L123 (`java/core/src/java/org/apache/lucene/search/MultiCollector.java#L123`) · M20717, M20718, M20720, M20721, M20722

<a id="jmulti-collection"></a>
## Collection

Java forwards documents and ranges to live children, finishing each on termination and stopping once all have terminated. Ordinary Rust MultiCollector forwards ranges and single documents, reserving batch consumption and bulk count shortcuts for singletons.

Rust cannot remove a child via a Java collection exception. The managed wrapper has a separate implementation. Work generally scales with children times callbacks.

**Compared paths** · MultiCollector.java:215–271 and collectors.rs:138–179,578–605

**Commits** · `c0ac74bf5`, `ed0f96664`

- MultiCollector.java L215 (`java/core/src/java/org/apache/lucene/search/MultiCollector.java#L215`) · M20723, M20724, M20725, M20726

<a id="jmulti-score-floor"></a>
## Score floor

Java stores one monotonically raised floor per child and forwards the minimum when a floor increases. Rust polls children for the minimum when every mode permits TopScores. An unpublished child blocks a shared positive floor.

The Java minimum scan is driven by changes. A Rust scan can recur without a change, but missing floors permit an early return. Singletons delegate directly.

**Compared paths** · MultiCollector.java:279–301 and collectors.rs:179–202,590–605

**Commits** · `c0ac74bf5`, `ed0f96664`

- MultiCollector.java L279 (`java/core/src/java/org/apache/lucene/search/MultiCollector.java#L279`) · M20727, M20728, M20729

<a id="jmulti-manager-reduction"></a>
## Manager reduction

Both require a nonempty manager list, instantiate each manager’s collector and reduce per manager in order. Rust’s nonnullable references avoid the null check and consumed boxes are transposed into per-manager vectors before reduction.

Transposition stores O(managers × slices) handles together. Java builds a temporary list for one manager at a time and also retains original collector groups.

**Compared paths** · MultiCollectorManager.java:32–76 and collectors.rs:555–638

**Commits** · `c0ac74bf5`

- MultiCollectorManager.java L32 (`java/core/src/java/org/apache/lucene/search/MultiCollectorManager.java#L32`) · M20730, M20731, M20732

<a id="jmulti-leaf-sort"></a>
## Leaf sort

Java validates parallel direction and comparator arrays, caches the leading pair and checks keys until a difference. Rust stores direction with each comparator and uses the same lexicographic decision for paging and bottom comparisons. Bottom propagation reaches all keys.

Frequent ties approach the full number of keys. Comparator ordering still depends on missing policies and reader generation.

**Compared paths** · MultiLeafFieldComparator.java:30–79 and top_field.rs:1016–1036,4103–4174,4217–4248

**Commits** · `1ee67dcd9`, `4769ffd88`

- MultiLeafFieldComparator.java L30 (`java/core/src/java/org/apache/lucene/search/MultiLeafFieldComparator.java#L30`) · M20733, M20734, M20735, M20736

<a id="jmulti-leaf-signals"></a>
## Leaf signals

Java copies to every comparator and propagates the scorer. Rust offers lazy per-document scores and dispatches slot copies by type. Both restrict threshold notifications and the competitive iterator to the leading key.

Later keys can break ties without independently proving a safe skip.

**Compared paths** · MultiLeafFieldComparator.java:81–105 and top_field.rs:4083,4176–4215,4250–4282

**Commits** · `1ee67dcd9`, `15b7bc82c`

- MultiLeafFieldComparator.java L81 (`java/core/src/java/org/apache/lucene/search/MultiLeafFieldComparator.java#L81`) · M20737, M20738, M20739, M20740

<a id="jmulti-norm-binding"></a>
## Norm binding

Java binds a similarity, opens available norm columns only when scoring and supplies norm one with no columns. Scalar scoring and explanation share lookup. Rust combines weighted field cursors with a similarity in the scored path and uses unscored Boolean execution otherwise.

The Rust cursor set depends on caller-provided norm maps. EX57 and EX58 cover inconsistent and synthetic norms. A shared Java explanation lookup alone cannot establish Rust explanation parity.

**Compared paths** · MultiNormsLeafSimScorer.java:60–112,146 and exec/extended.rs:1845–1965

**Commits** · `b1446c567`, `e9bee5e6a`

- MultiNormsLeafSimScorer.java L60 (`java/core/src/java/org/apache/lucene/search/MultiNormsLeafSimScorer.java#L60`) · M20741, M20742, M20743, M20746

<a id="jmulti-norm-scoring"></a>
## Norm scoring

Java passes one frequency and norm to the similarity or fills a reusable norm array and scores a buffer in place. Rust has scalar and gathered routes. Its specialized window gathers live docs and weighted frequencies and uses the scalar zero rule. The general combined batch requests the bulk zero rule.

The scoring route matters when total decoded length is exactly zero. Ordinary positive lengths bypass that distinction. Buffer reuse trades retained capacity for fewer allocations.

**Compared paths** · MultiNormsLeafSimScorer.java:120–138 and exec/extended.rs:1564–1577,1798,1810–1838,2139

**Commits** · `e9bee5e6a`, `0bd17818a`

- MultiNormsLeafSimScorer.java L120 (`java/core/src/java/org/apache/lucene/search/MultiNormsLeafSimScorer.java#L120`) · M20744, M20745

<a id="jmulti-norm-cursor"></a>
## Norm cursor

Java’s private values wrapper only supports exact lookup and current value. Its document marker stays at its initial value and movement and cost operations throw. Rust folds exact lookup directly into norm evaluation. Both decode unsigned byte lengths, weight, sum, round and re-encode.

This helper cannot lead iteration. Scalar missing-value handling assumes an appropriate norm exists for the scored document.

**Compared paths** · MultiNormsLeafSimScorer.java:157–200 and exec/extended.rs:1335–1387,1420–1458

**Commits** · `b1446c567`, `0bd17818a`

- MultiNormsLeafSimScorer.java L157 (`java/core/src/java/org/apache/lucene/search/MultiNormsLeafSimScorer.java#L157`) · M20747, M20748, M20749, M20750, M20751, M20752, M20753

<a id="jmulti-norm-buffer"></a>
## Norm buffer

Java accumulates one field at a time into reusable float scratch, using the default for a zero sum. Rust can memoize one or two dense bytes as a key with a distinct unset sentinel. It checks an exact zero separately from a sum rounded to zero. More fields fall back to cursor evaluation.

Repeated byte pairs save repeated decoding. The two-field table has 65,536 u16 slots even for few distinct matches. The fallback retains work proportional to fields times documents.

**Compared paths** · MultiNormsLeafSimScorer.java:202–228 and exec/extended.rs:1270–1390,1398–1458

**Commits** · `0bd17818a`, `e9bee5e6a`

- MultiNormsLeafSimScorer.java L202 (`java/core/src/java/org/apache/lucene/search/MultiNormsLeafSimScorer.java#L202`) · M20754

<a id="jmulti-rewrite-contract"></a>
## Rewrite contract

Java delegates rewrite and terms enumeration through extensible methods and chooses ordinary or blended constant-score wrappers. Rust dispatches source and rewrite enums and visits dictionary terms with a callback. Constant-score streams stay local. Other policies can consult global rewrites.

Supported enum arms bound the comparison. A Java subclass with custom attributes or boosts needs its own mapping. Early settlement can stop expansion.

**Compared paths** · MultiTermQuery.java:58–108,324–334 and extended_query.rs:498–524, exec/extended.rs:2410–2559,2661–2711

**Commits** · `b1446c567`, `956084f52`

- MultiTermQuery.java L58 (`java/core/src/java/org/apache/lucene/search/MultiTermQuery.java#L58`) · M20803, M20804, M20805, M20806, M20827, M20828

<a id="jmulti-top-scoring"></a>
## Top scoring

Both bound the requested number of scoring terms by a clause cap. Java emits boosted SHOULD terms with term states. Rust’s unit-boost sources retain lexicographically smallest keys in a BTreeMap and accumulate document frequency before building the Boolean query.

At most K candidates per leaf suffice for globally smallest K distinct equal-boost keys in sorted order. Arbitrary competitive boosts would require a different argument. EX65 covers local rewrite scope.

**Compared paths** · MultiTermQuery.java:162–186, TopTermsRewrite.java:64 and exec/extended.rs:2574–2620

**Commits** · `b1446c567`, `f272cb854`

- MultiTermQuery.java L162 (`java/core/src/java/org/apache/lucene/search/MultiTermQuery.java#L162`) · M20807, M20808, M20809, M20810, M20811

<a id="jmulti-top-boost-only"></a>
## Top boost only

Java wraps each selected term in constant score then applies its boost. Rust’s unit-boost sources place score-one constant clauses under SHOULD. Multiple matching terms can contribute independently.

Distinct from a single constant wrapper over the entire union. Top-K selection is shared with scoring rewrite. Fuzzy blending uses a separate path.

**Compared paths** · MultiTermQuery.java:255–279 and exec/extended.rs:2574–2608,2634–2647

**Commits** · `b1446c567`

- MultiTermQuery.java L255 (`java/core/src/java/org/apache/lucene/search/MultiTermQuery.java#L255`) · M20817, M20818, M20819, M20820, M20821

<a id="jmulti-source-metadata"></a>
## Source metadata

Java requires a field and rewrite method, defaults to an unknown term count and provides a fresh attribute source for simple enumeration. Base identity compares class, field and rewrite. Rust obtains the field from a typed source and hashes the rewrite and source payload for candidate selection.

Available enumeration state varies by source. A structural fingerprint alone does not replace equality. Java subclasses can refine the base identity.

**Compared paths** · MultiTermQuery.java:283–318,336–352 and extended_query.rs:589–661, query/partial.rs:118–121

**Commits** · `b1446c567`, `3f59e1f06`

- MultiTermQuery.java L283 (`java/core/src/java/org/apache/lucene/search/MultiTermQuery.java#L283`) · M20822, M20823, M20824, M20825, M20826, M20829, M20830, M20831

<a id="jmulti-blended-postings"></a>
## Blended postings

Java keeps expensive iterators using a minimum-cost queue and wraps iterators with dummy scorers. Rust orders seek states by document frequency, opens retained filter legs later and sends low-frequency or displaced states to the union. The shared preprocessing cutoff is 512.

Cost and frequency agree for ordinary postings. The final Rust TermUnion has its own cursor strategy. Queue order alone does not prove identical traversal for different lead costs.

**Compared paths** · MultiTermQueryConstantScoreBlendedWrapper.java:41–138 and exec/multi_term.rs:181–200,273–329

**Commits** · `956084f52`, `ccb9ae7c5`

- MultiTermQueryConstantScoreBlendedWrapper.java L41 (`java/core/src/java/org/apache/lucene/search/MultiTermQueryConstantScoreBlendedWrapper.java#L41`) · M20832, M20835, M20836

<a id="jmulti-ordinary-union"></a>
## Ordinary union

Java replays the collected head, adds postings to a builder and can collapse to one field-covering term. Rust buffers a short head then streams additional states into the union. Without blending all feed the union. A term with frequency equal to field document count settles the search.

The streaming transition requires field, postings input and physical document count. Small heads have separate cache behavior. Range of coverage is documents containing the field.

**Compared paths** · MultiTermQueryConstantScoreWrapper.java:37–90 and exec/multi_term.rs:205–325,337–390

**Commits** · `956084f52`, `27765482a`

- MultiTermQueryConstantScoreWrapper.java L37 (`java/core/src/java/org/apache/lucene/search/MultiTermQueryConstantScoreWrapper.java#L37`) · M20837, M20838, M20839

<a id="jmulti-multi-vector-contract"></a>
## Multi vector contract

Both accept two collections of token vectors and an element similarity. The Rust trait returns a fallible score. Its sum-of-maxima implementation compares each query token against document tokens and checks dimensions.

The Java interface imposes no specific algorithm. For pairwise comparisons the cost grows with both token counts and dimensions.

**Compared paths** · MultiVectorSimilarity.java:39–40 and values_source.rs:1397–1438

**Commits** · `b50ad70cb`

- MultiVectorSimilarity.java L39 (`java/core/src/java/org/apache/lucene/search/MultiVectorSimilarity.java#L39`) · M20840

<a id="jmulti-multiset-traversal"></a>
## Multiset traversal

Java stores counts per unique element, tracks total multiplicity and repeats entries during iteration. Dismax also retains caller order. Rust query vectors keep occurrences directly and construct a temporary count index for order-insensitive comparisons.

Java multiset iteration order is unspecified. Vector storage already includes duplicates. Equality setup depends on how frequently nested queries are compared.

**Compared paths** · Multiset.java:37–71, DisjunctionMaxQuery.java:47–70 and query/equality.rs:15–60,83–106

**Commits** · `3f59e1f06`

- Multiset.java L37 (`java/core/src/java/org/apache/lucene/search/Multiset.java#L37`) · M20841, M20842, M20843, M20844, M20845

<a id="jmulti-multiset-updates"></a>
## Multiset updates

Java clears the map, increments counts on insertion and decrements or deletes on removal. Rust builds counts for one side, consumes occurrences for the other and drops temporary state. Structural buckets require actual equality. Hashing sorts child fingerprints and keeps repeats for multiset groups.

No general mutable multiset is needed for this use. Sorting fingerprints can cost O(n log n) per hash. Singleton and equal ordered leaf cases can bypass indexing in equality.

**Compared paths** · Multiset.java:73–99 and query/equality.rs:15–80, query/partial.rs:13–58

**Commits** · `3f59e1f06`

- Multiset.java L73 (`java/core/src/java/org/apache/lucene/search/Multiset.java#L73`) · M20846, M20847, M20848

