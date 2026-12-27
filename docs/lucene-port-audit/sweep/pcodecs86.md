# UniformSplit readers and shared-term merging

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs86-pc86_statistics"></a>
## Pc86 statistics

Borrow the field dictionary directly and return the stored term count, total occurrences, summed document frequencies and distinct document count without enumerating postings.

The Java supplier exposes browsing internally. Reading these counts does not independently recompute them.

**Compared paths** · uniformsplit/reader.rs:323–345 ↔ UniformSplitTerms.java:41–69,100–117

**Commits** · `154b220e1`

- reader.rs L323 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L323`) · M57018, M57019, M57020, M57021, M57022

<a id="pcodecs86-pc86_bounds"></a>
## Pc86 bounds

Minimum starts a new terms iterator and takes its first key as an owned byte vector. Maximum borrows lastTerm from field metadata.

Only minimum requires a block read. Its work includes copying the first key.

**Compared paths** · uniformsplit/reader.rs:352–359 ↔ Terms.java:143–145, UniformSplitTerms.java:95–97

**Commits** · `154b220e1`

- reader.rs L352 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L352`) · M57023, M57024

<a id="pcodecs86-pc86_features"></a>
## Pc86 features

Frequency, offset and position support follow index options. Payload support reads the independent field flag. All four checks are constant time.

The field flag does not guarantee a payload on each occurrence.

**Compared paths** · uniformsplit/reader.rs:362–379 ↔ UniformSplitTerms.java:120–143

**Commits** · `154b220e1`

- reader.rs L362 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L362`) · M57025, M57026, M57027, M57028

<a id="pcodecs86-pc86_iterators"></a>
## Pc86 iterators

Construct an unpositioned block reader for ordinary iteration. Intersect requires a NORMAL compiled automaton and optionally starts after the supplied key.

Other compiled forms go through different dispatch. Rust reports Unsupported here.

**Compared paths** · uniformsplit/reader.rs:382–403 ↔ UniformSplitTerms.java:69–92

**Commits** · `154b220e1`

- reader.rs L382 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L382`) · M57029, M57030

<a id="pcodecs86-pc86_postings"></a>
## Pc86 postings

Forward the field metadata and term state. A single posting comes from the stored metadata and total frequency. Larger lists pass field options, payload support and flags to the document decoder.

The return is an owned postings list. This helper does not read positions.

**Compared paths** · uniformsplit/reader.rs:411–441 ↔ BlockReader.java:532–534, Lucene104PostingsReader.java:256–264

**Commits** · `154b220e1`, `bff714c77`

- reader.rs L411 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L411`) · M57031, M57032

<a id="pcodecs86-pc86_line_encoding"></a>
## Pc86 line encoding

One occurrence field uses a signed zigzag tag with its negated number including zero. Multiple fields use a positive count, ascending numbers, then delta states. The signed reader updates the caller cursor after reading the tag.

State widths depend on each field. The list order is supplied by the writer.

**Compared paths** · uniformsplit/sharedterms/block_line.rs:32–82 ↔ STBlockLine.java:76–107,130–137

**Commits** · `bff714c77`

- block_line.rs L32 (`crates/lucene-codecs/src/uniformsplit/sharedterms/block_line.rs#L32`) · M57033, M57034

<a id="pcodecs86-pc86_field_resolution"></a>
## Pc86 field resolution

Clone and sort the segment field records by number once for a group. Resolve each requested number by binary search and use its options and payload flag with the block base addresses to decode a state.

Lookup takes logarithmic comparisons and accommodates sparse field numbers. Java indexes by number.

**Compared paths** · uniformsplit/sharedterms/block_line.rs:86–119 ↔ STBlockLine.java:133–175, FieldInfos.java:341–345

**Commits** · `bff714c77`

- block_line.rs L86 (`crates/lucene-codecs/src/uniformsplit/sharedterms/block_line.rs#L86`) · M57035, M57036, M57037

<a id="pcodecs86-pc86_line_filter"></a>
## Pc86 line filter

Test the single tag directly. For a list, stop when a larger number disproves membership. For a hit finish the ID list, then reread its prefix in lockstep with states through the target.

Sequential work grows with both list width and target rank. Rust avoids an ID scratch array.

**Compared paths** · uniformsplit/sharedterms/block_line.rs:128–167 ↔ STBlockLine.java:121–183

**Commits** · `bff714c77`

- block_line.rs L128 (`crates/lucene-codecs/src/uniformsplit/sharedterms/block_line.rs#L128`) · M57038

<a id="pcodecs86-pc86_line_union"></a>
## Pc86 line union

Clear the caller list, decode one field directly or skip the ID run to locate the states, then reread each number and append its state in order.

Java fills a map by name. The number-based list preserves capacity between lines.

**Compared paths** · uniformsplit/sharedterms/block_line.rs:176–200 ↔ STBlockLine.java:191–232

**Commits** · `bff714c77`

- block_line.rs L176 (`crates/lucene-codecs/src/uniformsplit/sharedterms/block_line.rs#L176`) · M57039

<a id="pcodecs86-pc86_field_navigation"></a>
## Pc86 field navigation

Enable shared bounds, probe term-state membership and skip unrelated lines on next. Ceil advances a foreign candidate to the next field key or end. Exact requires a dictionary hit and membership. State-based exact installs the supplied state.

Cost depends on intervening lines of other fields. State restore assumes a compatible saved term.

**Compared paths** · uniformsplit/sharedterms/block_reader.rs:26–82 ↔ STBlockReader.java:41–119, BlockReader.java:317–347

**Commits** · `bff714c77`

- block_reader.rs L26 (`crates/lucene-codecs/src/uniformsplit/sharedterms/block_reader.rs#L26`) · M57040, M57041, M57042, M57043, M57044, M57045

<a id="pcodecs86-pc86_field_state"></a>
## Pc86 field state

Borrow current bytes and delegate frequency, total frequency, state and postings access to the underlying block reader. An existing decoded state supplies subsequent requests on that line.

Ordinary iteration verifies membership before returning a term. Statistics require a positioned cursor.

**Compared paths** · uniformsplit/sharedterms/block_reader.rs:85–120, uniformsplit/block_reader.rs:416–445 ↔ STBlockReader.java:133–145, BlockReader.java:532–534

**Commits** · `bff714c77`

- block_reader.rs L85 (`crates/lucene-codecs/src/uniformsplit/sharedterms/block_reader.rs#L85`) · M57046, M57047, M57048, M57049, M57050

<a id="pcodecs86-pc86_intersect"></a>
## Pc86 intersect

Wrap the automaton reader and advance until a matched line has a state for this field. Expose the current key, counts, copied state and postings by delegation. Forward arbitrary ceil seeks to the unsupported operation.

Filtering follows automaton acceptance. This is a forward enumeration.

**Compared paths** · uniformsplit/sharedterms/block_reader.rs:132–196 ↔ STIntersectBlockReader.java:43–119, STUniformSplitTerms.java:57–69

**Commits** · `bff714c77`

- block_reader.rs L132 (`crates/lucene-codecs/src/uniformsplit/sharedterms/block_reader.rs#L132`) · M57051, M57052, M57053, M57054, M57055, M57056, M57057, M57058

<a id="pcodecs86-pc86_merging_reader"></a>
## Pc86 merging reader

Use union metadata to advance line by line without a field test. Expose the line and its state list, then use a supplied field number and state to decode postings. Both exact and ceiling seeks are disabled.

The caller selects a matching field-state pair. Java supplies a field name.

**Compared paths** · uniformsplit/sharedterms/block_reader.rs:208–277 ↔ STMergingBlockReader.java:43–116

**Commits** · `bff714c77`

- block_reader.rs L208 (`crates/lucene-codecs/src/uniformsplit/sharedterms/block_reader.rs#L208`) · M57059, M57060, M57061, M57062, M57063, M57064, M57065

<a id="pcodecs86-pc86_merge_fixture"></a>
## Pc86 merge fixture

Build docs, frequency and payload plus offsets field variants without norms. Write two terms over three documents, reopen the resulting files with matching metadata and fail if an unexpected fallback is invoked.

These are local fixture helpers. Their round trip shares encoder and decoder code.

**Compared paths** · uniformsplit/sharedterms/merge/tests.rs:8–101 ↔ STUniformSplitPostingsFormat.java:89–104, STUniformSplitTermsWriter.java:137–177

**Commits** · `ac04e49f8`, `03b6c7c59`

- tests.rs L8 (`crates/lucene-codecs/src/uniformsplit/sharedterms/merge/tests.rs#L8`) · M57066, M57067, M57068, M57069, M57070

<a id="pcodecs86-pc86_merge_maps"></a>
## Pc86 merge maps

Compare six output files with a reference flush after complementary deletions and rebasing two sources. A second case renumbers the target, removes offsets and expects an empty payload for the source without payloads.

The local expected files use the Rust writer. The first case gives each surviving document identical positional content.

**Compared paths** · uniformsplit/sharedterms/merge/tests.rs:104–216 ↔ STMergingTermsEnum.java:164–230, STUniformSplitTermsWriter.java:377–418

**Commits** · `ac04e49f8`, `03b6c7c59`

- tests.rs L104 (`crates/lucene-codecs/src/uniformsplit/sharedterms/merge/tests.rs#L104`) · M57071, M57072

<a id="pcodecs86-pc86_merge_contracts"></a>
## Pc86 merge contracts

Exercise short, unordered, repeated and out-of-range maps, missing streams and negative target size. Check empty, filtered and deleted fields, downgrade to documents only and verify a single propagated fallback error before validation.

These tests specify local failure handling. The downgrade case checks aggregate counts. No tests were executed.

**Compared paths** · uniformsplit/sharedterms/merge/tests.rs:219–384 ↔ STUniformSplitTermsWriter.java:278–318,398–418, STMergingTermsEnum.java:194–219

**Commits** · `ac04e49f8`, `03b6c7c59`

- tests.rs L219 (`crates/lucene-codecs/src/uniformsplit/sharedterms/merge/tests.rs#L219`) · M57073, M57074, M57075

<a id="pcodecs86-pc86_merge_stream"></a>
## Pc86 merge stream

Copy each source key into the queue and refill its state list. Each accepted document opens position and optional offset vectors. Append occurrences and, when selected, payload lengths and bytes to the destination term.

Payload slices are borrowed from the decoder for each callback. The accumulated destination owns the bytes.

**Compared paths** · uniformsplit/sharedterms/merge.rs:56–112 ↔ STUniformSplitTermsWriter.java:339–347, STMergingTermsEnum.java:164–186

**Commits** · `ac04e49f8`

- merge.rs L56 (`crates/lucene-codecs/src/uniformsplit/sharedterms/merge.rs#L56`) · M57076, M57077, M57078

<a id="pcodecs86-pc86_merge_postings"></a>
## Pc86 merge postings

Read contributors in segment order, translate document IDs, skip deleted IDs, enforce increasing output and normalize docs-only frequency to one. For position targets collect wanted ordinals and walk selected occurrences.

Buffers the current term and target field. Source readers supply their own positions and payload streams.

**Compared paths** · uniformsplit/sharedterms/merge.rs:119–192 ↔ STMergingTermsEnum.java:130–230

**Commits** · `ac04e49f8`

- merge.rs L119 (`crates/lucene-codecs/src/uniformsplit/sharedterms/merge.rs#L119`) · M57079

<a id="pcodecs86-pc86_merge_driver"></a>
## Pc86 merge driver

Delegate sorted or unavailable shared sources once. Otherwise heap-merge one union reader per source, group equal keys, resolve retained target fields by name and sort active numbers. Write nonempty contributions and maintain per-field seen-document sets before advancing tied sources.

The specialized public API expects mapped norms and ordered maps. The generic dictionary adapter takes a separate path.

**Compared paths** · uniformsplit/sharedterms/merge.rs:208–369 ↔ STUniformSplitTermsWriter.java:278–418

**Commits** · `ac04e49f8`, `90780484f`

- merge.rs L208 (`crates/lucene-codecs/src/uniformsplit/sharedterms/merge.rs#L208`) · M57080

<a id="pcodecs86-pc86_configuration"></a>
## Pc86 configuration

Construct and borrow ordinary split settings, then open the shared reader with the decoder and supplied block and dictionary data.

Only the block data transfers ownership into open. The dictionary is read from the supplied slice.

**Compared paths** · uniformsplit/sharedterms/mod.rs:109–130,183–190 ↔ STUniformSplitPostingsFormat.java:56–104

**Commits** · `bff714c77`

- mod.rs L109 (`crates/lucene-codecs/src/uniformsplit/sharedterms/mod.rs#L109`) · M57081, M57082, M57084

<a id="pcodecs86-pc86_flush"></a>
## Pc86 flush

Check field number uniqueness and strict order in each nonempty input. Heap-merge by key then field number into a list of borrowed singleton slices. Supply them in that order to the postings writer and finish both dictionary files.

Heap width follows field count. The resulting list scales with the sum of the input term counts.

**Compared paths** · uniformsplit/sharedterms/mod.rs:142–176,200–253 ↔ STUniformSplitTermsWriter.java:137–252

**Commits** · `bff714c77`, `359f5273c`

- mod.rs L142 (`crates/lucene-codecs/src/uniformsplit/sharedterms/mod.rs#L142`) · M57083, M57085

<a id="pcodecs86-pc86_registry"></a>
## Pc86 registry

Expose the registered name and dictionary then block extensions. The writer returns files in that order. The adapter opens the group and enumerates each field into owned dictionary keys and metadata for block-tree conversion.

Distinct from retaining a direct shared reader. Postings remain in the original files.

**Compared paths** · uniformsplit/sharedterms/mod.rs:281–345, per_field_postings.rs:1221–1246 ↔ STUniformSplitPostingsFormat.java:46–53,89–104, STUniformSplitTermsReader.java:99–127

**Commits** · `359f5273c`

- mod.rs L281 (`crates/lucene-codecs/src/uniformsplit/sharedterms/mod.rs#L281`) · M57086, M57087, M57088, M57089

<a id="pcodecs86-pc86_union_metadata"></a>
## Pc86 union metadata

Initialize sentinel dictionary and block offsets. Require a common dictionary pointer, aggregate minimum first and maximum last block offsets and retain the greatest term. Build synthetic union metadata with a negative field number.

Requires at least one field. Rust checks the common pointer explicitly and owns the maximum bytes.

**Compared paths** · uniformsplit/sharedterms/reader.rs:34–87 ↔ UnionFieldMetadataBuilder.java:35–56

**Commits** · `bff714c77`

- reader.rs L34 (`crates/lucene-codecs/src/uniformsplit/sharedterms/reader.rs#L34`) · M57090, M57091, M57092

<a id="pcodecs86-pc86_reader"></a>
## Pc86 reader

Open the files, compute union bounds for a nonempty group, read one dictionary and share it, block bytes and field metadata lookup across term views. Store views in a name-keyed ordered map for retrieval, enumeration and length. Debug gathers the names for formatting.

An empty group skips dictionary creation. The ordered map uses native string ordering.

**Compared paths** · uniformsplit/sharedterms/reader.rs:98–174 ↔ STUniformSplitTermsReader.java:99–142, UniformSplitTermsReader.java:165–167,286

**Commits** · `bff714c77`

- reader.rs L98 (`crates/lucene-codecs/src/uniformsplit/sharedterms/reader.rs#L98`) · M57093, M57094, M57095, M57096, M57097

