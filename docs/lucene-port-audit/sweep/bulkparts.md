# Bulk postings, windows and optional terms

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="bulkparts-bulkpart-conjunction-setup"></a>
## Bulkpart conjunction setup

The Rust dispatcher orders conjunction legs by cost. Construction retains the document ceiling, one positive infinity suffix bound per leg and reusable single and accumulated score buffers.

Linear bound storage. Ordering and at least two legs are caller preconditions.

**Compared paths** · BlockMaxConjunctionBulkScorer.java:50–66 and bulk_scorer/conjunction.rs:24–31, exec/bulk.rs:1991–2015

**Commits** · `9f5c469df`

- conjunction.rs L24 (`crates/lucene-search/src/bulk_scorer/conjunction.rs#L24`) · M72327

<a id="bulkparts-bulkpart-conjunction-dispatch"></a>
## Bulkpart conjunction dispatch

At zero threshold the lead advances to min only if behind. One pass over legs checks shared norms and gathers optional cached sets before selecting the specialized loop for bitset use. Java aligns scorers on candidate documents.

Linear setup in leg count. Actual loop and threshold pruning are separate declarations.

**Compared paths** · BlockMaxConjunctionBulkScorer.java:116–151 and bulk_scorer/conjunction.rs:134–165

**Commits** · `9f5c469df`, `e33fb6064`

- conjunction.rs L134 (`crates/lucene-search/src/bulk_scorer/conjunction.rs#L134`) · M72329

<a id="bulkparts-bulkpart-shared-norm-counter"></a>
## Bulkpart shared norm counter

Test-only counter records shared norm reads and returns the count while resetting the thread-local cell, tracking the Rust alternative to independent term scores.

Constant work per event, limited to one thread and the instrumented branch.

**Compared paths** · BlockMaxConjunctionBulkScorer.java:138–145, TermScorer.java:96–104 and bulk_scorer/conjunction.rs:255–260

**Commits** · `9f5c469df`

- conjunction.rs L255 (`crates/lucene-search/src/bulk_scorer/conjunction.rs#L255`) · M72331, M72332

<a id="bulkparts-bulkpart-term-postings-adapter"></a>
## Bulkpart term postings adapter

A lazy binary docs cursor stays inline. The boxed SimpleText adapter maps reader errors and accesses either slow or skip postings. A fallible refresh copies each level end and its impact pairs into owned vectors before exposing infallible getters.

Copy work scales with the sum of active pairs. Vector capacity can be reused on later refreshes.

**Compared paths** · SimpleTextFieldsReader.java:260–267,418–432, SimpleTextSkipReader.java:72–83,188 and bulk_scorer/postings.rs:22–66

**Commits** · `ac04e49f8`

- postings.rs L22 (`crates/lucene-search/src/bulk_scorer/postings.rs#L22`) · M72353, M72354, M72355, M72356, M72357

<a id="bulkparts-bulkpart-term-postings-state"></a>
## Bulkpart term postings state

Constant-time access to doc ID and frequency support delegates to binary or the configured text cursor. Text frequency is optional outside valid documents. The docs-only impacts shortcut is specific to binary cursors.

Frequency support metadata and a currently readable frequency have distinct roles.

**Compared paths** · SimpleTextFieldsReader.java:260–267,418–432, PostingsEnum.java:74–82 and bulk_scorer/postings.rs:68–92

**Commits** · `ac04e49f8`

- postings.rs L68 (`crates/lucene-search/src/bulk_scorer/postings.rs#L68`) · M72358, M72359, M72360, M72361

<a id="bulkparts-bulkpart-term-postings-advance"></a>
## Bulkpart term postings advance

Binary movement delegates to the codec. Text next stops at exhaustion and advance keeps an already adequate head. Other successful text moves refresh cached impacts before returning the new head.

Text refresh cost applies to moves, including a move reaching exhaustion. Codec seek costs depend on the skip structure.

**Compared paths** · SimpleTextFieldsReader.java:407–433, DocIdSetIterator.java:134–163 and bulk_scorer/postings.rs:94–122

**Commits** · `ac04e49f8`

- postings.rs L94 (`crates/lucene-search/src/bulk_scorer/postings.rs#L94`) · M72362, M72363

<a id="bulkparts-bulkpart-term-postings-impacts"></a>
## Bulkpart term postings impacts

Shallow movement supplies the first block ceiling while retaining document position. Binary advertises the second level only with finite end and nonempty impacts. Text advertises copied levels. Accessors expose borrowed impact slices or the level-zero view.

Out-of-range levels have sentinel ends and empty slices. Decoding cost depends on the codec and view.

**Compared paths** · ImpactsSource.java:31–49, Lucene104PostingsReader.java:1353–1408, SimpleTextFieldsReader.java:407–433 and bulk_scorer/postings.rs:124–185

**Commits** · `ac04e49f8`

- postings.rs L124 (`crates/lucene-search/src/bulk_scorer/postings.rs#L124`) · M72364, M72365, M72366, M72367, M72368, M72369, M72370

<a id="bulkparts-bulkpart-term-postings-batch"></a>
## Bulkpart term postings batch

Binary delegates exact bit probing, run length and batches. Text offers no exact probe, bounds the current run by doc plus one and gathers parallel docs and frequencies below the exclusive end. Its batch limit is clamped to 1 through 16 and impacts are refreshed once after the loop.

The first unconsumed text document remains positioned. The caller must position the initial head.

**Compared paths** · PostingsEnum.java:134–144, DocIdSetIterator.java:251–264 and bulk_scorer/postings.rs:187–227

**Commits** · `ac04e49f8`

- postings.rs L187 (`crates/lucene-search/src/bulk_scorer/postings.rs#L187`) · M72371, M72372, M72373

<a id="bulkparts-bulkpart-phrase-postings-state"></a>
## Bulkpart phrase postings state

Positional cursors stay inline for binary and boxed with an initial impacts refresh for text. Positional text always carries frequencies. Current document and frequency forward directly to the corresponding cursor.

Frequency reads rely on a valid position in the document stream.

**Compared paths** · SimpleTextFieldsReader.java:436–498 and bulk_scorer/postings.rs:239–267

**Commits** · `ac04e49f8`

- postings.rs L239 (`crates/lucene-search/src/bulk_scorer/postings.rs#L239`) · M72374, M72375, M72376, M72377

<a id="bulkparts-bulkpart-phrase-postings-positions"></a>
## Bulkpart phrase postings positions

Text next and advance preserve terminal or sufficient heads and refresh on movement. The position methods read one occurrence or append frequency occurrences to the supplied vector. Binary methods delegate to PositionsCursor.

Appending all occurrences assumes the positions of that document have yet to be consumed. Text work is linear in frequency.

**Compared paths** · SimpleTextFieldsReader.java:497–498,560–605, PostingsEnum.java:82–91 and bulk_scorer/postings.rs:269–314

**Commits** · `ac04e49f8`

- postings.rs L269 (`crates/lucene-search/src/bulk_scorer/postings.rs#L269`) · M72378, M72379, M72380, M72381

<a id="bulkparts-bulkpart-phrase-postings-impacts"></a>
## Bulkpart phrase postings impacts

Shallow advances operate on document skips. Binary frequency support and the second ceiling determine the level count. Each requested level replaces the output vector with impact pairs. Text copies the stored level, when present.

Binary docs-only uses unbounded end and (1,1). A missing finite level-zero bound with frequencies uses maximum integer frequency and norm one.

**Compared paths** · Lucene104PostingsReader.java:1353–1408, SimpleTextFieldsReader.java:629–643 and bulk_scorer/postings.rs:316–384

**Commits** · `ac04e49f8`

- postings.rs L316 (`crates/lucene-search/src/bulk_scorer/postings.rs#L316`) · M72382, M72383, M72384, M72385

<a id="bulkparts-bulkpart-text-fixtures"></a>
## Bulkpart text fixtures

The helpers locate Java segment fixtures, decode hex, assemble segment and field metadata and read native postings. The damage option replaces a skip byte and updates the checksum in memory so parsing reaches the altered skip.

Fixture construction and fault injection reviewed statically.

**Compared paths** · SimpleTextFieldsReader.java:260–267, SimpleTextSkipReader.java:72–83 and bulk_scorer/postings/tests.rs:6–78

**Commits** · `cf85e49ba`, `ac04e49f8`

- tests.rs L6 (`crates/lucene-search/src/bulk_scorer/postings/tests.rs#L6`) · M72333, M72334, M72335, M72336

<a id="bulkparts-bulkpart-text-seek-fixture"></a>
## Bulkpart text seek fixture

Serializes every level end and impact pair and compares seek sequences for flushed and merged postings with Java traces. Assertions cover four levels, shallow document stability, nonrewinding advance, unavailable exact probes and missing levels.

Bounded by the fixture trace and its target order.

**Compared paths** · ImpactsSource.java:31–49, SimpleTextFieldsReader.java:407–433 and bulk_scorer/postings/tests.rs:80–149

**Commits** · `cf85e49ba`, `ac04e49f8`

- tests.rs L80 (`crates/lucene-search/src/bulk_scorer/postings/tests.rs#L80`) · M72337, M72338

<a id="bulkparts-bulkpart-text-batch-fixture"></a>
## Bulkpart text batch fixture

Compares batches against Java document and frequency rows, including an exclusive zero ceiling, limits 1, 3, 16 and usize maximum, full pair sequences and exhaustion.

Samples the first 25 rows per field in the manifest.

**Compared paths** · PostingsEnum.java:134–144 and bulk_scorer/postings/tests.rs:152–200

**Commits** · `cf85e49ba`, `ac04e49f8`

- tests.rs L152 (`crates/lucene-search/src/bulk_scorer/postings/tests.rs#L152`) · M72339

<a id="bulkparts-bulkpart-text-error-fixture"></a>
## Bulkpart text error fixture

The malformed skip fixture expects errors at shallow positioning, advance and next, checking propagation through the cached text adapter.

Single corruption pattern, no broader codec error coverage inferred.

**Compared paths** · SimpleTextSkipReader.java:72–83,188 and bulk_scorer/postings/tests.rs:203–217

**Commits** · `cf85e49ba`, `ac04e49f8`

- tests.rs L203 (`crates/lucene-search/src/bulk_scorer/postings/tests.rs#L203`) · M72340

<a id="bulkparts-bulkpart-text-bounds-fixture"></a>
## Bulkpart text bounds fixture

The cat c0 fixture checks four level ceilings of 57, 57, 153 and 500 and cached BM25 and Classic bounds. The next representable threshold distinguishes equality from a skippable bound through 500.

One posting distribution with coincident lower level ends.

**Compared paths** · MaxScoreCache.java:59–66,96–146 and bulk_scorer/postings/tests.rs:220–270

**Commits** · `cf85e49ba`, `ac04e49f8`

- tests.rs L220 (`crates/lucene-search/src/bulk_scorer/postings/tests.rs#L220`) · M72341

<a id="bulkparts-bulkpart-text-predicate"></a>
## Bulkpart text predicate

The synthetic scorer approximates every document up to maxDoc with cost maxDoc. Confirmation rejects residue one modulo three or rejects all. The batch method reports calls and performs the same positioned checks. The scorer advertises a zero bound and panics if scored.

Fixture models a non-scoring predicate, with linear confirmation per input batch.

**Compared paths** · TwoPhaseIterator.java:66–106 and bulk_scorer/postings/tests.rs:291–330

**Commits** · `cf85e49ba`, `8d85cb797`

- tests.rs L291 (`crates/lucene-search/src/bulk_scorer/postings/tests.rs#L291`) · M72343, M72344, M72345, M72346, M72347, M72348, M72349, M72350, M72351, M72352

<a id="bulkparts-bulkpart-text-two-phase-fixture"></a>
## Bulkpart text two phase fixture

For 1461 documents the fixture combines cat, tag and body manifests with live masks, predicate outcomes, thresholds zero or maximum, and partial and complete windows. It compares top three IDs and score bits and checks exact totals in exhaustive mode.

The input postings come from Java. Expected scores and collection use Rust components, limiting independent score validation.

**Compared paths** · TermScorer.java:134–166, TopScoreDocCollector.java:94–128 and bulk_scorer/postings/tests.rs:278–456

**Commits** · `cf85e49ba`, `8d85cb797`

- tests.rs L278 (`crates/lucene-search/src/bulk_scorer/postings/tests.rs#L278`) · M72342

<a id="bulkparts-bulkpart-required-optional-state"></a>
## Bulkpart required optional state

A reusable single batch, required accumulator, optional double sums and optional hit flags support a specialized exhaustive required-plus-optional term path. Java uses a scorer tree for this shape.

Rust dispatch requires nonempty required legs, no minimum optional count and Complete mode. TopScores stays on the scorer tree.

**Compared paths** · BooleanScorerSupplier.java:151–184,222–230,553–579 and bulk_scorer/req_opt.rs:31–38, exec/bulk.rs:2343–2365

**Commits** · `a3e670e82`, `bb0f71747`, `3e0114963`

- req_opt.rs L31 (`crates/lucene-search/src/bulk_scorer/req_opt.rs#L31`) · M72386

<a id="bulkparts-bulkpart-required-optional-batch"></a>
## Bulkpart required optional batch

A cost-ordered live lead batch is intersected with required legs. Each optional cursor advances on demand across those survivors. Both group sums are separately narrowed to float before the final optional addition. The lead supplies the resume document.

For R survivors and K optional legs there are R times K optional head comparisons plus cursor work. Scratch grows with batch size. Java drives a required scorer and optional disjunction.

**Compared paths** · ReqOptSumScorer.java:242–258, BooleanScorerSupplier.java:553–579 and bulk_scorer/req_opt.rs:43–93

**Commits** · `a3e670e82`, `bb0f71747`, `3e0114963`

- req_opt.rs L43 (`crates/lucene-search/src/bulk_scorer/req_opt.rs#L43`) · M72387

<a id="bulkparts-bulkpart-unit-norm-table"></a>
## Bulkpart unit norm table

With unit frequency, cost at least 4096 and dense norm bytes, preparation computes 256 BM25 scores at frequency one using the inverse table. Gather bounds-checks sorted endpoints before appending the score indexed by each document's norm byte.

One boxed 256-float table and borrowed bytes per prepared leg. Sparse norms and shorter postings bypass the table.

**Compared paths** · TermScorer.java:134–166, BM25Similarity.java:179–185,221–257 and bulk_scorer/unit_scores.rs:13–44, exec/build.rs:887–893, exec/bulk.rs:1763–1768

**Commits** · `875e0df3f`

- unit_scores.rs L13 (`crates/lucene-search/src/bulk_scorer/unit_scores.rs#L13`) · M72388, M72389

<a id="bulkparts-bulkpart-unit-mask"></a>
## Bulkpart unit mask

After a competitive check, read bounded postings and compact document IDs in place under the mask. Truncating unit frequencies to survivor count preserves alignment. Retry a fully rejected batch and score only survivors.

Linear in postings examined between seeks. Applies when the binary specialized mask path declines.

**Compared paths** · TermScorer.java:134–166 and bulk_scorer/unit_scores.rs:46–80, bulk_scorer.rs:368–387,1202–1239

**Commits** · `875e0df3f`

- unit_scores.rs L46 (`crates/lucene-search/src/bulk_scorer/unit_scores.rs#L46`) · M72390

<a id="bulkparts-bulkpart-window-bits"></a>
## Bulkpart window bits

A heap array of 64 words represents 4096 relative document IDs. Masked set and rounded, capped word slices support ascending drain by taking each word and repeatedly removing its lowest set bit.

Work is proportional to covered words plus hits. Offsets must be window-relative and the final word must have no high stray bits.

**Compared paths** · MaxScoreBulkScorer.java:28,50–51,294–334 and bulk_scorer/window.rs:14–46

**Commits** · `1fe7f5923`

- window.rs L14 (`crates/lucene-search/src/bulk_scorer/window.rs#L14`) · M72391, M72392, M72393, M72394, M72395

<a id="bulkparts-bulkpart-window-pool"></a>
## Bulkpart window pool

A score window borrows a clean array from a thread-local pool or allocates 4096 zero doubles. Beginning a previously interrupted window clears both bits and scores. Drop discards dirty buffers and keeps at most four clean buffers per thread.

32 KiB per active score array plus up to 128 KiB retained per participating thread, excluding container overhead.

**Compared paths** · MaxScoreBulkScorer.java:50–51,294–334 and bulk_scorer/window.rs:68–92,176–188

**Commits** · `1fe7f5923`, `6c63b4782`

- window.rs L68 (`crates/lucene-search/src/bulk_scorer/window.rs#L68`) · M72396, M72397, M72398, M72402

<a id="bulkparts-bulkpart-window-replay"></a>
## Bulkpart window replay

Popcount below 1024 drains into existing scratch. Denser windows expand four words at a time to at most 256 documents. Both take matched slots, narrow accumulated doubles to floats and send a batch followed by any unconsumed scalar suffix.

Bits determine membership even for zero scores. The cutover counts hits relative to a full 4096-slot window.

**Compared paths** · MaxScoreBulkScorer.java:319–334,468–471 and bulk_scorer/window.rs:97–172,192–201

**Commits** · `6c63b4782`

- window.rs L97 (`crates/lucene-search/src/bulk_scorer/window.rs#L97`) · M72399, M72400, M72401, M72403

<a id="bulkparts-bulkpart-window-replay-fixture"></a>
## Bulkpart window replay fixture

The fixture collector takes half of each batch and records scalar and batch score bits in order. Cases around 1024 hits, near the document sentinel, and with an empty 256-document block check replay and clearing. Opposing contributions of magnitude 2^24 expose early narrowing.

Synthetic arithmetic checks accumulation and replay independently of the actual term scorers.

**Compared paths** · MaxScoreBulkScorer.java:319–334 and bulk_scorer/window.rs:213–258

**Commits** · `6c63b4782`

- window.rs L213 (`crates/lucene-search/src/bulk_scorer/window.rs#L213`) · M72404, M72405, M72406

<a id="bulkparts-bulkpart-window-interruption-fixture"></a>
## Bulkpart window interruption fixture

One interruption leaves a high slot dirty before restarting on the same scorer. The next drops an undrained scorer and requests another array, checking that prior scores are absent.

Exercises Rust-specific recovery and pooling, with interruption simulated by skipped replay.

**Compared paths** · MaxScoreBulkScorer.java:319–334 and bulk_scorer/window.rs:261–276

**Commits** · `6c63b4782`

- window.rs L261 (`crates/lucene-search/src/bulk_scorer/window.rs#L261`) · M72407

