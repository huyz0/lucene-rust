# Fuzzy matching and HNSW search fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs38-fuzzy_unicode_distance_tests"></a>
## Fuzzy unicode distance tests

Substitution, deletion and adjacent swap examples count Unicode scalars. Invalid bytes are compared through the standalone edit-distance helper.

The malformed pair is identical and the alternative is ASCII. Neither assertion distinguishes lossy replacement from comparing raw bytes.

**Compared paths** · fuzzy/tests.rs:54–72 vs FuzzyAutomatonBuilder.java:50–56,83–88 and Term.java:100–123

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L54 (`crates/lucene-codecs/src/fuzzy/tests.rs#L54`) · M53216, M53217

<a id="pcodecs38-fuzzy_distance_oracle"></a>
## Fuzzy distance oracle

The independent matrix recurrence initializes both axes and optionally reads two diagonals back for a transposition. It provides expected distances for 364 squared pairs over three letters up to length five, with both modes and budgets zero through five and unbounded. Other fixtures compare selected bounded results and both directions of a length mismatch.

These assert results. Early return work and agreement with a Java automaton on larger inputs are separate questions.

**Compared paths** · fuzzy/tests.rs:88–190 vs LevenshteinAutomata.java:134–204 and FuzzyAutomatonBuilder.java:59–68

**Commits** · `536939dfa`, `03b6c7c59`

- tests.rs L88 (`crates/lucene-codecs/src/fuzzy/tests.rs#L88`) · M53218, M53219, M53220, M53221

<a id="pcodecs38-fuzzy_budget_prefix_tests"></a>
## Fuzzy budget prefix tests

Checks edit limits, exact equality, forced prefixes, short candidates, zero and oversized prefix lengths, and multibyte literal prefixes. Repeated-letter examples test insertion and deletion around a fixed prefix.

Distance three is allowed by the low-level matcher. Java FuzzyQuery and Rust search validation limit normal query execution to two.

**Compared paths** · fuzzy/tests.rs:193–267 vs FuzzyQuery.java:95–102 and FuzzyAutomatonBuilder.java:50–56

**Commits** · `776c0d23d`, `eb76a889c`, `03b6c7c59`

- tests.rs L193 (`crates/lucene-codecs/src/fuzzy/tests.rs#L193`) · M53222, M53223, M53224, M53225, M53226, M53227, M53228, M53229

<a id="pcodecs38-fuzzy_similarity_defaults_tests"></a>
## Fuzzy similarity defaults tests

Asserts exact, insertion, deletion and substitution similarity, out-of-range absence, zero or negative raw boost, multibyte length and defaults for edits, prefix, expansions and transpositions.

Raw similarity precedes top-terms selection and boost clamping.

**Compared paths** · fuzzy/tests.rs:272–313 vs FuzzyTermsEnum.java:238–258 and FuzzyQuery.java:54–61

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L272 (`crates/lucene-codecs/src/fuzzy/tests.rs#L272`) · M53230, M53231, M53232, M53233

<a id="pcodecs38-fuzzy_budget_reuse_tests"></a>
## Fuzzy budget reuse tests

Compares helper results for each edit budget, empty-term scores, invalid UTF-8 handling and shared or distinct automaton identities. Checks negative caching, duplicate weight accounting, full eviction and moving a pattern beyond the lifetime of borrowed bytes.

A local map fixture inspects internal weight for one repeated key and one budget-sized key. It does not measure retained allocation.

**Compared paths** · fuzzy/tests.rs:322–450 vs FuzzyTermsEnum.java:120–159,194–219 and FuzzyAutomatonBuilder.java:59–68

**Commits** · `c7fb7416e`, `a0db05b7c`, `17879c70d`, `03b6c7c59`, `774c47c43`

- tests.rs L322 (`crates/lucene-codecs/src/fuzzy/tests.rs#L322`) · M53234, M53235, M53236, M53237

<a id="pcodecs38-fuzzy_distance_api"></a>
## Fuzzy distance api

Decodes both byte inputs to Unicode scalars with a lossy fallback. The unbounded API passes a sentinel and expects a distance. The bounded API returns an optional distance. Both start with fresh scratch.

These standalone utilities offer a distance and budgets beyond Java query matching. Decode cost precedes any length rejection.

**Compared paths** · fuzzy.rs:72–114,139–141 vs FuzzyAutomatonBuilder.java:37–56,83–88 and LevenshteinAutomata.java:134–158

**Commits** · `776c0d23d`, `eb76a889c`, `536939dfa`

- fuzzy.rs L72 (`crates/lucene-codecs/src/fuzzy.rs#L72`) · M53238, M53239, M53240, M53241

<a id="pcodecs38-fuzzy_rolling_rows"></a>
## Fuzzy rolling rows

Length difference can fail before initializing three rows. Each iteration clears one complete row, bounds arithmetic to the allowed diagonal band, and combines insertion, deletion, substitution and optional adjacent transposition with saturating increments.

Working space scales with candidate length. Only arithmetic cells are band-limited. Java obtains distance via progressively smaller accepted languages.

**Compared paths** · fuzzy.rs:146–222 vs FuzzyAutomatonBuilder.java:59–68 and FuzzyTermsEnum.java:238–249

**Commits** · `536939dfa`, `463052801`

- fuzzy.rs L146 (`crates/lucene-codecs/src/fuzzy.rs#L146`) · M53242

<a id="pcodecs38-fuzzy_shared_cache"></a>
## Fuzzy shared cache

One process-wide synchronized map returns shared handles or cached absence. Insert adds key length and DFA heap estimate for a new key and clears the map on crossing the 16 MiB threshold. Java shares across segments through rewrite attributes.

Reuse can save repeated construction for hot terms. Entries and eviction contend across unrelated searches.

**Compared paths** · fuzzy.rs:224–276 vs FuzzyTermsEnum.java:113–159

**Commits** · `a0db05b7c`

- fuzzy.rs L250 (`crates/lucene-codecs/src/fuzzy.rs#L250`) · M53243, M53244, M53245

<a id="pcodecs38-fuzzy_pattern_setup"></a>
## Fuzzy pattern setup

The terms-enum constructor sets the initial empty-term budget to zero. The generic constructor stores the original bytes, decoded scalars, clamped prefix and its encoded length. Ownership conversion moves caches and copies the term only when borrowed.

Visitor and terms-enum budgets differ for the empty query.

**Compared paths** · fuzzy.rs:318–366 vs FuzzyAutomatonBuilder.java:50–56 and FuzzyTermsEnum.java:155–159,194–218

**Commits** · `776c0d23d`, `eb76a889c`, `17879c70d`, `774c47c43`

- fuzzy.rs L318 (`crates/lucene-codecs/src/fuzzy.rs#L318`) · M53246, M53247, M53248

<a id="pcodecs38-fuzzy_compile_ladder"></a>
## Fuzzy compile ladder

Builds Levenshtein states for the suffix after a literal prefix and converts to a UTF-8 DFA. Maximum-budget entries can be shared. Two lower slots initialize on demand. Marking a finite language skips an unnecessary all-suffix check.

The matcher returns no DFA for replacement scalars and over-limit conversion. Java creates the complete terms-enum ladder eagerly.

**Compared paths** · fuzzy.rs:370–419,522–532 vs FuzzyAutomatonBuilder.java:59–77 and FuzzyTermsEnum.java:176–187,194–219

**Commits** · `7867edc49`, `ce1e62a3a`, `a0db05b7c`

- fuzzy.rs L370 (`crates/lucene-codecs/src/fuzzy.rs#L370`) · M53249, M53250, M53251, M53257

<a id="pcodecs38-fuzzy_pattern_predicates"></a>
## Fuzzy pattern predicates

Separates raw equality from suffix distance. The latter checks literal prefix, validates UTF-8, decodes into per-thread scratch and compares suffixes within the requested limit. Boolean wrappers test whether a distance exists.

Scratch persists per thread. Prefix lengths and the matching budget are measured in characters after decoding.

**Compared paths** · fuzzy.rs:422–449,469–505,537–544 vs FuzzyTermsEnum.java:238–249,276–282 and FuzzyAutomatonBuilder.java:50–56

**Commits** · `eb76a889c`, `536939dfa`, `463052801`, `774c47c43`

- fuzzy.rs L422 (`crates/lucene-codecs/src/fuzzy.rs#L422`) · M53252, M53253, M53254, M53255, M53256, M53258, M53259

<a id="pcodecs38-fuzzy_similarity"></a>
## Fuzzy similarity

Uses full term length and candidate codepoint count. Distance zero returns one. Other boosts subtract distance divided by the shorter length from one. Callers with the accepted distance avoid recomputing it.

A nonexact empty side has raw negative infinity. Top-terms selection and subsequent clamping are outside this helper.

**Compared paths** · fuzzy.rs:553–575,600–608 vs FuzzyTermsEnum.java:238–258 and FuzzyAutomatonBuilder.java:79–80

**Commits** · `eb76a889c`, `536939dfa`, `774c47c43`

- fuzzy.rs L553 (`crates/lucene-codecs/src/fuzzy.rs#L553`) · M53260, M53261, M53262, M53263

<a id="pcodecs38-hnsw_line_scorer_tests"></a>
## Hnsw line scorer tests

A one-dimensional scorer uses reciprocal shifted squared distance. It exposes vector count and resets the query by ordinal. A graph helper builds from increasing coordinates at a default seed and returns a fresh scorer.

In-range test ordinals and finite coordinates are assumed. This bypasses codec storage.

**Compared paths** · hnsw/tests.rs:17–37,392–400 vs VectorSimilarityFunction.java:34–45 and HnswGraphBuilder.java:114–124,195–209

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L17 (`crates/lucene-codecs/src/hnsw/tests.rs#L17`) · M53264, M53265, M53266, M53267, M53288

<a id="pcodecs38-hnsw_visited_reset_test"></a>
## Hnsw visited reset test

Asserts unique touched word numbers, emptiness after reset, logical growth and stable word count within allocation slack. Four touched words in a 16-word bitmap and a later full pattern both exceed the dense threshold. A single touched word after growth allows the sparse clear path.

Word count equality alone does not check allocation identity. Java clears or replaces its visitation set.

**Compared paths** · hnsw/tests.rs:50–74 and hnsw.rs:1169–1203 vs HnswGraphSearcher.java:369–379

**Commits** · `56efe64f5`, `03b6c7c59`

- tests.rs L50 (`crates/lucene-codecs/src/hnsw/tests.rs#L50`) · M53268

<a id="pcodecs38-hnsw_queue_tests"></a>
## Hnsw queue tests

Tests score ordering and complemented ID tie ordering on opposite heaps. A capacity-two example refuses a worse third node, admits a better fourth and checks contents and clear.

Only ordinary finite positive similarities.

**Compared paths** · hnsw/tests.rs:77–112 vs NeighborQueue.java:59–156

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L77 (`crates/lucene-codecs/src/hnsw/tests.rs#L77`) · M53269, M53270

<a id="pcodecs38-hnsw_collector_tests"></a>
## Hnsw collector tests

Tracks negative infinity until full, bottom similarity, explicit visit increments to the limit, result order, unlimited collection, popping and clearing. A separate case deliberately bypasses bounded collection to test trimming to k.

Direct queue insertion tests the helper under manually oversized input.

**Compared paths** · hnsw/tests.rs:117–155 vs TopKnnCollector.java:43–75 and AbstractKnnCollector.java:33–66

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L117 (`crates/lucene-codecs/src/hnsw/tests.rs#L117`) · M53271, M53272

<a id="pcodecs38-hnsw_neighbor_order_tests"></a>
## Hnsw neighbor order tests

Checks ordered insertion with ties, capacity failures for both insertion modes and insertion of one unchecked ascending entry at the front or after an equal run. Checks the returned unchecked positions and no work on a second sort.

Rust expects a panic for over-capacity mutation. Java uses an exception.

**Compared paths** · hnsw/tests.rs:160–187,241–266 vs NeighborArray.java:68–106,139–193,258–269

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L160 (`crates/lucene-codecs/src/hnsw/tests.rs#L160`) · M53273, M53274, M53275, M53279, M53280

<a id="pcodecs38-hnsw_diversity_tests"></a>
## Hnsw diversity tests

Two overflow examples position a newcomer near another point and check which node IDs survive. The third verifies a neighbor remains below the pruning threshold.

Only single insertions using one-dimensional positive coordinates are compared.

**Compared paths** · hnsw/tests.rs:201–238 vs NeighborArray.java:112–129,287–333

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L201 (`crates/lucene-codecs/src/hnsw/tests.rs#L201`) · M53276, M53277, M53278

<a id="pcodecs38-hnsw_levels_entry_test"></a>
## Hnsw levels entry test

Checks graph size, maximum node, level membership, entry uniqueness and promotion, neighbor capacities and replaced output storage. Higher-level promotion is attempted with both stale and current expected levels.

The fixture also adds a higher level to an existing node. Java documents top-level-first insertion.

**Compared paths** · hnsw/tests.rs:271–308 vs OnHeapHnswGraph.java:76–101,138–166,193–248,260–270

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L271 (`crates/lucene-codecs/src/hnsw/tests.rs#L271`) · M53281

<a id="pcodecs38-hnsw_renumber_test"></a>
## Hnsw renumber test

Moves three ordinals under a permutation, checks remapped entry point, membership, neighbor IDs, score and empty list, then rejects a wrong length, duplicate, out-of-range, negative and incomplete graph.

In-memory order is checked before any delta coding for index-sorted flush.

**Compared paths** · hnsw/tests.rs:311–343 vs Lucene99HnswVectorsWriter.java:317–350,403–408

**Commits** · `7cdaec8bc`, `03b6c7c59`

- tests.rs L311 (`crates/lucene-codecs/src/hnsw/tests.rs#L311`) · M53282

<a id="pcodecs38-hnsw_parameter_tests"></a>
## Hnsw parameter tests

Asserts panics for zero or overflowing graph degree and negative node or level. Builder errors cover nonpositive or above-format-bound degree and beam values.

Java builder positivity and vector format upper limits live at distinct layers. The low-level graph has its own arithmetic bound.

**Compared paths** · hnsw/tests.rs:347–374,403–423 vs OnHeapHnswGraph.java:76–86,138–166, HnswGraphBuilder.java:195–201 and Lucene99HnswVectorsFormat.java:271–286

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L347 (`crates/lucene-codecs/src/hnsw/tests.rs#L347`) · M53283, M53284, M53285, M53286, M53289

<a id="pcodecs38-hnsw_threshold_test"></a>
## Hnsw threshold test

Asserts a truncated logarithmic visit estimate, bypass of the tiny-graph rule for nonpositive k, and decisions at one, five hundred and five thousand nodes.

Tests threshold helpers rather than writing a graph.

**Compared paths** · hnsw/tests.rs:379–388 vs HnswGraphSearcher.java:56–58 and Lucene99HnswVectorsWriter.java:715–724

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L379 (`crates/lucene-codecs/src/hnsw/tests.rs#L379`) · M53287

<a id="pcodecs38-hnsw_seed_tests"></a>
## Hnsw seed tests

Asserts rejection of empty and out-of-bounds seed lists. Compares known nearest seeds with unseeded results on a multilevel graph. A single visit fixes a far seed. A masked search retains two accepted entries among three supplied.

Seeded calls replace descent and enter the ordinary beam at level zero. Rust validates ordinals directly.

**Compared paths** · hnsw/tests.rs:446–543 vs SeededHnswGraphSearcher.java:37–76 and AbstractHnswGraphSearcher.java:75–107

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L446 (`crates/lucene-codecs/src/hnsw/tests.rs#L446`) · M53291, M53292, M53293

<a id="pcodecs38-hnsw_plain_search_tests"></a>
## Hnsw plain search tests

Checks a singleton entry and exact score. On 200 ordered coordinates, compares four top-three searches to distance sorting. A separate call checks result membership in a mask and another checks early termination at limit one.

These are selected graph and score examples. No recall bound for arbitrary vector distributions follows.

**Compared paths** · hnsw/tests.rs:426–437,549–594 vs HnswGraphSearcher.java:222–269,279–354 and AbstractHnswGraphSearcher.java:75–107

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L426 (`crates/lucene-codecs/src/hnsw/tests.rs#L426`) · M53290, M53294, M53295

