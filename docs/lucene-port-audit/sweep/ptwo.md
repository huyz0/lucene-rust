# Search execution regression coverage

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="ptwo-tests_span_positions"></a>
## Tests span positions

Copies term bytes and supplied positions into a synthetic map in field f. Tests expect one half-open interval for each of three positions and no intervals when missing.

Pure per-document helper, no index traversal.

**Compared paths** · tests.rs:2986–3013 vs TermSpans.java:79–106 and SpanTermQuery.java:139–148

**Commits** · `be5b0f16a`, `cf85e49ba`

- tests.rs L2986 (`crates/lucene-search/src/tests.rs#L2986`) · M81877, M81878, M81879

<a id="ptwo-tests_span_order"></a>
## Tests span order

Tests adjacent forward and reverse arrangements under ordered zero-slop matching and accepts the reversed pair for unordered zero slop.

Two distinct terms with one occurrence each.

**Compared paths** · tests.rs:3016–3061 vs NearSpansOrdered.java:63–71,101–120 and NearSpansUnordered.java:54–92,111–123

**Commits** · `be5b0f16a`, `cf85e49ba`

- tests.rs L3016 (`crates/lucene-search/src/tests.rs#L3016`) · M81880, M81881, M81882

<a id="ptwo-tests_span_gap"></a>
## Tests span gap

Checks a gap of one succeeds at slop one and fails at zero.

Fixed synthetic positions.

**Compared paths** · tests.rs:3064–3090 vs NearSpansOrdered.java:63–71,101–120

**Commits** · `be5b0f16a`, `cf85e49ba`

- tests.rs L3064 (`crates/lucene-search/src/tests.rs#L3064`) · M81883, M81884

<a id="ptwo-tests_span_union"></a>
## Tests span union

Exercises either singleton, neither and both in disjoint positions, expecting ascending intervals.

No equal-position ties.

**Compared paths** · tests.rs:3093–3106 vs SpanOrQuery.java:167–187,325–347

**Commits** · `be5b0f16a`, `cf85e49ba`

- tests.rs L3093 (`crates/lucene-search/src/tests.rs#L3093`) · M81885

<a id="ptwo-tests_span_nested"></a>
## Tests span nested

Composes a two-term ordered inner span and adjacent third term. A gap in the inner pair removes the outer alignment.

Single alignments with zero allowed slop.

**Compared paths** · tests.rs:3109–3139 vs SpanNearQuery.java:211–232 and NearSpansOrdered.java:101–120

**Commits** · `be5b0f16a`, `cf85e49ba`

- tests.rs L3109 (`crates/lucene-search/src/tests.rs#L3109`) · M81886, M81887

<a id="ptwo-tests_span_empty"></a>
## Tests span empty

Checks that no children and one missing required child both yield no intervals even with slop allowed in the missing case.

Empty near is a Rust helper boundary. Java's near scorer expects at least two children.

**Compared paths** · tests.rs:3142–3160 vs SpanNearQuery.java:211–232 and SpanTermQuery.java:139–148

**Commits** · `be5b0f16a`, `cf85e49ba`

- tests.rs L3142 (`crates/lucene-search/src/tests.rs#L3142`) · M81888, M81889

<a id="ptwo-tests_phrase_scored"></a>
## Tests phrase scored

Runs exact alpha beta against positional fixture streams with and without scores, expecting doc 8555 and a positive score.

No independent numeric reference here.

**Compared paths** · tests.rs:3167–3203 vs PhraseQuery.java:496–551 and PhraseScorer.java:84–95

**Commits** · `f9002cd3f`, `cf85e49ba`

- tests.rs L3167 (`crates/lucene-search/src/tests.rs#L3167`) · M81890

<a id="ptwo-tests_phrase_short"></a>
## Tests phrase short

Checks single-term phrase against standalone term scoring by sorted doc ID and score tolerance of 1e-6. Empty phrase expects no hits.

Neither form supplies positional inputs.

**Compared paths** · tests.rs:3206–3272 vs PhraseQuery.java:304–312 and TermScorer.java:96–104

**Commits** · `f9002cd3f`, `cf85e49ba`

- tests.rs L3206 (`crates/lucene-search/src/tests.rs#L3206`) · M81891, M81892

<a id="ptwo-tests_phrase_absent"></a>
## Tests phrase absent

Checks absent term with complete inputs and MissingPosInput for two present terms without positions.

Rust stream omission is a separate condition from field metadata lacking positions.

**Compared paths** · tests.rs:3275–3314 vs PhraseQuery.java:496–527

**Commits** · `f9002cd3f`, `cf85e49ba`

- tests.rs L3275 (`crates/lucene-search/src/tests.rs#L3275`) · M81893, M81894

<a id="ptwo-tests_positions_absent_field"></a>
## Tests positions absent field

Verifies missing field allows no positional input for span leaf lookup and scored and unscored phrase search.

One empty dictionary and one populated fixture lacking the requested field.

**Compared paths** · tests.rs:3317–3348 vs SpanNearQuery.java:214–226 and PhraseQuery.java:502–513

**Commits** · `1b4807c78`, `cf85e49ba`

- tests.rs L3317 (`crates/lucene-search/src/tests.rs#L3317`) · M81895, M81896

<a id="ptwo-tests_phrase_repeat"></a>
## Tests phrase repeat

Checks positive score on the sole matching document 8556 for consecutive alpha alpha.

Manifest positions 0 and 1 supply one complete alignment.

**Compared paths** · tests.rs:3351–3381 vs ExactPhraseMatcher.java:148–184 and PhraseScorer.java:84–95

**Commits** · `f9002cd3f`, `cf85e49ba`

- tests.rs L3351 (`crates/lucene-search/src/tests.rs#L3351`) · M81897

<a id="ptwo-tests_phrase_boolean"></a>
## Tests phrase boolean

Checks required phrase and term intersection at doc 8555, optional union 8555 through 8557 and sum of individually retrieved scores within 1e-4.

Uses local reference computations.

**Compared paths** · tests.rs:3387–3485 vs BooleanWeight.java:289–339 and DisjunctionSumScorer.java:40–47

**Commits** · `f9002cd3f`, `cf85e49ba`

- tests.rs L3387 (`crates/lucene-search/src/tests.rs#L3387`) · M81898, M81899

<a id="ptwo-tests_phrase_boolean_nested"></a>
## Tests phrase boolean nested

Checks nested optional phrase plus missing term under a required parent against standalone phrase score, and propagation of MissingPosInput under a required clause.

One scored document. Missing streams are a Rust API case.

**Compared paths** · tests.rs:3488–3564 vs BooleanWeight.java:289–339 and PhraseQuery.java:496–527

**Commits** · `f9002cd3f`, `cf85e49ba`

- tests.rs L3488 (`crates/lucene-search/src/tests.rs#L3488`) · M81900, M81901

<a id="ptwo-tests_dismax_union"></a>
## Tests dismax union

Checks cat and bird union in ascending order, empty disjunction and cat combined with a missing term.

Unscored fixture tests.

**Compared paths** · tests.rs:3572–3621 vs DisjunctionMaxQuery.java:134–158

**Commits** · `7f47ee1f5`, `cf85e49ba`

- tests.rs L3572 (`crates/lucene-search/src/tests.rs#L3572`) · M81902, M81903, M81904

<a id="ptwo-tests_dismax_scores"></a>
## Tests dismax scores

Uses standalone cat and dog scores at doc 0 to check pure maximum and maximum plus 0.3 times the runner-up. For cat-only doc 2 checks unchanged score at tie breaker 0.5.

Two disjuncts. Numerical tolerances 1e-4 or 1e-5.

**Compared paths** · tests.rs:3624–3802 vs DisjunctionMaxScorer.java:60–72

**Commits** · `7f47ee1f5`, `cf85e49ba`

- tests.rs L3624 (`crates/lucene-search/src/tests.rs#L3624`) · M81905, M81906, M81907

<a id="ptwo-tests_dismax_nested_sets"></a>
## Tests dismax nested sets

Checks doc IDs for required term plus dismax, dismax containing a conjunction, and two levels of dismax.

Uses unscored collectors.

**Compared paths** · tests.rs:3805–3886 and lib.rs:1159,2801 vs BooleanWeight.java:289–339 and DisjunctionMaxQuery.java:134–158

**Commits** · `7f47ee1f5`, `cf85e49ba`

- tests.rs L3805 (`crates/lucene-search/src/tests.rs#L3805`) · M81908, M81909, M81910

<a id="ptwo-tests_dismax_positions"></a>
## Tests dismax positions

Checks positional input error reaches the caller from a sole phrase disjunct.

Rust stream-level API case.

**Compared paths** · tests.rs:3889–3902 vs DisjunctionMaxQuery.java:134–158 and PhraseQuery.java:496–513

**Commits** · `7f47ee1f5`, `cf85e49ba`

- tests.rs L3889 (`crates/lucene-search/src/tests.rs#L3889`) · M81911

<a id="ptwo-tests_inner_term_score"></a>
## Tests inner term score

Gets a local unnormed body term score by scanning the top ten for one fixture doc.

Helper assumes requested document is present.

**Compared paths** · tests.rs:3935–3951 vs TermScorer.java:96–104

**Commits** · `27dcac4d7`, `cf85e49ba`

- tests.rs L3935 (`crates/lucene-search/src/tests.rs#L3935`) · M81912

<a id="ptwo-tests_constant_score"></a>
## Tests constant score

Checks unchanged term membership and missing term behavior. Both matching documents must score exactly 4.25, distinct from their own inner scores.

Rust passes the explicit constant, Java's weight receives an external boost.

**Compared paths** · tests.rs:3954–4025 vs ConstantScoreQuery.java:135–177

**Commits** · `27dcac4d7`, `cf85e49ba`

- tests.rs L3954 (`crates/lucene-search/src/tests.rs#L3954`) · M81913, M81914, M81915

<a id="ptwo-tests_boost"></a>
## Tests boost

Checks dog membership, absent term and doc 0 boost by 2.5 against its separately retrieved score.

Score check uses tolerance 1e-5. Java passes the boost into weight construction.

**Compared paths** · tests.rs:4028–4091 vs BoostQuery.java:75–101,121–124 and TermScorer.java:96–104

**Commits** · `27dcac4d7`, `cf85e49ba`

- tests.rs L4028 (`crates/lucene-search/src/tests.rs#L4028`) · M81916, M81917, M81918

<a id="ptwo-tests_score_wrappers_inner"></a>
## Tests score wrappers inner

Checks required dog plus constant cat score at doc 0 and the maximum of doubled cat and dog in a zero tie-break disjunction.

Two contributing clauses, tolerance 1e-4.

**Compared paths** · tests.rs:4094–4180 vs ConjunctionScorer.java:57–64, DisjunctionMaxScorer.java:60–72, BoostQuery.java:121–124 and ConstantScoreQuery.java:135–177

**Commits** · `27dcac4d7`, `cf85e49ba`

- tests.rs L4094 (`crates/lucene-search/src/tests.rs#L4094`) · M81919, M81920

<a id="ptwo-tests_score_wrappers_outer"></a>
## Tests score wrappers outer

Checks constant six over cat and bird union, and boost two over constant three for matching cat docs. Expected IDs and each selected score are checked.

Uses exact integral constants.

**Compared paths** · tests.rs:4183–4273 vs DisjunctionMaxQuery.java:134–158, ConstantScoreQuery.java:135–177 and BoostQuery.java:121–124

**Commits** · `27dcac4d7`, `cf85e49ba`

- tests.rs L4183 (`crates/lucene-search/src/tests.rs#L4183`) · M81921, M81922

<a id="ptwo-tests_maxscore_term_norms"></a>
## Tests maxscore term norms

Loads real big field norms. Checks top-doc equality with plain term scoring for K of 1, 5, 50 and 300, and counts collector deliveries below 300 for smaller queues and exactly 300 at full depth.

Measures collector deliveries on a single full block and tail.

**Compared paths** · tests.rs:4309–4407 vs BatchScoreBulkScorer.java:43–58 and ImpactsDISI.java:56–98

**Commits** · `09ddbf506`, `7867edc49`, `cf85e49ba`

- tests.rs L4309 (`crates/lucene-search/src/tests.rs#L4309`) · M81923

<a id="ptwo-tests_maxscore_exhaustive"></a>
## Tests maxscore exhaustive

Compares competitive and exhaustive top one over 8250 docs. Checks positive and zero skip counts respectively, lower-bound versus exact relation, exact exhaustive count and identical winner.

One multi-block term.

**Compared paths** · tests.rs:4416–4464 vs TopScoreDocCollector.java:58–63,137–164 and ImpactsDISI.java:56–98

**Commits** · `eb76a889c`, `7867edc49`, `cf85e49ba`

- tests.rs L4416 (`crates/lucene-search/src/tests.rs#L4416`) · M81924

<a id="ptwo-tests_maxscore_term_missing"></a>
## Tests maxscore term missing

Checks no hits on missing field and missing term, then compares error status and any successful top docs with plain term scoring when the postings input is absent.

No specific error variant asserted in the paired comparison.

**Compared paths** · tests.rs:4467–4517 vs TermQuery.java:120–162

**Commits** · `09ddbf506`, `cf85e49ba`

- tests.rs L4467 (`crates/lucene-search/src/tests.rs#L4467`) · M81925, M81926

<a id="ptwo-tests_maxscore_term_singleton"></a>
## Tests maxscore term singleton

Checks singleton id2 top docs match plain scoring with an open document input, and zero skip counter.

No full postings block for a singleton.

**Compared paths** · tests.rs:4520–4544 vs TermQuery.java:120–162 and ImpactsDISI.java:56–98

**Commits** · `09ddbf506`, `cf85e49ba`

- tests.rs L4520 (`crates/lucene-search/src/tests.rs#L4520`) · M81927

<a id="ptwo-tests_maxscore_term_no_norms"></a>
## Tests maxscore term no norms

At top five without supplied norms checks both everywhere and l1term against plain scoring, with a positive skip count required on l1term.

The test deliberately omits the fixture's available norm stream.

**Compared paths** · tests.rs:4547–4586 vs TermScorer.java:96–104,122–124 and ImpactsDISI.java:56–98

**Commits** · `09ddbf506`, `7867edc49`, `cf85e49ba`

- tests.rs L4547 (`crates/lucene-search/src/tests.rs#L4547`) · M81928

<a id="ptwo-tests_maxscore_boolean_shallow"></a>
## Tests maxscore boolean shallow

Checks identical top docs at five queue sizes for three optional terms through the two Boolean scoring entry points.

Both use the same scored dispatch.

**Compared paths** · tests.rs:4600–4646 and lib.rs:2103–2117,2754–2792 vs BooleanScorerSupplier.java:176–210 and MaxScoreBulkScorer.java:134–166

**Commits** · `8d20af4f7`, `eb76a889c`, `cf85e49ba`

- tests.rs L4600 (`crates/lucene-search/src/tests.rs#L4600`) · M81929

<a id="ptwo-tests_maxscore_boolean_counter"></a>
## Tests maxscore boolean counter

Checks positive pruning count at K one and zero at K 9000 on the same three optional terms.

Counter includes partition events and nonessential clauses.

**Compared paths** · tests.rs:4659–4716 and bulk_scorer.rs:2335–2358 vs MaxScoreBulkScorer.java:134–166,474–512

**Commits** · `8d20af4f7`, `a3e670e82`, `cf85e49ba`

- tests.rs L4659 (`crates/lucene-search/src/tests.rs#L4659`) · M81930

<a id="ptwo-tests_maxscore_boolean_shapes"></a>
## Tests maxscore boolean shapes

Checks top five consistency with the ordinary scored entry for a required term, minimum two of three, a nested optional query and a singleton term disjunct.

Compares entry point behavior. Dispatch choice is shared.

**Compared paths** · tests.rs:4719–4896 and lib.rs:2746–2792 vs BooleanWeight.java:289–339 and BooleanScorerSupplier.java:176–210

**Commits** · `8d20af4f7`, `eb76a889c`, `cf85e49ba`

- tests.rs L4719 (`crates/lucene-search/src/tests.rs#L4719`) · M81931, M81932, M81933, M81934

<a id="ptwo-tests_maxscore_boolean_no_docs"></a>
## Tests maxscore boolean no docs

Checks error status and successful top docs through both Boolean entry points when the document input is absent.

Input omission is Rust-specific.

**Compared paths** · tests.rs:4899–4920 and lib.rs:2746–2792 vs BooleanWeight.java:289–339

**Commits** · `8d20af4f7`, `eb76a889c`, `cf85e49ba`

- tests.rs L4899 (`crates/lucene-search/src/tests.rs#L4899`) · M81935

<a id="ptwo-tests_maxscore_delegation_matrix"></a>
## Tests maxscore delegation matrix

Compares ten Boolean shapes across four K values, including absent, optional, required, filtered, prohibited, pulsed, nested and multi-block inputs. Requires some hits across the matrix.

Purpose is consistency of the delegate across inputs.

**Compared paths** · tests.rs:4929–5049 and lib.rs:2746–2792 vs BooleanWeight.java:289–339 and BooleanScorerSupplier.java:176–210

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L4929 (`crates/lucene-search/src/tests.rs#L4929`) · M81936

<a id="ptwo-tests_bm25_defaults"></a>
## Tests bm25 defaults

Checks nonempty results and equality of explicit default BM25 params and ordinary unnormed term scoring.

Single fixture term.

**Compared paths** · tests.rs:5052–5089 vs TermScorer.java:96–104 and BM25Similarity.java:177–185,235–239

**Commits** · `2773132c6`, `cf85e49ba`

- tests.rs L5052 (`crates/lucene-search/src/tests.rs#L5052`) · M81937

<a id="ptwo-tests_bm25_custom"></a>
## Tests bm25 custom

Checks custom k1=2 and b=0.5 preserve fixture doc order, change scores by more than 1e-3 and reproduce Rust score_with_params within 1e-5 using posting counts.

Both lengths use the unnormed constant, so their ratio is one.

**Compared paths** · tests.rs:5092–5172 and lib.rs:1564–1606 vs BM25Similarity.java:102–105,177–185,235–239

**Commits** · `2773132c6`, `cf85e49ba`

- tests.rs L5092 (`crates/lucene-search/src/tests.rs#L5092`) · M81938

<a id="ptwo-tests_bm25_missing"></a>
## Tests bm25 missing

Checks custom parameters on a missing field and on a missing term, both expecting empty top docs.

No numeric comparison on these inputs.

**Compared paths** · tests.rs:5175–5208 vs TermQuery.java:120–162

**Commits** · `2773132c6`, `cf85e49ba`

- tests.rs L5175 (`crates/lucene-search/src/tests.rs#L5175`) · M81939, M81940

