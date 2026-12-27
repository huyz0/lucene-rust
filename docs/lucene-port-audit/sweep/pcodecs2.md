# Automaton construction and legacy quantized vectors

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs2-live-byte"></a>
## Live byte

Find next live byte strictly above threshold. Rebuild nondead runs by stepping all 256 bytes.

Lookup linear in runs. Reconstruction scans alphabet instead of using stored transitions.

**Compared paths** · Automaton.java:488–505 Operations.java:398–442 and lucene-codecs/src/automaton.rs:323–357

**Commits** · `7867edc49`, `6ab95984d`

- automaton.rs L323 (`crates/lucene-codecs/src/automaton.rs#L323`) · M50436, M50437

<a id="pcodecs2-intersection"></a>
## Intersection

Intern reachable pairs and intersect ordered ranges. Require both accept and remove nonproductive states.

Two-pointer merge on deterministic rows rebuilt per pair. Product limit returns None.

**Compared paths** · Operations.java:398–442 and lucene-codecs/src/automaton.rs:364–412

**Commits** · `6ab95984d`

- automaton.rs L364 (`crates/lucene-codecs/src/automaton.rs#L364`) · M50438

<a id="pcodecs2-all-language"></a>
## All language

Compare suffix languages to canonical UTF-8 by reverse mismatch propagation. Collapse total start to one byte loop for ALL.

Java tests alphabet coverage directly. Extra cold product work for finite examples.

**Compared paths** · CompiledAutomaton.java:179–196 Operations.java:874–896 and lucene-codecs/src/automaton.rs:419–503,533–541,789–799

**Commits** · `6ab95984d`

- automaton.rs L419 (`crates/lucene-codecs/src/automaton.rs#L419`) · M50439, M50440, M50443, M50472

<a id="pcodecs2-compiled-size"></a>
## Compiled size

Add one byte per totality flag to table estimate.

Underlying estimate omits live range and offset arrays.

**Compared paths** · CompiledAutomaton.java:553–565 RunAutomaton.java:206–212 and lucene-codecs/src/automaton.rs:127–133,519–521

**Commits** · `886b61bd4`

- automaton.rs L519 (`crates/lucene-codecs/src/automaton.rs#L519`) · M50441

<a id="pcodecs2-finite"></a>
## Finite

Skip total-suffix analysis for finite languages. Reachable states cannot accept arbitrary suffixes.

Caller must establish finiteness. Java finite flag avoids common suffix work.

**Compared paths** · CompiledAutomaton.java:227–249 and lucene-codecs/src/automaton.rs:528–531

**Commits** · `ce1e62a3a`

- automaton.rs L528 (`crates/lucene-codecs/src/automaton.rs#L528`) · M50442

<a id="pcodecs2-walk-interface"></a>
## Walk interface

Contract for start, byte step, acceptance, live bounds and total suffix flag.

Outer option distinguishes expansion failure from a dead transition.

**Compared paths** · RunAutomaton.java:172–179 NFARunAutomaton.java:103–111 and lucene-codecs/src/automaton.rs:546–558

**Commits** · `6ab95984d`

- automaton.rs L546 (`crates/lucene-codecs/src/automaton.rs#L546`) · M50444, M50445, M50446, M50447, M50448, M50449

<a id="pcodecs2-runnable-adapter"></a>
## Runnable adapter

Start at zero and convert negative states to dead. Delegate live-byte queries to runnable classes.

Dead input returns no live bytes. No total suffix shortcut.

**Compared paths** · RunAutomaton.java:65–97,172–179 CompiledAutomaton.java:250–268 and lucene-codecs/src/automaton.rs:570–603

**Commits** · `a2d493b08`, `360f4e3ba`, `e95499632`

- automaton.rs L570 (`crates/lucene-codecs/src/automaton.rs#L570`) · M50450, M50451, M50452, M50453, M50454, M50455, M50456

<a id="pcodecs2-compiled-adapter"></a>
## Compiled adapter

Share compiled state and dispatch directly to table and live ranges.

Flag indexing assumes live state. No per-leaf table clone.

**Compared paths** · RunAutomaton.java:172–179 CompiledAutomaton.java:112–135 and lucene-codecs/src/automaton.rs:608–630

**Commits** · `6ab95984d`

- automaton.rs L608 (`crates/lucene-codecs/src/automaton.rs#L608`) · M50457, M50458, M50459, M50460, M50461, M50462

<a id="pcodecs2-lazy-build"></a>
## Lazy build

Seed epsilon closure and intern shared sorted subsets. Build outgoing row on demand charging each new target set.

Entry budget bounds subset members, not row buffers. Test override changes budget after initialization.

**Compared paths** · NFARunAutomaton.java:139–163,345–383 and lucene-codecs/src/automaton.rs:671–740

**Commits** · `6ab95984d`

- automaton.rs L671 (`crates/lucene-codecs/src/automaton.rs#L671`) · M50463, M50464, M50465

<a id="pcodecs2-lazy-steps"></a>
## Lazy steps

Binary search ranges, propagate budget failure and query live endpoints. Accept via stored flag.

Java steps by character class. First live from threshold can scan row. Requires valid state.

**Compared paths** · NFARunAutomaton.java:103–111,139–172,217–223 and lucene-codecs/src/automaton.rs:744–785

**Commits** · `6ab95984d`

- automaton.rs L744 (`crates/lucene-codecs/src/automaton.rs#L744`) · M50466, M50467, M50468, M50469, M50470, M50471

<a id="pcodecs2-embed"></a>
## Embed

Map DFA nodes to fresh NFA states and join entry and accepting exits by epsilon. Empty language leaves exit disconnected.

Reconstruct transitions by scanning byte alphabet per state.

**Compared paths** · Operations.java:398–442 and lucene-codecs/src/automaton.rs:806–825

**Commits** · `6ab95984d`

- automaton.rs L806 (`crates/lucene-codecs/src/automaton.rs#L806`) · M50473

<a id="pcodecs2-decimal"></a>
## Decimal

Track tight boundaries by digit and share next states. Java recursively splits upper, lower and unconstrained paths.

Four combinations per depth. Assumes equal width ASCII digits.

**Compared paths** · Automata.java:237–267,501–543 and lucene-codecs/src/automaton.rs:833–890

**Commits** · `6ab95984d`

- automaton.rs L833 (`crates/lucene-codecs/src/automaton.rs#L833`) · M50474

<a id="pcodecs2-nfa-storage"></a>
## Nfa storage

Parallel range and epsilon lists. Chain one edge per byte or join empty input by epsilon.

20000 state cap. Caller supplies valid endpoints. Java can represent code points before conversion.

**Compared paths** · Automaton.java:98–106,149–195 Automata.java:501–543 and lucene-codecs/src/automaton.rs:906–941,1048–1057

**Commits** · `7867edc49`

- automaton.rs L906 (`crates/lucene-codecs/src/automaton.rs#L906`) · M50475, M50476, M50477, M50478, M50479, M50484

<a id="pcodecs2-codepoints"></a>
## Codepoints

Partition around UTF-8 widths and continuation boundaries and chain byte ranges. Java splits endpoints recursively.

Surrogates explicitly omitted. Comparison limited to scalar input. Intermediate states count toward cap.

**Compared paths** · UTF32ToUTF8.java:153–214,291–337 and lucene-codecs/src/automaton.rs:946–965,1555–1610

**Commits** · `7867edc49`

- automaton.rs L946 (`crates/lucene-codecs/src/automaton.rs#L946`) · M50480, M50481, M50494, M50495

<a id="pcodecs2-lenient-character"></a>
## Lenient character

Accept single bytes or lead-dependent tails up to three bytes. Shared variant reuses chains by destination.

Candidate superset requires subsequent verification for exact Unicode matching.

**Compared paths** · UTF32ToUTF8.java:153–214 and lucene-codecs/src/automaton.rs:981–1045

**Commits** · `7867edc49`, `ce1e62a3a`

- automaton.rs L981 (`crates/lucene-codecs/src/automaton.rs#L981`) · M50482, M50483

<a id="pcodecs2-closure"></a>
## Closure

Iterative stack and bit marks compute epsilon reachability. Clear touched marks and sort and deduplicate.

Java begins after epsilon processing. Sorting cost includes duplicate inputs.

**Compared paths** · Operations.java:671–731 and lucene-codecs/src/automaton.rs:1063–1084,1312–1327

**Commits** · `7867edc49`, `6ab95984d`

- automaton.rs L1063 (`crates/lucene-codecs/src/automaton.rs#L1063`) · M50485, M50489, M50490

<a id="pcodecs2-eager-subsets"></a>
## Eager subsets

Expand canonical subsets, reuse IDs, limit targets to 10000 and mark subsets containing final state.

Above 1024 NFA states map and work vector retain subset contents. Java tracks cumulative work.

**Compared paths** · Operations.java:671–774 and lucene-codecs/src/automaton.rs:1094–1139

**Commits** · `7867edc49`, `6ab95984d`

- automaton.rs L1094 (`crates/lucene-codecs/src/automaton.rs#L1094`) · M50486

<a id="pcodecs2-bitset-subsets"></a>
## Bitset subsets

Precompute closure bitsets and OR target closures per range. Intern bit vectors and check final bit.

Closure storage 8n times ceil(n/64) bytes for positive n up to 1024. Sparse subsets pay full word width.

**Compared paths** · Operations.java:671–774 and lucene-codecs/src/automaton.rs:1156–1241

**Commits** · `ce1e62a3a`

- automaton.rs L1156 (`crates/lucene-codecs/src/automaton.rs#L1156`) · M50487

<a id="pcodecs2-range-expansion"></a>
## Range expansion

Sort unique cuts at low and high plus one. Filter edges per interval and close targets until callback failure.

Java sweeps transition events. Rust can revisit edges for each of 256 regions.

**Compared paths** · Operations.java:708–774 and lucene-codecs/src/automaton.rs:1251–1297

**Commits** · `6ab95984d`

- automaton.rs L1251 (`crates/lucene-codecs/src/automaton.rs#L1251`) · M50488

<a id="pcodecs2-import"></a>
## Import

Copy deterministic ranges or route nondeterministic input through a common accepting state and determinize.

Empty, oversized or nonbyte input returns None. Java supports lazy NFA execution.

**Compared paths** · CompiledAutomaton.java:227–268 and lucene-codecs/src/automaton.rs:1346–1388

**Commits** · `b87afc61b`

- automaton.rs L1346 (`crates/lucene-codecs/src/automaton.rs#L1346`) · M50491

<a id="pcodecs2-prune"></a>
## Prune

Reverse traversal marks states reaching acceptance. Compact IDs and merge adjacent live bytes by source.

Subset paths already ensure forward reachability. Imported disconnected accepting states can survive.

**Compared paths** · Operations.java:1025–1057 and lucene-codecs/src/automaton.rs:1396–1468

**Commits** · `7867edc49`, `a0db05b7c`

- automaton.rs L1396 (`crates/lucene-codecs/src/automaton.rs#L1396`) · M50492

<a id="pcodecs2-classes"></a>
## Classes

Split runs at endpoints and intern identical destination columns across states. Transpose representative columns.

Final stride can shrink relative to Java start points. Temporary columns coexist with result.

**Compared paths** · RunAutomaton.java:65–97,172–179 and lucene-codecs/src/automaton.rs:1483–1542

**Commits** · `a0db05b7c`

- automaton.rs L1483 (`crates/lucene-codecs/src/automaton.rs#L1483`) · M50493

<a id="pcodecs2-complement"></a>
## Complement

Sort intervals and emit gaps using monotone successor up to maximum code point.

Character-class complement only. Scalar validity applied during conversion.

**Compared paths** · Operations.java:350–365 UTF32ToUTF8.java:153–214 and lucene-codecs/src/automaton.rs:1614–1631

**Commits** · `7867edc49`

- automaton.rs L1614 (`crates/lucene-codecs/src/automaton.rs#L1614`) · M50496

<a id="pcodecs2-binary-fixtures-test"></a>
## Binary fixtures test

Deterministic sparse vectors, cosine normalization, centroid packing, correction bytes, ordinals and footers create reader inputs. Helpers build field metadata and unwrap outcomes.

Synthetic producer. Self consistency alone cannot prove Java compatibility.

**Compared paths** · binary_quantized_vectors/tests.rs:27–146 and Lucene102BinaryQuantizedVectorsReader.java:94–136,173–211

**Commits** · `03b6c7c59`, `0f0aa1e0c`

- tests.rs L27 (`crates/lucene-codecs/src/backward_codecs/binary_quantized_vectors/tests.rs#L27`) · M50497, M50498, M50499, M50500, M50501

<a id="pcodecs2-binary-merge-test"></a>
## Binary merge test

Read fixture groups and compare query and ordinal scorer bits for sampled ordinal pairs. Check mappings against raw reader.

Samples every seventh source ordinal and three targets. Assertion on minimum field count leaves room for missing fixtures.

**Compared paths** · binary_quantized_vectors/tests.rs:152–215 and Lucene102BinaryQuantizedVectorsReader.java:220–243,437–463

**Commits** · `03b6c7c59`, `0f0aa1e0c`

- tests.rs L152 (`crates/lucene-codecs/src/backward_codecs/binary_quantized_vectors/tests.rs#L152`) · M50502

<a id="pcodecs2-binary-round-trip-test"></a>
## Binary round trip test

Four similarities and aligned and partial dimensions. Check self versus mean score, nonnegative values, packed length and empty or byte fields.

Score relationships alone do not establish equal bits. Error branches distinguish absent and wrong encoding.

**Compared paths** · binary_quantized_vectors/tests.rs:218–277 and Lucene102BinaryQuantizedVectorsReader.java:254–297,353–364

**Commits** · `03b6c7c59`, `0f0aa1e0c`

- tests.rs L218 (`crates/lucene-codecs/src/backward_codecs/binary_quantized_vectors/tests.rs#L218`) · M50503, M50504

<a id="pcodecs2-binary-errors-test"></a>
## Binary errors test

Read assertions for target dimension, normalization, score ordinal, field metadata, record length, truncation, version and full data checksum.

Some input cases only require any error. Corrupted data checksum checked separately after opening.

**Compared paths** · binary_quantized_vectors/tests.rs:280–350 and Lucene102BinaryQuantizedVectorsReader.java:173–211,248–251,371–410

**Commits** · `03b6c7c59`, `0f0aa1e0c`

- tests.rs L280 (`crates/lucene-codecs/src/backward_codecs/binary_quantized_vectors/tests.rs#L280`) · M50505, M50506

<a id="pcodecs2-binary-max-test"></a>
## Binary max test

Check Java Math.max NaNs, positive zero preference and negative score clamp.

Helper behavior only. No full scorer comparison in this declaration.

**Compared paths** · binary_quantized_vectors/tests.rs:353–359 and binary_quantized_vectors.rs:483–500

**Commits** · `03b6c7c59`, `0f0aa1e0c`

- tests.rs L353 (`crates/lucene-codecs/src/backward_codecs/binary_quantized_vectors/tests.rs#L353`) · M50507

<a id="pcodecs2-binary-open"></a>
## Binary open

Round binary width to 64 bits, check headers and metadata checksum, parse numbered fields until sentinel, compare versions and retrieve data checksum.

Separate Rust field-info validation. See EX512 for duplicate scan. Java handles stream lifetime and raw reader too.

**Compared paths** · binary_quantized_vectors.rs:79–165 and Lucene102BinaryQuantizedVectorsReader.java:94–136,173–211,371–410

**Commits** · `0f0aa1e0c`

- binary_quantized_vectors.rs L79 (`crates/lucene-codecs/src/backward_codecs/binary_quantized_vectors.rs#L79`) · M50508, M50509, M50510

<a id="pcodecs2-binary-lookup"></a>
## Binary lookup

Expose borrowed entries and look up count by field number with raw fallback for absent quantized entry.

Vector lookup versus name map, EX512. Raw supplied by caller.

**Compared paths** · binary_quantized_vectors.rs:168–193 and Lucene102BinaryQuantizedVectorsReader.java:353–364

**Commits** · `0f0aa1e0c`, `847767c22`

- binary_quantized_vectors.rs L168 (`crates/lucene-codecs/src/backward_codecs/binary_quantized_vectors.rs#L168`) · M50511, M50512, M50513

<a id="pcodecs2-binary-validation"></a>
## Binary validation

Compare similarity and dimension against field metadata and perform explicit full data footer verification.

Java reader also checks its raw component. Rust method covers quantized bytes only and higher-level composition matters.

**Compared paths** · binary_quantized_vectors.rs:196–224 and Lucene102BinaryQuantizedVectorsReader.java:173–211,248–251

**Commits** · `0f0aa1e0c`

- binary_quantized_vectors.rs L196 (`crates/lucene-codecs/src/backward_codecs/binary_quantized_vectors.rs#L196`) · M50514, M50515

