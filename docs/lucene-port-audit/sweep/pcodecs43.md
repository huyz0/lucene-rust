# HNSW vector codec and IDVersion reader

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs43-hnsw_filtered_dispatch_tests"></a>
## Hnsw filtered dispatch tests

At 5 percent acceptance the threshold 60 path asks for one to five accepted hits with best score at least 99 percent of exact. The zero threshold path checks membership. The direct filtered helper rejects zero and full filter sizes, short masks and empty seeds.

The ordinary masked arm permits an empty result and neither strategy records the graph path in these assertions. The public dispatcher separately normalizes empty seeds for filtered calls.

**Compared paths** · hnsw_vectors/tests.rs:1476–1543 vs HnswGraphSearcher.java:137–162, FilteredHnswGraphSearcher.java:75–85 and SeededHnswGraphSearcher.java:63–76

**Commits** · `eda59257b`, `209aa0bb8`, `03b6c7c59`

- tests.rs L1476 (`crates/lucene-codecs/src/hnsw_vectors/tests.rs#L1476`) · M53618, M53619

<a id="pcodecs43-hnsw_merge_selection_test"></a>
## Hnsw merge selection test

Compares the live population of a 3000-node graph losing 30 percent with a later clean graph of size 2500, asserting selection of source one.

Direct add_readers test only. Overlapping output IDs are unused by that selector and this fixture does not check ordinal assignment or the reverse order.

**Compared paths** · hnsw_vectors/tests.rs:1549–1573 vs IncrementalHnswGraphMerger.java:132–149

**Commits** · `8f84e60f4`

- tests.rs L1549 (`crates/lucene-codecs/src/hnsw_vectors/tests.rs#L1549`) · M53620

<a id="pcodecs43-hnsw_codec_frame"></a>
## Hnsw codec frame

Builds paired index and metadata byte buffers with checked dimension, nonnegative count, graph-derived M or configured M for absent graphs, per-field start and length, field terminator and two checksums. Corrupt metadata becomes a typed error.

This writer takes numeric field descriptors directly. Java derives identifiers and dimensions from FieldInfo. The caller must supply coherent flat-vector files.

**Compared paths** · hnsw_vectors.rs:112–213 vs Lucene99HnswVectorsWriter.java:564–607,610–652 and Lucene99HnswVectorsReader.java:97–113

**Commits** · `eb76a889c`

- hnsw_vectors.rs L112 (`crates/lucene-codecs/src/hnsw_vectors.rs#L112`) · M53621, M53622

<a id="pcodecs43-hnsw_serial_reuse"></a>
## Hnsw serial reuse

Bounds the merged count before conversion, skips tiny fields, checks connection and beam limits, and either rebuilds or places a qualifying base first. Clean reused graphs are ordered by decreasing size. A coverage bitmap is allocated when some source lacks a reusable graph.

The source list must include exactly the contributing vector fields. Reuse and rebuild can produce different graph topology.

**Compared paths** · hnsw_vectors.rs:289–388 vs IncrementalHnswGraphMerger.java:162–194,242–249

**Commits** · `eb76a889c`, `ffdc0dafc`

- hnsw_vectors.rs L289 (`crates/lucene-codecs/src/hnsw_vectors.rs#L289`) · M53624

<a id="pcodecs43-hnsw_parallel_reuse"></a>
## Hnsw parallel reuse

Scales the 40 percent deletion threshold by worker count down to a five percent floor. Copies at most one graph, creates independent scorers and sends the remaining ordinals to worker batches. Java also limits reuse to the base and hands the pruned graph to its concurrent builder.

5fbefcd9e records a cost tradeoff from repair measurements at specific graph settings. Graph construction order depends on scheduling and the chosen threshold does not predict recall or speed on other distributions.

**Compared paths** · hnsw_vectors.rs:237–255,401–465 vs ConcurrentHnswMerger.java:79–119 and Lucene99HnswVectorsWriter.java:670–690

**Commits** · `ffdc0dafc`, `5fbefcd9e`

- hnsw_vectors.rs L249 (`crates/lucene-codecs/src/hnsw_vectors.rs#L249`) · M53623, M53625

<a id="pcodecs43-hnsw_live_candidate"></a>
## Hnsw live candidate

Checks the source ordinal length against graph size. Counts nonnegative mapped documents, calculates deletion percentage using widened arithmetic and chooses the first eligible maximum live count. Only complete populations join the clean list.

Rust derives liveness from the mapping. Java has a separate nullable live mask. Graphless and empty inputs do not enter selection.

**Compared paths** · hnsw_vectors.rs:470–544 vs IncrementalHnswGraphMerger.java:111–151,252–267

**Commits** · `ffdc0dafc`, `8f84e60f4`, `5fbefcd9e`

- hnsw_vectors.rs L470 (`crates/lucene-codecs/src/hnsw_vectors.rs#L470`) · M53626, M53627

<a id="pcodecs43-hnsw_reassign_ordinals"></a>
## Hnsw reassign ordinals

Builds one reverse hash table per selected graph, excludes dropped mappings, initializes old-to-new ordinals to minus one and searches selected tables in order for each merged document. Marks any supplied initialization mask on a hit.

Expected hash lookup cost per table. First matching source wins. The calling contract requires coherent disjoint merged document maps.

**Compared paths** · hnsw_vectors.rs:550–601 vs IncrementalHnswGraphMerger.java:196–238 and ConcurrentHnswMerger.java:131–177

**Commits** · `eb76a889c`, `e0f00a118`, `ffdc0dafc`

- hnsw_vectors.rs L550 (`crates/lucene-codecs/src/hnsw_vectors.rs#L550`) · M53628

<a id="pcodecs43-hnsw_write_adjacency"></a>
## Hnsw write adjacency

Orders nodes by level and ordinal, sorts each neighbor list in scratch, checks every node including the first, removes duplicates and writes the count with group-coded deltas. Records per-node byte lengths by level.

Sorting a copy preserves caller adjacency order. Scratch scales with degree and stored lengths scale with the total number of node-level memberships.

**Compared paths** · hnsw_vectors.rs:605–666 vs Lucene99HnswVectorsWriter.java:564–607

**Commits** · `eb76a889c`

- hnsw_vectors.rs L605 (`crates/lucene-codecs/src/hnsw_vectors.rs#L605`) · M53629

<a id="pcodecs43-hnsw_write_metadata"></a>
## Hnsw write metadata

Records the graph region, shape, count, degree and levels. A missing graph writes zero levels. For actual graphs it checks level-zero count, delta-codes upper memberships from the back and writes cumulative list starts with direct monotonic blocks of 65536.

The graph carries its own M while the Java metadata writer uses configured M. Packed residual size depends on spacing.

**Compared paths** · hnsw_vectors.rs:669–765 vs Lucene99HnswVectorsWriter.java:610–667

**Commits** · `eb76a889c`

- hnsw_vectors.rs L669 (`crates/lucene-codecs/src/hnsw_vectors.rs#L669`) · M53630

<a id="pcodecs43-hnsw_open_frame"></a>
## Hnsw open frame

Checks paired version, ID, suffix and both file checksums. Reads numeric descriptors until the negative-one sentinel and wraps the table in shared ownership. Compatibility construction accepts entries already decoded by the retired format.

The compatibility entry point trusts its caller for file checks. Primary open receives byte slices without FieldInfos.

**Compared paths** · hnsw_vectors.rs:803–878 vs Lucene99HnswVectorsReader.java:87–130,159–209 and Lucene95HnswVectorsReader.java:112–148

**Commits** · `eb76a889c`, `7d2a9fec2`, `3b0b1c71a`

- hnsw_vectors.rs L803 (`crates/lucene-codecs/src/hnsw_vectors.rs#L803`) · M53631, M53632

<a id="pcodecs43-hnsw_reader_rebind"></a>
## Hnsw reader rebind

Returns borrowed field descriptors and the stored version. Detaching replaces only the graph byte slice and reattaching borrows a new slice while sharing the immutable descriptor table, constant work in field count.

The caller must provide the original graph data. Reattachment intentionally performs no identity or checksum validation.

**Compared paths** · hnsw_vectors.rs:880–907 vs Lucene99HnswVectorsReader.java:136–147

**Commits** · `3b0b1c71a`, `eb76a889c`

- hnsw_vectors.rs L880 (`crates/lucene-codecs/src/hnsw_vectors.rs#L880`) · M53633, M53634, M53635, M53636

<a id="pcodecs43-hnsw_field_lookup"></a>
## Hnsw field lookup

Matches the first numeric field descriptor, returning metadata size without opening values. Graph retrieval distinguishes unknown fields, a zero-length graph and a graph with an offset table.

The ordered descriptor table is shared. Lookup work depends on field position and the number of fields in this codec instance.

**Compared paths** · hnsw_vectors.rs:909–937 vs Lucene99HnswVectorsReader.java:296–303,406–424,435–437

**Commits** · `eb76a889c`, `847767c22`

- hnsw_vectors.rs L909 (`crates/lucene-codecs/src/hnsw_vectors.rs#L909`) · M53637, M53638, M53639

<a id="pcodecs43-hnsw_read_metadata"></a>
## Hnsw read metadata

Decodes encoding, distance, graph region and field shape. Checks positive dimension and M, bounds regions using widened sums, grows upper-level lists from available input and checks delta arithmetic. Tracks the implicit level zero and loads address metadata only for positive offset counts.

Checks protect individual regions. Nonnegative deltas allow equality. Metadata alone does not establish cross-file consistency or topology.

**Compared paths** · hnsw_vectors.rs:940–1130 vs Lucene99HnswVectorsReader.java:199–264,484–541

**Commits** · `eb76a889c`, `7d2a9fec2`, `3b0b1c71a`

- hnsw_vectors.rs L940 (`crates/lucene-codecs/src/hnsw_vectors.rs#L940`) · M53640, M53641

<a id="pcodecs43-hnsw_graph_view"></a>
## Hnsw graph view

Slices graph and offset data, computes cumulative level bases, shares upper memberships, owns monotonic metadata, sets entry to the first top-level node or zero, and allocates two M scratch slots. Accessors return shape values directly.

Scratch uses u64 for delta decoding compared with Java int. The zero-length graph branch is handled before view construction.

**Compared paths** · hnsw_vectors.rs:1159–1247 vs Lucene99HnswVectorsReader.java:555–581,615–647

**Commits** · `eb76a889c`, `3b0b1c71a`

- hnsw_vectors.rs L1159 (`crates/lucene-codecs/src/hnsw_vectors.rs#L1159`) · M53642, M53643, M53644, M53645, M53646

<a id="pcodecs43-hnsw_seek_neighbors"></a>
## Hnsw seek neighbors

Indexes level zero directly, binary searches upper lists and fetches the monotonic start. Decodes old vInts or grouped deltas into bounded scratch and validates each accumulated ordinal. Level-zero prefetch is optional and clipped to available bytes. Enumeration returns ordered owned vectors.

Upper search is logarithmic in membership plus degree to drain. Dense enumeration output scales with graph size. Prefetch length is a heuristic, independent of decoding.

**Compared paths** · hnsw_vectors.rs:1250–1362 vs Lucene99HnswVectorsReader.java:584–612,650–656 and HnswGraph.java:148–158

**Commits** · `eb76a889c`, `72d1c77fb`

- hnsw_vectors.rs L1250 (`crates/lucene-codecs/src/hnsw_vectors.rs#L1250`) · M53647, M53648, M53649

<a id="pcodecs43-hnsw_query_wrapper"></a>
## Hnsw query wrapper

Checks accept-mask length against vector and graph limits, rejects negative cardinality, and returns empty for zero vectors or requested hits. Otherwise delegates with a bounded heap. Each exhaustive flush charges the batch and submits its scores only when the maximum beats the competitive threshold.

The intervening dispatcher was already reviewed and receives no additional method credit. A batch is the charging unit. Returned identifiers are vector ordinals.

**Compared paths** · hnsw_vectors.rs:1435–1484,1579–1595 vs Lucene99HnswVectorsReader.java:350–402 and TopKnnCollector.java:39–69

**Commits** · `eb76a889c`, `e795e7001`

- hnsw_vectors.rs L1435 (`crates/lucene-codecs/src/hnsw_vectors.rs#L1435`) · M53650, M53652

<a id="pcodecs43-idversion_settings"></a>
## Idversion settings

Defaults to 25 and 48 pending terms per block. The custom constructor delegates validation of minimum size, ordering and space for two minimum-minus-one fragments to writer options. Accessors return the stored settings.

Rust arguments are usize. Java int limits and arithmetic at extreme constructor values are outside ordinary block sizing.

**Compared paths** · idversion/mod.rs:91–127 and postings_writer.rs:688–708 vs IDVersionPostingsFormat.java:67–78 and Lucene103BlockTreeTermsWriter.java:217–223,346–367

**Commits** · `f7ed85112`

- mod.rs L91 (`crates/lucene-codecs/src/idversion/mod.rs#L91`) · M53653, M53654, M53655, M53656

<a id="pcodecs43-idversion_payload"></a>
## Idversion payload

Reading decodes an eight-byte big-endian signed integer. Writing first checks zero through the 62-bit maximum inclusive then returns the eight bytes.

The fixed array specifies the width statically. The decoder itself does not apply the writer range check.

**Compared paths** · idversion/mod.rs:130–148 vs IDVersionPostingsFormat.java:56–62,111–130

**Commits** · `f7ed85112`

- mod.rs L132 (`crates/lucene-codecs/src/idversion/mod.rs#L132`) · M53657, M53658

<a id="pcodecs43-idversion_doc_cursor"></a>
## Idversion doc cursor

The initial document is minus one. A first next or a first advance up to the sole ID produces it. Any later movement exhausts the cursor. Cost and frequency are one and absent positions yield minus one.

Java exposes reset for reuse. The Rust cursor is a small value with no allocation and omits the unsupported payload operation.

**Compared paths** · idversion/mod.rs:176–228 vs SingleDocsEnum.java:25–75

**Commits** · `f7ed85112`

- mod.rs L178 (`crates/lucene-codecs/src/idversion/mod.rs#L178`) · M53659, M53660, M53661, M53662, M53663, M53664, M53665

<a id="pcodecs43-idversion_position_cursor"></a>
## Idversion position cursor

Stores version and initial position alongside the one-document cursor. Next resets position, successful advance resets it as well. Cost and frequency are constant one.

No multi-document or multi-position state is represented. The normal caller advances forward then asks for exactly one position.

**Compared paths** · idversion/mod.rs:240–286 vs SinglePostingsEnum.java:29–76

**Commits** · `f7ed85112`

- mod.rs L242 (`crates/lucene-codecs/src/idversion/mod.rs#L242`) · M53666, M53667, M53668, M53669, M53670, M53671

<a id="pcodecs43-idversion_position_data"></a>
## Idversion position data

The one position is zero with both offsets absent. Rust returns version bytes on request and Java writes a reusable payload during nextPosition.

Java asserts the expected position state and calls the checked encoder. Rust converts the i64 directly. Agreement here assumes the writer supplied a valid version.

**Compared paths** · idversion/mod.rs:288–317 vs SinglePostingsEnum.java:79–100 and IDVersionPostingsFormat.java:115–130

**Commits** · `f7ed85112`

- mod.rs L290 (`crates/lucene-codecs/src/idversion/mod.rs#L290`) · M53672, M53673, M53674, M53675

<a id="pcodecs43-idversion_directory_helpers"></a>
## Idversion directory helpers

Converts structural problems to Corrupted, reads a bounded length-prefixed byte vector and seeks via the trailing i64 before the footer. Bounds the directory start against the pointer location.

File-local checks only. Bounds prevent allocating from a length larger than the available input.

**Compared paths** · idversion/reader.rs:37–65 vs VersionBlockTreeTermsReader.java:193–206

**Commits** · `f7ed85112`

- reader.rs L37 (`crates/lucene-codecs/src/idversion/reader.rs#L37`) · M53676, M53677, M53678

<a id="pcodecs43-idversion_open"></a>
## Idversion open

Checks matching headers, performs the index checksum, validates postings header and dictionary footer structure, then reads both field directories. Resolves field names, checks document count conversion and range, and rejects duplicate names in the ordered map.

Takes ownership of the terms dictionary. Complete dictionary checksum verification is deferred. The field-name function is supplied by the caller.

**Compared paths** · idversion/reader.rs:74–167 vs VersionBlockTreeTermsReader.java:55–191

**Commits** · `f7ed85112`

- reader.rs L74 (`crates/lucene-codecs/src/idversion/reader.rs#L74`) · M53679

<a id="pcodecs43-idversion_field_access"></a>
## Idversion field access

Performs name lookup in a balanced tree, iterates its keys in native order and reports the number of fields. Iterator creation pairs the located descriptor with borrowed dictionary data.

Lookup scales logarithmically with field count and includes string comparisons. Ordering is a property of the host string type.

**Compared paths** · idversion/reader.rs:170–182,198–202 vs VersionBlockTreeTermsReader.java:224–238 and VersionFieldReader.java:149–152

**Commits** · `f7ed85112`

- reader.rs L170 (`crates/lucene-codecs/src/idversion/reader.rs#L170`) · M53680, M53681, M53682, M53684

<a id="pcodecs43-idversion_integrity"></a>
## Idversion integrity

The explicit integrity call checks the full retained dictionary against its footer. Java also calls the postings reader integrity hook.

The index was already fully verified on open. This check reads bytes proportionally to dictionary size.

**Compared paths** · idversion/reader.rs:184–195 vs VersionBlockTreeTermsReader.java:240–247

**Commits** · `f7ed85112`

- reader.rs L188 (`crates/lucene-codecs/src/idversion/reader.rs#L188`) · M53683

<a id="pcodecs43-idversion_field_index"></a>
## Idversion field index

Decodes the root file pointer by removing output flag bits, validates the index start, opens the typed pair-output FST prefix and requires an empty-input output. Stores the field descriptor, code and term bounds.

Each field opens its index separately. The empty-output check verifies root presence and does not prove all descendant block pointers.

**Compared paths** · idversion/reader.rs:207–238 vs VersionFieldReader.java:51–104

**Commits** · `f7ed85112`

- reader.rs L207 (`crates/lucene-codecs/src/idversion/reader.rs#L207`) · M53685

<a id="pcodecs43-idversion_statistics"></a>
## Idversion statistics

Exposes numeric field identity and derives all aggregate statistics from term count. The earlier maxDoc check protects the narrowing conversion to document count.

The primary-key model assumes a one-to-one relation between terms and documents with values.

**Compared paths** · idversion/reader.rs:240–264 vs VersionFieldReader.java:64–75,154–172 and VersionBlockTreeTermsReader.java:142–159

**Commits** · `f7ed85112`

- reader.rs L241 (`crates/lucene-codecs/src/idversion/reader.rs#L241`) · M53686, M53687, M53688, M53689, M53690

<a id="pcodecs43-idversion_bounds"></a>
## Idversion bounds

Returns borrowed minimum and maximum terms, the pair-valued root code and the stored dictionary and index pointers without additional traversal.

Java provides a fallback for old descriptors with missing bounds. This parser reads both bounds from the current directory format.

**Compared paths** · idversion/reader.rs:266–289 vs VersionFieldReader.java:35–47,72–91,107–125

**Commits** · `f7ed85112`

- reader.rs L267 (`crates/lucene-codecs/src/idversion/reader.rs#L267`) · M53691, M53692, M53693, M53694, M53695

<a id="pcodecs43-idversion_frame_decode"></a>
## Idversion frame decode

Maps invalid block reads to Corrupted. Reads a signed zigzag version delta through a bounded input and commits the new position on success. Reads floor labels as unsigned bytes and advances the caller cursor.

These are local data readers. Version arithmetic, block selection and term ordering occur in the frame and cursor.

**Compared paths** · idversion/terms_enum.rs:24–44 vs IDVersionPostingsReader.java:53–63 and IDVersionSegmentTermsEnumFrame.java:106–107,216–217

**Commits** · `f7ed85112`, `ebc1194db`

- terms_enum.rs L24 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L24`) · M53696, M53697, M53698

