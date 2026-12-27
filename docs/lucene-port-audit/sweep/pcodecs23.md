# Packed readers, monotonic offsets and numeric writes

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs23-pc23_static"></a>
## Pc23 static

Samples literal, end, length and maximum distance including bit reversal.

Native JDK unavailable.

**Compared paths** · deflater.rs:1229–1239 vs CompressionMode.java:267–282

**Commits** · `a92caf558`

- deflater.rs L1229 (`crates/lucene-codecs/src/deflater.rs#L1229`) · M52017

<a id="pcodecs23-pc23_meta_fixture"></a>
## Pc23 meta fixture

Synthetic tuples cover zero width slope, block transitions and two bit deltas added to prediction.

Independent examples.

**Compared paths** · direct_monotonic/tests.rs:9–41,95–112 vs DirectMonotonicReader.java:67–82,135–140

**Commits** · `03b6c7c59`

- tests.rs L9 (`crates/lucene-codecs/src/direct_monotonic/tests.rs#L9`) · M52018, M52019, M52020, M52025

<a id="pcodecs23-pc23_errors"></a>
## Pc23 errors

Checks shift and count limits, reservation cap, negative lower bound, writer assertion, invalid offsets, widths and block indices.

Overflow checks success only. Reversed range returns start.

**Compared paths** · direct_monotonic/tests.rs:49–92,115–158 vs DirectMonotonicWriter.java:33–72 DirectMonotonicReader.java:67–105

**Commits** · `03b6c7c59`, `eb76a889c`

- tests.rs L49 (`crates/lucene-codecs/src/direct_monotonic/tests.rs#L49`) · M52021, M52022, M52023, M52024, M52026, M52027, M52028, M52029

<a id="pcodecs23-pc23_floor_fixture"></a>
## Pc23 floor fixture

Repeated values test rightmost floor including beyond last key and singleton.

Different contract from exact match or insertion point.

**Compared paths** · direct_monotonic/tests.rs:161–182 vs DirectMonotonicReader.java:161–189

**Commits** · `03b6c7c59`

- tests.rs L161 (`crates/lucene-codecs/src/direct_monotonic/tests.rs#L161`) · M52030, M52031

<a id="pcodecs23-pc23_roundtrip"></a>
## Pc23 roundtrip

Read back linear, fractional slope across 1024 positions, irregular, singleton, empty and exact block cases.

Uses local reader.

**Compared paths** · direct_monotonic/tests.rs:184–236 vs DirectMonotonicWriter.java:77–113

**Commits** · `03b6c7c59`, `5418f7fe9`

- tests.rs L184 (`crates/lucene-codecs/src/direct_monotonic/tests.rs#L184`) · M52032, M52033, M52034, M52035, M52036, M52037, M52038

<a id="pcodecs23-pc23_wire"></a>
## Pc23 wire

Hand checks zero minimum, slope three, zero pointer and absent deltas.

Linear case only.

**Compared paths** · direct_monotonic/tests.rs:239–249 vs DirectMonotonicWriter.java:98–111

**Commits** · `03b6c7c59`

- tests.rs L239 (`crates/lucene-codecs/src/direct_monotonic/tests.rs#L239`) · M52039

<a id="pcodecs23-pc23_fixture"></a>
## Pc23 fixture

Compare resolved and scalar across truncation, full data, zero deltas and extreme indices then check valid values.

Shared fallback.

**Compared paths** · direct_monotonic/tests.rs:255–277 vs DirectMonotonicReader.java:89–106

**Commits** · `482574045`, `03b6c7c59`

- tests.rs L255 (`crates/lucene-codecs/src/direct_monotonic/tests.rs#L255`) · M52040

<a id="pcodecs23-pc23_meta"></a>
## Pc23 meta

Empty sentinel and contiguous block headers replace parallel arrays. Cap reservation by remaining bytes divided by 21 and validate width upfront.

Read permits shifts below writer minimum.

**Compared paths** · direct_monotonic.rs:57–151 vs DirectMonotonicReader.java:67–105

**Commits** · `1d21aef17`, `eb76a889c`

- direct_monotonic.rs L57 (`crates/lucene-codecs/src/direct_monotonic.rs#L57`) · M52041, M52042

<a id="pcodecs23-pc23_scalar"></a>
## Pc23 scalar

Mask within block, skip zero width or try checked 8 byte load then short scalar fallback. Add f32 estimate and residual with wrapping arithmetic.

Avoids resolved table for isolated probes.

**Compared paths** · direct_monotonic.rs:156–187,339–354 vs DirectMonotonicReader.java:135–140

**Commits** · `7867edc49`, `eb76a889c`

- direct_monotonic.rs L156 (`crates/lucene-codecs/src/direct_monotonic.rs#L156`) · M52043, M52047

<a id="pcodecs23-pc23_resolved"></a>
## Pc23 resolved

Precompute packed views and duplicate minimum and slope per block. Failed window retries scalar. Java builds per width readers with separate merge path.

Setup amortized by repeated lookups.

**Compared paths** · direct_monotonic.rs:217–262 vs DirectMonotonicReader.java:89–106,135–140

**Commits** · `482574045`

- direct_monotonic.rs L217 (`crates/lucene-codecs/src/direct_monotonic.rs#L217`) · M52044, M52045

<a id="pcodecs23-pc23_bulk"></a>
## Pc23 bulk

Split output at blocks, decode runs, scalar short tail then add f32 prediction. Reject negative and overflowed starts on nonempty reads.

Java merge reader buffers internally. Caller limits partial last block as for scalar.

**Compared paths** · direct_monotonic.rs:273–330 vs DirectMonotonicReader.java:135–140 DirectReader.java:106–137

**Commits** · `b359861a4`

- direct_monotonic.rs L273 (`crates/lucene-codecs/src/direct_monotonic.rs#L273`) · M52046

<a id="pcodecs23-pc23_floor"></a>
## Pc23 floor

Binary search tracks rightmost qualifying index even on equality. Reject negative start, return start for empty or reversed interval.

Assumes first qualifies. Java checks bounds before residuals.

**Compared paths** · direct_monotonic.rs:359–393 vs DirectMonotonicReader.java:161–189 FieldsIndexReader.java:122

**Commits** · `1493548fd`

- direct_monotonic.rs L359 (`crates/lucene-codecs/src/direct_monotonic.rs#L359`) · M52048

<a id="pcodecs23-pc23_write"></a>
## Pc23 write

Double slope narrowed to float with float product, wrapped residual minimum and OR reduction. Emit relative pointer, width and padding. Zero width omits payload.

Assumes monotonic slice. Full output vectors.

**Compared paths** · direct_monotonic.rs:407–478 vs DirectMonotonicWriter.java:77–137

**Commits** · `7a36b1c92`, `5418f7fe9`

- direct_monotonic.rs L407 (`crates/lucene-codecs/src/direct_monotonic.rs#L407`) · M52049

<a id="pcodecs23-pc23_spec"></a>
## Pc23 spec

Bitwise independent reference checks boundaries around bytes and words with pseudorandom inputs.

Without padding.

**Compared paths** · direct_reader/tests.rs:8–55 vs DirectWriter.java:94–144

**Commits** · `690b512c4`, `03b6c7c59`

- tests.rs L8 (`crates/lucene-codecs/src/direct_reader/tests.rs#L8`) · M52050, M52051

<a id="pcodecs23-pc23_dispatch_fixture"></a>
## Pc23 dispatch fixture

All widths and visitor specialization compared against scalar including tail and extreme indices. Fast helper declines short 12 bit window.

Shared scalar reference for invalid inputs.

**Compared paths** · direct_reader/tests.rs:64–123,233–255 vs DirectReader.java:58–91

**Commits** · `3fc8e43d9`, `03b6c7c59`

- tests.rs L64 (`crates/lucene-codecs/src/direct_reader/tests.rs#L64`) · M52052, M52053, M52062

<a id="pcodecs23-pc23_examples"></a>
## Pc23 examples

Known 16,32,64, nibble, bit and 12 bit examples, all supported widths roundtrip, manual BA packing and padding boundaries.

Examples supplement local roundtrip.

**Compared paths** · direct_reader/tests.rs:126–160,190–230 vs DirectWriter.java:94–178 DirectReader.java:199–455

**Commits** · `03b6c7c59`

- tests.rs L126 (`crates/lucene-codecs/src/direct_reader/tests.rs#L126`) · M52054, M52055, M52056, M52059, M52060, M52061

<a id="pcodecs23-pc23_reject"></a>
## Pc23 reject

Reject byte overrun and invalid widths before shifts and exercise accepted set.

Small out of range example.

**Compared paths** · direct_reader/tests.rs:163–187 vs DirectReader.java:58–91

**Commits** · `03b6c7c59`

- tests.rs L163 (`crates/lucene-codecs/src/direct_reader/tests.rs#L163`) · M52057, M52058

<a id="pcodecs23-pc23_generic"></a>
## Pc23 generic

Generic bit offset and mask, 8 byte little endian load or assemble minimal bytes for unpadded end. Java specializes by width.

Wrapping offset assumes plausible index.

**Compared paths** · direct_reader.rs:33–118 vs DirectReader.java:199–455

**Commits** · `580f8d518`, `20a7b5911`

- direct_reader.rs L33 (`crates/lucene-codecs/src/direct_reader.rs#L33`) · M52063

<a id="pcodecs23-pc23_dispatch"></a>
## Pc23 dispatch

Validate at construction, dispatch to checked bit position and exact natural loads or shifted wide window. Fast standalone returns None where wrapper retries scalar.

Odd widths may require fallback near end.

**Compared paths** · direct_reader.rs:142–183,219–237,284–306 vs DirectReader.java:58–91

**Commits** · `3fc8e43d9`

- direct_reader.rs L142 (`crates/lucene-codecs/src/direct_reader.rs#L142`) · M52064, M52065, M52067, M52071

<a id="pcodecs23-pc23_visitor"></a>
## Pc23 visitor

Visitor moves width switch outside repeated lookups. Fixed packed view handles prefix then scalar handles unavailable windows.

More monomorphized bodies in exchange for hoisting dispatch.

**Compared paths** · direct_reader.rs:193–212,243–275 vs DirectReader.java:58–91

**Commits** · `3fc8e43d9`

- direct_reader.rs L193 (`crates/lucene-codecs/src/direct_reader.rs#L193`) · M52066, M52068, M52069, M52070

<a id="pcodecs23-pc23_encode"></a>
## Pc23 encode

Mask into u128 accumulator and emit 64 low bits once per crossing then partial bytes. Java separates byte multiples, tiny and intermediate widths.

Assumes fitting values. Caller adds padding.

**Compared paths** · direct_reader.rs:320–346 vs DirectWriter.java:94–144

**Commits** · `690b512c4`

- direct_reader.rs L320 (`crates/lucene-codecs/src/direct_reader.rs#L320`) · M52072

<a id="pcodecs23-pc23_width"></a>
## Pc23 width

Supported bit mask and leading zero count rounded up to allowed width with minimum one. Pad to next primitive read size rounded to bytes.

Requires validated width.

**Compared paths** · direct_reader.rs:375–421 vs DirectWriter.java:161–178,218–234

**Commits** · `7a36b1c92`, `eb76a889c`

- direct_reader.rs L375 (`crates/lucene-codecs/src/direct_reader.rs#L375`) · M52073, M52074, M52075

<a id="pcodecs23-pc23_backing"></a>
## Pc23 backing

Arc carries raw sparse bytes or stageable input. Borrow slice and show byte count only in Debug.

Avoid copying shared file contents.

**Compared paths** · doc_values/disi_backing.rs:15–35 vs Lucene90DocValuesProducer.java:71–73,190–199

**Commits** · `34ccc1c63`

- disi_backing.rs L15 (`crates/lucene-codecs/src/doc_values/disi_backing.rs#L15`) · M52076, M52077, M52078, M52079

<a id="pcodecs23-pc23_location"></a>
## Pc23 location

Separate flag selects sparse input or legacy values. Missing attachment yields empty region. Fixture checks detached, raw, embedded and identical Arc for staged input.

Only actual input supports staging.

**Compared paths** · doc_values/disi_backing.rs:50–107 vs Lucene90DocValuesProducer.java:190–199

**Commits** · `34ccc1c63`, `8d85cb797`

- disi_backing.rs L50 (`crates/lucene-codecs/src/doc_values/disi_backing.rs#L50`) · M52080, M52081, M52082, M52083, M52084

<a id="pcodecs23-pc23_numeric"></a>
## Pc23 numeric

Constant sentinel, guarded GCD, strict table width benefit up to 256, varying blocks at 10 percent savings and positive minimum elision agree for ordinary valid values.

Rust materializes raw array in uniform branch and uses sorted lookup.

**Compared paths** · doc_values/numeric_body.rs:36–183 vs Lucene90DocValuesConsumer.java:402–565

**Commits** · `1a76005b5`, `0626c17f3`, `3e0114963`

- numeric_body.rs L36 (`crates/lucene-codecs/src/doc_values/numeric_body.rs#L36`) · M52085

<a id="pcodecs23-pc23_substring"></a>
## Pc23 substring

Extension computes maximum length and optionally sums byte lengths for caller budget before output. Records data extent, presence and negative length marker before substring metadata.

Java binary writer lacks extension. Refusal precedes body output.

**Compared paths** · doc_values/substring_body.rs:13–49 vs Lucene90DocValuesConsumer.java:631–688

**Commits** · `28f34c2c9`

- substring_body.rs L13 (`crates/lucene-codecs/src/doc_values/substring_body.rs#L13`) · M52086

<a id="pcodecs23-pc23_skip"></a>
## Pc23 skip

Write and reparse skip metadata. Dense equal run extends through doc 4999 then splits. Sparse set checks extrema, document and multiplicity. Binary request refused.

Neighbor numeric included. Selected skip properties asserted.

**Compared paths** · doc_values/tests.rs:10–110 vs Lucene90DocValuesConsumer.java:254–313

**Commits** · `0345d0e15`, `03b6c7c59`

- tests.rs L10 (`crates/lucene-codecs/src/doc_values/tests.rs#L10`) · M52087, M52088, M52089, M52090, M52091

<a id="pcodecs23-pc23_builder"></a>
## Pc23 builder

Numeric field defaults, dense fixture and independent little endian metadata body for table, fixed or variable width. Entry conversion invokes production parser.

Synthetic body permits malformed cases.

**Compared paths** · doc_values/tests.rs:113–220 vs Lucene90DocValuesProducer.java:349–366,388–420

**Commits** · `03b6c7c59`

- tests.rs L113 (`crates/lucene-codecs/src/doc_values/tests.rs#L113`) · M52092, M52093, M52094, M52095, M52096

