# Leaf match dispatch, structural keys and query fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="qidentity-leaf-adapter"></a>
## Leaf adapter

OpenSegment supplies field options, available position inputs, occurrence lookup and expansion to the common match interface. Generic expansions discard boosts. Fuzzy queries run a separate selection on the segment.

This interface is leaf-local. A reader-wide caller must retain global term choices as EX97 illustrates.

**Compared paths** · matches.rs:555–586, Weight.java:78–95 and TermQuery.java:98–111

**Commits** · `4f0de322b`, `17879c70d`

- matches.rs L555 (`crates/lucene-search/src/matches.rs#L555`) · M78218, M78219, M78220, M78221, M78222, M78223, M78224

<a id="qidentity-codec-routing"></a>
## Codec routing

Interval and span queries obtain specialized match iterators. A span needing rewrite gets a temporary single-leaf searcher. The generic case builds an unscored scorer, advances exactly and returns a marker without terms. Java explicitly uses a lead estimate of one and verifies two-phase candidates.

The temporary leaf context omits global statistics and live masking. The marker answers membership only. Span occurrence retention is addressed by EX49.

**Compared paths** · matches.rs:590–672, Weight.java:78–95 and SpanWeight.java:265–318

**Commits** · `4f0de322b`, `17879c70d`, `b9f8ad9a0`

- matches.rs L590 (`crates/lucene-search/src/matches.rs#L590`) · M78225, M78226, M78227

<a id="qidentity-term-postings"></a>
## Term postings

Positional fields use per-document occurrences. For a non-positional term the Rust adapter can advance a lazy postings cursor or binary search decoded postings, then synthesizes absent positions. Java holds the cursor and remaining count.

The initial seek and subsequent materialization have different costs. EX137 covers a high-frequency document.

**Compared paths** · matches.rs:678–742, TermQuery.java:98–111 and TermMatchesIterator.java:32–45

**Commits** · `4f0de322b`, `db6423472`

- matches.rs L678 (`crates/lucene-search/src/matches.rs#L678`) · M78228, M78229

<a id="qidentity-exact-alignment"></a>
## Exact alignment

Both advance the lead once and align remaining slots to the lead position minus its offset plus theirs. On overshoot they jump the lead forward and retry. Rust collects both end positions and the outside offsets for every match.

The cursors advance monotonically. Work also depends on repeated checks of earlier slots. EX119 covers retained output.

**Compared paths** · matches.rs:753–821 and ExactPhraseMatcher.java:134–182

**Commits** · `4f0de322b`

- matches.rs L753 (`crates/lucene-search/src/matches.rs#L753`) · M78230, M78231, M78232

<a id="qidentity-phrase-adaptation"></a>
## Phrase adaptation

Empty phrases fail. A single term delegates to term matches and one alternative slot to optional clauses. For larger inputs Rust gathers and orders each slot, passes explicit offsets to exact or sloppy alignment and copies the spans for each iterator. Java probes one match and continues the matcher lazily.

Storage includes occurrences and returned spans. Sloppy matching also splits positions and offsets. See EX118 and EX119 for concrete cases.

**Compared paths** · matches.rs:825–961, PhraseQuery.java:304–316, MultiPhraseQuery.java:181–211 and PhraseWeight.java:106–157

**Commits** · `4f0de322b`, `b9f8ad9a0`

- matches.rs L825 (`crates/lucene-search/src/matches.rs#L825`) · M78233, M78234, M78235

<a id="qidentity-expansion-matches"></a>
## Expansion matches

Rust passes ordinary and fuzzy expansions into the same per-term occurrence gather, shares arrays and creates a disjunction of term iterators. Java can defer probing further expansions after a first successful match.

Work follows expanded term count even on an existence check. See EX97 for winner scope and EX98 for eager processing.

**Compared paths** · matches.rs:966–1024, AbstractMultiTermQueryConstantScoreWrapper.java:203–225 and DisjunctionMatchesIterator.java:82–125

**Commits** · `4f0de322b`, `17879c70d`

- matches.rs L966 (`crates/lucene-search/src/matches.rs#L966`) · M78236, M78237, M78238

<a id="qidentity-match-dispatch"></a>
## Match dispatch

The global adapter translates the document to its leaf. Direct dispatch unwraps boosts and constants, combines matching disjuncts and handles synonyms as a term set. The child join delegates to its parent as Java inherits FilterWeight.matches. The parents-and-children form asks both weights. Class labels use a fixed match with fallback.

The leaf adapter receives no global expansion state. A class label is diagnostic and cannot serve as a query identity.

**Compared paths** · matches.rs:1077–1199, DisjunctionMaxQuery.java:122–132, FilterWeight.java, ParentsChildrenBlockJoinQuery.java:249–260

**Commits** · `4f0de322b`, `17879c70d`, `d4f3ac57c`

- matches.rs L1077 (`crates/lucene-search/src/matches.rs#L1077`) · M78241, M78242, M78244

<a id="qidentity-partial-index"></a>
## Partial index

The Rust index buckets structural hashes and compares full clauses inside each bucket before reusing a slot. Lookup and contains share the check. Non-reflexive values are not repeatedly appended to a populated bucket. Java uses query objects as map keys.

Expected lookup includes the cost of hashing the whole clause. A large collision bucket can require linear comparisons per insertion. Java caches Boolean hashes.

**Compared paths** · query/partial.rs:17–55, query.rs:1345–1415 and BooleanQuery.java:470–499,734–762

**Commits** · `3f59e1f06`

- partial.rs L17 (`crates/lucene-search/src/query/partial.rs#L17`) · M78922, M78923, M78924, M78925

<a id="qidentity-hash-components"></a>
## Hash components

The helpers normalize signed float zeros, include slice lengths and recursively hash child clauses. Multi-term variants are separated by discriminant and include automaton, pattern or source-query data where applicable.

Cost scales with bytes and nested input. Hash agreement alone does not establish equality.

**Compared paths** · query/partial.rs:60–94 and BooleanQuery.java:734–762

**Commits** · `3f59e1f06`

- partial.rs L60 (`crates/lucene-search/src/query/partial.rs#L60`) · M78926, M78927, M78928, M78929

<a id="qidentity-extended-identity"></a>
## Extended identity

The extended dispatcher hashes the variant then selected state. Ranges and patterns use structural keys, joins include source clauses, vectors include numeric bits and some handles use pointer identity. Functions and covering queries rely on descriptions or debug renderings in several arms.

Partial hashes can collide safely only when the subsequent equality check distinguishes the objects. EX144 and EX155 identify two exceptions. Sorting covering strings also requires storage for their text.

**Compared paths** · query/partial.rs:98–331, BooleanQuery.java:734–762, CoveringQuery.java:100–107 and FunctionRangeQuery.java:115–124

**Commits** · `3f59e1f06`

- partial.rs L98 (`crates/lucene-search/src/query/partial.rs#L98`) · M78930

<a id="qidentity-recursive-visitation"></a>
## Recursive visitation

Visitor events preserve occurrence, guards and child structure. Span keys recurse in operand order and include bounds, slop, ordering, fields and term rewrite inputs. Payload scoring includes the inner span and score-inclusion flag.

Partial keys can omit other distinctions. Equality still runs within each bucket. Traversal costs follow the size and depth of the tree.

**Compared paths** · query/partial.rs:333–410, SpanNearQuery.java and SpanOrQuery.java

**Commits** · `3f59e1f06`

- partial.rs L333 (`crates/lucene-search/src/query/partial.rs#L333`) · M78931, M78932

<a id="qidentity-interval-key"></a>
## Interval key

Interval keys distinguish operators, positional bounds and multi-term patterns. Disjunction sorts and deduplicates child hashes after including length, consistent with the length and mutual membership checks. Other composite lists retain order.

Disjunction hashing requires a temporary array and sorting. Full equality can compare children across the two lists.

**Compared paths** · query/partial.rs:412–518, intervals/mod.rs:324–422 and DisjunctionIntervalsSource.java

**Commits** · `3f59e1f06`

- partial.rs L412 (`crates/lucene-search/src/query/partial.rs#L412`) · M78933

<a id="qidentity-test-term-boolean"></a>
## Test term boolean

Checks term field and byte identity, conversion to a clause, empty occurrence lists, nested Boolean ownership, minimum optional count and unwrapping a sole required term. Rust boxes nested Boolean nodes where Java stores Query references.

These construction checks do not cover mixed filter multiplicities or actual document traversal.

**Compared paths** · query/tests.rs:5–87,322–325, TermQuery.java and BooleanQuery.java:45–132,300–338

**Commits** · `cf85e49ba`

- tests.rs L5 (`crates/lucene-search/src/query/tests.rs#L5`) · M78934, M78935, M78936, M78937, M78938, M78939, M78940, M78941, M78942, M78971

<a id="qidentity-test-phrase"></a>
## Test phrase

Verifies ordered term bytes, default and configured slop, conversion to a required clause and inequality for changed inputs. The checks construct implicit positions.

Equivalent explicit offsets are outside the fixture. See EX27.

**Compared paths** · query/tests.rs:90–146 and PhraseQuery.java:204–238,612–632

**Commits** · `cf85e49ba`

- tests.rs L90 (`crates/lucene-search/src/query/tests.rs#L90`) · M78943, M78944, M78945, M78946, M78947, M78948

<a id="qidentity-test-wrappers"></a>
## Test wrappers

Checks the owned inner clause and boost or stored constant, boxing, and elimination of a boost around a no-hit or empty Boolean query. Java propagates the boost through weight construction.

Shape and rewrite checks do not compare scored values.

**Compared paths** · query/tests.rs:149–186, ConstantScoreQuery.java and BoostQuery.java:75–101

**Commits** · `cf85e49ba`

- tests.rs L149 (`crates/lucene-search/src/query/tests.rs#L149`) · M78949, M78950, M78951, M78952, M78953

<a id="qidentity-test-universal"></a>
## Test universal

Checks explicit maxDoc on the Rust universal query, reason defaults and replacement for the empty query and both conversions. Java derives maxDoc from the active leaf.

No live-doc mask or replacement of the leaf bound is exercised.

**Compared paths** · query/tests.rs:189–216, MatchAllDocsQuery.java:39–57 and MatchNoDocsQuery.java

**Commits** · `cf85e49ba`

- tests.rs L189 (`crates/lucene-search/src/query/tests.rs#L189`) · M78954, M78955, M78956, M78957, M78958

<a id="qidentity-test-patterns"></a>
## Test patterns

Prefix and regexp fixtures check stored input, equality and required-clause conversion. Fuzzy cases verify defaults for edit distance, common prefix and transpositions, changes to those three settings and wrapping as a clause.

The fuzzy default assertion omits max expansions. These cases cannot validate reader-level term selection.

**Compared paths** · query/tests.rs:219–319, PrefixQuery.java, FuzzyQuery.java:54–65 and RegexpQuery.java

**Commits** · `cf85e49ba`

- tests.rs L219 (`crates/lucene-search/src/query/tests.rs#L219`) · M78959, M78960, M78961, M78962, M78963, M78964, M78965, M78966, M78967, M78968, M78969, M78970

