# Postings decoding, positions and highlighting

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs60-pc60_lazy_start"></a>
## Pc60 lazy start

Set flags, level boundaries, pending state, scratch and position origins. Legacy trailing-skip generations start deltas at zero. Others start at minus one.

Position tracking starts separately before movement. Block arrays occupy space even for short terms.

**Compared paths** · postings.rs:1400–1473 ↔ Lucene104PostingsReader.java:412–457,502–572

**Commits** · `082f85bf1`, `327e42f53`, `eb76a889c`, `dbcd259e9`

- postings.rs L1400 (`crates/lucene-codecs/src/postings.rs#L1400`) · M54965

<a id="pcodecs60-pc60_pos_input"></a>
## Pc60 pos input

Expose bytes and format. Open validates header and footer structure. Validated relies on prior validation.

Trusted shortcut defaults on header detection failure. W0265 addresses expected lengths.

**Compared paths** · postings.rs:1516–1540,810–820 ↔ Lucene104PostingsReader.java:140–149

**Commits** · `e6a1b00fd`, `4cc060492`, `ee9ad583c`, `08765a319`

- postings.rs L1516 (`crates/lucene-codecs/src/postings.rs#L1516`) · M54966, M54967, M54968, M54969

<a id="pcodecs60-pc60_pay_input"></a>
## Pc60 pay input

Open checks payload file structure. Validated wraps a borrowed slice. Position input selects the generation.

Public methods assume compatible inputs.

**Compared paths** · postings.rs:1554–1563,810–820 ↔ Lucene104PostingsReader.java:151–161

**Commits** · `e6a1b00fd`, `4cc060492`, `ee9ad583c`

- postings.rs L1554 (`crates/lucene-codecs/src/postings.rs#L1554`) · M54970, M54971

<a id="pcodecs60-pc60_streams"></a>
## Pc60 streams

Reset reusable columns, read packed positions, optional payload and offset blocks, then decode inline variable-length data. Term count determines block split.

Space grows with occurrences and payload bytes. Temporary payload lengths are allocated per full block. Java refills block arrays.

**Compared paths** · postings.rs:1585–1768 ↔ Lucene104PostingsReader.java:1178–1262

**Commits** · `e6a1b00fd`, `a8979055d`, `4e5d6dbe3`, `ee9ad583c`

- postings.rs L1585 (`crates/lucene-codecs/src/postings.rs#L1585`) · M54972, M54973

<a id="pcodecs60-pc60_pfor"></a>
## Pc60 pfor

Dispatch one PFor block. Forward 256 decoded words for Lucene104 or narrow 128 legacy words in order.

Fixed block scratch. Caller determines retention.

**Compared paths** · postings.rs:1773–1784 ↔ Lucene104PostingsReader.java:1253–1262, Lucene103PostingsReader.java:1247–1256

**Commits** · `ee9ad583c`

- postings.rs L1773 (`crates/lucene-codecs/src/postings.rs#L1773`) · M54974

<a id="pcodecs60-pc60_positions_flat"></a>
## Pc60 positions flat

Build a second flat vector by accumulating deltas per document. Check total consumption.

Removes per-document allocations. Intermediates still include extras. Final u32 length check follows materialization.

**Compared paths** · postings.rs:1803–1870 ↔ Lucene104PostingsReader.java:1295–1319

**Commits** · `a8979055d`, `eb76a889c`, `7b4f189ad`

- postings.rs L1803 (`crates/lucene-codecs/src/postings.rs#L1803`) · M54975

<a id="pcodecs60-pc60_sink"></a>
## Pc60 sink

PositionsOnly records starts and positions. FullOccurrences records starts and owned values including copied payload bytes.

Java can request offsets independently and expose a reusable payload reference.

**Compared paths** · postings.rs:1884–1949 ↔ Lucene104PostingsReader.java:423–426,1279–1319,1324–1345

**Commits** · `eb76a889c`

- postings.rs L1892 (`crates/lucene-codecs/src/postings.rs#L1892`) · M54976, M54977, M54978, M54979, M54980, M54981

<a id="pcodecs60-pc60_sink_cursor"></a>
## Pc60 sink cursor

Open each slot once including empty ranges. Reset position and start offset per document and accumulate with Java integer wrapping.

Linear in slots plus visited occurrences with constant cursor state.

**Compared paths** · postings.rs:1972–2049 ↔ Lucene104PostingsReader.java:1265–1292,1300–1319

**Commits** · `eb76a889c`

- postings.rs L1972 (`crates/lucene-codecs/src/postings.rs#L1972`) · M54982, M54983, M54984, M54985

<a id="pcodecs60-pc60_ranges"></a>
## Pc60 ranges

Compute ranges in one pass over physical frequencies, rejecting negatives and inconsistent totals. Invalid ranges contribute empty slots. Validate unselected suffixes.

O(df plus requests) time and O(requests) ranges. EX581 covers physical versus live indexing.

**Compared paths** · postings.rs:2072–2144 ↔ Lucene104PostingsReader.java:1133–1175,1265–1276

**Commits** · `eb76a889c`

- postings.rs L2072 (`crates/lucene-codecs/src/postings.rs#L2072`) · M54986, M54987

<a id="pcodecs60-pc60_skip_position"></a>
## Pc60 skip position

Skip a packed position block and indexed payload lengths, payload bytes and two offset blocks.

Batch helper tracks the payload stream even for positions only. Java skips extra blocks only with an active pay input.

**Compared paths** · postings.rs:2155–2176 ↔ Lucene104PostingsReader.java:1149–1168

**Commits** · `eb76a889c`

- postings.rs L2155 (`crates/lucene-codecs/src/postings.rs#L2155`) · M54988

<a id="pcodecs60-pc60_scratch"></a>
## Pc60 scratch

Initialize reusable decoder, integer arrays and payload storage. Check payload slice bounds and end addition.

Four arrays occupy 4 KiB before payloads and decoder state. Java conditionally allocates arrays.

**Compared paths** · postings.rs:2222–2253 ↔ Lucene104PostingsReader.java:455–489,1279–1286

**Commits** · `eb76a889c`, `2e2170b21`

- postings.rs L2222 (`crates/lucene-codecs/src/postings.rs#L2222`) · M54989, M54990, M54991

<a id="pcodecs60-pc60_position_full"></a>
## Pc60 position full

Read position deltas then decompress or skip payload lengths, bytes and offsets according to field and caller flags.

Clearing and resizing initializes requested payload bytes before copying. Java overwrites the active prefix. Compiled memory traffic unmeasured.

**Compared paths** · postings.rs:2259–2300 ↔ Lucene104PostingsReader.java:1220–1262

**Commits** · `eb76a889c`

- postings.rs L2259 (`crates/lucene-codecs/src/postings.rs#L2259`) · M54992

<a id="pcodecs60-pc60_position_tail"></a>
## Pc60 position tail

Handle changing payload and offset lengths with the low flag bit and unsigned shifts. Read requested payloads or skip bytes.

Rust positions-only avoids copying inline payloads that Java reads on a payload field.

**Compared paths** · postings.rs:2308–2367 ↔ Lucene104PostingsReader.java:1178–1218

**Commits** · `eb76a889c`

- postings.rs L2308 (`crates/lucene-codecs/src/postings.rs#L2308`) · M54993

<a id="pcodecs60-pc60_tail_fp"></a>
## Pc60 tail fp

Use position start for a short term, no tail pointer for one full block, and start plus offset for longer terms.

Legacy helper parameterizes block size. Pointer arithmetic wraps as in Java.

**Compared paths** · postings.rs:2381–2397 ↔ Lucene104PostingsReader.java:542–548

**Commits** · `eb76a889c`, `dbcd259e9`

- postings.rs L2381 (`crates/lucene-codecs/src/postings.rs#L2381`) · M54994, M54995

<a id="pcodecs60-pc60_doc_walk"></a>
## Pc60 doc walk

Seek to saved origin, skip preceding occurrence blocks within the document block, sum in-block payload lengths and emit one document. Guard repeated tail entry and implausible counts.

Position skip distance depends on earlier frequencies in the block. Fresh lookups discard progress.

**Compared paths** · postings.rs:2415–2590 ↔ Lucene104PostingsReader.java:1133–1175,1253–1319

**Commits** · `eb76a889c`, `2e2170b21`

- postings.rs L2415 (`crates/lucene-codecs/src/postings.rs#L2415`) · M54996

<a id="pcodecs60-pc60_selected_walk"></a>
## Pc60 selected walk

Validate all frequencies, skip packed blocks preceding requested ranges, decode intersecting blocks and stop after the last wanted slot.

Avoids materializing unused positions. Late sparse selection still traverses previous headers.

**Compared paths** · postings.rs:2622–2787 ↔ Lucene104PostingsReader.java:1133–1175,1253–1319

**Commits** · `e33494493`, `eb76a889c`

- postings.rs L2622 (`crates/lucene-codecs/src/postings.rs#L2622`) · M54997

<a id="pcodecs60-pc60_selected_positions"></a>
## Pc60 selected positions

Lucene104 streams selected positions into a flat result. Older generations decode every delta then accumulate requested ranges.

EX526 covers sparse legacy selection. Final u32 limit concerns selected output length.

**Compared paths** · postings.rs:2808–2866 ↔ Lucene104PostingsReader.java:1253–1262, Lucene103PostingsReader.java:1247–1256

**Commits** · `e33494493`, `eb76a889c`, `ee9ad583c`, `7b4f189ad`

- postings.rs L2808 (`crates/lucene-codecs/src/postings.rs#L2808`) · M54998

<a id="pcodecs60-pc60_selected_occurrences"></a>
## Pc60 selected occurrences

Lucene104 streams selected occurrences with extras. Legacy route decodes all document groups, flattens values then clones selected slices.

Legacy cost scales with all occurrences. Selected payloads incur another copy.

**Compared paths** · postings.rs:2885–2940 ↔ Lucene104PostingsReader.java:1279–1319, Lucene103PostingsReader.java:1289–1314

**Commits** · `eb76a889c`, `ee9ad583c`, `7b4f189ad`

- postings.rs L2885 (`crates/lucene-codecs/src/postings.rs#L2885`) · M54999

<a id="pcodecs60-pc60_one_doc"></a>
## Pc60 one doc

Advance a position-tracking Lucene104 cursor and decode one document. Legacy fallback reads all postings, searches for the target and decodes all occurrences on a hit.

Initial and exhausted sentinels can pass the equality check without a position origin. FieldTerms handles singletons.

**Compared paths** · postings.rs:2966–3050, blocktree.rs:3574–3617 ↔ Lucene104PostingsReader.java:926–969,1133–1175, FieldOffsetStrategy.java:162–176

**Commits** · `eb76a889c`, `7867edc49`, `ee9ad583c`, `2e2170b21`

- postings.rs L2966 (`crates/lucene-codecs/src/postings.rs#L2966`) · M55000

<a id="pcodecs60-pc60_nested_positions"></a>
## Pc60 nested positions

Reconstruct per-document groups from columns with checked payload slicing, wrapped position and offset deltas and final total validation. Copy payloads into occurrences.

All columns plus one vector per document. EX352 covers the binary positions-only adapter.

**Compared paths** · postings.rs:3076–3188 ↔ Lucene104PostingsReader.java:1178–1262,1279–1345

**Commits** · `e6a1b00fd`, `a8979055d`, `eb76a889c`

- postings.rs L3076 (`crates/lucene-codecs/src/postings.rs#L3076`) · M55001

<a id="pcodecs60-pc60_flat_occurrences"></a>
## Pc60 flat occurrences

Reuse destination arrays, convert deltas to absolute values in place and track document and payload boundaries in usize. Expose borrowed slices.

Avoids per-document allocations and separate payload copies in merge representation. Capacity scales with largest materialized data.

**Compared paths** · postings.rs:3226–3417 ↔ Lucene104PostingsReader.java:1279–1345

**Commits** · `41e554d19`, `4e5d6dbe3`

- postings.rs L3226 (`crates/lucene-codecs/src/postings.rs#L3226`) · M55002, M55003, M55004

<a id="pcodecs60-pc60_v15"></a>
## Pc60 v15

Use a signed short for small nonnegative values. A high flag bit triggers a variable integer extension shifted by 15.

Same constant-size fast case for block deltas and lengths.

**Compared paths** · postings.rs:3424–3443 ↔ Lucene104PostingsReader.java:1414–1435

**Commits** · `e6a1b00fd`

- postings.rs L3424 (`crates/lucene-codecs/src/postings.rs#L3424`) · M55005, M55006

<a id="pcodecs60-pc60_level1"></a>
## Pc60 level1

Read span document and byte deltas, borrow impact data and parse position skip fields. Check the short skip boundary.

Valid wire agrees. Rust enforces an inner end check that Java asserts. Outer document end uses wrapping addition.

**Compared paths** · postings.rs:3520–3579 ↔ Lucene104PostingsReader.java:676–715

**Commits** · `327e42f53`, `bfc0af08a`, `eb76a889c`

- postings.rs L3520 (`crates/lucene-codecs/src/postings.rs#L3520`) · M55007

<a id="pcodecs60-pc60_position_skip"></a>
## Pc60 position skip

Read position and pay pointer deltas and unsigned occurrence offset. Advance saved pointers with wrapping arithmetic.

Payload byte offset is consumed and discarded. Walks derive the offset from decoded lengths instead.

**Compared paths** · postings.rs:3601–3614,4682–4686 ↔ Lucene104PostingsReader.java:703–715,791–819

**Commits** · `327e42f53`, `eb76a889c`

- postings.rs L3601 (`crates/lucene-codecs/src/postings.rs#L3601`) · M55008, M55036

<a id="pcodecs60-pc60_level0"></a>
## Pc60 level0

Recover block endpoints from variable lengths. Slice requested impact bytes, parse requested position fields or seek past them, then check the body start.

A header suffices for shallow skipping. Reading the body is separate.

**Compared paths** · postings.rs:3665–3759 ↔ Lucene104PostingsReader.java:740–765,820–873

**Commits** · `e6a1b00fd`, `082f85bf1`, `ac2e7b970`, `eb76a889c`, `7867edc49`

- postings.rs L3665 (`crates/lucene-codecs/src/postings.rs#L3665`) · M55009

<a id="pcodecs60-pc60_block_scratch"></a>
## Pc60 block scratch

Allocate reusable scratch for packed deltas, bitset words and ranks. Zero at construction.

Fixed size per cursor. Java reuses its document buffer for cumulative word populations.

**Compared paths** · postings.rs:3786–3793 ↔ Lucene104PostingsReader.java:295–313,593–632

**Commits** · `9a5141ee1`, `7867edc49`

- postings.rs L3786 (`crates/lucene-codecs/src/postings.rs#L3786`) · M55010

<a id="pcodecs60-pc60_counter"></a>
## Pc60 counter

Test-support thread-local cell records full-block decode entries with wrapping arithmetic and exposes reset and count.

Instrumentation only. Counts attempts before validation and excludes tails, skips and work on other threads. Java reference identifies the measured operation.

**Compared paths** · postings.rs:3814–3824,4042–4043 ↔ Lucene104PostingsReader.java:593–633

**Commits** · `e58b3636b`, `eb76a889c`

- postings.rs L3814 (`crates/lucene-codecs/src/postings.rs#L3814`) · M55011, M55012, M55013

<a id="pcodecs60-pc60_errors"></a>
## Pc60 errors

Report position overrun and map codec corruption text into store errors.

Failure reporting rather than an independent decode algorithm. Different exception conventions.

**Compared paths** · postings.rs:3831–3837 ↔ Lucene104PostingsReader.java:1253–1262,1295–1319

**Commits** · `7aa95ff72`, `eb76a889c`

- postings.rs L3831 (`crates/lucene-codecs/src/postings.rs#L3831`) · M55014, M55015

<a id="pcodecs60-pc60_lengths"></a>
## Pc60 lengths

Check negative lengths and counts, offset addition and final u32 stream offsets. Divide occurrence count into blocks and remainder.

Count conversion checks platform width. Byte lengths cast after sign checks. Java uses long totals and int block indices.

**Compared paths** · postings.rs:3849–3918 ↔ Lucene104PostingsReader.java:324,542–548,1178–1184

**Commits** · `eb76a889c`, `7b4f189ad`, `428ef2e67`

- postings.rs L3849 (`crates/lucene-codecs/src/postings.rs#L3849`) · M55016, M55017, M55018, M55019, M55020

<a id="pcodecs60-pc60_boundaries"></a>
## Pc60 boundaries

Compare actual and declared file positions. Move error formatting off the normal path.

Only traversed boundaries can be checked. Skipped interiors are outside the check.

**Compared paths** · postings.rs:3937–3952 ↔ Lucene104PostingsReader.java:698–714,836–858

**Commits** · `eb76a889c`, `7867edc49`

- postings.rs L3937 (`crates/lucene-codecs/src/postings.rs#L3937`) · M55021, M55022

<a id="pcodecs60-pc60_live_block"></a>
## Pc60 live block

Retain boxed scratch and arrays, decode a sealed block then partition at the requested lower bound and append pairs.

Real-time pending postings extension. Work covers the whole block even when the returned suffix is short. Java anchors compare the decoding primitive.

**Compared paths** · postings.rs:3962–4004, index_writer/pending_postings/live.rs:160–177 ↔ Lucene104PostingsReader.java:593–634,926–953

**Commits** · `7b249a977`

- postings.rs L3962 (`crates/lucene-codecs/src/postings.rs#L3962`) · M55023, M55024

<a id="pcodecs60-pc60_tail"></a>
## Pc60 tail

Read GroupVInts, extract frequency flags with unsigned shifts, consume exceptional frequencies only on request and prefix-sum document deltas.

Separate Rust frequency passes versus Java fused flag and exception handling. At most 255 entries. Legacy Lucene90 has another tail reader.

**Compared paths** · postings.rs:4189–4250 ↔ Lucene104PostingsReader.java:640–665, PostingsUtil.java:31–52

**Commits** · `620d7c108`, `e6a1b00fd`, `eb76a889c`, `956084f52`

- postings.rs L4189 (`crates/lucene-codecs/src/postings.rs#L4189`) · M55026

<a id="pcodecs60-pc60_singleton"></a>
## Pc60 singleton

Use the pulsed document ID and total frequency as a single posting. Reject missing singleton state.

Eager output allocates two single-element vectors. Java fills existing buffers. Block impact lists are empty.

**Compared paths** · postings.rs:4257–4270 ↔ Lucene104PostingsReader.java:640–649

**Commits** · `620d7c108`, `f89f2fe76`

- postings.rs L4257 (`crates/lucene-codecs/src/postings.rs#L4257`) · M55027

<a id="pcodecs60-pc60_eager_cursor"></a>
## Pc60 eager cursor

Track initial, positioned and exhausted states over borrowed arrays. Increment for next and binary-search the remaining suffix for advance.

O(1) next and logarithmic seek after full materialization. The normal lazy cursor can skip undecoded blocks.

**Compared paths** · postings.rs:4326–4360,4393–4425 ↔ Lucene104PostingsReader.java:579–592,900–969

**Commits** · `18247f259`, `eb76a889c`

- postings.rs L4326 (`crates/lucene-codecs/src/postings.rs#L4326`) · M55028, M55029, M55030, M55033, M55034

<a id="pcodecs60-pc60_eager_impacts"></a>
## Pc60 eager impacts

Binary-search each column of block endpoints and return borrowed impact slices.

Empty slices represent unavailable levels. Java synthesizes fallback bounds in its impacts view. Consumers need their own fallback.

**Compared paths** · postings.rs:4370–4389,596–602 ↔ Lucene104PostingsReader.java:1353–1405

**Commits** · `f89f2fe76`

- postings.rs L4370 (`crates/lucene-codecs/src/postings.rs#L4370`) · M55031, M55032

<a id="pcodecs60-pc60_or_bits"></a>
## Pc60 or bits

Clip the source interval, mask partial edge words and OR each nonzero word into one or two destination words using Euclidean shifts.

Linear in overlapping words. Negative relative origins can still contribute a high fragment to the first destination word.

**Compared paths** · postings.rs:4430–4465 ↔ Lucene104PostingsReader.java:971–1028

**Commits** · `7aa95ff72`

- postings.rs L4430 (`crates/lucene-codecs/src/postings.rs#L4430`) · M55035

<a id="pcodecs60-pc60_geq"></a>
## Pc60 geq

Search ascending block contents with a linear lower-bound scan using compile-time AVX2 when available and scalar fallback otherwise.

Current in-block fast advance also has a separate find_next_geq_v1 path. The eager cursor still binary-searches.

**Compared paths** · postings.rs:4722–4726, util/simd.rs:85–95 ↔ Lucene104PostingsReader.java:926–942

**Commits** · `70e05335e`, `7867edc49`

- postings.rs L4722 (`crates/lucene-codecs/src/postings.rs#L4722`) · M55037

<a id="pcodecs60-pc60_lazy_doc"></a>
## Pc60 lazy doc

Return the lazy cursor document ID directly without advancing or decoding.

Initial minus one and exhausted maximum integer are states, not valid matches.

**Compared paths** · postings.rs:4749–4751 ↔ Lucene104PostingsReader.java:579–581

**Commits** · `082f85bf1`

- postings.rs L4749 (`crates/lucene-codecs/src/postings.rs#L4749`) · M55038

