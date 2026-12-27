# Automata, segment matches and SimpleText conversion

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="oauto-auto_graph"></a>
## Auto graph

Build arcs from position increments and lengths, optionally flatten increments, reject holes above one, translate star and accept the last state.

Graph construction only.

**Compared paths** · sandbox/search/term_automaton.rs:340–397 and TokenStreamToTermAutomatonQuery.java:61–110

**Commits** · `42b0f900b`

- term_automaton.rs L340 (`crates/lucene-search/src/sandbox/search/term_automaton.rs#L340`) · M80870, M80871, M80872, M80873

<a id="oauto-auto_score"></a>
## Auto score

Non-rewritten path prepares literal statistics and positions, merges candidate positions in order and produces a scored list.

See EX382 and EX383 for staging and traversal.

**Compared paths** · sandbox/search/term_automaton.rs and TermAutomatonScorer.java:100–224

**Commits** · `42b0f900b`, `847767c22`

- term_automaton.rs L405 (`crates/lucene-search/src/sandbox/search/term_automaton.rs#L405`) · M80874

<a id="oauto-auto_slots"></a>
## Auto slots

Shift position slots, step active paths through wildcard gaps until exhausted, start paths and clear used slots. Preserve repeated states for frequency.

Rust saturating u32 counting limits arithmetic equivalence at extreme multiplicity.

**Compared paths** · sandbox/search/term_automaton.rs and TermAutomatonScorer.java:224–360

**Commits** · `42b0f900b`, `ed0f96664`

- term_automaton.rs L505 (`crates/lucene-search/src/sandbox/search/term_automaton.rs#L505`) · M80875, M80876, M80877, M80878, M80879

<a id="oauto-auto_cases"></a>
## Auto cases

Fixtures exercise failures, simple rewrites, graphs and wildcard paths.

No width or load inference from fixtures.

**Compared paths** · sandbox/search/term_automaton.rs tests and TokenStreamToTermAutomatonQuery.java:61–110

**Commits** · `42b0f900b`, `847767c22`, `ed0f96664`

- term_automaton.rs L602 (`crates/lucene-search/src/sandbox/search/term_automaton.rs#L602`) · M80880, M80881, M80882, M80883, M80884

<a id="oauto-scores_group"></a>
## Scores group

Prepare once and group ascending IDs by leaf, preserving missing scores and reusing current scorer for duplicate targets.

Deletion handling intentionally bypassed in index_searcher.rs:1029. See EX128.

**Compared paths** · scores_at.rs:17–49 and QueryRescorer.java:51–92

**Commits** · `196b9a0f5`, `8d85cb797`

- scores_at.rs L17 (`crates/lucene-search/src/scores_at.rs#L17`) · M80885

<a id="oauto-match_cases"></a>
## Match cases

Fixtures check marks after advance to 70, seek and stream versus lists, wrappers and first duplicate score.

Rust helper contracts only.

**Compared paths** · segment_match/tests.rs:10–166 and BulkScorer.java:35–99

**Commits** · `cf85e49ba`, `8d85cb797`, `6ff29676c`

- tests.rs L10 (`crates/lucene-search/src/segment_match/tests.rs#L10`) · M80889, M80890, M80891

<a id="oauto-match_context"></a>
## Match context

Plain context omits norms and global state. No-score collection shortcuts all matches or sorts and deduplicates IDs.

Caller must supply required context.

**Compared paths** · segment_match.rs:30–85 and IndexSearcher.java, LeafCollector.java

**Commits** · `baebcd38f`, `597aa222e`

- segment_match.rs L30 (`crates/lucene-search/src/segment_match.rs#L30`) · M80892, M80893, M80894, M80895

<a id="oauto-match_bits"></a>
## Match bits

Batch mark words and popcount. Extract ordered IDs when four times count fits maxDoc, otherwise stream.

Threshold applies after marking.

**Compared paths** · segment_match.rs:95–177 and BulkScorer.java:35–99

**Commits** · `baebcd38f`, `6ff29676c`

- segment_match.rs L95 (`crates/lucene-search/src/segment_match.rs#L95`) · M80896, M80897, M80898, M80899

<a id="oauto-match_copy"></a>
## Match copy

Direct copy for constant bit-backed single phase matches clips by current position and live mask. Otherwise bulk mark.

Two-phase confirmation requires fallback.

**Compared paths** · segment_match.rs:186–264 and BulkScorer.java:35–99

**Commits** · `baebcd38f`, `6ff29676c`

- segment_match.rs L186 (`crates/lucene-search/src/segment_match.rs#L186`) · M80900, M80901, M80902

<a id="oauto-match_score"></a>
## Match score

Collect with minimum score then sort and deduplicate.

Scored path retains hits.

**Compared paths** · segment_match.rs:269–294 and LeafCollector.java

**Commits** · `baebcd38f`, `8d85cb797`

- segment_match.rs L269 (`crates/lucene-search/src/segment_match.rs#L269`) · M80903, M80904

<a id="oauto-match_ranges"></a>
## Match ranges

Reuse bulk scorer over forward positive-width ranges. Stable ordering of paired IDs and scores keeps first duplicate.

Requires ordered boundaries.

**Compared paths** · segment_match.rs:314–378 and BulkScorer.java:35–99

**Commits** · `baebcd38f`, `8d85cb797`

- segment_match.rs L314 (`crates/lucene-search/src/segment_match.rs#L314`) · M80905, M80906, M80907, M80908

<a id="oauto-match_accept"></a>
## Match accept

Bound live or marked-word acceptance and use quarter-density seek choice for prefiltered column IDs.

Heuristic depends on column density.

**Compared paths** · segment_match.rs:400–446 and LeafCollector.java

**Commits** · `baebcd38f`, `6ff29676c`

- segment_match.rs L400 (`crates/lucene-search/src/segment_match.rs#L400`) · M80909, M80910, M80911

<a id="oauto-match_all"></a>
## Match all

Strip constant and boost wrappers for all checks, disqualify exclusions and check minimums and lone clause eligibility.

Membership only.

**Compared paths** · segment_match.rs:452–478 and BooleanQuery.java

**Commits** · `baebcd38f`, `597aa222e`

- segment_match.rs L452 (`crates/lucene-search/src/segment_match.rs#L452`) · M80912, M80913

<a id="oauto-order_views"></a>
## Order views

Prefer skip extrema to signed sortable big-endian points. Widen for explicit missing values or use fallback extreme. Stable ordering, new view even for unsupported sorts.

No per-core cache. Fixtures check signed widths and unsupported orders. Float conversion upstream in top_field.rs:672.

**Compared paths** · segment_order.rs:52–197 and SegmentOrder.java:48–180

**Commits** · `50ac82f4b`, `2772bed39`

- segment_order.rs L52 (`crates/lucene-search/src/segment_order.rs#L52`) · M80914, M80915, M80916, M80917, M80918, M80919

<a id="oauto-native_helpers"></a>
## Native helpers

Map errors, copy version triplet, create write and close output, replace or insert suffix zero and format.

Rust conversion support.

**Compared paths** · simpletext_native.rs:56–89 and SimpleTextCodec.java

**Commits** · `803391638`

- simpletext_native.rs L56 (`crates/lucene-search/src/simpletext_native.rs#L56`) · M81182, M81183, M81184, M81185

<a id="oauto-native_mirror"></a>
## Native mirror

Read base segment including deleted slots, stage stored data, term vectors, norms and impacts, postings, columns, points and vectors. Build noncompound metadata plus generations and live bits then sync.

Rust extension without a single Java mirror.

**Compared paths** · simpletext_native.rs:97–422 and IndexWriter.java:958–1173

**Commits** · `803391638`

- simpletext_native.rs L97 (`crates/lucene-search/src/simpletext_native.rs#L97`) · M81186

<a id="oauto-native_columns"></a>
## Native columns

Prepare base format attributes and dispatch five column types with selective skips except binary.

Generation-specific handling separate.

**Compared paths** · simpletext_native.rs:427–488 and SimpleTextFieldInfosFormat.java:242–326

**Commits** · `803391638`

- simpletext_native.rs L427 (`crates/lucene-search/src/simpletext_native.rs#L427`) · M81187, M81188

<a id="oauto-native_vectors"></a>
## Native vectors

Flat storage then threshold HNSW for bytes and floats with default seed. Fixtures check attribute deduplication and 700-node graphs.

Size does not prove graph identity.

**Compared paths** · simpletext_native.rs:492–634 and SimpleTextCodec.java

**Commits** · `803391638`, `94233c545`

- simpletext_native.rs L492 (`crates/lucene-search/src/simpletext_native.rs#L492`) · M81189, M81190, M81191

<a id="oauto-text_helpers"></a>
## Text helpers

Map errors, validate version with prerelease zero and strip per-field attributes.

Native compression settings excluded.

**Compared paths** · simpletext_transcode.rs:57–81 and SimpleTextFieldInfosFormat.java:242–326

**Commits** · `0ea7a1ac9`, `803391638`

- simpletext_transcode.rs L57 (`crates/lucene-search/src/simpletext_transcode.rs#L57`) · M81192, M81193, M81194

<a id="oauto-text_write"></a>
## Text write

Write components by number with flush hash order and postings or vector name exceptions. Exclude live files from compound and preserve sort and diagnostics.

Conversion orchestrator spans Java components.

**Compared paths** · simpletext_transcode.rs:89–337 and SimpleTextCodec.java, TermVectorsWriter.java:235–261

**Commits** · `0ea7a1ac9`, `803391638`

- simpletext_transcode.rs L89 (`crates/lucene-search/src/simpletext_transcode.rs#L89`) · M81195, M81196

<a id="oauto-text_updates"></a>
## Text updates

Reset base generations and delete state, skip known files, group updates by generation and sort references.

Separate from live document output.

**Compared paths** · simpletext_transcode.rs:342–445 and SimpleTextFieldInfosFormat.java:242–326

**Commits** · `0ea7a1ac9`, `803391638`

- simpletext_transcode.rs L342 (`crates/lucene-search/src/simpletext_transcode.rs#L342`) · M81197, M81198

<a id="oauto-text_norm"></a>
## Text norm

Prepare sparse and dense norms with default one.

See EX384.

**Compared paths** · simpletext_transcode.rs:452–474 and SimpleTextFieldsWriter.java:75–262

**Commits** · `0ea7a1ac9`, `803391638`

- simpletext_transcode.rs L452 (`crates/lucene-search/src/simpletext_transcode.rs#L452`) · M81199

<a id="oauto-text_post"></a>
## Text post

Select highest postings feature, carry frequencies, offsets, payload lengths and indexed non-omitted norms.

See EX385.

**Compared paths** · simpletext_transcode.rs:479–550 and SimpleTextFieldsWriter.java:75–262

**Commits** · `0ea7a1ac9`, `803391638`

- simpletext_transcode.rs L479 (`crates/lucene-search/src/simpletext_transcode.rs#L479`) · M81200, M81201

<a id="oauto-text_points"></a>
## Text points

Always return crosses to obtain packed values paired with doc IDs.

Full export requires visiting all points.

**Compared paths** · simpletext_transcode.rs:559–565 and SimpleTextPointsWriter.java

**Commits** · `0ea7a1ac9`, `803391638`

- simpletext_transcode.rs L559 (`crates/lucene-search/src/simpletext_transcode.rs#L559`) · M81202, M81203, M81204

