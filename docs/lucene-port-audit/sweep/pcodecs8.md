# Block packed values and fixed-gap writer

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs8-packed-test-read"></a>
## Packed test read

Handbuilt constants and deltas check minimum, empty stream, tail after 64 values and width rejection. Oversized count exercises reserve ceiling.

Test vlong builder uses small minima only.

**Compared paths** · BlockPackedReaderIterator.java:41–52,185–220 and lucene-codecs/src/block_packed/tests.rs:9–40,77–146

**Commits** · `03b6c7c59`

- tests.rs L9 (`crates/lucene-codecs/src/block_packed/tests.rs#L9`) · M50877, M50878, M50879, M50881, M50882, M50883, M50884, M50885

<a id="pcodecs8-packed-test-widths"></a>
## Packed test widths

All 64 widths compared against random access with lengths 1,5,63,64. Direct helper checks zero padding.

Internal oracle. Stream reader requires bytes before unpack.

**Compared paths** · BlockPackedReaderIterator.java:185–220 and lucene-codecs/src/block_packed/tests.rs:45–74

**Commits** · `03b6c7c59`

- tests.rs L45 (`crates/lucene-codecs/src/block_packed/tests.rs#L45`) · M50880

<a id="pcodecs8-packed-test-write"></a>
## Packed test write

Empty, zero, partial, multiblock and signed extremes including full-width mixed values round trip in assertions.

Same implementation supplies decoder. Explicit zero token checked.

**Compared paths** · BlockPackedWriter.java:68–100 and lucene-codecs/src/block_packed/tests.rs:149–189,243–247

**Commits** · `03b6c7c59`

- tests.rs L149 (`crates/lucene-codecs/src/block_packed/tests.rs#L149`) · M50886, M50887, M50888, M50889, M50892

<a id="pcodecs8-packed-test-min"></a>
## Packed test min

Check adjusted base 253 for 256 through 260, constant base 300 and nine-byte minimum coding around 56 and 64 bits.

Representative boundaries only.

**Compared paths** · BlockPackedWriter.java:72–95 AbstractBlockPackedWriter.java:33–43 and lucene-codecs/src/block_packed/tests.rs:192–240

**Commits** · `03b6c7c59`

- tests.rs L192 (`crates/lucene-codecs/src/block_packed/tests.rs#L192`) · M50890, M50891

<a id="pcodecs8-packed-test-stream"></a>
## Packed test stream

Compare scalar, chained skip and bulk reads to original 1000 values at three block sizes. Check EOF, reset, malformed token, version and size.

Reset case resets count to zero. No input replacement tested.

**Compared paths** · BlockPackedReaderIterator.java:70–223 and lucene-codecs/src/block_packed/tests.rs:249–315

**Commits** · `03b6c7c59`

- tests.rs L249 (`crates/lucene-codecs/src/block_packed/tests.rs#L249`) · M50893, M50894

<a id="pcodecs8-min-vlong"></a>
## Min vlong

Eight continuing seven-bit groups followed by possible full ninth byte. Preserve all 64 bits.

Special minimum encoding differs from ordinary positive varints.

**Compared paths** · AbstractBlockPackedWriter.java:33–44 BlockPackedReaderIterator.java:41–52 and lucene-codecs/src/block_packed.rs:38–65

**Commits** · `1dd4f1117`, `7a99dbaf7`

- block_packed.rs L38 (`crates/lucene-codecs/src/block_packed.rs#L38`) · M50895, M50896

<a id="pcodecs8-packed-width"></a>
## Packed width

Compute unsigned width with minimum one, except constant deltas handled separately. Mask bounds lowering of positive minimum.

Full width bypasses mask and resets base.

**Compared paths** · BlockPackedWriter.java:68–89 and lucene-codecs/src/block_packed.rs:70–86

**Commits** · `eb76a889c`

- block_packed.rs L70 (`crates/lucene-codecs/src/block_packed.rs#L70`) · M50897, M50898

<a id="pcodecs8-packed-eager"></a>
## Packed eager

Token selects constant or packed stream with optional zigzag minimum. Unpack high bits through 128-bit accumulator and wrapping addition.

Materializes requested values. Initial reservation bounded by 64 per remaining byte. Java iterator provides incremental access.

**Compared paths** · BlockPackedReaderIterator.java:185–220 and lucene-codecs/src/block_packed.rs:107–196

**Commits** · `7a99dbaf7`, `e0e94dd35`

- block_packed.rs L107 (`crates/lucene-codecs/src/block_packed.rs#L107`) · M50899, M50900

<a id="pcodecs8-packed-write"></a>
## Packed write

Use wrapping max minus min, lower positive minimum if width permits, encode token then minimum and deltas. Default block 64.

Explicit block size caller responsible for validation. Per-block delta and encoded scratch.

**Compared paths** · BlockPackedWriter.java:68–100 AbstractBlockPackedWriter.java:54–58,118–132 and lucene-codecs/src/block_packed.rs:224–264

**Commits** · `1dd4f1117`, `eb76a889c`, `aa3e879ae`

- block_packed.rs L224 (`crates/lucene-codecs/src/block_packed.rs#L224`) · M50901, M50902

<a id="pcodecs8-packed-reader"></a>
## Packed reader

Validate version and power-of-two size. Allocate full block. Reset offset to exhausted and ordinal to zero.

Rust reset changes count for current input. Java can replace input.

**Compared paths** · BlockPackedReaderIterator.java:70–92,223–225 and lucene-codecs/src/block_packed.rs:283–315

**Commits** · `aa3e879ae`

- block_packed.rs L283 (`crates/lucene-codecs/src/block_packed.rs#L283`) · M50903, M50904, M50905

<a id="pcodecs8-packed-skip"></a>
## Packed skip

Check target and consume buffered values before skipping encoded blocks from token and width. Refill partial remainder.

Skip cost depends on input. No decoding whole skipped blocks.

**Compared paths** · BlockPackedReaderIterator.java:93–151 and lucene-codecs/src/block_packed.rs:318–370

**Commits** · `aa3e879ae`

- block_packed.rs L318 (`crates/lucene-codecs/src/block_packed.rs#L318`) · M50906

<a id="pcodecs8-packed-next"></a>
## Packed next

Refill at boundary, cap bulk request by block and remaining count. Update ordinal and offset.

Borrowed slice prevents reuse during access. Positive bulk count assumed.

**Compared paths** · BlockPackedReaderIterator.java:153–183 and lucene-codecs/src/block_packed.rs:373–414

**Commits** · `aa3e879ae`

- block_packed.rs L373 (`crates/lucene-codecs/src/block_packed.rs#L373`) · M50907, M50908

<a id="pcodecs8-packed-refill"></a>
## Packed refill

Reuse byte buffer, bulk decode full iterations then add base to valid values only. Zero width fills entire block.

Last partial block pays full iteration cost. Count bounds suppress unused slots.

**Compared paths** · BlockPackedReaderIterator.java:185–220 and lucene-codecs/src/block_packed.rs:417–461

**Commits** · `aa3e879ae`

- block_packed.rs L417 (`crates/lucene-codecs/src/block_packed.rs#L417`) · M50909

<a id="pcodecs8-gap-header"></a>
## Gap header

Positive interval check, versioned header, interval, packed version and block size.

Rust returns in-memory file bytes. Java opens directory output.

**Compared paths** · FixedGapTermsIndexWriter.java:63–86 and lucene-codecs/src/blockterms/fixed_gap.rs:67–90

**Commits** · `ab8b69af9`

- fixed_gap.rs L67 (`crates/lucene-codecs/src/blockterms/fixed_gap.rs#L67`) · M50910

<a id="pcodecs8-gap-prefix"></a>
## Gap prefix

Use sort key length to distinguish indexed term from predecessor.

Assumes compatible lexical ordering. Rust returns error for invalid prefix lengths.

**Compared paths** · FixedGapTermsIndexWriter.java:94–105 and lucene-codecs/src/blockterms/fixed_gap.rs:95–99

**Commits** · `ab8b69af9`

- fixed_gap.rs L95 (`crates/lucene-codecs/src/blockterms/fixed_gap.rs#L95`) · M50911

<a id="pcodecs8-gap-start"></a>
## Gap start

Start offsets at zero, sample first then every interval and remember term just before next selected term.

One active field. Term bytes copied for boundary computation.

**Compared paths** · FixedGapTermsIndexWriter.java:88–92,122–152 and lucene-codecs/src/blockterms/fixed_gap.rs:116–156

**Commits** · `ab8b69af9`

- fixed_gap.rs L116 (`crates/lucene-codecs/src/blockterms/fixed_gap.rs#L116`) · M50913, M50914

<a id="pcodecs8-gap-offsets"></a>
## Gap offsets

Emit zero bytes for first term then distinguishing prefixes. Pack relative pointers followed by cumulative prefix offsets.

Rust retains raw arrays until finish. Java packs incrementally.

**Compared paths** · FixedGapTermsIndexWriter.java:113–132,154–203 and lucene-codecs/src/blockterms/fixed_gap.rs:102–108,163–203

**Commits** · `ab8b69af9`

- fixed_gap.rs L102 (`crates/lucene-codecs/src/blockterms/fixed_gap.rs#L102`) · M50912, M50915, M50916

<a id="pcodecs8-gap-close"></a>
## Gap close

Skip empty fields and emit number, count, four locations, directory start trailer and footer.

Rust gathers nonempty references and directory bytes before extending final file. Linear in field count.

**Compared paths** · FixedGapTermsIndexWriter.java:205–247 and lucene-codecs/src/blockterms/fixed_gap.rs:207–231

**Commits** · `ab8b69af9`

- fixed_gap.rs L207 (`crates/lucene-codecs/src/blockterms/fixed_gap.rs#L207`) · M50917

