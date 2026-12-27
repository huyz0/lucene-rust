# Search fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="osupport-osupport-mode"></a>
## Osupport mode

Read assertion installation from current thread. Fold non-scoring modes into NoScores, retain TopScores explicitly and use Complete for other scoring modes. Both checks take constant work.

Test and asserting builds. This conversion alone does not preserve the two field-sort modes separately.

**Compared paths** · ScoreMode.java:24–62, AssertingWeight.java:70–79 and test_support.rs:56–66

**Commits** · `4c1acbcf1`, `df9e0dfe5`

- test_support.rs L56 (`crates/lucene-search/src/test_support.rs#L56`) · M81717, M81718

<a id="osupport-osupport-build"></a>
## Osupport build

Build a regular or bulk Boolean scorer with unit boost. Ordinary scorer is marked top-level for the asserting wrapper. Bulk installation takes optional maxDoc. Absent scorers remain absent.

Delegated construction cost depends on the query. These entry points expose the two choices separately.

**Compared paths** · AssertingWeight.java:60–114, BooleanWeight.java:289–338 and test_support.rs:84–109

**Commits** · `4c1acbcf1`, `ac04e49f8`

- test_support.rs L84 (`crates/lucene-search/src/test_support.rs#L84`) · M81719, M81720

<a id="osupport-osupport-leaf"></a>
## Osupport leaf

Validate the requested leaf ordinal, prepare the full query for each invocation, bind postings, live mask, point inputs, norms, statistics, cache and non-default similarity for a closure. Mask, limit and base accessors return borrowed or scalar context state.

Repeated with_leaf calls can repeat query preparation. This is a helper for inspecting individual leaves.

**Compared paths** · IndexSearcher.java:759–760,883–900,988–996, AssertingWeight.java:60–100 and test_support.rs:112–167

**Commits** · `4c1acbcf1`, `ac04e49f8`

- test_support.rs L112 (`crates/lucene-search/src/test_support.rs#L112`) · M81721, M81722, M81723, M81724

<a id="osupport-osupport-iterator"></a>
## Osupport iterator

Expose current ID, approximation movement and cost separately from exact next and advance. The latter use confirmation when required. Also expose two-phase availability, matches and expected verification cost.

These methods forward cursor state. Confirmation can reject several candidates for a single exact move.

**Compared paths** · AssertingScorer.java:145–199,218–276, TwoPhaseIterator.java:41–85,102–112 and test_support.rs:180–229

**Commits** · `4c1acbcf1`

- test_support.rs L180 (`crates/lucene-search/src/test_support.rs#L180`) · M81725, M81726, M81727, M81728, M81729, M81730, M81731, M81732, M81733

<a id="osupport-osupport-score"></a>
## Osupport score

Pass through score, shallow advance, upper bound, minimum competitive score and end of the current document run. The wrapper keeps no separate frequency data or bounds.

Call ordering and actual pruning depend on the inner scorer and assertion installation.

**Compared paths** · AssertingScorer.java:89–132,208–214, Scorer.java:58–79 and test_support.rs:234–261

**Commits** · `4c1acbcf1`

- test_support.rs L234 (`crates/lucene-search/src/test_support.rs#L234`) · M81734, M81735, M81736, M81737, M81738

<a id="osupport-osupport-bulk"></a>
## Osupport bulk

Check the default scorer variant, expose cost and run masked range collection over a half-open interval through either the installed assertion layer or the original bulk implementation.

The test exposes implementation choice. Score and return position remain functions of the selected bulk scorer.

**Compared paths** · AssertingBulkScorer.java:48–88, BooleanScorerSupplier.java:176–185 and test_support.rs:273–300

**Commits** · `4c1acbcf1`, `72afa2036`

- test_support.rs L273 (`crates/lucene-search/src/test_support.rs#L273`) · M81739, M81740, M81741

<a id="osupport-osupport-kind"></a>
## Osupport kind

Format wrapper kinds with subtype or block length as appropriate. Compare like kinds, matching length or fault subtype, ignoring random-generator state. Constant-size comparisons for the kind itself.

Query equality also considers the wrapped clause. These methods cover the discriminant and metadata.

**Compared paths** · RandomApproximationQuery.java:60–68, BlockScoreQueryWrapper.java:54–68, TestQueryUtils.java:169–219 and test_support.rs:329–350

**Commits** · `4c1acbcf1`, `ac04e49f8`

- test_support.rs L329 (`crates/lucene-search/src/test_support.rs#L329`) · M81742, M81743

<a id="osupport-osupport-wrapping"></a>
## Osupport wrapping

Construct block-score and disabling-bulk clauses around the supplied child. The delegation switch enables child structural rewrite for those two kinds. Block length passes through the constructor.

The local rewrite receives no searcher or leaf data. Reader-dependent preparation is a separate pass.

**Compared paths** · BlockScoreQueryWrapper.java:44–88, DisablingBulkScorerQuery.java:36–69, RandomApproximationQuery.java:47–58 and test_support.rs:371–397, query.rs:868–874

**Commits** · `ac04e49f8`, `4c1acbcf1`

- test_support.rs L371 (`crates/lucene-search/src/test_support.rs#L371`) · M81744, M81745, M81746, M81747

<a id="osupport-osupport-test-clauses"></a>
## Osupport test clauses

Store a shared locked random generator for random approximation or a fault kind for broken scorers. Box an extended clause, expose child, mutable child, kind and label, sharing one label across fault subtypes.

Only the harness enables the variants. The cursor faults themselves are implemented by the execution layer.

**Compared paths** · RandomApproximationQuery.java:41–79, TestQueryUtils.java:169–220,259,304,372,435 and test_support.rs:400–441, exec/test_queries.rs:17–52

**Commits** · `4c1acbcf1`, `ac04e49f8`

- test_support.rs L400 (`crates/lucene-search/src/test_support.rs#L400`) · M81748, M81749, M81750, M81751, M81752, M81753, M81754

<a id="osupport-osupport-lone"></a>
## Osupport lone

Check recognition of a sole MUST or FILTER through boost, constant score and nested Boolean layers, including boosted term statistics. Check rejection with extra clauses and impossible optional minimum. A lone MatchAll is classified as other.

This exercises shape detection, not the count or document traversal itself.

**Compared paths** · BooleanWeight.java:167–202,206–235, TermQuery.java:260–271 and tests.rs:8–60

**Commits** · `476e4c72a`, `cf85e49ba`

- tests.rs L8 (`crates/lucene-search/src/tests.rs#L8`) · M81755

<a id="osupport-osupport-cutoff"></a>
## Osupport cutoff

Insert unsorted IDs spanning word boundaries, a distant ID, duplicates and a negative. Compare retained IDs with sorted prefixes at five limits, check exclusive cutoff and the no-shrink sentinel.

Rust cutoff helper. Java document-order collection provides a result analogue via the field queue. No throughput assertions.

**Compared paths** · TopFieldCollector.java:178–223 and tests.rs:63–89

**Commits** · `7867edc49`, `cf85e49ba`

- tests.rs L63 (`crates/lucene-search/src/tests.rs#L63`) · M81756

<a id="osupport-osupport-segment"></a>
## Osupport segment

Parse a fixture manifest, segment ID, suffix, maxDoc, field metadata and term dictionary files. Keep postings bytes owned so later document, position and payload inputs borrow the same arrays.

Preparatory test reads and owned files. Java codec opens directory inputs. This helper is outside the production search path.

**Compared paths** · Lucene103BlockTreeTermsReader.java:107–164, Lucene104PostingsReader.java:78–157 and tests.rs:100–169

**Commits** · `1b77477b1`, `a37e4abc2`, `cf85e49ba`

- tests.rs L100 (`crates/lucene-search/src/tests.rs#L100`) · M81757, M81758, M81759, M81760

<a id="osupport-osupport-term"></a>
## Osupport term

Check empty results for missing fields or terms, ascending IDs 0 and 2 for body cat, singleton id2 with no document input, rejection of a missing multi-document input and removal of ID 0 by a live mask.

One fixture. Explicit missing input is a Rust API check distinct from a term missing from the dictionary.

**Compared paths** · TermQuery.java:135–174, Lucene104PostingsReader.java:228–236,642–646, Weight.java:294–302 and tests.rs:173–271

**Commits** · `a37e4abc2`, `cf85e49ba`

- tests.rs L173 (`crates/lucene-search/src/tests.rs#L173`) · M81761, M81762, M81763, M81764, M81765, M81766

<a id="osupport-osupport-optional"></a>
## Osupport optional

For the test oracle, increment one hash entry per supplied document occurrence. Check overlap, empty input and disjoint clauses. Expected linear visits and storage proportional to distinct documents.

Assumes one occurrence per document per clause. Java bulk execution can count frequencies in windows.

**Compared paths** · BooleanScorer.java:72–101,142–191 and tests.rs:274–304

**Commits** · `7c6679525`, `cf85e49ba`

- tests.rs L274 (`crates/lucene-search/src/tests.rs#L274`) · M81767, M81768, M81769, M81770

<a id="osupport-osupport-conjunction"></a>
## Osupport conjunction

Check that cat and dog intersect at document zero. Compare scored hit lengths, IDs and scores within 1e-6 between that conjunction and the version also excluding an absent term.

The comparison observes outputs. No assertion inspects the bulk scorer kind.

**Compared paths** · BooleanWeight.java:289–311, BooleanScorerSupplier.java:130–141,378–434 and tests.rs:311–374, lib.rs:2716–2737, exec/build.rs:1272–1314, exec/bulk.rs:1991–2016

**Commits** · `cda79655a`, `dc86f0f95`, `a3e670e82`, `cf85e49ba`

- tests.rs L311 (`crates/lucene-search/src/tests.rs#L311`) · M81771, M81772

<a id="osupport-osupport-pulsed"></a>
## Osupport pulsed

Submit a pulsed singleton alongside a multi-document term as a conjunction and a disjunction. Separately assert empty results when a required clause uses an absent term or field.

Singleton combinations assert successful completion only. Absent-term checks inspect the top results.

**Compared paths** · Lucene104PostingsReader.java:228–236,642–646, BooleanWeight.java:289–306 and tests.rs:384–460

**Commits** · `c51edf182`, `dc86f0f95`, `7867edc49`, `cf85e49ba`

- tests.rs L384 (`crates/lucene-search/src/tests.rs#L384`) · M81773, M81774, M81775

<a id="osupport-osupport-input"></a>
## Osupport input

Check the missing-points-input error and field for both scored and unscored range execution. The caller supplies the point reader separately in these Rust entry points.

Java asks the leaf reader for point values. A field absent from a supplied reader is a different case.

**Compared paths** · PointRangeQuery.java:252–262 and tests.rs:463–496

**Commits** · `680a82a37`, `cf85e49ba`

- tests.rs L463 (`crates/lucene-search/src/tests.rs#L463`) · M81776, M81777

<a id="osupport-osupport-point-range"></a>
## Osupport point range

Build price metadata and a synthetic one-dimensional eight-byte point segment with values 10 through 50 by tens. Parse inclusive and exclusive 20 to 40 bounds, check IDs 1 to 3 versus only 2, test unknown field and verify unit scores on inclusive hits.

Checks Rust query parsing through segment collection. Java comparison is to the point query after bound conversion. No multi-valued documents.

**Compared paths** · LongPoint.java:168–176,214–245, PointRangeQuery.java:252–299 and tests.rs:503–641

**Commits** · `680a82a37`, `cf85e49ba`

- tests.rs L503 (`crates/lucene-search/src/tests.rs#L503`) · M81778, M81779

<a id="osupport-osupport-boolean-sets"></a>
## Osupport boolean sets

Check cat or bird yields IDs 0,1,2,4, cat excluding dog yields 2 and both empty and purely prohibited queries match nothing. The checks compare emitted document lists.

Single-segment fixture with no score assertions.

**Compared paths** · BooleanWeight.java:289–335, BooleanScorerSupplier.java:130–148 and tests.rs:644–686

**Commits** · `cda79655a`, `cf85e49ba`

- tests.rs L644 (`crates/lucene-search/src/tests.rs#L644`) · M81780, M81781, M81782, M81783

<a id="osupport-osupport-collect"></a>
## Osupport collect

Append ID and score pairs in collection order. Reopen the small fixture per helper invocation and return either collected IDs or the full scored vector using explicit inputs.

The vectors grow with emitted hits. No global rebasing, externally supplied norms or deletion mask.

**Compared paths** · LeafCollector.java:31–59, Weight.java:294–314, IndexSearcher.java:859–860 and tests.rs:705–747

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L705 (`crates/lucene-search/src/tests.rs#L705`) · M81784, M81785, M81786

<a id="osupport-osupport-filter"></a>
## Osupport filter

Verify required filter intersection, zero scores with filters alone and identical IDs for required, filtered and mixed forms. Compare raw cat score bits on document zero before and after filtering by dog, and assert the two-scoring-term score is greater.

This tests the retained score, without independently measuring the dog contribution.

**Compared paths** · BooleanScorerSupplier.java:116–140,486–540 and tests.rs:750–816

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L750 (`crates/lucene-search/src/tests.rs#L750`) · M81787, M81788, M81789, M81790

<a id="osupport-osupport-minimum"></a>
## Osupport minimum

Require at least one optional match separately from the cat filter and compare with no minimum. Exercise impossible optional minimum, exclusion, nested disjunction preserving the scoring term bits and an absent required filter in both modes.

Small fixture, checking a positive minimum of one and particular nested arrangements.

**Compared paths** · BooleanWeight.java:289–336, BooleanScorerSupplier.java:150–171 and tests.rs:819–899

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L819 (`crates/lucene-search/src/tests.rs#L819`) · M81791, M81792, M81793, M81794, M81795

<a id="osupport-osupport-kind-inspection"></a>
## Osupport kind inspection

Construct a minimal leaf context, request Complete Boolean bulk scoring at unit boost and project an optional implementation label from the resulting scorer.

The helper checks selection only and supplies no norms, reader, global statistics, maxDoc or query cache.

**Compared paths** · BooleanScorerSupplier.java:176–191 and tests.rs:903–925

**Commits** · `a3e670e82`, `cf85e49ba`

- tests.rs L903 (`crates/lucene-search/src/tests.rs#L903`) · M81796

