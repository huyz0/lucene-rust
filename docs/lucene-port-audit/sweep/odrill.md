# Drill-sideways dispatch and scoring

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="odrill-odrill_new"></a>
## Odrill new

Move base clause, dimension list and simultaneous scoring flag into the query in constant time.

Rust accepts collector managers at search time.

**Compared paths** · drill_sideways_query.rs:47–57 ↔ DrillSidewaysQuery.java:60–91

**Commits** · `5135a5f8d`, `df6ad5a8a`

- drill_sideways_query.rs L47 (`crates/lucene-search/src/drill_sideways_query.rs#L47`) · M74046

<a id="odrill-odrill_search"></a>
## Odrill search

Validate manager arity, prepare a synthetic Boolean query with base required and dimensions as filters, rewrite its children individually and share statistics. Process sorted leaves per slice with a main collector, unscored dimension scorers and stable cost sorting. Reduce mains and retain per-leaf side collectors.

Setup includes per-leaf dimension construction and O(D log D) sorting. A missing base or more than one missing dimension finishes sides without scoring.

**Compared paths** · drill_sideways_query.rs:69–192 ↔ DrillSidewaysQuery.java:100–116,127–201, IndexSearcher.java:836–874

**Commits** · `5135a5f8d`, `c44d95fed`, `1a6330064`, `39d12f5ed`, `df6ad5a8a`

- drill_sideways_query.rs L69 (`crates/lucene-search/src/drill_sideways_query.rs#L69`) · M74047

<a id="odrill-odrill_mode_test"></a>
## Odrill mode test

Test intends to distinguish main collector score modes for no scores, complete scores and top scores.

Three enumerated cases only. Read without execution.

**Compared paths** · drill_sideways_query.rs:200–204 ↔ DrillSidewaysQuery.java:127–134

**Commits** · `df6ad5a8a`

- drill_sideways_query.rs L200 (`crates/lucene-search/src/drill_sideways_query.rs#L200`) · M74048

<a id="odrill-odrill_dim"></a>
## Odrill dim

Cache dimension approximation and confirmation costs, original collector index and two-phase status. Read current doc directly and only call matches for two-phase dimensions.

Construction and dispatch use constant extra space per dimension. Confirmation cost depends on child.

**Compared paths** · drill_sideways_scorer.rs:52–75 ↔ DrillSidewaysScorer.java:771–793

**Commits** · `5135a5f8d`

- drill_sideways_scorer.rs L52 (`crates/lucene-search/src/drill_sideways_scorer.rs#L52`) · M74080, M74081, M74082

<a id="odrill-odrill_empty"></a>
## Odrill empty

Missing dimension sentinel reports exhausted for position, next and seek, with zero cost, score and bound. Java wraps an empty iterator in a constant scorer.

A single missing dimension can still receive near misses. No work proportional to maxDoc in sentinel calls.

**Compared paths** · drill_sideways_scorer.rs:83–100 ↔ DrillSidewaysQuery.java:155–163

**Commits** · `5135a5f8d`

- drill_sideways_scorer.rs L83 (`crates/lucene-search/src/drill_sideways_scorer.rs#L83`) · M74083, M74084, M74085, M74086, M74087, M74088

<a id="odrill-odrill_strategy"></a>
## Odrill strategy

Sum dimension costs with saturation and advance each once. Force query-first for simultaneous scoring or base cost below a tenth of the sum. Otherwise select drill-down advance if second dimension cost is below a tenth of base, else union. Record strategy in thread-local test storage only.

Cost order and at least one dimension assumed. Window paths begin with an exact base hit.

**Compared paths** · drill_sideways_scorer.rs:121–127,213–244 ↔ DrillSidewaysScorer.java:100–152

**Commits** · `5135a5f8d`

- drill_sideways_scorer.rs L121 (`crates/lucene-search/src/drill_sideways_scorer.rs#L121`) · M74089, M74090, M74094

<a id="odrill-odrill_init"></a>
## Odrill init

Store maxDoc, base scorer and sorted dimensions, remember whether base requires confirmation and return zero when scores are disabled.

Constant setup beyond owned inputs. Score demand derives from the main collector.

**Compared paths** · drill_sideways_scorer.rs:144–168 ↔ DrillSidewaysScorer.java:66–82,462,595

**Commits** · `5135a5f8d`

- drill_sideways_scorer.rs L144 (`crates/lucene-search/src/drill_sideways_scorer.rs#L144`) · M74091, M74092

<a id="odrill-odrill_finish"></a>
## Odrill finish

Require a full range before dispatch. Rust attempts finish on each available side after scoring, returning scoring error first then first finish error, or exhaustion on success.

O(D) cleanup. Java places initial dimension advances before the try and uses finally for scoring cleanup.

**Compared paths** · drill_sideways_scorer.rs:177–211 ↔ DrillSidewaysScorer.java:90–96,129–155,742–749

**Commits** · `5135a5f8d`

- drill_sideways_scorer.rs L177 (`crates/lucene-search/src/drill_sideways_scorer.rs#L177`) · M74093

<a id="odrill-odrill_single"></a>
## Odrill single

Scan base approximations, reject masked and unconfirmed docs, advance the single dimension if behind and confirm ties. Send every live confirmed base to the side and full matches to main.

Bounded state plus one possible seek and dimension confirmation per confirmed base document.

**Compared paths** · drill_sideways_scorer.rs:247–280 ↔ DrillSidewaysScorer.java:162–192

**Commits** · `5135a5f8d`

- drill_sideways_scorer.rs L247 (`crates/lucene-search/src/drill_sideways_scorer.rs#L247`) · M74095

<a id="odrill-odrill_queryfirst"></a>
## Odrill queryfirst

Sort confirmation indices by match cost. Keep a runaway dimension ahead of the base and skip to the nearer future doc when two dimensions miss. Confirm base and remaining dimensions before dispatching hits or one near miss.

O(D) auxiliary state with up to D approximation checks plus confirmations per candidate.

**Compared paths** · drill_sideways_scorer.rs:283–387 ↔ DrillSidewaysScorer.java:197–327

**Commits** · `5135a5f8d`

- drill_sideways_scorer.rs L283 (`crates/lucene-search/src/drill_sideways_scorer.rs#L283`) · M74096

<a id="odrill-odrill_advance"></a>
## Odrill advance

Union first two approximations in a per-window seen bitmap, seek exact base to those slots and fold in remaining dimensions. Both sources test first-dimension confirmation and use a short circuit on absence of the live mask for the second.

Work follows first two streams, base seeks, other dimension visits and 2048-document windows. Rust saturates next boundary.

**Compared paths** · drill_sideways_scorer.rs:391–484 ↔ DrillSidewaysScorer.java:339–545

**Commits** · `5135a5f8d`

- drill_sideways_scorer.rs L391 (`crates/lucene-search/src/drill_sideways_scorer.rs#L391`) · M74097

<a id="odrill-odrill_union"></a>
## Odrill union

Fill window with live exact base hits and their scores, then confirm dimension zero on matching slot tags. Mark subsequent dimensions and collect only filled slots.

Skips dimension folding for empty base windows. Streams are advanced in document order.

**Compared paths** · drill_sideways_scorer.rs:487–538 ↔ DrillSidewaysScorer.java:548–700

**Commits** · `5135a5f8d`

- drill_sideways_scorer.rs L487 (`crates/lucene-search/src/drill_sideways_scorer.rs#L487`) · M74098

<a id="odrill-odrill_mark"></a>
## Odrill mark

Only test confirmations for exact slot tags still eligible for at most one miss. Encode progress with count and missing dimension index. D+1 dispatches to main and all sides, D to one side.

O(D) fanout per full match and constant fanout per near miss.

**Compared paths** · drill_sideways_scorer.rs:544–593 ↔ DrillSidewaysScorer.java:490–538,636–691

**Commits** · `5135a5f8d`

- drill_sideways_scorer.rs L544 (`crates/lucene-search/src/drill_sideways_scorer.rs#L544`) · M74099, M74100

<a id="odrill-odrill_slots"></a>
## Odrill slots

Allocate five parallel arrays at 2048 slots and mask document IDs to slot indices. Set slot zero document tag to minus one to distinguish document zero from unfilled entries.

Fixed per active window. Rust uses usize indices and counts, Java int.

**Compared paths** · drill_sideways_scorer.rs:607–625 ↔ DrillSidewaysScorer.java:60–61,351–360,559–565

**Commits** · `5135a5f8d`

- drill_sideways_scorer.rs L607 (`crates/lucene-search/src/drill_sideways_scorer.rs#L607`) · M74101, M74102

<a id="odrill-odrill_dispatch"></a>
## Odrill dispatch

Reuse current approximation when already at or past target and otherwise seek. Route a document and score by collector index if present.

Constant overhead around child seek or collection. Absent collector handling is defensive.

**Compared paths** · drill_sideways_scorer.rs:628–648 ↔ DrillSidewaysScorer.java:330–336,702–740

**Commits** · `5135a5f8d`

- drill_sideways_scorer.rs L628 (`crates/lucene-search/src/drill_sideways_scorer.rs#L628`) · M74103, M74104

<a id="odrill-odrill_test_scorers"></a>
## Odrill test scorers

Test doubles construct ordered hit and rejected approximation pairs. Simulate before-first and exhausted states, linear seek, configurable costs and movement failures, flag-based confirmation and doc/10 scoring with a loose bound.

Fixture traversal only. No real posting cost or test execution implied.

**Compared paths** · drill_sideways_scorer/tests.rs:22–94 ↔ DrillSidewaysScorer.java:66–82,771–793

**Commits** · `5135a5f8d`

- tests.rs L22 (`crates/lucene-search/src/drill_sideways_scorer/tests.rs#L22`) · M74049, M74050, M74051, M74052, M74053, M74054, M74055, M74056, M74057, M74058, M74059

<a id="odrill-odrill_test_recorder"></a>
## Odrill test recorder

Recorder requests complete scoring, accepts reader setup, stores doc and score and counts finish attempts. Independent switches inject collection or finish errors.

Single segment test double, storage linear in collected results.

**Compared paths** · drill_sideways_scorer/tests.rs:107–126 ↔ DrillSidewaysScorer.java:702–749

**Commits** · `5135a5f8d`

- tests.rs L107 (`crates/lucene-search/src/drill_sideways_scorer/tests.rs#L107`) · M74060, M74061, M74062, M74063

<a id="odrill-odrill_test_oracle"></a>
## Odrill test oracle

Test oracle enumerates missed dimensions by membership for live base hits. Harness translates live flags to a bitmap, builds optional two-phase scorers, captures strategy and checks exhaustion and each finish count.

Linear list membership in the oracle is test-only. Expectations read without execution.

**Compared paths** · drill_sideways_scorer/tests.rs:146–234 ↔ DrillSidewaysScorer.java:90–155,702–749

**Commits** · `5135a5f8d`

- tests.rs L146 (`crates/lucene-search/src/drill_sideways_scorer/tests.rs#L146`) · M74064, M74065, M74066

<a id="odrill-odrill_test_matrix"></a>
## Odrill test matrix

Deterministic bit shifts generate subsets with optional periodic deletions. Cases vary one or three dimensions, forced scoring, sparse dimensions and costs to compare chosen path, scores, main hits and sorted sides to the oracle.

Finite seeded cases spanning several windows. Synthetic costs select paths independently of actual frequencies.

**Compared paths** · drill_sideways_scorer/tests.rs:238–314 ↔ DrillSidewaysScorer.java:130–146,233–277

**Commits** · `5135a5f8d`

- tests.rs L238 (`crates/lucene-search/src/drill_sideways_scorer/tests.rs#L238`) · M74067, M74068, M74069, M74070, M74071

<a id="odrill-odrill_test_confirm"></a>
## Odrill test confirm

Add rejected approximations to base and dimensions under a live mask across strategies. A separate case expects document 2 in main without a mask and excludes it with an all-true mask when the second dimension rejects it.

Captures Java conditional precedence explicitly. These assertions express intended parity.

**Compared paths** · drill_sideways_scorer/tests.rs:317–370 ↔ DrillSidewaysScorer.java:173–181,277–316,375–402

**Commits** · `5135a5f8d`

- tests.rs L317 (`crates/lucene-search/src/drill_sideways_scorer/tests.rs#L317`) · M74072, M74073

<a id="odrill-odrill_test_scores"></a>
## Odrill test scores

Expect zero scores in three no-score strategy cases. A sentinel dimension should leave only its own near misses, return exhaustion on seek and report zero score and bound.

Synthetic two-dimension cases, read without execution.

**Compared paths** · drill_sideways_scorer/tests.rs:373–414 ↔ DrillSidewaysQuery.java:155–163, DrillSidewaysScorer.java:533–537,685–690

**Commits** · `5135a5f8d`

- tests.rs L373 (`crates/lucene-search/src/drill_sideways_scorer/tests.rs#L373`) · M74074, M74075

<a id="odrill-odrill_test_errors"></a>
## Odrill test errors

Verify intended full-range errors before cleanup, finish attempts on both sides when collection or finish fails, and error propagation from base and dimension movement after three calls.

Does not assert ordering when scoring and finishing fail together. Test intent only.

**Compared paths** · drill_sideways_scorer/tests.rs:417–511 ↔ DrillSidewaysScorer.java:90–96,129–155,742–749

**Commits** · `5135a5f8d`

- tests.rs L417 (`crates/lucene-search/src/drill_sideways_scorer/tests.rs#L417`) · M74076, M74077, M74078

<a id="odrill-odrill_test_bounds"></a>
## Odrill test bounds

Expect a missing collector index to be ignored and slot masking to yield 1 for 2049 and 2047 for the exhaustion sentinel.

Defensive standalone helper test, outside normal collector arity checks.

**Compared paths** · drill_sideways_scorer/tests.rs:514–520 ↔ DrillSidewaysScorer.java:60–61,735–740

**Commits** · `5135a5f8d`

- tests.rs L514 (`crates/lucene-search/src/drill_sideways_scorer/tests.rs#L514`) · M74079

<a id="odrill-odrill_test_text"></a>
## Odrill test text

Fixtures exercise missing numeric norms, signed full-width values, independent cursors, invalid IDs, scalar and batch low-byte decoding, and a malformed digit introduced after metadata open.

Rust tests intend lazy error reporting for damaged values. The Java reader also separates numeric decoding from presence.

**Compared paths** · field_norms/tests.rs:4–84 ↔ SimpleTextNormsFormat.java:56–69, SimpleTextDocValuesReader.java:239–320

**Commits** · `ac04e49f8`, `cf85e49ba`

- tests.rs L4 (`crates/lucene-search/src/field_norms/tests.rs#L4`) · M75991, M75992

<a id="odrill-odrill_test_stats"></a>
## Odrill test stats

Expect sumTotalTermFreq divided by docCount, including 1000/40 carried through the cursor, and unit length fallback for nonpositive counts.

Nonpositive field counts are Rust fallback inputs outside normal Java collection statistics.

**Compared paths** · field_norms/tests.rs:88–101,463–466 ↔ BM25Similarity.java:107–108

**Commits** · `3953edfd8`, `cf85e49ba`

- tests.rs L88 (`crates/lucene-search/src/field_norms/tests.rs#L88`) · M75993, M75994, M76003

<a id="odrill-odrill_test_decode"></a>
## Odrill test decode

Assert exact integer round trips for 1 through 24 and some loss in 100 through 160. For absent norms use unit length with the supplied field average in the BM25 reciprocal and reject maxDoc as an ID.

Selected examples only. No universal loss threshold or search-level score assertion.

**Compared paths** · field_norms/tests.rs:113–164 ↔ SmallFloat.java:103–167, BM25Similarity.java:112–117,173–185

**Commits** · `78b90f7d0`, `39b53be1a`, `cf85e49ba`, `55b40a8f1`

- tests.rs L113 (`crates/lucene-search/src/field_norms/tests.rs#L113`) · M75995, M75996

<a id="odrill-odrill_test_dense"></a>
## Odrill test dense

Construct dense metadata with offset minus one. Compare the byte fast path to general lookup for all 256 bytes, expect out-of-bounds errors, decline two-byte and constant shapes, and verify constant offset lookup.

Tests exercise dense dispatch and table indexing, with a shared inverse table in the comparison.

**Compared paths** · field_norms/tests.rs:180–220,583–606 ↔ Lucene90NormsProducer.java:132–142,377–432

**Commits** · `39b53be1a`, `cf85e49ba`

- tests.rs L180 (`crates/lucene-search/src/field_norms/tests.rs#L180`) · M75997, M75998, M76008, M76009

<a id="odrill-odrill_test_sparse"></a>
## Odrill test sparse

Check ordinal byte selection for four sparse IDs and 5000 even IDs occupying a dense IndexedDISI block. Compare constant and byte batches with point lookups including repeats, missing and negative IDs.

The small sparse fixture uses the same inverse call as its expected value for missing IDs. The larger case asserts missing field length independently.

**Compared paths** · field_norms/tests.rs:227–362 ↔ Lucene90NormsProducer.java:181–212,436–469, IndexedDISI.java:114–138

**Commits** · `eb76a889c`, `cf85e49ba`, `fe1398d96`

- tests.rs L227 (`crates/lucene-search/src/field_norms/tests.rs#L227`) · M75999, M76000

<a id="odrill-odrill_test_cursor"></a>
## Odrill test cursor

Compare cursors with one-shot lookups over ascending, descending and repeated jumping IDs. Expect errors for negative IDs on dense and sparse shapes and for illegal rank power zero despite valid region boundaries.

Rewinding is a Rust cursor capability. Java validates rank configuration on iterator construction.

**Compared paths** · field_norms/tests.rs:374–458,548–578 ↔ Lucene90NormsProducer.java:181–212,436–469, IndexedDISI.java:325–340

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L374 (`crates/lucene-search/src/field_norms/tests.rs#L374`) · M76001, M76002, M76007

<a id="odrill-odrill_test_share"></a>
## Odrill test share

Static bounds require a shared field to be Sync and a cursor Send. Two Rayon tasks each read 5000 present values from an independent cursor and wait for a shared arrival counter.

Five-second deadline and at least two workers. Test intent concerns overlap at the barrier, not measured throughput or simultaneous reads.

**Compared paths** · field_norms/tests.rs:480–540 ↔ Lucene90NormsProducer.java:267–286,377–394,436–446

**Commits** · `eb76a889c`, `cf85e49ba`

- tests.rs L480 (`crates/lucene-search/src/field_norms/tests.rs#L480`) · M76004, M76005, M76006

<a id="odrill-odrill_test_avg"></a>
## Odrill test avg

Expect the decoded mean of three norm bytes from FieldNorms::open and a two-value mean when the middle document is masked.

This Rust helper computes an empirical mean. Java BM25 derives its average from collection statistics.

**Compared paths** · field_norms/tests.rs:609–631 ↔ SmallFloat.java:159–167, BM25Similarity.java:107–108

**Commits** · `78b90f7d0`, `3953edfd8`, `cf85e49ba`

- tests.rs L609 (`crates/lucene-search/src/field_norms/tests.rs#L609`) · M76010, M76011

