# Field metadata and packed posting fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs30-pc30_test_invalid"></a>
## Pc30 test invalid

Build framed metadata manually with nonzero dimensions and zero bytes, expect inconsistency. Wrong ID checks store error.

Wrong-ID case accepts any store error.

**Compared paths** · lucene-codecs/src/field_infos/tests.rs:666–708,859–866 ↔ Lucene94FieldInfosFormat.java:139–151,202–246 FieldInfo.java:189–210

**Commits** · `840866483`, `03b6c7c59`

- tests.rs L666 (`crates/lucene-codecs/src/field_infos/tests.rs#L666`) · M52575, M52585

<a id="pcodecs30-pc30_test_basic"></a>
## Pc30 test basic

Seed docs-only defaults and roundtrip empty, plain and ascending three fields.

Ordered example cannot distinguish input retention from sorting.

**Compared paths** · lucene-codecs/src/field_infos/tests.rs:712–753,843–856 ↔ Lucene94FieldInfosFormat.java:129–246,411–461 FieldInfos.java:153–186

**Commits** · `ba12c2e58`, `03b6c7c59`

- tests.rs L712 (`crates/lucene-codecs/src/field_infos/tests.rs#L712`) · M52576, M52577, M52578, M52584

<a id="pcodecs30-pc30_test_flags"></a>
## Pc30 test flags

Roundtrip payload with positions, term vectors, separate soft and parent fields and numeric range skip with generation and attribute.

One differing body byte against no-skip checks no extra flag.

**Compared paths** · lucene-codecs/src/field_infos/tests.rs:756–809 ↔ Lucene94FieldInfosFormat.java:157–201,425–449

**Commits** · `ba12c2e58`, `463052801`, `03b6c7c59`

- tests.rs L756 (`crates/lucene-codecs/src/field_infos/tests.rs#L756`) · M52579, M52580, M52581

<a id="pcodecs30-pc30_test_dims"></a>
## Pc30 test dims

Roundtrip one-dimensional eight-byte points and three-component byte cosine vector.

Rust codec roundtrips selected shapes.

**Compared paths** · lucene-codecs/src/field_infos/tests.rs:812–840 ↔ Lucene94FieldInfosFormat.java:202–217,448–460

**Commits** · `ba12c2e58`, `03b6c7c59`

- tests.rs L812 (`crates/lucene-codecs/src/field_infos/tests.rs#L812`) · M52582, M52583

<a id="pcodecs30-pc30_index"></a>
## Pc30 index

Explicit codes 0 through 5, custom frequency excludes positions and offsets, unknown codes error.

Position and offset predicates cover their specific thresholds.

**Compared paths** · lucene-codecs/src/field_infos.rs:102–140 ↔ Lucene94FieldInfosFormat.java:370–408 IndexOptions.java:62–71

**Commits** · `840866483`, `ba12c2e58`, `e6a1b00fd`

- field_infos.rs L102 (`crates/lucene-codecs/src/field_infos.rs#L102`) · M52586, M52587, M52588, M52589

<a id="pcodecs30-pc30_dv"></a>
## Pc30 dv

Map six DV types and two skip codes, range valid only for numeric and sorted families.

Invalid wire bytes error, type compatibility checked separately.

**Compared paths** · lucene-codecs/src/field_infos.rs:154–212 ↔ Lucene94FieldInfosFormat.java:255–321 DocValuesSkipIndexType.java:22–43

**Commits** · `840866483`, `ba12c2e58`

- field_infos.rs L154 (`crates/lucene-codecs/src/field_infos.rs#L154`) · M52590, M52591, M52592, M52593, M52594

<a id="pcodecs30-pc30_vector"></a>
## Pc30 vector

Map byte and float encodings plus fixed Euclidean, dot, cosine and maximum inner product order, reject others.

Explicit constants avoid enum order dependency.

**Compared paths** · lucene-codecs/src/field_infos.rs:222–264 ↔ Lucene94FieldInfosFormat.java:322–363

**Commits** · `840866483`, `ba12c2e58`

- field_infos.rs L222 (`crates/lucene-codecs/src/field_infos.rs#L222`) · M52595, M52596, M52597, M52598

<a id="pcodecs30-pc30_builder"></a>
## Pc30 builder

Initialize unindexed no-DV defaults then chain indexing, term-vector, norm and payload flags.

Rust staging defers Java constructor checks.

**Compared paths** · lucene-codecs/src/field_infos.rs:306–351 ↔ FieldInfo.java:77–130

**Commits** · `536939dfa`

- field_infos.rs L306 (`crates/lucene-codecs/src/field_infos.rs#L306`) · M52599, M52600, M52601, M52602, M52603

<a id="pcodecs30-pc30_properties"></a>
## Pc30 properties

Move DV type, skip and generation together, assign attributes, point and vector triples and two special roles.

Vec permits duplicate attribute keys unlike Java Map.

**Compared paths** · lucene-codecs/src/field_infos.rs:356–412 ↔ FieldInfo.java:77–130

**Commits** · `536939dfa`

- field_infos.rs L356 (`crates/lucene-codecs/src/field_infos.rs#L356`) · M52604, M52605, M52606, M52607, M52608, M52609

<a id="pcodecs30-pc30_check"></a>
## Pc30 check

Clear unindexed flags before checking payload positions, skip compatibility, generation, point dimensions, vector size and mutually exclusive roles.

Calling consistency alone skips constructor coercion. Rust enums exclude nulls.

**Compared paths** · lucene-codecs/src/field_infos.rs:431–506 ↔ FieldInfo.java:107–235

**Commits** · `536939dfa`, `840866483`

- field_infos.rs L431 (`crates/lucene-codecs/src/field_infos.rs#L431`) · M52610, M52611

<a id="pcodecs30-pc30_features"></a>
## Pc30 features

Scan fields for positions, payloads or offsets and role names.

Java caches these answers in constructor. Same valid-input answers.

**Compared paths** · lucene-codecs/src/field_infos.rs:515–525,563–576 ↔ FieldInfos.java:111–151,262–275,302–310

**Commits** · `3352b1e28`, `eb76a889c`

- field_infos.rs L515 (`crates/lucene-codecs/src/field_infos.rs#L515`) · M52612, M52613, M52617, M52618

<a id="pcodecs30-pc30_collection"></a>
## Pc30 collection

Short-circuit empty list, coerce and validate each field then reject negative numbers, duplicate names or numbers and repeated special roles.

Pairwise prior-field comparisons and input order contrast with Java name map and number array.

**Compared paths** · lucene-codecs/src/field_infos.rs:536–550,591–639 ↔ FieldInfos.java:74–185

**Commits** · `536939dfa`, `eb76a889c`, `722d95992`, `ac04e49f8`

- field_infos.rs L536 (`crates/lucene-codecs/src/field_infos.rs#L536`) · M52614, M52619

<a id="pcodecs30-pc30_lookup"></a>
## Pc30 lookup

First matching number or name by linear scan versus number array and name hash.

Negative lookup returns None for validated list, Java rejects negative. Saves sparse high-number allocation.

**Compared paths** · lucene-codecs/src/field_infos.rs:552–559 ↔ FieldInfos.java:330–346

**Commits** · `90d3ab075`, `eb76a889c`

- field_infos.rs L552 (`crates/lucene-codecs/src/field_infos.rs#L552`) · M52615, M52616

<a id="pcodecs30-pc30_read"></a>
## Pc30 read

Dispatch by header, bound reserve, gate flags and skip byte by version, legacy float32, check single fields, footer and collection.

Consecutive equal attribute vectors remain separate, Java reuses equal maps.

**Compared paths** · lucene-codecs/src/field_infos.rs:652–798 ↔ Lucene94FieldInfosFormat.java:129–246 Lucene90FieldInfosFormat.java:129–212

**Commits** · `840866483`, `ee9ad583c`, `536939dfa`, `463052801`

- field_infos.rs L652 (`crates/lucene-codecs/src/field_infos.rs#L652`) · M52620, M52621

<a id="pcodecs30-pc30_write"></a>
## Pc30 write

Write current header and count, clear unindexed flags, skip as separate code, emit generation, attributes, point and vector metadata and checksum.

Trust caller consistency and ordering. Java consumes validated sorted FieldInfos.

**Compared paths** · lucene-codecs/src/field_infos.rs:809–879 ↔ Lucene94FieldInfosFormat.java:411–480

**Commits** · `ba12c2e58`, `eb76a889c`, `463052801`

- field_infos.rs L809 (`crates/lucene-codecs/src/field_infos.rs#L809`) · M52622

<a id="pcodecs30-pc30_test_width"></a>
## Pc30 test width

Deterministic full block roundtrips and size assertions over narrow and selected wide widths, then all widths with forced extrema.

Rust encoder and decoder share implementation assumptions. Width 32 is plain FOR only.

**Compared paths** · lucene-codecs/src/for_util/tests.rs:10–44,430–452 ↔ ForUtil.java:90–182,252–321

**Commits** · `e6a1b00fd`, `03b6c7c59`

- tests.rs L10 (`crates/lucene-codecs/src/for_util/tests.rs#L10`) · M52623, M52624, M52645

<a id="pcodecs30-pc30_test_masks"></a>
## Pc30 test masks

Check masks, zero one-bit block, bytes by width and minimum required width one even at zero.

Rust adds unsigned full-width case.

**Compared paths** · lucene-codecs/src/for_util/tests.rs:47–52,152–167,182–184,303–310 ↔ ForUtil.java:45–47,164–166 PackedInts.java:803–818

**Commits** · `e6a1b00fd`, `03b6c7c59`

- tests.rs L47 (`crates/lucene-codecs/src/for_util/tests.rs#L47`) · M52625, M52630, M52631, M52632, M52638

<a id="pcodecs30-pc30_test_patch"></a>
## Pc30 test patch

Handwritten equal and patched bases and encoder-generated pre-shifted patches changing 3 to 19.

Manual second OR leaves original 5 unchanged, generated case checks both.

**Compared paths** · lucene-codecs/src/for_util/tests.rs:55–64,129–149,455–476 ↔ PForUtil.java:89–125

**Commits** · `e6a1b00fd`, `03b6c7c59`

- tests.rs L55 (`crates/lucene-codecs/src/for_util/tests.rs#L55`) · M52626, M52629, M52646

<a id="pcodecs30-pc30_test_skip"></a>
## Pc30 test skip

Compare decode and skip positions for sentinel-suffixed encodings, reject short body.

Purported patched equal case needs ten bits and takes packed branch. Java skip reads VLong versus Rust VInt, valid bases agree.

**Compared paths** · lucene-codecs/src/for_util/tests.rs:67–126 ↔ PForUtil.java:108–135

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L67 (`crates/lucene-codecs/src/for_util/tests.rs#L67`) · M52627, M52628

<a id="pcodecs30-pc30_test_roundtrip"></a>
## Pc30 test roundtrip

Roundtrip 256 byte-range values, two-byte zero block and repeated 31-bit maxima.

Largest legal nonnegative Java int, no unsigned PFor extension.

**Compared paths** · lucene-codecs/src/for_util/tests.rs:187–250 ↔ PForUtil.java:50–125

**Commits** · `e4ad67325`, `03b6c7c59`

- tests.rs L187 (`crates/lucene-codecs/src/for_util/tests.rs#L187`) · M52633, M52634, M52635

<a id="pcodecs30-pc30_test_histogram"></a>
## Pc30 test histogram

Check 21-bit outliers retain 13 packed bits, mostly zero token 33 with patch and no-exception width-five body decoded by FOR.

Token and size checks complement Rust self roundtrips.

**Compared paths** · lucene-codecs/src/for_util/tests.rs:253–285,313–357 ↔ PForUtil.java:50–109

**Commits** · `e4ad67325`, `03b6c7c59`

- tests.rs L253 (`crates/lucene-codecs/src/for_util/tests.rs#L253`) · M52636, M52639, M52640

<a id="pcodecs30-pc30_test_illegal"></a>
## Pc30 test illegal

Require decode errors for zero and selected large widths, explicit encoder panic for zero and 33.

Out-of-contract widths test Rust guards.

**Compared paths** · lucene-codecs/src/for_util/tests.rs:288–300,361–383 ↔ ForUtil.java:90–130,252–321

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L288 (`crates/lucene-codecs/src/for_util/tests.rs#L288`) · M52637, M52641, M52642

<a id="pcodecs30-pc30_test_arbitrary"></a>
## Pc30 test arbitrary

Sweep token bytes with three bodies and five lengths for panic freedom. Check decoded all-ones words stay within width.

No result agreement assertion on arbitrary tokens, upper bound only on saturated values.

**Compared paths** · lucene-codecs/src/for_util/tests.rs:386–427 ↔ PForUtil.java:108–135 ForUtil.java:252–321

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L386 (`crates/lucene-codecs/src/for_util/tests.rs#L386`) · M52643, M52644

<a id="pcodecs30-pc30_test_reuse"></a>
## Pc30 test reuse

Check fresh default, reuse buffers over twelve widths and assert final values and bytes. Ignored timing uses minimum batch duration, active check reduced loops.

Rust self-reference. No Java performance measurement.

**Compared paths** · lucene-codecs/src/for_util/tests.rs:479–545 ↔ ForUtil.java:90–104,252–321

**Commits** · `8d85cb797`, `03b6c7c59`

- tests.rs L479 (`crates/lucene-codecs/src/for_util/tests.rs#L479`) · M52647, M52648, M52649, M52650, M52651

<a id="pcodecs30-pc30_test_freq"></a>
## Pc30 test freq

Compare specialized frequencies to PFor decode status, consumed bytes and successful values for complete and truncated equal and patched bases.

No packed nonzero width in this comparison.

**Compared paths** · lucene-codecs/src/for_util/tests.rs:548–576 ↔ PForUtil.java:112–125

**Commits** · `c2a6f29c5`

- tests.rs L548 (`crates/lucene-codecs/src/for_util/tests.rs#L548`) · M52652

<a id="pcodecs30-pc30_mask"></a>
## Pc30 mask

Zero mask and one-shift-minus-one up to 31, replicate low half into high with shift and OR.

Rust saturates at 32. Java mask table only fills 0 through 31.

**Compared paths** · lucene-codecs/src/for_util.rs:86–106 ↔ ForUtil.java:37–51,194–208

**Commits** · `e6a1b00fd`, `eb76a889c`

- for_util.rs L86 (`crates/lucene-codecs/src/for_util.rs#L86`) · M52653, M52654

