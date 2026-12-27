# Soft deletes and sort support

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="osoft-osoft_overlay"></a>
## Osoft overlay

Encode one generation of zero-valued numeric marks using a temporary pair per input. A lookup checks the overlay first, including an explicit reset that shadows base presence. Only an absent key probes the base.

Rust overlay serialization is separate from Java update files. The caller combines pending updates.

**Compared paths** · soft_deletes.rs:301–332 ↔ PendingSoftDeletes.java:126–148, DocValuesFieldUpdates.java:50–139

**Commits** · `141c4e073`, `eb76a889c`

- soft_deletes.rs L301 (`crates/lucene-search/src/soft_deletes.rs#L301`) · M81349, M81350

<a id="osoft-osoft_mask"></a>
## Osoft mask

Start from hard visibility, skip base marks shadowed by any update and clear in-range marked IDs. Empty overlay without a base returns the cloned mask. Work includes constructing the mask and reading base presence and updates.

A reset does not restore a hard deletion. The sparse base decode is shared with effective_live_docs and may retain one ID per present document.

**Compared paths** · soft_deletes.rs:341–373 ↔ PendingSoftDeletes.java:126–148, SoftDeletesDirectoryReaderWrapper.java:130–149

**Commits** · `141c4e073`, `88d992b2c`, `b6f54d6a1`, `eb76a889c`

- soft_deletes.rs L341 (`crates/lucene-search/src/soft_deletes.rs#L341`) · M81351

<a id="osoft-osoft_wrap"></a>
## Osoft wrap

Visit each reader, reuse a clone if unchanged, keep only nonempty leaves and bind the resulting view with the field name. The outer vector grows with segment count.

Committed reader views recompute bases after dropping fully deleted leaves. Reopening relies on the directory reader's rewrap logic.

**Compared paths** · soft_deletes.rs:386–397 ↔ SoftDeletesDirectoryReaderWrapper.java:53–83,101–127

**Commits** · `464cd2fb9`

- soft_deletes.rs L386 (`crates/lucene-search/src/soft_deletes.rs#L386`) · M81352

<a id="osoft-osoft_leaf"></a>
## Osoft leaf

Fetch presence, initialize live bits by clone or full range, and count only cleared live bits while traversing all or selected IDs. Reuse the existing reader if no live document changed.

Per-leaf work depends on the presence representation and segment size. Java receives a presence iterator. This path is separate from numeric overlay helpers.

**Compared paths** · soft_deletes.rs:403–443 ↔ SoftDeletesDirectoryReaderWrapper.java:130–152, PendingSoftDeletes.java:126–148

**Commits** · `464cd2fb9`

- soft_deletes.rs L403 (`crates/lucene-search/src/soft_deletes.rs#L403`) · M81353

<a id="osoft-osoft_span_match"></a>
## Osoft span match

Map each term occurrence to a unit range. For OR, concatenate, sort and deduplicate all child extents in the document. Near matching uses a separate walk.

Direct in-memory API. Extent multiplicity can matter to consumers even when document membership is unchanged.

**Compared paths** · span_search.rs:41–68 ↔ SpanOrQuery.java:303–357, TermSpans.java:60–110

**Commits** · `be5b0f16a`, `3d1a25bae`

- span_search.rs L41 (`crates/lucene-search/src/span_search.rs#L41`) · M81354

<a id="osoft-osoft_span_near"></a>
## Osoft span near

Compute each child's extents recursively and reject empty inputs. Delegate ordered stretching or unordered window advancement to near_spans and sort and deduplicate recorded ranges.

Allocations include child lists and all emitted ranges before deduplication. The iterator ordering and width arithmetic are delegated.

**Compared paths** · span_search.rs:125–156 ↔ NearSpansOrdered.java:63–131, NearSpansUnordered.java:48–142

**Commits** · `3d1a25bae`, `c9a7ce4ed`

- span_search.rs L125 (`crates/lucene-search/src/span_search.rs#L125`) · M81355

<a id="osoft-osoft_span_validation"></a>
## Osoft span validation

Scan field metadata for missing position capability. Only if needed, seek individual terms, checking presence before capability, stopping near on first unavailable child and visiting every OR child.

The root boolean result is discarded. The subsequent positions input requirement is a separate gate.

**Compared paths** · span_search.rs:180–230 ↔ SpanTermQuery.java:132–163, SpanNearQuery.java:210–227, SpanOrQuery.java:167–178

**Commits** · `d7b8ec5d0`, `3d1a25bae`

- span_search.rs L180 (`crates/lucene-search/src/span_search.rs#L180`) · M81357, M81358, M81359

<a id="osoft-osoft_span_positions"></a>
## Osoft span positions

Collect owned field and term pairs recursively, sort and deduplicate leaves, then build live per-leaf position maps and the sorted unique union of their document IDs. Return no input for absent fields.

Direct helper uses union candidates for both OR and near. Storage includes one vector per present document and term pair.

**Compared paths** · span_search.rs:162–171,339–387 ↔ SpanTermQuery.java:132–163, SpanNearQuery.java:210–232, SpanOrQuery.java:167–190

**Commits** · `944f6c2e6`, `3d1a25bae`

- span_search.rs L162 (`crates/lucene-search/src/span_search.rs#L162`) · M81356, M81362

<a id="osoft-osoft_span_results"></a>
## Osoft span results

For each candidate, probe every available term map and copy present positions, evaluate extents and keep nonempty results. Project to IDs before passing them to a collector in order.

Whole-segment result storage in this convenience path. It does not characterize the streaming searcher's scored execution.

**Compared paths** · span_search.rs:266–330,397–410 ↔ SpanWeight.java:100–155, Spans.java:36–102

**Commits** · `3d1a25bae`, `c9a7ce4ed`

- span_search.rs L266 (`crates/lucene-search/src/span_search.rs#L266`) · M81360, M81361, M81363

<a id="osoft-osoft_pool_access"></a>
## Osoft pool access

Initialize the shared state on the first locked operation, recovering poisoned guards. On a cache hit replace the old time key in a B-tree and clone the shared rank index. Tree work grows logarithmically in resident sets.

Rust-specific cross-iterator optimization. Java uses iterator-local sparse block state. Lock contention is workload dependent.

**Compared paths** · sparse_docs_cache.rs:66–87 ↔ IndexedDISI.java:518–656

**Commits** · `dab4e065c`

- sparse_docs_cache.rs L66 (`crates/lucene-search/src/sparse_docs_cache.rs#L66`) · M81652, M81653, M81654

<a id="osoft-osoft_pool_admission"></a>
## Osoft pool admission

Reject entries above one quarter of the budget and ignore duplicate insertions. Evict oldest records, updating per-core sets and charged bytes, then add the new entry and age record.

Budget covers charged rank-index data. Map bookkeeping, concurrent decodes, and handles held by active iterators are separate.

**Compared paths** · sparse_docs_cache.rs:91–130 ↔ IndexedDISI.java:518–656

**Commits** · `dab4e065c`, `be1ceba52`

- sparse_docs_cache.rs L91 (`crates/lucene-search/src/sparse_docs_cache.rs#L91`) · M81655, M81656

<a id="osoft-osoft_pool_retirement"></a>
## Osoft pool retirement

Remove one core's entry table under the shared lock, erasing each age record and subtracting each size. The test probe reports per-core count alongside process-pool charges.

Work depends on the core's resident entries and global tree size. The Java iterator has no corresponding global purge.

**Compared paths** · sparse_docs_cache.rs:132–147 ↔ IndexedDISI.java:518–656

**Commits** · `dab4e065c`

- sparse_docs_cache.rs L132 (`crates/lucene-search/src/sparse_docs_cache.rs#L132`) · M81657, M81658

<a id="osoft-osoft_pool_handles"></a>
## Osoft pool handles

Allocate a relaxed atomic core ID and bind a static process pool or isolated leaked test pool. The debug output names the ID, and final handle destruction purges this core.

Same-core readers can share the handle. Lifetimes and retention differ from Java's cursor-local model.

**Compared paths** · sparse_docs_cache.rs:159–171,196–213 ↔ IndexedDISI.java:518–656, SegmentReader.java:151–161

**Commits** · `dab4e065c`, `be1ceba52`

- sparse_docs_cache.rs L159 (`crates/lucene-search/src/sparse_docs_cache.rs#L159`) · M81659, M81660, M81665, M81666, M81667

<a id="osoft-osoft_pool_forwarders"></a>
## Osoft pool forwarders

Delegate lookup and insertion by core and data-region key. Forward the predicted-size admission check and expose the per-core count in tests.

The handle introduces no second index. The caller decides how to traverse an unadmitted set.

**Compared paths** · sparse_docs_cache.rs:173–193 ↔ IndexedDISI.java:518–656, reader/segment.rs:364–385

**Commits** · `dab4e065c`, `be1ceba52`

- sparse_docs_cache.rs L174 (`crates/lucene-search/src/sparse_docs_cache.rs#L174`) · M81661, M81662, M81663, M81664

<a id="osoft-osoft_pool_tests"></a>
## Osoft pool tests

Construct stride-based sparse sets and independent test pools. Exercise cross-core eviction order after a touch, pointer identity, duplicate insert, purge accounting, a just-over-quarter rejection and smaller admission.

Local cache tests only. No simultaneous misses, global mutex contention or process memory observations.

**Compared paths** · sparse_docs_cache.rs:221–283 ↔ IndexedDISI.java:518–656, reader/segment.rs:64–123

**Commits** · `dab4e065c`

- sparse_docs_cache.rs L221 (`crates/lucene-search/src/sparse_docs_cache.rs#L221`) · M81668, M81669, M81670, M81671

<a id="osoft-osoft_vector_lookup"></a>
## Osoft vector lookup

Resolve the field name by linear search, decode the document if found and move out the first vector field with the matching number. Missing names, documents without vectors and absent vector fields return None.

Field lookup precedes document validation. The decode cost can include vectors for other fields.

**Compared paths** · term_vectors_query.rs:77–93 ↔ TermVectors.java:46–68, Lucene90CompressingTermVectorsReader.java:907–930

**Commits** · `e8b817f0c`

- term_vectors_query.rs L77 (`crates/lucene-search/src/term_vectors_query.rs#L77`) · M81687

<a id="osoft-osoft_vector_offsets"></a>
## Osoft vector offsets

Require offsets, test each vector term against the requested byte strings, copy term text for each paired start and end and sort by start, end and term.

Output owns its strings. Work depends on dictionary size, requested terms, repeated matches and tie frequency. Java offset enumeration can retain a shared term.

**Compared paths** · term_vectors_query.rs:114–144 ↔ FieldOffsetStrategy.java:162–178, OffsetsEnum.java:49–70,121–174

**Commits** · `e8b817f0c`, `eb76a889c`

- term_vectors_query.rs L114 (`crates/lucene-search/src/term_vectors_query.rs#L114`) · M81688

<a id="osoft-osoft_tv_manifest"></a>
## Osoft tv manifest

Locate the checked-in manifest, split properties at the first equals sign and resolve required keys by linear scan. Decode the 16-byte ID, read raw vector and field files and retain leaked slices for test readers.

Test setup assumes one segment and valid fixture properties. These storage lifetimes are test-specific.

**Compared paths** · term_vectors_query/tests.rs:16–77 ↔ fixtures/src/GenTermVectors.java:137–186

**Commits** · `cf85e49ba`

- tests.rs L16 (`crates/lucene-search/src/term_vectors_query/tests.rs#L16`) · M81672, M81673, M81674, M81675, M81676

<a id="osoft-osoft_tv_fixture"></a>
## Osoft tv fixture

Check car and cat term order and offsets, then interleaved cat, car, cat output. Absent query terms and an empty selection both yield a present empty list.

Two terms and three occurrences. No large dictionary, byte payload or non-ASCII offset case.

**Compared paths** · term_vectors_query/tests.rs:80–136,240–247 ↔ GenTermVectors.java:99–111,180–211, OffsetsEnum.java:49–70

**Commits** · `cf85e49ba`

- tests.rs L80 (`crates/lucene-search/src/term_vectors_query/tests.rs#L80`) · M81677, M81678, M81679, M81686

<a id="osoft-osoft_tv_absent"></a>
## Osoft tv absent

Separate unknown field, field known only from another document, vectorless document and out-of-range document on a known field. The first three expect absence and the last expects a codec error.

The fixture does not combine an invalid document and unknown field.

**Compared paths** · term_vectors_query/tests.rs:139–173 ↔ GenTermVectors.java:99–136, TermVectors.java:62–68

**Commits** · `cf85e49ba`

- tests.rs L139 (`crates/lucene-search/src/term_vectors_query/tests.rs#L139`) · M81680, M81681, M81682, M81683

<a id="osoft-osoft_tv_special"></a>
## Osoft tv special

Use synthetic tied starts to check ordering by end and then term. Check an offset-free field yields None even when its term list is empty.

The tie case supplies vectors directly. The absent-offset convention is local to this helper.

**Compared paths** · term_vectors_query/tests.rs:176–237 ↔ OffsetsEnum.java:49–70, FieldOffsetStrategy.java:162–178

**Commits** · `cf85e49ba`

- tests.rs L176 (`crates/lucene-search/src/term_vectors_query/tests.rs#L176`) · M81684, M81685

<a id="osoft-osoft_terminate_bound"></a>
## Osoft terminate bound

Use an upper bound from segment statistics. The minimum required bound or sum of optional bounds must be strictly below n to rule out a cut.

Rust extension for an OpenSearch request. Equality permits an early stop on entry to a later leaf. This is a feasibility check.

**Compared paths** · terminate.rs:53–55, slices.rs:39–83 ↔ TermQuery.java:260–270, BooleanWeight.java:115–170

**Commits** · `6ef8ef556`

- terminate.rs L53 (`crates/lucene-search/src/terminate.rs#L53`) · M81689

<a id="osoft-osoft_terminate_cut"></a>
## Osoft terminate cut

Rewrite point ranges, prepare global functions and traverse exact no-score matches in leaf order with live filtering. Record per-leaf totals, a local last ID and whether a further match or leaf remains.

The stopping rule implements the local OpenSearch adapter. An exhausted leaf can trigger termination on the next leaf even without further hits. Membership uses this pass's preparation.

**Compared paths** · terminate.rs:62–134 ↔ IndexSearcher.java:837–877, Scorer.java:43–98, TopTermsRewrite.java:62–117

**Commits** · `1a6330064`, `3abc07209`, `41507a9c4`, `72afa2036`, `fc18e364b`

- terminate.rs L62 (`crates/lucene-search/src/terminate.rs#L62`) · M81690

<a id="osoft-osoft_terminate_count"></a>
## Osoft terminate count

Recurse through a lone clause and count-preserving wrappers. Use exact term, all or no-document counts where available. Otherwise use accepted hits for an iterated term or return unknown for unsupported shapes. Add counts across the recorded leaves.

Designed for the size-zero count route. A direct weight count can include later documents on the cut leaf.

**Compared paths** · terminate.rs:145–214 ↔ TotalHitCountCollector.java:47–73, TermQuery.java:260–270, MatchAllDocsQuery.java:57–61, MatchNoDocsQuery.java:74–78, ConstantScoreQuery.java:198–201

**Commits** · `3abc07209`, `bd10e7071`, `df6ad5a8a`

- terminate.rs L145 (`crates/lucene-search/src/terminate.rs#L145`) · M81691, M81692, M81693

<a id="osoft-osoft_terminate_sort"></a>
## Osoft terminate sort

Find the cut, list the selected leaves and translate the final inclusive ID to an exclusive upper bound. Run an exact sorted pass restricted to that prefix while retaining all segments for global statistics.

Two-pass adaptation. The scoring needs of the sort can differ from the no-score cut pass. No equivalent combined core Lucene entry point.

**Compared paths** · terminate.rs:224–257, top_field.rs:4952–4987,5323–5341 ↔ TopFieldCollector.java:94–181, IndexSearcher.java:837–877

**Commits** · `3abc07209`, `956ea9448`, `eb22c251e`, `fc18e364b`

- terminate.rs L224 (`crates/lucene-search/src/terminate.rs#L224`) · M81694

<a id="osoft-osoft_terminate_slices"></a>
## Osoft terminate slices

Sort each supplied slice by base and reset the count per slice. Validate each visited index, skip leaves marked counted directly and iterate exact matches, optionally scoring before checking the live mask. Return on a further leaf after n or the next qualifying hit.

Models the OpenSearch termination decision locally. The caller supplies per-leaf iteration decisions. A missing decision defaults to iteration.

**Compared paths** · terminate.rs:276–345 ↔ TotalHitCountCollector.java:47–73, IndexSearcher.java:783–877

**Commits** · `1835f6c82`, `1a6330064`, `3abc07209`, `41507a9c4`, `72afa2036`, `baebcd38f`, `fc18e364b`

- terminate.rs L276 (`crates/lucene-search/src/terminate.rs#L276`) · M81695

<a id="osoft-osoft_test_seam"></a>
## Osoft test seam

Render the clause through the explanation formatter, and separately install a seeded guard that retains the asserting state for its lifetime.

Feature-gated testing interface. Assertions are thread-scoped and query rendering cost follows the clause tree.

**Compared paths** · test_support.rs:33–53 ↔ Query.java:42–66, AssertingIndexSearcher.java:58–77

**Commits** · `ac04e49f8`, `4c1acbcf1`

- test_support.rs L33 (`crates/lucene-search/src/test_support.rs#L33`) · M81715, M81716

<a id="osoft-osoft_scorer_switch"></a>
## Osoft scorer switch

Enable scorer-only dispatch on an owned searcher and inspect the stored switch, both constant-time operations.

The switch controls supported test entry points and does not imply all specialized APIs follow scorer-only execution.

**Compared paths** · test_support/scorer_only.rs:21–29 ↔ ScorerIndexSearcher.java:40–57

**Commits** · `ac04e49f8`

- scorer_only.rs L21 (`crates/lucene-search/src/test_support/scorer_only.rs#L21`) · M81696, M81697

<a id="osoft-osoft_scorer_leaf"></a>
## Osoft scorer leaf

Construct leaf context with norms and global statistics, request a scorer without forwarding top-level scoring status, then drive the default bulk wrapper with live filtering and optional timeout. No scorer means no timeout reported.

Avoids specialized bulk dispatch for the selected test entry points. Child scorers still use normal query construction.

**Compared paths** · test_support/scorer_only.rs:34–76 ↔ ScorerIndexSearcher.java:54–86, IndexSearcher.java:837–877

**Commits** · `72afa2036`, `ac04e49f8`

- scorer_only.rs L34 (`crates/lucene-search/src/test_support/scorer_only.rs#L34`) · M81698

<a id="osoft-osoft_test_index"></a>
## Osoft test index

Prepare two committed groups of five and two documents with field f, string IDs and one deletion. Open leaf inputs and field norms and build term and singleton MUST queries for the tests.

Local whitespace-analyzed fixture. It uses Lucene104 with the version constant in this test file. No generated cases are run.

**Compared paths** · test_support/tests.rs:28–64,113–118 ↔ TestQueryUtils.java:38–74, QueryUtils.java:123–140

**Commits** · `4c1acbcf1`, `ac04e49f8`

- tests.rs L28 (`crates/lucene-search/src/test_support/tests.rs#L28`) · M81699, M81700, M81701, M81703

<a id="osoft-osoft_test_top"></a>
## Osoft test top

Apply an infinite threshold to a field-sorted scorer and to top-score forms with and without the top-level flag. Check first document or exhaustion across a term, wrapped term, filtered term and exclusion.

One segment and one artificial threshold. No evolving collector bound is tested.

**Compared paths** · test_support/tests.rs:67–111 ↔ TermQuery.java:133–161,190–192, ScorerSupplier.java:42–64

**Commits** · `ac04e49f8`

- tests.rs L67 (`crates/lucene-search/src/test_support/tests.rs#L67`) · M81702

<a id="osoft-osoft_test_exact"></a>
## Osoft test exact

Collect every exact scorer result into document-score pairs and provide a logging collector with the same shape. An absent scorer yields an empty vector.

Storage grows with matches. The exact helper relies on its callers to remove deleted documents for live comparisons.

**Compared paths** · test_support/tests.rs:121–142 ↔ QueryUtils.java:320–397,588–636

**Commits** · `4c1acbcf1`

- tests.rs L121 (`crates/lucene-search/src/test_support/tests.rs#L121`) · M81704, M81705

<a id="osoft-osoft_test_leaf"></a>
## Osoft test leaf

Verify leaf bounds, document bases, live mask, cost and scorer mode availability. Check a shallow bound, exact and approximate movement, exhaustion and an absent second-leaf term.

Small posting list. The score bound is sampled on a single document.

**Compared paths** · test_support/tests.rs:146–188 ↔ Scorer.java:43–132, QueryUtils.java:320–397

**Commits** · `4c1acbcf1`

- tests.rs L146 (`crates/lucene-search/src/test_support/tests.rs#L146`) · M81706

<a id="osoft-osoft_test_bulk"></a>
## Osoft test bulk

Compare a live-filtered exact list to bulk collection over two ranges using the returned restart point. Repeat for two terms with and without seeded assertions and check guard cleanup.

Both sides use local scoring. The comparison does not independently validate relevance arithmetic.

**Compared paths** · test_support/tests.rs:191–217 ↔ QueryUtils.java:588–660, AssertingIndexSearcher.java:58–77

**Commits** · `4c1acbcf1`

- tests.rs L191 (`crates/lucene-search/src/test_support/tests.rs#L191`) · M81707

<a id="osoft-osoft_test_random"></a>
## Osoft test random

Compare wrapped and plain exact scores in both leaves for three terms over ten seeds, then compare top hits, counts, a first hit explanation value and availability of matches under assertions.

Comparison uses the same underlying query. Explanation trees and match details are outside its checks.

**Compared paths** · test_support/tests.rs:220–249 ↔ RandomApproximationQuery.java:75–108,115–154

**Commits** · `4c1acbcf1`

- tests.rs L220 (`crates/lucene-search/src/test_support/tests.rs#L220`) · M81708

<a id="osoft-osoft_test_two_phase"></a>
## Osoft test two phase

Nest random approximations and check match cost, confirmed IDs, run boundaries and shallow advancement. Catch misuse before positioning and duplicate confirmation. Across fifty seeds require a false positive preceding the true cursor.

Only the supplied terms, seeds and targeted invalid states are exercised. The fixture checks progression without estimating false-positive rates.

**Compared paths** · test_support/tests.rs:252–352 ↔ RandomApproximationQuery.java:125–154,161–231

**Commits** · `4c1acbcf1`

- tests.rs L252 (`crates/lucene-search/src/test_support/tests.rs#L252`) · M81709, M81710, M81711

<a id="osoft-osoft_test_broken"></a>
## Osoft test broken

Drive deliberately broken scorers with sequences of next and advance calls, recording each score twice. Exercise premature termination, over-skipping, instability and operation-dependent scoring with corresponding maximum score increments.

Checks the injected defects themselves. Detection by all independent assertion wrappers is a separate concern.

**Compared paths** · test_support/tests.rs:357–427 ↔ TestQueryUtils.java:73–149,220–460

**Commits** · `4c1acbcf1`

- tests.rs L357 (`crates/lucene-search/src/test_support/tests.rs#L357`) · M81712, M81713

<a id="osoft-osoft_test_identity"></a>
## Osoft test identity

Check equality across approximation seeds and inequality across terms or wrapper kinds. Inspect names, debug rendering, exposed children and disabled caching for a broken wrapper.

Test-specific diagnostic formatting and selected wrapper combinations. No production cache lookup is exercised.

**Compared paths** · test_support/tests.rs:430–458 ↔ RandomApproximationQuery.java:46–73, TestQueryUtils.java:172–219

**Commits** · `4c1acbcf1`

- tests.rs L430 (`crates/lucene-search/src/test_support/tests.rs#L430`) · M81714

