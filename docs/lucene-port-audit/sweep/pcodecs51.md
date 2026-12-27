# Norms reading and writing, offline sorting and packed streams

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs51-pc51_54261"></a>
## Pc51 54261

Check unsorted sparse values, absent ends, dense and empty markers, duplicate and invalid IDs.

Rust accepts unordered slices.

**Compared paths** · norms/tests.rs:587–655 vs Lucene90NormsConsumer.java:91–137

**Commits** · `03b6c7c59`, `eb76a889c`

- tests.rs L587 (`crates/lucene-codecs/src/norms/tests.rs#L587`) · M54261, M54262, M54263

<a id="pcodecs51-pc51_54264"></a>
## Pc51 54264

Mix dense, sparse and constant fields then reject empty and duplicate lists.

Small positive field numbers only.

**Compared paths** · norms/tests.rs:661–717 vs Lucene90NormsConsumer.java:91–137

**Commits** · `03b6c7c59`, `eb76a889c`

- tests.rs L661 (`crates/lucene-codecs/src/norms/tests.rs#L661`) · M54264, M54265

<a id="pcodecs51-pc51_54266"></a>
## Pc51 54266

Recognize empty and dense sentinels and construct zero-width constants.

Constant occupies the offset slot.

**Compared paths** · norms.rs:96–119 vs Lucene90NormsProducer.java:379–395

**Commits** · `a25be12e8`, `eb76a889c`, `7156d8a8f`, `f4c19e6b4`, `d31370608`

- norms.rs L96 (`crates/lucene-codecs/src/norms.rs#L96`) · M54266, M54267, M54268

<a id="pcodecs51-pc51_54269"></a>
## Pc51 54269

Parse fixed records with width checks, retain order and resolve the first matching number.

Java indexes entries by number.

**Compared paths** · norms.rs:128–185 vs Lucene90NormsProducer.java:215–243

**Commits** · `a25be12e8`, `eb76a889c`, `7156d8a8f`, `f4c19e6b4`, `d31370608`

- norms.rs L128 (`crates/lucene-codecs/src/norms.rs#L128`) · M54269, M54270, M54271

<a id="pcodecs51-pc51_54272"></a>
## Pc51 54272

Check definitions separately and inspect data header and checksum trailer.

Checksum retrieval alone does not scan the body.

**Compared paths** · norms.rs:225–266 vs Lucene90NormsProducer.java:65–109,215–224

**Commits** · `a25be12e8`, `eb76a889c`, `7156d8a8f`, `f4c19e6b4`, `d31370608`

- norms.rs L225 (`crates/lucene-codecs/src/norms.rs#L225`) · M54272, M54273

<a id="pcodecs51-pc51_54274"></a>
## Pc51 54274

Choose empty, dense or sparse lookup. Reuse signed byte slice or DISI cursor and reset on backwards probes.

Stateless sparse calls construct fresh cursors.

**Compared paths** · norms.rs:273–383 vs Lucene90NormsProducer.java:379–494

**Commits** · `a25be12e8`, `eb76a889c`, `7156d8a8f`, `f4c19e6b4`, `d31370608`

- norms.rs L273 (`crates/lucene-codecs/src/norms.rs#L273`) · M54274, M54275, M54276

<a id="pcodecs51-pc51_54277"></a>
## Pc51 54277

Bound sparse ID region and check scaled offsets before reading signed values or returning a constant.

Value reads address the whole supplied slice.

**Compared paths** · norms.rs:396–452 vs Lucene90NormsProducer.java:246–256,455–494

**Commits** · `a25be12e8`, `eb76a889c`, `7156d8a8f`, `f4c19e6b4`, `d31370608`

- norms.rs L396 (`crates/lucene-codecs/src/norms.rs#L396`) · M54277, M54278

<a id="pcodecs51-pc51_54279"></a>
## Pc51 54279

Check duplicates, prepare columns and sort sparse pairs. Select markers and width by extrema, write DISI, values and footers.

Java consumes one field at a time.

**Compared paths** · norms.rs:470–670 vs Lucene90NormsConsumer.java:91–183

**Commits** · `a25be12e8`, `eb76a889c`, `7156d8a8f`, `f4c19e6b4`, `d31370608`

- norms.rs L470 (`crates/lucene-codecs/src/norms.rs#L470`) · M54279, M54280, M54281

<a id="pcodecs51-pc51_54282"></a>
## Pc51 54282

Wrap one dense or sparse column in common writer.

Same validation and staging.

**Compared paths** · norms.rs:685–724 vs Lucene90NormsConsumer.java:91–137

**Commits** · `a25be12e8`, `eb76a889c`, `7156d8a8f`, `f4c19e6b4`, `d31370608`

- norms.rs L685 (`crates/lucene-codecs/src/norms.rs#L685`) · M54282, M54283

<a id="pcodecs51-pc51_54284"></a>
## Pc51 54284

Open sink, preserve operation error or propagate close failure on success.

Applies to Result returns.

**Compared paths** · norms_writer.rs:30–62 vs IndexingChain.java:505–530

**Commits** · `236f6a75c`

- norms_writer.rs L30 (`crates/lucene-codecs/src/norms_writer.rs#L30`) · M54284, M54285, M54286, M54287

<a id="pcodecs51-pc51_54288"></a>
## Pc51 54288

Mock identity and dense field with injected open and close failures.

Records calls without real writes.

**Compared paths** · norms_writer.rs:72–134 vs IndexingChain.java:505–530

**Commits** · `236f6a75c`

- norms_writer.rs L72 (`crates/lucene-codecs/src/norms_writer.rs#L72`) · M54288, M54289, M54290, M54291, M54292

<a id="pcodecs51-pc51_54293"></a>
## Pc51 54293

Check success, failed open and failure precedence on close.

No unwind path exercised.

**Compared paths** · norms_writer.rs:136–179 vs IndexingChain.java:505–530

**Commits** · `236f6a75c`

- norms_writer.rs L136 (`crates/lucene-codecs/src/norms_writer.rs#L136`) · M54293, M54294, M54295

<a id="pcodecs51-pc51_54296"></a>
## Pc51 54296

Write signed-short-sized records and borrow bounded slices after checking footer.

Checksum timing differs.

**Compared paths** · offline_sorter.rs:94–156 vs OfflineSorter.java:509–606

**Commits** · `b5131359e`

- offline_sorter.rs L94 (`crates/lucene-codecs/src/offline_sorter.rs#L94`) · M54296, M54297, M54298

<a id="pcodecs51-pc51_54299"></a>
## Pc51 54299

Slice flat data by adjacent positions and simulate Java integer array growth.

Accounting differs from actual vector widths.

**Compared paths** · offline_sorter.rs:168–182 vs OfflineSorter.java:429–479

**Commits** · `b5131359e`

- offline_sorter.rs L168 (`crates/lucene-codecs/src/offline_sorter.rs#L168`) · M54299, M54300

<a id="pcodecs51-pc51_54301"></a>
## Pc51 54301

Validate buffer, fan-in and fixed width then retain comparator and expose statistics.

Serial implementation.

**Compared paths** · offline_sorter.rs:189–236 vs OfflineSorter.java:229–277

**Commits** · `b5131359e`

- offline_sorter.rs L189 (`crates/lucene-codecs/src/offline_sorter.rs#L189`) · M54301, M54302

<a id="pcodecs51-pc51_54303"></a>
## Pc51 54303

Choose unused names, sort runs, merge by level and produce an empty footer when needed. Delete tracked outputs on error.

Tracking starts at different points.

**Compared paths** · offline_sorter.rs:242–321 vs OfflineSorter.java:282–374

**Commits** · `b5131359e`

- offline_sorter.rs L242 (`crates/lucene-codecs/src/offline_sorter.rs#L242`) · M54303, M54304, M54305

<a id="pcodecs51-pc51_54306"></a>
## Pc51 54306

Cap fixed runs by payload or simulate variable pool accounting. Sort indices by comparator and emit records.

Separate native offsets and permutation.

**Compared paths** · offline_sorter.rs:327–394 vs OfflineSorter.java:429–479,625–655

**Commits** · `b5131359e`

- offline_sorter.rs L327 (`crates/lucene-codecs/src/offline_sorter.rs#L327`) · M54306, M54307

<a id="pcodecs51-pc51_54308"></a>
## Pc51 54308

Drain tail runs, heapify by insertion, replace or remove the minimum then sift down, close and delete inputs.

One current slice per run plus opened storage.

**Compared paths** · offline_sorter.rs:400–481 vs OfflineSorter.java:383–422,697–755

**Commits** · `b5131359e`

- offline_sorter.rs L400 (`crates/lucene-codecs/src/offline_sorter.rs#L400`) · M54308

<a id="pcodecs51-pc51_54309"></a>
## Pc51 54309

Construct base36 suffixes and local files, write footer and collect all records for comparison.

Whole-result collection belongs to fixtures.

**Compared paths** · offline_sorter.rs:487–536 vs OfflineSorter.java:509–606

**Commits** · `b5131359e`

- offline_sorter.rs L487 (`crates/lucene-codecs/src/offline_sorter.rs#L487`) · M54309, M54310, M54311, M54312

<a id="pcodecs51-pc51_54313"></a>
## Pc51 54313

Check sorted multi-run result, file cleanup, reverse fixed ordering, empty name and wrong length.

The failure case precedes output creation.

**Compared paths** · offline_sorter.rs:539–593 vs OfflineSorter.java:282–374,429–479

**Commits** · `b5131359e`

- offline_sorter.rs L539 (`crates/lucene-codecs/src/offline_sorter.rs#L539`) · M54313, M54314

<a id="pcodecs51-pc51_54315"></a>
## Pc51 54315

Reject invalid geometry, missing footer, oversized sequence and truncated payload. Check naming and zero growth.

No write failure injected.

**Compared paths** · offline_sorter.rs:596–621 vs OfflineSorter.java:229–277,509–606

**Commits** · `b5131359e`

- offline_sorter.rs L596 (`crates/lucene-codecs/src/offline_sorter.rs#L596`) · M54315

<a id="pcodecs51-pc51_54316"></a>
## Pc51 54316

Refill by byte, extract high bits first and discard residual bits on alignment.

Rust rejects invalid widths unconditionally.

**Compared paths** · packed_data.rs:24–67 vs PackedDataInput.java:30–65

**Commits** · `aa3e879ae`, `c7fb7416e`

- packed_data.rs L24 (`crates/lucene-codecs/src/packed_data.rs#L24`) · M54316, M54317, M54318

<a id="pcodecs51-pc51_54319"></a>
## Pc51 54319

Accumulate masked chunks and pad the pending byte on flush. Repeated flush is empty.

Width contract enforced even in release.

**Compared paths** · packed_data.rs:80–128 vs PackedDataOutput.java:30–68

**Commits** · `aa3e879ae`, `c7fb7416e`

- packed_data.rs L80 (`crates/lucene-codecs/src/packed_data.rs#L80`) · M54319, M54320, M54321

<a id="pcodecs51-pc51_54322"></a>
## Pc51 54322

Round trip widths one through 64 with periodic alignment. Check explicit MSB layout, invalid reads and zero-width writer panic.

Negative full-width coverage uses all ones.

**Compared paths** · packed_data.rs:139–199 vs PackedDataOutput.java:30–68

**Commits** · `aa3e879ae`, `c7fb7416e`

- packed_data.rs L139 (`crates/lucene-codecs/src/packed_data.rs#L139`) · M54322, M54323, M54324, M54325

<a id="pcodecs51-pc51_54326"></a>
## Pc51 54326

Verify byte, nibble, five-bit straddling and ceiling byte counts.

Byte-aligned examples alone cannot distinguish bit order.

**Compared paths** · packed_ints/tests.rs:9–44 vs PackedInts.java:65–115

**Commits** · `03b6c7c59`, `aa3e879ae`, `eb76a889c`

- tests.rs L9 (`crates/lucene-codecs/src/packed_ints/tests.rs#L9`) · M54326, M54327, M54328, M54329

<a id="pcodecs51-pc51_54330"></a>
## Pc51 54330

Check insufficient data, negative indices, overwide widths and all-one 64-bit input.

Local slice error semantics.

**Compared paths** · packed_ints/tests.rs:47–75 vs PackedInts.java:65–115

**Commits** · `03b6c7c59`, `aa3e879ae`, `eb76a889c`

- tests.rs L47 (`crates/lucene-codecs/src/packed_ints/tests.rs#L47`) · M54330, M54331, M54332

<a id="pcodecs51-pc51_54333"></a>
## Pc51 54333

Compare encoding length and point decode across nine widths plus empty and zero-width conventions.

Largest generated width 31.

**Compared paths** · packed_ints/tests.rs:78–105 vs PackedInts.java:65–115

**Commits** · `03b6c7c59`, `aa3e879ae`, `eb76a889c`

- tests.rs L78 (`crates/lucene-codecs/src/packed_ints/tests.rs#L78`) · M54333, M54334

<a id="pcodecs51-pc51_54335"></a>
## Pc51 54335

Check both formats with small buffers, ordinals, padding, overfill, EOF and unsupported widths.

Only known counts exercised here.

**Compared paths** · packed_ints/tests.rs:112–164 vs PackedWriter.java:38–87

**Commits** · `03b6c7c59`, `aa3e879ae`, `eb76a889c`

- tests.rs L112 (`crates/lucene-codecs/src/packed_ints/tests.rs#L112`) · M54335

<a id="pcodecs51-pc51_54336"></a>
## Pc51 54336

Compute bit range in u128, gather a bounded big-endian window, mask requested bits and ceil byte count.

Zero width handled locally.

**Compared paths** · packed_ints.rs:20–101 vs PackedInts.java:65–115

**Commits** · `1dd4f1117`, `eb76a889c`, `aa3e879ae`

- packed_ints.rs L20 (`crates/lucene-codecs/src/packed_ints.rs#L20`) · M54336, M54337

<a id="pcodecs51-pc51_54338"></a>
## Pc51 54338

Allocate packed output then fill byte fragments from most significant requested bits.

Per-block allocation already tracked by EX540.

**Compared paths** · packed_ints.rs:116–137 vs AbstractBlockPackedWriter.java:118–132

**Commits** · `1dd4f1117`, `eb76a889c`, `aa3e879ae`

- packed_ints.rs L116 (`crates/lucene-codecs/src/packed_ints.rs#L116`) · M54338

<a id="pcodecs51-pc51_54339"></a>
## Pc51 54339

Build corruption results and size writer buffers from encoder geometry and memory allowance.

Unknown count uses a positive sizing surrogate.

**Compared paths** · packed_ints.rs:149–206 vs PackedWriter.java:38–47

**Commits** · `1dd4f1117`, `eb76a889c`, `aa3e879ae`

- packed_ints.rs L149 (`crates/lucene-codecs/src/packed_ints.rs#L149`) · M54339, M54340

