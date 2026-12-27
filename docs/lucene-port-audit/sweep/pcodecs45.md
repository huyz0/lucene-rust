# IDVersion writer, index format and IndexedDISI read paths

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs45-pc45_bad_blocks"></a>
## Pc45 bad blocks

Damage a single ID leaf suffix length and the block size in turn, then check that next or an exact seek reports an error.

Local corruption probes do not establish the same exception class in Java.

**Compared paths** · idversion/tests.rs:487–516 ↔ IDVersionSegmentTermsEnumFrame.java:138–171,260–279

**Commits** · `f7ed85112`

- tests.rs L487 (`crates/lucene-codecs/src/idversion/tests.rs#L487`) · M53779

<a id="pcodecs45-pc45_bad_directory"></a>
## Pc45 bad directory

Build field records with an invalid field number, a negative root length and eleven terms for ten documents. Also check a bad directory offset and short input.

Rust checks explicitly where some Java failures rely on assertions or array handling.

**Compared paths** · idversion/tests.rs:520–565 ↔ VersionBlockTreeTermsReader.java:121–152,193–206

**Commits** · `f7ed85112`

- tests.rs L520 (`crates/lucene-codecs/src/idversion/tests.rs#L520`) · M53780, M53781

<a id="pcodecs45-pc45_fields"></a>
## Pc45 fields

Verify that a reader lists the singleton id field and reports one field.

No evidence on ordering with multiple fields.

**Compared paths** · idversion/tests.rs:568–573 ↔ VersionBlockTreeTermsReader.java:225–237

**Commits** · `f7ed85112`

- tests.rs L568 (`crates/lucene-codecs/src/idversion/tests.rs#L568`) · M53782

<a id="pcodecs45-pc45_output"></a>
## Pc45 output

Clone the input descriptors by borrowing field metadata and terms. Emit corresponding .tiv and .tipv headers, field data, directories, offsets and footers.

Rust retains both file buffers in memory. Java writes to Directory outputs whose buffering depends on the implementation.

**Compared paths** · idversion/writer.rs:44–50,129–202 ↔ VersionBlockTreeTermsWriter.java:190–262,885–921

**Commits** · `f7ed85112`

- writer.rs L45 (`crates/lucene-codecs/src/idversion/writer.rs#L45`) · M53783, M53785, M53786

<a id="pcodecs45-pc45_compile"></a>
## Pc45 compile

Encode low pointer flags, floor label and offset with a term flag, and the complemented maximum version. Rust combines child entries into one list for later FST construction.

The raw keys survive into the root list. Java compiles intermediate FSTs and enumerates their paths.

**Compared paths** · idversion/writer.rs:64–68,220–250 ↔ VersionBlockTreeTermsWriter.java:266–278,334–418

**Commits** · `f7ed85112`

- writer.rs L64 (`crates/lucene-codecs/src/idversion/writer.rs#L64`) · M53784, M53788

<a id="pcodecs45-pc45_field_check"></a>
## Pc45 field check

Require documents with frequencies and positions and disallow term vectors when opening the field writer.

Payload validation happens while visiting live occurrences.

**Compared paths** · idversion/writer.rs:270–293 ↔ IDVersionPostingsWriter.java:65–81

**Commits** · `f7ed85112`

- writer.rs L270 (`crates/lucene-codecs/src/idversion/writer.rs#L270`) · M53789

<a id="pcodecs45-pc45_live_postings"></a>
## Pc45 live postings

Require a single live document at frequency one with a position and an eight-byte big-endian version from zero through 2^62−1. Format offending payload bytes for diagnostics. Rust advances payload offsets through deleted documents.

Assumes coherent frequency and position arrays. Rust requires nonempty positions and reads the first payload. Java carries state through a trailing deleted posting.

**Compared paths** · idversion/writer.rs:300–393,621–624 ↔ IDVersionPostingsWriter.java:82–169, PushPostingsWriterBase.java:125–171

**Commits** · `f7ed85112`

- writer.rs L300 (`crates/lucene-codecs/src/idversion/writer.rs#L300`) · M53790, M53795

<a id="pcodecs45-pc45_push"></a>
## Pc45 push

Compare the common prefix with the prior term and close the eligible suffix groups from deepest to shallowest.

Assumes sorted input. Cost follows the shared bytes and number of groups closed.

**Compared paths** · idversion/writer.rs:399–421 ↔ VersionBlockTreeTermsWriter.java:791–827

**Commits** · `f7ed85112`

- writer.rs L399 (`crates/lucene-codecs/src/idversion/writer.rs#L399`) · M53791

<a id="pcodecs45-pc45_floors"></a>
## Pc45 floors

Split at suffix label changes once the minimum is reached and remaining entries exceed the maximum. Replace the pending tail by the first floor block.

The label grouping constrains feasible splits. This is a writer path.

**Compared paths** · idversion/writer.rs:427–501 ↔ VersionBlockTreeTermsWriter.java:453–570

**Commits** · `f7ed85112`

- writer.rs L427 (`crates/lucene-codecs/src/idversion/writer.rs#L427`) · M53792

<a id="pcodecs45-pc45_root"></a>
## Pc45 root

Skip empty fields, flush the root and serialize a byte-input FST with paired outputs and field min and max terms.

Final FST construction must accept the whole index entry list in sorted order.

**Compared paths** · idversion/writer.rs:584–617 ↔ VersionBlockTreeTermsWriter.java:829–873

**Commits** · `f7ed85112`

- writer.rs L584 (`crates/lucene-codecs/src/idversion/writer.rs#L584`) · M53794

<a id="pcodecs45-pc45_host"></a>
## Pc45 host

Rust selects the newer generation for hosts at least 10.6 by comparing major and minor. The string helper splits on dots or hyphens and ignores trailing components.

This host adapter returns its oldest supported generation even for 9.12 and 10.4. Selection alone does not prove these versions can open the result.

**Compared paths** · index_format.rs:27–42,78–108 ↔ Version.java:261–284, Lucene90DocValuesFormat.java:197–203

**Commits** · `3dca853f7`

- index_format.rs L27 (`crates/lucene-codecs/src/index_format.rs#L27`) · M53796, M53797, M53801

<a id="pcodecs45-pc45_format"></a>
## Pc45 format

Normalize setting aliases and map 10.6 to the separate sparse .dvp data and version 3 used by Java. Check round trips, unknown 10.7 setting and the older default.

The version 2 default protects OpenSearch 3.9 compatibility. The explicit setting parser and host selector have distinct accepted inputs.

**Compared paths** · index_format.rs:45–70,111–123 ↔ Lucene90DocValuesFormat.java:197–203

**Commits** · `3dca853f7`

- index_format.rs L45 (`crates/lucene-codecs/src/index_format.rs#L45`) · M53798, M53799, M53800, M53802

<a id="pcodecs45-pc45_cursor_oracle"></a>
## Pc45 cursor oracle

Probe all documents and present documents against decoded sparse, dense, full and mixed blocks including gaps, with and without jump data and ranks at powers 7, 9, 12 and 15.

The oracle uses the Rust materializer and shares some encoding assumptions with the cursor.

**Compared paths** · indexed_disi/tests.rs:18–101 ↔ IndexedDISI.java:116–135,485–543,603–718

**Commits** · `f4c19e6b4`, `eb76a889c`, `03b6c7c59`

- tests.rs L18 (`crates/lucene-codecs/src/indexed_disi/tests.rs#L18`) · M53803, M53804, M53805, M53806, M53807, M53808

<a id="pcodecs45-pc45_cursor_reset"></a>
## Pc45 cursor reset

Expect panics on backward or negative requests. Compare 5000 random lookups after resets and check repeated hits and misses.

Rust adds a restart helper over the forward iterator contract. Repeated restarts can revisit earlier blocks.

**Compared paths** · indexed_disi/tests.rs:110–166 ↔ IndexedDISI.java:331–356,485–494

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L110 (`crates/lucene-codecs/src/indexed_disi/tests.rs#L110`) · M53809, M53810, M53811, M53812

<a id="pcodecs45-pc45_end"></a>
## Pc45 end

Check sentinel rejection, absence past the last populated block and a truncation error at the second access.

The cursor discovers damaged data lazily.

**Compared paths** · indexed_disi/tests.rs:172–199 ↔ IndexedDISI.java:224–235,485–528

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L172 (`crates/lucene-codecs/src/indexed_disi/tests.rs#L172`) · M53813, M53814, M53815

<a id="pcodecs45-pc45_rank_probe"></a>
## Pc45 rank probe

Check four offsets in a 256-byte rank table and compare two probes per power against a plain decode.

Only the second probe jumps and it misses, leaving successful post-jump ordinals unchecked in this fixture.

**Compared paths** · indexed_disi/tests.rs:206–250 ↔ IndexedDISI.java:141–155,701–714,835–854

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L206 (`crates/lucene-codecs/src/indexed_disi/tests.rs#L206`) · M53816, M53817

<a id="pcodecs45-pc45_or_probe"></a>
## Pc45 or probe

Expand the output of bitmap OR and compare it with decoded IDs. Reject undersized output for each shape.

The intended dense portion is filtered away in the successful branch. An unranked dense case reaches the error path.

**Compared paths** · indexed_disi/tests.rs:253–285 ↔ IndexedDISI.java:476–483,626–640,718–736,779–789

**Commits** · `ad3c1ac9f`, `03b6c7c59`

- tests.rs L253 (`crates/lucene-codecs/src/indexed_disi/tests.rs#L253`) · M53818

<a id="pcodecs45-pc45_rank_inputs"></a>
## Pc45 rank inputs

Check rank power round trips and 256 extra bytes at power 9. Exercise rejected negative ID and power 6 writes and malformed dense rank metadata.

Different validation timing can leave an invalid rank undetected until a dense block is used.

**Compared paths** · indexed_disi/tests.rs:288–319,416–455 ↔ IndexedDISI.java:119–129,192–202,331–345

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L288 (`crates/lucene-codecs/src/indexed_disi/tests.rs#L288`) · M53819, M53820, M53821, M53830

<a id="pcodecs45-pc45_plain_bytes"></a>
## Pc45 plain bytes

Assemble little-endian count-minus-one headers and a sentinel by hand for sparse, full, multiple and empty regions.

Independent of the Rust writer but limited to the supplied examples.

**Compared paths** · indexed_disi/tests.rs:323–358,396–413 ↔ IndexedDISI.java:116–135,224–235

**Commits** · `6a7cf62bb`, `03b6c7c59`

- tests.rs L323 (`crates/lucene-codecs/src/indexed_disi/tests.rs#L323`) · M53822, M53823, M53824, M53825, M53828, M53829

<a id="pcodecs45-pc45_dense_bytes"></a>
## Pc45 dense bytes

Hand-built dense blocks test expansion of set bits and skipping the rank area.

The 4096 advertised documents disagree with the four or one actual set bits. Filler ranks cannot validate rank arithmetic.

**Compared paths** · indexed_disi/tests.rs:361–393 ↔ IndexedDISI.java:519–544,701–714

**Commits** · `6a7cf62bb`, `03b6c7c59`

- tests.rs L361 (`crates/lucene-codecs/src/indexed_disi/tests.rs#L361`) · M53826, M53827

<a id="pcodecs45-pc45_order"></a>
## Pc45 order

Require panics for descending and duplicate input document IDs within a block.

Java expects an ascending document iterator. The Rust checks protect a slice-based writer.

**Compared paths** · indexed_disi/tests.rs:459–468 ↔ IndexedDISI.java:204–221

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L459 (`crates/lucene-codecs/src/indexed_disi/tests.rs#L459`) · M53831, M53832

<a id="pcodecs45-pc45_decode_checks"></a>
## Pc45 decode checks

Check ordinal presence and absence, maxDoc just above and equal to the last document, out-of-order sparse and dense data, an invalid high block and a short header.

The Rust materializer validates bounds and ordering independently of the Java forward iterator.

**Compared paths** · indexed_disi/tests.rs:471–518 ↔ IndexedDISI.java:485–542,563–568

**Commits** · `6a7cf62bb`, `88d992b2c`, `03b6c7c59`

- tests.rs L471 (`crates/lucene-codecs/src/indexed_disi/tests.rs#L471`) · M53833, M53834, M53835

<a id="pcodecs45-pc45_shapes"></a>
## Pc45 shapes

Round-trip empty and singleton inputs, cardinalities 4095, 4096, 65535 and 65536, and IDs across a block boundary.

These check the writer against the present decoder thresholds. They lack independent byte assertions on the chosen block shapes.

**Compared paths** · indexed_disi/tests.rs:523–570,699–706 ↔ IndexedDISI.java:116–135,204–235

**Commits** · `b7f7e5fdc`, `03b6c7c59`

- tests.rs L523 (`crates/lucene-codecs/src/indexed_disi/tests.rs#L523`) · M53836, M53837, M53838, M53839, M53840, M53841, M53847

<a id="pcodecs45-pc45_jump_layout"></a>
## Pc45 jump layout

Check four jump slots including a hole and the sentinel, omission for a first-block-only region and the empty case.

Small fixed byte-layout examples do not establish the maximum jump count.

**Compared paths** · indexed_disi/tests.rs:582–628 ↔ IndexedDISI.java:227–266

**Commits** · `536939dfa`, `03b6c7c59`

- tests.rs L582 (`crates/lucene-codecs/src/indexed_disi/tests.rs#L582`) · M53842, M53843

<a id="pcodecs45-pc45_jump_use"></a>
## Pc45 jump use

Use a changed answer after offset corruption and a control without the table to establish that jumps are consulted. Check sentinel clamping and an oversized count.

Rust can fall back to walking when the declared table cannot fit. These examples do not authenticate individual offsets.

**Compared paths** · indexed_disi/tests.rs:635–696 ↔ IndexedDISI.java:372–397,495–517

**Commits** · `536939dfa`, `03b6c7c59`

- tests.rs L635 (`crates/lucene-codecs/src/indexed_disi/tests.rs#L635`) · M53844, M53845, M53846

<a id="pcodecs45-pc45_read_words"></a>
## Pc45 read words

Read little-endian words and signed offsets with slice bounds checks. Derive the byte span of an optional rank table in constant time.

Rust validates rank power on dense use. Java checks it during construction.

**Compared paths** · indexed_disi.rs:84–127 ↔ IndexedDISI.java:331–345,503–526

**Commits** · `eb76a889c`, `536939dfa`

- indexed_disi.rs L84 (`crates/lucene-codecs/src/indexed_disi.rs#L84`) · M53848, M53849, M53850

<a id="pcodecs45-pc45_materialize"></a>
## Pc45 materialize

Expand sparse lists, full ranges and set bits in dense words. Work scales with emitted documents plus headers and 1024 words per dense block. Output memory grows with emitted documents.

This is a Rust full-decode helper. Segment and ordering checks do not enforce dense population counts.

**Compared paths** · indexed_disi.rs:137–224 ↔ IndexedDISI.java:519–545,603–611,698–711

**Commits** · `6a7cf62bb`, `88d992b2c`, `83d4d9810`

- indexed_disi.rs L137 (`crates/lucene-codecs/src/indexed_disi.rs#L137`) · M53851, M53852

<a id="pcodecs45-pc45_or_words"></a>
## Pc45 or words

OR all sparse IDs and dense words into an existing bitmap and fill whole blocks directly. The cursor wrapper reads the complete data independent of current position.

Java advances through a requested range. Rust needs destination space through the highest word written.

**Compared paths** · indexed_disi.rs:234–281,473–475 ↔ IndexedDISI.java:476–483,718–736,779–789

**Commits** · `ad3c1ac9f`, `ea3011c85`

- indexed_disi.rs L234 (`crates/lucene-codecs/src/indexed_disi.rs#L234`) · M53853, M53856

<a id="pcodecs45-pc45_start"></a>
## Pc45 start

Split off eight bytes per positive jump entry and initialize constant-size cursor state over borrowed slices.

If the table would exceed the region Rust treats it as absent.

**Compared paths** · indexed_disi.rs:414–468 ↔ IndexedDISI.java:299–397

**Commits** · `f4c19e6b4`, `536939dfa`

- indexed_disi.rs L414 (`crates/lucene-codecs/src/indexed_disi.rs#L414`) · M53854, M53855

<a id="pcodecs45-pc45_state"></a>
## Pc45 state

Expose current document, reset over borrowed data, and try a same-block exact probe with distinct outcomes for absence and fallback.

The shortcut declines backward or unsuitable probes. The caller must choose an appropriate restart or forward seek.

**Compared paths** · indexed_disi.rs:480–510 ↔ IndexedDISI.java:400–407,485–493

**Commits** · `eb76a889c`, `eb8db87a3`

- indexed_disi.rs L480 (`crates/lucene-codecs/src/indexed_disi.rs#L480`) · M53857, M53858, M53859

<a id="pcodecs45-pc45_window"></a>
## Pc45 window

For a nonempty aligned forward window inside a block, seek to its start and copy dense words, fill a full block window or zero an absent region. Work after seeking is linear in output words with no allocation.

Rust DocValues callers must fall back for sparse blocks and unsupported windows. Java exposes iterator-oriented range operations.

**Compared paths** · indexed_disi.rs:526–562, doc_values.rs:2009,3141 ↔ IndexedDISI.java:476–493,718–736,779–789

**Commits** · `2430df263`

- indexed_disi.rs L526 (`crates/lucene-codecs/src/indexed_disi.rs#L526`) · M53860

