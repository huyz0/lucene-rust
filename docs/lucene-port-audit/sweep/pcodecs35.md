# FST output types and compiler configuration

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs35-pc35_defaults"></a>
## Pc35 defaults

Default skip-final reads and drops final value, unsupported merge returns None.

Java delegates to skipOutput and throws for unsupported merge. Custom final encodings may need explicit skip.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:99–106 ↔ Outputs.java:64–81,93–95

**Commits** · `379a21199`, `f7ed85112`

- fst_compiler.rs L99 (`crates/lucene-codecs/src/fst_compiler.rs#L99`) · M52976, M52977

<a id="pcodecs35-pc35_position"></a>
## Pc35 position

Cursor begins at zero. Set and get position and subtract signed skip without checking until a read.

Rust holds i64 positions versus int on single Java array.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:123–133,154–156 ↔ ReverseBytesReader.java:22–54

**Commits** · `379a21199`

- fst_compiler.rs L123 (`crates/lucene-codecs/src/fst_compiler.rs#L123`) · M52978, M52979, M52980, M52983

<a id="pcodecs35-pc35_byte"></a>
## Pc35 byte

Read then decrement, emit typed error for invalid position and combine two bytes little endian.

Compiler format starts at VERSION_90, no pre-v8 short handling here.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:136–152,241–245 ↔ ReverseBytesReader.java:29–34 DataInput.java:82–86

**Commits** · `379a21199`, `ad013329d`

- fst_compiler.rs L136 (`crates/lucene-codecs/src/fst_compiler.rs#L136`) · M52981, M52982, M52991

<a id="pcodecs35-pc35_run"></a>
## Pc35 run

Validate entire reverse span, return borrowed low-address-first slice or materialize reading order.

Zero length independent of cursor, avoids per-byte boundary checks for valid runs.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:159–184 ↔ ReverseBytesReader.java:35–40

**Commits** · `f7ed85112`, `e9eaa96de`

- fst_compiler.rs L159 (`crates/lucene-codecs/src/fst_compiler.rs#L159`) · M52984, M52985

<a id="pcodecs35-pc35_vint"></a>
## Pc35 vint

Reverse seven-bit accumulation, single checked window or byte fallback, five or nine bytes maximum.

Explicit cap differs on malformed continuations from Java loop. Fast failure leaves cursor unchanged, slow reads advance.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:187–239 ↔ DataInput.java:127–135,205–213 ReverseBytesReader.java:30–34

**Commits** · `379a21199`, `ad013329d`

- fst_compiler.rs L187 (`crates/lucene-codecs/src/fst_compiler.rs#L187`) · M52986, M52987, M52988, M52989, M52990

<a id="pcodecs35-pc35_sequence"></a>
## Pc35 sequence

Compare prefix elementwise, materialize common and suffix slices and concatenate into one capacity-sized vector.

Java can reuse existing views and empty-operand identities.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:248–269 ↔ ByteSequenceOutputs.java:44–111 IntSequenceOutputs.java:43–106 CharSequenceOutputs.java:43–106

**Commits** · `379a21199`, `130521083`

- fst_compiler.rs L248 (`crates/lucene-codecs/src/fst_compiler.rs#L248`) · M52992, M52993, M52994, M52995

<a id="pcodecs35-pc35_length"></a>
## Pc35 length

Convert decoded signed length to usize rejecting negatives.

Rust checks length before reads or skips.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:271–274 ↔ ByteSequenceOutputs.java:121–138 IntSequenceOutputs.java:121–136

**Commits** · `379a21199`, `ad013329d`

- fst_compiler.rs L271 (`crates/lucene-codecs/src/fst_compiler.rs#L271`) · M52996

<a id="pcodecs35-pc35_byte_algebra"></a>
## Pc35 byte algebra

Empty vector identity, generic sequence operations and in-place append on accumulation.

Owned common and residual values, in-place append avoids repeated prefix copies for typed get.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:278–292 ↔ ByteSequenceOutputs.java:44–111,142–145

**Commits** · `379a21199`, `130521083`

- fst_compiler.rs L278 (`crates/lucene-codecs/src/fst_compiler.rs#L278`) · M52997, M52998, M52999, M53000, M53001

<a id="pcodecs35-pc35_byte_io"></a>
## Pc35 byte io

VInt size followed by bytes. Decode reverse run, skip ordinary or final by moving cursor.

Skips defer body bounds check to subsequent read as in Java.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:293–310 ↔ ByteSequenceOutputs.java:114–141 Outputs.java:80–81

**Commits** · `379a21199`, `f7ed85112`

- fst_compiler.rs L293 (`crates/lucene-codecs/src/fst_compiler.rs#L293`) · M53002, M53003, M53004, M53005

<a id="pcodecs35-pc35_positive"></a>
## Pc35 positive

Zero identity and common minimum, wrapping long subtraction and addition.

Valid ordered nonnegative domain, Java also asserts valid inputs.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:315–330 ↔ PositiveIntOutputs.java:42–80

**Commits** · `379a21199`

- fst_compiler.rs L315 (`crates/lucene-codecs/src/fst_compiler.rs#L315`) · M53006, M53007, M53008, M53009

<a id="pcodecs35-pc35_positive_io"></a>
## Pc35 positive io

Encode and read VLong, discard numeric result on either skip.

Writer accepts negative i64 beyond positive domain, nine-byte reader rejects resulting ten-byte run.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:331–342 ↔ PositiveIntOutputs.java:82–94 Outputs.java:64–81

**Commits** · `379a21199`, `f7ed85112`

- fst_compiler.rs L331 (`crates/lucene-codecs/src/fst_compiler.rs#L331`) · M53010, M53011, M53012, M53013

<a id="pcodecs35-pc35_int_algebra"></a>
## Pc35 int algebra

Represent IntsRef with owned vector and empty identity, delegate prefix, residual and concatenation.

Inherits default add_assign, Java add can return a prior reference.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:351–362 ↔ IntSequenceOutputs.java:43–108,146–149

**Commits** · `379a21199`

- fst_compiler.rs L351 (`crates/lucene-codecs/src/fst_compiler.rs#L351`) · M53014, M53015, M53016, M53017

<a id="pcodecs35-pc35_int_io"></a>
## Pc35 int io

Encode length and signed elements as VInts, collect reverse values fallibly.

Inherited skip builds the full vector, Java discards elements directly.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:363–372 ↔ IntSequenceOutputs.java:111–144

**Commits** · `379a21199`

- fst_compiler.rs L363 (`crates/lucene-codecs/src/fst_compiler.rs#L363`) · M53018, M53019

<a id="pcodecs35-pc35_char_algebra"></a>
## Pc35 char algebra

Use UTF-16 units and empty vector identity, common and difference by units and concatenation.

Default accumulation reallocates even on empty suffix.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:381–392 ↔ CharSequenceOutputs.java:43–108,144–147

**Commits** · `379a21199`

- fst_compiler.rs L381 (`crates/lucene-codecs/src/fst_compiler.rs#L381`) · M53020, M53021, M53022, M53023

<a id="pcodecs35-pc35_char_io"></a>
## Pc35 char io

VInt count followed by VInt code units, narrow each result to u16 like Java char cast.

No transcoding. Inherited skip collects discarded vector.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:393–404 ↔ CharSequenceOutputs.java:111–142

**Commits** · `379a21199`

- fst_compiler.rs L393 (`crates/lucene-codecs/src/fst_compiler.rs#L393`) · M53024, M53025

<a id="pcodecs35-pc35_none"></a>
## Pc35 none

All operations return the sole unit value, no bytes read or written and duplicate keys merge.

Unit replaces singleton identity.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:414–424 ↔ NoOutputs.java:51–91

**Commits** · `379a21199`

- fst_compiler.rs L414 (`crates/lucene-codecs/src/fst_compiler.rs#L414`) · M53026, M53027, M53028, M53029, M53030, M53031, M53032

<a id="pcodecs35-pc35_pair"></a>
## Pc35 pair

Combine empty, common, subtraction, addition and in-place addition independently on each component.

Value equality replaces identity canonicalization. Component append costs carry through.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:429–456 ↔ PairOutputs.java:69–92,118–141

**Commits** · `379a21199`, `130521083`

- fst_compiler.rs L429 (`crates/lucene-codecs/src/fst_compiler.rs#L429`) · M53033, M53034, M53035, M53036, M53037

<a id="pcodecs35-pc35_pair_io"></a>
## Pc35 pair io

Write and read first component then second. Delegate skip in same order including final pair.

Skip cost follows component types.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:457–472 ↔ PairOutputs.java:144–161 Outputs.java:80–81

**Commits** · `379a21199`, `f7ed85112`

- fst_compiler.rs L457 (`crates/lucene-codecs/src/fst_compiler.rs#L457`) · M53038, M53039, M53040, M53041

<a id="pcodecs35-pc35_options"></a>
## Pc35 options

Default suffix budget 32 MiB, fixed arcs enabled, factor one, current format. Validate nonnegative budget and v8 to current version.

Rust rejects NaN budget. Java comparison accepts NaN then disables sharing.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:508–550 ↔ FSTCompiler.java:245–250,280–296,329–346

**Commits** · `379a21199`

- fst_compiler.rs L508 (`crates/lucene-codecs/src/fst_compiler.rs#L508`) · M53042, M53043, M53044, M53045, M53046

<a id="pcodecs35-pc35_build"></a>
## Pc35 build

Initialize ten frontier nodes, lazy padding byte, scratch buffers and optional suffix sharing. Node starts empty and nonfinal at its depth.

Rust stores on-heap body, Java also offers external DataOutput. Empty Vec delays arc allocation.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:553–585,606–613 ↔ FSTCompiler.java:158–193,301–313,350–363,1076–1095

**Commits** · `379a21199`, `690b512c4`

- fst_compiler.rs L553 (`crates/lucene-codecs/src/fst_compiler.rs#L553`) · M53047, M53048

<a id="pcodecs35-pc35_budget"></a>
## Pc35 budget

Initialize primary generation, no fallback, MiB converted with long saturation. Estimate packed widths with a one-bit floor.

Hash map retains resolved arc keys while budget approximates Java packed storage.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:629–664 ↔ NodeHash.java:63–78,152–178,245–250 PackedInts.java:778–791

**Commits** · `379a21199`, `690b512c4`

- fst_compiler.rs L629 (`crates/lucene-codecs/src/fst_compiler.rs#L629`) · M53049, M53050, M53051

<a id="pcodecs35-pc35_grow"></a>
## Pc35 grow

Zero special case, add one eighth or three then align to eight using 31-bit mask.

Java clamps near maximum array length before alignment. Rust can undersize large fixed nodes.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:669–675 ↔ ArrayUtil.java:134–185 FSTCompiler.java:1172–1179

**Commits** · `379a21199`

- fst_compiler.rs L669 (`crates/lucene-codecs/src/fst_compiler.rs#L669`) · M53052

<a id="pcodecs35-pc35_stats"></a>
## Pc35 stats

Count implicit final node, arcs, layout choices and bytes including pending pad.

Size counts serialized bytes only, separate from compiler memory.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:748–761 ↔ FSTCompiler.java:132–134,370–377,1043–1045

**Commits** · `379a21199`

- fst_compiler.rs L748 (`crates/lucene-codecs/src/fst_compiler.rs#L748`) · M53053, M53054

<a id="pcodecs35-pc35_labels"></a>
## Pc35 labels

Reject negative labels and widths above byte or unsigned short, allow all nonnegative i32 for BYTE4.

Stronger than Java assertions. Aggregate label range needs separate validation.

**Compared paths** · lucene-codecs/src/fst_compiler.rs:763–777 ↔ FSTCompiler.java:579–590

**Commits** · `379a21199`

- fst_compiler.rs L763 (`crates/lucene-codecs/src/fst_compiler.rs#L763`) · M53055

