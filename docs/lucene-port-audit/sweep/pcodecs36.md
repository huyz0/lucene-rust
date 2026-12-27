# FST node construction and typed enumeration

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs36-pc36_input"></a>
## Pc36 input

Byte wrapper widens labels. Ordered add freezes divergent tail, appends frontier arcs and pushes old residual onto children and final output. Empty and duplicate use merge.

Rust validates order and labels and probes duplicate merge support first. Cost depends on output ownership.

**Compared paths** · fst_compiler.rs:780–881 vs FSTCompiler.java:844–939,1146–1156

**Commits** · `379a21199`

- fst_compiler.rs L780 (`crates/lucene-codecs/src/fst_compiler.rs#L780`) · M53056, M53057, M53058

<a id="pcodecs36-pc36_freeze"></a>
## Pc36 freeze

Walk backwards replacing last parent edge with compiled address, preserving final residual. Clear compiled scratch and retain capacity.

Single active input path, former maximum depth can persist.

**Compared paths** · fst_compiler.rs:886–932 vs FSTCompiler.java:379–410,813–834

**Commits** · `379a21199`

- fst_compiler.rs L886 (`crates/lucene-codecs/src/fst_compiler.rs#L886`) · M53059, M53060

<a id="pcodecs36-pc36_hash"></a>
## Pc36 hash

Match ordered arc tuples including finality and both outputs. Reuse current hit or promote old generation, insert cloned key on miss.

Serialized size accounting differs from owned tuple storage.

**Compared paths** · fst_compiler.rs:937–987 vs FSTCompiler.java:379–410 and NodeHash.java

**Commits** · `379a21199`

- fst_compiler.rs L937 (`crates/lucene-codecs/src/fst_compiler.rs#L937`) · M53061

<a id="pcodecs36-pc36_layout"></a>
## Pc36 layout

Shallow and deep fanout thresholds gate fixed arcs. Grow scratch to fit writes and encode one byte, little endian short or variable integer.

Capacity reuse depends on widest node.

**Compared paths** · fst_compiler.rs:989–1013 vs FSTCompiler.java:579–615

**Commits** · `379a21199`

- fst_compiler.rs L989 (`crates/lucene-codecs/src/fst_compiler.rs#L989`) · M53062, M53063, M53064

<a id="pcodecs36-pc36_flags"></a>
## Pc36 flags

Encode last, stop, final and optional payloads. Elide adjacent targets only on lists. Measure widths and reverse selected form before append.

Full signed span boundary discussed separately.

**Compared paths** · fst_compiler.rs:1020–1133 vs FSTCompiler.java:425–572

**Commits** · `379a21199`

- fst_compiler.rs L1020 (`crates/lucene-codecs/src/fst_compiler.rs#L1020`) · M53065

<a id="pcodecs36-pc36_credit"></a>
## Pc36 credit

Compare bitmap plus initial label and stripped slots against scaled packed size. Charge or save running credit, round presence span to bytes.

Signed size arithmetic assumes representable inputs.

**Compared paths** · fst_compiler.rs:1138–1161,1320–1322 vs FSTCompiler.java:610–648 and FST.java:575

**Commits** · `379a21199`

- fst_compiler.rs L1138 (`crates/lucene-codecs/src/fst_compiler.rs#L1138`) · M53066, M53071

<a id="pcodecs36-pc36_packed"></a>
## Pc36 packed

Move variable records backwards into fixed stride via overlapping copies and prepend type, count and stride.

Unused padding has no label semantics.

**Compared paths** · fst_compiler.rs:1169–1197 vs FSTCompiler.java:651–699

**Commits** · `379a21199`

- fst_compiler.rs L1169 (`crates/lucene-codecs/src/fst_compiler.rs#L1169`) · M53067

<a id="pcodecs36-pc36_bitmap"></a>
## Pc36 bitmap

Keep only initial label in compacted records. Emit presence bits low first across gaps unless continuous.

Additional staging copy isolated separately.

**Compared paths** · fst_compiler.rs:1203–1284 vs FSTCompiler.java:727–812

**Commits** · `379a21199`

- fst_compiler.rs L1203 (`crates/lucene-codecs/src/fst_compiler.rs#L1203`) · M53068, M53069

<a id="pcodecs36-pc36_finish"></a>
## Pc36 finish

Freeze to root, distinguish no mapping from accepted empty, take bytes and serialize reversed empty output, width, address and length with current version.

Version gate controls layout. Finished compiler is single use.

**Compared paths** · fst_compiler.rs:1290–1350 vs FSTCompiler.java:995–1015 and FST.java:1214

**Commits** · `379a21199`

- fst_compiler.rs L1290 (`crates/lucene-codecs/src/fst_compiler.rs#L1290`) · M53070, M53072

<a id="pcodecs36-pc36_floorfixtures"></a>
## Pc36 floorfixtures

Seeded sorted unique keys with digit prefixes, optional empty and varied expansion factor. Compare scrambled probes to reverse scan with triple ordinal outputs.

Seeds vary alongside factors.

**Compared paths** · fst_util/fst_enum/tests.rs:8–91 vs FSTEnum.java:318–638

**Commits** · `03b6c7c59`

- tests.rs L8 (`crates/lucene-codecs/src/fst_util/fst_enum/tests.rs#L8`) · M53073, M53074, M53075

<a id="pcodecs36-pc36_intfixtures"></a>
## Pc36 intfixtures

Scale labels across three widths, compare reverse probes to binary search. Singleton checks include empty and depth 32.

Largest singleton 0x10ffff below signed maximum.

**Compared paths** · fst_util/fst_enum/tests.rs:94–201 vs IntsRefFSTEnum.java:43–109

**Commits** · `03b6c7c59`

- tests.rs L94 (`crates/lucene-codecs/src/fst_util/fst_enum/tests.rs#L94`) · M53076, M53077

<a id="pcodecs36-pc36_errors"></a>
## Pc36 errors

Clear body to force traversal failures. Invalidate positioned current on miss, end or corrupt root for both wrappers, restore root and reseek.

Explicit internal reset in corruption fixture.

**Compared paths** · fst_util/fst_enum/tests.rs:204–284 vs FSTEnum.java:96–119,640–685

**Commits** · `03b6c7c59`

- tests.rs L204 (`crates/lucene-codecs/src/fst_util/fst_enum/tests.rs#L204`) · M53078, M53079

<a id="pcodecs36-pc36_labels"></a>
## Pc36 labels

Use END after target, read and update current via label conversion. Identity for signed integers, narrow for byte adapter.

Byte enumeration assumes byte range.

**Compared paths** · fst_util/fst_enum.rs:24–34,210–227 vs BytesRefFSTEnum.java:93–109 and IntsRefFSTEnum.java:93–109

**Commits** · `ac04e49f8`

- fst_enum.rs L24 (`crates/lucene-codecs/src/fst_util/fst_enum.rs#L24`) · M53080, M53081, M53082, M53091, M53092, M53093

<a id="pcodecs36-pc36_state"></a>
## Pc36 state

Initialize root, route next and three seek forms to internal traversal. Return borrowed key skipping sentinel and output at depth. Copy targets into reusable vector.

Capacity tracks largest probe.

**Compared paths** · fst_util/fst_enum.rs:132–204 vs BytesRefFSTEnum.java:43–89

**Commits** · `ac04e49f8`

- fst_enum.rs L132 (`crates/lucene-codecs/src/fst_util/fst_enum.rs#L132`) · M53083, M53084, M53085, M53086, M53087, M53088, M53089, M53090

<a id="pcodecs36-pc36_stack"></a>
## Pc36 stack

Grow arc, label and output storage on descent and combine parent output with arc value per level.

Output algebra determines retained payload.

**Compared paths** · fst_util/fst_enum.rs:230–261 vs FSTEnum.java:686–755

**Commits** · `ac04e49f8`

- fst_enum.rs L230 (`crates/lucene-codecs/src/fst_util/fst_enum.rs#L230`) · M53094, M53095, M53096

<a id="pcodecs36-pc36_walk"></a>
## Pc36 walk

Read child or sibling via reverse reader. Rewind common prefix, reset first on backward move, climb last arcs then push first. Zero depth restarts.

Wrapping difference reproduces Java extreme label issue.

**Compared paths** · fst_util/fst_enum.rs:266–322 vs FSTEnum.java:67–119

**Commits** · `ac04e49f8`

- fst_enum.rs L266 (`crates/lucene-codecs/src/fst_util/fst_enum.rs#L266`) · M53097, M53098, M53099, M53100

<a id="pcodecs36-pc36_match"></a>
## Pc36 match

Dispatch by node layout, accumulate equal edge then descend unless END. Exact uses target lookup and resets first on miss.

Cursor result requires terminal acceptance.

**Compared paths** · fst_util/fst_enum.rs:327–359,498–544 vs FSTEnum.java:123–163,318–359,640–685

**Commits** · `ac04e49f8`

- fst_enum.rs L327 (`crates/lucene-codecs/src/fst_util/fst_enum.rs#L327`) · M53101, M53102, M53109, M53110

<a id="pcodecs36-pc36_ceil"></a>
## Pc36 ceil

Continuous offset widened before subtraction, direct bitmap chooses present or successor slot. Beyond range rolls back.

Gap cost depends on next present bit.

**Compared paths** · fst_util/fst_enum.rs:362–420 vs FSTEnum.java:164–224

**Commits** · `ac04e49f8`

- fst_enum.rs L362 (`crates/lucene-codecs/src/fst_util/fst_enum.rs#L362`) · M53103, M53104

<a id="pcodecs36-pc36_ceilfork"></a>
## Pc36 ceilfork

Binary insertion slot or list scan finds first greater edge. On overflow climb last siblings until next fork and take minimum suffix.

Linear scan confined to list node.

**Compared paths** · fst_util/fst_enum.rs:425–493 vs FSTEnum.java:225–317,433–456

**Commits** · `ac04e49f8`

- fst_enum.rs L425 (`crates/lucene-codecs/src/fst_util/fst_enum.rs#L425`) · M53105, M53106, M53107, M53108

<a id="pcodecs36-pc36_floor"></a>
## Pc36 floor

Select high endpoint, previous present bit or predecessor from negative insertion result. Below range backtracks.

Near lower edge requires ancestor search.

**Compared paths** · fst_util/fst_enum.rs:547–632 vs FSTEnum.java:360–432,557–589

**Commits** · `ac04e49f8`

- fst_enum.rs L547 (`crates/lucene-codecs/src/fst_util/fst_enum.rs#L547`) · M53111, M53112, M53113

<a id="pcodecs36-pc36_scan"></a>
## Pc36 scan

Peek next label before advancing. Reset and scan for strict predecessor on rollback then take greatest suffix.

May revisit siblings.

**Compared paths** · fst_util/fst_enum.rs:635–691 vs FSTEnum.java:590–638

**Commits** · `ac04e49f8`

- fst_enum.rs L635 (`crates/lucene-codecs/src/fst_util/fst_enum.rs#L635`) · M53114, M53115, M53116

<a id="pcodecs36-pc36_ancestor"></a>
## Pc36 ancestor

Reopen ancestor first arc and locate predecessor via direct bit, continuous index minus one or packed index minus one or negative insertion conversion.

First slot retained for index one.

**Compared paths** · fst_util/fst_enum.rs:696–798 vs FSTEnum.java:457–556

**Commits** · `ac04e49f8`

- fst_enum.rs L696 (`crates/lucene-codecs/src/fst_util/fst_enum.rs#L696`) · M53117, M53118, M53119, M53120

<a id="pcodecs36-pc36_extreme"></a>
## Pc36 extreme

Iterate extreme child edges to END with output accumulation and current label updates.

Assumes acyclic body.

**Compared paths** · fst_util/fst_enum.rs:804–835 vs FSTEnum.java:707–748

**Commits** · `ac04e49f8`

- fst_enum.rs L804 (`crates/lucene-codecs/src/fst_util/fst_enum.rs#L804`) · M53121, M53122

<a id="pcodecs36-pc36_count"></a>
## Pc36 count

Count native words and remaining bytes with wrapping total. Cold helper boxes corruption details.

Bit count independent of endianness. Error representation Rust specific.

**Compared paths** · fst_util.rs:31–55 vs FST.java:718–746

**Commits** · `e9eaa96de`

- fst_util.rs L31 (`crates/lucene-codecs/src/fst_util.rs#L31`) · M53123, M53124

<a id="pcodecs36-pc36_arc"></a>
## Pc36 arc

Initialize neutral fields, replace output while cloning next final value, expose borrowed outputs and scalar label, address, flags, stride and last and final bits.

Projection preserves traversal data.

**Compared paths** · fst_util.rs:77–141 vs FST.java:150–260

**Commits** · `379a21199`

- fst_util.rs L77 (`crates/lucene-codecs/src/fst_util.rs#L77`) · M53125, M53126, M53127, M53128, M53129, M53130, M53131, M53132, M53133, M53134, M53135

