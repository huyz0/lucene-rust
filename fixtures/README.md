# fixtures

Java programs, pinned to Lucene 10.5.0 (OpenSearch's current pin — see
`gradle/libs.versions.toml` in the OpenSearch checkout), that generate byte-level
fixtures for differential testing. Rust `tests/` in each crate read `data/*.bin` and
compare decoded values against `data/*.expected` / manifests — no JVM needed at Rust
test time, only to regenerate fixtures after a Lucene version bump.

## Regenerating

**Regenerate one generator at a time.**

```sh
scripts/gen-fixtures.sh --list             # the generator names
scripts/gen-fixtures.sh --only GenNorms    # regenerate just norms_index
```

`--only` runs that generator (the `Gen` prefix is optional) and then all the
`Append*Manifest` programs, and touches nothing else: after `--only GenNorms`
the other 60-odd fixture directories are byte-for-byte what they were.

A bare `scripts/gen-fixtures.sh` **refuses to run** and prints the above. That
refusal is deliberate. A full regeneration does not refresh the fixtures, it
*replaces* them: Lucene stamps a fresh random segment ID
(`StringHelper.randomId()`) into every index it writes, so 366 of the 406
generated files change on every run, the suite stays green over evidence that is
no longer the evidence the findings were written against, and the diff is
hundreds of binary files no reviewer can read. Batch c29 triggered exactly this
and had to revert 366 tracked files by hand — and several fixture directories
are not tracked yet, so `git checkout` would not have restored those at all.

If you really do mean all of them — a Lucene version bump is the usual reason —
pass `--all`. Expect `segment-ids.txt` (below) to change; that diff is the
readable record that every index was replaced, and it belongs in the commit
message.

A run compiles every program in `src/` and runs the selected `Gen*` generators
followed by all `Append*Manifest` programs, in that order. The ordering is not
incidental: the appenders open an already-generated index read-only and append
cross-engine ground truth to its `manifest.properties` **without** regenerating
the index (regenerating would perturb the segment ID that committed bytes depend
on). Running only the generators leaves `blocktree_index/manifest.properties`
with 239 keys where the committed fixture has 468. `--only` therefore always
runs the appenders afterwards; each strips its own key prefix before
re-appending, so re-running one over an index the invocation did not touch
rewrites the same bytes.

`--out DIR` writes somewhere else entirely and needs no flag — it cannot clobber
the evidence base.

The script resolves `lucene-core`, `lucene-analysis-common` and `lucene-queries`
10.5.0 from `--jars`, then the Gradle cache, then Maven Central, so it also
works on a machine with no `~/.gradle`. `lucene-queries` is required because
`GenBlockTree` uses `org.apache.lucene.queries.spans`; `lucene-analysis-common`
because `GenAnalysis` exercises real `StandardAnalyzer`/`StopFilter`.

`ReaderApiAccess.java` is the one source file not in the default package: it
declares `package org.apache.lucene.index` to reach the package-private
`SlowCompositeCodecReaderWrapper` for `GenReaderApi` (compiled with the rest,
on the class path, where the split package is allowed).

The cranky test-framework generators live under `src/testframework/` and run
through `scripts/gen-test-framework-fixtures.sh --only CrankyFieldInfos
--only CrankyLiveDocs --only CrankySegmentInfo`. Their deterministic output
is in `fixtures/testframework/data/`, separate from the main fixture tree.
They invoke Lucene's actual fault-injection wrappers, record seeded callback
results and RNG continuation, and save real `.fnm`, `.liv` and `.si` bytes
for Rust to reproduce. Live-doc cases also exercise an error reported after
output has been closed. `GenCrankyCompound` records real compound member bytes,
and `GenCrankyNorms` covers dense/sparse/empty pairs and output-creation failures.
`GenAssertingLiveDocs` records real asserting wrappers, masks, iterators and
negative probes. `GenAssertingNorms` records producer identity, iterator
validation, double-close errors, merge-thread checks, independently closed
merge handles and real norms pairs. `GenAssertingStoredFields` records writer
state assertions, delegate-error recovery, reader thread/clone/merge lifecycles,
double-close precedence and real Lucene90 triples in both compression modes.
`GenStoredFieldsWriterRouting` installs the actual asserting stored-fields format
in a registered FilterCodec and runs real flushes, imports, deletes and sorted or
unsorted merges. Its source values, decoded document snapshots and field-number
maps are replayed by `stored_fields_writer_routing.rs`. Java delegate traces
are retained as provenance; Rust separately checks lifecycle callback counts.
`GenLiveDocsWriterRouting` installs only the asserting live-docs writer in a
registered FilterCodec. Sorted and unsorted real IndexWriter sessions record
committed masks, deletion generations/counts, physical stored IDs and actual
delegate calls across term/query/noop deletes, reopen, append and merge.
`live_docs_writer_routing.rs` compares complete snapshots and callback-state
multisets; segment names and callback ordering are excluded from that multiset.
`GenNormsWriterRouting` installs the actual asserting norms consumer in a
registered oracle codec with native readers. Six fast/general/explicit,
sorted/unsorted sessions record complete field schemas, physical IDs, live bits,
norm presence/values and BM25 score bits across append, delete and merge.
`norms_writer_routing.rs` compares these snapshots and configured column inputs.
Writer producer passes and double-close traces remain provenance; native reader
acquisitions form a sorted multiset because their teardown order is independent.
`GenPointsWriterRouting` installs the actual asserting points writer with native
readers. Sorted/unsorted explicit flush, append, delete and merge sessions include
point-free segments, sparse duplicate 1D and multidimensional values. A mixed-source
multi-leaf case checks unfiltered source budgets, all-deleted point fields and
complete range-query hits. `points_writer_routing.rs` compares schemas, stored IDs,
live bits, point multisets/bounds, tree counts and hits; callback checks preserve
lifecycle order while canonicalizing Java field-hash order and segment names.
Source reader acquisition remains native; this does not install the whole codec.
`GenPostingsWriterRouting` installs the actual reflected asserting postings
consumer around cached native Lucene104 per-field formats, with native readers.
Sorted/unsorted rich and zero-token sessions record append, delete, merge and
remerge; a larger corpus checks 127/128/129-document posting boundaries. Three
descriptor groups expose UTF-16 field ordering, segment-wide proximity files,
an entirely deleted group and null-reader stored-only sources. The TSV includes
input tokens, complete terms/statistics/postings/positions/offsets/payloads,
norms, field routing attributes and file-group presence. Per-consumer events
preserve write-before-validation and repeated-close order; Java's HashMap
cross-group execution order is canonicalized, and encoded file lengths remain
provenance.
`GenAssertingTermVectors` records document/field/term/position count assertions,
delegate failures and retries, inherited proximity and mapped merge callbacks,
reader lifecycles and real SimpleText bytes. The harness enables Java assertions
for each asserting generator.
`GenAssertingPoints` records visitor budgets, relation/bounds/order assertions,
reader statistics, thread and lifecycle checks, and real point writes/merges.
`GenCrankyStoredFields` covers every value overload, input consumption,
visitor merges and real Lucene90 triples in both compression modes. Partial
outputs also cover finish-count failure and retry, index-output creation and
close failures, automatic chunk flushing before unfinished close, and
metadata/data close-error precedence.
`GenCrankyTermVectors` covers nested proximity guards, mapped merges and
real SimpleText vectors, including payload and offset readback.
`GenCrankyPoints` records guarded and unguarded callback traces, delegate and
visitor failures, clone visits that bypass the wrapper, RNG continuation and
real Lucene90 one- and two-dimensional point trees with multiple leaves.
`GenCrankyPostings` records actual wrapper callbacks, inherited mapped merges,
delegate failures and RNG tails, with real Lucene104 postings and all output bytes.
Supplementary and private-use Unicode field names check Java UTF-16 field order
in the native reader, ordinary write and both mapped merge orders.
`GenCrankyDocValues` records the actual wrapper's five guarded add callbacks,
inherited merges, delegate identity, failures and RNG continuation. Real native
columns cover all five types, sparse and empty values, skip indexes, deleted-only
terms and ordinal remapping in sequential and sorted merges, with complete
`.dvm/.dvd/.dvs` files and readback manifests, including no-field consumer close.
`GenAssertingKnnVectors` records actual Java reader/writer assertions, deferred
merge callbacks, merge-reader lifecycle and AcceptDocs wrapping. A seeded sparse
float/byte HNSW segment supplies native files, vector values, graph adjacency and
filtered search scores and visits. Native float/byte probes record scorer failure,
zero-k short-circuiting and cost-before-bits callback/error order.
`GenAssertingPostings` records actual consumer validation after delegate write,
field/term ordering, flags, iterator reuse, lazy failures, producer statistics and
double-close behavior. Native ordinary and deleted sequential/sorted merges
include all seven Lucene104 files and complete readback manifests.
Rust tests are `cranky_*_fixtures.rs` and `asserting_*_fixtures.rs` under
`crates/lucene-test-framework/tests/`; they run without a JVM.
`GenAssertingDocValues` records all five prevalidation callbacks, producer
identity, positioned iterator constructors, skipper assertion precedence,
double-close errors and independent native merge handles. Native all-type
Lucene90 columns include complete dictionaries, skip entries and file bytes.
`GenAssertingDocValuesIterators` runs all five actual asserting leaf iterators
with scripted delegates and assertions enabled. Its 163 cases record every
callback and assertion/runtime/I/O outcome, including per-kind movement checks,
duplicate count getters and iterator state after failed assertions or callbacks.
The differential replay is `asserting_doc_values_iterator_fixtures.rs`.
`GenCheapBastard` records the codec's actual accessor identities and 100/200
postings block settings. Rich native postings, a default-block control and
deleted sequential/sorted merges compare all seven files, values and seeks.
`GenCrankyCodec` records all eleven actual codec factories, the ten fresh
fault-injection wrappers and unwrapped KNN delegation, name/display behavior,
factory failures and delegate identities. Seven seeds each interleave 384
operations across simultaneously held wrappers, checking shared RNG continuation
and guard/delegate error order; component bytes remain covered by their own
generators.
`GenAssertingCodec` observes all 64 suppression masks, inherited and duplicate
annotations, and construction outside randomized context. It records cached
format identities, per-field selector hooks, retained delegate callbacks and
failures, live display, default KNN settings, RNG continuation and thread checks.
These observations cover codec composition, without component file I/O.
`GenCompressingCodec` records the base and six concrete codecs' actual settings,
stable stored-field/term-vector formats, shared compression modes, inherited
factory callbacks and errors. Seven seeded streams interleave five random
construction cases, preserving invalid block shifts, validation order and
RNG tails. These configuration fixtures do not encode compressed files.
`GenRandomCodec` observes actual constructor state and retained candidate
instances in four nightly/multiplier JVM configurations. It records filtering,
shuffling, format settings, UTF-16 field selection, cached identity, RNG tails,
signed-absolute-value errors and insertion-before-assert cache boundaries.
The fixtures cover constructor/routing state, without component dispatch or I/O.
`GenBulkScorerWrapper` drives the actual `BulkScorerWrapperScorer` through
synthetic refill/advance/error traces and real indexed MatchAll/constant-term
bulk scorers. It records document cursors, raw score bits, shared iterator state
and retry behavior after partial collection in `bulk_scorer_wrapper.tsv`.
`GenBlockScoreQueryWrapper` records real wrapper iteration, shallow block
boundaries, max-score bits, no-score bypasses, query delegation and invalid
block-length behavior in `block_score_query_wrapper.tsv`.
`GenScorerIndexSearcher` exercises actual scorer-only search and disabling-query
wrappers over three committed leaves with deletions. It records BM25/Boolean
scores, score modes, top hits/paging, counts, managers/slices and timeouts.
Supplier traps check that specialized bulk scoring and top-level notifications
are bypassed. Its `scorer_index_searcher.tsv` also records Java's null-supplier
failure for an absent term; Rust deliberately returns an empty scorer result.
`GenCorruptUnknownFiles` runs actual `MockDirectoryWrapper.corruptUnknownFiles`
with a recording `corruptFiles` override. It checks unknown-file selection over
all retained commits, Java's codec filename pattern, UTF-16 commit-generation
aliases, missing or corrupt segment-info files, checksum-valid deletion,
version and `maxDoc` corruption, filename normalization, and zero callback
invocations after scan errors. The generator reads the Java-produced
`data/merge_policies/commits_index` and SimpleText flush/merged corpora, checks
all-commit unions and missing/corrupt live-doc positive controls, and writes
`testframework/data/corrupt_unknown_files.tsv`; the Rust replay is
`corrupt_unknown_files_fixtures.rs`. Rust exposes the override as
`corrupt_unknown_files_with` and requires a quiescent directory because
it does not hold Java's synchronized monitor across the scan and corruption.

`scripts/gen-test-framework-fixtures.sh --only <GenName>` compiles the selected
generator and its Java source dependencies into a fresh temporary directory.
Repeated `--only` options select several generators. `--check` compiles every
Java source, executes every generator and compares the complete fixture set.

`GenNoUnreferencedFilesOnClose` records actual mock-directory close calls with
Java assertions enabled: both writer passes, retained-commit pruning, exact
file sets and document counts, first-pass added/removed files, disabled random
fault rates, held locks, leaked inputs, injected I/O failures, corrupt metadata
and live docs, parent/soft-delete configuration errors, field metadata failures
before deletion, combined crash/check flags, and binary/SimpleText indexes.
Its `no_unreferenced_files_on_close.tsv` replay uses a tracing delegate to
compare each writer phase. Java delegate close calls are recorded separately:
Rust directories release their resources when their owners drop.
Independently armed rollback and close-without-commit probes check that refresh
listing failures propagate, preserve committed files and release writer locks.
`GenAssertingImpacts` invokes the actual asserting reader impacts wrapper with
assertions enabled. Its `asserting_impacts.tsv` records 56 scenarios and 202
operations: shallow targets, inherited postings/positions/offsets/payloads,
delegate I/O failures, signed diagnostics, unsigned norms, equal level bounds,
and the pinned checker's first-pair and single-step cross-level comparisons.
`asserting_impacts_fixtures.rs` compares results, errors, delegate callback
order and raw cursor state after every operation. Java borrowed-view lifetime
checks are replaced by Rust owned snapshots; invalid metadata panics because
Rust's impacts getter is infallible.
`GenConfigurableM` records default and explicit connectivity settings, inherited
accessor identities and failures, and native float/byte dense, sparse and empty
fields. Four segments combine M=128/4 with sparse counts 647/648 at the tiny-graph
boundary; dense fields contain twice those counts. Fixed construction seeds
produce complete `.vec/.vemf/.vex/.vem` files, graph adjacency, search scores and
visits, plus wrong-segment-ID rejection.
`GenShapeTestUtil` runs Lucene's actual eight XY shape helpers with assertions
enabled and `java.util.Random` explicitly installed in randomizedtesting's
context. Separate JVMs set nightly false/true; 128 seeds per operation produce
16,384 calls with raw float bits and RNG continuation. Scripted draws cover all
47 biased-float selections across eight seeds. Regular polygons cover 126
side-count/input combinations, including signed zero, invalid counts, NaN and
infinity; 210 slow-containment cases cover boundaries, exterior points, NaN and
holes-first rejection. The five `shape_test_util_*.tsv` files live under
`fixtures/testframework/data/`; `shape_test_util_fixtures.rs` and module unit
tests compare them without a JVM.
`GenGeoContainsSlowly` records actual geographic polygon containment results
for 8,009 raw-double queries across 16 polygons: concave and reversed rings,
repeated vertices, geographic extrema, thin and subnormal geometry, one-ULP
boundary neighbors, NaN/infinity inputs and exact holes-first refusals.
`geo_contains_slowly.tsv` is replayed by `geo_contains_slowly_fixtures.rs`.
`GenBaseXYPoint` runs six inherited point-array generators through four capture
hooks, preserving Java's callback and RNG order without constructing an index.
Twenty seeds, including signed-long extremes, run in separate nightly false/true
JVMs. Default coordinate/box/polygon/geometry hooks and rectangle-containment and
Cartesian-distance oracles include raw float/double bits, missing coordinates,
NaN, infinities and signed zero. The five `base_xy_point_*.tsv` files describe
this bounded generator/oracle surface; they do not exercise the full indexing
and query-verification suites.

`GenFstTesterLists` runs Java's actual FST tester over scalar and expanded list
outputs in both input modes, including invalid inputs, complete saved bytes,
enumeration, compiler counts and RNG continuation. Its harness fixes
`tests.multiplier=1` and enables assertions; Rust compares
`fst_tester_lists_fixtures.rs` without a JVM.

`GenRegexp.java` is the odd one out among the generators: it writes no index at
all. It runs real `RegExp` + `Operations.determinize` + `ByteRunAutomaton` over a
pattern/term matrix and records the accept/reject decision as two plain text
files (`regexp/terms.txt`, `regexp/cases.tsv`), which is what
`crates/lucene-codecs/tests/regexp_fixtures.rs` compares this port against. Lucene's regexp grammar is not PCRE, and the failure
mode a fixture has to catch there is not "fails to parse" but "parses and
quietly means something else". `GenRandomPatterns.java` adds random regular
expressions (syntax flags, case insensitivity, malformed ones with their
messages) and wildcards over terms of any bytes (`regexp/random.tsv`); a seed,
pattern count and term count on its command line search wider.

`GenCodecsSharedTermsMerge.java` writes `codecs_sharedterms_merge/`: three
independent shared-terms source segments and their actual Java merge, for
unsorted and index-sorted cases. Field numbers differ across sources; deletes
remove individual documents and an entire field. Stored IDs independently
derive `docmaps.tsv`; the merged reader supplies statistics, mapped norms,
and postings dumps. `codecs_sharedterms_merge_fixtures.rs` checks all six Rust
output files against Java. `scripts/bench-micro.sh --bench stmerge` measures
the specialized merge over the unsorted source bytes in both languages.

`GenSimpleTextDirectoryReader.java` opens the existing flush and compound
merge indexes from `GenCodecsSimpleTextCodec.java` without rewriting them.
`simpletext_directory_reader/{flush,merged}/segments.tsv` lists their leaf
segments. `terms.SEG.tsv` records field statistics, every term and posting,
positions/offsets/payloads and seek probes. `values.SEG.tsv` records each
field's current doc-values generation, iterator cost, dictionary and values,
norms and skip intervals through Java's `SegmentReader` (including deleted documents).
`simpletext_directory_reader_fixtures.rs` checks the Rust generic reader's
statistics, seeks and postings, all five doc-values types and norms, and
`nextDoc`, `advance` and `advanceExact` against those Java expectations.
`scores.SEG.tsv` records reader-wide collection/term statistics and BM25/Classic
score bits for every posting, using its codec norm (or 1 for omitted norms).
The scoring test checks full norm longs, scalar and batch BM25, and Classic
against these Java scores.
`exists.SEG.tsv` records Java `FieldExistsQuery`'s count shortcut (`-1` means
scan), raw scorer documents, live documents, reader-wide match-all rewrite
and unsupported fields. `simpletext_field_exists/{clean,deleted}` adds real
indexes with point/term count proxies, fields combining norms or vectors with
doc values, and norms for empty token streams. The reader fixture test checks
source priority, all three sources, five doc-values
types, deletions, generation routing, counts and rewrite decisions.
The focused index also combines DOCS-only postings with vectors on one field.
`clean/vector-corruption.pst` has a malformed document number and a valid
checksum; `vector-corruption.tsv` records Java's successful vector count and
rewrite plus its rejected terms lookup, proving unselected postings stay lazy.

`GenSimpleTextPhraseScorer.java` records native Java phrase scorers in
`simpletext_phrase_scorer/{codec,postings,deep}/{flush,merged}`. The first two
families open existing indexes; `deep` writes 768 documents and asserts that
every leaf exposes all four native impacts levels. `phrases.SEG.tsv` records
query terms and positions, reader-wide statistics, BM25/Classic score bits,
three score modes, boosts, exact/sloppy/repeated/overlapping/gapped phrases,
missing fields/terms and fields without positions. `bound` rows record
`advanceShallow` and `getMaxScore`; `threshold`/`competitive` rows record
iteration after publishing a minimum score. These are raw leaf scorer
documents, including deleted documents. The fixtures drive
`native_phrases_match_java_documents_scores_bounds_and_competitive_iteration`,
including reversed terms at equal positions and distinct skip boundaries.
General reader-wide SimpleText query routing remains incomplete.

`GenSimpleTextIndexSort.java` writes `simpletext_index_sort/`: 184 real
`SimpleTextSegmentInfoFormat` files, read back by Java before publication.
They cover all four sort providers, both directions, all numeric types,
absent and explicit missing values (signed zeros, extrema, infinities and
NaNs), every sorted-numeric and sorted-set selector, and a four-provider
priority-ordered sort, plus prerelease segment and minimum versions. Field
names include a newline, backslash and non-ASCII text. `cases.tsv` records
IDs, Java's sort descriptions as hex UTF-8, and both version strings.
`simpletext_index_sort_fixtures.rs` checks typed decoding and byte-identical
rewrites; unit tests reject malformed/trailing provider bytes, wrong IDs,
truncation and invalid file names. An observed negative case
exposed decimal rendering of an extreme float where Java writes scientific
notation; the shared Java-compatible formatter fixes it.

`GenCodecsSharedTermsMergeBlocks.java` writes
`codecs_sharedterms_merge_blocks/` through the same Java merge session. Each
source's positional `common` term has 720 occurrences (two full 256-position
blocks and a 208-position tail), with documents spanning block boundaries and
live/deleted documents in both the full blocks and the tail. The `gonepos`
field has 288 occurrences per source, all deleted. The Rust differential test
checks these preconditions from the actual source postings and document maps,
then compares all six Java merge files for sorted and unsorted cases. The
full-block precondition was observed to fail on the 240-occurrence original
fixture before these cases were generated.

`data/` is checked in so `cargo test` works without Java installed; regenerate
and re-commit whenever the pinned Lucene version changes. Note that "checked in"
is not the same as "reproducible" — see below.

### Checking the committed fixtures

```sh
scripts/gen-fixtures.sh --check
```

Verifies that `data/` is still what Lucene 10.5.0 actually produces, without
touching the tree. It cannot simply diff everything: Lucene stamps a random
segment ID (`StringHelper.randomId()`) into every index header, so 629 of the
675 generated files differ on every run **by design**. So it runs five checks:

1. generates twice, and calls a file *deterministic* only if the two runs agree;
2. asserts the 46 deterministic files match the committed bytes exactly — this
   is what catches a hand-edit;
3. compares the full file tree, so a generator that silently stops emitting a
   file is caught even where the bytes cannot be compared;
4. compares every manifest's **key set** against a full generate-then-append
   run. `blocktree_index/manifest.properties` is itself non-deterministic, so
   check 2 is blind to it — a tree regenerated with the `Gen*` programs alone
   loses 229 keys there and passes every byte comparison. This check names the
   dropped keys.
5. re-derives every index's segment ID and diffs it against the committed
   `segment-ids.txt`. This is the only check that can see an index having been
   *regenerated*: fresh bytes are indistinguishable from correct bytes, same
   generator, same Lucene, only a new `randomId()`.

`segment-ids.txt` is produced by `scripts/fixture-segment-ids.py` (which parses
the id straight out of each `.si`/`segments_N` `CodecUtil.writeIndexHeader`
prologue) and is refreshed automatically by any write-mode run into `data/`.
It matters beyond `--check`: `crates/lucene-ffi/src/segment.rs` hardcodes the
committed `blocktree_index` segment ID, so a regeneration breaks those tests,
and the baseline is where that coupling is now written down.

CI runs `--check` on every change (`.github/workflows/ci.yml`, job `fixtures`).

`data/bwc/` is not any generator's here: `scripts/gen-bwc-fixtures.sh` writes
it with each old release's own jar, so the tree comparison above skips it.
`scripts/gen-bwc-fixtures.sh --check` covers it instead (re-reads every
committed version with 10.5.0 + backward-codecs and byte-compares
`expected.txt`), and its segment ids are in `segment-ids.txt` like every other
index. CI runs both.

Every fixture `java` runs with `-Dlucene.useScalarFMA=true
-Dlucene.useVectorFMA=true` (`LUCENE_FIXTURE_JVM_OPTS` in
`scripts/lib-lucene-jars.sh`). Lucene decides whether its float vector kernels
fuse multiply-add from a CPU heuristic (`Constants.HAS_FAST_SCALAR_FMA`: on for
Intel and arm64 Linux, off for most AMD), so without the pin a vector score's
last bits depend on the machine -- `extended_*_index/searches.tsv` regenerated
byte for byte locally and differed on an AMD CI runner.

## Verifying the write path (reverse direction)

Every generator above is Java-writes-Rust-reads. The write path
needs the opposite: Rust writes real bytes, and a Java program confirms real Lucene
can open and read them back. `VerifyStoredFields.java`, `VerifyFieldInfos.java`,
`VerifySegmentInfo.java`, `VerifySegmentInfos.java`, `VerifyPoints.java`,
`VerifyTermVectors.java`, `VerifyDocValues.java`,
`VerifySparseNumericDocValues.java`, `VerifyNorms.java`,
`VerifyLiveDocs.java`, `VerifyCompoundFormat.java`, `VerifyFst.java`,
`VerifyVectors.java`, `VerifyFullSegment.java`, `VerifyMergedSegment.java`,
`VerifyVectorSegment.java`, `VerifyBlockSegment.java`,
`VerifyDocValuesUpdates.java`, `VerifySortedSegment.java` (used twice -- once
over a flushed segment and once over a merged one),
`VerifyPositionsSegment.java` and `VerifyMergedMetadata.java` are these
verifiers so far:

```sh
scripts/verify-write-path.sh
```

That runs all 23 Rust `write_*_fixture` examples into a temp directory and
checks each with its verifier, resolving the Lucene jars the same way
`gen-fixtures.sh` does. Pass `--keep` to retain the generated fixtures for
inspection. CI runs it on every change (`.github/workflows/ci.yml`, job
`write-path`).

**One case reads a committed fixture rather than writing everything itself.**
`write_merged_metadata_fixture` copies `fixtures/data/merge_metadata/` (three
segments a real `IndexWriter` wrote, whose `.si` files were then rewritten
through the codec with differing `minVersion`s) into its output directory and
merges them. It has to: the two facts it checks -- `SegmentMerger`'s
`minVersion` fold and `IndexWriter.mergeMiddle`'s `hasBlocks` disjunction --
are only observable when the sources disagree with the merging writer, which
segments this port wrote itself never do. Regenerate its sources with
`scripts/gen-fixtures.sh --only GenMergeMetadata`.

`VerifyStoredFields.java` opens each `.fdt`/`.fdx`/`.fdm` triple directly through
`Lucene90StoredFieldsFormat.fieldsReader`, using a hand-built `SegmentInfo`/
`FieldInfos` rather than also requiring Rust to write `.si`/`.fnm` -- this keeps
each write-path slice scoped to exactly the one format it's verifying, the same
way the read-path fixtures below call one codec-level `open`/`document` directly
rather than going through a full `IndexReader`. The Rust example writes **two**
segments: `_0` via `stored_fields::write_best_speed` (LZ4, `Mode.BEST_SPEED`)
and `_1` via `stored_fields::write_best_compression` (DEFLATE,
`Mode.BEST_COMPRESSION`, with one field repeating a phrase ~2000 times so the
dictionary + multi-sub-block DEFLATE framing is actually exercised, not just a
single trivial unit) -- the manifest's `segments=_0,_1` key and per-segment
`<seg>.mode` attribute let one verifier loop over both. `VerifyFieldInfos.java` follows
the same pattern for `.fnm`: it opens the file directly through
`Lucene94FieldInfosFormat.read` with a hand-built `SegmentInfo` (no `.si` writer
needed), then checks every field's properties against `manifest.properties`.
`VerifySegmentInfo.java` verifies the `.si` format itself: since `.si` *is* the
`SegmentInfo` serialization, no hand-built `SegmentInfo` is needed -- it opens
each `<name>.si` written by
`crates/lucene-index/examples/write_segment_info_fixture.rs` directly through
`Lucene99SegmentInfoFormat.read` and checks version, minVersion, doc count,
compound-file flag, diagnostics, files, and attributes against that segment's
`<name>.manifest.properties`.

`VerifySegmentInfos.java` is the first verifier in this reverse direction that
does *not* touch any codec class directly: it opens the whole fixture written
by `crates/lucene-index/examples/write_segment_infos_fixture.rs` (a complete
single-segment index -- `.fdt`/`.fdx`/`.fdm` + `.fnm` + `.si` + `segments_N`)
via real, high-level `DirectoryReader.open(FSDirectory.open(path))`, then
checks doc count and stored field values through ordinary
`IndexReader`/`StoredFields` calls, the way a real application reads an
index. Succeeding here is the actual milestone this slice was building
toward: proof that a Rust-written index is openable by unmodified Lucene
application code, not just by hand-built codec-level access. The fixture's
fields are deliberately stored-only (no postings/doc values/term
vectors/points/vectors), since this port has no write path yet for any of
the other per-field formats. The same verifier, unmodified, also checks
`crates/lucene-index/examples/write_multi_segment_commit_fixture.rs`'s
output -- a *real* multi-segment commit (two independently-flushed segments,
`_0` and `_1`, described by one `segments_N`, built via
`lucene_index::segment_writer::flush_stored_only_segment` called twice) --
because `VerifySegmentInfos.java` only ever reads `manifest.properties` and
calls `DirectoryReader.open` + `StoredFields.document(docId)` across the
whole reader, with no assumption about how many segments back it. Passing
here is proof that real Lucene's `DirectoryReader` federates two
Rust-written segments into one coherent 5-doc space.

those formats -- `SegmentCoreReaders` only opens a postings `FieldsProducer`
when `FieldInfos.hasPostings()` is true, so a segment with zero indexed
fields needs none of those files to exist. See `docs/parity.md`'s
`SegmentInfos.write` row for what a fully-indexed segment would still need.

`VerifyPoints.java` verifies `points::write` (`crates/lucene-codecs/src/points.rs`),
one dimension (`LongPoint`-style), any number of leaves: it opens **two**
`.kdm`/`.kdi`/`.kdd` triples (`_0`, single-leaf; `_1`, `maxPointsInLeafNode = 8`
forcing a multi-level packed-index tree) directly through
`Lucene90PointsFormat.fieldsReader` with a hand-built `SegmentInfo`/`FieldInfos`
(no `.si`/`.fnm` writer needed, same division of labor as
`VerifyStoredFields.java`), then uses real `PointValues.intersect` with an
always-`CELL_CROSSES_QUERY` visitor (the same technique `GenPoints.java` uses
on the read side) to force a full decode of every point and diff `(docID,
value)` pairs against `manifest.properties` for both segments. Multi-dimension
points are out of scope for this writer -- see `docs/parity.md`'s
points/BKD-tree row.

`VerifyTermVectors.java` verifies `term_vectors::write_best_speed`
(`crates/lucene-codecs/src/term_vectors.rs`), scoped to positions only (no
offsets/payloads/prefix-sharing, single chunk): it opens the `.tvd`/`.tvx`/
`.tvm` triple directly through `Lucene90TermVectorsFormat.vectorsReader` with a
hand-built `SegmentInfo`/`FieldInfos`, then checks every doc's term
text/freq/positions via real `Terms`/`TermsEnum`/`PostingsEnum` against
`manifest.properties` (same technique `GenTermVectors.java` uses on the read
side). The Rust example writes **two** segments, `_0` and `_1`: `_0` is the
primary multi-field-number fixture, and `_1` is a regression case where every
field across every doc has `field_number == 0` -- a review pass before this
writer's commit caught that a chunk shaped that way previously encoded
`bits_per_field_num` as 0, which this port's own (more permissive) reader
tolerates but real Lucene's reader does not (it unconditionally indexes
`packedBulkOps[bitsPerValue - 1]`, throwing `ArrayIndexOutOfBoundsException`
on a 0-bit width) -- `_0` alone can never exercise this since it always mixes
field numbers 0 and 1. Also worth naming since it's easy to miss: the `.tvm`
meta stream's `packedIntsVersion` field must be written as `2`
(`PackedInts.VERSION_CURRENT`/`VERSION_MONOTONIC_WITHOUT_ZIGZAG`) -- this
port's own reader never validates that field, but real Lucene's
`BlockPackedReaderIterator` does, so a wrong or placeholder value there would
pass every purely-Rust round-trip test while still failing to open in real
Lucene.

`VerifyDocValues.java` verifies all five of this port's dense, single-field
doc-values writers in `crates/lucene-codecs/src/doc_values.rs`:
`write_single_dense_numeric_field`, `write_single_dense_binary_field`,
`write_single_dense_sorted_numeric_field`, `write_single_dense_sorted_field`,
and `write_single_dense_sorted_set_field`. Each is scoped to exactly one
shape: dense (every doc has a value, or for the multi-valued types, at least
one), plain delta-compressed encoding for the numeric-shaped parts (no
table/GCD compression, no sparse `IndexedDISI`, no varying-bpv blocks). It
opens each `.dvm`/`.dvd`/`.dvs` triple directly through real
`Lucene90DocValuesFormat.fieldsProducer` with a hand-built
`SegmentInfo`/`FieldInfos` (same division of labor as `VerifyPoints.java`),
reading a `<segment>.type` manifest key to pick the matching
production-facing read API -- `NumericDocValues`, `BinaryDocValues`,
`SortedNumericDocValues`, `SortedDocValues`, or `SortedSetDocValues`, never a
codec-internal decode -- and diffs every doc's value(s) against
`manifest.properties`. `.dvs` (the per-field doc-values skip index file) is
always header+footer only in this slice's scope, but still must exist and
pass its own header/footer check: `Lucene90DocValuesProducer`'s constructor
unconditionally opens `.dvs` once the format version is `>=
VERSION_SKIPPER_SEPARATE_FILE`, which this port's `VERSION_CURRENT` always
is, regardless of whether any field actually has a skip index. Sparse
fields, GCD/table compression, the varying-bits-per-value block split,
per-field doc-values skip indexes, and multiple fields in one triple are all
out of scope for these writers -- see `docs/parity.md`'s doc-values row.

The Rust example writes **ten** segments. NUMERIC: `_0` (mixed
small/large/negative values, `min <= 0` throughout), `_1` (every value has
`min > 0` where `unsignedBitsRequired(max) == unsignedBitsRequired(max-min)`,
forcing the min-shift-drop optimization -- `_0` never has `min > 0`, so it
can't reach this branch), and `_2` (all-equal values, forcing the
`bitsPerValue == 0` constant encoding). BINARY: `_3` (every value the same
length, direct `ordinal * length` addressing) and `_4` (varying lengths
including an empty value, the `DirectMonotonicReader` address-block path).
SORTED_NUMERIC: `_5` (every doc exactly one value, the case where real
Lucene collapses the address array away entirely since `numDocsWithField ==
numeric.numValues`) and `_6` (1-3 values per doc, forcing the real
address-range array). SORTED: `_7` (five docs with repeated values over a
3-term dictionary, exercising the ordinal decode and the terms-dict decode
together). SORTED_SET: `_8` (every doc exactly one distinct value, the
`multiValued = false` collapse to the same shape SORTED uses) and `_9` (1-2
distinct values per doc sharing a dictionary, including a doc whose raw
values repeat and dedup down to one ordinal). All ten verify against real
Lucene. **Scope note**: `_7`'s and `_8`/`_9`'s dictionaries are deliberately
small (3 terms), so this fixture only exercises `write_terms_dict`'s
single-64-term-block path -- it does not force real Lucene to open a
multi-LZ4-block/multi-1024-ordinal-reverse-index-sample dictionary this
port wrote; that boundary is covered only by unit tests against this
port's own reader (see `docs/parity.md`'s doc-values row).

`VerifySparseNumericDocValues.java` verifies
`write_single_sparse_numeric_field` (`crates/lucene-codecs/src/doc_values.rs`),
which had previously only been checked against this port's own reader
(`write_single_sparse_numeric_field_round_trips_through_own_reader`'s unit
test in that file) -- never against real Lucene. It opens the
`.dvm`/`.dvd`/`.dvs` triple written by
`crates/lucene-codecs/examples/write_sparse_numeric_doc_values_fixture.rs`
directly through real `Lucene90DocValuesFormat.fieldsProducer`, with a
hand-built `SegmentInfo`/`FieldInfos` (same division of labor as
`VerifyDocValues.java`). Unlike the dense verifier, it does not just walk
present docs via `nextDoc()` -- it calls real `NumericDocValues.advanceExact`
for every doc id from `0` to `max_doc - 1`, confirming docs with a value
return `true` and the correct value via `longValue()`, and docs without a
value correctly report `false`, which is the property that actually matters
for a sparse field's `IndexedDISI`-backed presence check. The Rust example
writes two segments: `_0` (20 docs, missing values interspersed throughout --
not just trailing) and `_1` (200,000 docs, 1 of every 3 present, forcing
`IndexedDISI`'s DENSE-bitset per-block shape, the same shape the pure-Rust
unit test already covers, now also checked against real Lucene). Both passed
on the first run.

`VerifyNorms.java` verifies `norms::write_single_dense_field`
(`crates/lucene-codecs/src/norms.rs`), scoped to exactly one shape: a single
norms field, dense (every doc has a value), at most 1 byte per doc (`bytesPerNorm
0` for the all-equal constant case, or `1` otherwise -- 2/4/8-byte widths, sparse
`IndexedDISI` fields, and multiple fields in one `.nvm`/`.nvd` pair are all out of
scope, see `docs/parity.md`'s norms row). It opens the pair directly through real
`Lucene90NormsFormat.normsProducer` with a hand-built `SegmentInfo`/`FieldInfos`
(same division of labor as `VerifyDocValues.java`), then iterates the field via
real `NumericDocValues.nextDoc`/`longValue` (the same API `NormsProducer.getNorms`
returns) and diffs every doc's value against `manifest.properties`. The Rust
example writes two segments: `_0` (varying small signed values, the real
`bytesPerNorm == 1` path) and `_1` (all-equal values, the `bytesPerNorm == 0`
constant path) -- following the doc-values write-side review's finding directly,
both branches are verified against real Lucene from the start rather than only
this port's own reader.

`VerifyCompoundFormat.java` verifies `compound_format::write`
(`crates/lucene-codecs/src/compound_format.rs`), which packs already-written
sub-files (each a complete standalone codec file: its own header/footer)
into a `.cfs`/`.cfe` pair. The Rust example packs four distinct sub-files --
a `.fnm` (`field_infos::write`) and a `.fdt`/`.fdx`/`.fdm` triple
(`stored_fields::write_best_speed`) -- so the entries table's offset/length
bookkeeping and the smallest-first packing order both get exercised, not
just a single-file passthrough. The Java verifier opens the pair through
real `Lucene90CompoundFormat.getCompoundReader` with a hand-built
`SegmentInfo`, confirms the sub-file list and lengths match, then goes a
step further than the other write-path verifiers: it re-decodes the packed
`.fnm` through real `Lucene94FieldInfosFormat` and the packed
`.fdt`/`.fdx`/`.fdm` through real `Lucene90StoredFieldsFormat`, both reading
*through* the compound reader rather than the raw sub-file bytes directly --
this is what would catch a byte-offset bug that still left the entries
table looking correct. See `docs/parity.md`'s compound-format row for what
Java's writer does beyond a bare concatenation (smallest-first ordering,
64-byte alignment, per-sub-file header/footer verification) and why this
port's simpler "validate then copy verbatim" approach is byte-identical to
it.

`VerifyFst.java` verifies `fst::build_fst`/`fst::write_fst`
(`crates/lucene-codecs/src/fst.rs`), the from-scratch, simplified FST
construction path that (unlike everything else in this list) has no real
`FSTCompiler` counterpart to fall back on for the write side. The Rust example
(`write_fst_fixture.rs`) builds the same 7-key set `GenFst.java` uses
(`app`/`apple`/`application`, `banana`/`band`/`bandana`, `z`) via `build_fst`
and writes the bytes with `write_fst`, and the Java verifier opens the result
through real `FST.read(Path, ByteSequenceOutputs)` and looks up all 7 present
and 8 deliberately-absent keys via real `Util.get(FST, BytesRef)`. A second,
larger fixture (`large/`, 200 keys forcing multi-byte `vlong` node-address
targets -- the same shape `build_fst_many_keys_forces_multi_byte_vlong_targets`
self-round-trips in `fst.rs`'s own unit tests, never previously checked
against a real Lucene reader) is written and verified the same way. This is
the reverse of `GenFst.java`/`fst_fixtures.rs` (which is Java-writes/Rust-reads):
here Rust writes and real Lucene reads. Both fixtures passed on the first run
(`VerifyFst OK (<dir>): 7 present keys resolved, 8 absent keys rejected` and
`VerifyFst OK (large): 200 present keys resolved, 3 absent keys rejected`), a
genuine, non-obvious result worth stating plainly: `build_fst`'s simplified
construction skips real `FSTCompiler`'s suffix sharing/minimization, output
pushing, and fixed-length-arc node compaction, so it was not a given that real
Lucene's reader -- written against `FSTCompiler`'s actual output shapes --
would accept a non-minimal, always-list-encoded, always-explicit-`vlong`-
target FST without complaint. It does: nothing in `FST.java`'s read path
(`readArc`, `findTargetArc`, `seekToNextNode`) assumes minimality or
fixed-length arcs are present, only that whichever encoding a node actually
uses is self-consistent, so a structurally simpler but format-valid FST is
read identically to one `FSTCompiler` would have produced. See
`docs/parity.md`'s FST row for the full detail.

`VerifyVectors.java` verifies `vectors::write_flat_vectors` and
`hnsw_vectors::write_hnsw_vectors` (`crates/lucene-codecs/src/vectors.rs`,
`hnsw.rs`, `hnsw_vectors.rs`) -- the `.vec`/`.vemf` flat store *and* the
`.vem`/`.vex` HNSW graph. The Rust example (`write_vectors_fixture.rs`) writes
four fields covering the dense, sparse, BYTE and no-graph cases, and Lucene
opens all four through its own `Lucene99HnswVectorsFormat` with a hand-built
`SegmentInfo`/`FieldInfos` (same division of labour as `VerifyPoints.java`).

Four things are checked, because a vector segment can be wrong in four
independent ways: every ordinal's components (an order-sensitive hash over raw
float bits, so float summation order cannot hide a difference); every
ordinal's document id (where a mis-written `IndexedDISI` bitset or
`DirectMonotonicWriter` block shows up); the graph's level count, entry node,
max conn and a per-level arc hash (which is what proves the `.vex` node offsets
and group-varint neighbour deltas are what *Lucene* expects, not merely what
this port's own reader expects); and finally a real `TopKnnCollector` search
over the Rust-built graph, whose recall against the exact top-k must clear a
floor. That last one is the only check a graph which decodes cleanly but is
*built* wrong will fail -- it passes all three structural checks. Observed:
recall@10 of 0.91-1.00 across the four fields.

`VerifyDocValuesUpdates.java` verifies the doc-values **field update** path --
`IndexWriter.updateNumericDocValue`/`updateBinaryDocValue`, written by
`crates/lucene-index/src/field_updates.rs`. Unlike the codec-level verifiers
above it opens two whole Rust-written indices through `DirectoryReader`, because
what has to be right is not one file but four things agreeing: the
generation-suffixed `.dvm`/`.dvd`/`.dvs` (the updated field's whole rewritten
column), the `FieldInfos` generation recording that field's
`FieldInfo.docValuesGen`, and `segments_N`'s `docValuesGen` +
`dvUpdatesFiles`. Every way of getting one of them wrong -- a suffix that
disagrees between the file name and the file's own index header, a
`fieldInfosGen` written but not recorded, a `dvUpdatesFiles` entry that
accumulates instead of replacing, a merged column that dropped the documents
the update did not touch -- reads back fine through this port's own reader.

So the verifier reads *every* document's value back and compares it to the
value the last update round set (the numeric index is updated three times, so a
generation is itself read back as the base of the next one), asserts the
superseded generations were reclaimed from the directory, and runs `CheckIndex`
at `MIN_LEVEL_FOR_SLOW_CHECKS`. Before this existed, an index carrying a
doc-values update used a delta format of this port's own invention and could
not be opened by real Lucene at all -- and no verifier case wrote one, so
nothing said so.

`VerifySortedSegment.java` verifies the **index-sorted flush** --
`IndexWriter::set_index_sort`, written by
`crates/lucene-index/src/index_writer.rs`. An index sort is unlike every other
property checked here, because violating it leaves every file *valid*: correct
checksums, in-range doc ids, a decodable term dictionary. Only the association
between the files is wrong. So the verifier re-derives the expected
permutation itself, with its own comparator, from the fixture's generator
functions, and then checks -- per doc id -- the stored `id`, both NUMERIC
doc-values columns (including `rank`'s *absence* on the documents that have
none), the postings term unique to that document, the norm, and every
component of the vector, plus `LeafMetaData.sort()` tier for tier and a real
`KnnFloatVectorQuery` over the Rust-built graph. Then `CheckIndex` at
`MIN_LEVEL_FOR_SLOW_CHECKS`, which runs Lucene's own `testSort`.

Two negative controls were run by hand while it was written, and both are the
reason it asserts on the association rather than on `CheckIndex` alone: a
flush that permutes the documents but *not* the vectors attaches every vector
to the wrong document and is **`CheckIndex`-clean**, and a missing-value
comparator that disagrees with the sort it wrote fails Lucene's `testSort`
outright.

## Generators

- `GenPrimitives.java` — vint/vlong/zlong/group-varint wire encodings.
- `GenCodecUtil.java` — codec header/index-header/footer framing (magic, version,
  object id, suffix, CRC-32 footer), plus a corrupted-checksum fixture.
- `GenSegmentInfo.java` — real `.si` files (`Lucene99SegmentInfoFormat`) written via
  the actual codec, with and without a `minVersion`, round-tripped through Java
  Lucene before being shipped as a fixture.
- `GenSegmentInfos.java` — a real two-commit `IndexWriter` session (`segments_index/`
  subdirectory: full index dir + `segments_2.raw` copy + manifest), exercising real
  segment names/generations/counters/user-data rather than hand-built bytes.
- `GenMergeMetadata.java` — three segments (`merge_metadata/` subdirectory)
  written by a real `IndexWriter` under `NoMergePolicy`, then given **differing
  `minVersion`s** (10.2.0, 10.0.0, 10.1.0 — oldest in the middle) by rewriting
  each `.si` through `codec.segmentInfoFormat().write` with everything else
  carried across unchanged. `hasBlocks` is not synthesised: segment `_1` is
  built with `addDocuments`, which is what makes Lucene set it. This is the
  only fixture whose *sources* exist so a **merge** can be checked: it feeds
  `write_merged_metadata_fixture` (see "Verifying the write path" above), which
  merges the three through this port and lets real Lucene read the merged
  `minVersion`/`hasBlocks` back off `LeafMetaData`. A merge of segments this
  port wrote itself cannot see either field, because they would agree with the
  merging writer's own version by construction.
- `GenLiveDocs.java` — a real single-segment `IndexWriter` session with 2 of 5 docs
  deleted by term after the first commit (`live_docs_index/` subdirectory:
  `NoMergePolicy` keeps the segment from being merged away, so the fixture's `.liv`
  file is a real post-deletion commit, not hand-built bits).
- `GenMultiSegmentScoring.java` — the only genuinely **two-segment** scoring
  fixture in this tree (`multi_segment_scoring_index/`): `NoMergePolicy` plus a
  `commit()` between two deliberately lopsided batches, so segment 0 holds four
  1–3-term documents and segment 1 four 40-term ones. Their own `avgdl` values
  are 1.75 and 40.0 against a reader-wide 20.875, and `fox` has `docFreq`
  1-of-4 in one leaf and 3-of-4 in the other. That spread is the point: real
  Lucene's `IndexSearcher` computes `TermStats`/`FieldStats` once for the whole
  reader, so a port that derives either per leaf scores the same document
  differently — and every *other* scoring fixture here is one segment, where the
  two are the same number by construction and the divergence is invisible. The
  manifest records real `IndexSearcher` `TopDocs` as `Float.floatToIntBits` in
  **global** doc-id space, plus each leaf's counters and the reader-wide sums, so
  the Rust side can assert both the scores and the statistics they came from.
  Consumed by `crates/lucene-search/tests/multi_segment_scoring_fixtures.rs`
  (bit-for-bit, with a negative control asserting per-leaf `avgdl` does *not*
  reproduce them). The index bytes carry a random segment id and are therefore
  non-deterministic, but `manifest.properties` is byte-stable, so `--check`
  compares it.
- `GenMergePolicy.java` — cross-engine ground truth for the `TieredMergePolicy`
  port (`merge_policy/merge_policy.manifest.properties`). Emits **no index**: a
  merge policy is a pure function of segment *statistics*, so the fixture is a
  manifest of 33 `(config, segments, currently-merging set) -> chosen merge
  groups` scenarios decided by running real `findMerges`,
  `findForcedMerges(n)` and `findForcedDeletesMerges` over hand-built
  `SegmentInfos`. Sizes are real (one file per segment of exactly the requested
  byte length, in a `ByteBuffersDirectory`, so `SegmentCommitInfo.sizeInBytes()`
  and `MergePolicy.size()`'s deletion pro-rating are genuinely exercised) and
  every size converts to `setMaxMergedSegmentMB`/`setFloorSegmentMB`'s MB unit
  by dividing by 2^20, which is exact in binary floating point. Deterministic
  (fixed segment ids, no `IndexWriter`), so `--check` compares it byte for byte.
  Consumed by `crates/lucene-index/tests/merge_policy_fixtures.rs`, which
  asserts the identical grouping **in the identical order**.
- `GenFieldInfos.java` — a real two-doc `IndexWriter` session (`field_infos_index/`
  subdirectory) with fields of every notable shape (plain indexed, term vectors,
  numeric/sorted doc values, a point field, a KNN vector field) plus a
  soft-deletes field introduced via a genuine `updateDocValues` call after the
  first commit — this is the mechanism that makes the field live in a
  generation-suffixed `.fnm` file rather than the segment's original one, and
  the fixture exercises reading that generation correctly
  (`SegmentCommitInfo.getFieldInfosGen()` → base-36 suffix).
- `GenNorms.java` — a real single-segment `IndexWriter` session (`norms_index/`
  subdirectory) with a dense norms field ("body", every doc, deliberately
  varying token counts so values aren't all identical) and a sparse one
  ("sparse_body", present on only 3 of 5 docs — Lucene only picks the
  `IndexedDISI`-backed sparse encoding when a field is missing from some docs
  entirely, so that's what actually triggers it). Expected values come from
  reading them back through Lucene's own `NormsProducer`, not our own
  arithmetic on token counts.
- `GenDocValues.java` — a real single-segment `IndexWriter` session
  (`doc_values_index/` subdirectory) with numeric fields ("varying":
  arbitrary signed values, plain delta compression; "gcd": values sharing a
  large common divisor, GCD compression; "sparse": present on only 3 of 5
  docs, `IndexedDISI` path — same mechanism as `GenNorms.java`'s sparse
  field) and binary fields ("bin_fixed": every value the same length,
  direct addressing; "bin_var": varying lengths, `DirectMonotonicReader`
  address block; "bin_sparse": varying lengths + `IndexedDISI` together).
  Also dumps the segment's `.fnm` since parsing `.dvm` requires the field
  infos to check each field's doc-values-skip-index configuration.
  Expected values come from reading them back through Lucene's own
  `Lucene90DocValuesProducer.getNumeric`/`getBinary`, not our own
  arithmetic.
- `GenDocValuesUpdates.java` — a real single-segment `IndexWriter` session
  (`doc_values_updates_index/` subdirectory) whose doc-values are then
  **updated in place** across three rounds
  (`updateNumericDocValue`/`updateBinaryDocValue`). Lucene answers a
  doc-values update by rewriting the updated field's *whole column* into a
  new generation of ordinary `Lucene90DocValuesFormat` files
  (`_0_<base36 gen>_Lucene90_0.dvm/.dvd/.dvs`), plus a `FieldInfos`
  generation (`_0_<base36 gen>.fnm`) recording that field's
  `FieldInfo.docValuesGen`, plus `docValuesGen` and a per-field
  `dvUpdatesFiles` map in `segments_N`. Three doc-values fields, in the three
  states a reader has to tell apart: `val` (NUMERIC, updated twice — so an
  earlier generation is itself read back as the base of a later one, and the
  superseded generation's files are gone), `tag` (BINARY, updated once, at a
  *different* generation number than `val`), and `keep` (NUMERIC, never
  updated — still on the base column at generation -1, the case a reader gets
  wrong by resolving every field to `SegmentCommitInfo.docValuesGen`).
  Expected values are every document's value as Lucene's own
  `DirectoryReader` reads it back, so the Rust test asserts against Lucene's
  answers rather than a second derivation of the format.
- `GenSortedIndex.java` — a real **index-sorted** `IndexWriter` session
  (`sorted_index/` subdirectory) configured with
  `IndexWriterConfig.setIndexSort(new Sort(rank DESC missingValue=Long.MAX_VALUE,
  tie ASC missingValue=Long.MIN_VALUE))`, two commits force-merged into one
  segment. Two things it pins that nothing else does: the `.si`'s
  `numSortFields`/`SortFieldProvider` block for a sort a *real* `IndexWriter`
  chose (rather than one handed to `SegmentInfo` directly, which is what
  `GenSegmentInfo.genSorted` covers), and — more importantly — **what the sort
  means**. A missing value is an ordinary sentinel inside Lucene's comparator,
  so `reverse` applies to it too and the six documents with no `rank` are
  Lucene's *first* six under a missing-**last** descending sort. The manifest
  records the physical order Lucene produced plus both doc-values columns as a
  reader sees them, so `crates/lucene-index/tests/index_sort_fixtures.rs`
  checks this port's own comparator against Lucene's behaviour rather than
  against a reading of its source.
- `GenStringSortedIndex.java` — the **byte-keyed index sorts**
  (`string_sorted_index/`): eight `IndexWriter` sessions, each sorted by one
  of `SortField.Type.STRING`, `SortedSetSortField` (all four selectors) or
  `BinarySortField` with `reverse`, every missing-value form and a second
  tier, over the same 120 documents in three committed batches, then every
  seventh document deleted and the rest force-merged (`LogDocMergePolicy`,
  so segments merge in index order). The manifest holds the documents and
  the id order of every flushed segment and of the merged one; the merged
  index is kept. `crates/lucene-index/tests/string_index_sort_fixtures.rs`
  replays the documents through this port's writer and requires Lucene's
  order, and runs this port's `CheckIndex` over Java's segments.
- `GenCompoundFormat.java` — a real single-segment `IndexWriter` session
  (`compound_index/` subdirectory) with `useCompoundFile=true` forced on the
  writer config, so the segment's sub-files (`.fnm`, `.fdt`/`.fdx`/`.fdm`,
  `.dvd`/`.dvm`/`.dvs`, term dictionary files) get packed into one `.cfs`/
  `.cfe` pair instead of written loose. The manifest's sub-file list and
  lengths come from reading the pair back through Lucene's own
  `Lucene90CompoundFormat.getCompoundReader`, not re-derived from the raw
  bytes.
- `GenStoredFields.java` — a real single-segment `IndexWriter` session
  (`stored_fields_index/` subdirectory), `Mode.BEST_SPEED` (the default),
  with 6 documents each carrying one field of every stored-field type
  (string, binary, int, long, float, double) and a string field whose
  length grows per doc, so the chunk uses the bulk (`StoredFieldsInts`)
  multi-doc framing rather than the single-doc shortcut. Expected values
  come from a custom `StoredFieldVisitor` reading them back through
  Lucene's own `Lucene90CompressingStoredFieldsReader`, not our own
  arithmetic.
- `GenStoredFieldsBestCompression.java` — the same document shape as
  `GenStoredFields.java`, but forced onto `Lucene104Codec.Mode.
  BEST_COMPRESSION` (DEFLATE with a preset dictionary, `.fdt` data codec
  `Lucene90StoredFieldsHighData`) with one field repeating a long sentence
  so the DEFLATE dictionary + multi-sub-block decode path actually gets
  exercised, not just a trivial single unit. This fixture caught a real
  bug: DEFLATE's per-unit compressed-length vint sits immediately before
  its own compressed bytes, unlike LZ4's, which are all batched up front --
  getting that backwards (by over-generalizing from the already-working
  LZ4 code) produced a `MalformedVarint` against these real bytes, caught
  and fixed before commit.
- `GenSortedDocValues.java` — a real single-segment `IndexWriter` session
  (`sorted_dv_index/` subdirectory) with a single-valued SORTED field over
  5 docs with repeated values ("banana", "apple", "cherry", "apple",
  "banana"), so the terms dictionary has 3 unique alphabetically-ordered
  terms and the ordinal array has repeats — exercising the terms
  dictionary decode and the ordinal (NUMERIC-shaped) decode together.
  Expected ordinals and terms come from reading them back through
  Lucene's own `SortedDocValues.ordValue`/`lookupOrd`, not our own
  arithmetic.
- `GenMultiValuedDocValues.java` — a real single-segment `IndexWriter`
  session (`multi_valued_dv_index/` subdirectory) with a SORTED_NUMERIC
  field ("nums", 0-3 values/doc) and a SORTED_SET field ("tags", 0-2
  values/doc sharing a 3-term dictionary) across 5 docs, so some docs have
  zero values (the `IndexedDISI`-sparse path, since not every doc has the
  field at all) and others have more than one (the `DirectMonotonicReader`
  address-range path) — both exercised together. Expected values/ordinals
  come from reading them back through Lucene's own
  `SortedNumericDocValues`/`SortedSetDocValues`, not our own arithmetic.
- `GenTermVectors.java` — a real single-segment `IndexWriter` session
  (`term_vectors_index/` subdirectory) using a hand-built `TokenStream`
  (not a real analyzer) so every term's position, offset, and payload is
  known exactly: doc 0 has one field with a repeated term ("cat" twice,
  "car" once) and payloads on some occurrences but not others, exercising
  same-term multi-occurrence delta chains; doc 1 has two fields ("text",
  "title"), exercising the distinct-field-numbers array and multi-field
  bookkeeping; doc 2 has no term-vector field at all. Expected
  positions/offsets/payloads come from reading the segment back through
  Lucene's own `TermVectorsReader`/`TermsEnum`/`PostingsEnum`, not our own
  arithmetic. This fixture is what caught a real decode bug in the first
  version of the port: the LZ4 unit's term-suffix and payload bytes are
  interleaved **per document**, not laid out as two global regions — a
  hand-built single-doc unit test couldn't have caught it since a single
  document's own bytes are contiguous either way.
- `GenPoints.java` — a real single-segment `IndexWriter` session
  (`points_index/` subdirectory) with 2000 docs, a single-dimension
  `LongPoint` field ("val") on two-thirds of them (every third doc skips
  it), spread across a wide positive/negative range — enough points to
  force several leaves past the default 512-point-per-leaf threshold, and
  gaps so a leaf's doc ids aren't trivially continuous. Expected
  (docID, value) pairs come from `PointValues.intersect` with a visitor
  whose `compare` always returns `CELL_CROSSES_QUERY`, forcing Lucene's
  own reader to fully decode every point rather than taking a
  bounding-box shortcut, not our own arithmetic.

  Every doc also gets a second, 2-dimension `IntPoint` field ("multi"):
  dim0 is `i` run through an odd multiplicative hash (bijective mod 2^32,
  spreading doc ids across the full 32-bit range) and dim1 is `i % 4`
  (only 4 distinct values). That shape is deliberate: it's what makes
  real `BKDWriter`'s per-leaf `sortedDim` selection (lowest in-leaf
  cardinality wins) reliably pick dim1, not dim0, so every leaf is
  written with a nonzero `compressedDim` — exercising the leaf decoder's
  `compressed_dim * bytes_per_dim + ...` offset math at a real
  dimension index instead of only ever at 0 (which is all the
  single-dimension "val" field can produce). A naive sequential dim0
  (just `i`) doesn't work here: `BKDWriter`'s recursive range-narrowing
  squeezes such a narrow-range dimension's in-leaf cardinality down to
  1-2 distinct bytes, which ties or beats dim1's fixed cardinality and
  keeps `compressedDim` at 0 in every leaf — confirmed by instrumenting
  `read_leaf_block` with a temporary debug print, not just by reasoning
  about it. The generator mechanically double-checks this at generation
  time via `CompressedDimSpy.java` (see that file), which independently
  re-reads the raw per-leaf `compressedDim` byte straight out of the
  written `.kdd`/`.kdi` bytes without going through this port's own
  decoder, and fails the build if no leaf ever has `compressedDim >= 1`;
  the observed value is also recorded in the `multi_leaf_compressed_dims`
  manifest key so the Rust differential test can assert on it directly.
- `GenVectors.java` — a real single-segment `IndexWriter` session
  (`vectors_index/` subdirectory) with 4000 documents and **five**
  `Lucene99HnswVectorsFormat` fields, chosen so that every branch a
  `Lucene99FlatVectorsReader`/`Lucene99HnswVectorsReader` has is on the
  disk somewhere: a *dense* FLOAT32/EUCLIDEAN field (every document has a
  value, so `OrdToDocDISIReaderConfiguration` writes the `-1` marker and
  no ord↔doc structures at all), two *sparse* FLOAT32 fields
  (COSINE and MAXIMUM_INNER_PRODUCT — an `IndexedDISI` bitset plus a
  `DirectMonotonicWriter` mapping appended to `.vec`), a BYTE/DOT_PRODUCT
  field (4-byte alignment instead of 64, and Java's *different*
  `dotProductScore` transform), and a 5-vector field. Two of the five are
  small enough that Lucene skips graph construction entirely
  (`numLevels == 0`, a zero-length `.vex` region) — the branch a reader is
  most likely to get wrong precisely because no ordinary fixture reaches
  it.

  The manifest records three independent layers of ground truth: per-field
  metadata and spot ordinals as raw float bits; per graph level, the node
  count, node ids, eight neighbour samples and an **order-sensitive hash
  over every node's neighbour list** (so a mis-decoded `.vex` node offset
  or a dropped group-varint group cannot pass); and, for twenty queries per
  field, both Lucene's own HNSW top-10 (through a real
  `KnnFloatVectorQuery`/`KnnByteVectorQuery`, i.e. the actual
  `Lucene99HnswVectorsReader.search`) and the exact brute-force top-10 over
  the same vectors. The first is what a faithful port must reproduce
  doc-for-doc; the second is the denominator of the recall figure both
  engines are measured on.

  It also records the first ten `new SplittableRandom(42).nextDouble()`
  draws. HNSW level assignment is `(int)(-ln(U) * ml)` over exactly that
  stream, so a port whose generator drifts builds a differently-shaped
  graph for a reason that would otherwise look like an algorithmic
  difference — and with the stream matched, this port picks the same entry
  node as Lucene does (171 here, 46601 at 50k x 128).
- `GenVectorsMulti.java` — the **multi-segment** counterpart
  (`vectors_multi_index/` subdirectory): the same four vector field shapes
  over 4000 documents split across four deliberately *unequal* segments
  (2000/1000/960/40), plus two `StringField`s used as KNN filters. It exists
  because three things about `AbstractKnnVectorQuery.rewrite` are invisible
  to a single-segment fixture:

  1. **Per-leaf `k` is pro-rata, not `k`.** `TopKnnCollectorManager` is
     optimistic, so each leaf is searched with a collector of
     `perLeafTopKCalculation(k, leafMaxDoc/indexMaxDoc)` — 24, 30, 23 and 5
     for these four leaves at `k = 10`. Unequal segments put four different
     collector sizes into one query.
  2. **The optimistic re-entry pass.** A leaf whose worst phase-1 hit is
     still at or above the merged top-`k`'s worst is searched again with a
     full-`k` collector. That needs a leaf whose `perLeafTopK` is *below*
     `k` and whose vectors are genuinely competitive, so the 40-document
     segment's `dense_f32` vectors are a tight cluster near the origin and
     every fifth query target is pulled toward it. Five of the twenty dense
     queries then return more than five hits from that leaf — which only a
     second pass can produce.
  3. **Filtered KNN.** A *selective* filter (`bucket:b0`, 20 documents in
     the whole index, fewer per leaf than `perLeafTopK`, so every leaf takes
     `exactSearch`) and a *permissive* one (`group:g0`, a quarter of the
     index, so the graph is walked with `acceptOrds` and
     `visitedLimit = cost + 1`). The accepted **local** doc ids are recorded
     per leaf straight out of Lucene's own postings, so the Rust side is
     checked on the KNN policy rather than on its own term-query resolution.

  The 40-document segment carries no HNSW graph at all, so the fan-out also
  has to merge one exact leaf with three approximate ones. Consumed by
  `crates/lucene-search/tests/vector_query_fixtures.rs`.
- `GenVectorsSeeded.java` — the one thing `GenVectorsMulti`'s index cannot
  reach (`vectors_seeded_index/` subdirectory): the optimistic re-entry pass
  firing on a leaf that **has a graph**, so that
  `ReentrantKnnCollectorManager`'s `KnnSearchStrategy.Seeded` and therefore
  `SeededHnswGraphSearcher` are actually exercised. Two constraints have to
  hold at once and 4000 documents cannot satisfy both: a leaf is only
  re-enterable when `perLeafTopK < k` (`k*p + 16*sqrt(k*p*(1-p)) < k`, i.e.
  `p < 0.039` at `k = 10`, under ~156 documents of a 4000-document index),
  while `shouldCreateGraph` needs about 660 vectors. They are compatible at a
  larger `k`, so this index is **1400/700/700/40** and is queried at
  `k = 100`, where the four `perLeafTopK` values are 129, 93, 93 and 20 — and
  the second 700-document segment holds a tight cluster every query target
  sits next to, which is what makes its 93 phase-1 hits dominate the merged
  top 100 and its re-entry condition true. `k = 10` over the same index is
  recorded as the no-re-entry control, and the per-leaf `perLeafTopK` values
  are recorded so the Rust test can assert the fixture still has the shape it
  was built for. `GenVectorsMulti`'s index *does* reach the re-entry pass, but
  only on its 40-document segment, which is below `shouldCreateGraph` and so
  takes the exhaustive branch — where Java ignores the search strategy
  entirely. Vector generation is `GenVectorsMulti`'s, reused rather than
  copied.
- `GenVectorsFiltered.java` — a **single-segment** index that also carries a
  term dictionary (`vectors_filter_index/` subdirectory): 1200 documents with
  a FLOAT32 and a BYTE vector field plus `bucket`/`group` `StringField`s. It
  gives single-segment ground truth from a *one-leaf* index — where
  `leafProportion == 1` makes `perLeafTopK == k` and no re-entry pass runs.
  Running the same query against one leaf of the four-leaf index is a
  different search (that leaf's collector is pro-rata sized), so
  `vectors_multi_index`'s recorded results are not usable as single-segment
  ground truth. Both of Java's filtered branches are reached: `bucket:b0`
  accepts 6 documents against `k = 10` (`cost <= perLeafTopK`, so
  `exactSearch`) and `group:g0` accepts a quarter of the index (the graph walk
  with `acceptOrds` and `visitedLimit = cost + 1`). The accepted local doc ids
  are recorded straight out of Lucene's own postings, so a test can either
  supply them directly or — as `crates/lucene-ffi/src/vectors.rs` does —
  resolve the same term through this port's block-tree reader and check it
  arrives at the same set. Consumed by
  `crates/lucene-search/tests/vector_query_fixtures.rs` and
  `crates/lucene-ffi/src/vectors.rs`.
- `GenFst.java` — a real `FST<BytesRef>` (`fst/` subdirectory) built via
  real `FSTCompiler` with `ByteSequenceOutputs` (the output type real
  Lucene's term index FST uses) and `allowFixedLengthArcs(false)` (so it
  never emits the fixed-length-arc node encodings -- see
  `GenFstBinarySearch.java` below for those). 7 keys sharing prefixes/suffixes
  (`app`/`apple`/`application`, `banana`/`band`/`bandana`, `z`) exercise
  real arc sharing; the manifest also lists 8 keys deliberately absent
  from the FST (proper prefixes, over-extensions past an accepting node,
  a disjoint key, the empty string) so the differential test checks
  correct rejection, not just correct acceptance.
- `GenFstBinarySearch.java` — a real `FST<BytesRef>` (`fst_binary_search/`
  subdirectory) built via real `FSTCompiler` with
  `allowFixedLengthArcs(true)` and 7 single-byte root labels spread widely
  (1, 40, 80, 120, 160, 200, 240) specifically to make `FSTCompiler`'s own
  cost heuristic pick `ARCS_FOR_BINARY_SEARCH` encoding for the root node
  (confirmed via a self-check that the debug arc dump contains `"(bs)"`,
  not just assumed) -- this port's reader supports that encoding, but still
  rejects `ARCS_FOR_CONTINUOUS` outright, so this fixture deliberately stays
  small/sparse enough to land on binary search rather than direct addressing
  or continuous. The manifest's 8 absent keys are chosen in the gaps between
  and around the present labels (e.g. 60 between 40/80), not just
  far-outside values, so the differential test exercises the binary
  search's boundary behavior, not just "obviously not present."
- `GenFstDirectAddressing.java` — the direct-addressing counterpart to
  `GenFstBinarySearch.java` above: a real `FST<BytesRef>`
  (`fst_direct_addressing/` subdirectory) built via real `FSTCompiler` with
  `allowFixedLengthArcs(true)` and 7 single-byte root labels chosen dense but
  not fully contiguous (`a`-`f` plus `h`, skipping `g`) -- dense enough that
  `FSTCompiler`'s cost heuristic prefers direct addressing's small presence
  bitset over binary search's larger sparse array, but with one gap so the
  label range doesn't qualify for the (even cheaper) `ARCS_FOR_CONTINUOUS`
  encoding, which `FSTCompiler` always picks instead once every label in the
  range is present -- see `GenFstContinuous.java` below for that encoding's
  own fixture. Confirmed via a self-check that the debug arc dump contains
  `"(da)"`, not just assumed. The manifest's 6 absent keys specifically
  include `g` -- the one gap *inside* the label range (present bit clear, not
  merely out of range) -- alongside just-outside-the-range and
  clearly-disjoint values, so the differential test exercises the
  presence-bitset rejection path, not just the range-bounds check.
- `GenFstContinuous.java` — the continuous-range counterpart to
  `GenFstDirectAddressing.java` above: a real `FST<BytesRef>`
  (`fst_continuous/` subdirectory) built via real `FSTCompiler` with
  `allowFixedLengthArcs(true)` and 7 single-byte root labels that are
  *fully* contiguous (`a`-`g`, no gaps at all) -- once a label range has zero
  gaps, `FSTCompiler`'s cost heuristic always prefers `ARCS_FOR_CONTINUOUS`
  over both direct addressing and binary search, since no presence bitset is
  needed at all. Confirmed via a self-check that the debug arc dump contains
  `"(cs)"`, not just assumed. The manifest's 6 absent keys are all strictly
  outside the label range (there is no in-range gap to test, unlike direct
  addressing), so the differential test exercises the before/after-range
  bounds check specifically.
- `GenFstSeekNonRootArrayNode.java` — a real `FST<BytesRef>`
  (`fst_seek_non_root_array_node/` subdirectory) whose root stays
  list-encoded (only 3 arcs: `'B'`, `'C'`, `'D'`) while each of the three
  fixed-length-arc encodings sits one level *below* the root, under a shared
  prefix byte: `'B'` groups widely-spaced labels forced into
  `ARCS_FOR_BINARY_SEARCH`, `'D'` groups `a`-`f`,`h` (gap at `g`) forced into
  `ARCS_FOR_DIRECT_ADDRESSING`, `'C'` groups fully contiguous `a`-`g` forced
  into `ARCS_FOR_CONTINUOUS`. Every prior `GenFst*` fixture above puts its
  array-encoded node at the root, so seeking across them never recurses past
  a non-root array node; this fixture specifically exercises that
  backtracking path (`read_last_target_arc`'s array branch,
  `find_next_floor_arc_binary_search`/`_direct_addressing`/`_continuous`).
  Confirmed via a self-check that each depth-1 node's debug arc dump contains
  the expected `"(bs)"`/`"(da)"`/`"(cs)"` marker and that the root itself has
  `bytesPerArc() == 0` (list-encoded), not just assumed.
- `GenFstSeekBacktrackFloorArc.java` — three real `FST<BytesRef>`s
  (`fst_seek_floor_backtrack_binary_search/`, `_direct_addressing/`,
  `_continuous/` subdirectories), one per fixed-length-arc encoding, where the
  *root itself* is array-encoded (reusing each sibling fixture's own label
  set to force that) *and* one root label additionally has its own
  `ARCS_FOR_CONTINUOUS` child (a fully contiguous `a`-`g` two-byte
  extension). `seek_floor`'s `find_next_floor_arc_binary_search`/
  `_direct_addressing`/`_continuous` are only ever reached from
  `backtrack_to_floor_arc` re-reading a *parent* node that is itself
  array-encoded -- every other `GenFst*` fixture's array nodes sit at or
  below a list-encoded root, so backtracking from them never exercises this
  path. Confirmed via a self-check that both the root and the extended
  label's child node contain their expected debug-arc-dump marker.
- `GenFstDeepTrie.java` — a real `FST<BytesRef>` (`fst_deep_trie/`
  subdirectory) whose 9 keys (`abcaa`/`abcab`/`abcz`/`abda`/`abdz`/`acaa`/
  `aczz`/`baaa`/`bzzz`) share prefixes deeply enough that, with
  `allowFixedLengthArcs(false)` (list-encoded nodes, same scope as
  `GenFst.java`), the path to `"abcaa"` crosses 5 distinct trie levels --
  confirmed by a manual `readFirstTargetArc`/`readNextArc` walk before the
  fixture is written, not assumed. Every prior `GenFstSeek*` fixture's
  interesting structure sits at or one level below the root; this one
  forces `seekCeil`/`seekFloor`/`seekExact` to backtrack across 2-4 levels
  to resolve absent targets correctly. The manifest's 17 seek targets and
  their expected ceil/floor/exact results come from real Lucene's own
  `BytesRefFSTEnum.seekCeil`/`seekFloor`/`seekExact` against the reloaded
  FST, not hand-derived.
- `GenFstWideInputTypes.java` — two real `FST<BytesRef>`s (`fst_byte2/`,
  `fst_byte4/` subdirectories) whose `FST.INPUT_TYPE` is `BYTE2` and `BYTE4`
  respectively, unlike every other `GenFst*` generator here (`BYTE1`).
  `FSTCompiler.Builder`'s `INPUT_TYPE` parameter and `FSTCompiler.add(IntsRef,
  T)` are both public API, so no non-public hook is needed to build a
  genuinely wider-than-byte alphabet: each key is an explicit `int` label
  sequence (not derived from a `BytesRef`), including values well past 255
  (UTF-16-range code units for `BYTE2`, up to `0xFFFF`; full Unicode code
  points for `BYTE4`, up to `0x10FFFF`). `allowFixedLengthArcs(false)` keeps
  both to list-encoded nodes, matching `GenFst.java`'s own scope -- this
  fixture is about the arc *label* width, an orthogonal axis from node
  encoding. Exercised by
  `crates/lucene-codecs/tests/fst_wide_input_types_fixtures.rs` against
  `Fst::get_labels`/`Fst::iter_labels`/`FstEnum::seek_*_labels`.
- `GenBlockTree.java` — a real `IndexWriter` session (`blocktree_index/`
  subdirectory) producing `.tim`/`.tip`/`.tmd` (`Lucene103BlockTreeTermsWriter`,
  via `Lucene104PostingsFormat`), plus the `.fnm`/`.si` this port's readers
  need to open them. Two fields, both small enough to stay a single
  non-floor leaf block: "body" (`IndexOptions.DOCS_AND_FREQS`, five docs
  with repeated terms of known per-term frequencies, one doc missing the
  field) and "id" (`IndexOptions.DOCS`, one distinct token per doc,
  exercising the DOCS-only sumDocFreq/sumTotalTermFreq aliasing path). The
  manifest's per-term lookups (including deliberately-absent terms) are
  read back through real Lucene's own `TermsEnum.seekExact`/`docFreq`/
  `totalTermFreq`, not hand-computed, so the differential test checks
  against ground truth. Later slices added more fields to the same
  generator: "big" ("everywhere" in 300 docs, multi-block `.doc`), "pos"
  (positions/offsets/payloads), "many" (400 terms, multi-block/floor-split
  trie), and "l1" ("l1term" in 8250 docs, past `LEVEL1_NUM_DOCS` = 8192 so
  the `.doc` stream carries one inline level-1 skip entry + a span of 32
  full blocks + a remainder, exercising the level-1 decode/skip path). The
  manifest also dumps real `PostingsEnum.advance(target)` ground truth
  (including at the exact level-1 span boundary for "l1") and
  `TermsEnum.next()`/`seekCeil()` output.
- `GenPostingsSkip.java` — a real `IndexWriter` session
  (`postings_skip_index/` subdirectory) whose one field ("pskip",
  `DOCS_AND_FREQS_AND_POSITIONS_AND_OFFSETS` with payloads) holds
  `skipterm` in **all 8 500 documents** (25 500 occurrences) and `gapterm`
  in 3 400 of them. 8 500 is past `LEVEL1_NUM_DOCS` (8 192), so real
  `Lucene104PostingsWriter` emits one level-1 skip entry, 33 level-0 block
  headers and a group-varint tail -- and, because the field indexes
  positions, **every one of those skip records carries the `.pos`/`.pay`
  file pointer and in-block offset its documents' occurrences start at**. No
  other fixture here contains those sub-fields at all: `blocktree_index`'s
  "pos" field has `docFreq = 3` and lives entirely in the vint tail, and its
  "l1" field (which does have skip data) indexes no positions.

  Two properties are load-bearing and were got wrong in this generator's
  first revision, so they are asserted by the test rather than assumed:

  - Per-document frequencies cycle 1..5, a period **coprime with 256**, so
    no `.pos` block boundary lines up with a `.doc` block boundary and
    `posBufferUpto` is non-zero in nearly every record — including the
    level-1 one, which is 253. With the period-4 cycle this generator
    started with, `sum(1 + d % 4)` over the first 8 192 documents was
    exactly 80 whole `.pos` blocks, so *every* level-1 `posBufferUpto` was
    `0` and a reader that never read the field would have passed. The
    manifest carries `level1_pos_buffer_upto` so the Rust test can pin it.
  - `gapterm` exists because `skipterm` is in every document, which makes
    all 33 of its level-0 blocks take Lucene's degenerate
    `docRange == BLOCK_SIZE` doc-delta encoding. `gapterm`'s blocks are
    packed-FOR or unary bit sets, and most sampled document ids are not in
    it, so it is what covers a skip-driven walk that must actually
    bit-unpack a block, and an `advance(doc)` for a document the term does
    not contain.

  Payload lengths vary including zero. Ground truth is Java's own
  `PostingsEnum.advance(doc)` +
  `nextPosition()`/`startOffset()`/`endOffset()`/`getPayload()` taken with a
  **fresh enum per sampled document**, so every sample is reached through
  the skip data rather than by sequential iteration -- the exact shape
  `postings::read_occurrences_for_doc` implements. Documents are sampled to
  bracket every structural boundary (either side of the level-1 span end and
  of each level-0 block end, the first document of the tail, first and
  last), plus an irregular stride. Exercised by
  `crates/lucene-codecs/tests/postings_skip_fixture.rs`.
- `GenAnalysis.java` — runs real `StandardAnalyzer` (`StandardTokenizer` +
  `LowerCaseFilter` + `StopFilter`) with a real stopword set (`the`, `a`,
  `of`) over six strings (`analysis/` subdirectory, no `IndexWriter`
  involved -- pure analysis, no index): a stopword mid-sentence, one at the
  very start, one at the very end, three consecutive stopwords in a row, an
  all-stopwords string, and a mixed-case/punctuation sentence with none
  removed. Records each surviving token's term, position increment, and
  char offsets via real `CharTermAttribute`/`PositionIncrementAttribute`/
  `OffsetAttribute`, which is what `lucene-analysis`'s `StopFilter`
  position-increment-preservation rule is checked against. Also includes
  `fold_only`/`fold_then_lower` (task #64, real `ASCIIFoldingFilter`) and
  five `uax29_*` cases (task #207: bare `StandardTokenizer`, no filters,
  over combining-mark, CJK-ideograph, precomposed-Hangul,
  conjoining-Jamo-Hangul, and mixed-CJK/Latin text) checking
  `lucene-analysis`'s `tokenize()` (since M7 the JFlex scanner port; see
  `GenStandardTokenizer`). Batch c33
  added twelve `utf16_*` cases recording the **offset unit**: every string
  mixes an ASCII word, a Latin-1 accented letter (1 `char`, 2 UTF-8 bytes), a
  CJK ideograph (1, 3), a decomposed combining mark (2, 3) and/or a
  supplementary-plane character (2 `char`s, 1 Unicode scalar, 4 bytes), so
  UTF-8 byte offsets, Unicode scalar counts and Java `char` indices all
  disagree. They run real `StandardTokenizer`, `KeywordAnalyzer`,
  `ASCIIFoldingFilter`, `PorterStemFilter`, `NGramTokenFilter`,
  `EdgeNGramTokenFilter` and `SynonymGraphFilter`, and are what pins
  `OffsetAttribute`'s unit on the **write** side (the offsets `IndexWriter`
  puts in `.pos`/`.pay`/`.tvd`). All are plain-text manifest keys, so this
  generator is fully deterministic: `scripts/gen-fixtures.sh --only
  GenAnalysis --out <scratch>` reproduces `analysis/manifest.properties`
  byte for byte.
- `GenStandardTokenizer.java` — M7's analysis port (`standard_tokenizer/`):
  `StandardTokenizerImpl.zzCMap` (by reflection) for every code point,
  run-length encoded (`cmap_runs.txt`); real `StandardTokenizer` (maxTokenLength
  1-5, 254-256, 255, 1024), `StandardAnalyzer` (255, 5, with stopwords), a
  custom core-API chain (a `CharFilter`, a `TokenFilter`, a
  `FilteringTokenFilter`, a case-insensitive `StopFilter`) and
  `Analyzer.normalize` over a corpus of Unicode's own conformance inputs
  (`src/uax29-inputs.txt`: the 5,843 strings of Lucene's test-framework
  `WordBreakTestUnicode_12_1_0`/`EmojiTokenizationTestUnicode_12_1`,
  extracted by `crates/lucene-analysis/tools/extract_uax29_inputs.py` --
  inputs only, the tokens are what Java produces here), multilingual texts,
  class pairs and triples, seeded random strings and a long document
  (`cases.txt`: term, offsets, increment, length and type of every token, and
  the `end()` values); a `GraphTokenFilter` subclass and both automaton
  converters over canned token graphs (`graph.txt`). Deterministic (fixed
  seeds). Consumed by `crates/lucene-analysis/tests/standard_tokenizer_fixtures.rs`
  and `standard::tokenizer_impl::tests::cmap_matches_java_for_every_code_point`.
  Runs from the repository root (it reads `src/uax29-inputs.txt`).
- `GenStandardTokenizerCorpus.java` — M7's corpus-scale check of the same
  tokenizer (`standard_tokenizer_corpus/manifest.tsv`, 249 KB): real
  `StandardTokenizer` and `StandardAnalyzer` over 4.89 MB of text **read
  from the Lucene jars, not committed** -- the first 4,000 lines of
  `lucene-test-framework`'s `europarl.lines.txt.gz` (taken through
  `LUCENE_TEST_FRAMEWORK_JAR`, which `gen-fixtures.sh` resolves but keeps off
  the classpath) and the 40 stopword lists of `lucene-analysis-common` --
  each 100-line chunk's terms, offsets, increments and types digested
  (FNV-1a 64). `--dump <source> <line> <config>` prints Lucene's tokens for
  one line, which is what the Rust test's failure message tells you to run.
  Deterministic. Consumed by
  `crates/lucene-analysis/tests/standard_tokenizer_corpus.rs`, which finds
  the same jars (`LUCENE_TEST_FRAMEWORK_JAR`/`LUCENE_ANALYSIS_COMMON_JAR`,
  `fixtures/.jars`, the Gradle cache) and prints `skipped` without them;
  `scripts/verify-write-path.sh` runs it with the jars and fails on a skip.
- `GenAnalysisCommon.java` — M11's analysis-common harness
  (`analysis_common/<chain>.tsv`, one file per chain, ~100 chains): each
  chain is one reused `Analyzer` run over every line of
  `fixtures/corpus/analysis-common.txt` (53 multilingual lines written for
  this project: scripts, HTML, URLs/emails, paths, payload syntax, edge
  cases), recording every token's term, offsets, increment, length, type,
  flags, payload, keyword flag and term frequency, then `end()`'s state or
  the exception a line throws (the row format is in the generator's
  javadoc). It also writes `stems.words` (KStem and Porter over stem x
  suffix words and a sample of KStem's own dictionary) and `urls.words`
  (`UAX29URLEmailTokenizer` over 3,000 seeded joins of URL/email fragments),
  `regex.words` (`java.util.regex`: each of ~200 patterns over 29 inputs --
  `find()` spans and groups, `replaceAll`, `matches()`, or the exception)
  and `regex_ci.words` (which code points each case-insensitive form of
  ~1,800 probes matches, over every code point with a simple case mapping;
  code points whose properties differ between JDK 21 and JDK 25 are left
  out, so the output is the same under both) and `concatenate.words`
  (`ConcatenateGraphFilter`'s indexed bytes for separators above ASCII)
  and `codepoints.words` (every code point, as `a<cp>B`, through 11
  `Character`-dependent chains, run-length encoded; the same JDK 21/25
  exclusions).
  Deterministic. Consumed by
  `crates/lucene-analysis/tests/analysis_common_fixtures.rs`, which lists the
  chains the port does not build yet (`PENDING`) and fails on any other gap.
- `GenSnowball.java` — M11 T11.3: every Snowball stemmer through Lucene's
  `SnowballFilter` over a synthetic vocabulary built from the stemmers' own
  `Among` tables, selected by a traced stemmer for new decisions, plus the
  words of `corpus/snowball-seed.txt` (a frozen copy of the analysis-common
  corpus, so editing that corpus leaves these files alone; output is
  identical on JDK 21 and 25) (`data/snowball/<Language>.words`); read by
  `crates/lucene-analysis/tests/snowball_fixtures.rs`. Appended last, untraced:
  `corpus/snowball-targeted/<Language>.txt`, words chosen by line coverage of
  the generated Rust stemmer (an instrumented build stemming candidates --
  this project's own words, and concatenations of the stemmer's among strings
  -- keeping each that covers a line nothing kept so far does), so that every
  stemmer file reaches the per-file bar without the Snowball project's
  vocabularies (those run opt-in: `scripts/check-snowball-vocabulary.sh`).
- `GenSnowballFuzz.java` — M11 T11.3: 2,000 seeded random strings per Snowball
  language (any BMP character, letters of every script the stemmers handle,
  supplementary characters, chains of the stemmer's among strings with emoji
  between) through Lucene's `SnowballFilter` (`data/snowball-fuzz/<Language>.tsv`,
  `word\tstem`, an unpaired surrogate written as U+FFFD); read by
  `crates/lucene-analysis/tests/snowball_fixtures.rs`.
- `GenHunspell.java` — M11 T11.4: Lucene's Hunspell over this project's own
  dictionaries (`corpus/hunspell/<name>.aff`/`.dic`/`.words`, each named for
  the features it exercises; `broken_*` are ones Lucene refuses; `charset_*`
  are written in the charset their `SET` names, and their words are read in
  it), loaded
  case-sensitive and `ignoreCase` (`data/hunspell/<name>[.ic].tsv`): per word,
  `spell`, `HunspellStemFilter`'s stems three ways, `getRoots`,
  `analyzeSimpleWord`, `suggest`, a tuned `Suggester` and an n-gram
  `FragmentChecker`; per root, `lookupEntries` and `getAllWordForms`; for the
  first six roots, `WordFormGenerator.compress` over some of their forms; per
  dictionary, `generateAllSimpleWords`; a refused dictionary's exception. Read
  by `crates/lucene-analysis/tests/hunspell_fixtures.rs`.
- `GenAnalysisSynonym.java` — M11 T11.5: `SolrSynonymParser` and
  `WordnetSynonymParser` over this project's rule files
  (`corpus/synonyms-solr.txt`, `corpus/synonyms-wordnet.txt`) with each
  option set, every map entry in FST order (`data/analysis_synonym/maps.tsv`);
  small rule texts, bad ones included, through both parsers (`parse.tsv`);
  `SynonymGraphFilter`/`SynonymFilter` chains over
  `corpus/analysis-synonym.txt` (`<chain>.tsv`, `GenAnalysisCommon`'s rows,
  written by the shared `AnalysisRows.java`). Deterministic. Read by
  `crates/lucene-analysis/tests/analysis_synonym_fixtures.rs`.
- `GenAnalysisClassic.java` — M11 T11.2: `ClassicTokenizer`/`ClassicFilter`/
  `ClassicAnalyzer` and `WikipediaTokenizer` (all three output modes) over
  `corpus/analysis-classic.txt` (`data/analysis_classic/<chain>.tsv`), and
  four of them over 2,000 seeded joins of markup fragments (`fragments.txt`,
  `frag_<chain>.tsv`). Deterministic. Read by
  `crates/lucene-analysis/tests/analysis_classic_fixtures.rs`.
- `GenAnalysisLanguages.java` — M11 T11.6: every language analyzer of
  analysis-common (and a few filter chains) over `corpus/analysis-lang.txt`
  (sentences in each language written for this project;
  `data/analysis_lang/<chain>.tsv`), and `lang.words`: each stemmer and
  normalizer over words built from its own suffixes, prefixes and characters
  (harvested once from Lucene's sources into the generator's `AFFIXES`; RSLP
  exception words as they are) on short bases, and `final_sigma.words`:
  `String.toLowerCase(Locale.ROOT)` of 8,000 random strings around capital
  sigmas (the JDK's word-iterator final-sigma context). Deterministic. Read by
  `crates/lucene-analysis/tests/analysis_lang_fixtures.rs`.
- `GenAnalysisPhonetic.java` — M12 T12.3: Commons Codec 1.17.2's phonetic
  encoders (`words.tsv`: 18,076 words -- edge cases, every third KStem head
  word, 10,000 names joined at random from the encoders' own rule patterns --
  through 28 encoder/option columns; `bm.tsv`: 2,188 words through 16
  Beider-Morse columns; `prefixes.txt`: `PhoneticEngine.NAME_PREFIXES` in
  `HashSet` order) and the 52 `CustomAnalyzer` configurations of
  `corpus/analysis-phonetic.conf` over `corpus/analysis-phonetic.txt`
  (`data/analysis_phonetic/<config>.tsv`, `GenAnalysisFactories`' rows). Runs
  with lucene-analysis-phonetic and Commons Codec on its own classpath only
  (`generator_classpath` in `scripts/gen-fixtures.sh`), so their SPI entries
  do not reach the other analysis generators. Deterministic. Read by
  `crates/lucene-analysis-phonetic/tests/phonetic_fixtures.rs`.
- `GenAnalysisStempel.java` — M12 T12.2: Lucene's default Polish Stempel
  table over 30,198 words (Polish stems written here joined with word
  endings read off the table's own first trie, edge cases; `stems.tsv`);
  eight tables Egothor's own `Compile` builds from
  `corpus/analysis-stempel-train.txt` (every kind and optimiser;
  `tables/<method>.tbl` with `tables/<method>.tsv`); `PolishAnalyzer` and
  `StempelFilter` chains and `stempelPolishStem` over
  `corpus/analysis-stempel.txt`. Own classpath (`generator_classpath`).
  Deterministic. Read by
  `crates/lucene-analysis-stempel/tests/stempel_fixtures.rs`.
- `GenAnalysisMorfologik.java` — M12 T12.3: Morfologik lookups in the real
  Polish and Ukrainian dictionaries (`lookups_<lang>.tsv`: surface forms
  sampled from the dictionaries themselves and variants), eight dictionaries
  built with Morfologik's `FSABuilder` and serializers from entries written
  here (`dicts/`, every encoder, FSA5/CFSA2, two charsets, conversions,
  tagless entries) with their lookups, and `MorfologikAnalyzer`,
  `UkrainianMorfologikAnalyzer` (`corpus/analysis-ukrainian.txt`), filter and
  factory rows with each token's tags (`corpus/analysis-morfologik.txt`). Own
  classpath. Deterministic. Read by
  `crates/lucene-analysis-morfologik/tests/morfologik_fixtures.rs`.
- `GenAnalysisKuromoji.java` — M12 T12.1: `JapaneseTokenizer` over
  `corpus/analysis-japanese.txt` (written here) and 303 seeded stress lines
  (`stress.txt`: dictionary surfaces, kana, kanji, digits, punctuation, and
  three 2,100-3,000-unit lines) in 16 configurations (modes, punctuation,
  compounds, n-best, the user dictionary
  `corpus/analysis-japanese-userdict.txt`; `tok_<config>.tsv`, four with
  every attribute's reflected values), Graphviz lattices, `calcNBestCost`,
  a sample of the system dictionary's entries (`dictionary.tsv`),
  `UserDictionary.lookup`, and analyzer and factory chains (`chains/`,
  `corpus/analysis-kuromoji.conf` over the corpus and
  `corpus/analysis-japanese-filters.txt`). The hostile sweep: 400 seeded
  lines of `HostileText.java`'s pools (`hostile.txt`: kana, half-width
  forms, kanji in and out of the BMP, emoji, combining marks, joiners,
  variation selectors, jamo, Thai, private use, C0 controls, radicals,
  specials, real words) through all 48 combinations of mode, punctuation,
  compounds, user dictionary and n-best cost with every attribute, one
  `config line rows fnv1a64` digest per line (`sweep.tsv`). Byte-identical
  under JDK 21 and 25. Own classpath. Deterministic.
  Read by `crates/lucene-analysis-kuromoji/tests/kuromoji_fixtures.rs`.
- `GenAnalysisNori.java` — M12 T12.1: `KoreanTokenizer` over
  `corpus/analysis-korean.txt` (written here) and 303 seeded stress lines
  (`stress.txt`) in 8 configurations (decompound modes, unknown unigrams,
  punctuation, the user dictionary `corpus/analysis-korean-userdict.txt`;
  `tok_<config>.tsv` with every attribute's reflected values), Graphviz
  lattices, a sample of the system dictionary's entries (`dictionary.tsv`,
  10,236 rows with their morphemes), `UserDictionary` lookups, and analyzer
  and factory chains (`chains/`, `corpus/analysis-nori.conf`). The hostile
  sweep, as Kuromoji's: 400 other seeded lines (`hostile.txt`) through all
  24 combinations of decompound mode, unknown unigrams, punctuation and
  user dictionary (`sweep.tsv`). Byte-identical under JDK 21 and 25. Own
  classpath. Deterministic. Read by
  `crates/lucene-analysis-nori/tests/nori_fixtures.rs`.
- `GenAnalysisSegmenting.java` — M12 T12.6: the JDK's sentence
  `BreakIterator`: every code point's class, told apart by a greedily chosen
  set of probe contexts, leaving out the JDK 21/25-dependent ones
  (`sentence_classes.txt`); the boundaries of 9 texts and 20,000 seeded strings
  over every class, as UTF-16 hex (`sentences.txt`); and two
  `SegmentingTokenizerBase` subclasses written here over texts up to five
  windows long (`texts.txt`, `<chain>.tsv`). Byte-identical under JDK 21 and
  25. Read by `crates/lucene-analysis/tests/analysis_segmenting_fixtures.rs`.
- `GenAnalysisSmartcn.java` — M12 T12.2: `HMMChineseTokenizer` over
  `corpus/analysis-chinese.txt` (written here) and 200 seeded stress lines
  (`stress.txt`, five past the 1,024-unit window; `tok_hmm.tsv`),
  `SmartChineseAnalyzer` (default, no and custom stop sets) and the
  `hmmChinese` factory over the corpus (`c_*.tsv`), `WordDictionary` lookups
  for every corpus substring of up to four units and 2,000 random Han strings
  (`words.tsv`), `BigramDictionary` lookups (`bigrams.tsv`) and
  `HHMMSegmenter.process` per corpus line (`paths.tsv`) -- the last three
  through `SmartcnAccess.java`, compiled into smartcn's package on the class
  path. Own classpath. Byte-identical under JDK 21 and 25. Read by
  `crates/lucene-analysis-smartcn/tests/smartcn_fixtures.rs`.
- `GenJavaRegex.java` — M12 T12.7: `java.util.regex` itself, for the
  backtracking matcher (`util/java_backtrack.rs`): 174 curated patterns
  (every construct the `regex`-crate shim refuses and its corner cases --
  backreferences, lookaround, atomic and possessive, boundaries, anchors,
  flags, properties, repeated-group captures, the loop memo) over 30 inputs
  (`curated.txt`), and 2,500 patterns drawn from a grammar of them over 8
  random inputs each (`random.txt`): `find()` spans with every group,
  `replaceAll("<$0>")`, `matches()`, or the exception. Inputs keep to
  characters JDK 21 and 25 agree on: byte-identical under both. Read by
  `crates/lucene-analysis/tests/java_regex_fixtures.rs`.
- `GenAnalysisIcu.java` — M12 T12.4: analysis-icu over ICU4J 77.1
  (`ICU_DEPS`, own classpath): normalization of every assigned 256-code-point
  block (`norm_blocks.tsv`, FNV-1a digests) and of 600 seeded stress strings
  (`norm_strings.txt`/`.tsv`, full text) through `nfc`, `nfkc`, `nfkc_cf`,
  `nfkc_scf`, `uts46` and Lucene's `utr30` in all four modes, with quick
  checks, spans, boundaries and appends; `UnicodeSet` patterns
  (`unicode_sets.tsv`); `ICUNormalizer2Filter`/`ICUFoldingFilter`/
  `ICUNormalizer2CharFilter` chains over `corpus/analysis-icu.txt` (written
  here) and the strings without lone surrogates (`n_*`, `cf*` -- small char
  filter buffers through `IcuAccess.java`, compiled into the module's
  package on the class path), and the factories through `CustomAnalyzer`
  (`factory_specs.tsv`, `c_factory_*`; a refused one is a `B` row with its
  exception class). `ICUTokenizer` first, in a fresh JVM (its break-engine
  registry is process-global): the corpus and 300 seeded stress lines
  (`tok_stress.txt`; one over 4,096 units) through the four
  `DefaultICUTokenizerConfig`s (CJK as words or bigrams x Myanmar as words
  or syllables) with offsets, types, increments and scripts (`tok_*.tsv`).
  Read by `crates/lucene-analysis-icu/tests/icu_fixtures.rs` and
  `icu_tokenizer_fixtures.rs`.
- `GenAnalysisIcuCollation.java` — M12 T12.4: ICU4J 77.1 collation sort keys
  (`getRawCollationKey`, what `ICUCollationKeyAnalyzer` indexes; `ICU_DEPS`,
  own classpath, data under `analysis_icu_collation/`): 1,687 texts
  (`coll_strings.txt`, UTF-16 units in hex -- the corpus, curated
  contractions, numerics and specials, 1,400 seeded) through 1,829
  collators (`coll_configs.tsv`: every collation bundle and type of the jar,
  fallback IDs, attribute keywords, setter combinations; valid and actual
  locale and an FNV-1a digest per 100 keys, or the exception class), full
  keys for seven (`coll_keys_*.tsv`), and `ICUCollationKeyAnalyzer`/
  `ICUCollationDocValuesField` bytes over the corpus (`coll_lucene.tsv`).
  Read by `crates/lucene-analysis-icu/tests/icu_collation_fixtures.rs`.
- `GenAnalysisIcuTransform.java` — M12 T12.4: ICU4J 77.1 transliterators
  and Lucene's `ICUTransformFilter` (`ICU_DEPS`, own classpath, data under
  `analysis_icu_transform/`): 517 texts (`tr_strings.txt`, UTF-16 units in
  hex -- the corpus, curated strings, 400 seeded from pools of many
  scripts) through every ID `getAvailableIDs()` lists and 88 compound,
  filtered, inverse and malformed specs (`tr_ids.tsv`: `getID()` and an
  FNV-1a digest per 50 outputs, or the exception class); full outputs of
  26 transliterators (`tr_full.tsv`) and their source sets
  (`tr_sources.tsv`); 168 rule sets (well-formed and malformed) through
  `createFromRules` both ways over
  25 inputs (`tr_rules.tsv`); and 12 `ICUTransformFilter` chains over the
  corpus (`tr_lucene_*.tsv`). Read by
  `crates/lucene-analysis-icu/tests/icu_transform_fixtures.rs`.
- `GenAnalysisIcuTries.java` — M12 T12.4: ICU4J's `BytesTrie`/`CharsTrie`
  (`ICU_DEPS`, own classpath, `analysis_icu_tries/tries.txt`): 48 tries
  built by ICU4J's builders over seeded keys (both build options, values of
  every size, up to 66 KB so jump deltas take three bytes), each walked by
  up to 100 keys, prefixes, extensions and 20 random strings unit by unit
  (and by code point for `CharsTrie`): every step's result, the value and
  `current()`. Read by `crates/lucene-analysis-icu/tests/icu_tries_fixtures.rs`.
- `GenAnalysisIcuBreaks.java` — M12 T12.4: `RuleBasedBreakIterator` over
  ICU's compiled `char`, `line`, `sent`, `title`, `line_loose_cj` and
  `sent_el` rules (`ICU_DEPS`, own classpath, `analysis_icu_breaks/`: the
  `.brk` files copied from the jar, `breaks.txt` -- the corpus, curated
  sentence/Thai/Lao/Khmer/Myanmar/kana lines, 200 seeded strings -- and per
  rule set every boundary with its rule status and status vector). Read by
  `crates/lucene-analysis-icu/tests/icu_breaks_fixtures.rs`.
- `GenAnalysisIcuRules.java` — M12 T12.4: ICU4J's break rule compiler
  (`new RuleBasedBreakIterator(String)`, `ICU_DEPS`, own classpath,
  `analysis_icu_rules/`; inputs in `fixtures/corpus/analysis-icu-rules/`: the five
  `.rbbi` files of Lucene 10.5.0's analysis-icu, copied, and `Bad.rbbi`):
  every rule set (those, and 27 `inline_*.rbbi` written here, one per rule
  feature, and 24 ICU4J rejects) with, per 360 texts, every boundary, rule
  status and status vector, or ICU4J's error text; `names_probe.tsv`
  (`UCharacter.getCharFromExtendedName` over 5,621 names); and
  `rulefiles_*.tsv`, `ICUTokenizerFactory`'s `rulefiles` chains through a
  `CustomAnalyzer` reading the rule directory. (A custom `$dictionary`
  rule set is not generated: ICU4J 77.1 loops forever iterating one over
  Thai.) Read by `crates/lucene-analysis-icu/tests/icu_rule_compiler_fixtures.rs`
  and `icu_rulefiles_fixtures.rs`.
- `GenAnalysisOpenNLP.java` — M12 T12.5: analysis-opennlp over OpenNLP
  2.5.3 (`OPENNLP_DEPS`, own classpath, `analysis_opennlp/`). Trains ten
  models with OpenNLP itself on a seeded synthetic grammar (700 sentences:
  Penn and UD tags, chunks, lemmas, numbers, kana): sentence detectors with
  and without abbreviations/end-of-sentence characters, tokenizers with and
  without the alphanumeric shortcut, maxent/UD/perceptron POS taggers (one
  with a tag dictionary), a 1.5-version copy with an n-gram dictionary and
  a copy without its feature descriptor, maxent/perceptron chunkers, a
  lemmatizer and a lemma dictionary -- repacked stored, sorted and without
  clock fields. Over `opennlp_text.txt` (69 lines: curated, generated, one
  of 2,500 characters): every `NLP*Op` output (`tools.tsv`), 23
  `CustomAnalyzer` chains (`o_*.tsv`, configured by `factory_specs.tsv`; 8
  refused), `FeatureGeneratorUtil.tokenFeature` of 54 tokens
  (`token_classes.tsv`) and two feature-generator descriptors' features
  (`featuregen.tsv`). Read by
  `crates/lucene-analysis-opennlp/tests/opennlp_fixtures.rs` and
  `opennlp_hostile.rs`.
- `GenAnalysisOpenNLPNer.java` — M14: `NLPNERTaggerOp` over OpenNLP 2.5.3's
  `NameFinderME` (`OPENNLP_DEPS`, own classpath, `analysis_opennlp_ner/`).
  Trains a POS model and seven name finders on 600 seeded synthetic
  sentences naming people, places and organizations: GIS/BIO with the
  default descriptor, copies without it, with an unknown codec class and
  with beam size 1; an untyped perceptron; a perceptron BILOU model over a
  dictionary and a nested POS model with most other generators; the
  perceptron sequence trainer -- repacked as `GenAnalysisOpenNLP` does, the
  nested POS model's bytes as written. Over `ner_text.txt` (9 documents):
  names, types and probability bits per sentence, and each token's
  probability (`ner.tsv`); 17 generators' features over resources from a map
  (`ner_featuregen.tsv`, descriptors in `ner_featuregen_descriptors.txt`;
  OpenNLP's cluster serializers close the zip stream, so no package holds
  `word.clusters` or `brown.clusters`). Read by
  `crates/lucene-analysis-opennlp/tests/opennlp_ner_fixtures.rs` and
  `opennlp_ner_hostile.rs`.
- `GenAnalysisDateLocales.java` — M12 T12.7: `SimpleDateFormat`'s parse
  outside `Locale.ENGLISH`, for `DateRecognizerFilterFactory`'s `locale`:
  over the locales of `corpus/date-locales.txt` (the 886 whose record --
  `crates/lucene-analysis/tools/GenDateLocales.java --facts` -- JDK 21 and
  25 agree on), each one's default date instance over a formatted date and,
  per distinct record, 15 patterns over formatted dates, mutations of them
  and numbers in the locale's own symbols (`dates.txt`: the parse
  position's index or -1). Texts whose space separators JDK 23+'s lenient
  matching reads otherwise are left out: byte-identical under JDK 21 and
  25. With `--jdk25` (JDK 25 only), `dates_jdk25.txt`: the same batteries
  over all 1,151 locales of `date_locales.rs` with no text left out for its
  spaces -- the JDK-25-only behaviour; `gen-fixtures.sh --check` skips it,
  `scripts/check-date-locales-jdk25.sh` (CI `fixtures`, under JDK 25)
  regenerates and diffs it. Both read by
  `crates/lucene-analysis/tests/date_locale_fixtures.rs`.
- `GenAnalysisCompound.java` — M11 T11.6: `corpus/hyphenation-test.xml` (a
  toy hyphenation grammar written for this project) loaded into a
  `HyphenationTree`: hyphenation points for words (`points.words`), and the
  dictionary and hyphenation decompounders over `corpus/analysis-compound.txt`
  (`data/analysis_compound/<chain>.tsv`); then a random 3,000-pattern grammar
  (`random.xml`, at a scale where Java's `TernaryTree`s grow and balance), its
  points for 4,000 random words (`random_points.words`) and 32 random
  decompounder configurations over random lines (`random_configs.txt`,
  `random_lines.txt`, `random_chains.rows`). Deterministic. Read by
  `crates/lucene-analysis/tests/analysis_compound_fixtures.rs`.
- `GenAnalysisFactories.java` — M11 T11.7: the factories and `CustomAnalyzer`
  from configuration text. `corpus/analysis-factories.conf` (347 lines: a name,
  then builder steps and their `key=value` arguments; resources under
  `corpus/analysis-factories/`; its `hyph-*.xml` are `corpus/hyphenation-test.xml` re-encoded as Latin-1 and UTF-16) is built with `CustomAnalyzer.builder`; each
  `analysis_factories/<name>.tsv` holds the build's exception (`B`, class and
  message; the SPI name list and Hunspell's stream list cut, as they vary by
  run) or `toString` (`S`), `GenAnalysisCommon`'s rows over
  `corpus/analysis-factories.txt` and `normalize` per line (`N`);
  `names.txt` lists every SPI name. Read by
  `crates/lucene-analysis/tests/analysis_factory_fixtures.rs` and, for the
  `Word2VecSynonym` configurations, `crates/lucene-search-integration/tests/word2vec_factory_fixtures.rs`.
- `GenAnalysisMisc.java` — M11 T11.6: `ReverseStringFilter` with each marker
  over lines held in the generator (written to `lines.txt` with the rows),
  `CSVUtil` (`csv.words`), the deprecated `WordDelimiterFilter` (`wdf_*`, and
  48 random flag sets over random lines: `wdf_random.rows`) and
  `DateRecognizerFilter`: whether `DateFormat.parse` accepts seeded valid and
  mutated texts per `SimpleDateFormat` pattern, 48 patterns of abutting
  numeric fields over glued and mutated texts, plus hand-picked edges
  (`date_formats.txt`; texts with a space separator other than U+0020 are
  left out, since JDK 23+ matches them leniently and JDK 21 does not), and two
  filter chains (`date_*.tsv`). Read by
  `crates/lucene-analysis/tests/analysis_misc_fixtures.rs`.
- `GenQueryAutoStop.java` — M11 T11.6: `QueryAutoStopWordAnalyzer` over a
  three-segment index with deletions (`query_auto_stop/index`): each
  constructor's stop words per field and tokens (`cases.txt`). Read by
  `crates/lucene-search/tests/query_auto_stop_fixtures.rs`.
- `GenWord2Vec.java` — M11 T11.5: two Deeplearning4j-style word2vec model zips
  written from seeded clustered vectors (`word2vec/model_b64.zip`, deflated
  with data descriptors and `B64:` terms; `model_plain.zip`, stored), every
  term's `Word2VecSynonymProvider.getSynonyms` with boost bits
  (`synonyms.txt`) and `Word2VecSynonymFilter`'s tokens (`filter.txt`). Entry
  times are fixed, so the zips are deterministic. Read by
  `crates/lucene-search/tests/word2vec_fixtures.rs`.
- `GenDisiJumpTable.java` — the only Java-written `IndexedDISI` **block jump
  table** in this tree (`disi_jump_table_index/`). `IndexedDISI.writeBitSet`
  emits `jumpTableEntryCount = 0` below two logical 65 536-document blocks, and
  every other Java-written sparse fixture here has five documents, so until
  `c43-final-cleanup` the *read* side of the table had never run over bytes
  Lucene wrote — the one direction of that format not covered by real bytes,
  and this sweep has twice found a writer and a reader agreeing on a shared
  mistake exactly there. 200 000 documents, no indexed field at all (an `id`
  term would add a 900 KB term dictionary to a fixture whose subject is the
  `.dvd`): `sparse` on every third document gives four DENSE blocks, and
  `very_sparse` on every 20 000th gives SPARSE blocks with the last logical
  block empty, which is `flushBlockJumps`' empty-block fill. The manifest
  records a **sampled** ground truth — 41 ascending probes, several blocks
  apart, so each cold lookup is the `advanceBlock` call that consults the table
  — plus each column's full-scan cardinality and value checksum. Consumed by
  `crates/lucene-codecs/tests/disi_jump_table_fixtures.rs`, which also perturbs
  each half of a table entry independently and requires the answer to change.
- `GenFullyDeletedDrop.java` — cross-engine ground truth for
  `IndexWriter.finishApply`'s **100%-deleted segment drop**
  (`fully_deleted_drop/`), recorded as an *outcome* rather than as bytes: the
  index of a writer that dropped a segment is indistinguishable from one that
  never had it, so there is nothing to diff. Four scripts run through a real
  `IndexWriter` in a `ByteBuffersDirectory` — `drop` (the older of two segments
  fully deleted), `partial` (the control: one of its two documents deleted, so
  it must survive), `all` (every segment emptied, so the commit is empty) and
  `block` (`updateDocuments` replacing a whole block) — each recording the
  committed segment count, every segment's `(maxDoc, delCount)` and the visible
  ids. Consumed by `index_writer::tests::
  a_fully_deleted_segment_is_dropped_exactly_where_real_lucene_drops_it`.
- `GenDocumentFields.java` — the `document` field API through a real
  `IndexWriter` (`document_fields/`: 900 documents, three segments, deletions):
  what the indexing chain reads from every field (`facets.tsv`), the stored
  documents (`docs.tsv`), 112 field-level queries with every hit and score bit
  (`queries.tsv`), sort fields (`sorts.tsv`), feature values (`values.tsv`) and
  `DateTools` round trips (`dates.tsv`); plus two index-sorted twins with
  skip-indexed doc values (`document_fields_sorted_num/`,
  `document_fields_sorted_kw/`) for the skipper query path. Consumed by
  `crates/lucene-search/tests/document_fields_fixtures.rs`, which also rewrites
  the index through the Rust API and requires it to equal Lucene's.
- `GenDocumentColumns.java` — two `IndexWriter.addBatch` column batches of
  every column kind (`document_columns/`, with `columns.tsv` describing them);
  the same test rebuilds the batches, writes them with `add_batch`, and requires
  an identical index.

- `GenGeo.java`, `GenGeoTessellator.java`, `GenGeoParsers.java` (M9 T9.1) —
  no index: plain-text ground truth under `geo/` for `lucene-util`'s `geo`,
  `sloppy_math` and `strict_math` modules
  (`crates/lucene-util/tests/geo_fixtures.rs`). `StrictMath.sin/cos/asin/acos`
  bits and digests of SloppyMath's table sweeps; SloppyMath; the lat/lon and
  cartesian encodings with their errors; `GeoUtils`, `Rectangle.fromPointDistance`,
  `axisLat`, the distance predicate; every `Component2D` query over ~100 shapes
  (polygons with holes, lines, circles, rectangles, points, multi-shapes) and
  `createComponentPredicate`; the `Tessellator`'s triangles in order (or its
  failure) for ~200 polygons, lat/lon and cartesian, with and without
  `checkSelfIntersections`; and what `SimpleWKTShapeParser` and
  `Polygon.fromGeoJSON` make of hand-written inputs and random mutations of
  them, offsets included. The geometry corpus is `GeoCorpus.java` (no `Gen`
  prefix, so compiled, never run): seeded star polygons around random centres
  biased to the poles and the dateline, holes, self-intersections, coarse grids
  (collinear and duplicate points), slivers, zero-area rings, past-80-vertex
  rings for the morton path, and hand-built cases (holes sharing vertices,
  touching the shell, coinciding leftmost vertices, combs, a spiral).
  Deterministic: `--check` compares the files byte for byte.
- `GenGeoTessellatorReal.java` (M9) — `geo/tessellator_real.tsv`: the
  Tessellator over real-world polygons. Its input is not generated: it is
  `fixtures/corpus/real_polygons.z` (zlib, one `source<TAB>name<TAB>wkt|geojson<TAB>text`
  shape per line, numbers as the source spells them), built once by
  `scripts/gen-tessellator-corpus.py` from SHA-256-pinned downloads
  (`fixtures/corpus/real_polygons.sha256`, cached under
  `fixtures/.jars/tessellator-corpus/`), and found by the generator through
  `FIXTURES_CORPUS`, which `gen-fixtures.sh` exports. Sources and licences:
  **Apache Lucene 10.5.0** (Apache-2.0) -- the 21 real-world
  `.geojson.gz`/`.wkt.gz` shapes of `lucene-test-framework`'s
  `org/apache/lucene/tests/geo/` and the 52 polygons `TestTessellator.java`
  writes inline (both from user reports of Lucene issues); **Natural Earth
  v5.1.2** (public domain, naturalearthdata.com, the GeoJSON exports of
  `github.com/nvkelso/natural-earth-vector`) -- 1:50m admin-0 countries,
  admin-1 states/provinces and lakes in full, 1:10m lakes with islands, and
  ten 1:10m countries (NOR, CHL, GRC, RUS, ATA, ITA, ZAF, KGZ, FRA, KAZ: fjords,
  archipelagos, the antimeridian split, the pole, enclaves as holes). 1,111
  shapes, 4,193 polygons, ~399,000 vertices; 3.3 MB compressed. Each shape is
  parsed by Lucene's `SimpleWKTShapeParser`/`Polygon.fromGeoJSON` (a shape
  line with the polygon count, or the parser's exception), then every polygon
  is tessellated with and without `checkSelfIntersections` -- the Lucene
  shapes also as cartesian polygons (lon/lat as float x/y) -- and recorded as
  the triangle count plus an FNV-1a 64 digest of the encoded vertices and
  edge flags, or the exception; `TestTessellator`'s own shapes list their
  triangles in full as well. Consumed by `geo_fixtures.rs`'
  `tessellator_matches_lucene_on_real_world_polygons`, and timed by `--bench
  geo`'s `tessellate_real*` cases. Deterministic.
- `GenDistanceFeaturePruning.java` (M9 T9.2 review) —
  `distance_feature_pruning/`: four 6000-document segments (a few deleted)
  of `LongField` (`l`, some documents two-valued), `LongPoint` +
  `NumericDocValuesField` (`n`) and `LatLonPoint` + `LatLonDocValuesField`
  (`p`), a sixth of the documents exactly at the origin so a top-n queue
  fills with hits scoring the boost. `queries.tsv` holds `LongField` and
  `LatLonPoint` distance-feature top-n searches (n up to 1200, past the
  1000-hit count threshold) with Lucene's `totalHits` value and relation --
  what the scorers' pruning decides -- and hits (a list over 100 as its
  `String.hashCode`), including NaN pivots, which Lucene never prunes.
  Consumed by `crates/lucene-search/tests/distance_feature_pruning_fixtures.rs`.
- `GenGeoPoints.java` (M9 T9.2) — `geo_points/`: a real index (four
  segments, the last without `one`/`xy`, deletions in the first two) of
  `LatLonPoint` + `LatLonDocValuesField` on `ll` (0-3 points, doc-local
  duplicates) and `one` (exactly one per document), and `XYPointField` +
  `XYDocValuesField` on `xy`; points at the poles, on +-180, near the
  dateline, in tight clusters, exactly on encoded values and repeated across
  documents. `docs.tsv`/`deletes.tsv` describe it; `queries.tsv` holds ~1100
  queries with Lucene's answers: boxes (dateline, `minLat == 90`, `minLon ==
  180`), distances (radius 0, sub-meter, past half the globe, an invalid
  one), polygons with holes and multi-polygons, `newGeometryQuery` under all
  four relations (circles, rectangles, lines, points, polygons, mixes), every
  doc-values twin, the cartesian queries, distance-feature top-n with score
  bits (with and without pruning), distance sorts with value bits (over
  everything and under a filter, past the number of documents with a value)
  and `LatLonPoint.nearest` with distance bits. Consumed by
  `crates/lucene-search/tests/geo_points_fixtures.rs` over Lucene's index and
  over one this port writes from `docs.tsv`; `VerifyGeoPoints.java` replays
  the same queries through Lucene over the Rust-written index
  (`scripts/verify-write-path.sh`).
- `GenGeoShapes.java` (M9 T9.3) — `geo_shapes/`: a real index (four
  segments of 500/500/500/40 documents, deletions in the first two) of
  `LatLonShape` triangles plus one `LatLonShapeDocValuesField` on `shape`
  (0-3 shapes per document: points, lines, polygons with holes, shapes on
  the poles and +-180, slivers, collinear runs, 80+-vertex polygons, values
  exactly on the encoding, repeats; a multi-shape doc value built from the
  triangle fields), `one` (one line or polygon in every document of the
  first three segments), `pt` (one point there), and `XYShape` + doc value
  on `xy`. `docs.tsv` (`id`, then `field<TAB>spec` pairs, `GeoCorpus` specs)
  and `deletes.tsv` describe it; `queries.tsv` holds 1576 queries with
  Lucene's hits and score bits -- `newGeometryQuery` under all four
  relations (polygons, lines, points, circles, boxes, mixes), `newBoxQuery`
  (dateline, poles, `minLon == 180`), every doc-values form (any geometry,
  through `ShapeAccess.java`, which sits in Lucene's package to reach the
  package-private constructors), and the cartesian twins.
  `triangles.tsv`: `ShapeField.encodeTriangle`/`decodeTriangle` on 1500
  random and degenerate triangles; `doc_values.tsv`: 140 shape doc values
  (bytes, header, centroid, bounding box) and 700 `relate` answers. Consumed
  by `crates/lucene-search/tests/geo_shapes_fixtures.rs` over Lucene's index
  and over one this port writes from `docs.tsv` (triangles and doc values
  compared byte for byte); `VerifyGeoShapes.java` (whose `run` also answers
  every query for the generator) replays them through Lucene over the
  Rust-written index (`scripts/verify-write-path.sh`).

- `GenGeo3d.java`, `GenGeo3dMath.java` (M9 T9.4) — no index: plain text
  under `geo3d/` for `lucene-util`'s `spatial3d` (`geo3d_fixtures.rs`,
  `geo3d_math_fixtures.rs`). `shapes.tsv`: five planet models (SPHERE, WGS84,
  CLARKE_1866, a random oblate and a prolate ellipsoid), every factory's
  shapes -- every `GeoBBoxFactory` branch, circles, exact circles, paths,
  polygons (random, spiky, colinear runs, backtracks, near-parallel edges,
  holes, rings over 100 points, `makeLargeGeoPolygon`, rings with a vertex on
  the test point's travel planes), S2 cells, solids, `GeoAreaFactory` areas
  -- each with its `writePlanetObject` bytes (or exception), bounds, edge
  points, membership of probe points, distances per style, and relationships
  against the others and against x/y/z solids. `math.tsv`: the primitives'
  public API on random and degenerate inputs, and `StrictMath.tan/atan/atan2`.
  Both run with `-XX:DisableIntrinsic=_dsin,_dcos,_dtan` (`gen-fixtures.sh`'s
  `generator_jvm_opts`) so `Math.sin/cos/tan` are `StrictMath`'s and the
  output is platform independent. `-Dgeo3d.seed=N` draws another corpus; the
  tests read one from `GEO3D_FIXTURES=dir`.

- `GenBlockJoin.java` (M10 T10.2) → `block_join/`, for `lucene-search`'s
  `block_join_fixtures.rs`: `index/`, four segments of two-level document
  blocks (grandchildren closed by a child, children closed by a parent; empty
  and single-child blocks) written with the parent field `_parent`, whole
  blocks deleted in two segments and lone children, grandchildren and parents
  in a third; `searches.tsv`: 1056 searches -- every block-join query and score
  mode, alone and in booleans, two levels deep, with all hits and score bits
  (`all`), the top ten (`top`), Lucene's exception (`ERR`), and
  `ToParentBlockJoinSortField` sorts with their values (`sort`), in a query
  grammar the Rust test parses; and 120 `DiversifyingChildren{Float,Byte}KnnVectorQuery`
  searches over the children's float and byte vectors (`knn`), unfiltered and
  with child filters both broad and narrow enough for the exact search.

- `GenQueryTimeJoin.java` (M10 T10.3) → `query_time_join/`, for
  `lucene-search`'s `query_time_join_fixtures.rs`: `index/`, four segments of
  "from" documents referencing "to" documents by key (indexed terms, int/
  long/float/double points, `SORTED`/`SORTED_SET`/`NUMERIC`/`SORTED_NUMERIC`
  doc values, some missing, keys repeated), with deletions in two segments;
  `searches.tsv`: 897 `JoinUtil.createJoinQuery` searches -- terms, numeric and
  global-ordinal joins in every score mode, alone with every hit and score
  bits (`all`), boosted inside a boolean with a filter (`bool`, top ten), and
  global-ordinal joins over a single-segment searcher without an ordinal map
  (`one`), or Lucene's exception.

- `GenGrouping.java` (M10 T10.4) → `grouping/`, for `lucene-search`'s
  `grouping_fixtures.rs`: `index/`, four segments with deletions in two, of
  documents with a text body, `SORTED` group, value, sort and facet fields
  (some missing), `NUMERIC` longs, ints and double bits, sortable
  double/float and multi-valued `SORTED_NUMERIC` keys and a `SORTED_SET`
  facet field; `blocks/`, three segments of document blocks closed by
  `end:x`, with deletions (some of a block's closing document);
  `searches.tsv`: `GroupingSearch` by term, long-range, double-range and
  score-range selectors (`gs`), the collector managers over one slice and two
  (`mgr`), `GroupingSearch` by blocks (`block`) and `TermGroupFacetCollector`
  (`facet`), each printed in full -- or Lucene's exception.

- `GenFunction.java` (M10 T10.5) → `function/`, for `lucene-search`'s
  `function_fixtures.rs`: `index/`, four segments with deletions in two, of
  documents with a text body, `NUMERIC` ints/longs/enum ordinals, float and
  double doc values (with `NaN`, infinities and `-0.0`), multi-valued
  `SORTED_NUMERIC` (plain and sortable float/double), `SORTED`, `SORTED_SET`
  and `BINARY` fields and float/byte vectors, each sometimes missing;
  `values.tsv`: every getter of every value source for every document of
  every segment (or Lucene's exception); `searches.tsv`: function, range,
  score and match queries -- alone, boosted, inside booleans -- with every
  hit's score bits and four explanations, and value-source sorts;
  `groups.tsv`: `GroupingSearch(ValueSource, Map)` by 14 sources over all
  documents and `t:red` (group values, counts and hit score bits).

- `GenIntervals.java` (M10 T10.6) → `intervals/`, for `lucene-search`'s
  `intervals_fixtures.rs`: `index/`, four segments with deletions in two, of
  text with positions and offsets (`body`, a stop word leaving holes;
  `body2`, the words reversed), positions, offsets and one-byte payloads
  (`pay`, none on every fifth position) and a docs-only `nopos`, one word in a
  single document; `queries.tsv`: every `Intervals` factory's source -- its
  `toString` and `minExtent`, five `IntervalQuery` scoring variants (hits with
  score bits, five explanations) and the `Matches` of every hit and of the
  explained documents, or Lucene's exception.

- `GenSpans.java` (M10 T10.6) → `spans/`, for `lucene-search`'s
  `spans_fixtures.rs`: `index/`, four segments with deletions in two, of text
  with positions and offsets (`body`, a stop word leaving holes; `body2`, the
  words reversed) and the same text with payloads: one byte (`pay`, none on
  every fifth position), a big-endian `int` (`ipay`), a `float` (`fpay`) and a
  short UTF-8 string (`spay`), none on every sixth; `queries.tsv`: 95 span and
  payload queries -- `toString`, then plain, boosted and as a boolean's
  required, filter or prohibited clause, hits with score bits and five
  explanations; the `Matches` of the hits and explained documents (each
  match's positions, offsets and reported query, its terms as sub-matches);
  or Lucene's exception.

- `GenMoreLikeThis.java` (M10 T10.6) → `mlt/`, for `lucene-search`'s
  `mlt_fixtures.rs` and `common_terms_fixtures.rs`: `index/`, four segments
  with deletions in two, of stored text (`body`, some documents twice, some
  without), stored text with term vectors (`tv`), short titles and a stored
  int (`num`), the words skewed so some are in most documents and some in
  few; `mlt.tsv`: `MoreLikeThis` under thirteen settings (interesting terms, the query's
  clauses and hits for six documents, `like(field, texts)`, `like(Map)`) and
  `MoreLikeThisQuery` (rewrite, hits, explanations); `common.tsv`:
  `CommonTermsQuery` over twelve term sets (`toString`, hits with score bits,
  four explanations); eight boosted booleans of term, phrase and nested
  boolean clauses under every occur, two under `ClassicSimilarity` (hits,
  four explanations); or Lucene's exception.

- `GenGeo3dPoints.java` (M9 T9.4) → `geo3d_points/`, for `lucene-search`'s
  `geo3d_points_fixtures.rs`: `index/`, four segments (3 × 1500 documents
  and one of 50) with 247 deletions, of `Geo3DPoint`s on WGS84 (`p`,
  multi-valued, with the first point's `Geo3DDocValuesField` in `pd`) and
  on the sphere (`s`, point and doc value) -- poles, the dateline, exact
  duplicates, clusters, documents without the field; `docs.tsv`,
  `deletes.tsv`, and `queries.tsv`: 260 queries of every `Geo3DPoint`
  factory and every `Geo3DDocValuesField` sort (plain and box-filtered),
  each with Lucene's hit bitset, sorted top-n with the raw sort values, or
  exception. `big/`: one 12 000-point segment, latitude rising with the doc
  id, so a sort from a pole updates its bottom past the comparator's
  1024-update bounds sampling. The sorts read only the single-valued `pd`
  and `s`: Lucene's two geo3d comparators re-read a multi-valued document's
  values in `copy()` after `compareBottom()` consumed them (see
  `docs/parity.md`). Run with the trig intrinsics off, like `GenGeo3d`.
  The test also writes the same documents through this port's `IndexWriter`
  and replays every query over that index; `write_geo3d_points_fixture` +
  `VerifyGeo3D` (`scripts/verify-write-path.sh`) open the Rust-written index
  with Lucene, run `CheckIndex`, and require every query to answer as over
  Lucene's own `index/` in the same JVM.
- `GenSpatial4j.java` (M9 T9.5) — no index: `spatial4j/spatial4j.tsv` for
  `lucene-util`'s `spatial4j_fixtures.rs`. Needs `lucene-spatial-extras` and
  its two third-party jars, Spatial4j 0.8 and s2-geometry-library-java
  1.0.0 (`SPATIAL_EXTRAS_DEPS` in `scripts/lib-lucene-jars.sh`, Apache-2.0).
  Eight spatial contexts (geodetic with each distance formula, longitude
  wrapping, planar unbounded and bounded, Geo3D on the sphere and WGS84),
  160 random shapes each written as factory-call specs (`P`, `R`, `C`, `L`,
  `M`): `toString`, bounding box, center, areas, a buffer; 1000 relations
  and `equals` per context (300 against small boxes and points placed near
  the shape); distances, `pointOnBearing`, distance boxes; `BinaryCodec`
  bytes and read-back; 49 WKT strings per context with Java's exception
  class, message and offset; `DistanceUtils`; geohashes; S2 cell ids,
  levels, tokens, child positions and cell vertices. Run with the trig
  intrinsics off, like `GenGeo3d`. Deterministic (seeded, no index).
- `GenSpatialPrefixTree.java` (M9 T9.5) — no index:
  `spatial_prefix_tree/trees.tsv` for `lucene-util`'s
  `spatial_prefix_tree_fixtures.rs`. Same classpath and JVM flags as
  `GenSpatial4j`. Fourteen trees (`makeSPT`'s geohash, quad, packed quad
  with and without pruning, S2, defaults and `maxDistErr`, over planar and
  Geo3D contexts; S2 at arity 2 and 3 by its constructor): the cells of 70
  random shapes per tree at random detail levels (tokens, leaf flags,
  relations), terms read back with their shapes, prefixes, order,
  relations and children. Both `DateRangePrefixTree`s (Java's hybrid
  calendar and `JAVA_UTIL_TIME_COMPAT_CAL`): parse/format round trips,
  random instants at random levels, month sub-cell counts across the
  Julian/Gregorian change, ranges with their cells, 400 unit/span relations
  and `readCell` round trips. `SpatialArgsParser` and `SpatialOperation`
  over the contexts. Exceptions are recorded as class and message.
  Deterministic (seeded, no index; identity hashes stripped from
  `toString`).
- `GenSpatialStrategies.java` (M9 T9.5), with `SpatialExtrasCorpus.java`
  (the contexts, strategies, field description and question answering it
  shares with `VerifySpatialExtras`) — `spatial_strategies/`: `index/` (400
  documents through every spatial-extras strategy, multi-valued fields, four
  segments with deletions, `NoMergePolicy`), `docs.tsv` (each document's
  `strategy=spec` shapes: `g:`/`t:`/`f:`/`p:` WKT for the geodetic, Geo3D,
  planar and point families, `d:` a date range), `deletes.tsv`, `fields.tsv`
  (every field each spec makes: type, values, tokens -- over 24 tokens the
  count, first three and an FNV-1a hash) and `queries.tsv` (1 901 questions
  and Lucene's answers: `C` constant-score hits as hex bits, `S` scored hits,
  `V` a value source over every document, `H` heatmaps, `F` date facets,
  strategies' `toString`, `E` class and message). Same classpath and JVM
  flags as `GenSpatial4j`. Deterministic (seeded; identity hashes stripped).
  Values are `doubleToRawLongBits`, so the test compares any NaN as NaN
  (x86-64 makes `fff8...`, arm64 `7ff8...`), as the Spatial4j and
  prefix-tree tests do. The benchmark pair's index (`SpatialExtrasMicro
  build`, under `benchmarks/.corpus/spatial-extras`) is not a fixture: it is
  written once on first use and never committed.

## Manifest appenders

`Append*Manifest` programs open an already-generated index **read-only** and
append cross-engine ground truth to its `manifest.properties`, stripping their
own key prefix first so a re-run rewrites the same bytes. They never regenerate
an index, so the committed segment ids do not move — which is why
`scripts/gen-fixtures.sh --append-only` is the safe way to add ground truth to a
committed fixture. Two were added by `c43-final-cleanup`:

- `AppendSpanExtentManifest.java` — real `SpanWeight.getSpans(ctx,
  Postings.POSITIONS)` walked to `NO_MORE_DOCS`/`NO_MORE_POSITIONS`: every
  `(startPosition(), endPosition())` pair, per document, per leaf, for 23
  `SpanQuery` shapes over `multi_segment_scoring_index`. That index is used
  because it is the only Java-written one whose position lists are rich enough
  to separate `NearSpans*`'s forward-only *walk* from a cartesian product —
  `GenMultiSegmentScoring.longBody` puts up to twenty occurrences of one term
  in a document, where `blocktree_index`'s `pos` field has two and the two
  algorithms agree on every query. Each case's query is written in a tiny
  S-expression (`t(field,term)`, `n(slop,inOrder,child,…)`, `o(child,…)`) that
  the Rust test parses with a twin parser, so the recorded query and the tested
  one cannot drift.
- `AppendMultiSegmentFuzzyManifest.java` — `FuzzyQuery` across two segments:
  the rewritten query's own selected terms and boosts (walked out of the
  `BooleanQuery` `BlendedTermQuery.BOOLEAN_REWRITE` produces), each selected
  term's **reader-wide** `docFreq`, and real `IndexSearcher` `TopDocs` as raw
  float bits. Every part of `TopTermsBlendedFreqScoringRewrite` is reader-wide,
  and all of it is invisible on a single segment — which is why every other
  fuzzy fixture here (all over `blocktree_index`) agrees with a per-segment
  implementation.

- `GenMonitor.java` (M13 T13.5a) -- `QueryDecomposer`, `QueryAnalyzer` and the
  `TermWeightor`s over `corpus/monitor-queries.txt`: `monitor/decompose.tsv`,
  `monitor/tree.tsv`, `monitor/weights.tsv`. `MonitorFixtureAccess.java` is the
  package-private bridge (Lucene's `QueryAnalyzer` is package-private); the
  Rust side is `crates/lucene-search/tests/monitor_fixtures.rs`.
- `GenMemoryIndex.java` (M13 T13.5) -- `MemoryIndex` over
  `corpus/memory-index-{docs,queries}.txt` under eight configurations, plus named
  scenarios: `memory_index/*.tsv`. Rust side: `memory_index_fixtures.rs`.
- `GenFacetCounts.java` (M13 T13.4b) -- a 2,400-document, multi-segment index with a
  taxonomy (`facet_counts/index`, `facet_counts/taxo`; deletions, int and float
  associations, dims in non-default index fields) and every public `Facets`
  call of `FastTaxonomyFacetCounts`, `TaxonomyFacet{Int,Float}Associations`
  and `MultiFacets` over match-all and selective queries: `calls.tsv`,
  `search.tsv` (`FacetsCollectorManager.search`), `labels.tsv`
  (`TaxonomyFacetLabels`), `build.tsv` (`FacetsConfig.build` of associations)
  and `errors.tsv` (Java's refusals). Rust side: `facet_counts_fixtures.rs`.
- `GenDrillDown.java` (M13 T13.4c) -- a 4,500-document index in three segments
  (the first wider than `DrillSidewaysScorer`'s 2,048-document window;
  deletions; a dim in its own index field) with a taxonomy (`drill_down/index`,
  `drill_down/taxo`), and `DrillSideways.search` for nine base queries and
  sixteen drill-downs, sequentially, with an executor, with
  `scoreSubDocsAtOnce` and with a `TotalHitCountCollectorManager`:
  `sideways.tsv`; `search(after, ..)`, a filter and topN past `maxDoc`:
  `paging.tsv`; `toString`, rewrite and hits of `DrillDownQuery`,
  `FacetQuery` and `MultiFacetQuery`: `queries.tsv`; Java's refusals:
  `errors.tsv`. Rust side: `drill_down_fixtures.rs`.
- `GenValueFacets.java` (M13 T13.4d1) -- a 1,560-document index in four
  segments with deletions (`value_facets/multi`) and a 250-document
  one-segment index (`value_facets/single`), holding single- and
  multi-valued long, double, float and string doc values, long/double range
  fields and `FacetSetsField`s. Every `Facets` call of
  `LongValueFacetCounts`, `StringValueFacetCounts`, `Long`/`DoubleRangeFacetCounts`
  (field, `ValuesSource`, multi-valued and single-wrapped forms, with and
  without a fast-match query), the range-on-range counters for every
  `QueryType` and `MatchingFacetSetsCounts` over four queries: `facets.tsv`;
  `LongRange`/`DoubleRange.getQuery` (`toString` and hits): `queries.tsv`;
  `DynamicRangeUtil` over the indexes and hand-built arrays: `dynamic.tsv`;
  Java's refusals: `errors.tsv`. Rust side: `value_facets_fixtures.rs`.
- `GenSortedSetFacets.java` (M13 T13.4d2) -- a 1,740-document index in four
  segments with deletions, the last without a facet field
  (`sortedset_facets/multi`), and a 300-document one-segment index
  (`sortedset_facets/single`), facets through `SortedSetDocValuesFacetField`
  (flat, multi-valued, hierarchical, a dim of about 3,000 values, a dim in its
  own index field). `DefaultSortedSetDocValuesReaderState`'s dims, ranges and
  trees: `state.tsv`; every `Facets` call of
  `SortedSetDocValuesFacetCounts` and `ConcurrentSortedSetDocValuesFacetCounts`
  over every document and four queries: `facets.tsv`; `DrillSideways` over the
  state: `sideways.tsv`; the `Sort` overloads of
  `FacetsCollectorManager.search`/`searchAfter` and `DrillSideways.search`:
  `sorted.tsv`; `RandomSamplingFacetsCollector`'s samples per seed and its
  `amortizeFacetCounts`: `sampling.tsv`; Java's refusals: `errors.tsv`. Rust
  side: `sortedset_facets_fixtures.rs`.
- `GenTaxonomyUtils.java` (M13 T13.4d2) -- a source index and taxonomy
  (`taxonomy_utils/src`) and a destination whose ordinals all differ
  (`taxonomy_utils/dest`). `TaxonomyMergeUtils.merge` of one into a copy of
  the other: `merge.tsv`; `OrdinalMappingLeafReader` over each source leaf:
  `mapping.tsv`; `PrintTaxonomyStats` of the merged taxonomy:
  `stats.txt`, `stats_tree.txt`; `ReindexingEnrichedDirectoryTaxonomyWriter`
  (`taxonomy_utils/enriched/taxo`): `enriched.tsv`; `SearcherTaxonomyManager`
  near-real-time and over directories: `manager.tsv`. Rust side:
  `taxonomy_utils_fixtures.rs`.
