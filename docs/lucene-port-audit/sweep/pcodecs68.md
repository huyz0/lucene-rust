# SimpleText points, compound files and decimal formatting

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs68-pc68_bkd_ids"></a>
## Pc68 bkd ids

Compute a signed growth hint, pass the grown flag down both children and stream only the indicated leaf IDs after seeking. Restore bounds on successful returns.

Growth is attempted lower down if the subtree exceeds the signed limit.

**Compared paths** · simpletext/bkd_reader.rs:535–561 ↔ SimpleTextBKDReader.java:337–368

**Commits** · `dec2598cf`

- bkd_reader.rs L535 (`crates/lucene-codecs/src/simpletext/bkd_reader.rs#L535`) · M55580

<a id="pcodecs68-pc68_bkd_values"></a>
## Pc68 bkd values

Reuse a document buffer, read each leaf's IDs first and pair each textual value with the corresponding ID after checking packed length.

Java also copies into a reusable packed array.

**Compared paths** · simpletext/bkd_reader.rs:567–601 ↔ SimpleTextBKDReader.java:370–399

**Commits** · `dec2598cf`

- bkd_reader.rs L567 (`crates/lucene-codecs/src/simpletext/bkd_reader.rs#L567`) · M55581

<a id="pcodecs68-pc68_bkd_parse"></a>
## Pc68 bkd parse

Resolve the leaf address from its node number, check file position, parse tagged integer lines and enforce a nonnegative count bounded by leaf capacity.

Java checks tags by assertion and uses fixed scratch.

**Compared paths** · simpletext/bkd_reader.rs:604–639 ↔ SimpleTextBKDReader.java:352–357,401–425

**Commits** · `dec2598cf`

- bkd_reader.rs L604 (`crates/lucene-codecs/src/simpletext/bkd_reader.rs#L604`) · M55582, M55583, M55584

<a id="pcodecs68-pc68_bkd_balance"></a>
## Pc68 bkd balance

Halve at the rounded-up midpoint and set each depth bit on rightward descents to reproduce recursive balanced leaf placement in logarithmic steps.

Writer counts bound ordinary depth.

**Compared paths** · simpletext/bkd_reader.rs:644–662 ↔ SimpleTextBKDReader.java:292–321

**Commits** · `dec2598cf`

- bkd_reader.rs L644 (`crates/lucene-codecs/src/simpletext/bkd_reader.rs#L644`) · M55585

<a id="pcodecs68-pc68_bkd_cursor_fixture"></a>
## Pc68 bkd cursor fixture

Build a two-leaf fixture, compare shared arrays after rebinding, collect callback totals and growth hints, check crossing estimates and exercise child, sibling, parent and clone transitions.

Bounds are asserted separately from visit counts.

**Compared paths** · simpletext/bkd_reader.rs:669–739 ↔ SimpleTextBKDReader.java:260–321,337–399, PointValues.java:414–435

**Commits** · `dec2598cf`, `ac04e49f8`

- bkd_reader.rs L671 (`crates/lucene-codecs/src/simpletext/bkd_reader.rs#L671`) · M55586, M55587, M55588, M55589, M55590, M55591

<a id="pcodecs68-pc68_bkd_error_fixtures"></a>
## Pc68 bkd error fixtures

Probe missing leaves, split dimension and length checks, bad file positions, invalid counts, document tags, malformed values and size arithmetic. Compare four predicted leaf positions to 0,2,1,3.

Includes synthetic metadata.

**Compared paths** · simpletext/bkd_reader.rs:742–795 ↔ SimpleTextBKDReader.java:292–321,341–357,376–389,401–425

**Commits** · `dec2598cf`

- bkd_reader.rs L742 (`crates/lucene-codecs/src/simpletext/bkd_reader.rs#L742`) · M55592, M55593, M55594

<a id="pcodecs68-pc68_bkd_setup"></a>
## Pc68 bkd setup

Divide the byte budget by record width times dimension count, compare the saturated signed result with leaf capacity and delegate storage to the common point writer. Request temporary file cleanup on drop.

Rust uses unsigned total counts and optional spill storage.

**Compared paths** · simpletext/bkd_writer.rs:54–107 ↔ SimpleTextBKDWriter.java:128–183,706–714,827–837

**Commits** · `dec2598cf`

- bkd_writer.rs L57 (`crates/lucene-codecs/src/simpletext/bkd_writer.rs#L57`) · M55595, M55596

<a id="pcodecs68-pc68_bkd_input"></a>
## Pc68 bkd input

Forward packed points and IDs to the common add method. Check width and estimate, choose heap or spill on first add, update indexed bounds and document presence, then expose point count.

Callers supply in-range IDs. Count includes repeated values.

**Compared paths** · simpletext/bkd_writer.rs:114–121, bkd_writer.rs:777–825 ↔ SimpleTextBKDWriter.java:185–242

**Commits** · `dec2598cf`, `5941fe446`

- bkd_writer.rs L114 (`crates/lucene-codecs/src/simpletext/bkd_writer.rs#L114`) · M55597, M55598

<a id="pcodecs68-pc68_bkd_final"></a>
## Pc68 bkd final

Reject empty or repeated finish, close the point store, halve rounded-up points per leaf while doubling leaf count, check the split table product and allocate split and file-pointer arrays. Return output length at index start.

Incremental writer path only.

**Compared paths** · simpletext/bkd_writer.rs:130–180,414–430 ↔ SimpleTextBKDWriter.java:614–720

**Commits** · `dec2598cf`

- bkd_writer.rs L130 (`crates/lucene-codecs/src/simpletext/bkd_writer.rs#L130`) · M55599, M55604, M55605

<a id="pcodecs68-pc68_bkd_index"></a>
## Pc68 bkd index

Write tagged dimensions, width, actual leaf capacity, bounds, point and document counts, then full pointer and dimension-prefixed split tables in node order.

Output accumulates in a byte vector.

**Compared paths** · simpletext/bkd_writer.rs:183–231 ↔ SimpleTextBKDWriter.java:724–791

**Commits** · `dec2598cf`

- bkd_writer.rs L183 (`crates/lucene-codecs/src/simpletext/bkd_writer.rs#L183`) · M55600

<a id="pcodecs68-pc68_bkd_partition"></a>
## Pc68 bkd partition

Choose the first widest dimension, calculate its shared prefix, partition with the odd point on the left, record the split and recur with clipped bounds.

A single index dimension skips span comparisons.

**Compared paths** · simpletext/bkd_writer.rs:239–326 ↔ SimpleTextBKDWriter.java:885–902,1212–1300

**Commits** · `dec2598cf`

- bkd_writer.rs L239 (`crates/lucene-codecs/src/simpletext/bkd_writer.rs#L239`) · M55601, M55602

<a id="pcodecs68-pc68_bkd_emit"></a>
## Pc68 bkd emit

Calculate prefixes and next-byte cardinalities over the backing heap. Sort the leaf slice by the chosen dimension, capture its address and serialize IDs and hexadecimal values in two passes.

Heap and slice sizes can differ. Values are stored in full.

**Compared paths** · simpletext/bkd_writer.rs:335–410 ↔ SimpleTextBKDWriter.java:1119–1207,1302–1334

**Commits** · `dec2598cf`

- bkd_writer.rs L335 (`crates/lucene-codecs/src/simpletext/bkd_writer.rs#L335`) · M55603

<a id="pcodecs68-pc68_bkd_lifecycle_fixtures"></a>
## Pc68 bkd lifecycle fixtures

Build 600 points above a 512-point heap limit. Count temporary files after a bad-width add, an over-count add and successful finish on separate writers.

Counts matching filenames in a fresh directory.

**Compared paths** · simpletext/bkd_writer.rs:437–484 ↔ SimpleTextBKDWriter.java:185–211,627–653,706–714,827–837

**Commits** · `dec2598cf`

- bkd_writer.rs L437 (`crates/lucene-codecs/src/simpletext/bkd_writer.rs#L437`) · M55606, M55607

<a id="pcodecs68-pc68_bkd_argument_fixtures"></a>
## Pc68 bkd argument fixtures

Exercise negative and NaN heap settings, insufficient space, empty and repeated finish, invalid width and count, split-table limits, reversed bounds and tied splits.

Large counts are checked without allocating large tables.

**Compared paths** · simpletext/bkd_writer.rs:487–532 ↔ SimpleTextBKDWriter.java:156–197,614–645,885–902

**Commits** · `dec2598cf`

- bkd_writer.rs L487 (`crates/lucene-codecs/src/simpletext/bkd_writer.rs#L487`) · M55608, M55609

<a id="pcodecs68-pc68_vector_format"></a>
## Pc68 vector format

Create the vectors writer, bind metadata and data slices to field information and expose the 1024-dimension limit regardless of field.

Java stores a format instance.

**Compared paths** · simpletext/codec.rs:52–72,154–156 ↔ SimpleTextKnnVectorsFormat.java:36–59, SimpleTextCodec.java:107–109, KnnVectorsFormat.java:39

**Commits** · `b8122d02d`

- codec.rs L52 (`crates/lucene-codecs/src/simpletext/codec.rs#L52`) · M55610, M55611, M55612, M55625

<a id="pcodecs68-pc68_codec_composition"></a>
## Pc68 codec composition

Represent the codec and ten non-vector format families with static names and extension slices. Only postings and doc values in this group have SPI names. Java returns format objects.

Descriptor access is constant time. Routing is separate.

**Compared paths** · simpletext/codec.rs:80–151 ↔ SimpleTextCodec.java:39–105

**Commits** · `b8122d02d`

- codec.rs L80 (`crates/lucene-codecs/src/simpletext/codec.rs#L80`) · M55613, M55614, M55615, M55616, M55617, M55618, M55619, M55620, M55621, M55622, M55623, M55624

<a id="pcodecs68-pc68_codec_fixtures"></a>
## Pc68 codec fixtures

Assert names, extensions and dimension limit. Round-trip a one-dimensional Euclidean float vector and verify its value and mapping from ordinal zero to document three.

One nonzero document ID.

**Compared paths** · simpletext/codec.rs:165–211 ↔ SimpleTextCodec.java:39–109, SimpleTextKnnVectorsFormat.java:36–59

**Commits** · `b8122d02d`

- codec.rs L165 (`crates/lucene-codecs/src/simpletext/codec.rs#L165`) · M55626, M55627

<a id="pcodecs68-pc68_compound_naming"></a>
## Pc68 compound naming

Compare UTF-16 code units, form the .scf filename and locate a suffix by underscore after the first scalar, falling back to a period or the entire string.

A supplementary initial scalar has no underscore in its low surrogate.

**Compared paths** · simpletext/compound.rs:29–71 ↔ SimpleTextCompoundFormat.java:57,90–94,161–165, IndexFileNames.java:112–162

**Commits** · `a907c09a4`, `722d95992`

- compound.rs L29 (`crates/lucene-codecs/src/simpletext/compound.rs#L29`) · M55628, M55629, M55630

<a id="pcodecs68-pc68_compound_table"></a>
## Pc68 compound table

Locate the trailer from the end, decode initial ASCII digits, seek to the table, substitute the current segment name and append ordered names and signed offsets.

Java uses DecimalFormat for the trailer. Slice validation is deferred.

**Compared paths** · simpletext/compound.rs:90–159 ↔ SimpleTextCompoundFormat.java:56–104

**Commits** · `a907c09a4`, `722d95992`

- compound.rs L90 (`crates/lucene-codecs/src/simpletext/compound.rs#L90`) · M55631

<a id="pcodecs68-pc68_compound_lookup"></a>
## Pc68 compound lookup

Binary search in UTF-16 order, return borrowed names, check length subtraction and map valid ranges to borrowed slices. Missing names include the file list in the error.

Caller supplies the archive bytes for access. Java retains an input and clones the name array.

**Compared paths** · simpletext/compound.rs:162–210 ↔ SimpleTextCompoundFormat.java:108–140

**Commits** · `a907c09a4`, `722d95992`

- compound.rs L162 (`crates/lucene-codecs/src/simpletext/compound.rs#L162`) · M55632, M55633, M55634, M55635

<a id="pcodecs68-pc68_compound_pack"></a>
## Pc68 compound pack

Sort member references, emit headers and unmodified file data, retain each start and end, then append the ordered table and its nineteen-digit offset.

Result is one contiguous archive. Names should belong to one segment.

**Compared paths** · simpletext/compound.rs:215–243 ↔ SimpleTextCompoundFormat.java:160–213

**Commits** · `a907c09a4`, `722d95992`

- compound.rs L215 (`crates/lucene-codecs/src/simpletext/compound.rs#L215`) · M55636

<a id="pcodecs68-pc68_compound_fixtures"></a>
## Pc68 compound fixtures

Pack unsorted binary and empty members. Check trailer position, rebased names, missing input, Unicode prefix stripping and ordering across BMP and supplementary characters.

Includes serialized order and readback.

**Compared paths** · simpletext/compound.rs:249–304 ↔ SimpleTextCompoundFormat.java:90–94,108–140,160–213, IndexFileNames.java:112–162

**Commits** · `722d95992`

- compound.rs L249 (`crates/lucene-codecs/src/simpletext/compound.rs#L249`) · M55637, M55638, M55639, M55640

<a id="pcodecs68-pc68_compound_errors"></a>
## Pc68 compound errors

Attach a fixed trailer to manually prepared tables. Probe missing and reordered names, invalid offsets and counts, distinguishing open failures from slice failures. Include a short file and a trailer pointing beyond it.

There is no compound checksum.

**Compared paths** · simpletext/compound.rs:306–358 ↔ SimpleTextCompoundFormat.java:62–104,128–140

**Commits** · `722d95992`

- compound.rs L306 (`crates/lucene-codecs/src/simpletext/compound.rs#L306`) · M55641, M55642

<a id="pcodecs68-pc68_decimal_pattern"></a>
## Pc68 decimal pattern

Require a nonempty zero-only pattern and format an unsigned magnitude with minimum width and optional minus sign. Longer values retain all digits.

Formatter accepts a width directly. Validator covers writer patterns.

**Compared paths** · simpletext/decimal_format.rs:31–53 ↔ SimpleTextDocValuesWriter.java:199–200,281–282,403–417, SimpleTextDocValuesReader.java:290–293

**Commits** · `e4c7ec1f6`

- decimal_format.rs L31 (`crates/lucene-codecs/src/simpletext/decimal_format.rs#L31`) · M55643, M55644

<a id="pcodecs68-pc68_decimal_scan"></a>
## Pc68 decimal scan

Parse decimal prefixes or special values. Skip leading zeros, retain significant ASCII digits, shift the decimal point for a fitting exponent and discard trailing text. Exponent parsing excludes decimals and nested exponents.

Selected ROOT pattern subset excludes Unicode digits.

**Compared paths** · simpletext/decimal_format.rs:77–168 ↔ SimpleTextDocValuesReader.java:290–315, GenSimpleTextDecimalFormat.java:27–55

**Commits** · `e4c7ec1f6`

- decimal_format.rs L77 (`crates/lucene-codecs/src/simpletext/decimal_format.rs#L77`) · M55645, M55646, M55647

<a id="pcodecs68-pc68_decimal_exact"></a>
## Pc68 decimal exact

Strip trailing zeros, reject fractions and nonfinite inputs, accumulate low 64 bits, apply at most 64 powers of ten and add the origin with wrapping arithmetic.

Reproduces the final projection without an arbitrary precision intermediate.

**Compared paths** · simpletext/decimal_format.rs:227–259 ↔ SimpleTextDocValuesReader.java:308–315, GenSimpleTextDecimalFormat.java:53–56

**Commits** · `e4c7ec1f6`

- decimal_format.rs L227 (`crates/lucene-codecs/src/simpletext/decimal_format.rs#L227`) · M55649

<a id="pcodecs68-pc68_decimal_narrow"></a>
## Pc68 decimal narrow

Check whether integral digits fit a signed long including minimum magnitude and signed zero handling. Otherwise parse a double and narrow by truncation and saturation. Integral results narrow by wrapping.

Mode depends on the consuming column.

**Compared paths** · simpletext/decimal_format.rs:173–217,263–308 ↔ SimpleTextDocValuesReader.java:408–416,597–602,619–624, GenSimpleTextDecimalFormat.java:41–50,69–70

**Commits** · `e4c7ec1f6`

- decimal_format.rs L173 (`crates/lucene-codecs/src/simpletext/decimal_format.rs#L173`) · M55648, M55650, M55651, M55652

<a id="pcodecs68-pc68_decimal_fixtures"></a>
## Pc68 decimal fixtures

Assert padding and pattern checks, digit and decimal-point representation, malformed input handling, exponent syntax, exact modular addition, integral narrowing and floating saturation.

Helper probes with manually chosen edge values.

**Compared paths** · simpletext/decimal_format.rs:315–396,437–456 ↔ GenSimpleTextDecimalFormat.java:27–55, SimpleTextDocValuesReader.java:290–315,597–624

**Commits** · `e4c7ec1f6`

- decimal_format.rs L315 (`crates/lucene-codecs/src/simpletext/decimal_format.rs#L315`) · M55653, M55654, M55655, M55656, M55657, M55659

<a id="pcodecs68-pc68_decimal_oracle"></a>
## Pc68 decimal oracle

Read the saved Java table, decode probe hex, compare four textual outcome columns and require more than 40 rows. The generator invokes DecimalFormat with and without BigDecimal mode.

Static review of comparison logic and 53-row fixture.

**Compared paths** · simpletext/decimal_format.rs:401–434 ↔ GenSimpleTextDecimalFormat.java:58–73

**Commits** · `e4c7ec1f6`

- decimal_format.rs L401 (`crates/lucene-codecs/src/simpletext/decimal_format.rs#L401`) · M55658

