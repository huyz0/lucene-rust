# BlockTree fixture review

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs11-pc11_test_enum"></a>
## Pc11 test enum

Checks ordered next with current stats, found and missing ceilings, singleton and reposition after EOF.

Repeated next at EOF is a Rust extension. Java asserts against EOF.

**Compared paths** · blocktree/tests.rs:637–838 ↔ SegmentTermsEnum.java:515–748,881–983

**Commits** · `ee6a36489`, `03b6c7c59`

- tests.rs L637 (`crates/lucene-codecs/src/blocktree/tests.rs#L637`) · M51078, M51079, M51080, M51081

<a id="pcodecs11-pc11_test_freq"></a>
## Pc11 test freq

DOCS omits second field aggregate and derives per term total frequency from df.

Two synthetic terms.

**Compared paths** · blocktree/tests.rs:841–859 ↔ Lucene103BlockTreeTermsReader.java:170–178 and SegmentTermsEnumFrame.java:493–501

**Commits** · `ee6a36489`, `03b6c7c59`

- tests.rs L841 (`crates/lucene-codecs/src/blocktree/tests.rs#L841`) · M51082

<a id="pcodecs11-pc11_test_headers"></a>
## Pc11 test headers

Append a byte beyond each declared length separately. Reject negative field count and unexpected 128 versus current 256 postings block size.

Current format checks only.

**Compared paths** · blocktree/tests.rs:867–935 ↔ Lucene103BlockTreeTermsReader.java:152–162,234–236 and Lucene104PostingsReader.java:176–191

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L867 (`crates/lucene-codecs/src/blocktree/tests.rs#L867`) · M51083, M51084, M51085

<a id="pcodecs11-pc11_test_single"></a>
## Pc11 test single

Single child without output keeps label only. With output the fixture checks delta back to child zero, flags and two floor pointers 20 and 25.

Small one byte offsets.

**Compared paths** · blocktree/tests.rs:951–1012 ↔ TrieReader.java:120–146

**Commits** · `95d70f346`

- tests.rs L951 (`crates/lucene-codecs/src/blocktree/tests.rs#L951`) · M51087, M51088

<a id="pcodecs11-pc11_test_strategy"></a>
## Pc11 test strategy

Two adjacent labels across array, bitset and complement strategies yield identical child and term pointers. Unknown strategy rejected on lookup.

Sorted pointer sets alone do not check label association.

**Compared paths** · blocktree/tests.rs:938–948,1020–1085 ↔ TrieReader.java:187–230 and TrieBuilder.java:485–639

**Commits** · `95d70f346`

- tests.rs L938 (`crates/lucene-codecs/src/blocktree/tests.rs#L938`) · M51086, M51089, M51090, M51091, M51092

<a id="pcodecs11-pc11_test_gaps"></a>
## Pc11 test gaps

Complement encoding skips adjacent missing labels b and c, then tests staggered holes b and d by asserting a,c,e map to child offsets 0,2,4.

Includes out of range misses.

**Compared paths** · blocktree/tests.rs:1088–1172 ↔ TrieBuilder.java:589–637

**Commits** · `95d70f346`, `eb76a889c`

- tests.rs L1088 (`crates/lucene-codecs/src/blocktree/tests.rs#L1088`) · M51093, M51094

<a id="pcodecs11-pc11_test_floor"></a>
## Pc11 test floor

No local terms omits base from leaf collection. Absent floor data yields base alone. Check negative count, wrapping addition, exhausted records and ordinary plus one with term flag.

Manual records exercise helper contracts.

**Compared paths** · blocktree/tests.rs:1175–1205,3727–3745 ↔ SegmentTermsEnumFrame.java:111–123,391–457

**Commits** · `95d70f346`, `94233c545`

- tests.rs L1175 (`crates/lucene-codecs/src/blocktree/tests.rs#L1175`) · M51095, M51096, M51097, M51156

<a id="pcodecs11-pc11_test_floorwalk"></a>
## Pc11 test floorwalk

Build separate a,b and m,z blocks with explicit suffix lengths, df and ttf deltas and one follow label m. Check ordered iteration, individual statistics and ceiling c to m.

Synthetic dictionary. No postings traversal.

**Compared paths** · blocktree/tests.rs:1217–1360 ↔ SegmentTermsEnumFrame.java:128–136,391–457,464–510

**Commits** · `eb76a889c`

- tests.rs L1217 (`crates/lucene-codecs/src/blocktree/tests.rs#L1217`) · M51098, M51099

<a id="pcodecs11-pc11_test_lazy"></a>
## Pc11 test lazy

Open defers block parsing. Empty block or oversized suffix length surfaces in fallible reads. Checks exact, next, ceiling, fuzzy, wildcard and manual ngram paths.

Convenience adapters deliberately collapse errors to absence or end. Java methods throw.

**Compared paths** · blocktree/tests.rs:1363–1485 ↔ SegmentTermsEnumFrame.java:162–224 and SegmentTermsEnum.java:509–515

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L1363 (`crates/lucene-codecs/src/blocktree/tests.rs#L1363`) · M51100, M51101

<a id="pcodecs11-pc11_test_nooutput"></a>
## Pc11 test nooutput

Probe absent leading bytes within the array fixture bounds. For each emitted term compare term block hint address with loaded frame pointer.

No block read counter for misses.

**Compared paths** · blocktree/tests.rs:1499–1575 ↔ SegmentTermsEnum.java:300–486 and TrieReader.java:187–230

**Commits** · `eb76a889c`, `8d3b4de12`

- tests.rs L1499 (`crates/lucene-codecs/src/blocktree/tests.rs#L1499`) · M51102

<a id="pcodecs11-pc11_test_shared"></a>
## Pc11 test shared

Eight threads repeat 200 exact lookups twenty times. Clones preserve results, and shared open retains a reference to tim.

Assertions cover agreement and ownership. No timing or overlap measurement.

**Compared paths** · blocktree/tests.rs:1583–1675 ↔ FieldReader.java:139–142 and SegmentTermsEnum.java:81–86

**Commits** · `eb76a889c`

- tests.rs L1583 (`crates/lucene-codecs/src/blocktree/tests.rs#L1583`) · M51103, M51104, M51105

<a id="pcodecs11-pc11_test_wide"></a>
## Pc11 test wide

Test wide output pointer and secondary word paths for seven byte child delta and six byte multi output. Verify little endian partial word and reject truncated reads.

Wide child and multi widths carry small numeric values.

**Compared paths** · blocktree/tests.rs:1687–1706,2359–2369,2409–2463 ↔ TrieReader.java:85–184

**Commits** · `95d70f346`, `eb76a889c`

- tests.rs L1687 (`crates/lucene-codecs/src/blocktree/tests.rs#L1687`) · M51107, M51108, M51129, M51131

<a id="pcodecs11-pc11_test_sub"></a>
## Pc11 test sub

Build parent with ordinary a and subblock b plus child suffix zz. Expect a,bzz, and reject backward delta beyond parent.

Recursive decoder is fixture scaffolding.

**Compared paths** · blocktree/tests.rs:1720–1796 ↔ SegmentTermsEnumFrame.java:344–386 and SegmentTermsEnum.java:881–963

**Commits** · `fa3554ead`

- tests.rs L1720 (`crates/lucene-codecs/src/blocktree/tests.rs#L1720`) · M51109, M51110

<a id="pcodecs11-pc11_test_regions"></a>
## Pc11 test regions

Synthetic stats region with negative or maximal size, impossible raw suffix size and reserved compression code exercise error exits. Failed buffer growth preserves content then allows extension.

Rust allocation errors have no exact Java exception contract.

**Compared paths** · blocktree/tests.rs:1803–1859,3687–3696 ↔ SegmentTermsEnumFrame.java:162–246 and CompressionAlgorithm.java:52–64

**Commits** · `eb76a889c`, `5f1cb3f46`, `8d85cb797`

- tests.rs L1803 (`crates/lucene-codecs/src/blocktree/tests.rs#L1803`) · M51111, M51112, M51113, M51114, M51154

<a id="pcodecs11-pc11_test_multiout"></a>
## Pc11 test multiout

Explicit child count places floor bytes after strategy and two deltas. Collect own 9,12 plus children 30,40.

Single array strategy fixture.

**Compared paths** · blocktree/tests.rs:1862–1925 ↔ TrieReader.java:149–184

**Commits** · `95d70f346`

- tests.rs L1862 (`crates/lucene-codecs/src/blocktree/tests.rs#L1862`) · M51115

<a id="pcodecs11-pc11_test_depth"></a>
## Pc11 test depth

Check excessive supplied depth and both single and multiple child pointers preceding slice start.

Passes depth 10001 directly without constructing deep input.

**Compared paths** · blocktree/tests.rs:1928–1967 ↔ TrieReader.java:187–230

**Commits** · `95d70f346`

- tests.rs L1928 (`crates/lucene-codecs/src/blocktree/tests.rs#L1928`) · M51116, M51117, M51118

<a id="pcodecs11-pc11_test_singleton"></a>
## Pc11 test singleton

Equal suffix lengths encoded once for raw and LZ4 runs. Assertions check singleton df and ttf plus selected raw terms and every compressed term.

Tokens 7 and 9 cover 4 and 5 singletons for only 3 and 4 entries. Last surplus invisible when block ends.

**Compared paths** · blocktree/tests.rs:1970–2069 ↔ SegmentTermsEnumFrame.java:198–224,483–505 and Lucene103BlockTreeTermsWriter.java:537–539

**Commits** · `a4db3a8d3`, `5f1cb3f46`

- tests.rs L1970 (`crates/lucene-codecs/src/blocktree/tests.rs#L1970`) · M51119, M51120

<a id="pcodecs11-pc11_test_ascii"></a>
## Pc11 test ascii

Known compressed byte sequence compared with original mixed punctuation and letters directly and in a one entry leaf. Exception beyond output rejected.

Token 3 covers two singleton entries while the leaf contains one.

**Compared paths** · blocktree/tests.rs:2072–2160 ↔ CompressionAlgorithm.java:33–39 and SegmentTermsEnumFrame.java:193–203,483–505

**Commits** · `5f1cb3f46`

- tests.rs L2072 (`crates/lucene-codecs/src/blocktree/tests.rs#L2072`) · M51121, M51122, M51123

<a id="pcodecs11-pc11_test_meta"></a>
## Pc11 test meta

Exercise length reader, vary term count, aggregates, declared lengths, field mapping, document count and index extent. Control record has one term.

Duplicate fixture fabricates two field numbers with the same name. Java field map is keyed by number.

**Compared paths** · blocktree/tests.rs:1678–1684,2166–2292,2466–2602 ↔ Lucene103BlockTreeTermsReader.java:154–250 and FieldReader.java:80–87

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L1678 (`crates/lucene-codecs/src/blocktree/tests.rs#L1678`) · M51106, M51124, M51125, M51132, M51133, M51134, M51135

<a id="pcodecs11-pc11_test_matcher"></a>
## Pc11 test matcher

Equality only matcher has no skip hint. Digit regexp after z rejects final za,zb or emits z1 then stops.

Generic matcher is Rust scaffolding. Java uses compiled transitions.

**Compared paths** · blocktree/tests.rs:2299–2309,2375–2400 ↔ IntersectTermsEnum.java:364–453

**Commits** · `eb76a889c`

- tests.rs L2299 (`crates/lucene-codecs/src/blocktree/tests.rs#L2299`) · M51126, M51127, M51130

<a id="pcodecs11-pc11_test_missing"></a>
## Pc11 test missing

Missing beta returns None in posting and position helpers and empty selected positions with start sentinel zero.

Java seek failure precedes postings access.

**Compared paths** · blocktree/tests.rs:2316–2352 ↔ SegmentTermsEnum.java:509–513,990–1002

**Commits** · `eb76a889c`

- tests.rs L2316 (`crates/lucene-codecs/src/blocktree/tests.rs#L2316`) · M51128

<a id="pcodecs11-pc11_test_state"></a>
## Pc11 test state

Read multilevel manifest, drop and reacquire unpositioned frames. Concurrently live second iterator starts cold. Same term preserves cursors. Broken depth forces restart checked against ordered scan.

Pooling is a Rust adaptation. Depth inconsistency injected directly.

**Compared paths** · blocktree/tests.rs:2627–2739 ↔ FieldReader.java:139–142 and SegmentTermsEnum.java:515–633

**Commits** · `5a3f48c41`, `d76d25dc0`

- tests.rs L2627 (`crates/lucene-codecs/src/blocktree/tests.rs#L2627`) · M51136, M51137, M51138

<a id="pcodecs11-pc11_test_nonleaf"></a>
## Pc11 test nonleaf

Fixture verifies reverse array root with one strategy byte, multiple blocks and nonleaf code flag then exact checks every enumerated term.

Manifest count checked against header. Iterated terms compared to same reader.

**Compared paths** · blocktree/tests.rs:2742–2870 ↔ TrieReader.java:149–184 and SegmentTermsEnumFrame.java:186–193,344–386

**Commits** · `fa3554ead`

- tests.rs L2742 (`crates/lucene-codecs/src/blocktree/tests.rs#L2742`) · M51139

<a id="pcodecs11-pc11_test_shapes"></a>
## Pc11 test shapes

Manifest roots assert array width four and bitmap width six with minimum label 33. Both have children without direct root terms. Check counts, stats, exact lookup and enumeration against sorted fixture terms.

Two writer selected shapes.

**Compared paths** · blocktree/tests.rs:2895–3177 ↔ TrieBuilder.java:485–639 and SegmentTermsEnum.java:881–963

**Commits** · `9757ba102`, `fb047878f`

- tests.rs L2895 (`crates/lucene-codecs/src/blocktree/tests.rs#L2895`) · M51140, M51141

<a id="pcodecs11-pc11_test_deep"></a>
## Pc11 test deep

Unpack suffix codecs and equal lengths then recursively follow backward subblock deltas to assert chain depth at least four. Check metadata count and enumerated stats by exact lookup.

Fixture helper assumes valid input. Enumeration agreement is internal.

**Compared paths** · blocktree/tests.rs:3203–3364 ↔ SegmentTermsEnumFrame.java:162–224,344–386

**Commits** · `d0d220181`

- tests.rs L3203 (`crates/lucene-codecs/src/blocktree/tests.rs#L3203`) · M51142, M51143

<a id="pcodecs11-pc11_test_sizes"></a>
## Pc11 test sizes

Shared frequency field setup with overrides for negative root, maximal field count and maximal min term byte length. Verify failures while opening.

Error assertions do not measure allocations.

**Compared paths** · blocktree/tests.rs:3370–3451 ↔ Lucene103BlockTreeTermsReader.java:154–175,247–252 and TrieReader.java:85–98

**Commits** · `eb76a889c`

- tests.rs L3370 (`crates/lucene-codecs/src/blocktree/tests.rs#L3370`) · M51144, M51145, M51146, M51147

<a id="pcodecs11-pc11_test_arithmetic"></a>
## Pc11 test arithmetic

Lookup rejects overflowing total frequency and fifty entries with only three suffix length bytes. Fabricated zero width leaf at signed maximum count checks midpoint and End cursor.

Java midpoint uses unsigned right shift. Huge leaf synthetic.

**Compared paths** · blocktree/tests.rs:3458–3539 ↔ SegmentTermsEnumFrame.java:464–507,673–715

**Commits** · `eb76a889c`

- tests.rs L3458 (`crates/lucene-codecs/src/blocktree/tests.rs#L3458`) · M51148, M51149, M51150

<a id="pcodecs11-pc11_test_checks"></a>
## Pc11 test checks

Fixture recomputes checksum and exercises open, exact lookup, ceiling and iteration across 436 variants. Requires 385 rejections including missing field.

Two masks on selected ranges. Accepted results lack an independent content oracle.

**Compared paths** · blocktree/tests.rs:3544–3655 ↔ Lucene103BlockTreeTermsReader.java:220–238 and SegmentTermsEnum.java:509–515,881–963

**Commits** · `eb76a889c`

- tests.rs L3544 (`crates/lucene-codecs/src/blocktree/tests.rs#L3544`) · M51151, M51152

<a id="pcodecs11-pc11_test_grams"></a>
## Pc11 test grams

Four leading wildcard patterns repeated over 400 words checked against full matcher scan and index build flag. Manual candidates filter apple, emit beta then signal missing gamma.

Java walks transitions. Index built flag alone does not establish path taken for every pattern.

**Compared paths** · blocktree/tests.rs:3658–3684,3699–3724 ↔ IntersectTermsEnum.java:364–481

**Commits** · `9d8a0f527`, `8d85cb797`

- tests.rs L3658 (`crates/lucene-codecs/src/blocktree/tests.rs#L3658`) · M51153, M51155

<a id="pcodecs11-pc11_test_ahead"></a>
## Pc11 test ahead

Sample every 397th multilevel term and add misses. Check repeated seeks against separate reader, last eight short keys, 65 byte exclusion, stable cursor and reverse lookups.

Rust bounded cache beyond Java prepared seek.

**Compared paths** · blocktree/tests.rs:3751–3791 ↔ SegmentTermsEnum.java:300–512

**Commits** · `8d3b4de12`

- tests.rs L3751 (`crates/lucene-codecs/src/blocktree/tests.rs#L3751`) · M51157

<a id="pcodecs11-pc11_test_regexp"></a>
## Pc11 test regexp

Repetition of 30000 beyond Rust NFA builder yields one TooComplex result and exhaustion.

Java determinization work limit is a different budget.

**Compared paths** · blocktree/tests.rs:3797–3810 ↔ RegexpQuery.java:171–192

**Commits** · `2c2c56f54`

- tests.rs L3797 (`crates/lucene-codecs/src/blocktree/tests.rs#L3797`) · M51158

<a id="pcodecs11-pc11_test_bounds"></a>
## Pc11 test bounds

OnlyZ starts at zero, accepts one, transitions only on z, reports z lower and upper bounds and disables total mode. For 32 a-prefixed rejects assert one upper bound and zero steps.

Single block with no accepted terms.

**Compared paths** · blocktree/tests.rs:3813–3852 ↔ IntersectTermsEnum.java:364–444 and IntersectTermsEnumFrame.java:123–140

**Commits** · `1d63ce32b`

- tests.rs L3813 (`crates/lucene-codecs/src/blocktree/tests.rs#L3813`) · M51159, M51160, M51161, M51162, M51163, M51164, M51165

<a id="pcodecs11-pc11_test_fuzzy"></a>
## Pc11 test fuzzy

Check Unicode edit budgets one and two, transposition, exact term state agreement and tightening after first match. Encoded surrogate skipped before valid emoji.

Rust edit helper is the distance oracle. Java tightens through competitive boost.

**Compared paths** · blocktree/tests.rs:3855–3914 ↔ FuzzyTermsEnum.java:194–269

**Commits** · `d58091e01`

- tests.rs L3855 (`crates/lucene-codecs/src/blocktree/tests.rs#L3855`) · M51166, M51167

<a id="pcodecs11-pc11_test_tail"></a>
## Pc11 test tail

Prefix a starts below root. Compare two and four byte tail probes across lengths through 100 including unaligned binary noise, check untouched rejected leaf cursor and compare wildcard outputs against scans.

Java common suffix filtering is per candidate. Inspection gives no hardware timing.

**Compared paths** · blocktree/tests.rs:3917–4015 ↔ IntersectTermsEnum.java:107–123,438–490

**Commits** · `d58091e01`, `7434475f4`

- tests.rs L3917 (`crates/lucene-codecs/src/blocktree/tests.rs#L3917`) · M51168, M51169

