# Reader boundary cases

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="oreadtest2-oreadtest2-huge"></a>
## Oreadtest2 huge

The synthetic nearly full leaf advertises no sorted set, norms, points, vector values, term vectors, sort or core cache helper. The document visitor receives no fields. No per-document storage is needed.

A count-only test double for composite limits. No real near-limit index is opened.

**Compared paths** · LeafReader.java:66–78,194–243,433, IndexReader.java:322–366 and reader/tests.rs:1790–1799,1837–1863

**Commits** · `2066cf8ba`

- tests.rs L1837 (`crates/lucene-search/src/reader/tests.rs#L1837`) · M80630, M80631, M80632, M80633, M80634, M80635, M80636, M80637, M80638

<a id="oreadtest2-oreadtest2-composites"></a>
## Oreadtest2 composites

Check a composite exceeding the document limit and equal-total readers with unequal leaf counts. Check dictionary extrema, sorted iteration and exhaustion, point visitor growth and IDs, MIN remapping, timed vector ordinals and missing-field leaf skipping.

Several contracts share a test. Only the listed order, shapes and sparse cases are asserted.

**Compared paths** · BaseCompositeReader.java:90–109, ParallelCompositeReader.java:142–162, MultiTerms.java:155–177, SortingCodecReader.java:184–228,390–435 and reader/tests.rs:1867–1941

**Commits** · `2066cf8ba`, `9cadb54e4`

- tests.rs L1867 (`crates/lucene-search/src/reader/tests.rs#L1867`) · M80639

<a id="oreadtest2-oreadtest2-advance"></a>
## Oreadtest2 advance

Exercise advance to 4, exact positioning at 7 and next across leaves for six kinds. Check the binary miss, forward-only checks and terminal behavior. Rust checks aggregate norm cost 15 on the fixture.

Java lazy norm cost returns zero. Out-of-range exact targets and movement after exhaustion probe Rust behavior beyond Java caller requirements.

**Compared paths** · DocValuesIterator.java:24–33, MultiDocValues.java:108–173,241–307,374–440,517–568,741–792,880–931 and reader/tests.rs:1945–2007, reader/multi_doc_values.rs:113–157

**Commits** · `2066cf8ba`

- tests.rs L1945 (`crates/lucene-search/src/reader/tests.rs#L1945`) · M80640, M80641

<a id="oreadtest2-oreadtest2-checksums"></a>
## Oreadtest2 checksums

Check integrity, skipper and singleton forwarding on multiple reader views. The damaged-file fixtures exercise stored data, metadata, skip index and dictionary checks, distinguish opening from explicit checking and restore original bytes.

The term-index case accepts rejection at either stage. No assertion about all possible corruption patterns.

**Compared paths** · CodecReader.java:201–211,302–338, FilterLeafReader.java:455–475, Lucene90CompressingStoredFieldsReader.java:244–250,828–832, Lucene90DocValuesProducer.java:2526–2533, Lucene103BlockTreeTermsReader.java:304–312 and reader/tests.rs:2010–2128

**Commits** · `2066cf8ba`, `281bac611`, `d389245d1`

- tests.rs L2010 (`crates/lucene-search/src/reader/tests.rs#L2010`) · M80642

<a id="oreadtest2-oreadtest2-points-and-graph"></a>
## Oreadtest2 points and graph

Open a clean fixture first. Check that changing the middle byte of point or graph metadata prevents opening. Check that damaged graph data is rejected during explicit integrity verification, then restore the graph files.

These assertions exercise metadata versus data timing on particular files. No nearest-neighbor results checked.

**Compared paths** · Lucene90PointsReader.java:115,149–151, Lucene99HnswVectorsReader.java:112,275–277 and reader/tests.rs:2130–2205

**Commits** · `ebf81c1bf`, `b25d77757`

- tests.rs L2136 (`crates/lucene-search/src/reader/tests.rs#L2136`) · M80643, M80644

<a id="oreadtest2-oreadtest2-sparse-encoding"></a>
## Oreadtest2 sparse encoding

Encode synthetic sparse blocks as little-endian headers, cardinality minus one, low document bits and a final sentinel. Assert ordered in-range documents survive, while invalid bounds, duplicates, decreasing IDs, malformed repeated full blocks and invalid direct lists are refused.

The expected failures concern the Rust decoded set and rank index. No assertion of byte-for-byte Java exception parity or measured allocation.

**Compared paths** · IndexedDISI.java:194–235,519–550 and reader/tests.rs:2207–2290

**Commits** · `88d992b2c`, `be1ceba52`

- tests.rs L2209 (`crates/lucene-search/src/reader/tests.rs#L2209`) · M80645, M80646

<a id="oreadtest2-oreadtest2-sparse-reopen"></a>
## Oreadtest2 sparse reopen

Create a sparse numeric set in a 100-document segment, verify pointer identity across repeated reads and deletion-only reopen, then a different set after adding a value to document 4. Verify old views remain unchanged.

The set represents value presence independently of live documents. Cache identity is Rust-specific.

**Compared paths** · StandardDirectoryReader.java:297–356, SegmentReader.java:149–161 and reader/tests.rs:2292–2367

**Commits** · `dab4e065c`, `be1ceba52`

- tests.rs L2297 (`crates/lucene-search/src/reader/tests.rs#L2297`) · M80647

<a id="oreadtest2-oreadtest2-posting-batches"></a>
## Oreadtest2 posting batches

Begin on document zero and read sixteen even IDs with float frequencies. Check the next cursor position, an exclusive upper bound that leaves three more entries, and an empty batch at the current ID.

The batch size is that of the Java default implementation. Specialized codecs may choose other sizes.

**Compared paths** · PostingsEnum.java:103–144 and reader/tests.rs:2370–2389

**Commits** · `240c10cf7`

- tests.rs L2370 (`crates/lucene-search/src/reader/tests.rs#L2370`) · M80648

<a id="oreadtest2-oreadtest2-tv-builder"></a>
## Oreadtest2 tv builder

Assign successive local field numbers and build indexed, norm-free field metadata with matching term-vector entries. Each entry has a configurable position flag, no offsets or payloads and an empty term list.

Synthetic metadata tests reader ownership and field-number remapping, without encoding terms.

**Compared paths** · FieldInfo.java:120–185, ParallelLeafReader.java:154–165 and reader/tests.rs:2391–2418

**Commits** · `2fb6707cd`, `971ff897f`

- tests.rs L2395 (`crates/lucene-search/src/reader/tests.rs#L2395`) · M80649

<a id="oreadtest2-oreadtest2-tv-identity"></a>
## Oreadtest2 tv identity

Use the supplied document count for maximum and live totals. Expose a single leaf at base zero with the prepared field metadata. No live mask, sort, reader helper or core helper.

All documents are live. Helper absence is an explicit fixture choice.

**Compared paths** · IndexReader.java:322–345,417–419, LeafReader.java:66–78, ParallelLeafReader.java:90–101,300–326 and reader/tests.rs:2421–2446,2486–2491

**Commits** · `2fb6707cd`, `971ff897f`

- tests.rs L2422 (`crates/lucene-search/src/reader/tests.rs#L2422`) · M80650, M80651, M80652, M80653, M80654, M80655, M80668, M80669

<a id="oreadtest2-oreadtest2-tv-content"></a>
## Oreadtest2 tv content

Return no postings, values, norms, points or vector search columns and deliver no stored fields. Each term-vector read clones the prepared document including its field list.

This test double returns the same term-vector shape for every document.

**Compared paths** · LeafReader.java:135,175–243,433, IndexReader.java:322,366 and reader/tests.rs:2447–2485

**Commits** · `2fb6707cd`

- tests.rs L2447 (`crates/lucene-search/src/reader/tests.rs#L2447`) · M80656, M80657, M80658, M80659, M80660, M80661, M80662, M80663, M80664, M80665, M80666, M80667

<a id="oreadtest2-oreadtest2-parallel"></a>
## Oreadtest2 parallel

Switch the order of an indexed leaf and a vector-only test double. Verify first-owner routing across field kinds, visibility of an unshared ID, separate stored sources, first-reader deletion state and the absence of cache helpers on a single opting-out reader.

Tests aligned leaves with equal maximum document counts and different live totals.

**Compared paths** · ParallelLeafReader.java:90–101,154–165,278–326,399–464 and reader/tests.rs:2495–2562

**Commits** · `971ff897f`

- tests.rs L2495 (`crates/lucene-search/src/reader/tests.rs#L2495`) · M80670

<a id="oreadtest2-oreadtest2-parallel-vectors"></a>
## Oreadtest2 parallel vectors

Combine two prepared vector documents with one overlapping name. Validate remapped field names in order and check the position flag chosen from the first provider for the shared name.

The Java retrieval loop aggregates vector-bearing readers in identity-map iteration order and overwrites duplicate names. The Rust first-owner expectation is specific to its implementation.

**Compared paths** · ParallelLeafReader.java:154–165,215–222,328–373 and reader/tests.rs:2565–2583, reader/parallel.rs:268–297

**Commits** · `2fb6707cd`, `971ff897f`

- tests.rs L2565 (`crates/lucene-search/src/reader/tests.rs#L2565`) · M80671

<a id="oreadtest2-oreadtest2-columns"></a>
## Oreadtest2 columns

Build 70000 documents with eleven field shapes across numeric, sorted, sorted-set and sorted-numeric values. Compare direct walks with iterator-derived document and value lists under six ranges and three filters. Assert callback errors stop and unsupported lookups return no column.

Comparison uses the first segment and two Rust paths sharing the codec. Java provides iterator semantics, not a matching direct-column API.

**Compared paths** · Lucene90DocValuesProducer.java:875–901,1619–1649,2020–2080,2377–2454 and reader/tests.rs:2590–2752, reader/segment.rs:921–978

**Commits** · `688e584ff`

- tests.rs L2590 (`crates/lucene-search/src/reader/tests.rs#L2590`) · M80672

<a id="oreadtest2-oreadtest2-in-place"></a>
## Oreadtest2 in place

Construct sparse, dense, full and absent blocks. Compare exact hits and ranks between tiny-budget and decoded cursors. Exercise boundary probes, rewind, next and advance, retention under a larger budget and file-region rejection.

Backward probes are an extra Rust behavior. Cache-entry counts measure residency only.

**Compared paths** · IndexedDISI.java:459–473,485–569 and reader/tests.rs:2760–2817, reader/segment.rs:353–390,499–521

**Commits** · `be1ceba52`

- tests.rs L2760 (`crates/lucene-search/src/reader/tests.rs#L2760`) · M80673

<a id="oreadtest2-oreadtest2-presence"></a>
## Oreadtest2 presence

For five sparse types on 300 documents, verify cost 100, every-third presence and dense rank. On the multivalued numeric field compare the first value to the current ID. Verify the small cache retains no set.

All five fields have identical presence. The payload assertion is specific to the first numeric value of one column.

**Compared paths** · IndexedDISI.java:485–493,563–569, Lucene90DocValuesProducer.java:2184–2185,2453–2454 and reader/tests.rs:2822–2877

**Commits** · `be1ceba52`

- tests.rs L2822 (`crates/lucene-search/src/reader/tests.rs#L2822`) · M80674

<a id="oreadtest2-oreadtest2-filter-state"></a>
## Oreadtest2 filter state

Capture a state on an accepted term, try to position on an intervening rejected term, then verify the next accepted term and exhaustion. Filtered enumerations reject direct state seeking.

The test checks an error and cursor continuity on a synthetic dictionary.

**Compared paths** · AutomatonTermsEnum.java:48, FilteredTermsEnum.java:204–217 and reader/tests.rs:2880–2892, reader/filtered_terms_enum.rs:153–159,269–274

**Commits** · `8d85cb797`

- tests.rs L2880 (`crates/lucene-search/src/reader/tests.rs#L2880`) · M80675

<a id="oreadtest2-oreadtest2-vector-views"></a>
## Oreadtest2 vector views

Compare three transparent views with an underlying vector leaf across float, byte and absent fields and four visit limits. Assert an unsupported error on sorting and slow composite views.

Sorting uses no permutation in this fixture. Java distinguishes metadata-only wrapping from remapped views and checks the field before dispatch.

**Compared paths** · CodecReader.java:269–296, SortingCodecReader.java:398–425,563–594, SlowCompositeCodecReaderWrapper.java:1042–1052 and reader/tests.rs:2895–2929, reader/sorting.rs:303–312

**Commits** · `774c47c43`

- tests.rs L2895 (`crates/lucene-search/src/reader/tests.rs#L2895`) · M80676

<a id="oreadtest2-oreadtest2-reader-directory"></a>
## Oreadtest2 reader directory

Open the latest directory snapshot or accept an existing reader by ownership. The generic manager wraps the reader in an Arc. The directory refresher reopens against the supplied directory, mapping a changed generation to a new Arc.

The Rust constructor taking an existing reader selects a directory-based refresh source. Java dispatches through the prior reader.

**Compared paths** · ReaderManager.java:71–94, StandardDirectoryReader.java:398–417,478–512 and reader_manager.rs:28–39,65–87, directory_reader.rs:3010–3021

**Commits** · `14e23b71d`, `64e9150be`

- reader_manager.rs L34 (`crates/lucene-search/src/reader_manager.rs#L34`) · M80677, M80679, M80680

<a id="oreadtest2-oreadtest2-reader-writer"></a>
## Oreadtest2 reader writer

Capture a writer source and both delete flags, defaulting to applying deletes without forcing writes. Open a writer snapshot, then ask the writer for refreshes. An unchanged version after snapshot produces no replacement.

The manager retains the same source and policy for the lifetime of this constructor path.

**Compared paths** · ReaderManager.java:41–63,92–94, StandardDirectoryReader.java:457–475 and reader_manager.rs:42–63,89–119, nrt_reader.rs:35–73

**Commits** · `ebd299a69`, `52e9f1d6a`

- reader_manager.rs L51 (`crates/lucene-search/src/reader_manager.rs#L51`) · M80678, M80681, M80682

<a id="oreadtest2-oreadtest2-manager-contract"></a>
## Oreadtest2 manager contract

Deref exposes the generic manager. Require before and after listener hooks and a refresher returning a replacement or no change. Post-refresh and post-close hooks default to successful no-ops.

Rust uses Send and Sync callback bounds. Hook effects depend on the implementation.

**Compared paths** · ReaderManager.java:33,86–104, ReferenceManager.java:67–74,147–152,246–252,295–306 and reader_manager.rs:122–128, reference_manager.rs:55–76

**Commits** · `64e9150be`, `387fac0d5`

- reader_manager.rs L125 (`crates/lucene-search/src/reader_manager.rs#L125`) · M80683
- reference_manager.rs L58 (`crates/lucene-search/src/reference_manager.rs#L58`) · M80703, M80704, M80705, M80706, M80707

<a id="oreadtest2-oreadtest2-manager-state"></a>
## Oreadtest2 manager state

Create a populated optional Arc behind a read-write lock, a refresh mutex, an empty listener list and a boxed refresher. Reading current clones its handle under a read guard. Recover poisoned guards and represent closure with a named error.

Java reads a volatile reference and retries reference-count acquisition. Rust takes a lock and shares ownership.

**Compared paths** · ReferenceManager.java:39–58,91–116 and reference_manager.rs:45–53,78–103

**Commits** · `387fac0d5`

- reference_manager.rs L45 (`crates/lucene-search/src/reference_manager.rs#L45`) · M80701, M80702, M80708, M80709

<a id="oreadtest2-oreadtest2-counter"></a>
## Oreadtest2 counter

Use sequentially consistent counters and a one-shot change flag to return no replacement or an increased reference. Count completion and closure and record before and after events in a locked list.

The counter models a refresh source independently of directory or writer state.

**Compared paths** · ReferenceManager.java:67–74,147–152,246–252,295–306 and reference_manager/tests.rs:5–53

**Commits** · `387fac0d5`, `cf85e49ba`

- tests.rs L14 (`crates/lucene-search/src/reference_manager/tests.rs#L14`) · M80684, M80685, M80686, M80687, M80688, M80689

<a id="oreadtest2-oreadtest2-swaps"></a>
## Oreadtest2 swaps

Check no-change and changed refreshes, held-reference lifetime, callback ordering, removal, two serial closes and errors after close. A separate refresher returns the identical allocation to test rejection.

Java uses an assertion for returning the same reference. Rust checks identity at runtime.

**Compared paths** · ReferenceManager.java:91–116,134–141,154–188,279–293 and reference_manager/tests.rs:56–98

**Commits** · `387fac0d5`, `cf85e49ba`

- tests.rs L56 (`crates/lucene-search/src/reference_manager/tests.rs#L56`) · M80690, M80691, M80692

<a id="oreadtest2-oreadtest2-contended"></a>
## Oreadtest2 contended

Coordinate a blocking refresh with two barriers and an unchanged result. A simultaneous nonblocking attempt must report busy before the first call is released and joined.

Two separate callers are exercised. No recursive listener behavior is asserted.

**Compared paths** · ReferenceManager.java:206–220,234–243 and reference_manager/tests.rs:101–126

**Commits** · `387fac0d5`, `cf85e49ba`

- tests.rs L101 (`crates/lucene-search/src/reference_manager/tests.rs#L101`) · M80693, M80694

<a id="oreadtest2-oreadtest2-lifetime"></a>
## Oreadtest2 lifetime

Version records use a fixture integer. Verify repeat recording of the same handle, collision rejection, retrieval and absence, invalid age, age pruning relative to successor times, release and final closure.

The fixture advances the supplied clock ten seconds and checks that the newest of three survives.

**Compared paths** · SearcherLifetimeManager.java:141–185,211–264,275–285 and reference_manager/tests.rs:128–168

**Commits** · `387fac0d5`, `cf85e49ba`

- tests.rs L131 (`crates/lucene-search/src/reference_manager/tests.rs#L131`) · M80695, M80696

<a id="oreadtest2-oreadtest2-reopen"></a>
## Oreadtest2 reopen

Check incompatible stale-time bounds, an already searchable generation, a waiter-triggered refresh, timeout on an unreachable generation, four waiters and terminal release on close.

A synthetic generation counter replaces the writer sequence source. No runtime timing claim.

**Compared paths** · ControlledRealTimeReopenThread.java:59–95,98–119,148–181,198–233 and reference_manager/tests.rs:171–218

**Commits** · `387fac0d5`, `cf85e49ba`

- tests.rs L171 (`crates/lucene-search/src/reference_manager/tests.rs#L171`) · M80697

<a id="oreadtest2-oreadtest2-live-values"></a>
## Oreadtest2 live values

Buffer two writes and a deletion. Check local lookup, fallback against the current reference, retirement after refresh and no further retirement after detaching the listener.

The fallback is a deterministic closure and the updates occur outside refresh.

**Compared paths** · LiveFieldValues.java:42–72,79–123 and reference_manager/tests.rs:221–255

**Commits** · `387fac0d5`, `cf85e49ba`

- tests.rs L221 (`crates/lucene-search/src/reference_manager/tests.rs#L221`) · M80698

<a id="oreadtest2-oreadtest2-generation"></a>
## Oreadtest2 generation

Supply commit-like filenames to an in-memory directory. Assert missing commit skips the body, a stationary generation propagates the first error and a newly appearing generation permits another attempt.

The fixture controls generation changes in the callback. Java additionally compares two directory listings.

**Compared paths** · SegmentInfos.java:844–907 and reference_manager/tests.rs:258–294, reference_manager.rs:285–311

**Commits** · `5ff617e89`, `cf85e49ba`

- tests.rs L258 (`crates/lucene-search/src/reference_manager/tests.rs#L258`) · M80699

<a id="oreadtest2-oreadtest2-nrt"></a>
## Oreadtest2 nrt

Open a searcher manager after one uncommitted document. Add two more, verify freshness changes, refresh to three documents and check near-real-time identity without a commit. Repeat a refresh and close.

Uses the writer constructor, a concurrent writer and a single postings field. This checks counts and currentness.

**Compared paths** · SearcherManager.java:66–94,115–130,194–208,232–241, StandardDirectoryReader.java:457–475 and reference_manager/tests.rs:296–352

**Commits** · `52e9f1d6a`, `cf85e49ba`

- tests.rs L300 (`crates/lucene-search/src/reference_manager/tests.rs#L300`) · M80700

