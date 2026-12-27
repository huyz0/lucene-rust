# Reader behavior fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="oreadtest-oreadtest_recorder"></a>
## Oreadtest recorder

Six successful callbacks append field number, type and formatted value, including debug rendering for binary input. The log grows with delivered fields and encoded bytes.

Test fixture observes visitation and number remapping. It does not exercise refusal, early termination or callback errors.

**Compared paths** · reader/tests.rs:122–145 ↔ StoredFieldVisitor.java:50–84

**Commits** · `2066cf8ba`

- tests.rs L122 (`crates/lucene-search/src/reader/tests.rs#L122`) · M80550, M80551, M80552, M80553, M80554, M80555

<a id="oreadtest-oreadtest_materialized"></a>
## Oreadtest materialized

Check mismatched column lengths, before-first sentinels, per-occurrence offsets and empty payloads, position overrun, skipping, repeated exhaustion, column extraction and a terminal dummy impact with maximal frequency.

Small in-memory cases. Rust behavior at undefined cursor positions is local to this fixture.

**Compared paths** · reader/tests.rs:153–211 ↔ PostingsEnum.java:34–100, SlowImpactsEnum.java:37–108

**Commits** · `2066cf8ba`

- tests.rs L153 (`crates/lucene-search/src/reader/tests.rs#L153`) · M80556

<a id="oreadtest-oreadtest_vectermsenum"></a>
## Oreadtest vectermsenum

Mock a sorted enumeration with clamped sequential movement, borrowed current bytes and logarithmic lower-bound seek returning all three statuses. A term has one document at its ordinal and frequency two.

The mock ignores requested flags and never reaches a real postings block.

**Compared paths** · reader/tests.rs:222–254 ↔ TermsEnum.java:48–95,119–177

**Commits** · `2066cf8ba`

- tests.rs L222 (`crates/lucene-search/src/reader/tests.rs#L222`) · M80557, M80558, M80559, M80560, M80561, M80562

<a id="oreadtest-oreadtest_vecterms"></a>
## Oreadtest vecterms

Return a fresh mock cursor. Number of terms, summed document frequencies and document count coincide, total frequency is twice the count, and only frequencies are advertised. Metadata reads take constant work.

Assumes disjoint single-document terms. No missing per-term frequencies are modeled.

**Compared paths** · reader/tests.rs:258–287 ↔ Terms.java:49,103–136

**Commits** · `2066cf8ba`

- tests.rs L258 (`crates/lucene-search/src/reader/tests.rs#L258`) · M80563, M80564, M80565, M80566, M80567, M80568, M80569, M80570, M80571

<a id="oreadtest-oreadtest_defaults"></a>
## Oreadtest defaults

Exercise minimum and maximum including empty maximum, missed exact seek, unsupported ordinals, dummy impacts, statistics and automaton intersection restricted to keys strictly after the supplied start.

Six-key fixture over the mock. It does not check codec seek costs or block-level impacts.

**Compared paths** · reader/tests.rs:291–320 ↔ Terms.java:64–94,143–218, TermsEnum.java:64–95, SlowImpactsEnum.java:82–108

**Commits** · `2066cf8ba`

- tests.rs L291 (`crates/lucene-search/src/reader/tests.rs#L291`) · M80572

<a id="oreadtest-oreadtest_every_status"></a>
## Oreadtest every status

A logging filter emits and seeks after apple, rejects fig, rejects and seeks after foo, ends at zoo and otherwise accepts. Seek targets advance to the f and x prefixes.

The fixture records each candidate visited, including rejections. Forward progress assumes the prescribed dictionary.

**Compared paths** · reader/tests.rs:328–348 ↔ FilteredTermsEnum.java:51–122,223–268

**Commits** · `2066cf8ba`

- tests.rs L328 (`crates/lucene-search/src/reader/tests.rs#L328`) · M80573, M80574

<a id="oreadtest-oreadtest_filtered_statuses"></a>
## Oreadtest filtered statuses

Start at a and verify four inspected terms yield only apple. Exercise failed external seeks and ordinal access, a missing initial target, delegated metadata, postings and impacts. Extra filters pass everything or jump beyond the last key.

Short deterministic sequence. There is no stress on repeated seeks through a large dictionary.

**Compared paths** · reader/tests.rs:352–403 ↔ FilteredTermsEnum.java:155–218,223–268

**Commits** · `2066cf8ba`

- tests.rs L352 (`crates/lucene-search/src/reader/tests.rs#L352`) · M80575, M80576, M80577, M80578

<a id="oreadtest-oreadtest_cache"></a>
## Oreadtest cache

Check key identity and hashing across clones, then observe listener counts after dropping reader and segment owners separately. Different increments distinguish reader and core notifications.

Tests prescribed destruction order. Concurrent close and prolonged core key retention are outside these assertions.

**Compared paths** · reader/tests.rs:410–441 ↔ IndexReader.java:115–149,246–263,383–392

**Commits** · `2066cf8ba`

- tests.rs L410 (`crates/lucene-search/src/reader/tests.rs#L410`) · M80579

<a id="oreadtest-oreadtest_reader_defaults"></a>
## Oreadtest reader defaults

Use three leaves and two deletions to check counts, invalid document IDs, stored document d7 and vectors across a leaf boundary, missing statistics and term existence.

One fixed layout. This tests mapping and aggregate results without measuring repeated lookup work.

**Compared paths** · reader/tests.rs:444–481 ↔ BaseCompositeReader.java:116–138,171–268, IndexReader.java:330–372

**Commits** · `2066cf8ba`

- tests.rs L444 (`crates/lucene-search/src/reader/tests.rs#L444`) · M80580

<a id="oreadtest-oreadtest_field_numbers"></a>
## Oreadtest field numbers

Apply collisions and repeated names to get field numbers 0,1,2,9. Remap x and y by name from 0,1 to 6,5 across all six visitor callbacks and retain an unknown number.

Conflicts use compatible definitions. No independent schema or absent-name collision is exercised.

**Compared paths** · reader/tests.rs:484–535 ↔ FieldInfos.java:745–811, SlowCompositeCodecReaderWrapper.java:163–202

**Commits** · `2066cf8ba`

- tests.rs L484 (`crates/lucene-search/src/reader/tests.rs#L484`) · M80581, M80582

<a id="oreadtest-oreadtest_segment_positions"></a>
## Oreadtest segment positions

Exercise sparse numeric positioning and cost, norms, missing or mistyped fields, sorted dictionary boundaries, multivalued consumption and retries, singleton behavior, binary values and a six-point estimate.

Small fixture. Bulk consumption by take methods is a Rust extension and the assertions exercise only selected row shapes.

**Compared paths** · reader/tests.rs:542–634 ↔ CodecReader.java:118–265, SortedSetDocValues.java:43–95, PointValues.java:414–435

**Commits** · `0c4506da7`, `2066cf8ba`, `8b86fcb6f`, `9cadb54e4`

- tests.rs L542 (`crates/lucene-search/src/reader/tests.rs#L542`) · M80583

<a id="oreadtest-oreadtest_point_recorders"></a>
## Oreadtest point recorders

An inside-cell stub ignores visits for estimation. A recording visitor keeps one ID per callback and sums requested growth. Both accept packed and unpacked callbacks.

Recording storage scales with visits. The ID log does not distinguish the two callback formats.

**Compared paths** · reader/tests.rs:623–652 ↔ PointValues.java:294–355,414–435

**Commits** · `2066cf8ba`, `9cadb54e4`

- tests.rs L623 (`crates/lucene-search/src/reader/tests.rs#L623`) · M80584, M80585, M80586, M80587, M80588, M80589, M80590

<a id="oreadtest-oreadtest_filter_overrides"></a>
## Oreadtest filter overrides

Use a filter with live IDs 1,3,5, redirected stored-document reads and suppressed vectors. Compare ordinary forwarding, counts, misses, cache helper policy and overrides on leaf and codec forms.

These fixed IDs and altered callbacks are mock behavior. This does not exercise writer-side consumption of wrappers.

**Compared paths** · reader/tests.rs:665–760 ↔ FilterLeafReader.java:342–479, FilterCodecReader.java:64–159

**Commits** · `2066cf8ba`

- tests.rs L665 (`crates/lucene-search/src/reader/tests.rs#L665`) · M80591, M80592, M80593, M80594

<a id="oreadtest-oreadtest_access_filters"></a>
## Oreadtest access filters

Check delegated term capabilities, statistics, intersection, frequency and offsets on quick, then movement and value or ordinal access through the document-value wrappers.

Selected present keys and rows establish forwarding intent. Sparse block boundaries and delegate replacement are outside the fixture.

**Compared paths** · reader/tests.rs:763–845 ↔ FilterLeafReader.java:97–317, CodecReader.java:118–215

**Commits** · `2066cf8ba`

- tests.rs L763 (`crates/lucene-search/src/reader/tests.rs#L763`) · M80595

<a id="oreadtest-oreadtest_filter_directory"></a>
## Oreadtest filter directory

The identity hook returns the same shared leaf. Verify three leaves, 15 total documents, 13 live, a distinct cache key, the version and an unchanged directory.

The no-change path does not exercise replacement of individual segments or distinct wrapping policies.

**Compared paths** · reader/tests.rs:850–875 ↔ FilterDirectoryReader.java:50–91,112–196

**Commits** · `2066cf8ba`, `2fb6707cd`

- tests.rs L850 (`crates/lucene-search/src/reader/tests.rs#L850`) · M80596, M80597

<a id="oreadtest-oreadtest_timeout"></a>
## Oreadtest timeout

Check negative duration disables timeout, zero duration expires after a brief sleep, and a one-minute allowance initially permits work.

Clock-dependent test intent only. No timing measurement was taken.

**Compared paths** · reader/tests.rs:882–889 ↔ QueryTimeoutImpl.java:38–68

**Commits** · `2066cf8ba`

- tests.rs L882 (`crates/lucene-search/src/reader/tests.rs#L882`) · M80598

<a id="oreadtest-oreadtest_exitable"></a>
## Oreadtest exitable

Probe expiry before and during point traversal with a crossing visitor counting both visit forms. Check growth, point metadata, vector ordinal mapping and sampled checks, term statistics, seeks and intersection, doc-value movement and cache delegation.

The Rust fixture obtains the point wrapper before the failing traversal. It samples selected expiry boundaries and does not establish a uniform work limit.

**Compared paths** · reader/tests.rs:892–1041 ↔ ExitableDirectoryReader.java:82–87,624–697,799–858,900–935

**Commits** · `2066cf8ba`, `2fb6707cd`, `9cadb54e4`

- tests.rs L892 (`crates/lucene-search/src/reader/tests.rs#L892`) · M80599, M80600, M80601, M80602

<a id="oreadtest-oreadtest_multi_reader"></a>
## Oreadtest multi reader

Combine a leaf and composite, check the boundary at six and invalid document IDs, inspect child handles and cache eligibility, then order by size and verify nested depth-first leaf bases 0,6,9.

Only valid child indices are passed to reader_base. The layout has no zero-length leaf.

**Compared paths** · reader/tests.rs:1048–1086 ↔ MultiReader.java:49–97, BaseCompositeReader.java:63–112,261–287

**Commits** · `2066cf8ba`

- tests.rs L1048 (`crates/lucene-search/src/reader/tests.rs#L1048`) · M80603

<a id="oreadtest-oreadtest_multi_values"></a>
## Oreadtest multi values

Test leaf switching by advance and exact positioning, backward and out-of-range restrictions, exhaustion, missing rows, KILO global ordinal lookup, tag insertion points, and empty, absent or singleton inputs.

Selected rows have exact expected values. For rank at document 12 the condition only tests absence or nonnegative value, with a fallback on error.

**Compared paths** · reader/tests.rs:1089–1218 ↔ MultiDocValues.java:54–165,640–813,823–944, GenReaderApi.java:136,181–185

**Commits** · `2066cf8ba`

- tests.rs L1089 (`crates/lucene-search/src/reader/tests.rs#L1089`) · M80604

<a id="oreadtest-oreadtest_multi_terms"></a>
## Oreadtest multi terms

Probe single-leaf dictionary size 13, aggregate feature flags, rewind after an end seek, quick at document 7 and position 3, offsets and indexed field collection.

Offsets are asserted on the Rust positions request. Java defines a separate offset flag. One fixture cannot establish unrequested data across codecs.

**Compared paths** · reader/tests.rs:1221–1246 ↔ MultiTerms.java:70–126,181–252, MultiTermsEnum.java:320–355, PostingsEnum.java:46–68

**Commits** · `2066cf8ba`

- tests.rs L1221 (`crates/lucene-search/src/reader/tests.rs#L1221`) · M80605

<a id="oreadtest-oreadtest_parallel"></a>
## Oreadtest parallel

Exercise empty and mismatched reader arrangements, incompatible lengths, sort or leaf order, cache helper choices with different input counts, and lookups for absent doc values, norms, points and vectors.

Fixed layouts exercise validation and dispatch. Distinct stored-only schema conflicts and duplicate vector precedence are outside this case.

**Compared paths** · reader/tests.rs:1249–1328 ↔ ParallelLeafReader.java:82–175,302–375, ParallelCompositeReader.java:67–177

**Commits** · `2066cf8ba`

- tests.rs L1249 (`crates/lucene-search/src/reader/tests.rs#L1249`) · M80606

<a id="oreadtest-oreadtest_slow_composite"></a>
## Oreadtest slow composite

Check empty, singleton and combined codec views, caches, invalid IDs and missing fields, global point IDs and growth, and vector shape, values and invalid ordinal handling. Constant relations with ignored visits give inside, outside and crossing estimates of 15,0,8.

The relation stub is independent of coordinates. No selective mixed-cell estimate is checked.

**Compared paths** · reader/tests.rs:1331–1397 ↔ SlowCompositeCodecReaderWrapper.java:111–208,556–693, PointValues.java:414–435

**Commits** · `2066cf8ba`, `9cadb54e4`

- tests.rs L1331 (`crates/lucene-search/src/reader/tests.rs#L1331`) · M80607, M80608, M80609, M80610

<a id="oreadtest-oreadtest_sorting"></a>
## Oreadtest sorting

Check invalid permutations, no-sort delegation, rank ordering, four tag selectors, reverse numeric maximum and optional binary ordering. Probe remapped accessors, q-prefix intersection, dimensions and a bad vector ordinal.

Small maps and selected missing-value policies. No large permutation or repeated-access measurements.

**Compared paths** · reader/tests.rs:1400–1593 ↔ SortingCodecReader.java:170–209,244–381,390–435,525–530,639–706

**Commits** · `2066cf8ba`, `f2a2bc9af`

- tests.rs L1400 (`crates/lucene-search/src/reader/tests.rs#L1400`) · M80611

<a id="oreadtest-oreadtest_merge_hooks"></a>
## Oreadtest merge hooks

Build a linear-size reverse permutation and an atomic counter returning each input unchanged. Exercise default preparation, sorted wrapping, empty reversal and two-input reversal with 11 global documents and d10 first.

Tests prepared views and endpoint mappings. No full writer merge is invoked.

**Compared paths** · reader/tests.rs:1598–1642 ↔ MergePolicy.java:293–319, IndexWriter.java:5622–5703

**Commits** · `2066cf8ba`

- tests.rs L1598 (`crates/lucene-search/src/reader/tests.rs#L1598`) · M80612, M80613, M80614

<a id="oreadtest-oreadtest_segment_shapes"></a>
## Oreadtest segment shapes

Probe singleton set and sparse norm costs, empty and truncated presence sets and movement around sparse IDs 2,5,64,65,130. Check invalid and repeated targets, unpositioned postings errors, implicit unit frequency and aggregate totals.

Covers selected bit boundaries, small sparse shapes and a synthetic malformed input. Production cache sizing is outside these checks.

**Compared paths** · reader/tests.rs:1649–1737 ↔ CodecReader.java:118–215, IndexedDISI.java:520–655, PostingsEnum.java:46–100

**Commits** · `01ce80dd9`, `2066cf8ba`, `88d992b2c`, `be1ceba52`

- tests.rs L1649 (`crates/lucene-search/src/reader/tests.rs#L1649`) · M80615

<a id="oreadtest-oreadtest_delegate_presence"></a>
## Oreadtest delegate presence

Exercise accessor availability through forwarding wrappers, generic segment and composite views and the no-deletions path.

Primarily presence checks. Detailed value and ordinal equivalence require separate assertions.

**Compared paths** · reader/tests.rs:1740–1765 ↔ FilterLeafReader.java:342–479, FilterCodecReader.java:64–134

**Commits** · `2066cf8ba`

- tests.rs L1740 (`crates/lucene-search/src/reader/tests.rs#L1740`) · M80616

<a id="oreadtest-oreadtest_initial_seek"></a>
## Oreadtest initial seek

An always-accept filter verifies inclusive initial seek at foo. A two-alternative regular expression rejects the viable but incomplete prefix fo.

A tiny lexicon checks acceptance versus continuation. No transition count is measured.

**Compared paths** · reader/tests.rs:1768–1788 ↔ FilteredTermsEnum.java:51–122,223–268, Terms.java:64–94

**Commits** · `2066cf8ba`

- tests.rs L1768 (`crates/lucene-search/src/reader/tests.rs#L1768`) · M80617, M80618

<a id="oreadtest-oreadtest_huge_reader"></a>
## Oreadtest huge reader

Model a very large live document count just below the signed integer limit, one leaf at ordinal and base zero, and no cache helper. The synthetic topology has fixed size.

Test input only. This batch stops before the downstream assertions using this reader.

**Compared paths** · reader/tests.rs:1794–1809 ↔ IndexReader.java:330–344,409–431, LeafReader.java:60–78

**Commits** · `2066cf8ba`

- tests.rs L1794 (`crates/lucene-search/src/reader/tests.rs#L1794`) · M80619, M80620, M80621, M80622

<a id="oreadtest-oreadtest_huge_leaf"></a>
## Oreadtest huge leaf

Expose supplied metadata, no deletion mask, no terms and absent numeric, binary, sorted and sorted-numeric values with constant work even for the synthetic huge document count.

These stubs allocate no column data. Remaining trait methods are beyond the batch boundary.

**Compared paths** · reader/tests.rs:1813–1836 ↔ LeafReader.java:135,175–194,399–409

**Commits** · `2066cf8ba`

- tests.rs L1813 (`crates/lucene-search/src/reader/tests.rs#L1813`) · M80623, M80624, M80625, M80626, M80627, M80628, M80629

