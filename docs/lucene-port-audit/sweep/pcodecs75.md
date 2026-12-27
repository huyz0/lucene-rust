# SimpleText utilities, stored-field header pooling and decoder fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs75-pc75_56142"></a>
## Pc75 56142

Check signs, extrema, overflow and non-ASCII integers. Long permits plus.

Arabic-Indic one is accepted by Java Character.digit.

**Compared paths** · simpletext/tests.rs:231–273 vs ArrayUtil.java:66–106

**Commits** · `a907c09a4`

- tests.rs L231 (`crates/lucene-codecs/src/simpletext/tests.rs#L231`) · M56142, M56143

<a id="pcodecs75-pc75_56144"></a>
## Pc75 56144

Verify nested feature flags, index options, names and pointer bounds.

EOF is addressable but unreadable.

**Compared paths** · simpletext/tests.rs:278–303 vs PostingsEnum.java:33–99

**Commits** · `a907c09a4`

- tests.rs L278 (`crates/lucene-codecs/src/simpletext/tests.rs#L278`) · M56144

<a id="pcodecs75-pc75_56145"></a>
## Pc75 56145

Reject inconsistent positions, offsets and payload shapes. Empty terms emit no field.

Flat Rust input needs checks implicit in Java iterators.

**Compared paths** · simpletext/tests.rs:308–356 vs SimpleTextFieldsWriter.java:75–220

**Commits** · `a907c09a4`

- tests.rs L308 (`crates/lucene-codecs/src/simpletext/tests.rs#L308`) · M56145, M56146

<a id="pcodecs75-pc75_56147"></a>
## Pc75 56147

Exercise term cache identity, aggregate statistics, seeks, positions, payloads and exhaustion.

Small self-roundtrip only.

**Compared paths** · simpletext/tests.rs:361–431 vs SimpleTextFieldsReader.java:139–270

**Commits** · `a907c09a4`

- tests.rs L361 (`crates/lucene-codecs/src/simpletext/tests.rs#L361`) · M56147

<a id="pcodecs75-pc75_56148"></a>
## Pc75 56148

Compare dummy slow impacts and two skip levels with frequency and positional flags.

Advance to 115 after shallow 200 violates Java positioning contract.

**Compared paths** · simpletext/tests.rs:434–485 vs ImpactsSource.java:30–46

**Commits** · `a907c09a4`

- tests.rs L434 (`crates/lucene-codecs/src/simpletext/tests.rs#L434`) · M56148

<a id="pcodecs75-pc75_56149"></a>
## Pc75 56149

Check empty terms and UTF-16 order with supplementary and replacement characters.

Correctly distinguishes byte ordering. No Unicode term data.

**Compared paths** · simpletext/tests.rs:488–511 vs SimpleTextFieldsReader.java:94–112

**Commits** · `a907c09a4`

- tests.rs L488 (`crates/lucene-codecs/src/simpletext/tests.rs#L488`) · M56149, M56150

<a id="pcodecs75-pc75_56151"></a>
## Pc75 56151

Separate missing footer, dictionary failures and deferred position errors.

Negative frequency tested at two term boundaries. Zero mentioned but absent.

**Compared paths** · simpletext/tests.rs:514–561 vs SimpleTextFieldsReader.java:666–749

**Commits** · `a907c09a4`

- tests.rs L514 (`crates/lucene-codecs/src/simpletext/tests.rs#L514`) · M56151, M56152

<a id="pcodecs75-pc75_56153"></a>
## Pc75 56153

Reseal mutated skip lists, drive shallow and full advances and check footer, missing list and pointer failures.

Error substrings may match at multiple stages.

**Compared paths** · simpletext/tests.rs:567–648 vs SimpleTextSkipReader.java:91–165

**Commits** · `a907c09a4`

- tests.rs L567 (`crates/lucene-codecs/src/simpletext/tests.rs#L567`) · M56153, M56154, M56155, M56156

<a id="pcodecs75-pc75_56157"></a>
## Pc75 56157

Index first slot and overwrite duplicate values while preserving encounter order.

Extra key copy in hash index until conversion.

**Compared paths** · simpletext/util.rs:25–42 vs SimpleTextSegmentInfoFormat.java:100–162

**Commits** · `a907c09a4`, `722d95992`, `dec2598cf`, `b8122d02d`

- util.rs L25 (`crates/lucene-codecs/src/simpletext/util.rs#L25`) · M56157, M56158

<a id="pcodecs75-pc75_56159"></a>
## Pc75 56159

Escape newline and backslash, clear reusable scratch and decode bytewise with bounds checks.

Linear work and EOF on incomplete escape.

**Compared paths** · simpletext/util.rs:55–98 vs SimpleTextUtil.java:35–70

**Commits** · `a907c09a4`, `722d95992`, `dec2598cf`, `b8122d02d`

- util.rs L55 (`crates/lucene-codecs/src/simpletext/util.rs#L55`) · M56159, M56160, M56161, M56162

<a id="pcodecs75-pc75_56163"></a>
## Pc75 56163

Render twenty decimal digits, hash covered bytes and require matching footer and EOF.

Rehashes range instead of accessing stream CRC.

**Compared paths** · simpletext/util.rs:101–146 vs SimpleTextUtil.java:72–103

**Commits** · `a907c09a4`, `722d95992`, `dec2598cf`, `b8122d02d`

- util.rs L101 (`crates/lucene-codecs/src/simpletext/util.rs#L101`) · M56163, M56164, M56165

<a id="pcodecs75-pc75_56166"></a>
## Pc75 56166

Scan logical lines to fixed footer boundary, then verify checksum.

Extra CRC pass. Scratch grows with longest line.

**Compared paths** · simpletext/util.rs:157–175 vs SimpleTextDocValuesReader.java:923–945

**Commits** · `a907c09a4`, `722d95992`, `dec2598cf`, `b8122d02d`

- util.rs L157 (`crates/lucene-codecs/src/simpletext/util.rs#L157`) · M56166

<a id="pcodecs75-pc75_56167"></a>
## Pc75 56167

Join hex parts, require brackets on inverse and drop trailing empty tokens. Narrow parsed integers to bytes.

Formatted strings coexist. Decoder collects borrowed slices.

**Compared paths** · simpletext/util.rs:179–218 vs SimpleTextUtil.java:105–125

**Commits** · `a907c09a4`, `722d95992`, `dec2598cf`, `b8122d02d`

- util.rs L179 (`crates/lucene-codecs/src/simpletext/util.rs#L179`) · M56167, M56168

<a id="pcodecs75-pc75_56169"></a>
## Pc75 56169

Checked negative accumulation handles signed minimum and optional plus on long.

Byte parser excludes Java Unicode digits.

**Compared paths** · simpletext/util.rs:225–280 vs ArrayUtil.java:66–113

**Commits** · `a907c09a4`, `722d95992`, `dec2598cf`, `b8122d02d`

- util.rs L225 (`crates/lucene-codecs/src/simpletext/util.rs#L225`) · M56169, M56170, M56171, M56172

<a id="pcodecs75-pc75_56173"></a>
## Pc75 56173

Strip prefix, permit positive sign on integer and parse true ignoring ASCII case. Emit lowercase literals.

Canonical forms match. Integer shares digit limitation.

**Compared paths** · simpletext/util.rs:283–315 vs SimpleTextSegmentInfoFormat.java:92–157

**Commits** · `a907c09a4`, `722d95992`, `dec2598cf`, `b8122d02d`

- util.rs L283 (`crates/lucene-codecs/src/simpletext/util.rs#L283`) · M56173, M56174, M56175, M56176

<a id="pcodecs75-pc75_56177"></a>
## Pc75 56177

Escape prefix and value, require label and expose borrowed tail or lossy owned text.

Runtime checks exceed assertion-only parsing. Invalid UTF-8 replacement counts may vary.

**Compared paths** · simpletext/util.rs:319–361 vs SimpleTextUtil.java:35–70

**Commits** · `a907c09a4`, `722d95992`, `dec2598cf`, `b8122d02d`

- util.rs L319 (`crates/lucene-codecs/src/simpletext/util.rs#L319`) · M56177, M56178, M56179

<a id="pcodecs75-pc75_56180"></a>
## Pc75 56180

Pop thread-local vector, clear length and reserve. Java retains arrays in BlockState.

Capacity crosses readers. No decoded values reused here.

**Compared paths** · stored_fields/header_pool.rs:23–30 vs Lucene90CompressingStoredFieldsReader.java:448–519

**Commits** · `ae3533570`

- header_pool.rs L23 (`crates/lucene-codecs/src/stored_fields/header_pool.rs#L23`) · M56180

<a id="pcodecs75-pc75_56181"></a>
## Pc75 56181

Return counts then offsets on drop. Discard oversized or excess arrays and tolerate thread teardown.

Four arrays capped at 8192 elements each. Singleton headers return fresh arrays without taking any.

**Compared paths** · stored_fields/header_pool.rs:32–49 vs Lucene90CompressingStoredFieldsReader.java:509–520

**Commits** · `ae3533570`

- header_pool.rs L32 (`crates/lucene-codecs/src/stored_fields/header_pool.rs#L32`) · M56181, M56182

<a id="pcodecs75-pc75_56183"></a>
## Pc75 56183

Wrap decompression and build VInts, strings, fixed ID and literal-only LZ4 dictionary unit.

Empty dictionary and one block exclude match copies.

**Compared paths** · stored_fields/tests.rs:9–65 vs Lucene90CompressingStoredFieldsReader.java:567–652

**Commits** · `1493548fd`, `30be163f0`, `03b6c7c59`

- tests.rs L9 (`crates/lucene-codecs/src/stored_fields/tests.rs#L9`) · M56183, M56184, M56185, M56186, M56187

<a id="pcodecs75-pc75_56188"></a>
## Pc75 56188

Assemble one-document data, index and metadata with sentinel blocks, checksums and overridable dirty counters. Encode tagged field via variable long.

Synthetic block shift zero. No multi-chunk lookup.

**Compared paths** · stored_fields/tests.rs:72–190 vs Lucene90CompressingStoredFieldsReader.java:151–259

**Commits** · `1493548fd`, `30be163f0`, `03b6c7c59`

- tests.rs L72 (`crates/lucene-codecs/src/stored_fields/tests.rs#L72`) · M56188, M56189, M56190, M56191, M56192

<a id="pcodecs75-pc75_56194"></a>
## Pc75 56194

Read one string and reject document IDs on either side.

No chunk transition.

**Compared paths** · stored_fields/tests.rs:274–298 vs Lucene90CompressingStoredFieldsReader.java:668–720

**Commits** · `1493548fd`, `30be163f0`, `03b6c7c59`

- tests.rs L274 (`crates/lucene-codecs/src/stored_fields/tests.rs#L274`) · M56194, M56195

<a id="pcodecs75-pc75_56196"></a>
## Pc75 56196

Check zigzag extrema, compact and full floating layouts, seconds and days scaling.

Small longs omit hour and continuation here.

**Compared paths** · stored_fields/tests.rs:301–386 vs Lucene90CompressingStoredFieldsReader.java:345–428

**Commits** · `1493548fd`, `30be163f0`, `03b6c7c59`

- tests.rs L301 (`crates/lucene-codecs/src/stored_fields/tests.rs#L301`) · M56196, M56197, M56198, M56199

<a id="pcodecs75-pc75_56200"></a>
## Pc75 56200

Exercise constant fill, each scalar width and transposed 128-value eight-bit layout.

Unsigned 32-bit scalar expectation differs from Java signed tail.

**Compared paths** · stored_fields/tests.rs:389–441 vs StoredFieldsInts.java:118–195

**Commits** · `1493548fd`, `30be163f0`, `03b6c7c59`

- tests.rs L389 (`crates/lucene-codecs/src/stored_fields/tests.rs#L389`) · M56200, M56201, M56202

<a id="pcodecs75-pc75_56204"></a>
## Pc75 56204

Mutate ID, outer chunk count, dirty counters and data length.

Generic identity and length errors do not isolate failure stage.

**Compared paths** · stored_fields/tests.rs:472–521 vs Lucene90CompressingStoredFieldsReader.java:159–259

**Commits** · `1493548fd`, `30be163f0`, `03b6c7c59`

- tests.rs L472 (`crates/lucene-codecs/src/stored_fields/tests.rs#L472`) · M56204, M56205, M56206, M56207, M56208

<a id="pcodecs75-pc75_56209"></a>
## Pc75 56209

Construct constant and byte headers, single sliced unit and empty first document.

Sliced flag alone does not cross units.

**Compared paths** · stored_fields/tests.rs:524–640 vs Lucene90CompressingStoredFieldsReader.java:488–579

**Commits** · `1493548fd`, `30be163f0`, `03b6c7c59`

- tests.rs L524 (`crates/lucene-codecs/src/stored_fields/tests.rs#L524`) · M56209, M56210, M56211

<a id="pcodecs75-pc75_56212"></a>
## Pc75 56212

Locate maxDoc using VInt length, patch, reseal and expect chunk range error on second ID.

Synthetic inconsistency survives open. Depends on fixture layout.

**Compared paths** · stored_fields/tests.rs:643–675 vs Lucene90CompressingStoredFieldsReader.java:488–508

**Commits** · `1493548fd`, `30be163f0`, `03b6c7c59`

- tests.rs L643 (`crates/lucene-codecs/src/stored_fields/tests.rs#L643`) · M56212, M56213

<a id="pcodecs75-pc75_56214"></a>
## Pc75 56214

Check zero length, long literal, multibyte field tag and adjacent compression unit concatenation.

Direct concatenation bypasses document slicing. Separate large document fixture at 1694.

**Compared paths** · stored_fields/tests.rs:678–752 vs Lucene90CompressingStoredFieldsReader.java:567–652

**Commits** · `1493548fd`, `30be163f0`, `03b6c7c59`

- tests.rs L678 (`crates/lucene-codecs/src/stored_fields/tests.rs#L678`) · M56214, M56215, M56216, M56217

<a id="pcodecs75-pc75_56218"></a>
## Pc75 56218

Build metadata and constant index entries for a variable-size single chunk.

No random lookup across chunks.

**Compared paths** · stored_fields/tests.rs:758–815 vs FieldsIndexReader.java:50–86

**Commits** · `1493548fd`, `30be163f0`, `03b6c7c59`

- tests.rs L758 (`crates/lucene-codecs/src/stored_fields/tests.rs#L758`) · M56218

<a id="pcodecs75-pc75_56219"></a>
## Pc75 56219

Visit one value and compare skip and read cursor across six tags. Reject unknown tags.

One encoding per type in cursor comparison.

**Compared paths** · stored_fields/tests.rs:820–917 vs Lucene90CompressingStoredFieldsReader.java:289–340

**Commits** · `1493548fd`, `30be163f0`, `03b6c7c59`

- tests.rs L820 (`crates/lucene-codecs/src/stored_fields/tests.rs#L820`) · M56219, M56220, M56221

<a id="pcodecs75-pc75_56193"></a>
## Pc75 56193

Capture large documents and neighbors across five mode settings. Compare final files to ordinary writing and check dictionary exclusion.

Rust realtime extension. Self-comparison does not prove interoperability.

**Compared paths** · stored_fields/tests.rs:193–271 vs Lucene90CompressingStoredFieldsReader.java:567–652

**Commits** · `ca336c39e`, `03b6c7c59`

- tests.rs L193 (`crates/lucene-codecs/src/stored_fields/tests.rs#L193`) · M56193

<a id="pcodecs75-pc75_56203"></a>
## Pc75 56203

Enumerate all byte tags except the four supported widths and require specific rejection.

Exhaustive for dispatch rejection only.

**Compared paths** · stored_fields/tests.rs:444–469 vs StoredFieldsInts.java:118–136

**Commits** · `43c8ac707`, `03b6c7c59`

- tests.rs L444 (`crates/lucene-codecs/src/stored_fields/tests.rs#L444`) · M56203

