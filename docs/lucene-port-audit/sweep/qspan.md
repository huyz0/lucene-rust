# Similarity, phrase repetition and span leaves

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="qspan-qspan-indri"></a>
## Qspan indri

Store the supplied collection model, overlap policy and mu. Score is the natural log of (frequency plus mu times collection probability) divided by (length plus mu). The explanation includes an optional boost, mu, term weight, document norm and model probability.

The score omits boost in both implementations. Construction does not validate mu here.

**Compared paths** · IndriDirichletSimilarity.java:40–92 and similarities.rs:1776–1825

**Commits** · `e732cd178`, `bd10e7071`

- similarities.rs L1776 (`crates/lucene-search/src/similarities.rs#L1776`) · M81094, M81095, M81096, M81097, M81098

<a id="qspan-qspan-axiom-params"></a>
## Qspan axiom params

Rust maps six explicit variants to the Java subclass names. Both check s and k are finite in the closed unit interval and query length is nonnegative.

Rust exposes all three parameters together. Java subclass constructors can supply fixed defaults.

**Compared paths** · Axiomatic.java:53–104,128–136 and similarities.rs:1841–1892,2050–2052

**Commits** · `e732cd178`, `81a2a4bbb`, `bd10e7071`

- similarities.rs L1841 (`crates/lucene-search/src/similarities.rs#L1841`) · M81099, M81100, M81111

<a id="qspan-qspan-axiom-frequency"></a>
## Qspan axiom frequency

F1 and F3 shift frequency by one before the two logarithms. F1 applies the average-length ratio. F2 leaves those two factors at one and uses a mixed frequency and length ratio.

Constant work for each term score. Logarithm implementation can affect rounding.

**Compared paths** · AxiomaticF1EXP.java:59–73, AxiomaticF1LOG.java:50–64, AxiomaticF2EXP.java:59–72, AxiomaticF2LOG.java:49–62, AxiomaticF3EXP.java:59–73, AxiomaticF3LOG.java:48–62 and similarities.rs:1894–1932

**Commits** · `e732cd178`, `bd10e7071`

- similarities.rs L1894 (`crates/lucene-search/src/similarities.rs#L1894`) · M81101, M81102, M81103, M81104

<a id="qspan-qspan-axiom-score"></a>
## Qspan axiom score

Choose power or log of (N+1)/df by variant. Subtract the query-length and document-length gamma only for F3, multiply by boost and floor the result at zero.

Requires usable document and collection statistics. Transcendental functions are compared algebraically.

**Compared paths** · Axiomatic.java:107–117, AxiomaticF1EXP.java:77–85, AxiomaticF2LOG.java:66–74, AxiomaticF3EXP.java:77–85, AxiomaticF3LOG.java:66–74 and similarities.rs:1936–1966,2044–2048

**Commits** · `e732cd178`, `bd10e7071`

- similarities.rs L1936 (`crates/lucene-search/src/similarities.rs#L1936`) · M81105, M81106, M81107, M81108, M81110

<a id="qspan-qspan-axiom-explain"></a>
## Qspan axiom explain

Recompute the four factors and gamma with named inputs. Describe the raw score, wrap a nonunit boost separately and add the legal minimum when the raw score is negative.

A bounded number of explanation records per term, with selected factors narrowed to floats.

**Compared paths** · Axiomatic.java:119–168, AxiomaticF1EXP.java:89–126, AxiomaticF2LOG.java:79–111, AxiomaticF3EXP.java:89–120 and similarities.rs:1970–2040,2055–2116

**Commits** · `bd10e7071`

- similarities.rs L1970 (`crates/lucene-search/src/similarities.rs#L1970`) · M81109, M81112, M81113

<a id="qspan-qspan-axiom-dispatch"></a>
## Qspan axiom dispatch

Expose overlap discounting, delegate scoring to the base scorer, select the variant class name and make an owned shared model for explanations.

The model itself is fixed size. Scorer construction also depends on term count.

**Compared paths** · SimilarityBase.java:45–80, Similarity.java:127–161 and similarities.rs:2159–2181

**Commits** · `81a2a4bbb`, `795bdfd5d`

- similarities.rs L2159 (`crates/lucene-search/src/similarities.rs#L2159`) · M81114, M81115, M81116, M81117

<a id="qspan-qspan-multisim"></a>
## Qspan multisim

Read norms from the first similarity and create a child scorer per configured model in input order. Rust rejects an empty collection during construction and clones the model handles for shared state.

Linear setup in models plus child scorer work. Java stores the supplied array and indexes the first element for norm selection.

**Compared paths** · MultiSimilarity.java:37–55 and similarities.rs:2197–2233

**Commits** · `e732cd178`, `65887edd6`, `81a2a4bbb`, `795bdfd5d`

- similarities.rs L2197 (`crates/lucene-search/src/similarities.rs#L2197`) · M81118, M81119, M81120, M81121, M81122

<a id="qspan-qspan-field-config"></a>
## Qspan field config

Implement abstract per-field selection with a map, replacement on insertion and a default. An optional shared statistics source travels with the wrapper and has an opaque Debug name.

Statistics transport is a Rust integration choice. Named lookup hashes the requested field.

**Compared paths** · PerFieldSimilarityWrapper.java:31–48, IndexSearcher.java:1142–1174 and similarities.rs:2251–2284,2294–2296

**Commits** · `e732cd178`, `ad8a0d572`

- similarities.rs L2251 (`crates/lucene-search/src/similarities.rs#L2251`) · M81123, M81124, M81125, M81126, M81127, M81129

<a id="qspan-qspan-field-routing"></a>
## Qspan field routing

Delegate norms, scoring and typed similarity access to the model selected by field. Rust reports the common wrapper name while Java can name the chosen concrete subclass.

One lookup per dispatch at each wrapper level, excluding nested operations.

**Compared paths** · PerFieldSimilarityWrapper.java:33–48 and similarities.rs:2288–2290,2300–2312,2322–2328

**Commits** · `e732cd178`, `65887edd6`, `81a2a4bbb`, `951494268`, `795bdfd5d`

- similarities.rs L2288 (`crates/lucene-search/src/similarities.rs#L2288`) · M81128, M81130, M81131, M81133, M81134

<a id="qspan-qspan-field-default"></a>
## Qspan field default

The Rust default BM25 shortcut requires no custom statistics and unanimous default models across fallback and overrides. Shared ownership for explanation clones the map and retains handles to child models.

These are Rust adaptation steps. Java delegates a requested field directly and keeps the searcher similarity reference.

**Compared paths** · PerFieldSimilarityWrapper.java:37–48, IndexSearcher.java:947–989 and similarities.rs:2314–2320,2330–2332

**Commits** · `e732cd178`, `3cc120cba`, `951494268`

- similarities.rs L2314 (`crates/lucene-search/src/similarities.rs#L2314`) · M81132, M81135

<a id="qspan-qspan-field-failure"></a>
## Qspan field failure

Rust exposes errors kept by script scorers. Inspect fallback and named models, take the earliest ordered failure if present, otherwise the first model providing an error.

Linear passes over a flat configuration and recursive delegation for nested wrappers. Java lacks this deferred error interface.

**Compared paths** · Similarity.java:164–208, PerFieldSimilarityWrapper.java:37–48 and similarities.rs:2334–2350

**Commits** · `7addd2d04`, `5201a8093`

- similarities.rs L2334 (`crates/lucene-search/src/similarities.rs#L2334`) · M81136, M81137

<a id="qspan-qspan-bm25-config"></a>
## Qspan bm25 config

Defaults are k1=1.2 and b=0.75. Reject negative or nonfinite k1 and b outside the finite closed unit interval. Public getters expose the validated pair.

Parameter access is constant. Zero k1 is allowed in both.

**Compared paths** · BM25Similarity.java:46–100,318–328 and similarity.rs:124–167

**Commits** · `2773132c6`, `eb76a889c`

- similarity.rs L124 (`crates/lucene-search/src/similarity.rs#L124`) · M81163, M81164, M81165, M81166

<a id="qspan-qspan-bm25-components"></a>
## Qspan bm25 components

IDF uses natural log in double and narrows to float. The direct normalized TF ratio and reciprocal length factor use k1, b and length relative to average.

The direct ratio is algebraic. Ranking uses the scorer subtraction form with different rounding.

**Compared paths** · BM25Similarity.java:102–108,181–185,277–293 and similarity.rs:209–229

**Commits** · `e75511dd2`, `7f47ee1f5`, `eb76a889c`

- similarity.rs L209 (`crates/lucene-search/src/similarity.rs#L209`) · M81168, M81169, M81170

<a id="qspan-qspan-bm25-apply"></a>
## Qspan bm25 apply

The convenience score supplies defaults or a parameter pair and computes IDF and inverse length. Batch scoring checks equal input lengths, clears output and zips integer frequencies with precomputed reciprocals for the same subtractive score.

Linear batch work with reusable output capacity. Java batch code also maps norm bytes to reciprocals.

**Compared paths** · BM25Similarity.java:173–185,221–261 and similarity.rs:269–323

**Commits** · `7867edc49`, `e75511dd2`, `2773132c6`, `eb76a889c`

- similarity.rs L269 (`crates/lucene-search/src/similarity.rs#L269`) · M81172, M81173, M81174

<a id="qspan-qspan-bound-decoded"></a>
## Qspan bound decoded

Use a supplied weight or derive IDF once. Decode every impact norm, compute its BM25 score with default parameters and retain the maximum from zero.

Linear work and constant auxiliary space. Java feeds a scratch batch to the similarity.

**Compared paths** · MaxScoreCache.java:74–90, BM25Similarity.java:221–237 and similarity.rs:360–392

**Commits** · `898ecb695`, `eb76a889c`, `7867edc49`

- similarity.rs L360 (`crates/lucene-search/src/similarity.rs#L360`) · M81175, M81176

<a id="qspan-qspan-bound-table"></a>
## Qspan bound table

Maximize frequency times the reciprocal-table entry and apply the monotone score transformation once. The encoded variant streams deltas directly through a callback. Decoded empty input returns zero, encoded empty or failed input returns None.

Requires a consistent table and monotone scoring parameters. Linear scan avoids per-impact division and intermediate decoded lists on the encoded path.

**Compared paths** · MaxScoreCache.java:74–90, BM25Similarity.java:181–185,221–237 and similarity.rs:404–434

**Commits** · `1b50f2d87`, `4e24fe93c`

- similarity.rs L404 (`crates/lucene-search/src/similarity.rs#L404`) · M81177, M81178

<a id="qspan-qspan-bound-unit"></a>
## Qspan bound unit

Use the maximum frequency under one common inverse length and default parameters, deriving IDF once if required. No impacts yield zero.

Rust helper assumes unit length and unit average together. Omitted norms in Java still use the actual field average. Separate from a supplied FieldNorms table.

**Compared paths** · MaxScoreCache.java:74–90, Similarity.java:192–197, BM25Similarity.java:107–108,181–185 and similarity.rs:445–474

**Commits** · `eb76a889c`, `7867edc49`, `1b50f2d87`

- similarity.rs L445 (`crates/lucene-search/src/similarity.rs#L445`) · M81179, M81180

<a id="qspan-qspan-test-bm25-factors"></a>
## Qspan test bm25 factors

Hand calculations and ordering assertions exercise decreasing IDF including a positive all-documents value, TF, the combined score, zero frequency and short versus long decoded lengths. Signed norm bytes are decoded through the low byte.

Small numerical assertions read only. The all-documents assertion checks positive IDF despite its name.

**Compared paths** · BM25Similarity.java:102–117,221–237 and similarity/tests.rs:52–116,290–313,545–560

**Commits** · `cf85e49ba`, `e75511dd2`, `78b90f7d0`, `7f47ee1f5`

- tests.rs L52 (`crates/lucene-search/src/similarity/tests.rs#L52`) · M81139, M81140, M81141, M81142, M81143, M81144, M81152, M81153, M81154, M81162

<a id="qspan-qspan-test-bm25-parameters"></a>
## Qspan test bm25 parameters

Exercise invalid values, endpoints, defaults and a custom pair. Compare the direct algebra to scorer rounding on a grid, expect at least one bit difference and compare selected reciprocal table entries.

Examples establish the intended rounding policy without exhaustive coverage of parameter space.

**Compared paths** · BM25Similarity.java:46–100,181–185,221–237 and similarity/tests.rs:119–197,230–287

**Commits** · `cf85e49ba`, `2773132c6`, `eb76a889c`

- tests.rs L119 (`crates/lucene-search/src/similarity/tests.rs#L119`) · M81145, M81146, M81147, M81149, M81150, M81151

<a id="qspan-qspan-test-bound-arithmetic"></a>
## Qspan test bound arithmetic

Fixtures compare the bound with individual impact scores, a single hand-calculated pair and an earlier winning pair despite greater frequency later. Empty and unit-length paths are included.

Synthetic impact arrays, separate from actual index decoding and threshold propagation.

**Compared paths** · MaxScoreCache.java:74–90 and similarity/tests.rs:200–227,316–332,390–471

**Commits** · `cf85e49ba`, `898ecb695`, `eb76a889c`

- tests.rs L200 (`crates/lucene-search/src/similarity/tests.rs#L200`) · M81148, M81155, M81157, M81158, M81159

<a id="qspan-qspan-test-bound-table"></a>
## Qspan test bound table

Encode frequency and norm deltas and compare bound bits with the decoded table path. Reject empty and truncated input. A deterministic 500-case generator compares table and common-norm shortcuts with arithmetic scans.

Small lists and ordinary finite averages and weights. No timing or execution claim.

**Compared paths** · MaxScoreCache.java:74–90, BM25Similarity.java:221–261 and similarity/tests.rs:10–49,340–387

**Commits** · `cf85e49ba`, `4e24fe93c`, `1b50f2d87`

- tests.rs L10 (`crates/lucene-search/src/similarity/tests.rs#L10`) · M81138, M81156

<a id="qspan-qspan-test-pruning"></a>
## Qspan test pruning

Compare exhaustive scoring with a cursor loop which uses impact bounds after the queue fills. Both synthetic arrays have six postings in two blocks and fixed top one or two. Norm retrieval scans the document array.

Both fixtures place the strongest postings in the first block. This is a test helper with a separate cursor loop from production. No tests run.

**Compared paths** · MaxScoreCache.java:74–101, ImpactsDISI.java:44–110 and similarity.rs:505–590, similarity/tests.rs:474–542

**Commits** · `898ecb695`, `cf85e49ba`

- tests.rs L474 (`crates/lucene-search/src/similarity/tests.rs#L474`) · M81160, M81161
- similarity.rs L505 (`crates/lucene-search/src/similarity.rs#L505`) · M81181

<a id="qspan-qspan-test-phrase-bases"></a>
## Qspan test phrase bases

Fixture helpers build one-term slots from text, collect borrowed slices and either detect repeats or explicitly assume none for boolean and frequency checks.

Direct matcher inputs bypass the postings reader and scorer.

**Compared paths** · SloppyPhraseMatcher.java:168–220,603–630 and sloppy_phrase/tests.rs:4–23

**Commits** · `074781688`, `cf85e49ba`

- tests.rs L4 (`crates/lucene-search/src/sloppy_phrase/tests.rs#L4`) · M81245, M81246, M81247, M81248

<a id="qspan-qspan-test-phrase-cost"></a>
## Qspan test phrase cost

Examples compare transposition, absolute separation, adjacency, three-slot window width, local minimization and summed match weights. A small grid checks zero-slop two-slot adjacency.

Synthetic shifted-position windows. The exact scorer has a separate implementation.

**Compared paths** · SloppyPhraseMatcher.java:182–220, PhraseScorer.java:84–95 and sloppy_phrase/tests.rs:26–59,186–196,302–326

**Commits** · `074781688`, `cf85e49ba`

- tests.rs L26 (`crates/lucene-search/src/sloppy_phrase/tests.rs#L26`) · M81249, M81250, M81251, M81252, M81260, M81264, M81265, M81266

<a id="qspan-qspan-test-phrase-repeats"></a>
## Qspan test phrase repeats

Assertions distinguish equal offsets from distinct ones for a repeated term. Other fixtures inspect grouping, collision repair, overlapping occurrences and exhaustion.

The repeat model is supplied by the test. The positional example uses the plain phrase helper.

**Compared paths** · SloppyPhraseMatcher.java:301–358,449–487,540–563 and sloppy_phrase/tests.rs:62–114,161–183,199–211

**Commits** · `074781688`, `ac04e49f8`, `cf85e49ba`

- tests.rs L62 (`crates/lucene-search/src/sloppy_phrase/tests.rs#L62`) · M81253, M81254, M81255, M81259, M81261

<a id="qspan-qspan-test-phrase-graph"></a>
## Qspan test phrase graph

Alternative slots connect directly or transitively through repeated terms. The examples expect shared-position collisions to block a match until another occurrence exists.

Small hand-built graphs with no field lookup.

**Compared paths** · SloppyPhraseMatcher.java:565–593,636–687 and sloppy_phrase/tests.rs:117–158

**Commits** · `074781688`, `cf85e49ba`

- tests.rs L117 (`crates/lucene-search/src/sloppy_phrase/tests.rs#L117`) · M81256, M81257, M81258

<a id="qspan-qspan-test-phrase-edges"></a>
## Qspan test phrase edges

Handle empty and single lists, then generate 20000 short sorted samples. Compare pair frequency and deferred completion to the general walk, including three slots with repeats, explicit offsets and first-match checks.

The oracle is another Rust traversal. No independent Java execution or test run.

**Compared paths** · PhraseQuery.java:304–318, SloppyPhraseMatcher.java:168–220, PhraseScorer.java:51–68,84–95 and sloppy_phrase/tests.rs:214–299

**Commits** · `cf85e49ba`, `d0853cfb8`, `4bc4af6b8`

- tests.rs L214 (`crates/lucene-search/src/sloppy_phrase/tests.rs#L214`) · M81262, M81263

<a id="qspan-qspan-repeat-forms"></a>
## Qspan repeat forms

Use a negative group id per independent slot. Convert ordinary terms to singleton slices or borrow multi-phrase arrays before repetition detection.

O(slots) slice descriptors and group ids. The multi-phrase adapter takes no offsets.

**Compared paths** · SloppyPhraseMatcher.java:501–519,603–630 and sloppy_phrase.rs:84–97,130–133

**Commits** · `074781688`

- sloppy_phrase.rs L84 (`crates/lucene-search/src/sloppy_phrase.rs#L84`) · M81267, M81268, M81270

<a id="qspan-qspan-repeat-explicit"></a>
## Qspan repeat explicit

If detection finds any repeated term, reset group ids and compare unassigned slots against later slots, excluding equal offsets. Assignment to an earlier group suppresses a later lead.

Rust tests term identity using the full query lists. Java compares first raw positions among repeating slots in a sloppy matcher.

**Compared paths** · SloppyPhraseMatcher.java:540–563 and sloppy_phrase.rs:103–126

**Commits** · `ac04e49f8`

- sloppy_phrase.rs L103 (`crates/lucene-search/src/sloppy_phrase.rs#L103`) · M81269

<a id="qspan-qspan-repeat-graph"></a>
## Qspan repeat graph

Number terms when seen twice, identify participating slots and use term keys for the single-term case. Merge shared repeated ordinals by union-find with path halving for alternatives. Java merges intersecting ordinal bitsets.

Rust stores counts, representatives and slot ids instead of dense per-slot bitsets. The source explicitly chooses document-independent grouping.

**Compared paths** · SloppyPhraseMatcher.java:540–593,603–687 and sloppy_phrase.rs:143–247

**Commits** · `074781688`

- sloppy_phrase.rs L143 (`crates/lucene-search/src/sloppy_phrase.rs#L143`) · M81271, M81272, M81273

<a id="qspan-qspan-sloppy-state"></a>
## Qspan sloppy state

Borrow decoded lists and reset or allocate scratch. Group counts become prefix boundaries, then fill slots and per-group indices in input order. Track optional explicit offsets and preallocate flags up to the widest group. Return owned buffers for reuse.

O(slots plus groups) metadata before position initialization. Java sorts group members by query offset.

**Compared paths** · SloppyPhraseMatcher.java:83–103,168–179,501–536 and sloppy_phrase.rs:339–439,456–472

**Commits** · `074781688`, `2c5bdad1c`, `b1446c567`

- sloppy_phrase.rs L339 (`crates/lucene-search/src/sloppy_phrase.rs#L339`) · M81274, M81275, M81278, M81279

<a id="qspan-qspan-sloppy-cursors"></a>
## Qspan sloppy cursors

Initialize at the first occurrence. Store raw position minus query offset, maintain the maximum on advance and add the offset back to retrieve a raw position.

Rust uses widened i64 arithmetic and array cursors over decoded input. Java uses int postings positions.

**Compared paths** · PhrasePositions.java:42–61, SloppyPhraseMatcher.java:286–295,598–600 and sloppy_phrase.rs:475–509

**Commits** · `074781688`, `2c5bdad1c`

- sloppy_phrase.rs L475 (`crates/lucene-search/src/sloppy_phrase.rs#L475`) · M81280, M81281, M81282, M81283

<a id="qspan-qspan-sloppy-collisions"></a>
## Qspan sloppy collisions

Find another member sharing a raw position, compare adjusted positions then offsets for the cursor to advance and address the member by its index in the flattened repeat group.

Linear scan per collision check. Group-local indexing assumes consistent repetition metadata.

**Compared paths** · SloppyPhraseMatcher.java:341–358 and sloppy_phrase.rs:512–538

**Commits** · `074781688`

- sloppy_phrase.rs L512 (`crates/lucene-search/src/sloppy_phrase.rs#L512`) · M81284, M81285, M81286

<a id="qspan-qspan-sloppy-queue"></a>
## Qspan sloppy queue

Order by adjusted position, query offset and slot ordinal. Rust maintains a sorted index vector via partition-point insertion and removal at zero. Java uses a priority queue.

Logarithmic insertion search with linear element movement in Rust. Queue length is the number of active slots.

**Compared paths** · PhraseQueue.java:21–39, SloppyPhraseMatcher.java:189–218 and sloppy_phrase.rs:540–555

**Commits** · `074781688`

- sloppy_phrase.rs L540 (`crates/lucene-search/src/sloppy_phrase.rs#L540`) · M81287, M81288, M81289

<a id="qspan-qspan-sloppy-init"></a>
## Qspan sloppy init

Reset maximum. Independent slots load their first positions directly into the queue. Repeated slots load together, resolve collisions then fill the queue and reconstruct the maximum.

The cost includes queue insertion, initial movement and any repeat collisions.

**Compared paths** · SloppyPhraseMatcher.java:379–436 and sloppy_phrase.rs:558–600

**Commits** · `074781688`

- sloppy_phrase.rs L558 (`crates/lucene-search/src/sloppy_phrase.rs#L558`) · M81290, M81291, M81292, M81293

<a id="qspan-qspan-sloppy-spread"></a>
## Qspan sloppy spread

Spread identical terms by advancing member j by j occurrences. Alternatives advance the lesser colliding member. On later collisions track changed indices, pop until repaired and reinsert the stack backward.

Initial spreading can advance quadratically in a repeat group in both. Reusable Rust flags replace a fresh Java bitset.

**Compared paths** · SloppyPhraseMatcher.java:301–338,449–487 and sloppy_phrase.rs:604–689

**Commits** · `074781688`

- sloppy_phrase.rs L604 (`crates/lucene-search/src/sloppy_phrase.rs#L604`) · M81294, M81295

<a id="qspan-qspan-sloppy-window"></a>
## Qspan sloppy window

Advance the minimum cursor while minimizing end minus position. On overtaking the next slot restore order, report the previous window when within slop or restart at the new minimum. Final exhaustion tests the last length. Weight is float reciprocal of one plus length.

This is a greedy walk, not enumeration of all combinations. Cost also includes queue and collision repairs.

**Compared paths** · SloppyPhraseMatcher.java:182–221 and sloppy_phrase.rs:692–728

**Commits** · `074781688`, `4f0de322b`

- sloppy_phrase.rs L692 (`crates/lucene-search/src/sloppy_phrase.rs#L692`) · M81296, M81297

<a id="qspan-qspan-sloppy-frequency"></a>
## Qspan sloppy frequency

An empty input or missing slot yields zero. One slot uses its occurrence count. A match probe stops at the first alignment. Full frequency sums weights in order with scratch reuse. Explicit positions feed the general matcher.

The pair specialization is selected only for two nonrepeating implicit slots. Input lists must be sorted.

**Compared paths** · PhraseQuery.java:304–318, PhraseScorer.java:51–68,84–95 and sloppy_phrase.rs:742–792,911–970

**Commits** · `074781688`, `2c5bdad1c`, `d0853cfb8`, `b1446c567`

- sloppy_phrase.rs L742 (`crates/lucene-search/src/sloppy_phrase.rs#L742`) · M81298, M81299, M81300, M81304, M81305

<a id="qspan-qspan-sloppy-resume"></a>
## Qspan sloppy resume

First confirmation yields the first weight and a done marker, paired indices or queue maximum. Finish restores the saved state and sums later windows only if scoring is requested. A test helper checks positivity.

Resumption depends on retaining the same document, buffers and slot configuration. It saves later traversal when only membership is needed.

**Compared paths** · PhraseScorer.java:51–68,84–95 and sloppy_phrase.rs:804–907

**Commits** · `4bc4af6b8`, `ed0f96664`

- sloppy_phrase.rs L804 (`crates/lucene-search/src/sloppy_phrase.rs#L804`) · M81301, M81302, M81303

<a id="qspan-qspan-sloppy-spans"></a>
## Qspan sloppy spans

Capture the lead slot, raw position and occurrence index before advancing. Merge its endpoints with all current starts and nonlead ends. Missing offsets default to minus one. Store clamped endpoints in four i32 values per match.

The Rust path builds an owned output vector and scans slots per match. Java exposes endpoints via the matcher.

**Compared paths** · SloppyPhraseMatcher.java:223–283, PhraseWeight.java:105–159 and sloppy_phrase.rs:442–453,984–1034

**Commits** · `4f0de322b`, `b9f8ad9a0`

- sloppy_phrase.rs L442 (`crates/lucene-search/src/sloppy_phrase.rs#L442`) · M81276, M81277, M81306

<a id="qspan-qspan-sloppy-pair"></a>
## Qspan sloppy pair

Simulate the two-entry queue with two monotone list indices. Ties choose the first slot. Track the best window while advancing one list until crossing, then return the first weight with optional continuation or sum all weights.

Linear in consumed positions with constant extra cursor state. Restricted to two distinct implicit slots.

**Compared paths** · SloppyPhraseMatcher.java:182–221, PhraseQueue.java:27–39 and sloppy_phrase.rs:1042–1131

**Commits** · `d0853cfb8`, `c6b3eb81e`, `4bc4af6b8`

- sloppy_phrase.rs L1042 (`crates/lucene-search/src/sloppy_phrase.rs#L1042`) · M81307, M81308

<a id="qspan-qspan-frequent-order"></a>
## Qspan frequent order

Rank by document frequency alone or use total frequency as secondary comparison. Default construction chooses DF order. Expose retained size and compare size and comparator identity.

Rust uses function addresses and Java comparator equality. Custom comparator semantics are caller-defined.

**Compared paths** · SpanMultiTermQueryWrapper.java:276–308,348–369 and spans/frequent_terms.rs:49–85,138–140

**Commits** · `847767c22`

- frequent_terms.rs L49 (`crates/lucene-search/src/spans/frequent_terms.rs#L49`) · M81364, M81365, M81366, M81367, M81368, M81370

<a id="qspan-qspan-frequent-rewrite"></a>
## Qspan frequent rewrite

Sum statistics across leaves before ranking. Rust builds an ordered tree keyed by raw bytes and offers terms in that order to a strictly replacing heap. Java sorts a term hash and retains term states. Pop least first into a span OR.

Both collect distinct terms before the top-size cut. Rust also receives one leaf expansion vector at a time and emits plain term nodes for later lookup.

**Compared paths** · SpanMultiTermQueryWrapper.java:310–355, ScoringRewrite.java:104–165, util/PriorityQueue.java:203–215 and spans/frequent_terms.rs:93–132

**Commits** · `847767c22`

- frequent_terms.rs L93 (`crates/lucene-search/src/spans/frequent_terms.rs#L93`) · M81369

<a id="qspan-qspan-test-frequent"></a>
## Qspan test frequent

Build ranked example terms and assert doc-frequency ties, total-frequency ordering, comparator and size differences. A bounded queue rejects a tie, accepts a better replacement, pops in order and handles zero capacity.

Small isolated ordering and heap checks, with no dictionary or segment involved. Tests read only.

**Compared paths** · SpanMultiTermQueryWrapper.java:287–308,364–369, util/PriorityQueue.java:203–215 and spans/frequent_terms.rs:147–185

**Commits** · `847767c22`

- frequent_terms.rs L147 (`crates/lucene-search/src/spans/frequent_terms.rs#L147`) · M81371, M81372, M81373

<a id="qspan-qspan-collector"></a>
## Qspan collector

Provide current leaf and position and a reset hook for movement to a new match. Rust supplies TermSpans to expose both postings data and term identity.

Callers decide which data to read and how to store it.

**Compared paths** · SpanCollector.java:28–41 and spans/mod.rs:51–53

**Commits** · `4f1a01cc0`

- mod.rs L51 (`crates/lucene-search/src/spans/mod.rs#L51`) · M81374, M81375

<a id="qspan-qspan-document-interface"></a>
## Qspan document interface

Document id, next, seek and cost describe approximation movement. Rust separates confirmation, its estimated cost and two-phase availability on the trait. Java exposes an optional two-phase view.

The caller must confirm candidates for a two-phase child before accessing positions.

**Compared paths** · DocIdSetIterator.java:116–184, Spans.java:29–91, TwoPhaseIterator.java:83–110 and spans/mod.rs:59–72

**Commits** · `4f1a01cc0`, `4c5e67d72`

- mod.rs L59 (`crates/lucene-search/src/spans/mod.rs#L59`) · M81376, M81377, M81378, M81379, M81380, M81381, M81382

<a id="qspan-qspan-position-interface"></a>
## Qspan position interface

Expose start, end, width and collection. Default positional seek repeatedly advances until start reaches target. Document-start and occurrence hooks default to no work. Sloppy frequency delegates to the common width-weighted loop.

Default seek scales with positions consumed. Gap spans specialize seeking.

**Compared paths** · Spans.java:33–74,101–111, NearSpansOrdered.java:125–139, SpanScorer.java:88–123 and spans/mod.rs:74–102

**Commits** · `4f1a01cc0`, `2507b57b2`, `3d126e452`

- mod.rs L74 (`crates/lucene-search/src/spans/mod.rs#L74`) · M81383, M81384, M81385, M81386, M81387, M81388, M81389, M81390, M81391

<a id="qspan-qspan-box-documents"></a>
## Qspan box documents

Dispatch document, cost and confirmation operations to either an inline term or boxed implementation. Generic boxing creates the dynamic branch.

Constant dispatch overhead per operation in addition to child work. Only the nonterm arm requires trait-object dispatch.

**Compared paths** · Spans.java:29–91, DocIdSetIterator.java:116–184 and spans/mod.rs:120–122,140–166

**Commits** · `2507b57b2`, `38325150f`

- mod.rs L120 (`crates/lucene-search/src/spans/mod.rs#L120`) · M81392, M81393, M81394, M81395, M81396, M81397, M81398, M81399

<a id="qspan-qspan-box-positions"></a>
## Qspan box positions

Forward position movement, endpoints, width, collection, both scoring hooks and frequency via the same term versus dynamic branches. Specialized seek and frequency remain available through wrapping.

The wrapper adds no position buffer of its own.

**Compared paths** · Spans.java:33–74,101–111, SpanScorer.java:88–123 and spans/mod.rs:168–202

**Commits** · `2507b57b2`, `38325150f`, `3d126e452`

- mod.rs L168 (`crates/lucene-search/src/spans/mod.rs#L168`) · M81400, M81401, M81402, M81403, M81404, M81405, M81406, M81407, M81408

<a id="qspan-qspan-term-docs"></a>
## Qspan term docs

Next and advance reset position and loading flags, loading the new frequency and resetting the count on a live cursor. Term spans are exact, and report stored document and position costs.

Document movement is delegated to the underlying posting form. Buffers may keep capacity.

**Compared paths** · TermSpans.java:40–77,110–124 and spans/mod.rs:244–252,308–334

**Commits** · `4f1a01cc0`, `38b65ce8f`

- mod.rs L244 (`crates/lucene-search/src/spans/mod.rs#L244`) · M81409, M81413, M81414, M81415, M81416, M81417, M81418, M81419

<a id="qspan-qspan-term-positions"></a>
## Qspan term positions

Try the inline decoded-block cursor first when payload streaming is off. Otherwise handle exhaustion, lazy reads or an on-demand flat list. A term has width zero, exclusive end one past start and unchanged boundary sentinels. Collection visits the leaf.

The flat branch fills a per-document positions vector. The lazy branch reads a position per call.

**Compared paths** · TermSpans.java:78–124 and spans/mod.rs:258–277,338–372

**Commits** · `4f1a01cc0`, `38b65ce8f`, `1561bf12a`, `f68e9613f`

- mod.rs L258 (`crates/lucene-search/src/spans/mod.rs#L258`) · M81410, M81420, M81421, M81422, M81423, M81424

<a id="qspan-qspan-term-payloads"></a>
## Qspan term payloads

Read current payload directly if configured to stream. Otherwise retrieve the document occurrence list once and index it using the current occurrence count minus one, treating an empty payload as absent.

Storage for fallback occurrence access follows document term frequency and payload sizes.

**Compared paths** · TermSpans.java:115–124,135–141, SpanCollector.java:30–39 and spans/mod.rs:281–303

**Commits** · `4f1a01cc0`, `f68e9613f`, `4c5e67d72`, `df6ad5a8a`

- mod.rs L281 (`crates/lucene-search/src/spans/mod.rs#L281`) · M81411, M81412

<a id="qspan-qspan-term-open"></a>
## Qspan term open

Skip absent fields and terms. Require indexed positions and a positions input. Estimate position cost as four times the sum of 128 and seven times mean occurrences. Select posting and payload modes and keep document frequency as cost.

Java reuses a supplied term state. Rust looks up the term and copies its identity. Streaming depends on codec and payload support.

**Compared paths** · SpanTermQuery.java:131–193 and spans/mod.rs:378–423

**Commits** · `4f1a01cc0`, `80d7887d5`

- mod.rs L378 (`crates/lucene-search/src/spans/mod.rs#L378`) · M81425

<a id="qspan-qspan-conj-order"></a>
## Qspan conj order

Sort subspan indices by document cost. Store two leads and the remaining order, delegate id and cost to the first and sum positional match costs separately.

Setup sorts O(n log n) in child count. Near query factories validate arity before constructing this helper.

**Compared paths** · ConjunctionSpans.java:34–51,77–101, ConjunctionDISI.java:94–144,154–164 and spans/mod.rs:439–456

**Commits** · `4f1a01cc0`, `1561bf12a`

- mod.rs L439 (`crates/lucene-search/src/spans/mod.rs#L439`) · M81426, M81427, M81428

<a id="qspan-qspan-conj-docs"></a>
## Qspan conj docs

Next or seek the first lead. Leapfrog with the second lead until aligned, then seek lagging followers and restart from an overshoot. Return the common id or exhaustion.

This helper only aligns approximations. Rust makes the confirmation step explicit.

**Compared paths** · ConjunctionDISI.java:166–213, ConjunctionSpans.java:53–75 and spans/mod.rs:458–491

**Commits** · `4f1a01cc0`, `1561bf12a`

- mod.rs L458 (`crates/lucene-search/src/spans/mod.rs#L458`) · M81429, M81430, M81431

<a id="qspan-qspan-conj-check"></a>
## Qspan conj check

Return false on the first failed child confirmation. Rust visits the supplied child slice in sequence. Java orders its two-phase confirmations by match cost.

Work depends on confirmation order, selectivity and positions visited by each child.

**Compared paths** · ConjunctionSpans.java:77–134, ConjunctionDISI.java:349–375 and spans/mod.rs:494–501

**Commits** · `4f1a01cc0`, `1561bf12a`

- mod.rs L494 (`crates/lucene-search/src/spans/mod.rs#L494`) · M81432

<a id="qspan-qspan-gap-docs"></a>
## Qspan gap docs

A gap starts with document and position minus one. Next increments the document, advance assigns the target and both reset the position. Confirmation is unconditional with zero estimated costs.

Synthetic gap has no document boundary of its own. Intended for ordered conjunction with actual postings.

**Compared paths** · SpanNearQuery.java:374–385,412–440 and spans/mod.rs:515–549

**Commits** · `3d126e452`

- mod.rs L515 (`crates/lucene-search/src/spans/mod.rs#L515`) · M81433, M81434, M81435, M81436, M81437, M81438, M81439, M81440

<a id="qspan-qspan-gap-positions"></a>
## Qspan gap positions

Increment an unconstrained position or jump directly to the previous end, report end as position plus width and contribute no collected terms.

Constant work. Gap end uses wrapping signed arithmetic.

**Compared paths** · SpanNearQuery.java:384–412, NearSpansOrdered.java:125–139 and spans/mod.rs:550–570

**Commits** · `3d126e452`

- mod.rs L550 (`crates/lucene-search/src/spans/mod.rs#L550`) · M81441, M81442, M81443, M81444, M81445, M81446

<a id="qspan-qspan-near-ordered"></a>
## Qspan near ordered

Create the conjunction and initialize endpoint sentinels. For each leading position advance every later start to its predecessor end. Sum intervening gaps, stop when a child exhausts, and remember the first alignment fitting slop.

Checks follow clause order because the match is ordered. Work depends on advances and failed stretches.

**Compared paths** · NearSpansOrdered.java:49–73,102–139 and spans/mod.rs:588–632

**Commits** · `4f1a01cc0`, `1561bf12a`, `3d126e452`

- mod.rs L588 (`crates/lucene-search/src/spans/mod.rs#L588`) · M81447, M81448, M81449

<a id="qspan-qspan-near-approximation"></a>
## Qspan near approximation

Ordered near delegates id, next, target advance and cost to the common approximation helper. Java also exposes this conjunction as the approximation of its two-phase iterator.

The remaining confirmation and position methods belong to the following batch.

**Compared paths** · ConjunctionSpans.java:42–75,77–100 and spans/mod.rs:636–647

**Commits** · `4f1a01cc0`, `1561bf12a`

- mod.rs L636 (`crates/lucene-search/src/spans/mod.rs#L636`) · M81450, M81451, M81452, M81453

