# Rust explanation fixtures and their reference contracts

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="qexplain-score-oracle"></a>
## Score oracle

The test collector preserves every ID and score in order for comparing the Rust scorer and explanation. Java uses a scorer positioned on the requested document for the Boolean explanation itself.

Capture storage is linear in hits and test-only. Agreement between two Rust paths cannot by itself establish Java parity.

**Compared paths** · explain/tests.rs:22–24 and BooleanWeight.java:120–131

**Commits** · `cf85e49ba`

- tests.rs L22 (`crates/lucene-search/src/explain/tests.rs#L22`) · M75785

<a id="qexplain-binary-fixture"></a>
## Binary fixture

The fixture reads the manifest ID, suffix and maxDoc, opens field metadata and block-tree files and keeps document, position and payload bytes alive for separate input handles. It supplies the posting capabilities Java gets through a leaf reader.

Fixture I/O and panic-on-error behavior belong to the harness. The sample does not establish production memory consumption.

**Compared paths** · explain/tests.rs:27–91 and TermQuery.java:98–111, PhraseWeight.java:72–96

**Commits** · `cf85e49ba`

- tests.rs L27 (`crates/lucene-search/src/explain/tests.rs#L27`) · M75786, M75787, M75788, M75789

<a id="qexplain-bm25-rendering"></a>
## Bm25 rendering

The tests pin term and phrase weight labels, score description and frequency normalization detail order. A phrase expects a summed idf child, per-term descriptions and phrase frequency. The two possible Java phrase misses are both accepted.

The fixtures were introduced against an earlier baseline. The inspected 10.6.1 branches retain those labels. The phrase check requires at least one hit across the two IDs, without proving which miss reason is correct.

**Compared paths** · explain/tests.rs:106–236, TermQuery.java:246–256, PhraseWeight.java:76–95, BM25Similarity.java:264–305

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L106 (`crates/lucene-search/src/explain/tests.rs#L106`) · M75790, M75791

<a id="qexplain-filter-details"></a>
## Filter details

A matching filter emits a required-clause product with a zero hash-prefixed factor. The tests check unchanged MUST score bits, zero for filter-only success, failure on a required miss and no credit toward minimum optional matches. The mixed query also checks the filter prefix.

Covers the given clause order and direct explanation helper. Rewriting the query may change visible wrappers.

**Compared paths** · explain/tests.rs:239–357, explain.rs:1539–1585 and BooleanWeight.java:67–118

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L239 (`crates/lucene-search/src/explain/tests.rs#L239`) · M75792, M75793, M75794, M75795, M75796

<a id="qexplain-boolean-diagnostics"></a>
## Boolean diagnostics

The cases separate successful sum, missing required terms, matching prohibited terms, no matching optionals and insufficient optional matches. Both implementations prefer the required or prohibited failure and attach failing optionals to the latter two failure modes.

Description checks on small Boolean trees do not demonstrate score aggregation parity under reordering.

**Compared paths** · explain/tests.rs:360–447, explain.rs:1585–1643 and BooleanWeight.java:67–131

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L360 (`crates/lucene-search/src/explain/tests.rs#L360`) · M75797

<a id="qexplain-dismax-constant-labels"></a>
## Dismax constant labels

Checks the zero versus nonzero tie label and no-match wording, then unit and boosted constant labels, prefix display and document ID in a miss.

Single-disjunct examples exercise direct dispatch. A rewritten query can remove that wrapper.

**Compared paths** · explain/tests.rs:450–546, DisjunctionMaxQuery.java:238–246 and ConstantScoreWeight.java:44–62

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L450 (`crates/lucene-search/src/explain/tests.rs#L450`) · M75798, M75799

<a id="qexplain-query-display"></a>
## Query display

Fixtures cover basic term, phrase and slop, occurrence prefixes, minimum optional count, dismax, boosts, patterns, match-all and span rendering. Boundary cases retain grouping for nested Boolean clauses and Boolean disjuncts.

String examples constrain grouping for selected ASCII terms. They do not exercise arbitrary binary term encodings or prove every span label corresponds to Java.

**Compared paths** · explain/tests.rs:549–642,691–735, BooleanQuery.java:680–714 and DisjunctionMaxQuery.java:324–348

**Commits** · `c49f72709`, `cf85e49ba`

- tests.rs L549 (`crates/lucene-search/src/explain/tests.rs#L549`) · M75800, M75802, M75803

<a id="qexplain-scope-restoration"></a>
## Scope restoration

This Rust-specific harness checks recovery of thread-local reader, leaf, boost and scoring state on nested unwinds including a refused conflicting borrow. Java Weight methods receive the leaf through explicit parameters.

Applies to unwinding and reuse of the same worker. Aborting processes cannot perform these assertions.

**Compared paths** · explain/tests.rs:648–686 and explain.rs:180–245

**Commits** · `c49f72709`, `cf85e49ba`

- tests.rs L648 (`crates/lucene-search/src/explain/tests.rs#L648`) · M75801

<a id="qexplain-number-display"></a>
## Number display

Tests check recursive indentation and trailing line breaks, integer count display and decimal or exponential notation around the thresholds, signed zero, infinite and NaN values. Java formats the Number at each node.

Samples near thresholds cannot establish complete agreement across all float bit patterns.

**Compared paths** · explain/tests.rs:738–792, explain.rs:365–369 and Explanation.java:100–127

**Commits** · `cf85e49ba`

- tests.rs L738 (`crates/lucene-search/src/explain/tests.rs#L738`) · M75804, M75805, M75806, M75807

<a id="qexplain-length-label"></a>
## Length label

The fixture traverses all 256 encoded norms, checking monotonicity, identity through 39 and the approximate label against the Java encoded-byte comparison.

The assertion specifies the expected label for every byte. It does not compare each larger decoded value to an independent Java table.

**Compared paths** · explain/tests.rs:795–817, explain.rs:1266–1273 and BM25Similarity.java:280–290

**Commits** · `cf85e49ba`

- tests.rs L795 (`crates/lucene-search/src/explain/tests.rs#L795`) · M75808

<a id="qexplain-points-input"></a>
## Points input

The low-level explanation helper has no points input and is expected to return MissingPointsInput with the field name. This is a Rust harness contract.

The historical test name is broader than the assertion. It cannot establish that reader-backed point explanations are unavailable.

**Compared paths** · explain/tests.rs:820–827 and explain.rs:568–580

**Commits** · `cf85e49ba`

- tests.rs L820 (`crates/lucene-search/src/explain/tests.rs#L820`) · M75809

<a id="qexplain-term-score-reference"></a>
## Term score reference

First-hit explanation is checked against exhaustive scoring with tolerance only on the reconstructed product. A separate top-one search is followed by explanation of an omitted hit using the exhaustive score as reference.

Absence from the top result does not prove a particular block was skipped.

**Compared paths** · explain/tests.rs:830–957, TermQuery.java:229–256 and BM25Similarity.java:264–291

**Commits** · `af844b272`, `cf85e49ba`

- tests.rs L830 (`crates/lucene-search/src/explain/tests.rs#L830`) · M75810, M75811

<a id="qexplain-norm-fixture"></a>
## Norm fixture

The harness constructs a dense one-byte norm column through the highest matching document, supplies byte ten throughout and compares a scored target with explanation using the same column.

This exercises norm plumbing. It is synthetic data and leaves sparse and missing norms open.

**Compared paths** · explain/tests.rs:965–1037 and TermQuery.java:229–246

**Commits** · `af844b272`, `cf85e49ba`

- tests.rs L965 (`crates/lucene-search/src/explain/tests.rs#L965`) · M75812, M75813

<a id="qexplain-term-absence"></a>
## Term absence

The direct helper checks a distant document, absent field and absent term. Each expects a miss, with explicit zero checks in the first two.

The high document ID goes directly to a leaf helper. Searcher validation is separate.

**Compared paths** · explain/tests.rs:1040–1096, explain.rs:934–941 and TermQuery.java:229–256

**Commits** · `af844b272`, `cf85e49ba`

- tests.rs L1040 (`crates/lucene-search/src/explain/tests.rs#L1040`) · M75814, M75815, M75816

<a id="qexplain-boolean-score"></a>
## Boolean score

Checks the first captured MUST plus SHOULD score and its child sum. Repeating an optional term expects two contributions and a root matching captured scoring. Java consults the scorer to preserve floating point ordering.

Two direct children do not exercise a wide disjunction or deduplicating rewrite.

**Compared paths** · explain/tests.rs:1099–1139,1237–1284, BooleanWeight.java:119–131 and explain.rs:1634–1643

**Commits** · `af844b272`, `cf85e49ba`

- tests.rs L1099 (`crates/lucene-search/src/explain/tests.rs#L1099`) · M75817, M75822

<a id="qexplain-boolean-exclusions"></a>
## Boolean exclusions

Checks failed conjunction, empty Boolean, only prohibited terms and an optional minimum above the available count. None supplies enough positive matches.

These inspect helper results. Java can rewrite impossible conditions before building a weight.

**Compared paths** · explain/tests.rs:1142–1234 and BooleanWeight.java:90–118

**Commits** · `af844b272`, `cf85e49ba`

- tests.rs L1142 (`crates/lucene-search/src/explain/tests.rs#L1142`) · M75818, M75819, M75820, M75821

<a id="qexplain-dismax-score"></a>
## Dismax score

Covers a two-term half tie, empty input and all misses. A separate arithmetic witness differentiates direct double accumulation from subtraction after a rounded float sum. Java tracks max and other sum separately.

The negative input at tie one checks a sum only. It cannot establish negative-score handling at other ties.

**Compared paths** · explain/tests.rs:1287–1366,2182–2198 and DisjunctionMaxQuery.java:215–246

**Commits** · `cf85e49ba`

- tests.rs L1287 (`crates/lucene-search/src/explain/tests.rs#L1287`) · M75823, M75824, M75825, M75848

<a id="qexplain-constant-boost-scores"></a>
## Constant boost scores

Checks the 2.5 constant on matches, zero on misses and a threefold boost on a captured term. Nested boosts are expected to reach the weight and restore ambient state. A wildcard exercises the wrapper route and MatchNoDocs preserves its reason.

Java passes the boost down to weight creation. A single exact multiplication example cannot rule out intermediate rounding differences.

**Compared paths** · explain/tests.rs:1369–1519, ConstantScoreWeight.java:44–62 and BoostQuery.java:121–123

**Commits** · `af844b272`, `c49f72709`, `cf85e49ba`

- tests.rs L1369 (`crates/lucene-search/src/explain/tests.rs#L1369`) · M75826, M75827, M75828, M75829, M75830

<a id="qexplain-flat-pattern-scores"></a>
## Flat pattern scores

The wildcard, prefix and regular-expression cases pick a returned document and check a unit score. Wildcard and regexp also exercise misses. The helper tests membership in a returned document list.

The fixtures describe default flat scoring. They do not vary rewrite policies or measure the cost of obtaining the list.

**Compared paths** · explain/tests.rs:1522–1592,1632–1665, explain.rs:707–721 and ConstantScoreWeight.java:44–62

**Commits** · `af844b272`, `cf85e49ba`

- tests.rs L1522 (`crates/lucene-search/src/explain/tests.rs#L1522`) · M75831, M75832, M75833, M75835

<a id="qexplain-fuzzy-score-fixture"></a>
## Fuzzy score fixture

The fixture gets an ID via fuzzy_doc_ids then requires a unit explanation value and a zero-valued miss. It does not compare the result to a scored search or Java’s blended rewrite.

The direct helper and reader-level expansion need separate review, particularly when several segments supply candidates.

**Compared paths** · explain/tests.rs:1595–1629, explain.rs:715–717,882–892 and FuzzyQuery.java:54–69

**Commits** · `af844b272`, `eb76a889c`, `cf85e49ba`

- tests.rs L1595 (`crates/lucene-search/src/explain/tests.rs#L1595`) · M75834

<a id="qexplain-span-score-fixture"></a>
## Span score fixture

The harness compares a span term’s first explained score with resolve_span and requires a non-unit result. It checks identical IDs and no scores for the unscored call, plus absent spans for empty OR, missing term and unsuccessful near construction.

The compared paths share the span resolver. These checks leave repeated positions, overlaps and custom similarities open.

**Compared paths** · explain/tests.rs:1668–1766, explain.rs:722–744 and SpanWeight.java:230–265

**Commits** · `cf85e49ba`

- tests.rs L1668 (`crates/lucene-search/src/explain/tests.rs#L1668`) · M75836

<a id="qexplain-phrase-score-normalization"></a>
## Phrase score normalization

Checks an exact two-term match with an approximate diagnostic product and exact root. A second case reads a manifest-specified gap of two and supplies synthetic dense norms through the selected document to compare sloppy phrase scores.

Slop tolerates a gap in the document. Explicitly gapped query positions are a different condition.

**Compared paths** · explain/tests.rs:1769–1898, PhraseWeight.java:72–101 and explain.rs:1356–1406

**Commits** · `af844b272`, `cf85e49ba`

- tests.rs L1769 (`crates/lucene-search/src/explain/tests.rs#L1769`) · M75837, M75838

<a id="qexplain-phrase-misses"></a>
## Phrase misses

No alignment, absent field, missing constituent term and no query terms all expect false membership. Java rewrites the empty phrase and distinguishes failed approximation and position verification in the weight.

The assertions do not require the individual reason for every miss.

**Compared paths** · explain/tests.rs:1901–1984, PhraseQuery.java:304–316 and PhraseWeight.java:72–86

**Commits** · `af844b272`, `cf85e49ba`

- tests.rs L1901 (`crates/lucene-search/src/explain/tests.rs#L1901`) · M75839, M75840, M75841, M75842

<a id="qexplain-phrase-input-routing"></a>
## Phrase input routing

A single term expects term scoring without positions. Multi-term input distinguishes the Java field-without-positions error from a missing field returning no match, even without a positions input.

These cases check preconditions before decoding occurrences.

**Compared paths** · explain/tests.rs:1987–2057, PhraseQuery.java:304–316,504–516 and explain.rs:1303–1328

**Commits** · `cf85e49ba`

- tests.rs L1987 (`crates/lucene-search/src/explain/tests.rs#L1987`) · M75843, M75844, M75845

<a id="qexplain-node-constructors"></a>
## Node constructors

Checks that the match constructor retains a fractional score and attached child. A no-match node defaults to zero with no children.

Small structural assertions do not constrain tree ownership or allocation.

**Compared paths** · explain/tests.rs:2060–2077 and Explanation.java:35–88

**Commits** · `cf85e49ba`

- tests.rs L2060 (`crates/lucene-search/src/explain/tests.rs#L2060`) · M75846

<a id="qexplain-unscored-weights"></a>
## Unscored weights

The fixture expects a unit dummy phrase score and corresponding MultiPhrase result. Single-position alternatives and unscored synonyms are compared to a zero-valued Boolean explanation. It also checks span and Classic term labels. Java’s dummy phrase scorer returns one and its unscored term scorer returns zero.

These cases explicitly set the no-score context. They cannot validate ranked synonyms or a scored phrase weight.

**Compared paths** · explain/tests.rs:2080–2179, PhraseWeight.java:39–55, TermQuery.java:78–94 and SynonymQuery.java:161–169

**Commits** · `c49f72709`, `cf85e49ba`

- tests.rs L2080 (`crates/lucene-search/src/explain/tests.rs#L2080`) · M75847

