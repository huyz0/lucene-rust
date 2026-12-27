# Payload ordering and streaming postings writers

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs63-pc63_tail_pointer"></a>
## Pc63 tail pointer

Walk the singleton dictionary leaf to its metadata, decode the last position block offset, seek to that offset and check the 44 remaining deltas through the exact footer boundary after a packed 256-position block.

No auxiliary streams and one term.

**Compared paths** · postings_writer/tests.rs:2666–2750 ↔ Lucene104PostingsWriter.java:584–596, Lucene104PostingsReader.java:542–547

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L2666 (`crates/lucene-codecs/src/postings_writer/tests.rs#L2666`) · M55178

<a id="pcodecs63-pc63_position_blocks"></a>
## Pc63 position blocks

Round-trip 257 irregular occurrences across seven documents and 256 in one document. Compare every recovered position per document on the packed plus tail and packed-only paths.

Local writer and reader.

**Compared paths** · postings_writer/tests.rs:2753–2829 ↔ Lucene104PostingsWriter.java:304–353,584–624

**Commits** · `150b33342`, `03b6c7c59`

- tests.rs L2753 (`crates/lucene-codecs/src/postings_writer/tests.rs#L2753`) · M55179, M55180

<a id="pcodecs63-pc63_offset_values"></a>
## Pc63 offset values

Derive offsets from positions with cyclic lengths, check three single-occurrence documents and two multi-occurrence documents with restart at zero, then compare 257 positions and both offsets across five documents through .pos and .pay.

Covers separate offsets with no payloads.

**Compared paths** · postings_writer/tests.rs:2839–3018 ↔ Lucene104PostingsWriter.java:332–357,624–640

**Commits** · `cfeb0aa99`, `03b6c7c59`

- tests.rs L2839 (`crates/lucene-codecs/src/postings_writer/tests.rs#L2839`) · M55181, M55182, M55183, M55184

<a id="pcodecs63-pc63_offset_errors"></a>
## Pc63 offset errors

Expect precise term, document and applicable occurrence indices on missing offsets, a shorter offset list than the frequency, and a decreasing second start offset.

The ordering case isolates decreasing starts.

**Compared paths** · postings_writer/tests.rs:3021–3099 ↔ Lucene104PostingsWriter.java:332–339, PushPostingsWriterBase.java:144–160

**Commits** · `cfeb0aa99`, `03b6c7c59`

- tests.rs L3021 (`crates/lucene-codecs/src/postings_writer/tests.rs#L3021`) · M55185, M55186, M55187

<a id="pcodecs63-pc63_payload_tails"></a>
## Pc63 payload tails

Check distinct payloads across three documents, identical then variable lengths over two documents, and a three-occurrence mixed payload and offset stream including an empty payload.

Assertions observe decoded data from a tail.

**Compared paths** · postings_writer/tests.rs:3108–3262 ↔ Lucene104PostingsWriter.java:601–640

**Commits** · `325822038`, `536939dfa`, `03b6c7c59`

- tests.rs L3108 (`crates/lucene-codecs/src/postings_writer/tests.rs#L3108`) · M55188, M55189, M55190

<a id="pcodecs63-pc63_packed_payload"></a>
## Pc63 packed payload

Build nested expected bytes with lengths cycling from each document start, flatten input and compare recovered positions and bytes across the 256-occurrence boundary.

Five documents and no offsets.

**Compared paths** · postings_writer/tests.rs:3277–3349 ↔ Lucene104PostingsWriter.java:316–352,584–624

**Commits** · `325822038`, `536939dfa`, `03b6c7c59`

- tests.rs L3277 (`crates/lucene-codecs/src/postings_writer/tests.rs#L3277`) · M55191

<a id="pcodecs63-pc63_payload_errors"></a>
## Pc63 payload errors

Check missing and insufficient payload length counts, a byte array shorter than its declared total and an individual unsigned length one past the signed maximum. Match typed errors and values.

These shape checks protect the Rust flat input representation.

**Compared paths** · postings_writer/tests.rs:3352–3377,3421–3506 ↔ Lucene104PostingsWriter.java:316–329, PushPostingsWriterBase.java:146–160

**Commits** · `536939dfa`, `03b6c7c59`

- tests.rs L3352 (`crates/lucene-codecs/src/postings_writer/tests.rs#L3352`) · M55192, M55195, M55196, M55197

<a id="pcodecs63-pc63_payload_permute_tests"></a>
## Pc63 payload permute tests

Check a three-cycle using counts one, two and one with distinct byte runs. Check that a short length list and absent permutation index drop inaccessible data and preserve the valid prefix.

Direct permutation helper. The downstream validation error is outside this fixture.

**Compared paths** · postings_writer/tests.rs:3386–3414 ↔ MappingMultiPostingsEnum.java:99–103,141–142

**Commits** · `536939dfa`, `03b6c7c59`

- tests.rs L3386 (`crates/lucene-codecs/src/postings_writer/tests.rs#L3386`) · M55193, M55194

<a id="pcodecs63-pc63_stream_comparison"></a>
## Pc63 stream comparison

Compare batched and whole outputs including a deleted field and mixed positional options, both in memory and with postings outputs sent to files. Require lifecycle errors for absent or nested fields and ordering errors across batches.

Shared encoders and caller-provided document counts.

**Compared paths** · postings_writer/tests.rs:3512–3680 ↔ Lucene103BlockTreeTermsWriter.java:367–394,1082–1111, Lucene104PostingsWriter.java:700–737

**Commits** · `9db34fc12`, `90780484f`, `03b6c7c59`

- tests.rs L3512 (`crates/lucene-codecs/src/postings_writer/tests.rs#L3512`) · M55198, M55199

<a id="pcodecs63-pc63_skip_counter"></a>
## Pc63 skip counter

Compare a rolling payload byte counter that resets every 256 occurrences with sampling at all 1001 boundaries, plus the empty payload case.

Per-occurrence arithmetic only.

**Compared paths** · postings_writer/tests.rs:3686–3703 ↔ Lucene104PostingsWriter.java:316–352,413–422

**Commits** · `83d4d9810`, `03b6c7c59`

- tests.rs L3686 (`crates/lucene-codecs/src/postings_writer/tests.rs#L3686`) · M55200

<a id="pcodecs63-pc63_window_release"></a>
## Pc63 window release

Sort 60,000 generated IDs, compare five outputs across four batch sizes and multiple field modes, and sample the maximum held term count after each batch for native streaming.

Excludes compressed buffering from the occupancy assertion and measures lengths after release.

**Compared paths** · postings_writer/tests.rs:3709–3782 ↔ Lucene103BlockTreeTermsWriter.java:685–693,998–1011

**Commits** · `930731c0f`

- tests.rs L3709 (`crates/lucene-codecs/src/postings_writer/tests.rs#L3709`) · M55201

<a id="pcodecs63-pc63_frontier_fold"></a>
## Pc63 frontier fold

Compare one 8192-document frontier against folding 32 block accumulators with and without supplied norms, including negative and wide values and 32 possible frequencies.

Compares two uses of the same implementation before serialization.

**Compared paths** · postings_writer/tests.rs:3788–3814 ↔ CompetitiveImpactAccumulator.java:64–86,102–122

**Commits** · `c3a675c0d`

- tests.rs L3788 (`crates/lucene-codecs/src/postings_writer/tests.rs#L3788`) · M55202

<a id="pcodecs63-pc63_term_contract"></a>
## Pc63 term contract

Specify borrowed term and ordered posting slices, per-document position and offset list counts and lookups, and flat payload bytes and lengths. Java consumes corresponding data through iterators.

Trait declarations impose a shape and contain no bodies.

**Compared paths** · postings_writer.rs:275–294 ↔ PushPostingsWriterBase.java:115–161, PostingsEnum.java:75–97

**Commits** · `17a19db63`

- postings_writer.rs L277 (`crates/lucene-codecs/src/postings_writer.rs#L277`) · M55203, M55204, M55205, M55206, M55207, M55208, M55209, M55210

<a id="pcodecs63-pc63_borrowed_term"></a>
## Pc63 borrowed term

Forward all eight term operations through a borrowed implementation, retaining the underlying source data.

Dispatch cost depends on the source type.

**Compared paths** · postings_writer.rs:296–321 ↔ PushPostingsWriterBase.java:115–161

**Commits** · `f87be8332`

- postings_writer.rs L297 (`crates/lucene-codecs/src/postings_writer.rs#L297`) · M55211, M55212, M55213, M55214, M55215, M55216, M55217, M55218

<a id="pcodecs63-pc63_owned_term"></a>
## Pc63 owned term

Expose stored vectors as slices, count nested lists and return empty slices for absent document positions or offsets. Payload bytes and lengths remain flat.

Constant-time views. Shape validation belongs to the writer.

**Compared paths** · postings_writer.rs:323–348 ↔ PushPostingsWriterBase.java:115–161

**Commits** · `17a19db63`

- postings_writer.rs L324 (`crates/lucene-codecs/src/postings_writer.rs#L324`) · M55219, M55220, M55221, M55222, M55223, M55224, M55225, M55226

<a id="pcodecs63-pc63_reorder"></a>
## Pc63 reorder

Prefix-sum old document occurrence counts into byte and length starts. Follow the new-to-old order and append lengths and matching bytes, skipping unavailable slices. Linear in documents, occurrences and payload volume for a permutation.

Caller supplies the original counts and order. A debug assertion checks matching array lengths.

**Compared paths** · postings_writer.rs:367–404, index/merge.rs:3395–3461 ↔ MappingMultiPostingsEnum.java:62,99–103,141–142

**Commits** · `536939dfa`, `4e5d6dbe3`

- postings_writer.rs L367 (`crates/lucene-codecs/src/postings_writer.rs#L367`) · M55227

<a id="pcodecs63-pc63_impact_wire"></a>
## Pc63 impact wire

Starting at zero encode the frequency increment minus one with a low flag bit and emit a zigzag norm adjustment only when the unsigned norm increment differs from one. Assert strictly increasing pairs in debug builds.

Variable byte count per pair. The enclosing record supplies the length.

**Compared paths** · postings_writer.rs:416–446 ↔ Lucene104PostingsWriter.java:543–560

**Commits** · `a09566a8c`

- postings_writer.rs L416 (`crates/lucene-codecs/src/postings_writer.rs#L416`) · M55228

<a id="pcodecs63-pc63_impact_frontier"></a>
## Pc63 impact frontier

Look up the norm by document identifier, use one for absent values, assert a nonzero norm and add to the accumulator. The test helper extracts pairs. The writer can fold accumulators for a span.

The norm fallback also covers out-of-range document identifiers.

**Compared paths** · postings_writer.rs:460–491 ↔ Lucene104PostingsWriter.java:279–301,485, CompetitiveImpactAccumulator.java:64–86

**Commits** · `a09566a8c`, `c3a675c0d`

- postings_writer.rs L460 (`crates/lucene-codecs/src/postings_writer.rs#L460`) · M55229, M55230, M55231

<a id="pcodecs63-pc63_field_inputs"></a>
## Pc63 field inputs

Copy the borrowed field descriptor, wrap a single field as a one-element slice, and dispatch with either supplied norm columns or an empty list and default dictionary options.

The caller supplies the distinct document count.

**Compared paths** · postings_writer.rs:536–542,571–642 ↔ Lucene103BlockTreeTermsWriter.java:367–394, Lucene104PostingsWriter.java:279–301

**Commits** · `17a19db63`, `3cbe44aed`, `a09566a8c`

- postings_writer.rs L537 (`crates/lucene-codecs/src/postings_writer.rs#L537`) · M55232, M55233, M55234, M55235, M55236

<a id="pcodecs63-pc63_settings"></a>
## Pc63 settings

Default to block sizes 25 and 48 and no compression override. Check minimum, order, split feasibility and an optional Zstandard level.

Native integer widths differ and Zstandard is opt-in.

**Compared paths** · postings_writer.rs:672–709 ↔ Lucene103BlockTreeTermsWriter.java:217–227,346–364

**Commits** · `4ba88df68`, `0423a08bf`

- postings_writer.rs L672 (`crates/lucene-codecs/src/postings_writer.rs#L672`) · M55237, M55238

<a id="pcodecs63-pc63_group_entry"></a>
## Pc63 group entry

The standard route requires inputs, while a no-field route accepts an empty group after deletions. Validate options and pass encoded state from each field to the dictionary callback before collecting files.

The no-field route still creates a file group.

**Compared paths** · postings_writer.rs:716–745,1171–1202 ↔ Lucene103BlockTreeTermsWriter.java:367–394,1106–1111,1136–1147

**Commits** · `4ba88df68`, `f15b8987f`, `47281911b`

- postings_writer.rs L716 (`crates/lucene-codecs/src/postings_writer.rs#L716`) · M55239, M55240, M55256

<a id="pcodecs63-pc63_window_storage"></a>
## Pc63 window storage

Initialize empty retained columns, then drain the released prefix across term bytes, ends, frequencies, singletons and optional pointer arrays after at least 4096 terms and the half-window threshold. Advance absolute bases together.

Draining moves retained data and preserves allocated capacity.

**Compared paths** · postings_writer.rs:787–830,897–902 ↔ Lucene103BlockTreeTermsWriter.java:685–693,998–1011

**Commits** · `930731c0f`

- postings_writer.rs L787 (`crates/lucene-codecs/src/postings_writer.rs#L787`) · M55241, M55242, M55249

<a id="pcodecs63-pc63_window_access"></a>
## Pc63 window access

Map absolute term and byte indices to the remaining columns, deriving the first retained start from the byte base. Return borrowed bytes and statistics or a block-term descriptor. Length includes the released prefix.

Requires an index in the retained range.

**Compared paths** · postings_writer.rs:835–873 ↔ Lucene103BlockTreeTermsWriter.java:991–1011

**Commits** · `930731c0f`

- postings_writer.rs L835 (`crates/lucene-codecs/src/postings_writer.rs#L835`) · M55243, M55244, M55245, M55246, M55247

<a id="pcodecs63-pc63_window_meta"></a>
## Pc63 window meta

Convert block indices to a temporary vector relative to the current base and write metadata using the retained pointer columns and occurrence feature flags.

Temporary storage scales with the block's term count.

**Compared paths** · postings_writer.rs:877–893 ↔ Lucene103BlockTreeTermsWriter.java:799–817, Lucene104PostingsWriter.java:658–698

**Commits** · `930731c0f`

- postings_writer.rs L877 (`crates/lucene-codecs/src/postings_writer.rs#L877`) · M55248

<a id="pcodecs63-pc63_stream_init"></a>
## Pc63 stream init

Validate settings and create headers from segment options, optionally forwarding postings to files. Starting a field checks supported index options and exclusive ownership, then selects buffered or incremental term blocks.

A streaming caller must supply segment-level file presence before adding fields.

**Compared paths** · postings_writer.rs:932–1012 ↔ Lucene104PostingsWriter.java:160–207, Lucene103BlockTreeTermsWriter.java:270,367–394

**Commits** · `9db34fc12`, `90780484f`, `930731c0f`

- postings_writer.rs L932 (`crates/lucene-codecs/src/postings_writer.rs#L932`) · M55250, M55251, M55252

<a id="pcodecs63-pc63_stream_batch"></a>
## Pc63 stream batch

Require an open field, accept empty batches and check the previous final key before validating a batch. Encode, optionally spill, append bytes and statistics, retain extrema and push available blocks before release.

Input, validation arrays and current window coexist during insertion.

**Compared paths** · postings_writer.rs:1022–1082 ↔ Lucene103BlockTreeTermsWriter.java:985–1011, PushPostingsWriterBase.java:115–161

**Commits** · `9db34fc12`, `90780484f`, `930731c0f`

- postings_writer.rs L1022 (`crates/lucene-codecs/src/postings_writer.rs#L1022`) · M55253

<a id="pcodecs63-pc63_stream_close"></a>
## Pc63 stream close

Restore the terms file without a record for an empty field. Complete a streaming field with its trie and record or convert buffered columns to descriptors for dictionary writing. Reject group closure while a field remains active and finalize all files otherwise.

Distinct document count comes from the caller.

**Compared paths** · postings_writer.rs:1089–1167 ↔ Lucene103BlockTreeTermsWriter.java:1080–1111,1136–1147, Lucene104PostingsWriter.java:700–737

**Commits** · `9db34fc12`, `90780484f`, `930731c0f`

- postings_writer.rs L1089 (`crates/lucene-codecs/src/postings_writer.rs#L1089`) · M55254, M55255

<a id="pcodecs63-pc63_train"></a>
## Pc63 train

Estimate term bytes including four extra bytes per term. At one MiB or above use a dry dictionary pass with strided sampling based on a two MiB target and ask for a 16 KiB dictionary. On failure use no dictionary.

Opt-in Rust format. The stride controls sampling and does not bound the full dry run.

**Compared paths** · postings_writer.rs:1249–1275 ↔ Lucene103BlockTreeTermsWriter.java:893–928

**Commits** · `0423a08bf`

- postings_writer.rs L1249 (`crates/lucene-codecs/src/postings_writer.rs#L1249`) · M55257

