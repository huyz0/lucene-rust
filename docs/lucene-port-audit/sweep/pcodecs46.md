# IndexedDISI seeking, live documents, lowercase packing and LZ4 decoding

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs46-pc46_seek"></a>
## Pc46 seek

Enforce monotone doc, handle end, use offset and ordinal jump two blocks ahead or walk headers.

Signed count affects skip availability.

**Compared paths** · indexed_disi.rs:574–643 vs IndexedDISI.java:485–517

**Commits** · `f4c19e6b4`, `eb76a889c`

- indexed_disi.rs L574 (`crates/lucene-codecs/src/indexed_disi.rs#L574`) · M53861, M53862

<a id="pcodecs46-pc46_header"></a>
## Pc46 header

Decode high bits and count minus one, borrow sparse bytes up to 4095 docs or rank plus bitmap, use arithmetic gap for full block.

Borrowed rank avoids Java copy.

**Compared paths** · indexed_disi.rs:663–734 vs IndexedDISI.java:519–556,773–778

**Commits** · `f4c19e6b4`, `eb76a889c`

- indexed_disi.rs L663 (`crates/lucene-codecs/src/indexed_disi.rs#L663`) · M53863, M53864, M53865

<a id="pcodecs46-pc46_sparse"></a>
## Pc46 sparse

Reuse next known doc and repeated target result. Rewind two bytes and ordinal on overshoot.

Amortized monotone scans.

**Compared paths** · indexed_disi.rs:743–776 vs IndexedDISI.java:597–622

**Commits** · `f4c19e6b4`, `eb8db87a3`

- indexed_disi.rs L743 (`crates/lucene-codecs/src/indexed_disi.rs#L743`) · M53866

<a id="pcodecs46-pc46_dense"></a>
## Pc46 dense

At rank interval restore big endian rank and aligned little endian word. Add intervening popcounts then subtract shifted high bits.

Without rank cost follows skipped words.

**Compared paths** · indexed_disi.rs:788–856 vs IndexedDISI.java:694–716,835–857

**Commits** · `f4c19e6b4`, `eb76a889c`

- indexed_disi.rs L788 (`crates/lucene-codecs/src/indexed_disi.rs#L788`) · M53867, M53868

<a id="pcodecs46-pc46_rank"></a>
## Pc46 rank

Binary search sorted IDs. Convenience write disables rank versus Java default nine.

Production norms, vectors and doc values pass explicit power nine. Confirmed index_review.

**Compared paths** · indexed_disi.rs:862–882 vs IndexedDISI.java:171–173

**Commits** · `6a7cf62bb`, `b7f7e5fdc`

- indexed_disi.rs L862 (`crates/lucene-codecs/src/indexed_disi.rs#L862`) · M53869, M53870

<a id="pcodecs46-pc46_write"></a>
## Pc46 write

Validate sorted distinct IDs, partition by high bits, write shorts, bitmap or header only. Fill jump holes with next pointer and append sentinel. Omit two-entry table.

Slice input versus Java iterator.

**Compared paths** · indexed_disi.rs:907–1052 vs IndexedDISI.java:113–140,192–266

**Commits** · `b7f7e5fdc`, `eb76a889c`, `536939dfa`

- indexed_disi.rs L907 (`crates/lucene-codecs/src/indexed_disi.rs#L907`) · M53871, M53872

<a id="pcodecs46-pc46_create"></a>
## Pc46 create

Write cumulative population before aligned words as high then low byte.

Power nine spans eight words.

**Compared paths** · indexed_disi.rs:1067–1083 vs IndexedDISI.java:141–156

**Commits** · `eb76a889c`

- indexed_disi.rs L1067 (`crates/lucene-codecs/src/indexed_disi.rs#L1067`) · M53873

<a id="pcodecs46-pc46_liveview"></a>
## Pc46 liveview

Compare direct and generic Bits for every third deletion around word and batch boundaries, including empty. Check incorrect count.

View delegates bit reads and length.

**Compared paths** · live_docs/write_tests.rs:6–47 vs Lucene90LiveDocsFormat.java:164–217

**Commits** · `8ae63d3fc`, `eb19dcc11`

- write_tests.rs L6 (`crates/lucene-codecs/src/live_docs/write_tests.rs#L6`) · M53874, M53875, M53876, M53877

<a id="pcodecs46-pc46_livecases"></a>
## Pc46 livecases

Five live and two deleted examples, bit 129 cleared in third word and full last word at 64.

Cardinality and selected bits checked.

**Compared paths** · live_docs/write_tests.rs:50–96,143–151 vs Lucene90LiveDocsFormat.java:75–131

**Commits** · `8ae63d3fc`

- write_tests.rs L50 (`crates/lucene-codecs/src/live_docs/write_tests.rs#L50`) · M53878, M53879, M53880, M53883

<a id="pcodecs46-pc46_liveerrors"></a>
## Pc46 liveerrors

Reject wrong deletion count, handcrafted ghost bits and wrong segment ID.

Ghost fixture bypasses writer.

**Compared paths** · live_docs/write_tests.rs:99–138,154–164 vs Lucene90LiveDocsFormat.java:86–127,164–191

**Commits** · `8ae63d3fc`, `eb76a889c`

- write_tests.rs L99 (`crates/lucene-codecs/src/live_docs/write_tests.rs#L99`) · M53881, M53882, M53884

<a id="pcodecs46-pc46_liveread"></a>
## Pc46 liveread

Check base36 generation and segment, read words, validate padding and footer then compare deletion count.

Always retains dense bits.

**Compared paths** · live_docs.rs:47–103 vs Lucene90LiveDocsFormat.java:75–161

**Commits** · `85763bec2`, `eb76a889c`

- live_docs.rs L47 (`crates/lucene-codecs/src/live_docs.rs#L47`) · M53885

<a id="pcodecs46-pc46_livewrite"></a>
## Pc46 livewrite

Serialize words or mask 1024-bit all-live batches with cleared tail. Write footer then compare expected deletion count.

Rust buffers file, Java streams.

**Compared paths** · live_docs.rs:124–205 vs Lucene90LiveDocsFormat.java:164–217

**Commits** · `8ae63d3fc`, `eb19dcc11`

- live_docs.rs L124 (`crates/lucene-codecs/src/live_docs.rs#L124`) · M53886, M53887

<a id="pcodecs46-pc46_contract"></a>
## Pc46 contract

Fixed bits, segment state and new deletion count. Directory and generation travel in state.

Signature only.

**Compared paths** · live_docs_writer.rs:32–37 vs LiveDocsFormat.java writeLiveDocs

**Commits** · `779459ea3`

- live_docs_writer.rs L32 (`crates/lucene-codecs/src/live_docs_writer.rs#L32`) · M53888

<a id="pcodecs46-pc46_ascii"></a>
## Pc46 ascii

Reject short or exception-heavy data, count 255-byte bridges, fold plus-one values into six bits, redistribute tail pairs. Write exception deltas and originals.

Fresh packing temporary.

**Compared paths** · lowercase_ascii.rs:13–81 vs LowercaseAsciiCompression.java:40–120

**Commits** · `51941ce4b`, `ebc1194db`

- lowercase_ascii.rs L13 (`crates/lucene-codecs/src/lowercase_ascii.rs#L13`) · M53889, M53890

<a id="pcodecs46-pc46_asciitest"></a>
## Pc46 asciitest

Check 16 letters into 13 bytes, threshold and long gaps including 0xff.

Same-port decoder.

**Compared paths** · lowercase_ascii.rs:88–121 vs LowercaseAsciiCompression.java:40–151

**Commits** · `51941ce4b`

- lowercase_ascii.rs L88 (`crates/lucene-codecs/src/lowercase_ascii.rs#L88`) · M53891, M53892

<a id="pcodecs46-pc46_length"></a>
## Pc46 length

Valid literal extension, all-continuation EOF and helper overflow near usize maximum.

Synthetic counter start.

**Compared paths** · lz4/tests.rs:18–39 vs LZ4.java:87–132

**Commits** · `eb76a889c`

- tests.rs L18 (`crates/lucene-codecs/src/lz4/tests.rs#L18`) · M53893

<a id="pcodecs46-pc46_differential"></a>
## Pc46 differential

Seeded mixed word and byte corpus with dictionaries. Compare successful output, consumed position and original. Compare truncations and four masks per byte by success status.

Zero skipped in paired corpus. Error kinds and consumption not compared.

**Compared paths** · lz4/tests.rs:43–167 vs LZ4.java:87–147

**Commits** · `63cdc241e`, `03b6c7c59`

- tests.rs L43 (`crates/lucene-codecs/src/lz4/tests.rs#L43`) · M53894, M53895, M53896

<a id="pcodecs46-pc46_short"></a>
## Pc46 short

Generate distances 1 through 40 and lengths 4 through 18, independently expand bytewise, compare both decoders.

Bounded short matrix.

**Compared paths** · lz4/tests.rs:170–212 vs LZ4.java:113–147

**Commits** · `63cdc241e`

- tests.rs L170 (`crates/lucene-codecs/src/lz4/tests.rs#L170`) · M53897

<a id="pcodecs46-pc46_simple"></a>
## Pc46 simple

Literal abc, overlap distance one, extended literals and match, preset hello from before output offset.

Handmade tokens.

**Compared paths** · lz4/tests.rs:215–268,291–304 vs LZ4.java:87–147

**Commits** · `1493548fd`

- tests.rs L215 (`crates/lucene-codecs/src/lz4/tests.rs#L215`) · M53898, M53899, M53900, M53901, M53904

<a id="pcodecs46-pc46_errors"></a>
## Pc46 errors

Reject zero and out-of-buffer distance, truncated literals and undersized output.

Checks failure only.

**Compared paths** · lz4/tests.rs:271–288,307–320 vs LZ4.java:87–132

**Commits** · `1493548fd`, `eb76a889c`

- tests.rs L271 (`crates/lucene-codecs/src/lz4/tests.rs#L271`) · M53902, M53903, M53905, M53906

<a id="pcodecs46-pc46_period"></a>
## Pc46 period

Compare periods through length plus two to scalar expansion, explicit abc repetition and mismatches across word boundaries.

Selected lengths through 300.

**Compared paths** · lz4.rs:325–338,503–533 vs LZ4.java:75–79,133–147

**Commits** · `56efe64f5`

- tests.rs L325 (`crates/lucene-codecs/src/lz4/tests.rs#L325`) · M53907, M53918, M53919

<a id="pcodecs46-pc46_small"></a>
## Pc46 small

Compare decoded bytes and end for empty, singleton and lengths nine and ten.

Roundtrip alone does not prove match emission.

**Compared paths** · lz4/tests.rs:340–379 vs LZ4.java:87–147,520–580

**Commits** · `b373bb614`

- tests.rs L340 (`crates/lucene-codecs/src/lz4/tests.rs#L340`) · M53908, M53909, M53910, M53911, M53912

<a id="pcodecs46-pc46_patterns"></a>
## Pc46 patterns

Require repeated sentence compressed below quarter. Also roundtrip pseudorandom bytes and repeated quadruplets near start and end.

Last pattern lies inside reserved literal tail.

**Compared paths** · lz4/tests.rs:382–435 vs LZ4.java:520–580

**Commits** · `b373bb614`

- tests.rs L382 (`crates/lucene-codecs/src/lz4/tests.rs#L382`) · M53913, M53914, M53915, M53916

<a id="pcodecs46-pc46_extensions"></a>
## Pc46 extensions

600 random bytes then 600 repeated. Parse first literal nibble and require two continuation bytes and at least 525 literal bytes.

Match extension not parsed independently.

**Compared paths** · lz4/tests.rs:438–500 vs LZ4.java:151–177

**Commits** · `b373bb614`, `eb76a889c`

- tests.rs L438 (`crates/lucene-codecs/src/lz4/tests.rs#L438`) · M53917

<a id="pcodecs46-pc46_fast"></a>
## Pc46 fast

Compare dictionary size gain to standalone, reuse fast table across forty inputs and switch from 1000 to 200000 bytes.

No hash size assertion.

**Compared paths** · lz4/tests.rs:536–603 vs LZ4.java:350–380,520–580

**Commits** · `56efe64f5`

- tests.rs L536 (`crates/lucene-codecs/src/lz4/tests.rs#L536`) · M53920, M53921, M53922

<a id="pcodecs46-pc46_high"></a>
## Pc46 high

Compare high compression length to fast on HOOK corpus and verify reuse across alternating sizes plus dictionary roundtrip.

One corpus cannot establish universal dominance.

**Compared paths** · lz4/tests.rs:606–672 vs LZ4.java:451–509

**Commits** · `56efe64f5`, `37f8609e2`

- tests.rs L606 (`crates/lucene-codecs/src/lz4/tests.rs#L606`) · M53923, M53924, M53925

<a id="pcodecs46-pc46_zero"></a>
## Pc46 zero

Zero byte token and zero destination return zero.

No consumed position assertion.

**Compared paths** · lz4/tests.rs:675–683 vs LZ4.java:87–112

**Commits** · `1493548fd`

- tests.rs L675 (`crates/lucene-codecs/src/lz4/tests.rs#L675`) · M53926

<a id="pcodecs46-pc46_medium"></a>
## Pc46 medium

Use dictionary and partial requests around lengths 19 through 65. Compare exact end, cursor and destination including tail for hand-selected and 512 seeded sequences.

Oracle shares copy_match fallback.

**Compared paths** · lz4/tests.rs:686–766 vs LZ4.java:113–147

**Commits** · `be398bd6d`

- tests.rs L686 (`crates/lucene-codecs/src/lz4/tests.rs#L686`) · M53927, M53928, M53929, M53930

<a id="pcodecs46-pc46_slice"></a>
## Pc46 slice

Check requested end, decode from remaining slice, commit input offset only on success. Fixed arrays stage literal and self copies.

Decoder may satisfy a partial request by finishing a run.

**Compared paths** · lz4.rs:79–130 vs LZ4.java:87–147

**Commits** · `63cdc241e`

- lz4.rs L79 (`crates/lucene-codecs/src/lz4.rs#L79`) · M53931, M53932, M53933

<a id="pcodecs46-pc46_extension"></a>
## Pc46 extension

Read continuation bytes until below 255 with checked addition in both input forms.

Rust rejects counter overflow.

**Compared paths** · lz4.rs:136–147,389–401 vs LZ4.java:94–104,123–132

**Commits** · `63cdc241e`, `eb76a889c`

- lz4.rs L136 (`crates/lucene-codecs/src/lz4.rs#L136`) · M53934, M53938

<a id="pcodecs46-pc46_decode"></a>
## Pc46 decode

Delegate common sequences under input and output margins then handle literals and checked distance. Use wide moves only with room and suitable period. Medium distances 16 through 31 tile first and last 16 bytes.

Logical advance uses actual length. Small and boundary cases revert to exact copy.

**Compared paths** · lz4.rs:159–262 vs LZ4.java:87–147

**Commits** · `63cdc241e`, `be398bd6d`, `ce530a8ef`

- lz4.rs L159 (`crates/lucene-codecs/src/lz4.rs#L159`) · M53935

<a id="pcodecs46-pc46_overlap"></a>
## Pc46 overlap

Use direct copy for disjoint ranges, fill for period one and double available prefix for overlapping repeats.

Linear bytes with fewer dependent copy steps than Java scalar overlap. Confirmed conjunction.

**Compared paths** · lz4.rs:284–303 vs LZ4.java:133–147

**Commits** · `56efe64f5`

- lz4.rs L284 (`crates/lucene-codecs/src/lz4.rs#L284`) · M53936

<a id="pcodecs46-pc46_generic"></a>
## Pc46 generic

Read token even for zero request. Decode literals, stop after complete run or read little endian offset and extended length. Validate space and expand match.

Invalid offset check order differs for truncated extensions.

**Compared paths** · lz4.rs:310–381 vs LZ4.java:87–147

**Commits** · `1493548fd`, `56efe64f5`

- lz4.rs L310 (`crates/lucene-codecs/src/lz4.rs#L310`) · M53937

<a id="pcodecs46-pc46_hash"></a>
## Pc46 hash

Load native endian four bytes then wrapping multiplication by 0x9E3779B1 and logical shift.

Matches Java signed constant at bit level.

**Compared paths** · lz4.rs:414–432 vs LZ4.java:62–73

**Commits** · `b373bb614`, `56efe64f5`

- lz4.rs L414 (`crates/lucene-codecs/src/lz4.rs#L414`) · M53939, M53940

