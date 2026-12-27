# SimpleText writer and visibility

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="otrans-simpletext_column"></a>
## Simpletext column

Absent DV produces no column. Numeric pairs, binary lengths with contiguous bytes, dictionaries with ordinals and multivalue counts with flat values are gathered by type and dispatched as borrowed DocValuesInput.

Bridge storage follows a complete column. Java obtains repeatable producer iterators.

**Compared paths** · simpletext_transcode.rs:579–673 vs SimpleTextDocValuesWriter.java:119–208,251–288,334–447,478–534,611–743

**Commits** · `0ea7a1ac9`, `803391638`

- simpletext_transcode.rs L579 (`crates/lucene-search/src/simpletext_transcode.rs#L579`) · M81205, M81206

<a id="otrans-simpletext_adapter_identity"></a>
## Simpletext adapter identity

Converts a displayable store error to an IO error and formats a non-exhaustive directory debug view.

Rust bridge diagnostics only.

**Compared paths** · simpletext_writer.rs:51–53,81–86 vs Directory.java:58–69,80–144

**Commits** · `0ea7a1ac9`

- simpletext_writer.rs L51 (`crates/lucene-search/src/simpletext_writer.rs#L51`) · M81207, M81208

<a id="otrans-simpletext_adapter_create"></a>
## Simpletext adapter create

Both constructors initialize a private ByteBuffersDirectory and mutex state, choosing SimpleText or default publication for fresh segments. Existing commit names trigger a mirror.

Java writer accesses the original directory using the configured codec.

**Compared paths** · simpletext_writer.rs:102–129 vs IndexWriter.java:958,1088–1090,1173

**Commits** · `0ea7a1ac9`, `803391638`, `95b2405d3`

- simpletext_writer.rs L102 (`crates/lucene-search/src/simpletext_writer.rs#L102`) · M81209, M81210, M81211

<a id="otrans-simpletext_adapter_mirror"></a>
## Simpletext adapter mirror

Reads latest manifest, resolves native segment identities and copies files or transcodes text segments, recording native membership, published file groups and that generation's segment references.

Work scales with mirrored segment contents. Scope is the generation selected on open.

**Compared paths** · simpletext_writer.rs:132–182 vs IndexWriter.java:1088–1090,1173 and IndexFileDeleter.java:137–175,209–249

**Commits** · `803391638`, `95b2405d3`, `198bbebd0`

- simpletext_writer.rs L132 (`crates/lucene-search/src/simpletext_writer.rs#L132`) · M81212

<a id="otrans-simpletext_adapter_access"></a>
## Simpletext adapter access

Exposes publication directory, locks state with poison recovery and writes and closes real outputs.

The in-memory directory remains the writer-facing view.

**Compared paths** · simpletext_writer.rs:185–200 vs Directory.java:80–144

**Commits** · `0ea7a1ac9`, `803391638`

- simpletext_writer.rs L185 (`crates/lucene-search/src/simpletext_writer.rs#L185`) · M81213, M81214, M81215

<a id="otrans-simpletext_adapter_publish"></a>
## Simpletext adapter publish

Under the state lock, reads staged segment references, copies native files or converts text bases and new update files, adjusts codec and file sets, syncs fresh outputs and writes the real manifest.

Dispatch differs for new segments and known bases. This traces normal publication only.

**Compared paths** · simpletext_writer.rs:204–280 vs SegmentInfos.java:621,971–1018 and Directory.java:80–144

**Commits** · `0ea7a1ac9`, `803391638`, `95b2405d3`

- simpletext_writer.rs L204 (`crates/lucene-search/src/simpletext_writer.rs#L204`) · M81216

<a id="otrans-simpletext_adapter_retire"></a>
## Simpletext adapter retire

Removes the named generation, derives the retained union from state, deletes unreferenced published files and prunes cached segment groups.

Reference scope is the in-memory generation map.

**Compared paths** · simpletext_writer.rs:284–310 vs IndexFileDeleter.java:99–104,137–175,406–425,571–581

**Commits** · `803391638`, `95b2405d3`

- simpletext_writer.rs L284 (`crates/lucene-search/src/simpletext_writer.rs#L284`) · M81217

<a id="otrans-simpletext_adapter_file_helpers"></a>
## Simpletext adapter file helpers

Adds a missing SI filename, transfers an opened input to an output with explicit close, and recognizes commit names by segments_ prefix.

Transfer size follows file length. Prefix recognition alone does not parse a manifest.

**Compared paths** · simpletext_writer.rs:314–332 vs Directory.java:80–144,167–192

**Commits** · `0ea7a1ac9`, `803391638`, `95b2405d3`

- simpletext_writer.rs L314 (`crates/lucene-search/src/simpletext_writer.rs#L314`) · M81218, M81219, M81220

<a id="otrans-simpletext_adapter_native_io"></a>
## Simpletext adapter native io

Listing, input, length, regular and temporary outputs and file sync delegate to native backing.

This is the staging view.

**Compared paths** · simpletext_writer.rs:335–357 vs Directory.java:58–69,80–144,167–192

**Commits** · `0ea7a1ac9`

- simpletext_writer.rs L335 (`crates/lucene-search/src/simpletext_writer.rs#L335`) · M81221, M81222, M81223, M81224, M81225, M81226

<a id="otrans-simpletext_adapter_commit_io"></a>
## Simpletext adapter commit io

Renames and deletes first on native backing, then publishes or retires when the affected name identifies a commit.

Additional file work depends on commit membership.

**Compared paths** · simpletext_writer.rs:359–373 vs Directory.java:58–69,80–144 and SegmentInfos.java:1001–1018

**Commits** · `0ea7a1ac9`, `803391638`

- simpletext_writer.rs L359 (`crates/lucene-search/src/simpletext_writer.rs#L359`) · M81227, M81228

<a id="otrans-simpletext_adapter_directory_state"></a>
## Simpletext adapter directory state

Metadata sync touches both directories. Locks come from the real directory, pending deletions from native staging, and no filesystem path is exposed.

Scope is the directory adapter.

**Compared paths** · simpletext_writer.rs:375–390 vs Directory.java:80–144,167–192,208

**Commits** · `0ea7a1ac9`, `803391638`

- simpletext_writer.rs L375 (`crates/lucene-search/src/simpletext_writer.rs#L375`) · M81229, M81230, M81231, M81232

<a id="otrans-slice_dispatch"></a>
## Slice dispatch

Selects serial mapping or ordered task dispatch on the same input slice sequence.

Choice is supplied by the caller.

**Compared paths** · slices.rs:20–30 vs IndexSearcher.java:759–790 and TaskExecutor.java:83–137

**Commits** · `45f1c3c00`, `df6ad5a8a`

- slices.rs L20 (`crates/lucene-search/src/slices.rs#L20`) · M81233

<a id="otrans-slice_count_estimate"></a>
## Slice count estimate

Sums term frequencies in documents across leaves, treating absent terms as zero and unknown bounds or lookup failures conservatively. Unwraps boosts and constant score, takes minimum required bound else saturating optional sum, ignoring exclusions.

A scheduling estimate. It does not determine document membership.

**Compared paths** · slices.rs:39–84 vs IndexSearcher.java:759–790 and BooleanQuery.java:615–629

**Commits** · `45f1c3c00`, `6ef8ef556`, `df6ad5a8a`

- slices.rs L39 (`crates/lucene-search/src/slices.rs#L39`) · M81234, M81235, M81236, M81237

<a id="otrans-slice_independence_estimate"></a>
## Slice independence estimate

For supported term-only shapes, multiplies required and excluded probabilities per leaf, then computes optional hit probabilities by descending recurrence through the required number of optional matches. Rounds up the aggregate estimate.

Storage scales with optional minimum, work with that minimum times optional count per leaf. Unsupported shape, unavailable bounds or seek error can decline estimation.

**Compared paths** · slices.rs:94–169 vs BooleanQuery.java:615–629 and IndexSearcher.java:759–790

**Commits** · `e33fb6064`

- slices.rs L94 (`crates/lucene-search/src/slices.rs#L94`) · M81238, M81239

<a id="otrans-slice_ordered_workers"></a>
## Slice ordered workers

Empty and singleton paths bypass dispatch. Scoped workers take remaining tasks as the caller runs the first, propagating memory and asserting state and returning results by assigned slot.

Java also employs the caller, with explicit task cancellation logic on failure.

**Compared paths** · slices.rs:172–223 vs TaskExecutor.java:83–137,177–199

**Commits** · `7a3d917f3`, `4c5e67d72`, `774c47c43`, `bd10e7071`, `77f7a8545`

- slices.rs L172 (`crates/lucene-search/src/slices.rs#L172`) · M81240, M81241

<a id="otrans-slice_tests"></a>
## Slice tests

Exercises guard propagation, execution count, empty and singleton behavior, result order and serial versus parallel equivalence.

Test intent only.

**Compared paths** · slices.rs:230–256 vs TaskExecutor.java:83–137

**Commits** · `bd10e7071`, `7a3d917f3`, `45f1c3c00`, `088aa69ea`

- slices.rs L230 (`crates/lucene-search/src/slices.rs#L230`) · M81242, M81243, M81244

<a id="otrans-small_union_windows"></a>
## Small union windows

Uses singleton frequency accounting when eligible, otherwise ORs postings in aligned density-sensitive windows of 64 to 4096 documents, masks live words, counts set bits and collects increasing IDs at unit score until the requested limit.

Specialized constant-score path. Java BooleanScorer uses fixed windows.

**Compared paths** · small_union.rs:11–140 vs BooleanScorer.java:34–36,125–190,294–324 and ConstantScoreScorer.java:149–158

**Commits** · `1d63ce32b`, `d58091e01`

- small_union.rs L11 (`crates/lucene-search/src/small_union.rs#L11`) · M81309

<a id="otrans-small_union_order_mask"></a>
## Small union order mask

Promotes the largest frequency to seed an earlier cutoff, then word-wise intersection with the live mask clears any unsupported suffix.

Leading selection is linear in terms. Masking follows window width.

**Compared paths** · small_union.rs:145–165 and lib.rs:756–771 vs BooleanScorer.java:125–190,294–324

**Commits** · `d58091e01`

- small_union.rs L145 (`crates/lucene-search/src/small_union.rs#L145`) · M81310, M81311

<a id="otrans-soft_fixture_open"></a>
## Soft fixture open

Parses manifest identity, segment suffix and numeric metadata, assembles sparse presence bytes according to codec version and lends a field view.

Fixture setup only.

**Compared paths** · soft_deletes/tests.rs:27–83 vs Lucene90DocValuesProducer.java:71–72,266–280,763–765

**Commits** · `cf85e49ba`, `6645ccfab`, `539a5dcf3`

- tests.rs L27 (`crates/lucene-search/src/soft_deletes/tests.rs#L27`) · M81312, M81313

<a id="otrans-soft_scalar_matrix"></a>
## Soft scalar matrix

Exercises all four combinations of hard visibility and soft presence plus absence of the soft field.

Scalar test intent only.

**Compared paths** · soft_deletes/tests.rs:89–146 vs SoftDeletesDirectoryReaderWrapper.java:130–153 and PendingSoftDeletes.java:126–158

**Commits** · `cf85e49ba`, `6645ccfab`

- tests.rs L89 (`crates/lucene-search/src/soft_deletes/tests.rs#L89`) · M81314, M81315, M81316, M81317, M81318

<a id="otrans-soft_mask_matrix"></a>
## Soft mask matrix

Checks passthrough when no soft field, sparse deletion of 0, 2 and 4 combined with a hard exclusion and idempotence when the same ID is marked twice.

Bitset test intent only.

**Compared paths** · soft_deletes/tests.rs:151–221 vs SoftDeletesDirectoryReaderWrapper.java:130–153 and PendingSoftDeletes.java:126–158

**Commits** · `cf85e49ba`, `6645ccfab`

- tests.rs L151 (`crates/lucene-search/src/soft_deletes/tests.rs#L151`) · M81319, M81320, M81321, M81322, M81323

<a id="otrans-soft_mask_term_fixture"></a>
## Soft mask term fixture

Checks term hits at 1 and 4 before soft exclusion of 4 then hard exclusion of 1.

Uses separate fixtures with compatible document IDs. No shared segment identity assertion.

**Compared paths** · soft_deletes/tests.rs:244–343 vs SoftDeletesDirectoryReaderWrapper.java:130–153

**Commits** · `cf85e49ba`, `6645ccfab`

- tests.rs L244 (`crates/lucene-search/src/soft_deletes/tests.rs#L244`) · M81324

<a id="otrans-soft_overlay_marking"></a>
## Soft overlay marking

Checks overlay marking of doc 3 while preserving base values, and exclusion after overlay application.

Overlay test intent only.

**Compared paths** · soft_deletes/tests.rs:350–404 vs PendingSoftDeletes.java:126–158

**Commits** · `cf85e49ba`, `141c4e073`

- tests.rs L350 (`crates/lucene-search/src/soft_deletes/tests.rs#L350`) · M81325, M81326

<a id="otrans-soft_overlay_absence"></a>
## Soft overlay absence

Checks empty overlay parity, an overlay without a base field, and absent mask when no deletion source applies.

Overlay test intent only.

**Compared paths** · soft_deletes/tests.rs:407–454 vs PendingSoftDeletes.java:126–158

**Commits** · `cf85e49ba`, `141c4e073`

- tests.rs L407 (`crates/lucene-search/src/soft_deletes/tests.rs#L407`) · M81327, M81328, M81329

<a id="otrans-soft_overlay_cross_product"></a>
## Soft overlay cross product

Compares one-pass results with per-document visibility on five hard masks, five overlay patterns and five document IDs.

Small fixture and test intent only.

**Compared paths** · soft_deletes/tests.rs:460–507 vs PendingSoftDeletes.java:126–158

**Commits** · `cf85e49ba`, `eb76a889c`

- tests.rs L460 (`crates/lucene-search/src/soft_deletes/tests.rs#L460`) · M81330

<a id="otrans-soft_overlay_reset"></a>
## Soft overlay reset

Checks reset of a base soft mark and preservation of hard deletion despite an overlay reset.

Java's low-level bit updater operates on a supplied live view. The Rust fixture explicitly distinguishes hard exclusions.

**Compared paths** · soft_deletes/tests.rs:513–553 vs PendingSoftDeletes.java:126–158 and PendingDeletes.java:63–80

**Commits** · `cf85e49ba`, `eb76a889c`

- tests.rs L513 (`crates/lucene-search/src/soft_deletes/tests.rs#L513`) · M81331, M81332

<a id="otrans-soft_overlay_density"></a>
## Soft overlay density

Synthesizes dense and empty metadata to exercise full and empty deletion coverage and a selective reset.

Metadata fixture intent only.

**Compared paths** · soft_deletes/tests.rs:560–599 vs Lucene90DocValuesProducer.java:875–902 and PendingSoftDeletes.java:126–158

**Commits** · `cf85e49ba`, `eb76a889c`

- tests.rs L560 (`crates/lucene-search/src/soft_deletes/tests.rs#L560`) · M81333, M81334

<a id="otrans-soft_overlay_external_ids"></a>
## Soft overlay external ids

Supplies overlay entries outside document bounds and checks result length.

No per-bit validation in this case.

**Compared paths** · soft_deletes/tests.rs:605–612 vs PendingSoftDeletes.java:126–158

**Commits** · `cf85e49ba`, `eb76a889c`

- tests.rs L605 (`crates/lucene-search/src/soft_deletes/tests.rs#L605`) · M81335

<a id="otrans-soft_malformed_presence"></a>
## Soft malformed presence

Exercises typed errors for negative dense counts, presence beyond input and malformed sparse bounds.

Rust malformed-input tests only.

**Compared paths** · soft_deletes/tests.rs:622–647,717–731 vs Lucene90DocValuesProducer.java:266–280,875–902,1091–1094

**Commits** · `cf85e49ba`, `eb76a889c`, `8d85cb797`

- tests.rs L622 (`crates/lucene-search/src/soft_deletes/tests.rs#L622`) · M81336, M81337, M81341

<a id="otrans-soft_short_masks"></a>
## Soft short masks

Exercises negative and out-of-mask IDs and checks length and cardinality when the dense bound exceeds a shorter hard mask.

Defensive Rust test intent. The supplied lengths differ intentionally.

**Compared paths** · soft_deletes/tests.rs:655–714 vs PendingSoftDeletes.java:126–158

**Commits** · `cf85e49ba`, `b6f54d6a1`

- tests.rs L655 (`crates/lucene-search/src/soft_deletes/tests.rs#L655`) · M81338, M81339, M81340

<a id="otrans-soft_presence_decode"></a>
## Soft presence decode

Builds a typed corruption error, distinguishes empty and dense coverage, checks sparse offset and length, routes separate or embedded presence data to bounded decoding of IDs.

Sparse list storage follows the number of decoded IDs below the limit.

**Compared paths** · soft_deletes.rs:101–157 vs Lucene90DocValuesProducer.java:266–280,875–902,1091–1094 and FieldExistsQuery.java:53–82

**Commits** · `eb76a889c`, `88d992b2c`, `539a5dcf3`, `3dca853f7`

- soft_deletes.rs L101 (`crates/lucene-search/src/soft_deletes.rs#L101`) · M81342, M81343

<a id="otrans-soft_mask_apply"></a>
## Soft mask apply

Clones hard visibility or seeds live bits, clears sparse or dense present IDs within the actual mask length and skips entries shadowed by updates.

Dense processing follows addressable mask length.

**Compared paths** · soft_deletes.rs:168–220 vs SoftDeletesDirectoryReaderWrapper.java:130–153 and PendingSoftDeletes.java:126–158

**Commits** · `eb76a889c`, `b6f54d6a1`

- soft_deletes.rs L168 (`crates/lucene-search/src/soft_deletes.rs#L168`) · M81344, M81345

<a id="otrans-soft_scalar_visibility"></a>
## Soft scalar visibility

Checks hard visibility before numeric presence, where a stored zero is still present. A missing soft field gives only the hard visibility rule.

No independent maxDoc bound when neither view supplies one.

**Compared paths** · soft_deletes.rs:227–262 vs FieldExistsQuery.java:53–82 and PendingSoftDeletes.java:126–158

**Commits** · `6645ccfab`, `b6f54d6a1`

- soft_deletes.rs L227 (`crates/lucene-search/src/soft_deletes.rs#L227`) · M81346, M81347

<a id="otrans-soft_mask_materialize"></a>
## Soft mask materialize

Without a soft field clones the optional hard view. Otherwise obtains presence, prepares a mutable mask and clears marked IDs in one pass.

Plain helper only. Overlay ordering is handled by its sibling.

**Compared paths** · soft_deletes.rs:273–286 vs SoftDeletesDirectoryReaderWrapper.java:130–153 and PendingSoftDeletes.java:126–158

**Commits** · `6645ccfab`, `88d992b2c`, `eb76a889c`

- soft_deletes.rs L273 (`crates/lucene-search/src/soft_deletes.rs#L273`) · M81348

