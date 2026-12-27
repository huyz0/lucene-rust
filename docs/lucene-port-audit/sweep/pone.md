# Boolean, pruning and positional regression coverage

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pone-test-filter"></a>
## Test filter

Inspect conjunction dispatch and zero scores, then compare exhaustive and threshold-zero top 20 including IDs 5 through 24, lower-bound relation and reduced visits. Adding a filter retains cat score bits for doc zero.

Duplicate filter fixture can simplify differently after rewrite. A reduced hit count alone does not locate skipped blocks.

**Compared paths** · tests.rs:928–1040 and BooleanWeight.java:289–336, TopScoreDocCollector.java:113–156

**Commits** · `eb76a889c`, `074781688`, `cf85e49ba`

- tests.rs L928 (`crates/lucene-search/src/tests.rs#L928`) · M81797, M81798, M81799

<a id="pone-test-reqopt"></a>
## Test reqopt

Checks required-optional dispatch for cat filter with dog and bird optional and separately collects maxscore docs 0 and 2.

The implementation label is sampled on the ordinary path.

**Compared paths** · tests.rs:1043–1078 and BooleanWeight.java:309–336

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L1043 (`crates/lucene-search/src/tests.rs#L1043`) · M81800

<a id="pone-test-stream"></a>
## Test stream

Prefix asks for three unit scores and fewer than 300 visits. Wildcard and regexp ask for two unit scores.

Only prefix checks reduced visits. Scores alone cannot identify the stream implementation.

**Compared paths** · tests.rs:1091–1150 and MultiTermQuery.java:85–107

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L1091 (`crates/lucene-search/src/tests.rs#L1091`) · M81801, M81802

<a id="pone-test-wide"></a>
## Test wide

Check 100 ordered constant hits, then five top sizes from one to forty against a sorted 400-document exhaustive list.

Membership checked after sorting. The asserted result does not identify how the expansion was represented.

**Compared paths** · tests.rs:1153–1227 and MultiTermQuery.java:85–107, TopScoreDocCollector.java:26

**Commits** · `eb76a889c`, `c429e72c8`, `cf85e49ba`

- tests.rs L1153 (`crates/lucene-search/src/tests.rs#L1153`) · M81803, M81804

<a id="pone-test-fuzzy-budget"></a>
## Test fuzzy budget

Compare pruning enabled and disabled for winner lists and blended document frequency. Cover partial and zero capacity, edit and prefix limits, and rejection of a mid-walk budget increase.

Single dictionary. Zero capacity is a Rust helper case. No cross-leaf winner proof.

**Compared paths** · tests.rs:1246–1365 and FuzzyTermsEnum.java:194–226,260–268

**Commits** · `536939dfa`, `cf85e49ba`

- tests.rs L1246 (`crates/lucene-search/src/tests.rs#L1246`) · M81805, M81806, M81807, M81808

<a id="pone-test-fuzzy-single"></a>
## Test fuzzy single

Sort all solo cat hits against clause_scores and explicitly reject all-one scores.

Shared scorer logic can mask errors in the expansion itself.

**Compared paths** · tests.rs:1368–1425 and FuzzyQuery.java:34–61

**Commits** · `59db23bda`, `cf85e49ba`

- tests.rs L1368 (`crates/lucene-search/src/tests.rs#L1368`) · M81809

<a id="pone-test-solo"></a>
## Test solo

Compare direct and Boolean phrase hit sequences and score bits. Compare singleton pulsed term hit and score bits with its direct counterpart.

Output comparison without dispatch instrumentation.

**Compared paths** · tests.rs:1428–1507 and PhraseQuery.java:304–316, BooleanQuery.java

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L1428 (`crates/lucene-search/src/tests.rs#L1428`) · M81810, M81811

<a id="pone-test-mixed"></a>
## Test mixed

Mixed prefix, wildcard and regexp expect 300 flat contributions in 302 hits. Mixed fuzzy checks existence of a positive non-unit score. Absent fuzzy field leaves two hits.

The three assertions constrain different outputs. Only the wildcard family counts unit scores.

**Compared paths** · tests.rs:1515–1610 and MultiTermQuery.java:85–107,198–235, FuzzyQuery.java:61

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L1515 (`crates/lucene-search/src/tests.rs#L1515`) · M81812, M81813, M81814

<a id="pone-test-pruning"></a>
## Test pruning

Compare top two required and top three optional score bits with exhaustive counts 300 and 8550. Require fewer visits after pruning.

The score projections discard IDs.

**Compared paths** · tests.rs:1621–1744 and TopScoreDocCollector.java:26,113–156

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L1621 (`crates/lucene-search/src/tests.rs#L1621`) · M81815, M81816

<a id="pone-test-skip"></a>
## Test skip

Compare complete top three records and require a positive block skip counter with fewer than 8250 visits.

Single level-one term fixture only.

**Compared paths** · tests.rs:1747–1773 and TopScoreDocCollector.java:113–156

**Commits** · `7867edc49`, `cf85e49ba`

- tests.rs L1747 (`crates/lucene-search/src/tests.rs#L1747`) · M81817

<a id="pone-test-minimum"></a>
## Test minimum

Check zero and positive thresholds with required terms, two-of-three and one-of-two optional-only shapes, impossible minimum, exclusion and no optional inputs.

Membership in the body fixture only.

**Compared paths** · tests.rs:1778–1910 and BooleanWeight.java:289–336

**Commits** · `7c6679525`, `100fdaf92`, `cf85e49ba`

- tests.rs L1778 (`crates/lucene-search/src/tests.rs#L1778`) · M81818, M81819, M81820, M81821, M81822, M81823, M81824

<a id="pone-test-duplicates"></a>
## Test duplicates

Two copies of cat satisfy minimum two. Separate default-threshold collection checks identical IDs and exactly doubled score.

Duplicate scoring and occurrence counting use different requests.

**Compared paths** · tests.rs:1913–1976 and BooleanQuery.java, BooleanWeight.java:309–326

**Commits** · `100fdaf92`, `cf85e49ba`

- tests.rs L1913 (`crates/lucene-search/src/tests.rs#L1913`) · M81825

<a id="pone-test-nesting"></a>
## Test nesting

Compose nested required and optional queries. Check local two-hit threshold versus parent one, independent exclusions, purely negative child and three-level membership.

Selected small trees only.

**Compared paths** · tests.rs:1982–2159 and BooleanWeight.java:289–336

**Commits** · `48cc63b1f`, `100fdaf92`, `cf85e49ba`

- tests.rs L1982 (`crates/lucene-search/src/tests.rs#L1982`) · M81826, M81827, M81828, M81829, M81830, M81831, M81832

<a id="pone-test-nested-score"></a>
## Test nested score

Compare nested optional scores within 0.0001 to separate term runs. Cat and bird are disjoint. Dog and bird with minimum two require both contributions for doc one.

Individual term scores provide a composition reference only.

**Compared paths** · tests.rs:2162–2303 and BooleanWeight.java:289–336

**Commits** · `48cc63b1f`, `cf85e49ba`

- tests.rs L2162 (`crates/lucene-search/src/tests.rs#L2162`) · M81833, M81834

<a id="pone-test-deletes"></a>
## Test deletes

Reject missing required term and remove the only shared cat and dog doc by clearing live bit zero. Compare bird count with collected length.

Does not establish the order of filtering inside the scorer.

**Compared paths** · tests.rs:2306–2383 and BooleanWeight.java:297–307, TotalHitCountCollector.java

**Commits** · `cda79655a`, `a37e4abc2`, `cf85e49ba`

- tests.rs L2306 (`crates/lucene-search/src/tests.rs#L2306`) · M81835, M81836, M81837

<a id="pone-test-align"></a>
## Test align

Check alignment from zero, multiple starts, disjoint positions and a later valid candidate after an earlier miss.

The later-position fixture also contains a zero start. The multiple-candidate case isolates later alignment.

**Compared paths** · tests.rs:2389–2418 and ExactPhraseMatcher.java:148–178

**Commits** · `60030fbfc`, `cf85e49ba`

- tests.rs L2389 (`crates/lucene-search/src/tests.rs#L2389`) · M81838, M81839, M81840, M81841

<a id="pone-test-align-edge"></a>
## Test align edge

Cover single term, empty positions, empty query and repeated lists with or without consecutive occurrences.

Boolean existence only.

**Compared paths** · tests.rs:2421–2451 and PhraseQuery.java:304–316, ExactPhraseMatcher.java:148–178

**Commits** · `60030fbfc`, `cf85e49ba`

- tests.rs L2421 (`crates/lucene-search/src/tests.rs#L2421`) · M81842, M81843, M81844, M81845, M81846, M81847

<a id="pone-test-phrase-direct"></a>
## Test phrase direct

Adjacent alpha beta matches 8555, alpha alone matches all three positional docs, empty and missing inputs return none, repeated alpha matches 8556.

Direct helper on contiguous positions.

**Compared paths** · tests.rs:2465–2585 and PhraseQuery.java:304–316, ExactPhraseMatcher.java:148–178

**Commits** · `60030fbfc`, `cf85e49ba`

- tests.rs L2465 (`crates/lucene-search/src/tests.rs#L2465`) · M81848, M81849, M81850, M81851, M81852, M81853

<a id="pone-test-phrase-live"></a>
## Test phrase live

Slop five includes 8555 and 8557. Missing positional input returns an error. Clearing live bit 8555 eliminates the exact result.

Input errors concern Rust’s explicit streams.

**Compared paths** · tests.rs:2588–2679 and SloppyPhraseMatcher.java:189–220, PhraseQuery.java:460–520

**Commits** · `2e3d985bf`, `60030fbfc`, `cf85e49ba`

- tests.rs L2588 (`crates/lucene-search/src/tests.rs#L2588`) · M81854, M81855, M81856

<a id="pone-test-two-count"></a>
## Test two count

Compare branch-free counting, ordinary counting and first-match mode against membership of p plus one across 3000 deterministic samples.

First list deduplicated, second permits duplicates.

**Compared paths** · tests.rs:2688–2711 and ExactPhraseMatcher.java:148–178

**Commits** · `42a3beda6`, `cf85e49ba`

- tests.rs L2688 (`crates/lucene-search/src/tests.rs#L2688`) · M81857

<a id="pone-test-long"></a>
## Test long

Exceed inline capacity with two separated alignments. Replace a middle list with an unreachable position and require zero frequency.

Exercises cursor spill with short postings.

**Compared paths** · tests.rs:2714–2733 and ExactPhraseMatcher.java:148–178

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L2714 (`crates/lucene-search/src/tests.rs#L2714`) · M81858

<a id="pone-test-brute"></a>
## Test brute

For each first position check all remaining lists by offset containment. Compare count and existence across 200 samples each at widths one through four.

Independent contiguous-position reference. No duplicates in generated lists.

**Compared paths** · tests.rs:2736–2785 and ExactPhraseMatcher.java:148–178

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L2736 (`crates/lucene-search/src/tests.rs#L2736`) · M81859, M81860

<a id="pone-test-slop-helper"></a>
## Test slop helper

Wrap frequency and existence with repeat groups explicitly disabled.

Does not exercise repeated-term collision handling.

**Compared paths** · tests.rs:2794–2808 and SloppyPhraseMatcher.java:189–220

**Commits** · `074781688`, `cf85e49ba`

- tests.rs L2794 (`crates/lucene-search/src/tests.rs#L2794`) · M81861, M81862

<a id="pone-test-slop-weight"></a>
## Test slop weight

Compare zero-slop counts, tight unit weights and distance-two thirds. Include multiple starts, budget rejection and degenerate lists.

Hand-picked positions without repeat groups.

**Compared paths** · tests.rs:2811–2870 and SloppyPhraseMatcher.java:184–220

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L2811 (`crates/lucene-search/src/tests.rs#L2811`) · M81863, M81864, M81865, M81866, M81867

<a id="pone-test-slop-consistency"></a>
## Test slop consistency

Compare positive frequency with Boolean matching over six shapes and five slop settings.

Consistency can survive shared errors.

**Compared paths** · tests.rs:2873–2895 and SloppyPhraseMatcher.java:184–220

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L2873 (`crates/lucene-search/src/tests.rs#L2873`) · M81868

<a id="pone-test-two-merge"></a>
## Test two merge

Compare two-list specialized and general matchers across 20000 generated pairs in full and stop-first modes including zero increments.

Same-port differential check.

**Compared paths** · tests.rs:2902–2932 and ExactPhraseMatcher.java:148–178

**Commits** · `c4c51227d`, `cf85e49ba`

- tests.rs L2902 (`crates/lucene-search/src/tests.rs#L2902`) · M81869

<a id="pone-test-exact-count"></a>
## Test exact count

Check one contiguous match, three overlapping repeated matches, misalignment, empty input or slot, singleton frequency and two separated matches.

Contiguous offsets and small counts.

**Compared paths** · tests.rs:2935–2980 and ExactPhraseMatcher.java:148–182

**Commits** · `f9002cd3f`, `cf85e49ba`

- tests.rs L2935 (`crates/lucene-search/src/tests.rs#L2935`) · M81870, M81871, M81872, M81873, M81874, M81875, M81876

