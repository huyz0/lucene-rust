# Segment terms and values

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="oseg-oseg_row"></a>
## Oseg row

Read the sparse row directly at its known rank into a reusable vector, reset the ordinal cursor and expose total count, checked next ordinal or a slice consuming all remaining ordinals.

Buffer work scales with row length. Java can retrieve successive ordinals from the address range. Rank reuse avoids a second presence lookup.

**Compared paths** · reader/segment.rs:836–865 ↔ SortedSetDocValues.java:43–50, Lucene90DocValuesProducer.java:2296–2354,2412–2426

**Commits** · `688e584ff`, `2066cf8ba`, `8b86fcb6f`

- segment.rs L836 (`crates/lucene-search/src/reader/segment.rs#L836`) · M80150, M80151, M80152, M80153

<a id="oseg-oseg_termsdict"></a>
## Oseg termsdict

Return an owned copy of the ordinal's byte string and the dictionary size. Seek by key with the codec terms index, returning the ordinal or negative insertion point minus one including at end.

Ownership entails a key-length copy. Java uses a BytesRef. Comparison concerns ordinary unmasked dictionaries.

**Compared paths** · reader/segment.rs:866–875,736–745 ↔ Lucene90DocValuesProducer.java:1726–1751

**Commits** · `2066cf8ba`, `60169da32`, `01ce80dd9`

- segment.rs L866 (`crates/lucene-search/src/reader/segment.rs#L866`) · M80154, M80155, M80156

<a id="oseg-oseg_direct_open"></a>
## Oseg direct open

Resolve an exact numeric, sorted, sorted numeric or sorted set column. Choose one-value access for singleton representations and an address-based reader for true multiple values. Resolve document presence before iteration.

Rust direct facet path avoids virtual iterator calls. Uses cached or newly decoded sparse ranks and assumes codec metadata is available. No binary column support here.

**Compared paths** · reader/segment.rs:921–973,194–222 ↔ CodecReader.java:131–198, Lucene90DocValuesProducer.java:2008–2025,2296–2312

**Commits** · `688e584ff`, `df6ad5a8a`

- segment.rs L921 (`crates/lucene-search/src/reader/segment.rs#L921`) · M80157, M80158, M80159

<a id="oseg-oseg_word"></a>
## Oseg word

For a half-open range limit the word end by available storage, intersect the first and last words with boundary masks, and call the visitor once per covered word. Empty intervals make no calls.

Internal Rust filter helper. Java's iterator-to-bitset operation runs in the other direction. Cost proportional to intersected words.

**Compared paths** · reader/segment.rs:979–1002 ↔ IndexedDISI.java:476–483, DocIdSetIterator.java:205–209

**Commits** · `688e584ff`

- segment.rs L979 (`crates/lucene-search/src/reader/segment.rs#L979`) · M80160

<a id="oseg-oseg_direct_walk"></a>
## Oseg direct walk

Dense ranks equal doc IDs. Sparse traversal walks the ranked ID list, intersects filter words against presence words and adds the count of lower present bits to the word rank, or probes individual sorted IDs. Both walks bound the range and visit in ascending order.

No live-doc check outside the supplied filter. Sorted unique IDs are required. Mask work follows covered words, list work follows candidate IDs after a lower-bound search.

**Compared paths** · reader/segment.rs:1007–1094 ↔ SortedSetDocValuesFacetCounts.java:110–138,192–226, IndexedDISI.java:485–516

**Commits** · `688e584ff`

- segment.rs L1007 (`crates/lucene-search/src/reader/segment.rs#L1007`) · M80161, M80162

<a id="oseg-oseg_direct_values"></a>
## Oseg direct values

Dispatch once on density and cardinality. Empty sets return immediately. Single values are lent as one-element slices while true multi-valued rows reuse a buffer populated by rank. Callback or codec errors end iteration.

Rust gives a complete row to the callback. Java facet consumers loop over the singleton or multi-valued iterator. Cost includes all values of each selected row.

**Compared paths** · reader/segment.rs:1104–1144 ↔ LongValueFacetCounts.java:245–268, SortedSetDocValuesFacetCounts.java:192–226

**Commits** · `688e584ff`, `df6ad5a8a`

- segment.rs L1104 (`crates/lucene-search/src/reader/segment.rs#L1104`) · M80163

<a id="oseg-oseg_dictionary"></a>
## Oseg dictionary

Create a fresh block-tree cursor without a pinned term. Return stored term count, total occurrence sum, document frequency sum and field document count directly from the field metadata.

Statistics represent the indexed segment including deletions. No postings walk to serve these getters.

**Compared paths** · reader/segment.rs:1160–1179 ↔ FieldReader.java:139–160, SegmentTermsEnum.java:60–70

**Commits** · `2066cf8ba`, `d9611e379`

- segment.rs L1160 (`crates/lucene-search/src/reader/segment.rs#L1160`) · M80164, M80165, M80166, M80167, M80168

<a id="oseg-oseg_features"></a>
## Oseg features

Determine frequencies, offsets and positions from the field's index options and payload capability separately. Return copies of recorded minimum and maximum term bytes.

Ordinary nonempty block-tree fields. Rust allocates according to key length, Java can return its cached references.

**Compared paths** · reader/segment.rs:1180–1204 ↔ FieldReader.java:91–106,117–136

**Commits** · `2066cf8ba`

- segment.rs L1180 (`crates/lucene-search/src/reader/segment.rs#L1180`) · M80169, M80170, M80171, M80172, M80173, M80174

<a id="oseg-oseg_stats"></a>
## Oseg stats

Return document frequency and total term frequency from a pinned state when present, otherwise request current block statistics and convert missing position to an illegal-state error.

No second dictionary traversal for pinned statistics. Requires a compatible saved state or positioned cursor.

**Compared paths** · reader/segment.rs:1219–1229,1255–1260 ↔ SegmentTermsEnum.java:974–987,1016–1034

**Commits** · `2066cf8ba`, `d9611e379`

- segment.rs L1219 (`crates/lucene-search/src/reader/segment.rs#L1219`) · M80175, M80176, M80180, M80181

<a id="oseg-oseg_movement"></a>
## Oseg movement

Current bytes prefer a pin. An explicit ceiling seek drops the pin and marks the dictionary used. On next, take any pin and seek back to its term first only when the dictionary was used, then advance the block-tree cursor.

Java distinguishes a null input and a static frame. Rust freshness tracks wrapper operations. State use must respect TermsEnum.java:98–108.

**Compared paths** · reader/segment.rs:1232–1254 ↔ SegmentTermsEnum.java:515–535,881–927,968–970

**Commits** · `2066cf8ba`, `d9611e379`

- segment.rs L1232 (`crates/lucene-search/src/reader/segment.rs#L1232`) · M80177, M80178, M80179

<a id="oseg-oseg_postings"></a>
## Oseg postings

Select pinned or current metadata. For requested and available positions, decode the occurrence groups using the field's positional streams. Otherwise read IDs and frequencies. Use one per document for IDs-only or absent frequencies and transfer vectors to MaterializedPostings.

Generic reader API. Work scales with document frequency and any selected occurrence streams. Java supplies a block decoder with distinct payload and offset flags.

**Compared paths** · reader/segment.rs:1261–1303, blocktree.rs:2512–2532,3101–3118 ↔ SegmentTermsEnum.java:990–999, Lucene104PostingsReader.java:256–264,411–470

**Commits** · `2066cf8ba`, `d9611e379`

- segment.rs L1261 (`crates/lucene-search/src/reader/segment.rs#L1261`) · M80182

<a id="oseg-oseg_offsets"></a>
## Oseg offsets

Resolve a positioned term's occurrences for one target doc and extract offset pairs. Without a position stream, advance materialized postings to the target and supply one negative offset pair per occurrence when present.

Rust convenience operation for highlighter access. The fallback includes building the postings iterator. Java clients combine seek, advance and offset calls.

**Compared paths** · reader/segment.rs:1306–1327 ↔ PostingsEnum.java:82–100, Lucene104PostingsReader.java:926–954

**Commits** · `30e11744e`

- segment.rs L1306 (`crates/lucene-search/src/reader/segment.rs#L1306`) · M80183

<a id="oseg-oseg_state"></a>
## Oseg state

Capture the saved or current block-tree state. Restore by pinning a copy of the target bytes and saved metadata. A different state representation falls back to an exact dictionary seek and reports a missing term.

Caller must provide a matching term and state. Pinning costs the key length and defers dictionary navigation.

**Compared paths** · reader/segment.rs:1329–1354 ↔ SegmentTermsEnum.java:1016–1044, TermsEnum.java:98–116

**Commits** · `d9611e379`

- segment.rs L1329 (`crates/lucene-search/src/reader/segment.rs#L1329`) · M80184, M80185

<a id="oseg-oseg_points"></a>
## Oseg points

Retrieve the field by number from the opened points reader and expose minimum and maximum packed bounds, total and indexed dimension counts, bytes per dimension, point count and document count.

The lookup presumes the field was checked at opening. Rust borrows boundary bytes and resolves the field on each call. Java clones boundary arrays and reads counts directly.

**Compared paths** · reader/segment.rs:1367–1371,1385–1405, points.rs:604–609 ↔ PointValues.java:476–496, BKDReader.java:1002–1034

**Commits** · `2066cf8ba`, `ac48e734c`

- segment.rs L1367 (`crates/lucene-search/src/reader/segment.rs#L1367`) · M80186, M80189, M80190, M80191, M80192, M80193, M80194, M80195

<a id="oseg-oseg_tree"></a>
## Oseg tree

Pass the field number and adapted visitor to the BKD traversal or estimate with reusable traversal scratch. The full estimate uses a maximum upper bound. Errors propagate to the caller.

Work follows the cells visited and, for intersections, their selected contents. This wrapper delegates traversal details to the codec.

**Compared paths** · reader/segment.rs:1375–1384, points.rs:682–707,730–772 ↔ PointValues.java:348–375,385–438

**Commits** · `2066cf8ba`

- segment.rs L1375 (`crates/lucene-search/src/reader/segment.rs#L1375`) · M80187, M80188

<a id="oseg-oseg_vector_ord"></a>
## Oseg vector ord

Read dimension, vector count and ordinal-to-document mapping from the codec for float and byte fields. Mapping errors are propagated.

The ordinal equals the document on dense fields. Sparse mapping uses separate codec metadata.

**Compared paths** · reader/segment.rs:1411–1419,1428–1436, vectors.rs:1241–1275,1394–1400 ↔ KnnVectorValues.java:43–85, OffHeapFloatVectorValues.java:63–70, OffHeapByteVectorValues.java:66–73

**Commits** · `2066cf8ba`

- segment.rs L1411 (`crates/lucene-search/src/reader/segment.rs#L1411`) · M80196, M80197, M80198, M80200, M80201, M80202

<a id="oseg-oseg_vector_rows"></a>
## Oseg vector rows

Return an owned float vector through the codec convenience method or copy the borrowed byte row into an owned vector. Propagate failures.

Per-call storage proportional to dimension. The Java readers reuse row arrays. Reader adapters only.

**Compared paths** · reader/segment.rs:1420–1422,1437–1439, vectors.rs:1513–1516,1557–1559 ↔ OffHeapFloatVectorValues.java:59–85, OffHeapByteVectorValues.java:59–81

**Commits** · `2066cf8ba`

- segment.rs L1420 (`crates/lucene-search/src/reader/segment.rs#L1420`) · M80199, M80203

<a id="oseg-oseg_presence"></a>
## Oseg presence

Resolve the presence region and backing bytes separately for each doc-values type, including both sorted set layouts. The numeric cache helper returns a shared sparse set only when decoding succeeds and the field is sparse.

The cache helper can construct the set on a miss and does not distinguish failure from absence. Other cursors have their own error handling.

**Compared paths** · reader/segment.rs:1452–1458,1484–1516 ↔ Lucene90DocValuesProducer.java:272–290,1092–1100,1430–1438,1567–1574,2158–2165,2398–2406

**Commits** · `dab4e065c`, `3dca853f7`, `be1ceba52`

- segment.rs L1452 (`crates/lucene-search/src/reader/segment.rs#L1452`) · M80204, M80206

<a id="oseg-oseg_substring"></a>
## Oseg substring

For a binary field with substring metadata, open the specialized index over its codec bytes unless a mask is present. Missing fields and ordinary binary layouts return no substring index.

Rust optional codec extension. The Java comparison establishes the standard binary access boundary only.

**Compared paths** · reader/segment.rs:1462–1479 ↔ CodecReader.java:160–166, Lucene90DocValuesProducer.java:1320–1332

**Commits** · `60169da32`, `cd0e5770f`

- segment.rs L1462 (`crates/lucene-search/src/reader/segment.rs#L1462`) · M80205

<a id="oseg-oseg_field_access"></a>
## Oseg field access

Borrow the segment's field metadata and live bits. The doc-values helper checks the declared type by name, resolves the field number's generation and returns a typed entry plus its data.

Metadata resolution precedes opening a cursor. Any missing component returns no entry.

**Compared paths** · reader/segment.rs:1518–1542 ↔ CodecReader.java:131–146, SegmentReader.java:215–216,234–236

**Commits** · `2066cf8ba`

- segment.rs L1518 (`crates/lucene-search/src/reader/segment.rs#L1518`) · M80207, M80208, M80209

<a id="oseg-oseg_open_terms"></a>
## Oseg open terms

Dispatch to SimpleText postings or resolve the named block-tree field and attach document, position and payload inputs. Unknown fields return no terms.

Input acquisition and dictionary lookup precede enumeration. No term seek in the wrapper.

**Compared paths** · reader/segment.rs:1544–1566 ↔ CodecReader.java:118–125, SegmentReader.java:291–293

**Commits** · `2066cf8ba`, `ac04e49f8`

- segment.rs L1544 (`crates/lucene-search/src/reader/segment.rs#L1544`) · M80210

<a id="oseg-oseg_numeric"></a>
## Oseg numeric

Open the typed SimpleText cursor or pair a presence iterator with the numeric or sorted-numeric reader. Multi-value state starts with an empty row and position zero.

Opening costs depend on density and cache admission. The multi-value region counts documents separately from values.

**Compared paths** · reader/segment.rs:1568–1588,1652–1678 ↔ CodecReader.java:150–156,180–187, Lucene90DocValuesProducer.java:875–885,2008–2024

**Commits** · `2066cf8ba`, `3dca853f7`, `ac04e49f8`

- segment.rs L1568 (`crates/lucene-search/src/reader/segment.rs#L1568`) · M80211, M80214

<a id="oseg-oseg_binary"></a>
## Oseg binary

Use the SimpleText binary cursor, substring block cursor or ordinary binary reader according to metadata. The ordinary cursor tracks whether emitted values require masking. The specialized cursor rejects a masked substring combination.

Block and presence storage depend on format. Masking and substring handling are port extensions.

**Compared paths** · reader/segment.rs:1590–1624 ↔ CodecReader.java:160–166, Lucene90DocValuesProducer.java:1320–1332

**Commits** · `2066cf8ba`, `3dca853f7`, `60169da32`, `ac04e49f8`, `cd0e5770f`

- segment.rs L1590 (`crates/lucene-search/src/reader/segment.rs#L1590`) · M80212

<a id="oseg-oseg_sorted"></a>
## Oseg sorted

Resolve SimpleText or binary sorted data. Binary values use presence, numeric ordinals and a terms dictionary. Sorted sets select single or multiple ordinal readers by layout, initially with an empty row.

No global remapping here. Opening the dictionary and presence state depends on codec and density.

**Compared paths** · reader/segment.rs:1626–1650,1680–1725 ↔ CodecReader.java:170–177,191–197, Lucene90DocValuesProducer.java:1476–1484,2296–2312

**Commits** · `2066cf8ba`, `3dca853f7`, `ac04e49f8`, `be1ceba52`

- segment.rs L1626 (`crates/lucene-search/src/reader/segment.rs#L1626`) · M80213, M80215

<a id="oseg-oseg_norms"></a>
## Oseg norms

Use the SimpleText numeric norms cursor or reject unindexed and omit-norms fields before opening binary norms. The binary path shares the presence cache using norms bytes as a separate backing.

Missing metadata or data returns no norms. Sparse cursor setup follows document density.

**Compared paths** · reader/segment.rs:1727–1754 ↔ CodecReader.java:211–219, SegmentReader.java:274–276

**Commits** · `2066cf8ba`, `a7852e477`, `ac04e49f8`, `be1ceba52`

- segment.rs L1727 (`crates/lucene-search/src/reader/segment.rs#L1727`) · M80216

<a id="oseg-oseg_geometry"></a>
## Oseg geometry

Resolve the SimpleText point tree or validate point dimensions and field membership in binary metadata. For vectors require positive dimension and the requested encoding before constructing a SimpleText or per-field flat reader.

Absent or mismatched fields return None. Presence of point metadata and availability of a vector reader are checked separately.

**Compared paths** · reader/segment.rs:1756–1819 ↔ CodecReader.java:223–265, Lucene90PointsReader.java:136–145

**Commits** · `2066cf8ba`, `9743511bc`, `ac04e49f8`

- segment.rs L1756 (`crates/lucene-search/src/reader/segment.rs#L1756`) · M80217, M80218, M80219

<a id="oseg-oseg_documents"></a>
## Oseg documents

Visit stored fields through the segment visitor. For term vectors, dispatch to SimpleText or request the binary document and retain visible fields when a hidden-field set is supplied.

Stored fields use visitor callbacks. Term-vector visibility filtering walks the returned fields after decoding.

**Compared paths** · reader/segment.rs:1821–1840 ↔ CodecReader.java:99–113, SegmentReader.java:252–265

**Commits** · `2066cf8ba`, `80e1059c1`, `ac04e49f8`

- segment.rs L1821 (`crates/lucene-search/src/reader/segment.rs#L1821`) · M80220, M80221

<a id="oseg-oseg_leaf_services"></a>
## Oseg leaf services

Delegate segment sort, core cache identity and integrity verification to the segment implementation. Return the concrete segment reference for direct-column consumers.

Borrowed metadata and identity are cheap. Integrity work depends on codec files. The concrete segment accessor is a Rust optimization.

**Compared paths** · reader/segment.rs:1842–1848,1889–1895 ↔ SegmentReader.java:371–377,400–405

**Commits** · `2066cf8ba`, `688e584ff`

- segment.rs L1842 (`crates/lucene-search/src/reader/segment.rs#L1842`) · M80222, M80223, M80226, M80227

<a id="oseg-oseg_skip"></a>
## Oseg skip

Return a skipper over the matching SimpleText field when configured or adapt the binary skip index by field number. Identify singleton sorted numeric fields using the SimpleText cardinality or absent binary address table.

SimpleText singleton inspection treats failures as false. Skipper opening propagates reader errors. Java may wrap numeric values as a singleton directly.

**Compared paths** · reader/segment.rs:1850–1887 ↔ CodecReader.java:201–207, Lucene90DocValuesProducer.java:2008–2012,2611–2623, SimpleTextDocValuesReader.java:675–686,950–955

**Commits** · `2066cf8ba`, `ac04e49f8`, `281bac611`, `44f1daa17`

- segment.rs L1850 (`crates/lucene-search/src/reader/segment.rs#L1850`) · M80224, M80225

<a id="oseg-oseg_totals"></a>
## Oseg totals

Delegate maximum and live document counts to the directory reader's saturating segment sums. Segment live counts are available without scanning deletion bits.

Each sum visits the segment list. Java stores maxDoc and caches numDocs after its initial computation.

**Compared paths** · reader/segment.rs:1905–1910, directory_reader.rs:3211–3222 ↔ BaseCompositeReader.java:81–90,142–167

**Commits** · `2066cf8ba`, `e6d70c00c`

- segment.rs L1905 (`crates/lucene-search/src/reader/segment.rs#L1905`) · M80228, M80229

