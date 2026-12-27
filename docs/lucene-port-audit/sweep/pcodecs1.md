# Adaptive numeric blocks and byte automata

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs1-pcodecs1-value-oracle"></a>
## Pcodecs1 value oracle

Seeded xor shifts and sortable bits feed address-count checks, per-chunk reconstruction and each scalar lookup.

Rust self-comparison. No Java fixture here.

**Compared paths** · adaptive_values/tests.rs:4–30, NumericUtils.java:47–57, plugin AdaptiveBlocks.java:57–81

**Commits** · `bb390cf45`, `03b6c7c59`

- tests.rs L4 (`crates/lucene-codecs/src/adaptive_values/tests.rs#L4`) · M50356, M50357, M50358

<a id="pcodecs1-pcodecs1-value-ranges"></a>
## Pcodecs1 value ranges

Empty, constant, extreme and decreasing inputs probe wrapped arithmetic. Masks 0–64 and final lengths 1–127 at three widths exercise tails.

Input width does not force the actual packed width.

**Compared paths** · adaptive_values/tests.rs:34–65,131–150, plugin AdaptiveBlocks.java:83–138, DirectWriter.java:101–142

**Commits** · `bb390cf45`, `03b6c7c59`

- tests.rs L34 (`crates/lucene-codecs/src/adaptive_values/tests.rs#L34`) · M50359, M50360, M50361, M50366, M50367

<a id="pcodecs1-pcodecs1-value-choices"></a>
## Pcodecs1 value choices

Timestamps and cents-shaped doubles have size and first-token assertions. GCD multiples, signed zero and special floats exercise exact restoration.

Specific blocks only. Upstream Java GCD operates at column scope.

**Compared paths** · adaptive_values/tests.rs:68–128, NumericUtils.java:47–57, Lucene90DocValuesConsumer.java:421–430, plugin AdaptiveBlocks.java:120–138

**Commits** · `bb390cf45`, `03b6c7c59`

- tests.rs L68 (`crates/lucene-codecs/src/adaptive_values/tests.rs#L68`) · M50362, M50363, M50364, M50365

<a id="pcodecs1-pcodecs1-value-errors"></a>
## Pcodecs1 value errors

Fixtures expect errors on truncated input, invalid width, exponent and endless continuation. Index zero and empty output are checked separately.

Custom format probes independent of file checksums.

**Compared paths** · adaptive_values/tests.rs:153–169, plugin AdaptiveBlocks.java:83–101,140–154

**Commits** · `bb390cf45`, `03b6c7c59`

- tests.rs L153 (`crates/lucene-codecs/src/adaptive_values/tests.rs#L153`) · M50368

<a id="pcodecs1-pcodecs1-decimal"></a>
## Pcodecs1 decimal

A common exponent up to 18 must allow exact sortable-bit reconstruction for every finite input via bounded integer mantissas. A failed conversion removes this candidate.

Custom column format. Upstream treats the sortable long as the input.

**Compared paths** · adaptive_values.rs:77–93,226–247, NumericUtils.java:47–57,83–85, plugin AdaptiveBlocks.java:131–138

**Commits** · `bb390cf45`, `f1e0db0fa`

- adaptive_values.rs L77 (`crates/lucene-codecs/src/adaptive_values.rs#L77`) · M50370, M50371, M50379

<a id="pcodecs1-pcodecs1-header-numbers"></a>
## Pcodecs1 header numbers

Header values use zigzag and seven-bit continuation groups. The decoder bounds shifts and supplies a shared end-of-buffer error.

Valid signed encodings compared. Error types differ.

**Compared paths** · adaptive_values.rs:70–72,113–140, DataOutput.java:244–260, DataInput.java:205–222, plugin AdaptiveBlocks.java:140–154

**Commits** · `bb390cf45`

- adaptive_values.rs L70 (`crates/lucene-codecs/src/adaptive_values.rs#L70`) · M50369, M50374, M50375

<a id="pcodecs1-pcodecs1-frames"></a>
## Pcodecs1 frames

Frame selection uses unsigned wrapping distances to a signed minimum, Euclidean GCD and width of the largest quotient. Estimated costs include header allowances on direct and delta inputs.

Header estimates do not minimize actual varint lengths. Java applies column decisions.

**Compared paths** · adaptive_values.rs:95–111,152–176,190–222, Lucene90DocValuesConsumer.java:413–449,485–524

**Commits** · `bb390cf45`

- adaptive_values.rs L95 (`crates/lucene-codecs/src/adaptive_values.rs#L95`) · M50372, M50373, M50376, M50377, M50378

<a id="pcodecs1-pcodecs1-write-block"></a>
## Pcodecs1 write block

Constant blocks bypass comparison. Other chunks keep strictly cheaper estimated transforms, write headers and pack low bits first. Addresses include an end sentinel before padding. The enclosing writer compares both encodings.

Adaptive90 only. Stock Java uses separate accepted widths and jump tables.

**Compared paths** · adaptive_values.rs:250–338, doc_values.rs:4802–4868, Lucene90DocValuesConsumer.java:527–592, DirectWriter.java:88–158

**Commits** · `bb390cf45`, `574e4b6c7`

- adaptive_values.rs L250 (`crates/lucene-codecs/src/adaptive_values.rs#L250`) · M50380, M50381, M50382

<a id="pcodecs1-pcodecs1-read-block"></a>
## Pcodecs1 read block

Flags select constant fill, width and optional first value, divisor and exponent. Reconstruction applies wrapped recurrence or affine restoration, omitting identity work, then restores decimals.

Caller supplies output length. The plugin implements this custom layout.

**Compared paths** · adaptive_values.rs:353–404,430–464, plugin AdaptiveBlocks.java:83–138, Lucene90DocValuesProducer.java:911–945

**Commits** · `bb390cf45`, `7682e0215`

- adaptive_values.rs L353 (`crates/lucene-codecs/src/adaptive_values.rs#L353`) · M50383, M50385

<a id="pcodecs1-pcodecs1-scalar"></a>
## Pcodecs1 scalar

One scalar uses a shifted 16-byte window for direct frames or a stack array and prefix sum for delta frames. The Java plugin and Rust stateful reader can reuse block output.

Single-call work for deltas depends on the intra-block offset.

**Compared paths** · adaptive_values.rs:409–425,471–500, doc_values.rs:2321–2355,2437–2449, plugin AdaptiveBlocks.java:57–81, Lucene90DocValuesProducer.java:911–945

**Commits** · `bb390cf45`

- adaptive_values.rs L409 (`crates/lucene-codecs/src/adaptive_values.rs#L409`) · M50384, M50386

<a id="pcodecs1-pcodecs1-unpack"></a>
## Pcodecs1 unpack

Generated loops unpack groups of eight up to 56 bits, checking the required tail span. Zero bits fill zeros and wider items take the scalar path. Plugin reads individual items with an optional extra byte.

Adaptive padding differs from stock DirectWriter padding.

**Compared paths** · adaptive_values.rs:506–577, plugin AdaptiveBlocks.java:105–123, DirectWriter.java:144–178

**Commits** · `bb390cf45`

- adaptive_values.rs L506 (`crates/lucene-codecs/src/adaptive_values.rs#L506`) · M50387, M50388, M50389, M50390

<a id="pcodecs1-pcodecs1-zone-build"></a>
## Pcodecs1 zone build

A linear pass groups dense values by 1024, tracks extrema and optionally sums in i128. Any sum outside i64 removes the sum column. Java skip intervals track doc bounds, counts and extrema at multiple levels.

Short columns are omitted. Ordinals omit sums and have a different size allowance.

**Compared paths** · adaptive_zones.rs:60–102, doc_values.rs:4831–4841, Lucene90DocValuesConsumer.java:254–264,295–374

**Commits** · `b82fd22ef`, `574e4b6c7`

- adaptive_zones.rs L60 (`crates/lucene-codecs/src/adaptive_zones.rs#L60`) · M50391, M50392

<a id="pcodecs1-pcodecs1-zone-packing"></a>
## Pcodecs1 zone packing

Statistics streams pack unsigned residuals against their minimum with little-endian bits and padding. Shifted u128 extraction and wrapping addition restore one item. Java skip metadata writes fixed longs.

Direct access requires parsed descriptors.

**Compared paths** · adaptive_zones.rs:106–136,151–166, Lucene90DocValuesConsumer.java:364–375, DirectWriter.java:101–142

**Commits** · `b82fd22ef`

- adaptive_zones.rs L106 (`crates/lucene-codecs/src/adaptive_zones.rs#L106`) · M50393, M50394

<a id="pcodecs1-pcodecs1-zone-access"></a>
## Pcodecs1 zone access

Parsing validates shift, flags, widths and extents into constant-size descriptors. Metadata answers size, emptiness and counts including the partial tail. Optional lookup addresses arrays by zone index.

Direct indexing assumes dense single-valued order. Java advances a hierarchical skipper by document.

**Compared paths** · adaptive_zones.rs:190–283, Lucene90DocValuesProducer.java:370–384,2611–2647

**Commits** · `b82fd22ef`

- adaptive_zones.rs L190 (`crates/lucene-codecs/src/adaptive_zones.rs#L190`) · M50395, M50396, M50397, M50398, M50399, M50400

<a id="pcodecs1-pcodecs1-zone-tests"></a>
## Pcodecs1 zone tests

Round trips at nonzero offsets compare extrema, optional sums and counts to scans over timestamps, constants and broad ranges. Separate fixtures exercise overflow, short input and malformed descriptors.

Synthetic metadata tests. No Java sum field or identical boundaries assumed.

**Compared paths** · adaptive_zones.rs:290–390, Lucene90DocValuesConsumer.java:295–374, Lucene90DocValuesProducer.java:2611–2647

**Commits** · `b82fd22ef`

- adaptive_zones.rs L290 (`crates/lucene-codecs/src/adaptive_zones.rs#L290`) · M50401, M50402, M50403, M50404

<a id="pcodecs1-pcodecs1-dfa-test-ranges"></a>
## Pcodecs1 dfa test ranges

Tiny NFAs test byte paths into one final state including epsilon. Sampled scalar boundaries exercise UTF-8 range conversion. Complement fixtures include overlap, unsorted input and full range.

Rust range complement fixtures cover single characters. Java complement generalizes to complete automata.

**Compared paths** · automaton/tests.rs:8–50,80–91,380–392, UTF32ToUTF8.java:159–215,291–326, Operations.java:359–371,496–520

**Commits** · `7867edc49`, `03b6c7c59`

- tests.rs L8 (`crates/lucene-codecs/src/automaton/tests.rs#L8`) · M50405, M50406, M50409, M50418

<a id="pcodecs1-pcodecs1-dfa-test-walk"></a>
## Pcodecs1 dfa test walk

Dead-state fixtures and seeded mixed-byte samples test agreement on necessary acceptances and dead prefixes. Each state and byte is checked against scanned transitions and adjacent live runs are checked for separation.

Sampled extensions only. Exact-match oracle is local.

**Compared paths** · automaton/tests.rs:53–77,95–184, AutomatonTermsEnum.java:195–243, ByteRunnable.java:48–57

**Commits** · `7867edc49`, `6ab95984d`, `03b6c7c59`

- tests.rs L53 (`crates/lucene-codecs/src/automaton/tests.rs#L53`) · M50407, M50408, M50410, M50411

<a id="pcodecs1-pcodecs1-dfa-test-regexp"></a>
## Pcodecs1 dfa test regexp

Plain patterns, intersection and decimal intervals are matched against the Rust interpreter on mixed terms and generated padded numbers with optional affixes.

Input generation stops below 10000 even for larger pattern bounds.

**Compared paths** · automaton/tests.rs:187–266, RegExp.java:675–756, Operations.java:398–449

**Commits** · `6ab95984d`, `03b6c7c59`

- tests.rs L187 (`crates/lucene-codecs/src/automaton/tests.rs#L187`) · M50412, M50413

<a id="pcodecs1-pcodecs1-dfa-test-glob"></a>
## Pcodecs1 dfa test glob

Checks necessity of DFA acceptance on mixed-byte glob samples, equivalence on ASCII and continuation-state sharing across prefixes. Each possible lead byte exercises truncated and nominal widths.

Lenient intermediate DFA. Java constructs code-point wildcards.

**Compared paths** · automaton/tests.rs:269–293,350–377, WildcardQuery.java:84–114, UTF32ToUTF8.java:159–215

**Commits** · `7867edc49`, `03b6c7c59`

- tests.rs L269 (`crates/lucene-codecs/src/automaton/tests.rs#L269`) · M50414, M50417

<a id="pcodecs1-pcodecs1-dfa-test-distance"></a>
## Pcodecs1 dfa test distance

Compares generated automata against local bounded distance on samples spanning prefixes, transpositions and zero to two edits, explicitly rejecting invalid UTF-8.

No paired Java execution. Prefix and edit choices are finite.

**Compared paths** · automaton/tests.rs:296–337, LevenshteinAutomata.java:150–220, UTF32ToUTF8.java:291–326

**Commits** · `ce1e62a3a`, `03b6c7c59`

- tests.rs L296 (`crates/lucene-codecs/src/automaton/tests.rs#L296`) · M50415

<a id="pcodecs1-pcodecs1-dfa-test-limit"></a>
## Pcodecs1 dfa test limit

One allocation past the NFA state ceiling must return None. Java determinization instead accounts for the sizes of visited subsets.

Fixture addresses NFA allocation only.

**Compared paths** · automaton/tests.rs:340–347, automaton.rs:82–94,915–924, Operations.java:709–728

**Commits** · `7867edc49`, `03b6c7c59`

- tests.rs L340 (`crates/lucene-codecs/src/automaton/tests.rs#L340`) · M50416

<a id="pcodecs1-pcodecs1-subset-hash"></a>
## Pcodecs1 subset hash

Word hashing uses rotation, XOR and wrapping multiplication, consuming eight-byte groups then remaining bytes. Integer entry points share the same mixer. Java maps frozen state sets to identifiers.

Hashing cost varies with subset width. The hash is internal.

**Compared paths** · automaton.rs:41–77,1094–1128, Operations.java:688–709,760–767

**Commits** · `7867edc49`, `6ab95984d`

- automaton.rs L50 (`crates/lucene-codecs/src/automaton.rs#L50`) · M50419, M50420, M50421, M50422, M50423

<a id="pcodecs1-pcodecs1-dfa-charge"></a>
## Pcodecs1 dfa charge

Two saturating array-length totals cover transitions, classes and accept flags. The internal helper also counts live ranges and offsets. Java estimates the automaton and class, point, transition and acceptance storage.

Logical element sizes exclude allocator slack. Consumers select the accounting helper.

**Compared paths** · automaton.rs:124–133,174–185,519–521, RunAutomaton.java:206–213

**Commits** · `886b61bd4`, `6ab95984d`

- automaton.rs L127 (`crates/lucene-codecs/src/automaton.rs#L127`) · M50424, M50430

<a id="pcodecs1-pcodecs1-dfa-step"></a>
## Pcodecs1 dfa step

A byte-class index selects one transition per live step. Start may already be dead. Whole-input recognition exits on dead states and tests terminal acceptance. State count follows flags. Java maps contiguous intervals, Rust also merges equivalent columns.

Linear run over bytes. Direct step requires a live state.

**Compared paths** · automaton.rs:135–172,1483–1542, RunAutomaton.java:61–96,129–140,172–179, ByteRunnable.java:48–57

**Commits** · `7867edc49`, `a0db05b7c`

- automaton.rs L137 (`crates/lucene-codecs/src/automaton.rs#L137`) · M50425, M50426, M50427, M50428, M50429

<a id="pcodecs1-pcodecs1-dfa-feed"></a>
## Pcodecs1 dfa feed

Walk starts at the initial state, compares the previous prefix, truncates saved history to common depth, then steps the differing suffix until death or completion. Java saves states while advancing its seek term.

Prefix comparison still costs work per byte. State storage grows with depth.

**Compared paths** · automaton.rs:211–248, AutomatonTermsEnum.java:195–243

**Commits** · `7867edc49`

- automaton.rs L211 (`crates/lucene-codecs/src/automaton.rs#L211`) · M50431, M50432

<a id="pcodecs1-pcodecs1-dfa-seek"></a>
## Pcodecs1 dfa seek

Backtracking from the recorded dead prefix finds the first larger live sibling and copies its prefix. Java may continue down minimal transitions to an accept state or a loop.

Rust returns an extendable seek bound, with run searches at each attempted depth.

**Compared paths** · automaton.rs:263–282,323–333, AutomatonTermsEnum.java:223–241,262–315

**Commits** · `7867edc49`, `6ab95984d`

- automaton.rs L263 (`crates/lucene-codecs/src/automaton.rs#L263`) · M50433

<a id="pcodecs1-pcodecs1-dfa-floor"></a>
## Pcodecs1 dfa floor

Final live-run endpoint bounds a sorted block in constant time. Lower-bound lookup treats zero separately and otherwise searches runs above the preceding byte. Java advances a current transition while scanning labels.

Run count depends on the byte alphabet. First-live lookup assumes a live state.

**Compared paths** · automaton.rs:289–316,323–333, IntersectTermsEnum.java:396–433

**Commits** · `6ab95984d`, `e95499632`

- automaton.rs L289 (`crates/lucene-codecs/src/automaton.rs#L289`) · M50434, M50435

