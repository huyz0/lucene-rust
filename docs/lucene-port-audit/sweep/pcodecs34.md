# FST enumeration and compiler fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs34-pc34_enum_descent"></a>
## Pc34 enum descent

Store labels by depth. Descend through first or last children until the synthetic accepting arc, accumulating byte outputs and checking decreasing node addresses.

The cursor owns cumulative outputs along the path.

**Compared paths** · fst.rs:2294–2356 ↔ FSTEnum.java:707–747, BytesRefFSTEnum.java:106–114

**Commits** · `6d87ed7e9`, `c6e8ed1a7`, `fd8523062`, `eb76a889c`

- fst.rs L2294 (`crates/lucene-codecs/src/fst.rs#L2294`) · M52896, M52897, M52898

<a id="pcodecs34-pc34_enum_rewind"></a>
## Pc34 enum rewind

Compare current and target labels through their common prefix. Start from root initially, reset to the first outgoing arc for a backward move and retain the current arc for a forward move.

Empty sets return early. Java subtracts labels while Rust compares directly, including END_LABEL.

**Compared paths** · fst.rs:2369–2432 ↔ FSTEnum.java:67–94, IntsRefFSTEnum.java:91–109

**Commits** · `c6e8ed1a7`, `fd8523062`, `eb76a889c`

- fst.rs L2369 (`crates/lucene-codecs/src/fst.rs#L2369`) · M52899, M52900, M52901

<a id="pcodecs34-pc34_enum_rollback"></a>
## Pc34 enum rollback

For a ceiling, find the nearest fork with an available next sibling and descend to its minimum. For a floor, find the greatest smaller child on the nearest eligible ancestor and descend to its maximum.

Array predecessors use encoding-specific lookup. Variable lists can require rescanning labels.

**Compared paths** · fst.rs:2443–2518 ↔ FSTEnum.java:433–556

**Commits** · `c6e8ed1a7`

- fst.rs L2443 (`crates/lucene-codecs/src/fst.rs#L2443`) · M52902, M52903

<a id="pcodecs34-pc34_enum_ceil_list"></a>
## Pc34 enum ceil list

Exact arcs append output and descend unless the target ended. Shared finish routines install the selected arc and complete the path in ascending or descending direction.

List search scans forward or rolls back at its final arc.

**Compared paths** · fst.rs:2528–2574 ↔ FSTEnum.java:274–314,707–747

**Commits** · `c6e8ed1a7`

- fst.rs L2528 (`crates/lucene-codecs/src/fst.rs#L2528`) · M52904, M52905, M52906, M52907

<a id="pcodecs34-pc34_enum_ceil_array"></a>
## Pc34 enum ceil array

Use a packed binary insertion point, a presence-bit successor and population count, or a continuous label offset. Roll back when the requested label exceeds the range.

A synthetic accepting arc uses list dispatch. A missing required presence bit produces an error.

**Compared paths** · fst.rs:2576–2694 ↔ FSTEnum.java:123–273

**Commits** · `c6e8ed1a7`, `eb76a889c`

- fst.rs L2576 (`crates/lucene-codecs/src/fst.rs#L2576`) · M52908, M52909, M52910, M52911

<a id="pcodecs34-pc34_enum_floor_list"></a>
## Pc34 enum floor list

Peek at the next label before advancing. If the current label overshoots, reopen earlier parents until a smaller child exists and scan to the last label below the target.

This backtracking branch uses the generic reader even if an ancestor has fixed-size arcs.

**Compared paths** · fst.rs:2698–2748 ↔ FSTEnum.java:590–639

**Commits** · `c6e8ed1a7`

- fst.rs L2698 (`crates/lucene-codecs/src/fst.rs#L2698`) · M52912, M52913

<a id="pcodecs34-pc34_enum_floor_array"></a>
## Pc34 enum floor array

Take the slot preceding a failed binary lookup, the prior set bit in a direct-addressed node, or the continuous slot by subtraction. Backtrack or select the final child for out-of-range requests.

Missing mandatory predecessors produce a corruption error.

**Compared paths** · fst.rs:2750–2879 ↔ FSTEnum.java:318–427,557–588

**Commits** · `c6e8ed1a7`, `eb76a889c`

- fst.rs L2750 (`crates/lucene-codecs/src/fst.rs#L2750`) · M52914, M52915, M52916, M52917

<a id="pcodecs34-pc34_enum_exact"></a>
## Pc34 enum exact

After rewinding, find each target arc directly. A missing label resets that depth to the first child and stops. Acceptance returns owned labels and accumulated output.

Java reuses the result holder.

**Compared paths** · fst.rs:2890–2936 ↔ FSTEnum.java:642–681, BytesRefFSTEnum.java:116–124

**Commits** · `c6e8ed1a7`, `fd8523062`

- fst.rs L2890 (`crates/lucene-codecs/src/fst.rs#L2890`) · M52918, M52919

<a id="pcodecs34-pc34_enum_forward"></a>
## Pc34 enum forward

Start at the root or pop final siblings, advance one sibling and descend by first arcs. The done flag prevents restarting after exhaustion.

The label API and standard byte Iterator have different result types on the same cursor.

**Compared paths** · fst.rs:2941–2986,3038–3044,3108–3114 ↔ FSTEnum.java:96–117, BytesRefFSTEnum.java:53–57

**Commits** · `6d87ed7e9`, `fd8523062`

- fst.rs L2941 (`crates/lucene-codecs/src/fst.rs#L2941`) · M52920, M52924, M52929

<a id="pcodecs34-pc34_enum_label_seek"></a>
## Pc34 enum label seek

Own the target and set its length. A failed seek marks iteration done and a later successful seek repositions it.

Deliberate iterator semantics. Java can restart from depth zero on the next call.

**Compared paths** · fst.rs:3000–3032 ↔ IntsRefFSTEnum.java:59–89, FSTEnum.java:96–103

**Commits** · `fd8523062`, `c6e8ed1a7`

- fst.rs L3000 (`crates/lucene-codecs/src/fst.rs#L3000`) · M52921, M52922, M52923

<a id="pcodecs34-pc34_enum_byte_seek"></a>
## Pc34 enum byte seek

Widen input bytes to integer labels, use the shared search, then narrow the returned labels to bytes. Each conversion walks its full key independently of the prefix reused by the search.

These methods assume BYTE1. The type guard is on the byte iterator constructor.

**Compared paths** · fst.rs:3053–3103 ↔ BytesRefFSTEnum.java:59–124

**Commits** · `fd8523062`

- fst.rs L3053 (`crates/lucene-codecs/src/fst.rs#L3053`) · M52925, M52926, M52927, M52928

<a id="pcodecs34-pc34_whole_trie"></a>
## Pc34 whole trie

Check strict input order and insert all byte keys into ordered child maps. Resolve descendants recursively and reuse matching arc signatures including final output and child addresses. Append arcs in descending order and reverse their bytes for reverse reading.

This simplified helper can represent an empty key set. The incremental compiler is a separate public implementation.

**Compared paths** · fst.rs:3183–3376 ↔ FSTCompiler.java:379–411,813–940,995–1015

**Commits** · `1203cb8ff`, `9293de68f`, `188c067de`

- fst.rs L3183 (`crates/lucene-codecs/src/fst.rs#L3183`) · M52930, M52931, M52932, M52933

<a id="pcodecs34-pc34_fst_save"></a>
## Pc34 fst save

Emit current format metadata, reverse the length-framed empty output if present, encode input type, start node and size, then copy the body.

The operation preserves the incoming body encoding.

**Compared paths** · fst.rs:3383–3416 ↔ FST.java:524–527,1213–1252

**Commits** · `1203cb8ff`, `fd8523062`

- fst.rs L3383 (`crates/lucene-codecs/src/fst.rs#L3383`) · M52934

<a id="pcodecs34-pc34_byte_payload_protocol"></a>
## Pc34 byte payload protocol

Define the empty value and byte payload conversions. Decode forward variable-length integers by consuming seven-bit groups with bounds on input access and shift count. Return consumed length or a corruption error.

These inner payloads are independent of the reverse reader. The shifts alone do not enforce canonical encoding.

**Compared paths** · fst.rs:3493–3567 ↔ Outputs.java:49–88, DataInput.java:127–135,205–213

**Commits** · `bcde467eb`, `eb76a889c`

- fst.rs L3493 (`crates/lucene-codecs/src/fst.rs#L3493`) · M52935, M52936, M52937, M52938, M52939, M52940

<a id="pcodecs34-pc34_payload_scalar"></a>
## Pc34 payload scalar

Zero maps to no integer payload. Positive values use a forward variable-length long with full-consumption checks. Byte payloads are cloned unchanged.

The simplified builder wraps the integer bytes in byte-sequence framing. Nonnegative input is a precondition.

**Compared paths** · fst.rs:3580–3630 ↔ PositiveIntOutputs.java:83–106, ByteSequenceOutputs.java:115–131

**Commits** · `bcde467eb`, `eb76a889c`

- fst.rs L3580 (`crates/lucene-codecs/src/fst.rs#L3580`) · M52941, M52942, M52943, M52944, M52945, M52946

<a id="pcodecs34-pc34_payload_pairs"></a>
## Pc34 payload pairs

Construct component identities. Omit both empty components or prefix the first component with its length, then append the second. Decode with checked split bounds and component decoders.

Rust-specific inner encoding. Java writes each component directly using its own codec.

**Compared paths** · fst.rs:3660–3703 ↔ PairOutputs.java:144–166

**Commits** · `bcde467eb`, `eb76a889c`

- fst.rs L3660 (`crates/lucene-codecs/src/fst.rs#L3660`) · M52947, M52948, M52949

<a id="pcodecs34-pc34_typed_adapter"></a>
## Pc34 typed adapter

Stage copied byte keys with encoded payloads, then build the byte trie. Decode an accepted output after ordinary lookup and propagate absence or errors.

Distinct from generic FstOutputs and TypedFst.

**Compared paths** · fst.rs:3710–3728 ↔ FSTCompiler.java:847–940, Util.java:73–95

**Commits** · `bcde467eb`, `eb76a889c`

- fst.rs L3710 (`crates/lucene-codecs/src/fst.rs#L3710`) · M52950, M52951

<a id="pcodecs34-pc34_int_adapter"></a>
## Pc34 int adapter

Encode nonnegative integers as four big-endian bytes preserving unsigned lexicographic order. Reject negative input by assertion. Validate four-byte alignment on decode. Stage transformed keys and cloned values before typed construction.

The helper builds a BYTE1 FST. Java supports native integer labels.

**Compared paths** · fst.rs:3801–3853 ↔ FSTCompiler.java:579–590,847–894

**Commits** · `cc4c87f55`, `eb76a889c`

- fst.rs L3801 (`crates/lucene-codecs/src/fst.rs#L3801`) · M52952, M52953, M52954

<a id="pcodecs34-pc34_int_seek"></a>
## Pc34 int seek

For exact, ceiling and floor searches encode the target once for the byte adapter, delegate, then decode successful keys. Forward iteration decodes the same four-byte groups and preserves output bytes.

Requires keys built for this adapter. Errors can arise during iteration or key conversion.

**Compared paths** · fst.rs:3870–3904 ↔ IntsRefFSTEnum.java:53–124

**Commits** · `cc4c87f55`, `eb76a889c`

- fst.rs L3870 (`crates/lucene-codecs/src/fst.rs#L3870`) · M52955, M52956, M52957, M52958

<a id="pcodecs34-pc34_compiler_algebra_tests"></a>
## Pc34 compiler algebra tests

Compile byte-key samples generically. Check scalar and sequence prefix algebra, pair reconstruction, unsupported merge, reversal of serialized outputs, cursor exhaustion and an extra failing byte read.

Fixed examples with shared buffer order. These are test intentions only.

**Compared paths** · fst_compiler/tests.rs:4–78 ↔ Outputs.java:41–88, PairOutputs.java:118–154, NoOutputs.java:52–95

**Commits** · `379a21199`, `03b6c7c59`

- tests.rs L4 (`crates/lucene-codecs/src/fst_compiler/tests.rs#L4`) · M52959, M52960

<a id="pcodecs34-pc34_compiler_guard_tests"></a>
## Pc34 compiler guard tests

Probe a long continuation run, negative length, reverse short and skip. Check RAM and version bounds, label widths, input ordering, duplicate handling and empty compilation.

Some Java writer conditions are assertions while Rust checks returned errors.

**Compared paths** · fst_compiler/tests.rs:81–127 ↔ DataInput.java:82–85,205–213, FSTCompiler.java:280–285,336–343,579–590,847–867,995–1004

**Commits** · `379a21199`, `03b6c7c59`

- tests.rs L81 (`crates/lucene-codecs/src/fst_compiler/tests.rs#L81`) · M52961, M52962

<a id="pcodecs34-pc34_compiler_prefix_test"></a>
## Pc34 compiler prefix test

Compile four weighted prefix-related words. Check root address and serialization overhead. Separately check start, padding and saved suffix for an empty key with nonempty output.

The two inputs have different assertions.

**Compared paths** · fst_compiler/tests.rs:130–146 ↔ FSTCompiler.java:379–390,902–936, FST.java:1213–1252

**Commits** · `379a21199`, `03b6c7c59`

- tests.rs L130 (`crates/lucene-codecs/src/fst_compiler/tests.rs#L130`) · M52963

<a id="pcodecs34-pc34_compiler_empty_test"></a>
## Pc34 compiler empty test

Save and reopen empty and nonempty keys together. Check both outputs and a zero-length reversed read before the first byte.

This probes the typed reader's zero-length boundary.

**Compared paths** · fst_compiler/tests.rs:149–169 ↔ FST.java:455–477, ByteSequenceOutputs.java:121–131

**Commits** · `f7ed85112`, `03b6c7c59`

- tests.rs L149 (`crates/lucene-codecs/src/fst_compiler/tests.rs#L149`) · M52964

<a id="pcodecs34-pc34_compiler_fixed_test"></a>
## Pc34 compiler fixed test

Merge duplicate empty and single-byte keys. Check second compilation, counts, one fixed node, body length and sample allocation and bit-width helpers.

The count assertion accepts either binary search or direct addressing.

**Compared paths** · fst_compiler/tests.rs:172–203 ↔ NoOutputs.java:73–90, FSTCompiler.java:539–554,928–936,995–1015

**Commits** · `379a21199`, `03b6c7c59`

- tests.rs L172 (`crates/lucene-codecs/src/fst_compiler/tests.rs#L172`) · M52965

<a id="pcodecs34-pc34_compiler_algebra"></a>
## Pc34 compiler algebra

Provide identity, common prefix, subtraction and addition for output pushing. Default in-place addition replaces the prior value with the computed sum.

Implementations can specialize appends. Equality represents Java's singleton identity convention.

**Compared paths** · fst_compiler.rs:68–79 ↔ Outputs.java:39–47,84–88

**Commits** · `379a21199`, `130521083`

- fst_compiler.rs L68 (`crates/lucene-codecs/src/fst_compiler.rs#L68`) · M52966, M52967, M52968, M52969, M52970

<a id="pcodecs34-pc34_compiler_wire"></a>
## Pc34 compiler wire

Require ordinary writes and reverse reads. Default final encoding and decoding delegate to these methods. The default skip decodes then discards one value.

Specialized implementations can skip without materializing the output.

**Compared paths** · fst_compiler.rs:81–95 ↔ Outputs.java:49–74

**Commits** · `379a21199`, `f7ed85112`

- fst_compiler.rs L81 (`crates/lucene-codecs/src/fst_compiler.rs#L81`) · M52971, M52972, M52973, M52974, M52975

