# Parallel and segment readers

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="opara-parallel_point_vector"></a>
## Parallel point vector

Resolve the field's first owner and delegate point or float/byte vector access. Missing owners return absence without probing later readers.

Rust hashes owner names while Java uses a sorted map. Vector search dispatch is separate.

**Compared paths** · reader/parallel.rs:244–255 vs ParallelLeafReader.java:446–465

**Commits** · `2066cf8ba`

- parallel.rs L244 (`crates/lucene-search/src/reader/parallel.rs#L244`) · M80070, M80071, M80072

<a id="opara-parallel_stored"></a>
## Parallel stored

Visit all stored readers in order. A remapping visitor translates source numbers to merged numbers by name and preserves the incoming number on a miss.

Java visitors receive source FieldInfo. Number interpretation depends on the merged schema.

**Compared paths** · reader/parallel.rs:257–267, reader/mod.rs:1377–1416 vs ParallelLeafReader.java:278–298

**Commits** · `2066cf8ba`

- parallel.rs L257 (`crates/lucene-search/src/reader/parallel.rs#L257`) · M80073

<a id="opara-parallel_term_vectors"></a>
## Parallel term vectors

Gather selected readers' vectors once per document, remap numbers, keep first-owner fields and emit in name order using tree maps. No qualifying field yields absence.

Java builds a first-owner map but retrieves vectors from every reader with vectors.

**Compared paths** · reader/parallel.rs:271–297 vs ParallelLeafReader.java:154–171,328–375

**Commits** · `2066cf8ba`, `2fb6707cd`

- parallel.rs L271 (`crates/lucene-search/src/reader/parallel.rs#L271`) · M80074

<a id="opara-parallel_metadata"></a>
## Parallel metadata

Borrow the validated sort and combine child creation version, minimum version and block metadata. Empty input uses the current version.

Combining metadata invokes child accessors. Java saves the result at initialization.

**Compared paths** · reader/parallel.rs:298–303, reader/mod.rs:991–1018 vs ParallelLeafReader.java:126–153,174–193,503–506

**Commits** · `2066cf8ba`, `457465b92`

- parallel.rs L298 (`crates/lucene-search/src/reader/parallel.rs#L298`) · M80075, M80076

<a id="opara-parallel_leaf_services"></a>
## Parallel leaf services

Only one identical reader serving both roles can supply a core cache helper. Skipper and sorted numeric singleton access follow the first owner with absent and false defaults.

The singleton flag models Java's unwrap. Identity compares shared allocations.

**Compared paths** · reader/parallel.rs:151–159,304–317 vs ParallelLeafReader.java:301–312,418–422,432–436, DocValues.java:189–195

**Commits** · `2066cf8ba`, `281bac611`, `ac04e49f8`

- parallel.rs L304 (`crates/lucene-search/src/reader/parallel.rs#L304`) · M80077, M80078, M80079

<a id="opara-parallel_checks"></a>
## Parallel checks

Invoke integrity checks over concatenated main and stored readers until completion or the first error. Java iterates its identity set.

The setup determines whether both roles refer to the same reader. Checksum costs are delegated.

**Compared paths** · reader/parallel.rs:319–328 vs ParallelLeafReader.java:54–56,100–101,489–495

**Commits** · `2066cf8ba`

- parallel.rs L319 (`crates/lucene-search/src/reader/parallel.rs#L319`) · M80080

<a id="opara-parallel_join"></a>
## Parallel join

Use main inputs for stored fields by default. Reject stored-only composites, differing maxima, leaf counts or per-leaf sizes. Flatten handles and assemble a synthetic parallel leaf per aligned position.

Validation costs depend on leaf counts and child traversal. Shared handles control Rust lifetime.

**Compared paths** · reader/parallel.rs:345–416 vs ParallelCompositeReader.java:60–84,97–162

**Commits** · `2066cf8ba`

- parallel.rs L345 (`crates/lucene-search/src/reader/parallel.rs#L345`) · M80081, M80082

<a id="opara-parallel_composite_cache"></a>
## Parallel composite cache

Delegate the composite reader helper only when a single composite allocation serves both roles. Otherwise return absence.

The synthetic leaves independently decide their own eligibility.

**Compared paths** · reader/parallel.rs:418–426,443–445 vs ParallelCompositeReader.java:85–94,164–167

**Commits** · `2066cf8ba`

- parallel.rs L418 (`crates/lucene-search/src/reader/parallel.rs#L418`) · M80083, M80087

<a id="opara-parallel_composite_counts"></a>
## Parallel composite counts

Each count folds the synthetic leaves by saturating addition. Leaf counts are stored values. Java stores its maximum and initializes a live count on demand.

No leaf bitmap iteration in this aggregation.

**Compared paths** · reader/parallel.rs:430–439 vs ParallelCompositeReader.java:69–73, BaseCompositeReader.java:81–112,142–168

**Commits** · `2066cf8ba`

- parallel.rs L430 (`crates/lucene-search/src/reader/parallel.rs#L430`) · M80084, M80085

<a id="opara-parallel_composite_views"></a>
## Parallel composite views

Return ordered children as borrowed references or cloned shared handles. The leaf-context path computes global bases and ordinals from a depth-first walk.

Fresh vectors scale with the number of synthetic leaves. No posting data is copied.

**Compared paths** · reader/parallel.rs:440–442,449–460 vs CompositeReader.java:93–101, CompositeReaderContext.java:95–121

**Commits** · `2066cf8ba`

- parallel.rs L440 (`crates/lucene-search/src/reader/parallel.rs#L440`) · M80086, M80088, M80089

<a id="opara-local_binary_open"></a>
## Local binary open

Validate offsets, byte counts and dense document count. Acquire local slices for payload and any sparse index, honoring a separate index file. Invalid spans yield a typed error.

Rust has explicit local backing for scoring. Java creates an input slice and may prefetch the first page.

**Compared paths** · reader/segment/fixed_binary.rs:23–55,70–79, lucene-store/directory.rs:298–321 vs Lucene90DocValuesProducer.java:1320–1346,1429–1445

**Commits** · `34ccc1c63`

- fixed_binary.rs L23 (`crates/lucene-search/src/reader/segment/fixed_binary.rs#L23`) · M80090, M80092, M80093

<a id="opara-local_binary_cursor"></a>
## Local binary cursor

Start with an empty current value and optional sparse cursor. Exact lookup clears the prior slice, checks document bounds, resolves a dense or sparse ordinal, then checks multiplication, addition and slice limits. Value access borrows the result.

Sparse backward probes reset the cursor. Forward-only use avoids restarts. A false exact result distinguishes a miss from a zero-width value.

**Compared paths** · reader/segment/fixed_binary.rs:58–67,94–128 vs Lucene90DocValuesProducer.java:1334–1346,1429–1445, IndexedDISI.java:485–494

**Commits** · `34ccc1c63`

- fixed_binary.rs L58 (`crates/lucene-search/src/reader/segment/fixed_binary.rs#L58`) · M80091, M80094, M80095

<a id="opara-local_binary_eligibility"></a>
## Local binary eligibility

Require a physical field input, binary metadata and a nonempty entry. Refuse masks, substring compression and unequal lengths before staging. Missing or virtual columns return absence.

Local access is a specialized Rust option. Standard accessors can support more field shapes.

**Compared paths** · reader/segment/fixed_binary.rs:131–161 vs Lucene90DocValuesProducer.java:1320–1339,1429–1440

**Commits** · `34ccc1c63`

- fixed_binary.rs L139 (`crates/lucene-search/src/reader/segment/fixed_binary.rs#L139`) · M80096

<a id="opara-local_binary_fixture"></a>
## Local binary fixture

The test writes and parses two dense binary values, then checks rejection of a short byte span, negative offset and different maximum count. It also checks that invalid documents clear a previously valid slice.

Test intent only. This fixture does not exercise a sparse index or remote staging.

**Compared paths** · reader/segment/fixed_binary.rs:171–198 vs Lucene90DocValuesProducer.java:1334–1346

**Commits** · `94233c545`, `34ccc1c63`

- fixed_binary.rs L171 (`crates/lucene-search/src/reader/segment/fixed_binary.rs#L171`) · M80097

<a id="opara-segment_sparse_rank"></a>
## Segment sparse rank

Trim the ascending ID list and validate strict order and upper bounds. Build one membership bit per segment ID and a cumulative rank per 64-bit word. Indexed reads use the list. Rank combines a word prefix with a masked population count.

Construction scans the list and segment words. Java uses compressed blocks and local ranks. Out-of-domain targets receive boundary ranks.

**Compared paths** · reader/segment.rs:64–99,125–144 vs IndexedDISI.java:459–539,559–568

**Commits** · `01ce80dd9`, `88d992b2c`, `be1ceba52`

- segment.rs L64 (`crates/lucene-search/src/reader/segment.rs#L64`) · M80098, M80099, M80102, M80103

<a id="opara-segment_sparse_size"></a>
## Segment sparse size

Estimate bytes before decoding from four bytes per ID plus twelve per word and a descriptor. After construction count vector capacities. Arithmetic saturates.

These are Rust cache accounting helpers. Java's traversal retains compressed input and its own block data.

**Compared paths** · reader/segment.rs:103–123 vs IndexedDISI.java:96–109,521–539

**Commits** · `dab4e065c`, `be1ceba52`

- segment.rs L103 (`crates/lucene-search/src/reader/segment.rs#L103`) · M80100, M80101

<a id="opara-segment_docset_decode"></a>
## Segment docset decode

Decode empty and dense sentinels directly. Otherwise validate the file span and bound sparse decoding by maxDoc before building membership and rank. Length reads the appropriate representation.

Sparse materialization cost includes the segment-wide membership structure. The codec handles on-disk block validation.

**Compared paths** · reader/segment.rs:150–186,225–231 vs Lucene90DocValuesProducer.java:875–881,1089–1098, IndexedDISI.java:495–539

**Commits** · `2066cf8ba`, `88d992b2c`, `be1ceba52`

- segment.rs L150 (`crates/lucene-search/src/reader/segment.rs#L150`) · M80104, M80105, M80108

<a id="opara-segment_docset_pool"></a>
## Segment docset pool

For sparse regions consult the core's pool by backing address and offset. On miss construct a decoded set and offer it to the cache. Numeric inputs select the entry's actual document index backing.

Cache retention is budgeted. This path constructs before offering for retention. Cursor admission is a separate path.

**Compared paths** · reader/segment.rs:194–223, sparse_docs_cache.rs:34–38,91–119 vs Lucene90DocValuesProducer.java:1089–1098

**Commits** · `01ce80dd9`, `dab4e065c`, `3dca853f7`

- segment.rs L194 (`crates/lucene-search/src/reader/segment.rs#L194`) · M80106, M80107

<a id="opara-segment_region_numeric"></a>
## Segment region numeric

Capture offset, length, jump count and dense rank power. Numeric and ordinal entries use the value count. A multi-valued entry substitutes its document count. The test constructor supplies the default rank power.

These descriptors do not read the underlying bytes. The explicit-offset constructor is test only.

**Compared paths** · reader/segment.rs:251–280 vs Lucene90DocValuesProducer.java:1090–1098,2008–2025,2296–2309

**Commits** · `be1ceba52`

- segment.rs L251 (`crates/lucene-search/src/reader/segment.rs#L251`) · M80109, M80110, M80111

<a id="opara-segment_region_other"></a>
## Segment region other

Copy document-index geometry and document count from binary or norm metadata, preserving the field-specific offset and length.

The backing input is supplied separately to the cursor.

**Compared paths** · reader/segment.rs:282–300 vs Lucene90DocValuesProducer.java:1429–1435, Lucene90NormsProducer.java:437–445

**Commits** · `be1ceba52`

- segment.rs L282 (`crates/lucene-search/src/reader/segment.rs#L282`) · M80112, M80113

<a id="opara-segment_cursor_select"></a>
## Segment cursor select

Initialize at document minus one. Handle sentinel and pool-hit cases directly. For new sparse sets compare estimated footprint to admission, either materialize for sharing or retain an indexed cursor over the checked region. Cost reads a stored count.

This selector is for the generic segment API. DirectColumn has a separate construction path.

**Compared paths** · reader/segment.rs:335–412 vs Lucene90DocValuesProducer.java:822–858,875–882,1090–1098

**Commits** · `2066cf8ba`, `be1ceba52`

- segment.rs L335 (`crates/lucene-search/src/reader/segment.rs#L335`) · M80114, M80115, M80116, M80117

<a id="opara-segment_cursor_iteration"></a>
## Segment cursor iteration

For sequential movement or advance, resolve a lazy set and recover the next index from the current rank. Dense movement uses document arithmetic, while a materialized sparse list uses its next position or the target rank bounded below by that position.

The first movement of a lazy cursor includes a full decode. Exact positioning can remain on compressed input.

**Compared paths** · reader/segment.rs:416–484 vs IndexedDISI.java:459–484,495–539,559–568

**Commits** · `2066cf8ba`, `01ce80dd9`, `be1ceba52`

- segment.rs L416 (`crates/lucene-search/src/reader/segment.rs#L416`) · M80118, M80119, M80120

<a id="opara-segment_cursor_exact"></a>
## Segment cursor exact

Exact lookup records the requested document. Lazy sparse access advances its index and can reset for a backwards probe. Materialized access sets the next list position from rank and membership. Sparse index exposes the hit ordinal to value readers.

The caller must consult the Boolean result before consuming a value. API use assumes valid forward document IDs.

**Compared paths** · reader/segment.rs:489–523 vs IndexedDISI.java:485–515,563–568

**Commits** · `01ce80dd9`, `be1ceba52`

- segment.rs L489 (`crates/lucene-search/src/reader/segment.rs#L489`) · M80121, M80122

<a id="opara-segment_numeric_get"></a>
## Segment numeric get

On a hit read by the cursor's sparse index if available, otherwise use the document ID. Cache the resulting long for retrieval and clear it to zero after a miss.

This is single-value access. Dense batch methods have a separate contract.

**Compared paths** · reader/segment.rs:578–595 vs Lucene90DocValuesProducer.java:875–901,1090–1149

**Commits** · `2066cf8ba`, `01ce80dd9`

- segment.rs L578 (`crates/lucene-search/src/reader/segment.rs#L578`) · M80123, M80124, M80125

<a id="opara-segment_norm_get"></a>
## Segment norm get

Read a norm through the codec by current document, store the long and expose it by value. A missed exact probe clears the value to zero.

Dense byte and sparse norm inputs use different codec paths. Sparse access maintains codec cursor state.

**Compared paths** · reader/segment.rs:605–619, codecs/norms.rs:361–383 vs Lucene90NormsProducer.java:194–206,437–492

**Commits** · `2066cf8ba`, `be1ceba52`

- segment.rs L605 (`crates/lucene-search/src/reader/segment.rs#L605`) · M80126, M80127, M80128

<a id="opara-segment_binary_get"></a>
## Segment binary get

Clear both visible and borrowed value state on miss. Plain fields borrow the decoded location. A masked field copies transformed bytes into reusable owned storage. The getter returns the selected slice.

Field masking is a Rust extension. Plain Java uses reusable BytesRef storage.

**Compared paths** · reader/segment.rs:632–658 vs Lucene90DocValuesProducer.java:1334–1346,1429–1470

**Commits** · `2066cf8ba`, `60169da32`

- segment.rs L632 (`crates/lucene-search/src/reader/segment.rs#L632`) · M80129, M80130, M80131

<a id="opara-segment_substring_get"></a>
## Segment substring get

Resolve the block from high document bits and read it into reusable storage. Same-block reads reuse the decoded block. Binary search selects the document's slot and a miss clears it.

Substring90 is a Rust format. Java ordinary binary values are a contract reference only.

**Compared paths** · reader/segment.rs:671–688, codecs/substring.rs:855–888 vs Lucene90DocValuesProducer.java:1320–1346

**Commits** · `cd0e5770f`, `25797e5a2`

- segment.rs L671 (`crates/lucene-search/src/reader/segment.rs#L671`) · M80132, M80133, M80134

<a id="opara-segment_sorted_ords"></a>
## Segment sorted ords

Use an existing sparse rank or dense doc to obtain a checked i32 ordinal. Clear it to minus one on miss. Return the dictionary size bounded to i32 and copy looked-up bytes for the caller.

Owned Rust lookup results can outlive cursor movement. Java exposes the current reference.

**Compared paths** · reader/segment.rs:699–724 vs Lucene90DocValuesProducer.java:1578,1683–1692

**Commits** · `2066cf8ba`, `01ce80dd9`, `60169da32`

- segment.rs L699 (`crates/lucene-search/src/reader/segment.rs#L699`) · M80135, M80136, M80137, M80138, M80139

<a id="opara-segment_sorted_seek"></a>
## Segment sorted seek

Seek the ceiling in the doc-values dictionary. A match yields its ordinal. A miss returns the negated insertion point minus one, using dictionary size after the last key.

The common helper uses saturating i64 arithmetic. The sorted facade narrows the result to i32.

**Compared paths** · reader/segment.rs:726–745 vs Lucene90DocValuesProducer.java:1694–1705

**Commits** · `01ce80dd9`

- segment.rs L726 (`crates/lucene-search/src/reader/segment.rs#L726`) · M80140, M80141

<a id="opara-segment_multinumeric_load"></a>
## Segment multinumeric load

Clear the row on a miss. Load the current row by sparse rank or by document and rewind the value cursor. Storage is a reusable vector of i64 values.

Work to populate the row depends on cardinality. Java exposes individual values through nextValue.

**Compared paths** · reader/segment.rs:755–775 vs Lucene90DocValuesProducer.java:2068–2085,2194–2207

**Commits** · `2066cf8ba`, `688e584ff`

- segment.rs L755 (`crates/lucene-search/src/reader/segment.rs#L755`) · M80142, M80143, M80144

<a id="opara-segment_multinumeric_access"></a>
## Segment multinumeric access

Return full row length, read a single element with explicit exhaustion failure, or consume the unread suffix as a borrowed slice.

The bulk hook assumes a previously loaded row. Reads do not mutate the underlying column.

**Compared paths** · reader/segment.rs:780–794 vs Lucene90DocValuesProducer.java:2077–2085

**Commits** · `2066cf8ba`, `0c4506da7`

- segment.rs L780 (`crates/lucene-search/src/reader/segment.rs#L780`) · M80145, M80146, M80147

<a id="opara-segment_set_load"></a>
## Segment set load

Clear the row on miss and use rank loading when sparse. Otherwise read a single ordinal or fill the row from a multi-valued numeric reader and rewind.

The stored set encoding selects the branch. Ordinal consumption belongs to adjacent methods.

**Compared paths** · reader/segment.rs:812–845 vs Lucene90DocValuesProducer.java:2296–2351,2475–2491

**Commits** · `2066cf8ba`, `688e584ff`

- segment.rs L812 (`crates/lucene-search/src/reader/segment.rs#L812`) · M80148, M80149

