# Doc values encoding and update fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs28-dv_write_dispatch"></a>
## Dv write dispatch

Checks field number reuse, dense lengths and multivalue emptiness. Routes by type and input representation, stages skip metadata between the type byte and field body and emits field data.

Optional substring encoding and eager column inputs are Rust-specific. Flat columns rely on caller-maintained internal counts.

**Compared paths** · doc_values.rs:4168–4215,4275–4473 vs Lucene90DocValuesConsumer.java:181–196,631–690,693–759,916–955,976–1038

**Commits** · `1ec193fdd`, `18cc9f6ab`, `0345d0e15`, `cd0e5770f`, `b10138e4a`

- doc_values.rs L4168 (`crates/lucene-codecs/src/doc_values.rs#L4168`) · M52415, M52420

<a id="pcodecs28-dv_write_completion"></a>
## Dv write completion

Finish requires a written field. The three-file form refuses to discard a separate presence file. Close appends a metadata terminator and individual file footers and transfers buffer ownership.

Explicit no-field close uses a separate helper. Java closes directory outputs.

**Compared paths** · doc_values.rs:4221–4252 vs Lucene90DocValuesConsumer.java:139–164

**Commits** · `18cc9f6ab`, `3dca853f7`

- doc_values.rs L4221 (`crates/lucene-codecs/src/doc_values.rs#L4221`) · M52416, M52417, M52418

<a id="pcodecs28-dv_write_envelopes"></a>
## Dv write envelopes

Creates versioned metadata, data and skip-index headers from the segment ID and suffix. The legacy triple emits a terminated metadata stream, data footer and empty checksummed skip file.

Rust version selection controls the separate DVP file.

**Compared paths** · doc_values.rs:4255–4269,5469–5515 vs Lucene90DocValuesConsumer.java:84–164

**Commits** · `02bb924da`, `3dca853f7`

- doc_values.rs L4255 (`crates/lucene-codecs/src/doc_values.rs#L4255`) · M52419, M52454, M52455, M52456, M52457, M52458

<a id="pcodecs28-dv_write_accumulators"></a>
## Dv write accumulators

Tracks doc bounds and count separately from value extrema. At interval size a matching singleton can extend a contiguous constant run. Merging child accumulators combines bounds and counts in order.

Assumes ordered input and nonempty merge slices.

**Compared paths** · doc_values.rs:4488–4531 vs Lucene90DocValuesConsumer.java:240–293

**Commits** · `0345d0e15`

- doc_values.rs L4488 (`crates/lucene-codecs/src/doc_values.rs#L4488`) · M52421, M52422, M52423, M52424, M52425

<a id="pcodecs28-dv_write_skip_summary"></a>
## Dv write skip summary

Consumes flat values by row count, tracks extrema, doc count, maximum ID and row cardinality. Flushes bounded chunks of completed accumulators before accounting for a partial final interval.

Rust receives a materialized skip stream. Java advances the supplied iterator.

**Compared paths** · doc_values.rs:4540–4602 vs Lucene90DocValuesConsumer.java:295–351

**Commits** · `0345d0e15`, `074d3d261`

- doc_values.rs L4540 (`crates/lucene-codecs/src/doc_values.rs#L4540`) · M52426

<a id="pcodecs28-dv_write_skip_levels"></a>
## Dv write skip levels

Builds coarser summaries for complete groups. Alignment and remaining interval count select the level count, followed by descending level records. Work scales with total interval nodes.

Rust copies the base accumulator slice into its levels vector.

**Compared paths** · doc_values.rs:4608–4649 vs Lucene90DocValuesConsumer.java:353–400

**Commits** · `0345d0e15`

- doc_values.rs L4608 (`crates/lucene-codecs/src/doc_values.rs#L4608`) · M52427, M52428

<a id="pcodecs28-dv_write_sparse_order"></a>
## Dv write sparse order

Pair inputs are cloned, sorted by doc ID and checked for duplicates and invalid IDs. Prebuilt columns instead receive a linear strict-order and bounds check. Java consumes ordered iterators.

Nested vectors also copy payloads. Checks concern doc IDs.

**Compared paths** · doc_values.rs:4655–4669,4974–4984 vs Lucene90DocValuesConsumer.java:170–178,417–444,641–649

**Commits** · `eb76a889c`, `b10138e4a`

- doc_values.rs L4655 (`crates/lucene-codecs/src/doc_values.rs#L4655`) · M52429, M52440

<a id="pcodecs28-dv_write_presence"></a>
## Dv write presence

General presence encoding chooses empty, dense or IndexedDISI and records offsets, lengths, jump count and rank power. Numeric helpers prepend their selected shape before encoding values.

Specialized helpers depend on caller shape selection. DISI storage location follows format version.

**Compared paths** · doc_values.rs:4686–4707,5275–5283,5317–5349 vs Lucene90DocValuesConsumer.java:170–178,466–479,652–665

**Commits** · `02bb924da`, `536939dfa`, `eb76a889c`, `3dca853f7`

- doc_values.rs L4686 (`crates/lucene-codecs/src/doc_values.rs#L4686`) · M52430, M52446, M52447, M52448

<a id="pcodecs28-dv_write_addresses"></a>
## Dv write addresses

Forms exclusive prefix sums from zero and appends packed monotonic addresses with metadata, offset, shift and byte length. Binary lengths and multivalue counts use the same trailer.

Rust builds a full prefix vector. Java supplies cumulative addresses incrementally.

**Compared paths** · doc_values.rs:4713–4738 vs Lucene90DocValuesConsumer.java:670–689,937–956

**Commits** · `eb76a889c`

- doc_values.rs L4713 (`crates/lucene-codecs/src/doc_values.rs#L4713`) · M52431, M52432

<a id="pcodecs28-dv_write_numeric_shapes"></a>
## Dv write numeric shapes

Distinguishes dense singleton arrays from sparse or multi-valued columns before passing ordinal and statistics flags to the adaptive selector. Dense legacy writes use a dedicated header path.

Statistics require a one-to-one ordinal to document mapping.

**Compared paths** · doc_values.rs:4743–4791 vs Lucene90DocValuesConsumer.java:402–416,466–481,527–541

**Commits** · `bb390cf45`, `574e4b6c7`

- doc_values.rs L4743 (`crates/lucene-codecs/src/doc_values.rs#L4743`) · M52433, M52434, M52435

<a id="pcodecs28-dv_write_adaptive_choice"></a>
## Dv write adaptive choice

Writes a Lucene90 candidate first. Compares adaptive blocks and monotonic addresses against the byte budget, optionally adding zone statistics. Selected blocks replace the first body by truncation and append.

No stock Java adaptive encoding. Ordinal slack is permitted only alongside statistics.

**Compared paths** · doc_values.rs:4802–4870 vs Lucene90DocValuesConsumer.java:481–541, adaptive_values.rs:250–338

**Commits** · `bb390cf45`, `b82fd22ef`, `574e4b6c7`

- doc_values.rs L4802 (`crates/lucene-codecs/src/doc_values.rs#L4802`) · M52436

<a id="pcodecs28-dv_write_binary"></a>
## Dv write binary

Concatenates values or copies flat column bytes, records presence, count and length extrema and appends monotonic end offsets only when lengths differ.

Flat path relies on matching byte lengths and doc counts.

**Compared paths** · doc_values.rs:4877–4950,5099–5144 vs Lucene90DocValuesConsumer.java:631–690

**Commits** · `1ec193fdd`, `eb76a889c`, `b10138e4a`

- doc_values.rs L4877 (`crates/lucene-codecs/src/doc_values.rs#L4877`) · M52437, M52438, M52443

<a id="pcodecs28-dv_write_sorted_numeric"></a>
## Dv write sorted numeric

Flattens nested numeric rows in supplied order and writes the numeric body plus document count. Addresses are present if total value count differs from document count.

Input is expected in ascending order within each row. The upstream writer sorts ordinary inputs.

**Compared paths** · doc_values.rs:4953–4969,5157–5189 vs Lucene90DocValuesConsumer.java:916–957, SortedNumericDocValuesWriter.java:104–118

**Commits** · `eb76a889c`, `bb390cf45`

- doc_values.rs L4953 (`crates/lucene-codecs/src/doc_values.rs#L4953`) · M52439, M52444

<a id="pcodecs28-dv_write_sorted_set_ordinals"></a>
## Dv write sorted set ordinals

Uses a provided dictionary and flat ordinal array. All-singleton columns select the sorted representation. Other columns include counts and cumulative addresses before the dictionary.

Caller supplies ordered unique ordinals and consistent count arrays.

**Compared paths** · doc_values.rs:4994–5029 vs Lucene90DocValuesConsumer.java:923–956,959–1038

**Commits** · `b10138e4a`, `574e4b6c7`

- doc_values.rs L4994 (`crates/lucene-codecs/src/doc_values.rs#L4994`) · M52441

<a id="pcodecs28-dv_write_sparse_set_terms"></a>
## Dv write sparse set terms

Constructs and deduplicates a sorted dictionary, resolves each value by binary search, sorts and deduplicates each row of ordinals and flattens. Chooses singleton or multi encoding after deduplication.

Sparse nested bytes only. Prebuilt ordinals use a separate path.

**Compared paths** · doc_values.rs:5041–5087 vs SortedSetDocValuesWriter.java:161–205,226–239, Lucene90DocValuesConsumer.java:959–1038

**Commits** · `eb76a889c`, `7fa19391b`

- doc_values.rs L5041 (`crates/lucene-codecs/src/doc_values.rs#L5041`) · M52442

<a id="pcodecs28-dv_write_dense_set_terms"></a>
## Dv write dense set terms

Builds a dictionary from borrowed values, reuses a scratch ordinal list for per-doc sorting and deduplication, and collects flat ordinals and end offsets. Emits addresses only for genuine multi rows.

Applies to nested dense byte inputs. Java receives buffered ordinals.

**Compared paths** · doc_values.rs:5202–5256 vs SortedSetDocValuesWriter.java:161–205,226–239, Lucene90DocValuesConsumer.java:959–1038

**Commits** · `17a19db63`, `61ac41945`

- doc_values.rs L5202 (`crates/lucene-codecs/src/doc_values.rs#L5202`) · M52445

<a id="pcodecs28-dv_write_gcd"></a>
## Dv write gcd

Computes the Euclidean gcd of unsigned magnitudes for differences relative to the first value. Extreme values force gcd one and once one is reached later values need no gcd work.

Rust performs a separate pass. Java accumulates during the statistics scan.

**Compared paths** · doc_values.rs:5361–5398 vs Lucene90DocValuesConsumer.java:405–430

**Commits** · `1a76005b5`, `eb76a889c`

- doc_values.rs L5361 (`crates/lucene-codecs/src/doc_values.rs#L5361`) · M52449, M52450

<a id="pcodecs28-dv_write_varying_blocks"></a>
## Dv write varying blocks

Estimates rounded-width space from extrema. Emits 16384-value blocks with a zero-width constant shortcut or packed scaled deltas plus padding, then absolute block starts and a terminal pointer.

Rust builds temporary arrays per varying block. Java reuses an input block and resettable output.

**Compared paths** · doc_values.rs:5411–5467 vs Lucene90DocValuesConsumer.java:226–237,567–628

**Commits** · `0626c17f3`

- doc_values.rs L5411 (`crates/lucene-codecs/src/doc_values.rs#L5411`) · M52451, M52452, M52453

<a id="pcodecs28-dv_write_numeric_single"></a>
## Dv write numeric single

Dense single-field writing delegates to the shared writer. The sparse helper orders pairs, validates IDs, separates documents and values, and chooses empty or sparse representation before closing the files.

Standalone signatures omit skip indexes and separate DVP.

**Compared paths** · doc_values.rs:5548–5561,5585–5623 vs Lucene90DocValuesConsumer.java:181–196,466–479

**Commits** · `02bb924da`, `b7f7e5fdc`, `eb76a889c`

- doc_values.rs L5548 (`crates/lucene-codecs/src/doc_values.rs#L5548`) · M52459, M52460

<a id="pcodecs28-dv_write_bytes_single"></a>
## Dv write bytes single

Binary and sorted entry points wrap dense rows or sparse doc pairs in their field variant and delegate with original bounds, segment ID and suffix.

The type-specific body selects representation.

**Compared paths** · doc_values.rs:5643–5656,5685–5698,5828–5841,5908–5921 vs Lucene90DocValuesConsumer.java:631–696,752–759

**Commits** · `02bb924da`, `00033ab9c`, `4f078d7a4`, `b4de74e2c`

- doc_values.rs L5643 (`crates/lucene-codecs/src/doc_values.rs#L5643`) · M52461, M52462, M52466, M52469

<a id="pcodecs28-dv_write_numeric_rows_single"></a>
## Dv write numeric rows single

Dense sorted numeric infers maxDoc from row count. Sparse sorted numeric passes explicit maxDoc and document pairs through the shared writer.

Single-field helpers without skip output selection.

**Compared paths** · doc_values.rs:5723–5736,5781–5794 vs Lucene90DocValuesConsumer.java:916–957

**Commits** · `02bb924da`, `530457c6b`

- doc_values.rs L5723 (`crates/lucene-codecs/src/doc_values.rs#L5723`) · M52463, M52464

<a id="pcodecs28-dv_write_set_single"></a>
## Dv write set single

Dense and sparse nested byte lists delegate with field ID and document bounds to sorted-set body selection.

Singleton detection follows per-doc deduplication.

**Compared paths** · doc_values.rs:5962–5975,6018–6031 vs Lucene90DocValuesConsumer.java:959–1038

**Commits** · `61ac41945`, `7fa19391b`

- doc_values.rs L5962 (`crates/lucene-codecs/src/doc_values.rs#L5962`) · M52470, M52471

<a id="pcodecs28-dv_write_dictionary_order"></a>
## Dv write dictionary order

Interns borrowed keys into insertion IDs, sorts only distinct keys and maps IDs back to lexicographic ordinals. Common prefix length counts equal bytes up to the first mismatch.

The hash table and ordinal arrays scale with distinct keys and total values respectively.

**Compared paths** · doc_values.rs:5801–5803,5851–5881 vs SortedSetDocValuesWriter.java:195–214,226–239, Lucene90DocValuesConsumer.java:788–809

**Commits** · `4f078d7a4`, `17a19db63`

- doc_values.rs L5801 (`crates/lucene-codecs/src/doc_values.rs#L5801`) · M52465, M52467, M52468

<a id="pcodecs28-dv_window_prefix_bits"></a>
## Dv window prefix bits

Fills complete words with ones and ORs a low-bit tail for a populated dense prefix. The caller clears the destination beforehand.

Marks available values in a Rust decode window. Java sets the corresponding dense bit range.

**Compared paths** · doc_values.rs:6034–6044,1960–1991 vs Lucene90DocValuesProducer.java:2146–2154

**Commits** · `6ef8ef556`

- doc_values.rs L6034 (`crates/lucene-codecs/src/doc_values.rs#L6034`) · M52472

<a id="pcodecs28-dv_updates_tests_roundtrip"></a>
## Dv updates tests roundtrip

Checks unsorted standalone updates, duplicate doc last-write behavior and empty input by writing and reading back a map.

Rust standalone overlay serialization only.

**Compared paths** · doc_values_updates/tests.rs:8–35 vs DocValuesFieldUpdates.java:446–465

**Commits** · `141c4e073`, `03b6c7c59`

- tests.rs L8 (`crates/lucene-codecs/src/doc_values_updates/tests.rs#L8`) · M52473, M52474, M52475

<a id="pcodecs28-dv_updates_tests_invalid"></a>
## Dv updates tests invalid

Checks a wrong segment ID, a shortened footer and a checksummed hand-built record with descending IDs 5 and 3. The last asserts the specific ordering error.

The standalone Rust file has no wire equivalent in Java.

**Compared paths** · doc_values_updates/tests.rs:38–76 vs Lucene90DocValuesProducer.java:101–153, DocValuesFieldUpdates.java:446–465

**Commits** · `141c4e073`, `03b6c7c59`

- tests.rs L38 (`crates/lucene-codecs/src/doc_values_updates/tests.rs#L38`) · M52476, M52477, M52478

<a id="pcodecs28-dv_updates_tests_base"></a>
## Dv updates tests base

Constructs a four-document dense numeric base via the writer and parse path. Verifies update precedence, fallback for untouched docs and an empty overlay for all docs.

Assertions concern values, with no explicit checks of selected compression.

**Compared paths** · doc_values_updates/tests.rs:80–144 vs ReadersAndUpdates.java:735–763, Lucene90DocValuesConsumer.java:417–431,489–525

**Commits** · `141c4e073`, `03b6c7c59`, `1a76005b5`

- tests.rs L80 (`crates/lucene-codecs/src/doc_values_updates/tests.rs#L80`) · M52479, M52480, M52481, M52482

<a id="pcodecs28-dv_updates_tests_chain"></a>
## Dv updates tests chain

Checks newest-generation resolution per doc for overlapping and disjoint maps, fallback across untouched and empty chains and two independently serialized generations chained after readback.

Rust passes oldest first. Java opens newest first, with the base last.

**Compared paths** · doc_values_updates/tests.rs:149–249 vs DocValuesFieldUpdates.java:158–213, SegmentDocValuesProducer.java:122–140

**Commits** · `0277f4435`, `03b6c7c59`

- tests.rs L149 (`crates/lucene-codecs/src/doc_values_updates/tests.rs#L149`) · M52483, M52484, M52485, M52486, M52487, M52488

<a id="pcodecs28-dv_updates_tests_reset"></a>
## Dv updates tests reset

Tests explicit reset as distinct from an absent update, overriding a base value, both orders of reset and set, and retention of an older reset for an untouched doc.

Java removals use a rewrite. These Rust fixtures exercise standalone map semantics.

**Compared paths** · doc_values_updates/tests.rs:254–318 vs DocValuesFieldUpdates.java:362–379, ReadersAndUpdates.java:376–392,735–763

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L254 (`crates/lucene-codecs/src/doc_values_updates/tests.rs#L254`) · M52489, M52490, M52491, M52492

<a id="pcodecs28-dv_updates_tests_legacy"></a>
## Dv updates tests legacy

Hand-builds the original numeric file with two assignments lacking presence bytes and expects both values present. The binary helper wraps copied bytes as an explicit assignment.

Rust standalone overlay versions only.

**Compared paths** · doc_values_updates/tests.rs:323–342 vs DocValuesFieldUpdates.java:362–379,446–465

**Commits** · `141c4e073`, `eb76a889c`, `03b6c7c59`

- tests.rs L323 (`crates/lucene-codecs/src/doc_values_updates/tests.rs#L323`) · M52493, M52494

