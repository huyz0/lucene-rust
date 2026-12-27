# Postings inputs, cursor reuse and decoder fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs59-pc59_skip_length"></a>
## Pc59 skip length

Encode a consecutive docs block whose declared five skip bytes disagree with the two shorts. Require an eager read to identify the level-zero header in the error.

One docs-only shape, no impacts.

**Compared paths** · postings/tests.rs:2696–2723 ↔ Lucene104PostingsReader.java:742–786

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L2696 (`crates/lucene-codecs/src/postings/tests.rs#L2696`) · M54899

<a id="pcodecs59-pc59_position_bounds"></a>
## Pc59 position bounds

Expect rejection of ten million positions in a tiny file. Compare final position block origins below, at and above 256 occurrences, using base 1000 and offset 77.

A rejection checks the bound, without measuring memory.

**Compared paths** · postings/tests.rs:2735–2777 ↔ Lucene104PostingsReader.java:542–547,1252–1261

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L2735 (`crates/lucene-codecs/src/postings/tests.rs#L2735`) · M54900, M54901

<a id="pcodecs59-pc59_position_origin"></a>
## Pc59 position origin

Write position-only tail vints, request positions through the occurrence sink, then start after two deltas and expect positions three and seven from a reset accumulator.

Single document and a tail-only stream.

**Compared paths** · postings/tests.rs:2781–2847 ↔ Lucene104PostingsReader.java:1146–1170,1178–1216,1295–1324

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L2781 (`crates/lucene-codecs/src/postings/tests.rs#L2781`) · M54902, M54903, M54904, M54905

<a id="pcodecs59-pc59_invalid_origin"></a>
## Pc59 invalid origin

Exercise whole-block and intra-block overshoot, a frequency exceeding remaining deltas and a file pointer at the unsigned maximum. Each path expects a recoverable error.

Valid streams are exercised separately.

**Compared paths** · postings/tests.rs:2854–2946 ↔ Lucene104PostingsReader.java:1146–1170,1252–1276

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L2854 (`crates/lucene-codecs/src/postings/tests.rs#L2854`) · M54906, M54907, M54908, M54909

<a id="pcodecs59-pc59_tracking"></a>
## Pc59 tracking

Check an unpositioned cursor, then a docs-only cursor on a positional posting and a frequency cursor without positional tracking. The origin needs both frequency information and tracking.

Origin access is specific to the Rust cursor.

**Compared paths** · postings/tests.rs:2952–3006 ↔ Lucene104PostingsReader.java:421–430,1265–1274

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L2952 (`crates/lucene-codecs/src/postings/tests.rs#L2952`) · M54910

<a id="pcodecs59-pc59_flat_boundaries"></a>
## Pc59 flat boundaries

Compare flat and nested occurrence reads at totals 127 through 129 and 255 through 257, crossing payload and offset flags. Verify empty middle output and restart position and offset accumulators for the last document.

Synthetic eager decoder input with a zero frequency, current block size 256.

**Compared paths** · postings/tests.rs:3009–3091 ↔ Lucene104PostingsReader.java:542–547,1178–1261

**Commits** · `41e554d19`, `03b6c7c59`

- tests.rs L3009 (`crates/lucene-codecs/src/postings/tests.rs#L3009`) · M54911

<a id="pcodecs59-pc59_tails"></a>
## Pc59 tails

Check a single position and absent offset sentinel, tail payload lengths changing and being reused across occurrences, and two offsets sharing one length. Exercise per-document delta resets.

Small direct reads from hand-built streams.

**Compared paths** · postings/tests.rs:3094–3220 ↔ Lucene104PostingsReader.java:1178–1216,1275–1325

**Commits** · `e6a1b00fd`, `03b6c7c59`

- tests.rs L3094 (`crates/lucene-codecs/src/postings/tests.rs#L3094`) · M54912, M54913, M54914

<a id="pcodecs59-pc59_invalid_positions"></a>
## Pc59 invalid positions

Request a packed offset block without its pay stream, mismatched frequency sums in either direction, and positions from a field lacking them. Expect all requests to fail.

Rust validates whole-term arguments that Java obtains from the codec.

**Compared paths** · postings/tests.rs:3223–3334 ↔ Lucene104PostingsReader.java:417–430,1252–1275

**Commits** · `e6a1b00fd`, `03b6c7c59`

- tests.rs L3223 (`crates/lucene-codecs/src/postings/tests.rs#L3223`) · M54915, M54916, M54917, M54918

<a id="pcodecs59-pc59_full_positions"></a>
## Pc59 full positions

Exercise exactly one packed block using constant deltas with zero payload lengths or offsets only. Check cumulative position and start values and offset length five without a tail.

Uniform packed values.

**Compared paths** · postings/tests.rs:3337–3383,3754–3802 ↔ Lucene104PostingsReader.java:542–547,1220–1261

**Commits** · `e6a1b00fd`, `03b6c7c59`

- tests.rs L3337 (`crates/lucene-codecs/src/postings/tests.rs#L3337`) · M54919, M54926

<a id="pcodecs59-pc59_mutation_doc"></a>
## Pc59 mutation doc

Recompute footers after two single-bit changes per byte tried separately over 32 full blocks and eight tail docs. Exercise eager reads with and without frequencies plus bounded sequential and stepped lazy advances. Require the baseline to decode and at least 570 of 744 changes to yield an error on some route.

The test aggregates errors across readers and uses steps of 700.

**Compared paths** · postings/tests.rs:3389–3465,3632–3693 ↔ Lucene104PostingsReader.java:640–724,820–896

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L3389 (`crates/lucene-codecs/src/postings/tests.rs#L3389`) · M54920, M54921, M54924

<a id="pcodecs59-pc59_mutation_pos"></a>
## Pc59 mutation pos

Emit level-zero position and payload skip information for two blocks and a short tail. Probe eager and selected-document reads, including transitions, after re-signing mutated headers and bodies. Require 45 or more rejections among 60 changes.

Permits in-range value changes and compares no second implementation.

**Compared paths** · postings/tests.rs:3474–3614 ↔ Lucene104PostingsReader.java:727–766,820–889,1252–1276

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L3474 (`crates/lucene-codecs/src/postings/tests.rs#L3474`) · M54922, M54923

<a id="pcodecs59-pc59_negative_length"></a>
## Pc59 negative length

Inject a negative packed payload length into a full block and require a decode error before an invalid slice can escape.

One malformed payload stream.

**Compared paths** · postings/tests.rs:3696–3751 ↔ Lucene104PostingsReader.java:1220–1239

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L3696 (`crates/lucene-codecs/src/postings/tests.rs#L3696`) · M54925

<a id="pcodecs59-pc59_timing"></a>
## Pc59 timing

Build one span plus a short tail and a separate 16-block positional fixture. Record the minimum elapsed time over a configurable repetition count for eager and lazy documents, every fourth document and all positions.

Timing harness only. No performance assertion or execution in this review.

**Compared paths** · postings/tests.rs:3815–3954 ↔ Lucene104PostingsReader.java:640–768,1295–1325

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L3815 (`crates/lucene-codecs/src/postings/tests.rs#L3815`) · M54927, M54928, M54929, M54930

<a id="pcodecs59-pc59_mask_rank"></a>
## Pc59 mask rank

Advance into each of two alternating bitsets, substitute rank-dependent frequencies and try a short then complete masked window. Check the expanded document buffer stays untouched and selected frequencies retain unfiltered rank.

Direct block mechanism with manually selected frequencies.

**Compared paths** · postings/tests.rs:3957–4021 ↔ Lucene104PostingsReader.java:1037–1109

**Commits** · `1d63ce32b`

- tests.rs L3957 (`crates/lucene-codecs/src/postings/tests.rs#L3957`) · M54931

<a id="pcodecs59-pc59_formats"></a>
## Pc59 formats

Resolve names through six known generations, then completion aliases. Fields lacking the attribute use Lucene104. Completion101 initially names Lucene101 for dictionary selection.

Java uses provider discovery and reads the recorded completion delegate.

**Compared paths** · postings.rs:232–280 ↔ PerFieldPostingsFormat.java:305–313, CompletionFieldsProducer.java:103–105

**Commits** · `ee9ad583c`, `eba8f88d4`

- postings.rs L232 (`crates/lucene-codecs/src/postings.rs#L232`) · M54932, M54933, M54934, M54935

<a id="pcodecs59-pc59_headers"></a>
## Pc59 headers

Derive a generation from the header magic, length and borrowed UTF-8 name. Check generation-specific versions, identifier, suffix and footer at open. A previously validated slice can be wrapped again and exposes its bytes and format by reference or value.

This input accepts one file and carries no companion lengths.

**Compared paths** · postings.rs:288–298,787–851 ↔ Lucene104PostingsReader.java:84–148, CodecUtil.java:545–557

**Commits** · `ee9ad583c`, `0ae52f8a8`, `4cc060492`

- postings.rs L288 (`crates/lucene-codecs/src/postings.rs#L288`) · M54936, M54950, M54951, M54952, M54953, M54954, M54955

<a id="pcodecs59-pc59_generation"></a>
## Pc59 generation

Use 256 documents for 104 and 128 earlier. Through 912 choose long packing, then integer packing. Through 101 choose the FST index, then the trie.

Constant-time dispatch, not a validation of packed bytes.

**Compared paths** · postings.rs:301–329 ↔ Lucene104PostingsReader.java:514–522, Lucene99PostingsReader.java:435–456, Lucene103BlockTreeTermsReader.java:159–202

**Commits** · `ee9ad583c`

- postings.rs L301 (`crates/lucene-codecs/src/postings.rs#L301`) · M54937, M54938, M54939

<a id="pcodecs59-pc59_term_state"></a>
## Pc59 term state

Start from empty or the preceding term. Decode pointer deltas or a zigzag singleton difference with a required predecessor. Gate position and pay pointers by field features and the tail offset by total frequency. For 90 and 99 retain trailing skip offsets beyond one full block.

Metadata is decoded sequentially within dictionary blocks.

**Compared paths** · postings.rs:339–366,425–427,461–546 ↔ Lucene104PostingsReader.java:215–250, Lucene99PostingsReader.java:196–222

**Commits** · `620d7c108`, `e6a1b00fd`, `ee9ad583c`, `dbcd259e9`

- postings.rs L339 (`crates/lucene-codecs/src/postings.rs#L339`) · M54940, M54941, M54942, M54943

<a id="pcodecs59-pc59_bound"></a>
## Pc59 bound

Partition ordered block endpoints to find the first covering the target in logarithmic comparisons, returning an empty impact slice beyond the stored bounds.

Assumes monotonic endpoints.

**Compared paths** · postings.rs:596–602 ↔ Lucene104PostingsReader.java:1352–1391

**Commits** · `f89f2fe76`

- postings.rs L596 (`crates/lucene-codecs/src/postings.rs#L596`) · M54944

<a id="pcodecs59-pc59_impact_decode"></a>
## Pc59 impact decode

Decode a frequency increment from the upper bits plus one, then increment the norm with an optional zigzag correction. Expose the linear walk through a callback or collect into a new or cleared vector.

A callback can fold the stream without retaining pairs.

**Compared paths** · postings.rs:654–719 ↔ Lucene104PostingsReader.java:1449–1469

**Commits** · `bfc0af08a`, `ac2e7b970`, `4e24fe93c`

- postings.rs L654 (`crates/lucene-codecs/src/postings.rs#L654`) · M54945, M54946, M54947

<a id="pcodecs59-pc59_flags"></a>
## Pc59 flags

The two feature predicates distinguish documents alone, frequencies without impacts and frequencies with bounds.

Call sites determine which predicate is used.

**Compared paths** · postings.rs:768–774 ↔ Lucene104PostingsReader.java:419–449

**Commits** · `eb76a889c`, `935b3d46e`

- postings.rs L768 (`crates/lucene-codecs/src/postings.rs#L768`) · M54948, M54949

<a id="pcodecs59-pc59_eager"></a>
## Pc59 eager

Delegate allocating reads to an output-buffer operation. Retired formats replace the output. Current reads validate non-singleton/index options, cap initial reservation by file size, consume 8192-document spans, remaining 256-document blocks and tail, and check block ends. Document and frequency arrays grow with document frequency.

Eager API. Full-block frequencies may be skipped independently of impact materialization.

**Compared paths** · postings.rs:869–1113 ↔ Lucene104PostingsReader.java:640–768,820–896, Lucene99PostingsReader.java:435–456

**Commits** · `620d7c108`, `eb76a889c`, `4e5d6dbe3`, `ee9ad583c`

- postings.rs L869 (`crates/lucene-codecs/src/postings.rs#L869`) · M54956, M54957, M54958

<a id="pcodecs59-pc59_lazy_entry"></a>
## Pc59 lazy entry

Use frequencies by default for a multi-document cursor. Dispatch a singleton separately into one buffered slot with checked total frequency or a unit value, avoiding posting bytes.

Singleton identifier comes from term metadata.

**Compared paths** · postings.rs:1125–1201 ↔ Lucene104PostingsReader.java:503–517,640–656

**Commits** · `082f85bf1`, `eb76a889c`, `7867edc49`

- postings.rs L1125 (`crates/lucene-codecs/src/postings.rs#L1125`) · M54959, M54960, M54961

<a id="pcodecs59-pc59_first_delta"></a>
## Pc59 first delta

For an eligible non-singleton below one block, inspect the first grouped little-endian delta when there are at least four documents or one vint otherwise. Remove the frequency bit where present and start from minus one. This gives a constant-size cutoff probe.

Excludes trailing-skip generations, nonindexed fields and full blocks. Does not inspect the rest of the term.

**Compared paths** · postings.rs:1215–1251, search/lib.rs:963 ↔ Lucene104PostingsReader.java:640–655

**Commits** · `643c740e3`

- postings.rs L1215 (`crates/lucene-codecs/src/postings.rs#L1215`) · M54962

<a id="pcodecs59-pc59_reset"></a>
## Pc59 reset

Prepare field features, optional trailing skip state and initial document pointer. Disable inline upper-level jumps below 32 blocks or with trailing skips. Reset cursor counters, position tracking, flags, impacts and block state while retaining reusable buffers.

Skip state lifetime depends on the generation and term metadata.

**Compared paths** · postings.rs:1253–1396 ↔ Lucene104PostingsReader.java:502–569, Lucene99PostingsReader.java:354–390,482–508

**Commits** · `ce1e62a3a`, `dbcd259e9`

- postings.rs L1253 (`crates/lucene-codecs/src/postings.rs#L1253`) · M54963, M54964

