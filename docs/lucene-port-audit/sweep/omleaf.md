# Memory leaf access and ingestion

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="omleaf-mem_set_ords"></a>
## Mem set ords

Sequential ordinals start at zero, count is dictionary size, and lookup selects the slice by ordinal. Rust copies selected bytes, Java returns a scratch BytesRef.

Caller limits next_ord by the count. Invalid ordinal lookup has an explicit error.

**Compared paths** · memory/leaf.rs:526–543 vs MemoryIndex.java:1487–1516

**Commits** · `17879c70d`

- leaf.rs L526 (`crates/lucene-search/src/memory/leaf.rs#L526`) · M78295, M78296, M78297, M78298

<a id="omleaf-mem_point_bounds"></a>
## Mem point bounds

Filters the point list by field into borrowed slices on access. One dimension sorts values and takes endpoints. Higher dimensions update unsigned extrema per coordinate. Java guards preparation and reuses the result.

No point list yields None. Work depends on all points scanned and selected field cardinality.

**Compared paths** · memory/leaf.rs:563–594,746–765 vs MemoryIndex.java:1257–1314,1703–1708

**Commits** · `17879c70d`

- leaf.rs L563 (`crates/lucene-search/src/memory/leaf.rs#L563`) · M78299, M78322

<a id="omleaf-mem_point_intersect"></a>
## Mem point intersect

Compares the single cell once. Outside returns immediately, inside visits document zero per point, crossing includes packed bytes. Estimates respectively zero, all, or half rounded up.

Repeated visits identify points in one document. No subdivision.

**Compared paths** · memory/leaf.rs:600–622 vs MemoryIndex.java:2046–2100 and PointValues.java:348–371,414–435

**Commits** · `17879c70d`

- leaf.rs L600 (`crates/lucene-search/src/memory/leaf.rs#L600`) · M78300, M78301

<a id="omleaf-mem_point_metadata"></a>
## Mem point metadata

Borrows packed extrema, reports full dimension count for both dimension APIs, byte width, list length and one document in constant time.

Matches the one-node memory reader convention.

**Compared paths** · memory/leaf.rs:623–644 vs MemoryIndex.java:2104–2136

**Commits** · `17879c70d`

- leaf.rs L623 (`crates/lucene-search/src/memory/leaf.rs#L623`) · M78302, M78303, M78304, M78305, M78306, M78307, M78308

<a id="omleaf-mem_reader_identity"></a>
## Mem reader identity

One leaf and one document at ordinal and base zero. Borrows field metadata, no deletions mask, index sort or cache helpers.

Counts describe the document even without term fields.

**Compared paths** · memory/leaf.rs:652–677,801–807 vs MemoryIndex.java:1603–1610,2154–2163,2216–2228

**Commits** · `17879c70d`

- leaf.rs L652 (`crates/lucene-search/src/memory/leaf.rs#L652`) · M78309, M78310, M78311, M78312, M78313, M78314, M78327, M78328

<a id="omleaf-mem_dv_single"></a>
## Mem dv single

Checks type, gathers matching rows and selects the first numeric or binary value. The byte wrapper exposes sorted ordinal zero. Java reads per-field producers.

Missing or wrong type returns no iterator.

**Compared paths** · memory/leaf.rs:87–127,683–710 vs MemoryIndex.java:1588–1673

**Commits** · `17879c70d`

- leaf.rs L683 (`crates/lucene-search/src/memory/leaf.rs#L683`) · M78316, M78317, M78318

<a id="omleaf-mem_dv_many"></a>
## Mem dv many

Each cursor gathers and sorts numeric values or gathers already ordered sorted-set slices. Java cursors refer to prepared arrays.

Cursor storage scales with selected count and filtering sees the whole doc-value list.

**Compared paths** · memory/leaf.rs:87–127,711–738 vs MemoryIndex.java:1257–1265,1545–1586,1675–1694

**Commits** · `17879c70d`

- leaf.rs L711 (`crates/lucene-search/src/memory/leaf.rs#L711`) · M78319, M78320

<a id="omleaf-mem_norm_reader"></a>
## Mem norm reader

Wraps an existing optional norm in a numeric iterator. Java computes the cached norm on demand or at freeze.

Missing field or omitted norm yields no iterator.

**Compared paths** · memory/leaf.rs:740–745 vs MemoryIndex.java:1318–1338,2207–2213

**Commits** · `17879c70d`

- leaf.rs L740 (`crates/lucene-search/src/memory/leaf.rs#L740`) · M78321

<a id="omleaf-mem_vector_access"></a>
## Mem vector access

Both Rust accessors return None in a reader whose input API excludes vectors. Java holds one byte or float vector per field and exposes its iterator and scorer.

Java nearest-vector methods here have empty bodies. Separate from term vectors.

**Compared paths** · memory/leaf.rs:766–771, memory/mod.rs:365–370 vs MemoryIndex.java:645–646,761–809,1712–1735,2285–2408

**Commits** · `b87afc61b`, `17879c70d`

- leaf.rs L766 (`crates/lucene-search/src/memory/leaf.rs#L766`) · M78323, M78324

<a id="omleaf-mem_stored_visit"></a>
## Mem stored visit

Visits sorted field names with stop and skip, dispatching each selected stored type. Rust filters the stored row list per requested field and borrows binary data. Java traverses field-owned lists and copies binary bytes.

No document-ID validation. Work depends on selected fields and total values.

**Compared paths** · memory/leaf.rs:775–796 vs MemoryIndex.java:2166–2199

**Commits** · `17879c70d`, `d3957da31`

- leaf.rs L775 (`crates/lucene-search/src/memory/leaf.rs#L775`) · M78325

<a id="omleaf-mem_tv_access"></a>
## Mem tv access

Rust returns no term vector document. Java exposes its memory fields as term vectors for document zero.

Separate terms and postings interfaces remain available.

**Compared paths** · memory/leaf.rs:9–18,798–800, memory/mod.rs:717–720 vs MemoryIndex.java:1747–1775,2140–2150

**Commits** · `17879c70d`, `b87afc61b`

- leaf.rs L798 (`crates/lucene-search/src/memory/leaf.rs#L798`) · M78326

<a id="omleaf-mem_format_helpers"></a>
## Mem format helpers

Wraps illegal arguments, renders unpadded hexadecimal bytes in brackets and counts UTF-16 units for keyword offsets. Formatting creates one temporary string per byte.

Length saturates at the signed integer limit.

**Compared paths** · memory/mod.rs:49–62 vs MemoryIndex.java:554–578,700–706,1117–1122

**Commits** · `b87afc61b`

- mod.rs L49 (`crates/lucene-search/src/memory/mod.rs#L49`) · M78329, M78330, M78331

<a id="omleaf-mem_info_counts"></a>
## Mem info counts

Initializes field collections and statistics, assigns a frequency slot when a term gets a new ordinal, and increments frequency, maximum and total per occurrence.

Uses saturating counters and a field-local term pool.

**Compared paths** · memory/mod.rs:99–136 vs MemoryIndex.java:912–923,962–971,1165–1236

**Commits** · `b87afc61b`

- mod.rs L99 (`crates/lucene-search/src/memory/mod.rs#L99`) · M78332, M78333, M78334

<a id="omleaf-mem_info_layout"></a>
## Mem info layout

Sorts distinct ordinal keys by unsigned bytes. Prefix sums over frequencies allocate grouped occurrence slices and scatter full fixed-width entries in arrival order. Java writes linked slices per term during indexing.

Additional arrays scale with terms and occurrence width. Unstable ordering is safe for distinct keys.

**Compared paths** · memory/mod.rs:140–168 vs MemoryIndex.java:912–932,962–987,1251–1255

**Commits** · `b87afc61b`, `a0861906e`

- mod.rs L140 (`crates/lucene-search/src/memory/mod.rs#L140`) · M78335, M78336

<a id="omleaf-mem_norm_cache"></a>
## Mem norm cache

Computes a cached norm from position, token and overlap counts, peak frequency and unique terms. Similarity change invalidates all cached norms except on identity reuse.

Changing similarity is rejected once frozen. No claim of invalidation on later field additions.

**Compared paths** · memory/mod.rs:172–195,629–641 vs MemoryIndex.java:1004–1014,1318–1338

**Commits** · `b87afc61b`, `17879c70d`

- mod.rs L172 (`crates/lucene-search/src/memory/mod.rs#L172`) · M78337, M78338, M78359

<a id="omleaf-mem_token_write"></a>
## Mem token write

Starts at position minus one or applies gaps to the prior end. Records ordinals, position, optional offsets and payload indices, counts overlap and preserves final offset for later values.

Nonempty payloads are copied. Empty payloads use the sentinel. Position arithmetic saturates.

**Compared paths** · memory/mod.rs:210–244,581–625 vs MemoryIndex.java:935–997

**Commits** · `b87afc61b`

- mod.rs L210 (`crates/lucene-search/src/memory/mod.rs#L210`) · M78339, M78340, M78357, M78358

<a id="omleaf-mem_setup"></a>
## Mem setup

Default BM25, unfrozen state, empty ordered field map, optional offsets and payload flags. The default field type enables positions and term vectors.

Java also configures recycling pools. Reader-visible metadata is established separately.

**Compared paths** · memory/mod.rs:263–308 vs MemoryIndex.java:400–466

**Commits** · `b87afc61b`

- mod.rs L263 (`crates/lucene-search/src/memory/mod.rs#L263`) · M78341, M78342, M78343, M78344, M78345, M78346

<a id="omleaf-mem_analyze"></a>
## Mem analyze

Text streams run reset, token emission, end and close with analyzer gaps. Explicit token lists use supplied gaps and the same writer.

Streamed and materialized inputs have different temporary storage. Error paths need separate lifecycle review.

**Compared paths** · memory/mod.rs:311–354 vs MemoryIndex.java:479–490,694–698,935–997

**Commits** · `b87afc61b`

- mod.rs L311 (`crates/lucene-search/src/memory/mod.rs#L311`) · M78347, M78348

<a id="omleaf-mem_ingest"></a>
## Mem ingest

Loops document fields, registering metadata and dispatching inversion, doc values, packed points and stored values. Binary inversion uses a direct term. Java asks for a token stream first.

Rust excludes vector fields before registration. Tokenized fields need an analyzer on this path.

**Compared paths** · memory/mod.rs:358–451 vs MemoryIndex.java:532–543,588–648,753–829

**Commits** · `b87afc61b`

- mod.rs L358 (`crates/lucene-search/src/memory/mod.rs#L358`) · M78349, M78350

<a id="omleaf-mem_keywords"></a>
## Mem keywords

Builds one owned token per keyword, counting UTF-16 offset units with a one-unit gap. Java returns a token stream over the collection.

Materialized token count follows input length, including duplicate keywords.

**Compared paths** · memory/mod.rs:455–473 vs MemoryIndex.java:554–579

**Commits** · `b87afc61b`

- mod.rs L455 (`crates/lucene-search/src/memory/mod.rs#L455`) · M78351

<a id="omleaf-mem_schema"></a>
## Mem schema

Uses ordered field lookup, creation-order numbering and initial occurrence width. Rejects frozen changes, merges new dimensions or doc-value type and checks incompatible existing types.

The dimension transition branch is conditioned on changed dimension count, as in Java.

**Compared paths** · memory/mod.rs:475–532 vs MemoryIndex.java:700–751

**Commits** · `b87afc61b`

- mod.rs L475 (`crates/lucene-search/src/memory/mod.rs#L475`) · M78352, M78353

<a id="omleaf-mem_dv_write"></a>
## Mem dv write

Appends sorted numeric values in input order, uses a BTreeSet for sorted-set uniqueness, and rejects duplicate numeric, binary or sorted singleton values with field-specific errors.

Java sorted-set storage hashes then sorts. Ordered insertion cost depends on distinct cardinality and byte comparisons.

**Compared paths** · memory/mod.rs:535–556,884–889 vs MemoryIndex.java:831–910

**Commits** · `b87afc61b`

- mod.rs L535 (`crates/lucene-search/src/memory/mod.rs#L535`) · M78354, M78355, M78369

<a id="omleaf-mem_binary_term"></a>
## Mem binary term

Increments token and frequency totals, records the current position then increments it, optionally appending zeros for offsets and minus one for payload.

Java enters this helper only when tokenStream returns null. Rust dispatches on inversion type.

**Compared paths** · memory/mod.rs:560–577 vs MemoryIndex.java:604–613,912–933 and Field.java:465–487

**Commits** · `b87afc61b`

- mod.rs L560 (`crates/lucene-search/src/memory/mod.rs#L560`) · M78356

<a id="omleaf-mem_freeze_reset"></a>
## Mem freeze reset

Builds and shares a reader before marking frozen. Reset clears fields and payloads, restores default similarity and releases the frozen reference. Java prepares term order, values and norms in place.

Rust reader construction may fail, and external reader references may outlive reset.

**Compared paths** · memory/mod.rs:649–656,676–682 vs MemoryIndex.java:1037–1042,1238–1242,2232–2241

**Commits** · `b87afc61b`

- mod.rs L649 (`crates/lucene-search/src/memory/mod.rs#L649`) · M78360, M78362

<a id="omleaf-mem_dictionary_export"></a>
## Mem dictionary export

Exports owned field names and sorted distinct term byte vectors, traversing the ordered map and sorting ordinals per field for monitor use.

Rust-specific owned bulk export includes fields without terms. Java iterator filters empty fields.

**Compared paths** · memory/mod.rs:661–673 vs MemoryIndex.java:1251–1255,1755–1775,1885–1895

**Commits** · `a0861906e`, `4c5e67d72`

- mod.rs L661 (`crates/lucene-search/src/memory/mod.rs#L661`) · M78361

<a id="omleaf-mem_query_entry"></a>
## Mem query entry

Gets the shared frozen or fresh reader and asks for a score or presence. The reader searches one top hit. Java uses a complete collector with one score slot.

A zero score alone does not distinguish a miss from a zero-scoring hit.

**Compared paths** · memory/mod.rs:695–702, memory/reader.rs:443–475 vs MemoryIndex.java:1023–1028,1052–1094

**Commits** · `b87afc61b`, `3d126e452`

- mod.rs L695 (`crates/lucene-search/src/memory/mod.rs#L695`) · M78364, M78365

<a id="omleaf-mem_document_snapshot"></a>
## Mem document snapshot

Orders fields by number, computes norms, groups occurrences into sorted postings with position checks and flat payload bytes, gathers typed values and stores fields by name. Passes owned snapshot and shared similarity to the reader.

Java exposes Info structures. Rust snapshot work follows total indexed and stored data, including payload bytes.

**Compared paths** · memory/mod.rs:709–823 vs MemoryIndex.java:1165–1242,1574–1586,1944–2034

**Commits** · `b87afc61b`

- mod.rs L709 (`crates/lucene-search/src/memory/mod.rs#L709`) · M78366, M78367

<a id="omleaf-mem_debug"></a>
## Mem debug

Walks fields and byte-sorted terms, formats frequencies and positions with optional offsets and payloads, and appends field and global totals.

Rust groups occurrence integers and joins intermediate strings per term. Debug output only.

**Compared paths** · memory/mod.rs:827–880 vs MemoryIndex.java:1102–1162

**Commits** · `b87afc61b`

- mod.rs L827 (`crates/lucene-search/src/memory/mod.rs#L827`) · M78368

<a id="omleaf-mem_explicit"></a>
## Mem explicit

Constructs writer input from each field by copying term bytes, frequency, positions and offsets, expanding payload lengths to byte vectors and cloning stored rows, points and doc values.

Segment conversion for codec-backed access. Java directly uses its memory leaf.

**Compared paths** · memory/reader.rs:85–122,365–385 vs MemoryIndex.java:1023–1028,1574–1586

**Commits** · `b87afc61b`

- reader.rs L85 (`crates/lucene-search/src/memory/reader.rs#L85`) · M78370

<a id="omleaf-mem_codec_build"></a>
## Mem codec build

Skips empty fields, encodes one-document postings with norms, opens shared block-tree inputs, writes dense norms and resolves each norm entry by scanning field numbers for a name before fetching term statistics.

No terms yields no in-memory segment. Name resolution work depends on norm and field counts.

**Compared paths** · memory/reader.rs:149–238 vs MemoryIndex.java:1023–1028,1574–1586,2207–2213

**Commits** · `b87afc61b`, `17879c70d`

- reader.rs L149 (`crates/lucene-search/src/memory/reader.rs#L149`) · M78371

<a id="omleaf-mem_codec_searcher"></a>
## Mem codec searcher

Opens document and optional position and payload inputs, builds a field-name norm map, supplies a single uncached segment of size one and installs the configured similarity before invoking the caller.

No points or segment reader attached. The separate fallback is caller-dependent.

**Compared paths** · memory/reader.rs:241–289 vs MemoryIndex.java:1023–1028,1052–1083

**Commits** · `b87afc61b`, `1a6330064`, `f276c09f1`

- reader.rs L241 (`crates/lucene-search/src/memory/reader.rs#L241`) · M78372

<a id="omleaf-mem_schema_lookup"></a>
## Mem schema lookup

Clones field descriptors with observed payload flags, sorts an index by name for binary search, initializes lazy forms and can render document plus metadata for diagnostics.

Debug formatting follows snapshot size. Java keeps its ordered field map.

**Compared paths** · memory/reader.rs:314–348 vs MemoryIndex.java:1571–1586,1747–1769

**Commits** · `17879c70d`, `4c5e67d72`

- reader.rs L314 (`crates/lucene-search/src/memory/reader.rs#L314`) · M78373, M78374, M78375

<a id="omleaf-mem_lazy_codec"></a>
## Mem lazy codec

Returns no memory segment for points or doc values. Otherwise reads a cached optional value, builds on a miss and publishes via OnceLock.

Build precedes get_or_init. Java has no equivalent codec conversion on this path.

**Compared paths** · memory/reader.rs:352–361 vs MemoryIndex.java:1023–1028,1574–1586

**Commits** · `b87afc61b`, `17879c70d`

- reader.rs L352 (`crates/lucene-search/src/memory/reader.rs#L352`) · M78376

