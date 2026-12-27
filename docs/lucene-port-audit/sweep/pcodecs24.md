# Doc values framing and skip interval fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs24-dv_test_envelopes"></a>
## Dv test envelopes

Builds metadata and data envelopes with magic, codec, default version, ID, empty suffix, payload and CRC footer. Integer lengths use seven payload bits and logical right shifts. Header length assumes the fixed data codec name.

Synthetic test helpers only. Default Rust version is 2, current Java is 3.

**Compared paths** · doc_values/tests.rs:223–273,1362–1364 vs Lucene90DocValuesConsumer.java:92–153, DataOutput.java:198–205,271–275

**Commits** · `90d3ab075`, `03b6c7c59`, `3dca853f7`

- tests.rs L223 (`crates/lucene-codecs/src/doc_values/tests.rs#L223`) · M52097, M52098, M52099, M52100, M52150

<a id="pcodecs24-dv_test_empty"></a>
## Dv test empty

Creates numeric FieldInfos by field number. Empty metadata verifies version and lack of numeric or binary entries.

The helper fixes field type to numeric even where reused in other fixtures.

**Compared paths** · doc_values/tests.rs:275–290 vs Lucene90DocValuesProducer.java:338–362

**Commits** · `90d3ab075`, `03b6c7c59`

- tests.rs L275 (`crates/lucene-codecs/src/doc_values/tests.rs#L275`) · M52101, M52102

<a id="pcodecs24-dv_test_bad_metadata"></a>
## Dv test bad metadata

Checks rejection for unknown field 5, unknown type 9, width 3, table length 300 and a varying-width shift encoded via the minimum signed table size. Fixtures target early reader checks.

Malformed metadata only. Java can defer packed width validation until reader setup.

**Compared paths** · doc_values/tests.rs:293–367,506–521 vs Lucene90DocValuesProducer.java:338–362,388–414, DirectReader.java:54–90

**Commits** · `90d3ab075`, `d3e70e2b5`, `03b6c7c59`

- tests.rs L293 (`crates/lucene-codecs/src/doc_values/tests.rs#L293`) · M52103, M52104, M52105, M52106, M52110

<a id="pcodecs24-dv_test_varying_width"></a>
## Dv test varying width

Hand-builds varying-width blocks of four and two docs with minima 9 and 5, widths 2 and 8, absolute offsets and terminal pointer. Checks individual decoded values and a separate width-zero block constant 7.

Small synthetic shifts, distinct from the production block size.

**Compared paths** · doc_values/tests.rs:369–427,481–503 vs Lucene90DocValuesProducer.java:2543–2608, Lucene90DocValuesConsumer.java:567–625, DirectWriter.java:230–235

**Commits** · `d3e70e2b5`, `03b6c7c59`

- tests.rs L377 (`crates/lucene-codecs/src/doc_values/tests.rs#L377`) · M52107, M52109

<a id="pcodecs24-dv_test_large_shift"></a>
## Dv test large shift

Encodes shift 63 using table marker −65. Checks low-bit masks at 0, 1 and 63 and decodes two values through a separately constructed block.

Synthetic metadata and mask arithmetic. Java uses an int mask and a production shift of 14.

**Compared paths** · doc_values/tests.rs:430–479, doc_values.rs:2212–2232 vs Lucene90DocValuesProducer.java:2549,2572,2599–2607, Lucene90DocValuesFormat.java:214

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L430 (`crates/lucene-codecs/src/doc_values/tests.rs#L430`) · M52108

<a id="pcodecs24-dv_test_skipper_bytes"></a>
## Dv test skipper bytes

Serializes offset, length, extrema, document count, maximum ID and value cap. Packs 28 bytes per level in reverse level order after the level count, then wraps the levels in a skip-file envelope.

Hand-built wire fixtures omit unrelated field data.

**Compared paths** · doc_values/tests.rs:523–568 vs Lucene90DocValuesConsumer.java:295–377, Lucene90DocValuesProducer.java:370–386

**Commits** · `d6fee022c`, `03b6c7c59`

- tests.rs L523 (`crates/lucene-codecs/src/doc_values/tests.rs#L523`) · M52111, M52112, M52113, M52114

<a id="pcodecs24-dv_test_skipper_summary"></a>
## Dv test skipper summary

Checks RANGE metadata attachment and absence for field 99. Older raw summaries without a maximum value count initialize empty to zero and nonempty to unknown before type inference.

Raw summary and metadata tests only.

**Compared paths** · doc_values/tests.rs:571–640 vs Lucene90DocValuesProducer.java:338–350,370–386

**Commits** · `d6fee022c`, `03b6c7c59`

- tests.rs L571 (`crates/lucene-codecs/src/doc_values/tests.rs#L571`) · M52115, M52116

<a id="pcodecs24-dv_test_skipper_landing"></a>
## Dv test skipper landing

Builds nine aligned ten-document intervals with a coarse span covering IDs 0–79. Checks global statistics, initial single-level state with bounds −1 and both levels on landing at zero.

Synthetic complete intervals.

**Compared paths** · doc_values/tests.rs:647–713 vs Lucene90DocValuesConsumer.java:353–399, Lucene90DocValuesProducer.java:2611–2698

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L647 (`crates/lucene-codecs/src/doc_values/tests.rs#L647`) · M52117, M52118, M52119

<a id="pcodecs24-dv_test_skipper_reuse"></a>
## Dv test skipper reuse

Checks retention of a prior coarse summary on the 0 to 35 move and narrowing by 85. Artificial maxima of 1000 on covered fine intervals distinguish a jump to 80 from a sequential scan.

Modified child summaries are intentionally inconsistent to isolate the navigation rule.

**Compared paths** · doc_values/tests.rs:715–759 vs Lucene90DocValuesProducer.java:2632–2666

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L720 (`crates/lucene-codecs/src/doc_values/tests.rs#L720`) · M52120, M52121, M52122, M52123

<a id="pcodecs24-dv_test_skipper_exhaust"></a>
## Dv test skipper exhaust

Asserts terminal doc sentinel across levels beyond the global maximum. A separate fixture retains only the first interval and checks exhaustion at target 50.

The latter shortens an in-memory interval list and bypasses the file parser.

**Compared paths** · doc_values/tests.rs:762–783 vs Lucene90DocValuesProducer.java:2632–2657

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L762 (`crates/lucene-codecs/src/doc_values/tests.rs#L762`) · M52124, M52125

<a id="pcodecs24-dv_test_skipper_range"></a>
## Dv test skipper range

Range advance for 500–520 lands at docs 50–59. A 10000–20000 range exhausts. Encoding and re-parsing the nine-interval example checks retention of the coarse level at 35.

Tests interval pruning and state only.

**Compared paths** · doc_values/tests.rs:786–835 vs DocValuesSkipper.java:118–134, Lucene90DocValuesProducer.java:2632–2667

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L786 (`crates/lucene-codecs/src/doc_values/tests.rs#L786`) · M52126, M52127, M52128

<a id="pcodecs24-dv_test_skipper_versions"></a>
## Dv test skipper versions

Builds metadata conditional on the version-2 trailing count. Older numeric fixtures infer one, sorted numeric with four values for two docs keeps unknown and current metadata retains explicit seven.

The explicit numeric cap is synthetic.

**Compared paths** · doc_values/tests.rs:840–966 vs Lucene90DocValuesProducer.java:115–120,289–328,370–386

**Commits** · `d6fee022c`, `eb76a889c`, `03b6c7c59`

- tests.rs L840 (`crates/lucene-codecs/src/doc_values/tests.rs#L840`) · M52129, M52130, M52131, M52132

<a id="pcodecs24-dv_test_skipper_headers"></a>
## Dv test skipper headers

Verifies rejection of a version-zero separate DVS, a mismatched ID and an out-of-range offset plus length.

No coverage of inline version-zero skip data.

**Compared paths** · doc_values/tests.rs:971–991,1148–1183 vs Lucene90DocValuesProducer.java:160–187,2611–2616

**Commits** · `d6fee022c`, `eb76a889c`, `03b6c7c59`

- tests.rs L971 (`crates/lucene-codecs/src/doc_values/tests.rs#L971`) · M52133, M52138, M52139

<a id="pcodecs24-dv_test_skipper_decode"></a>
## Dv test skipper decode

Checks two-level summary spans and counts across two intervals while restoring finest-first in-memory order from descending wire levels.

Artificial geometry differs from the usual factor of eight.

**Compared paths** · doc_values/tests.rs:994–1053 vs Lucene90DocValuesConsumer.java:353–398, Lucene90DocValuesProducer.java:2644–2664

**Commits** · `d6fee022c`, `03b6c7c59`

- tests.rs L994 (`crates/lucene-codecs/src/doc_values/tests.rs#L994`) · M52134

<a id="pcodecs24-dv_test_skipper_malformed"></a>
## Dv test skipper malformed

Rejects a zero level count, a count above the allowed maximum and a ten-byte short level body inside an otherwise valid envelope.

Structural malformed-record checks only.

**Compared paths** · doc_values/tests.rs:1056–1145 vs Lucene90DocValuesConsumer.java:353–398, Lucene90DocValuesProducer.java:2644–2664

**Commits** · `d6fee022c`, `03b6c7c59`

- tests.rs L1056 (`crates/lucene-codecs/src/doc_values/tests.rs#L1056`) · M52135, M52136, M52137

<a id="pcodecs24-dv_test_numeric_presence"></a>
## Dv test numeric presence

Checks empty marker, negative and high out-of-range dense probes for three docs, and a zero-width constant of 42 for five docs.

Standalone entry access.

**Compared paths** · doc_values/tests.rs:1186–1228 vs Lucene90DocValuesProducer.java:875–916

**Commits** · `90d3ab075`, `03b6c7c59`

- tests.rs L1186 (`crates/lucene-codecs/src/doc_values/tests.rs#L1186`) · M52140, M52141, M52142

<a id="pcodecs24-dv_test_numeric_decoding"></a>
## Dv test numeric decoding

Hand-packed ordinals from 0x24 select table entries 10, 20 and 30 or scale deltas by six from 100. Separate raw values 5, 250 and 0 check unsigned extraction.

Dense, single-width examples.

**Compared paths** · doc_values/tests.rs:1231–1293 vs Lucene90DocValuesConsumer.java:489–540, Lucene90DocValuesProducer.java:935–1000

**Commits** · `90d3ab075`, `03b6c7c59`

- tests.rs L1231 (`crates/lucene-codecs/src/doc_values/tests.rs#L1231`) · M52143, M52144, M52145

<a id="pcodecs24-dv_test_sparse_presence"></a>
## Dv test sparse presence

Manual sparse blocks with IDs 1 and 3 plus sentinel check rank mapping to values 11 and 33 or fixed bytes AA and BB, and absence at 2.

Single sparse block without separate DVP.

**Compared paths** · doc_values/tests.rs:1296–1333,1465–1485 vs Lucene90DocValuesProducer.java:1104–1190,1320–1475, IndexedDISI.java:578–625

**Commits** · `90d3ab075`, `1d21aef17`, `03b6c7c59`

- tests.rs L1296 (`crates/lucene-codecs/src/doc_values/tests.rs#L1296`) · M52146, M52156

<a id="pcodecs24-dv_test_header_ids"></a>
## Dv test header ids

Validates the data envelope version and rejects incorrect segment IDs independently for data and metadata.

Separate envelopes, no mismatched-version pair.

**Compared paths** · doc_values/tests.rs:1336–1360 vs Lucene90DocValuesProducer.java:101–153

**Commits** · `90d3ab075`, `03b6c7c59`

- tests.rs L1336 (`crates/lucene-codecs/src/doc_values/tests.rs#L1336`) · M52147, M52148, M52149

<a id="pcodecs24-dv_test_binary_fixed"></a>
## Dv test binary fixed

Constructs fixed-width binary entries. Tests absence, direct offsets for four-byte dense values and invalid doc IDs.

Only fixed widths in these tests.

**Compared paths** · doc_values/tests.rs:1366–1419 vs Lucene90DocValuesProducer.java:417–440,1320–1475

**Commits** · `1d21aef17`, `03b6c7c59`

- tests.rs L1366 (`crates/lucene-codecs/src/doc_values/tests.rs#L1366`) · M52151, M52152, M52153, M52154

<a id="pcodecs24-dv_test_binary_addresses"></a>
## Dv test binary addresses

Manually encodes four-bit addresses 0, 3, 7 and 9 for variable lengths. Separately checks a fixed entry parsed from metadata with offset 100, length 12 and no address stream.

The metadata helper supplies numeric FieldInfos.

**Compared paths** · doc_values/tests.rs:1422–1462,1488–1521 vs Lucene90DocValuesProducer.java:417–440,1320–1475

**Commits** · `1d21aef17`, `03b6c7c59`

- tests.rs L1422 (`crates/lucene-codecs/src/doc_values/tests.rs#L1422`) · M52155, M52157

<a id="pcodecs24-dv_test_sorted_terms"></a>
## Dv test sorted terms

Zero-block monotonic helper and ordinals 0, 1, 0 support a literal LZ4 dictionary fixture. Verifies ordinal resolution of apple and berry.

Two-term dictionary without a reverse seek check.

**Compared paths** · doc_values/tests.rs:1523–1616 vs Lucene90DocValuesProducer.java:441–448,469–491, Lucene90DocValuesConsumer.java:762–846

**Commits** · `091d6f9f8`, `03b6c7c59`

- tests.rs L1527 (`crates/lucene-codecs/src/doc_values/tests.rs#L1527`) · M52158, M52159

<a id="pcodecs24-dv_test_sorted_numeric_single"></a>
## Dv test sorted numeric single

Builds an address-free entry for equal doc and value counts. Checks dense singleton values 10, 20 and 30, high bound rejection for a constant, the empty marker and negative IDs.

Standalone scalar and absent paths.

**Compared paths** · doc_values/tests.rs:1618–1641,1693–1731 vs Lucene90DocValuesProducer.java:498–509,2003–2030

**Commits** · `0a3a5b0ba`, `eb76a889c`, `03b6c7c59`

- tests.rs L1618 (`crates/lucene-codecs/src/doc_values/tests.rs#L1618`) · M52160, M52161, M52163, M52164, M52165

<a id="pcodecs24-dv_test_sorted_numeric_addresses"></a>
## Dv test sorted numeric addresses

Hand-built offsets 0, 2, 2 and 3 split values into 10 and 11, an empty span, then 12.

Entry bypasses metadata parsing and directly supplies addresses despite equal value and doc counts.

**Compared paths** · doc_values/tests.rs:1644–1691 vs Lucene90DocValuesProducer.java:498–509,2003–2080, Lucene90DocValuesConsumer.java:931–956

**Commits** · `0a3a5b0ba`, `03b6c7c59`

- tests.rs L1644 (`crates/lucene-codecs/src/doc_values/tests.rs#L1644`) · M52162

<a id="pcodecs24-dv_test_sorted_set_parse"></a>
## Dv test sorted set parse

Synthesizes numeric FieldInfos, two sorted numeric singleton values and a multi-tagged sorted set with three ordinals and dictionary. Checks parsed metadata.

Synthetic tags and field declarations, outside normal single-valued writer selection.

**Compared paths** · doc_values/tests.rs:1734–1828 vs Lucene90DocValuesProducer.java:450–465,498–509, Lucene90DocValuesConsumer.java:958–998

**Commits** · `0a3a5b0ba`, `03b6c7c59`

- tests.rs L1734 (`crates/lucene-codecs/src/doc_values/tests.rs#L1734`) · M52166

<a id="pcodecs24-dv_test_numeric_roundtrip"></a>
## Dv test numeric roundtrip

Exercises dense numeric writing, data and metadata parsing, per-doc retrieval including negative and large values and rejection of three values for five dense docs.

Rust writer to Rust reader round trip.

**Compared paths** · doc_values/tests.rs:1831–1857,1907–1922,2082–2092 vs Lucene90DocValuesConsumer.java:411–481,527–541

**Commits** · `59680da46`, `03b6c7c59`

- tests.rs L1831 (`crates/lucene-codecs/src/doc_values/tests.rs#L1831`) · M52167, M52170, M52176

<a id="pcodecs24-dv_test_numeric_constant"></a>
## Dv test numeric constant

Checks constant 42 with zero gcd and an extreme repeated value with gcd one. Both expect zero packed bits.

Metadata and constant readback only.

**Compared paths** · doc_values/tests.rs:1860–1904 vs Lucene90DocValuesConsumer.java:411–429,482–489,527–541

**Commits** · `1a76005b5`, `03b6c7c59`

- tests.rs L1860 (`crates/lucene-codecs/src/doc_values/tests.rs#L1860`) · M52168, M52169

<a id="pcodecs24-dv_test_numeric_compression"></a>
## Dv test numeric compression

Three hundred multiples of 1000 exceed the table limit and exercise gcd scaling. A three-value distribution across 64 docs selects a two-bit table. Checks metadata and readback.

Supported widths round up from ideal bit counts.

**Compared paths** · doc_values/tests.rs:1925–1961,2036–2079 vs Lucene90DocValuesConsumer.java:412–443,488–541, DirectWriter.java:230–235

**Commits** · `1a76005b5`, `03b6c7c59`

- tests.rs L1925 (`crates/lucene-codecs/src/doc_values/tests.rs#L1925`) · M52171, M52175

<a id="pcodecs24-dv_test_numeric_coprime"></a>
## Dv test numeric coprime

Coprime inputs verify gcd one and exact readback.

No explicit assertion on table absence.

**Compared paths** · doc_values/tests.rs:1964–1984, doc_values/numeric_body.rs:101–122 vs Lucene90DocValuesConsumer.java:489–505

**Commits** · `1a76005b5`, `03b6c7c59`

- tests.rs L1964 (`crates/lucene-codecs/src/doc_values/tests.rs#L1964`) · M52172

<a id="pcodecs24-dv_test_numeric_extremes"></a>
## Dv test numeric extremes

Extreme first minimum combined with 0 and 5 checks repeated small cardinality. A separate case adds 300 distinct values to exceed the table limit.

Readback and safe arithmetic intent, without explicit encoding assertions.

**Compared paths** · doc_values/tests.rs:1987–2033 vs Lucene90DocValuesConsumer.java:421–429,488–525,544–567

**Commits** · `1a76005b5`, `03b6c7c59`

- tests.rs L1987 (`crates/lucene-codecs/src/doc_values/tests.rs#L1987`) · M52173, M52174

