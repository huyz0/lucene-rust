# Preset dictionaries and raw DEFLATE

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs22-comp-hc"></a>
## Comp hc

Optional high compression table switches match finder without changing dictionary range or LZ4 wire decoding. Java preset writer uses fast table.

Merge policy affects write work and compression ratio.

**Compared paths** · LZ4WithPresetDictCompressionMode.java:155–169 CompressionMode.java:150–185 and lucene-codecs/src/compression.rs:498–500,603–617

**Commits** · `37f8609e2`

- compression.rs L498 (`crates/lucene-codecs/src/compression.rs#L498`) · M51937, M51939

<a id="pcodecs22-comp-preset"></a>
## Comp preset

Divide residual into ten rounded blocks. LZ4 dictionary is capped one twentieth, lengths collected before data. DEFLATE uses one sixtieth then resets and installs same dictionary per block with inline lengths.

Empty deflate portion writes zero length. Reuses compression output.

**Compared paths** · DeflateWithPresetDictCompressionMode.java:169–224 LZ4WithPresetDictCompressionMode.java:165–196 and lucene-codecs/src/compression.rs:523–599,629–643

**Commits** · `fbe0f2264`, `a92caf558`

- compression.rs L523 (`crates/lucene-codecs/src/compression.rs#L523`) · M51938, M51940

<a id="pcodecs22-comp-select"></a>
## Comp select

Reject negative lengths. LZ4 uses 16 inline lengths then spill and decodes to requested end, skipping unread compressed remainder. DEFLATE inflates overlapping whole blocks. Skip other blocks to leave cursor at unit end.

Confirmed by tree. At offset 6900 length one in 60000 bytes with 1000 dictionary and 5900 blocks, Java strict skip comparison inflates one extra preceding block. Rust copies selected bytes from scratch even on full reads.

**Compared paths** · DeflateWithPresetDictCompressionMode.java:76–154 LZ4WithPresetDictCompressionMode.java:74–140 and lucene-codecs/src/compression.rs:649–657,687–874

**Commits** · `ea64b3bf2`, `37f8609e2`

- compression.rs L649 (`crates/lucene-codecs/src/compression.rs#L649`) · M51941, M51942

<a id="pcodecs22-comp-zstd-write"></a>
## Comp zstd write

Optional one sixtieth dictionary prefix framed separately. Prepare once then write length and frame for each rounded tenth. No dictionary mode omits dictionary lengths.

OpenSearch extension. Local plugin Java describes single paged frames only. No pinned Lucene counterpart for multidivision format.

**Compared paths** · ZstdPagedCompressionMode.java:18–22,54–73 and lucene-codecs/src/compression.rs:893–951

**Commits** · `b834cd0f7`, `37f8609e2`

- compression.rs L893 (`crates/lucene-codecs/src/compression.rs#L893`) · M51943, M51944

<a id="pcodecs22-comp-zstd-read"></a>
## Comp zstd read

Check geometry and dictionary frame, materialize dictionary lazily once, skip untouched frames and trim overlap from whole decoded frames.

Java plugin paged decompressor is framing context only. Scratch reserved even for zero requested bytes.

**Compared paths** · ZstdPagedCompressionMode.java:54–73 and lucene-codecs/src/compression.rs:963–1058

**Commits** · `b834cd0f7`

- compression.rs L963 (`crates/lucene-codecs/src/compression.rs#L963`) · M51945, M51946

<a id="pcodecs22-comp-scratch-test"></a>
## Comp scratch test

Check small scratch retained and buffer over 4MiB released on drop.

Rust thread cache only.

**Compared paths** · DeflateWithPresetDictCompressionMode.java:76–90 and lucene-codecs/src/compression.rs:1070–1086

**Commits** · `77f7a8545`

- compression.rs L1070 (`crates/lucene-codecs/src/compression.rs#L1070`) · M51947

<a id="pcodecs22-comp-range-test"></a>
## Comp range test

Two concatenated units across nine modes. Verify full, interior, final byte and empty requests then next unit. Check invalid ranges and preserved prefix on selected failures.

Lengths start at one. Zero range differs from empty unit.

**Compared paths** · CompressionMode.java:127–140,203–239 and lucene-codecs/src/compression.rs:1100–1150,1175–1188

**Commits** · `fbe0f2264`, `8d85cb797`

- compression.rs L1100 (`crates/lucene-codecs/src/compression.rs#L1100`) · M51948, M51949, M51950, M51952

<a id="pcodecs22-comp-switch-test"></a>
## Comp switch test

Toggle fast table, inspect mode names and check prepared dictionary survives same level but clears on level change or explicit reset.

Range round trip does not assert identical compressed streams.

**Compared paths** · CompressionMode.java:45–110 ZstdPagedCompressionMode.java:18–22 and lucene-codecs/src/compression.rs:1153–1172,1191–1225

**Commits** · `37f8609e2`, `8d85cb797`

- compression.rs L1153 (`crates/lucene-codecs/src/compression.rs#L1153`) · M51951, M51953, M51954

<a id="pcodecs22-raw-fixture-test"></a>
## Raw fixture test

Generate compressed bytes with Rust deflater and pass explicit lengths. Check zero pair and plain payload returned end and equality.

Local writer oracle.

**Compared paths** · DeflateWithPresetDictCompressionMode.java:76–99 and lucene-codecs/src/deflate/tests.rs:5–34

**Commits** · `03b6c7c59`

- tests.rs L5 (`crates/lucene-codecs/src/deflate/tests.rs#L5`) · M51955, M51956, M51957, M51958

<a id="pcodecs22-raw-dict-test"></a>
## Raw dict test

First offset fixture primes destination only and verifies preserved prefix. Second explicitly installs 2000 byte dictionary before encoding several lengths up to about 118k.

First fixture cannot require dictionary references. Both use Rust encoder.

**Compared paths** · DeflateWithPresetDictCompressionMode.java:139–146,218–223 and lucene-codecs/src/deflate/tests.rs:37–97

**Commits** · `03b6c7c59`

- tests.rs L37 (`crates/lucene-codecs/src/deflate/tests.rs#L37`) · M51959, M51960

<a id="pcodecs22-raw-error-test"></a>
## Raw error test

Check truncation, oversize input without consumption, zero compressed and nonempty output, short destination and mismatched declared output.

Destination validation precedes input length check.

**Compared paths** · DeflateWithPresetDictCompressionMode.java:76–126 and lucene-codecs/src/deflate/tests.rs:100–161

**Commits** · `03b6c7c59`

- tests.rs L100 (`crates/lucene-codecs/src/deflate/tests.rs#L100`) · M51961, M51962, M51963, M51964, M51965

<a id="pcodecs22-raw-shapes-test"></a>
## Raw shapes test

Round trips empty, single, tiny, repetitive, deterministic random and sizes around 60 and 600. Repetitive ratio asserted below quarter.

Boundary lengths do not invoke preset framing. Empty case bypasses inflation.

**Compared paths** · CompressionMode.java:203–239,267–298 and lucene-codecs/src/deflate/tests.rs:163–232

**Commits** · `03b6c7c59`

- tests.rs L163 (`crates/lucene-codecs/src/deflate/tests.rs#L163`) · M51966, M51967, M51968, M51969, M51970, M51971, M51972

<a id="pcodecs22-raw-inflate"></a>
## Raw inflate

Validate destination and remaining bytes, borrow compressed slice and advance by its length. Reuse thread local inflater, allowing dictionary references into preceding output.

Confirmed by tree. Java copies compressed bytes and creates inflater per request. Rust zero expected output consumes bytes without validating stream.

**Compared paths** · DeflateWithPresetDictCompressionMode.java:76–154 and lucene-codecs/src/deflate.rs:34–91

**Commits** · `56efe64f5`, `37f8609e2`

- deflate.rs L34 (`crates/lucene-codecs/src/deflate.rs#L34`) · M51973

<a id="pcodecs22-def-fixed"></a>
## Def fixed

Canonical codes computed by cumulative length counts then reversed for bit emission. Fixed literal ranges 8,9,7,8 and five bit distances. Length 258 uses final code. Distances from 256 use shifted lookup.

Pinned Java delegates to native Deflater. Native sources unavailable locally. Internal comparisons describe Rust algorithm and history only.

**Compared paths** · DeflateWithPresetDictCompressionMode.java:55,169–199 and lucene-codecs/src/deflater.rs:105–221

**Commits** · `a92caf558`

- deflater.rs L105 (`crates/lucene-codecs/src/deflater.rs#L105`) · M51974, M51975, M51976, M51977

<a id="pcodecs22-def-state"></a>
## Def state

Provision frequency and parent arrays, 64KiB window, two 32K slot hash tables and symbol buffer. Reset positions, bits, heads and tree frequencies but retain window, high water and previous links.

Allocated per deflater. Source rationale is matching zlib decisions across resets.

**Compared paths** · DeflateWithPresetDictCompressionMode.java:169–179,213–220 and lucene-codecs/src/deflater.rs:243–249,320–376

**Commits** · `a92caf558`

- deflater.rs L243 (`crates/lucene-codecs/src/deflater.rs#L243`) · M51978, M51980, M51981

<a id="pcodecs22-def-input"></a>
## Def input

Use last 32KiB of dictionary, seed eligible triples, leave last two pending then restore input. Copy plain bytes to reusable input vector and fill window in bounded pieces.

Dictionary temporary allocated on each installation. Java hands buffer to Deflater.

**Compared paths** · DeflateWithPresetDictCompressionMode.java:177–191,213–223 and lucene-codecs/src/deflater.rs:380–431,449–462

**Commits** · `a92caf558`

- deflater.rs L380 (`crates/lucene-codecs/src/deflater.rs#L380`) · M51982, M51983, M51986, M51987

<a id="pcodecs22-def-window"></a>
## Def window

Rolling hash links previous head in masked slot. Slide second half down, rebase match and block positions and both chains. Insert pending triples and zero only uninitialized comparison tail.

Linear slide at window boundary. Fixed history size.

**Compared paths** · DeflateWithPresetDictCompressionMode.java:177–191 and lucene-codecs/src/deflater.rs:434–446,465–529

**Commits** · `a92caf558`

- deflater.rs L434 (`crates/lucene-codecs/src/deflater.rs#L434`) · M51984, M51985, M51988, M51989

<a id="pcodecs22-def-match"></a>
## Def match

Filter candidate ends and first bytes. Compare eight bytes via little endian XOR and trailing zeros then scalar tail. Limit 128 links, quarter after good match, stop at nice length and cap by lookahead.

Lazy level six policy. No timing or native byte identity inferred.

**Compared paths** · DeflateWithPresetDictCompressionMode.java:55,177–191 and lucene-codecs/src/deflater.rs:301–317,534–606

**Commits** · `ce1e62a3a`, `a92caf558`

- deflater.rs L301 (`crates/lucene-codecs/src/deflater.rs#L301`) · M51979, M51990

<a id="pcodecs22-def-lazy"></a>
## Def lazy

Compare previous match against next, discard distant triples, emit previous when at least as good, otherwise delay literal. Flush on tally and final input. Stored option requires retained window span.

Work depends on match chain and repeated bytes.

**Compared paths** · DeflateWithPresetDictCompressionMode.java:177–199 and lucene-codecs/src/deflater.rs:609–692

**Commits** · `a92caf558`

- deflater.rs L609 (`crates/lucene-codecs/src/deflater.rs#L609`) · M51991, M51992

<a id="pcodecs22-def-tally"></a>
## Def tally

Clear tree counts and seed end symbol. Record literal or distance and length pair, update code frequencies, flush at 16383 symbols.

Symbol vector reused.

**Compared paths** · DeflateWithPresetDictCompressionMode.java:177–199 and lucene-codecs/src/deflater.rs:697–722

**Commits** · `a92caf558`

- deflater.rs L697 (`crates/lucene-codecs/src/deflater.rs#L697`) · M51993, M51994, M51995

<a id="pcodecs22-def-bits"></a>
## Def bits

Accumulate low bits, drain complete bytes and align final partial byte before reset.

No Java method below native boundary.

**Compared paths** · DeflateWithPresetDictCompressionMode.java:177–199 and lucene-codecs/src/deflater.rs:724–741

**Commits** · `a92caf558`

- deflater.rs L724 (`crates/lucene-codecs/src/deflater.rs#L724`) · M51996, M51997

<a id="pcodecs22-def-heap"></a>
## Def heap

Select literal, distance or bit length tables and limits. Heap order breaks frequency ties by shallower depth, sift down by one based child indexes.

Deterministic tie policy affects encoded bytes.

**Compared paths** · DeflateWithPresetDictCompressionMode.java:177–199 and lucene-codecs/src/deflater.rs:743–799

**Commits** · `a92caf558`

- deflater.rs L743 (`crates/lucene-codecs/src/deflater.rs#L743`) · M51998, M51999, M52000, M52001, M52002, M52003

<a id="pcodecs22-def-tree"></a>
## Def tree

Ensure two symbols, adjust dummy costs, join least frequent nodes and derive bounded lengths from parents. Redistribute overflow and reassign lengths by heap order before canonical encoding.

Each tree clones lengths. No independent native zlib source comparison.

**Compared paths** · DeflateWithPresetDictCompressionMode.java:177–199 and lucene-codecs/src/deflater.rs:802–948

**Commits** · `a92caf558`

- deflater.rs L802 (`crates/lucene-codecs/src/deflater.rs#L802`) · M52004, M52005

<a id="pcodecs22-def-runs"></a>
## Def runs

Scan and send use matching repeat rules for nonzero lengths and zero runs through 138. Build bit length tree, trim in prescribed permutation and emit three biased counts then lengths.

Repeat symbols use 2, 3 or 7 extra bits.

**Compared paths** · DeflateWithPresetDictCompressionMode.java:177–199 and lucene-codecs/src/deflater.rs:951–1069

**Commits** · `a92caf558`

- deflater.rs L951 (`crates/lucene-codecs/src/deflater.rs#L951`) · M52006, M52007, M52008, M52009, M52010

<a id="pcodecs22-def-output"></a>
## Def output

Emit literals or length and distance codes plus extras and end. Compare rounded dynamic and fixed sizes, favor fixed ties and stored when available plus four fits. Stored aligns and writes length and complement.

All trees built before selection even for stored blocks.

**Compared paths** · DeflateWithPresetDictCompressionMode.java:177–199 and lucene-codecs/src/deflater.rs:1073–1163

**Commits** · `a92caf558`

- deflater.rs L1073 (`crates/lucene-codecs/src/deflater.rs#L1073`) · M52011, M52012, M52013

<a id="pcodecs22-def-reset-test"></a>
## Def reset test

Repeated reset across long text, deterministic random data, runs, tiny and empty inputs with dictionaries through 40000 bytes. Prefill output prefix and compare suffix.

Round trip through Rust decoder only. No byte comparison to JDK.

**Compared paths** · DeflateWithPresetDictCompressionMode.java:177–223 and lucene-codecs/src/deflater.rs:1174–1226

**Commits** · `a92caf558`

- deflater.rs L1174 (`crates/lucene-codecs/src/deflater.rs#L1174`) · M52014, M52015, M52016

