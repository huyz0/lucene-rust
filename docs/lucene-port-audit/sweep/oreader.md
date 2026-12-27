# Reader adapters and fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="oreader-oreader_text_core"></a>
## Oreader text core

Read segment metadata, resolve compound or independent entries and updated generation names, index field metadata and initialize typed text readers. Rust holds file bytes and separate offsets for later rebinding.

Opening cost includes copying compound members and initial field scans. Search forms have their own lifetime.

**Compared paths** · directory_reader/simpletext.rs:42–207 ↔ SimpleTextCodec.java:39–108, SegmentCoreReaders.java:74–149, SegmentReader.java:181–209

**Commits** · `ac04e49f8`, `d261ab038`

- simpletext.rs L42 (`crates/lucene-search/src/directory_reader/simpletext.rs#L42`) · M72911

<a id="oreader-oreader_text_files"></a>
## Oreader text files

Resolve the named file or return an explicit error. Integrity checks traverse the cached entries and validate checksums with a special footer case.

Integrity here concerns the loaded file set.

**Compared paths** · directory_reader/simpletext.rs:209–229 ↔ SegmentReader.java:400–404, SimpleTextFieldsReader.java:94–111

**Commits** · `ac04e49f8`

- simpletext.rs L209 (`crates/lucene-search/src/directory_reader/simpletext.rs#L209`) · M72912, M72913

<a id="oreader-oreader_text_stored"></a>
## Oreader text stored

Rebind stored and optional term-vector readers to original data with shared offsets for the requested document. Java supplies cloned readers over shared files.

Value decoding depends on the visitor.

**Compared paths** · directory_reader/simpletext.rs:231–240,257–271 ↔ CodecReader.java:88–117, SegmentReader.java:252–265

**Commits** · `ac04e49f8`

- simpletext.rs L231 (`crates/lucene-search/src/directory_reader/simpletext.rs#L231`) · M72914, M72916

<a id="oreader-oreader_text_values"></a>
## Oreader text values

Check field metadata and requested type or norms flags. Resolve generation -1 as the base and updated generations in radix 36, then pair the selected reader with bytes.

Lookup requires the selected file to exist. Norms use a separate file.

**Compared paths** · directory_reader/simpletext.rs:242–255,273–285,327–336,363–374 ↔ CodecReader.java:150–221, SegmentReader.java:181–209

**Commits** · `ac04e49f8`

- simpletext.rs L242 (`crates/lucene-search/src/directory_reader/simpletext.rs#L242`) · M72915, M72917, M72920, M72923

<a id="oreader-oreader_text_vectors_points"></a>
## Oreader text vectors points

Dimension metadata gates point and vector retrieval. Bind indexed field metadata to its data file when present.

Reader views precede any query traversal.

**Compared paths** · directory_reader/simpletext.rs:287–325 ↔ CodecReader.java:223–267

**Commits** · `ac04e49f8`

- simpletext.rs L287 (`crates/lucene-search/src/directory_reader/simpletext.rs#L287`) · M72918, M72919

<a id="oreader-oreader_text_stats"></a>
## Oreader text stats

Seek exact term to obtain document frequency or zero, read aggregate frequencies and document counts for a present field.

Segment statistics precede live-doc filtering.

**Compared paths** · directory_reader/simpletext.rs:338–360 ↔ SimpleTextFieldsReader.java:116–152, CodecReader.java:118–132

**Commits** · `ac04e49f8`

- simpletext.rs L338 (`crates/lucene-search/src/directory_reader/simpletext.rs#L338`) · M72921, M72922

<a id="oreader-oreader_text_leaf"></a>
## Oreader text leaf

Validate live bit length and population against deletion metadata then construct the text leaf with separate reader and core state and empty binary forms.

No live file needed for undeleted segments.

**Compared paths** · directory_reader/simpletext.rs:377–398,466–537 ↔ SegmentReader.java:81–124,330–376

**Commits** · `ac04e49f8`, `774c47c43`, `d584d7192`

- simpletext.rs L377 (`crates/lucene-search/src/directory_reader/simpletext.rs#L377`) · M72924, M72926

<a id="oreader-oreader_text_exists"></a>
## Oreader text exists

Select norms, vector documents or typed doc values. Rust collapses empty and full cases and fills a bounded per-document bitset from sparse iterators. Java exposes the selected iterator.

Partial sets need space proportional to maxDoc in bits.

**Compared paths** · directory_reader/simpletext.rs:404–464,544–582 ↔ FieldExistsQuery.java:165–213

**Commits** · `ac04e49f8`, `774c47c43`

- simpletext.rs L404 (`crates/lucene-search/src/directory_reader/simpletext.rs#L404`) · M72925, M72927, M72928

<a id="oreader-oreader_text_forms"></a>
## Oreader text forms

Inspect each cached form, build on a miss and retain successful optional results in one-time cells. Convert encoding failures to reader errors. Java selects text components directly.

Build work happens before cell installation. Reuse concerns a successful result.

**Compared paths** · directory_reader/simpletext_search.rs:84–149 ↔ SegmentCoreReaders.java:95–139, SimpleTextCodec.java:57–108

**Commits** · `d261ab038`

- simpletext_search.rs L84 (`crates/lucene-search/src/directory_reader/simpletext_search.rs#L84`) · M72929, M72930, M72931, M72932, M72933, M72934, M72935

<a id="oreader-oreader_text_postings"></a>
## Oreader text postings

Traverse text fields, terms and postings, reconstruct frequencies, position metadata, payloads and dense norm columns, then write and reopen binary postings. Java retains text offsets and seeks the term index.

Cold work follows total posting and position volume plus per-field norm lengths.

**Compared paths** · directory_reader/simpletext_search.rs:168–290 ↔ SimpleTextFieldsReader.java:75–152, SegmentCoreReaders.java:95–112

**Commits** · `d261ab038`

- simpletext_search.rs L168 (`crates/lucene-search/src/directory_reader/simpletext_search.rs#L168`) · M72937

<a id="oreader-oreader_text_point_forms"></a>
## Oreader text point forms

A crossing visitor collects document IDs with packed values for every indexed point, which are written into binary trees for subsequent lookup.

Transient storage follows total packed point volume.

**Compared paths** · directory_reader/simpletext_search.rs:293–326,518–530 ↔ SegmentCoreReaders.java:130–134, CodecReader.java:223–232

**Commits** · `d261ab038`

- simpletext_search.rs L293 (`crates/lucene-search/src/directory_reader/simpletext_search.rs#L293`) · M72938, M72942, M72943, M72944

<a id="oreader-oreader_text_value_forms"></a>
## Oreader text value forms

Resolve generation files and assemble typed numeric, binary and ordinal columns for encoding, flattening document and value lists and checking missing ordinals. Parse encoded metadata for the shared search path.

Working storage includes assembled fields through the write. Skip metadata depends on column type.

**Compared paths** · directory_reader/simpletext_search.rs:330–446,495–508 ↔ SimpleTextDocValuesReader.java:161–195,375–406

**Commits** · `d261ab038`

- simpletext_search.rs L330 (`crates/lucene-search/src/directory_reader/simpletext_search.rs#L330`) · M72939, M72941

<a id="oreader-oreader_text_access"></a>
## Oreader text access

Expose shared binary-compatible fields or the ordinary segment reader and obtain optional point data through the text cache.

Cost depends on which forms have already been built.

**Compared paths** · directory_reader/simpletext_search.rs:539–558 ↔ SegmentReader.java:268–293

**Commits** · `d261ab038`, `daf328d9e`

- simpletext_search.rs L539 (`crates/lucene-search/src/directory_reader/simpletext_search.rs#L539`) · M72945, M72946

<a id="oreader-oreader_text_fixture"></a>
## Oreader text fixture

Fixture helpers and assertions compare flushed and merged term statistics, documents, frequencies, positions and payloads across native and converted forms and check point laziness.

Source-level test intent only.

**Compared paths** · directory_reader/simpletext_search.rs:594–684 ↔ SimpleTextFieldsReader.java:75–152, SegmentReader.java:268–293

**Commits** · `d261ab038`

- simpletext_search.rs L594 (`crates/lucene-search/src/directory_reader/simpletext_search.rs#L594`) · M72948, M72949

<a id="oreader-oreader_store_run"></a>
## Oreader store run

Generate a monotonic relaxed serial for cached reader identity. A run reuses its chunk for contained documents and may load up to 1 MiB on reads one to eight documents apart in either direction, forwarding the selected visitor.

Other reads, including text documents, use the segment visitor. Java retains chunk decoder state.

**Compared paths** · directory_reader/stored_files.rs:29–32,57–97 ↔ Lucene90CompressingStoredFieldsReader.java:673–724

**Commits** · `3c1e963cc`, `e64a05ffd`

- stored_files.rs L29 (`crates/lucene-search/src/directory_reader/stored_files.rs#L29`) · M72950, M72951

<a id="oreader-oreader_store_prefetch"></a>
## Oreader store prefetch

Bind a reader, advise requested chunk ranges, remember 16 recent addresses per thread and consult residency for ranges up to 256 KiB. Java checks a reader-local block ID cache before prefetch.

Depends on read advice and backing input. Hints do not guarantee residency.

**Compared paths** · directory_reader/stored_files.rs:122–176 ↔ Lucene90CompressingStoredFieldsReader.java:657–670

**Commits** · `3c1e963cc`, `08765a319`

- stored_files.rs L122 (`crates/lucene-search/src/directory_reader/stored_files.rs#L122`) · M72952, M72953, M72954

<a id="oreader-oreader_store_reader"></a>
## Oreader store reader

Open metadata on demand, cache a detached reader and rebind data and index views per request. Debug output reports suffix and initialization state.

Failures leave metadata uninstalled.

**Compared paths** · directory_reader/stored_files.rs:179–206 ↔ SegmentReader.java:262–265, Lucene90CompressingStoredFieldsReader.java:729–732

**Commits** · `3c1e963cc`, `411701a26`

- stored_files.rs L179 (`crates/lucene-search/src/directory_reader/stored_files.rs#L179`) · M72955, M72956

<a id="oreader-oreader_vector_group"></a>
## Oreader vector group

Extract format and suffix, compare them against file names and visit instances matching included visible vector fields. Detect absent instances or missing flat fields for fallback. Java builds the field-to-reader map while opening.

Selection may inspect fields per instance. Missing attributes broaden the initial selection.

**Compared paths** · directory_reader/vector_files.rs:3–22,119–170 ↔ PerFieldKnnVectorsFormat.java:206–233,270–275

**Commits** · `33d52ed0d`

- vector_files.rs L3 (`crates/lucene-search/src/directory_reader/vector_files.rs#L3`) · M73052, M73053, M73058, M73059

<a id="oreader-oreader_vector_warm"></a>
## Oreader vector warm

Enumerate search byte ranges including metadata, eager disk inputs and auxiliary codes. Warming separately selects nonempty random-access data within policy limits.

Host-specific pinning and warming. Returned slices borrow files.

**Compared paths** · directory_reader/vector_files.rs:24–109 ↔ PerFieldKnnVectorsFormat.java:206–233,296–303

**Commits** · `33d52ed0d`, `61b469070`, `3d61aaa09`, `70ee0fe7d`

- vector_files.rs L24 (`crates/lucene-search/src/directory_reader/vector_files.rs#L24`) · M73054, M73055, M73056, M73057

<a id="oreader-oreader_vector_cache"></a>
## Oreader vector cache

Open flat metadata, resolve similarities and cache a detached reader reattached with data and context on demand. Cache optional graph metadata only after the file pair is checked.

Shared metadata is per codec instance.

**Compared paths** · directory_reader/vector_files.rs:174–216 ↔ PerFieldKnnVectorsFormat.java:206–233,286–303

**Commits** · `3d61aaa09`, `d584d7192`

- vector_files.rs L174 (`crates/lucene-search/src/directory_reader/vector_files.rs#L174`) · M73060, M73061

<a id="oreader-oreader_vector_fallback_fixture"></a>
## Oreader vector fallback fixture

Fixture changes the suffix on a cloned field, expects a fallback signal and checks full range enumeration and vector reader availability.

Intent only. Rust fallback extends the Java format mapping.

**Compared paths** · directory_reader/vector_files.rs:230–285 ↔ PerFieldKnnVectorsFormat.java:206–233

**Commits** · `33d52ed0d`

- vector_files.rs L230 (`crates/lucene-search/src/directory_reader/vector_files.rs#L230`) · M73062

<a id="oreader-oreader_test_open"></a>
## Oreader test open

Real fixture assertions check leaf bases, available postings, descending term scores, exact term counts including absent terms, compound slices and the expected ID hit.

Intent only. The first test asserts ordering without cross-reader score bit comparisons.

**Compared paths** · directory_reader/tests.rs:8–44,125–142,720–752 ↔ BaseCompositeReader.java:197–206, SegmentCoreReaders.java:82–102

**Commits** · `cf85e49ba`

- tests.rs L8 (`crates/lucene-search/src/directory_reader/tests.rs#L8`) · M72957, M72958, M72962, M72984

<a id="oreader-oreader_test_visibility"></a>
## Oreader test visibility

A spy checks selection and string callbacks for an all-hidden view. Other assertions address field metadata, term statistics, values, norms, empty selections and invalid view sizes.

Intent only. Field visibility is a Rust extension.

**Compared paths** · directory_reader/tests.rs:54–120 ↔ FilterLeafReader.java:342–363,400–437

**Commits** · `cf85e49ba`

- tests.rs L54 (`crates/lucene-search/src/directory_reader/tests.rs#L54`) · M72959, M72960, M72961

<a id="oreader-oreader_test_document"></a>
## Oreader test document

Compare direct stored decoding and owned documents including missing and out-of-bounds cases. A six-type visitor captures values for ascending, descending, alternating-end and adjacent reads.

Test intent only. Comparisons use the local codec.

**Compared paths** · directory_reader/tests.rs:149–249 ↔ CodecReader.java:88–104, Lucene90CompressingStoredFieldsReader.java:695–724

**Commits** · `cf85e49ba`, `e64a05ffd`

- tests.rs L149 (`crates/lucene-search/src/directory_reader/tests.rs#L149`) · M72963, M72964, M72965, M72966, M72967, M72968, M72969, M72970, M72971

<a id="oreader-oreader_test_stored_only"></a>
## Oreader test stored only

Helpers construct stored-only title fields, temporary directories and commits. Assertions check loose and compound file shapes, document counts and absent postings and deletions.

Intent only. Compound comparison does not assert every field metadata value.

**Compared paths** · directory_reader/tests.rs:252–446,873–951,1586–1588 ↔ SegmentCoreReaders.java:82–119, SegmentReader.java:81–114

**Commits** · `cf85e49ba`

- tests.rs L252 (`crates/lucene-search/src/directory_reader/tests.rs#L252`) · M72972, M72973, M72987, M72988, M72989, M73016

<a id="oreader-oreader_test_file_groups"></a>
## Oreader test file groups

Fixtures expect typed errors on truncated compound components, missing field metadata and incomplete posting, norm, stored and term-vector groups, including observed member counts.

Intent only. Exact exception types are implementation specific.

**Compared paths** · directory_reader/tests.rs:453–573,758–871,1446–1489,2274–2291 ↔ SegmentCoreReaders.java:82–146

**Commits** · `cf85e49ba`, `8d85cb797`

- tests.rs L453 (`crates/lucene-search/src/directory_reader/tests.rs#L453`) · M72974, M72975, M72985, M72986, M73012, M73013, M73040

<a id="oreader-oreader_test_bases"></a>
## Oreader test bases

Read fixture commits, duplicate a segment and vary the reusable maxDoc counters to assert cumulative bases and a checked aggregate limit.

Intent only. Synthetic counters avoid huge files.

**Compared paths** · directory_reader/tests.rs:580–623,676–682 ↔ BaseCompositeReader.java:78–107

**Commits** · `cf85e49ba`

- tests.rs L580 (`crates/lucene-search/src/directory_reader/tests.rs#L580`) · M72976, M72977, M72981, M72982

<a id="oreader-oreader_test_live"></a>
## Oreader test live

Check replacement masks, retained originals, cardinality and invalid shapes plus live bits and posting inputs from a real deletion fixture.

Intent only. Host masks are additional Rust entry points.

**Compared paths** · directory_reader/tests.rs:628–674,690–711 ↔ SegmentReader.java:131–154,214–216,240–248

**Commits** · `cf85e49ba`, `0a49af2b9`, `263e1a560`

- tests.rs L628 (`crates/lucene-search/src/directory_reader/tests.rs#L628`) · M72978, M72979, M72980, M72983

<a id="oreader-oreader_test_refresh_race"></a>
## Oreader test refresh race

A directory wrapper changes listings after an attempted open, logs metadata reads and delegates unrelated operations. Three commits exercise retry into the newer generation, original core reuse and reporting the first failure when progress stops.

Intent only. Deterministic listing simulation.

**Compared paths** · directory_reader/tests.rs:980–1095 ↔ SegmentInfos.java:838–906

**Commits** · `92d8abbb6`

- tests.rs L980 (`crates/lucene-search/src/directory_reader/tests.rs#L980`) · M72991, M72992, M72993, M72994, M72995, M72996, M72997, M72998, M72999, M73000, M73001

<a id="oreader-oreader_test_refresh"></a>
## Oreader test refresh

Exercise unchanged reader, added segments, deletion-only refresh, forced open on updated values, reuse across unchanged generations and supplied commit information. Removed files and Arc identity assertions distinguish reuse.

Intent only. Generation bump fixture checks attempted reopen.

**Compared paths** · directory_reader/tests.rs:957–968,1104–1333 ↔ StandardDirectoryReader.java:288–348, SegmentReader.java:131–161

**Commits** · `cf85e49ba`

- tests.rs L957 (`crates/lucene-search/src/directory_reader/tests.rs#L957`) · M72990, M73002, M73003, M73004, M73005, M73006, M73007, M73008

<a id="oreader-oreader_test_norms"></a>
## Oreader test norms

Compare rankings and matched document sets with real norms versus absent norms, check unavailable fields and exercise suffix extraction for loose, compound and per-field names.

Intent only. Fixture ranking is data dependent.

**Compared paths** · directory_reader/tests.rs:1343–1440 ↔ CodecReader.java:211–219, TermQuery.java:60–74, PerFieldKnnVectorsFormat.java:365–373

**Commits** · `cf85e49ba`

- tests.rs L1343 (`crates/lucene-search/src/directory_reader/tests.rs#L1343`) · M73009, M73010, M73011

<a id="oreader-oreader_test_store_cache"></a>
## Oreader test store cache

Check retry after metadata parse failure, compare advised and plain reads in different orders and threads, and use a reset metadata cell to observe same-serial chunk reuse versus fresh setup.

Intent only. Read hints are checked through flags and document results.

**Compared paths** · directory_reader/tests.rs:1497–1580,2204–2240 ↔ Lucene90CompressingStoredFieldsReader.java:657–679,729–732

**Commits** · `cf85e49ba`, `ac27a5e88`

- tests.rs L1497 (`crates/lucene-search/src/directory_reader/tests.rs#L1497`) · M73014, M73015, M73037

<a id="oreader-oreader_test_sparse"></a>
## Oreader test sparse

Build version, ID, numeric metadata and documents with optional scores. Check exact missing versus present values after a commit and a second segment refresh, including bases.

Intent only. Fixtures read committed segments.

**Compared paths** · directory_reader/tests.rs:1612–1783 ↔ CodecReader.java:131–156, StandardDirectoryReader.java:288–348

**Commits** · `cf85e49ba`

- tests.rs L1612 (`crates/lucene-search/src/directory_reader/tests.rs#L1612`) · M73017, M73018, M73019, M73020, M73021, M73022, M73023

<a id="oreader-oreader_test_merge"></a>
## Oreader test merge

Helpers prepare body fields with optional vectors and a tight merge policy. Three commits should merge to one searchable segment and preserve each document’s sorted vector terms.

Intent only. Sorted multisets avoid depending on merge order.

**Compared paths** · directory_reader/tests.rs:1819–2062 ↔ SegmentReader.java:252–258,291–293, CodecReader.java:108–125

**Commits** · `cf85e49ba`

- tests.rs L1819 (`crates/lucene-search/src/directory_reader/tests.rs#L1819`) · M73024, M73025, M73026, M73027, M73028, M73029, M73030, M73031

<a id="oreader-oreader_test_phrase"></a>
## Oreader test phrase

Build positional body fields and two documents, then check that the adjacent forward phrase matches one document while reversed order matches neither.

Intent only. Exact two-term case.

**Compared paths** · directory_reader/tests.rs:2081–2200 ↔ PhraseQuery.java:520–552, CodecReader.java:118–125

**Commits** · `cf85e49ba`

- tests.rs L2081 (`crates/lucene-search/src/directory_reader/tests.rs#L2081`) · M73032, M73033, M73034, M73035, M73036

<a id="oreader-oreader_test_admission"></a>
## Oreader test admission

Check cache opt-out sharing by cloned core and admission around half the mean leaf size, preserving the source reader and sharing the underlying cache object.

Intent only. Uses synthetic segment sizes.

**Compared paths** · directory_reader/tests.rs:2243–2254,2644–2670 ↔ LRUQueryCache.java:170–201, SegmentReader.java:355–372

**Commits** · `8d85cb797`, `774c47c43`

- tests.rs L2243 (`crates/lucene-search/src/directory_reader/tests.rs#L2243`) · M73038, M73051

<a id="oreader-oreader_test_forms"></a>
## Oreader test forms

Check pointer reuse for text value forms over repeated opens and visitor agreement between consecutive and direct reads without stored binary chunks.

Intent only. Fixture includes doc values.

**Compared paths** · directory_reader/tests.rs:2257–2271,2335–2361 ↔ SimpleTextCodec.java:57–108, CodecReader.java:88–104

**Commits** · `8d85cb797`

- tests.rs L2257 (`crates/lucene-search/src/directory_reader/tests.rs#L2257`) · M73039, M73042

<a id="oreader-oreader_test_store_views"></a>
## Oreader test store views

Check reverse chunk reuse with visible and hidden fields and all six stored value types with interleaved fields. Deferred visitor records field number, type and length from four bytes upward.

Intent only. Deferred callbacks are host-specific.

**Compared paths** · directory_reader/tests.rs:2294–2332,2528–2595 ↔ FilterLeafReader.java:400–404, Lucene90CompressingStoredFieldsReader.java:695–724

**Commits** · `8d85cb797`, `5aae42ad5`

- tests.rs L2294 (`crates/lucene-search/src/directory_reader/tests.rs#L2294`) · M73041, M73045, M73046, M73047, M73048

<a id="oreader-oreader_test_vector_ranges"></a>
## Oreader test vector ranges

Tagged synthetic files distinguish all pinned metadata and codes from policy-dependent random-access warming across the vector formats.

Intent only. No I/O performance measurement.

**Compared paths** · directory_reader/tests.rs:2364–2441 ↔ PerFieldKnnVectorsFormat.java:206–233,296–303

**Commits** · `8d85cb797`

- tests.rs L2364 (`crates/lucene-search/src/directory_reader/tests.rs#L2364`) · M73043

<a id="oreader-oreader_test_derived"></a>
## Oreader test derived

Build sparse nested and parent vectors with several parent distances and verify restored JSON, signed byte values, adjacent parents, cached first-child boundaries and empty children.

Intent only. Derived source reconstruction extends Lucene.

**Compared paths** · directory_reader/tests.rs:2444–2525 ↔ CodecReader.java:235–265

**Commits** · `5aae42ad5`

- tests.rs L2444 (`crates/lucene-search/src/directory_reader/tests.rs#L2444`) · M73044

<a id="oreader-oreader_test_masks"></a>
## Oreader test masks

Prefix masks on two binary fields exercise per-field composition over successive views and preservation of prior and original values.

Intent only. Host-specific view composition.

**Compared paths** · directory_reader/tests.rs:2598–2641 ↔ FilterLeafReader.java:425–435

**Commits** · `5aae42ad5`

- tests.rs L2598 (`crates/lucene-search/src/directory_reader/tests.rs#L2598`) · M73049, M73050

<a id="oreader-oreader_view_meta"></a>
## Oreader view meta

Project field capabilities for masked views, filter metadata to the requested field and attach its shared transformation to binary or sorted terms, handling both set encodings.

Host-specific projection copies selected descriptors and scans metadata collections.

**Compared paths** · directory_reader.rs:360–426 ↔ FilterLeafReader.java:348–363,425–461

**Commits** · `60169da32`

- directory_reader.rs L360 (`crates/lucene-search/src/directory_reader.rs#L360`) · M73063, M73064

<a id="oreader-oreader_view_visitor"></a>
## Oreader view visitor

Check a field-number set during selection. Forward accepted string, binary and numeric callbacks unchanged plus document size and deferred-value notifications.

Expected constant-time membership per field. Deferred values extend the Java visitor model.

**Compared paths** · directory_reader.rs:436–500 ↔ Lucene90CompressingStoredFieldsReader.java:695–724

**Commits** · `80e1059c1`

- directory_reader.rs L436 (`crates/lucene-search/src/directory_reader.rs#L436`) · M73065, M73066, M73067, M73068, M73069, M73070, M73071, M73072, M73073, M73074

<a id="oreader-oreader_view_build"></a>
## Oreader view build

Resolve names to field numbers, clone on an empty selection or create projected fields and terms, combine prior mappings and reset view-specific caches and identity. Membership predicates distinguish hidden, masked and unindexed fields.

Additional host semantics. Work includes iterating field descriptors and rebuilding mappings.

**Compared paths** · directory_reader.rs:856–865,893–998,1003–1020 ↔ FilterLeafReader.java:342–363,400–467, SegmentReader.java:330–372

**Commits** · `60169da32`, `80e1059c1`, `1b905f246`, `d584d7192`

- directory_reader.rs L856 (`crates/lucene-search/src/directory_reader.rs#L856`) · M73092, M73093, M73095, M73096, M73097, M73098, M73099

<a id="oreader-oreader_value_metadata"></a>
## Oreader value metadata

Report field count without forcing lazy values. Search attribute pairs for format and suffix and concatenate them when both exist.

Caller handles missing attributes.

**Compared paths** · directory_reader.rs:548–552,590–601 ↔ PerFieldDocValuesFormat.java:246–250,290–300

**Commits** · `42eb242fe`, `c727b84d3`, `eb76a889c`

- directory_reader.rs L548 (`crates/lucene-search/src/directory_reader.rs#L548`) · M73075, M73076

<a id="oreader-oreader_attachments"></a>
## Oreader attachments

Resolve extra codec files by extension. A mutex protects type-indexed shared core attachments with initialization outside the lock and first published value retained. Debug formatting stays opaque.

Plugin extension. Concurrent misses may perform separate builds.

**Compared paths** · directory_reader.rs:610–612,788–830 ↔ SegmentCoreReaders.java:53–74,184–200

**Commits** · `2394df213`, `5a0d9607a`

- directory_reader.rs L610 (`crates/lucene-search/src/directory_reader.rs#L610`) · M73077, M73088, M73089

<a id="oreader-oreader_derived_one"></a>
## Oreader derived one

Bind document and reader, resolve field-specific flat values, map doc to ordinal and return owned float or byte vectors when present. Translate errors to derived-source errors.

Host-specific reconstruction includes one payload copy per returned vector.

**Compared paths** · directory_reader.rs:625–650,722–748 ↔ CodecReader.java:235–265

**Commits** · `4edb20870`, `91f56056b`

- directory_reader.rs L625 (`crates/lucene-search/src/directory_reader.rs#L625`) · M73078, M73079, M73083, M73084, M73085

<a id="oreader-oreader_derived_children"></a>
## Oreader derived children

Locate the preceding parent via progressively larger primary-term windows of 150, 1500, 6000 and the remaining prefix, memoize the first child or absence and collect present byte or float vectors with one ordinal cursor per field.

Work follows parent markers examined, child range length and returned payloads. Parent conventions come from the host.

**Compared paths** · directory_reader.rs:657–719,750–782 ↔ CodecReader.java:235–265

**Commits** · `91f56056b`, `5aae42ad5`

- directory_reader.rs L657 (`crates/lucene-search/src/directory_reader.rs#L657`) · M73080, M73081, M73082, M73086, M73087

<a id="oreader-oreader_live_clone"></a>
## Oreader live clone

Clone shared core references, replace or reload text or binary live bits, recalculate the live count and renew reader identity on a changed view. Unmasked readers report maxDoc directly.

Deletion-only refresh assumes unchanged field and value generations.

**Compared paths** · directory_reader.rs:838–851,1145–1172,1936–1938,2160–2165 ↔ SegmentReader.java:131–161,214–216,240–248, StandardDirectoryReader.java:318–348

**Commits** · `c28dde965`, `a7852e477`, `ac04e49f8`, `d584d7192`, `074781688`

- directory_reader.rs L838 (`crates/lucene-search/src/directory_reader.rs#L838`) · M73090, M73091, M73103, M73138, M73151

<a id="oreader-oreader_cache_handles"></a>
## Oreader cache handles

Borrow the segment query cache and return distinct core and reader cache helpers by reference.

Constant-time access. Eligibility belongs to the search path.

**Compared paths** · directory_reader.rs:1023–1025,1509–1517 ↔ SegmentReader.java:330–372, LRUQueryCache.java:803–814

**Commits** · `2f9c6853d`, `2066cf8ba`

- directory_reader.rs L1023 (`crates/lucene-search/src/directory_reader.rs#L1023`) · M73100, M73114, M73115

<a id="oreader-oreader_lean"></a>
## Oreader lean

Open one committed segment at base zero or assemble a buffered reader with validated norms, optional owned point files, fresh identities and lazy values. Lean state starts with no posting inputs and all documents live.

The lean constructor is a Rust near-real-time path.

**Compared paths** · directory_reader.rs:1032–1134 ↔ SegmentReader.java:81–114, SegmentCoreReaders.java:91–139

**Commits** · `0ea7a1ac9`, `616674dec`, `d71647f0b`, `457465b92`

- directory_reader.rs L1032 (`crates/lucene-search/src/directory_reader.rs#L1032`) · M73101, M73102

<a id="oreader-oreader_points"></a>
## Oreader points

Retrieve three binary inputs or an already published text conversion. Return an empty points reader when absent, otherwise parse metadata on first use and share it on later views.

The text byte accessor depends on prior conversion state. Java exposes the codec reader directly.

**Compared paths** · directory_reader.rs:1180–1192,1618–1628 ↔ SegmentReader.java:268–270, CodecReader.java:223–232, SimpleTextPointsReader.java:211–220

**Commits** · `5d9edc366`, `80e1059c1`, `0700451d9`, `d261ab038`

- directory_reader.rs L1180 (`crates/lucene-search/src/directory_reader.rs#L1180`) · M73104, M73119

<a id="oreader-oreader_term_vectors"></a>
## Oreader term vectors

Return absence when binary term-vector files are unavailable. Cache detached reader metadata and rebind data and index for individual reads.

SimpleText native retrieval is separate.

**Compared paths** · directory_reader.rs:1199–1222 ↔ SegmentReader.java:252–258, CodecReader.java:108–115

**Commits** · `2066cf8ba`, `a7852e477`

- directory_reader.rs L1199 (`crates/lucene-search/src/directory_reader.rs#L1199`) · M73105

<a id="oreader-oreader_vector_aux"></a>
## Oreader vector aux

Select eligible instances by field attributes and suffix. Open and cache IVF or coded HNSW readers by shared reference and reattach scalar metadata to data, confirming the requested field exists.

Instance search follows metadata and format counts. Some auxiliary formats extend core Lucene.

**Compared paths** · directory_reader.rs:1346–1482 ↔ PerFieldKnnVectorsFormat.java:206–233,270–275

**Commits** · `5d9dcc496`, `371eb698e`, `debf2c167`, `3b0b1c71a`, `33d52ed0d`

- directory_reader.rs L1346 (`crates/lucene-search/src/directory_reader.rs#L1346`) · M73109, M73110, M73111, M73112

<a id="oreader-oreader_vector_count"></a>
## Oreader vector count

Find the named field and its flat reader, report the entry count or missing-field error.

Metadata access includes reader resolution and may initialize a codec instance.

**Compared paths** · directory_reader.rs:1493–1505 ↔ PerFieldKnnVectorsFormat.java:347–352

**Commits** · `847767c22`

- directory_reader.rs L1493 (`crates/lucene-search/src/directory_reader.rs#L1493`) · M73113

<a id="oreader-oreader_integrity"></a>
## Oreader integrity

Dispatch to the text checker or enumerate loaded posting, norm, point, stored, vector and value inputs, validate listed footers and invoke format-specific checks. Java delegates to component readers and the compound directory.

Work follows bytes checked. The enumeration alone does not establish full format coverage.

**Compared paths** · directory_reader.rs:1524–1577 ↔ CodecReader.java:302–339, SegmentReader.java:400–404

**Commits** · `2066cf8ba`, `d389245d1`, `ac04e49f8`, `371eb698e`

- directory_reader.rs L1524 (`crates/lucene-search/src/directory_reader.rs#L1524`) · M73116

<a id="oreader-oreader_posting_inputs"></a>
## Oreader posting inputs

Borrow dictionary fields and bind optional document, position and payload streams. Release-publish successful validation, allowing acquire readers to reuse validated views.

Concurrent first readers can perform independent checks.

**Compared paths** · directory_reader.rs:1580–1612 ↔ SegmentReader.java:291–293, SegmentCoreReaders.java:95–102

**Commits** · `2066cf8ba`

- directory_reader.rs L1580 (`crates/lucene-search/src/directory_reader.rs#L1580`) · M73117, M73118

<a id="oreader-oreader_visit"></a>
## Oreader visit

Collect an owned document through an all-fields visitor, dispatch native text or binary fetches, use selected field callbacks for binary views and start local runs with empty chunk state.

Missing binary storage returns no document. Owned values cost their decoded size.

**Compared paths** · directory_reader.rs:1636–1679,1726–1732 ↔ CodecReader.java:88–104, Lucene90CompressingStoredFieldsReader.java:673–724

**Commits** · `817f0a80d`, `ac04e49f8`, `411701a26`, `80e1059c1`, `fa28d6987`

- directory_reader.rs L1636 (`crates/lucene-search/src/directory_reader.rs#L1636`) · M73120, M73121, M73123

<a id="oreader-oreader_visit_source"></a>
## Oreader visit source

Expose derived metadata and choose a vector-injecting visitor when binary stored fields and source metadata are available. Other calls use ordinary stored retrieval.

Derived JSON reconstruction is specific to the host.

**Compared paths** · directory_reader.rs:1742–1784 ↔ CodecReader.java:88–104,235–265

**Commits** · `4edb20870`, `9d58af5b8`, `ad7c629b8`

- directory_reader.rs L1742 (`crates/lucene-search/src/directory_reader.rs#L1742`) · M73124, M73125, M73126

<a id="oreader-oreader_visit_prefetch"></a>
## Oreader visit prefetch

Select direct prefetch for capable inputs, otherwise request advised chunks when configured. Text and missing stores return early.

Work depends on distinct chunks and backing capabilities.

**Compared paths** · directory_reader.rs:1794–1807 ↔ CodecReader.java:88–96, Lucene90CompressingStoredFieldsReader.java:657–670

**Commits** · `08765a319`, `9d58af5b8`

- directory_reader.rs L1794 (`crates/lucene-search/src/directory_reader.rs#L1794`) · M73127

<a id="oreader-oreader_segment_info"></a>
## Oreader segment info

Return fixed ID, field descriptors, sort keys, block flag, diagnostics and soft-deletes designation. Java stores corresponding segment and leaf metadata.

Accessors borrow existing structures or copy fixed-size values. Soft-delete identification delegates to field metadata.

**Compared paths** · directory_reader.rs:1812–1821,1870–1878,1929–1931,2155–2157 ↔ SegmentReader.java:85–90,234–236,309–311,376–377

**Commits** · `b1ed10e6b`, `58e49038c`, `f670b99cf`, `44f1daa17`, `183b4e54f`, `eb76a889c`

- directory_reader.rs L1812 (`crates/lucene-search/src/directory_reader.rs#L1812`) · M73128, M73129, M73133, M73134, M73137, M73150

<a id="oreader-oreader_completion"></a>
## Oreader completion

Resolve the field and search completion instances for a suggester or the type and weight extrema. Java reads the completion terms wrapper.

Traversal depends on instance and field count. Suggester loading is separate from weight lookup.

**Compared paths** · directory_reader.rs:1826–1866 ↔ CompletionTerms.java:42–61

**Commits** · `130521083`, `d410b0552`, `ee7dfdee2`, `eba8f88d4`

- directory_reader.rs L1826 (`crates/lucene-search/src/directory_reader.rs#L1826`) · M73130, M73131, M73132

<a id="oreader-oreader_parents"></a>
## Oreader parents

For eligible binary block-bearing leaves, obtain or build a parent bitmap and classify each sort key by whether all its populated documents are parents. Cache the optional result.

Mixed sets use an AND-NOT population check per key over bitmap words. This classification supports the Rust sort shortcut.

**Compared paths** · directory_reader.rs:1887–1926 ↔ SegmentReader.java:85–90, CodecReader.java:150–201

**Commits** · `f3276236e`

- directory_reader.rs L1887 (`crates/lucene-search/src/directory_reader.rs#L1887`) · M73135, M73136

<a id="oreader-oreader_norm_inputs"></a>
## Oreader norm inputs

Read visible binary metadata and data. For a field with statistics, select omitted norms, native text or an available stored entry.

Selection precedes score calculation. An unnormed field and a missing field have different representations.

**Compared paths** · directory_reader.rs:1943–1954,2047–2068 ↔ CodecReader.java:211–219, TermQuery.java:120–183

**Commits** · `60169da32`, `80e1059c1`, `eb76a889c`, `7156d8a8f`, `ac04e49f8`

- directory_reader.rs L1943 (`crates/lucene-search/src/directory_reader.rs#L1943`) · M73139, M73140, M73145

<a id="oreader-oreader_norm_plan"></a>
## Oreader norm plan

Derive a local average or accept a supplied one, build or reuse a shared 256-entry inverse table and select synthetic, stored or text norm input.

Caller determines whether averages are segment-local or reader-wide. Text decoding is codec specific.

**Compared paths** · directory_reader.rs:1973–2043 ↔ BM25Similarity.java:107–109,179–185,236–237

**Commits** · `ac04e49f8`, `eb76a889c`, `4cc060492`, `aed5129f2`

- directory_reader.rs L1973 (`crates/lucene-search/src/directory_reader.rs#L1973`) · M73141, M73142, M73143, M73144

<a id="oreader-oreader_statistics"></a>
## Oreader statistics

Obtain exact term document frequency or zero, prefer dictionary field statistics and fall back to buffered counters for fields without terms. Native text uses its own lookups.

Counters cover indexed documents independently of deletions. Buffered-only metadata cannot supply a term seek.

**Compared paths** · directory_reader.rs:2072–2113 ↔ CodecReader.java:118–125, BaseCompositeReader.java:197–206, SimpleTextFieldsReader.java:135–150

**Commits** · `ac04e49f8`, `aed5129f2`, `eb76a889c`, `d6c27fa8f`

- directory_reader.rs L2072 (`crates/lucene-search/src/directory_reader.rs#L2072`) · M73146, M73147, M73148

<a id="oreader-oreader_live_postings"></a>
## Oreader live postings

Check document count and posting inputs, then overlay live dictionary, owned nonempty posting bytes and aggregate counters on a clone with a separate result cache.

Rust buffered search assumes identical document numbering. The explicit check compares counts.

**Compared paths** · directory_reader.rs:2125–2150 ↔ SegmentCoreReaders.java:91–102, SegmentReader.java:291–293

**Commits** · `1b905f246`, `d6c27fa8f`, `eb76a889c`

- directory_reader.rs L2125 (`crates/lucene-search/src/directory_reader.rs#L2125`) · M73149

