# LZ4 encoding, merge lookahead and Direct postings loading

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs47-pc47_41"></a>
## Pc47 41

Compare eight bytes then locate a mismatch via trailing zeros, finishing with scalar bytes.

The later suffix is shorter so Java mismatch returns its length on full agreement.

**Compared paths** · lz4.rs:452–467 vs LZ4.java:75–78

**Commits** · `b373bb614`

- lz4.rs L452 (`crates/lucene-codecs/src/lz4.rs#L452`) · M53941

<a id="pcodecs47-pc47_42"></a>
## Pc47 42

Cap token nibbles at fifteen, extend lengths in 255 steps and write little-endian distance only for matches.

Same sequence encoding across match selectors.

**Compared paths** · lz4.rs:471–527 vs LZ4.java:150–196

**Commits** · `b373bb614`, `eb76a889c`

- lz4.rs L471 (`crates/lucene-codecs/src/lz4.rs#L471`) · M53942, M53943, M53944, M53945

<a id="pcodecs47-pc47_46"></a>
## Pc47 46

Reset, seed dictionary, probe and walk older matches.

Rust passes the buffer at each step instead of retaining an array reference.

**Compared paths** · lz4.rs:534–543 vs LZ4.java:198–223

**Commits** · `eb76a889c`

- lz4.rs L534 (`crates/lucene-codecs/src/lz4.rs#L534`) · M53946, M53947, M53948, M53949

<a id="pcodecs47-pc47_50"></a>
## Pc47 50

Choose 13 or 12 hash bits by range. Seed each dictionary position, replace a single candidate and verify distance and bytes.

Stale slots checked as in Java. Storage width differs.

**Compared paths** · lz4.rs:575–643 vs LZ4.java:307–383

**Commits** · `eb76a889c`

- lz4.rs L575 (`crates/lucene-codecs/src/lz4.rs#L575`) · M53950, M53951, M53952, M53953, M53954

<a id="pcodecs47-pc47_55"></a>
## Pc47 55

Initialize absent heads and saturated deltas, clear the previous circular span or full arrays and link each dictionary position.

Reset work depends on previous block length.

**Compared paths** · lz4.rs:663–740 vs LZ4.java:395–448,480–490

**Commits** · `eb76a889c`

- lz4.rs L663 (`crates/lucene-codecs/src/lz4.rs#L663`) · M53955, M53956, M53957, M53958, M53959

<a id="pcodecs47-pc47_60"></a>
## Pc47 60

Add intervening positions and follow masked deltas. Matching candidates return before charging retries.

Shared counter limits misses only.

**Compared paths** · lz4.rs:749–792 vs LZ4.java:450–504

**Commits** · `eb76a889c`

- lz4.rs L749 (`crates/lucene-codecs/src/lz4.rs#L749`) · M53960, M53961

<a id="pcodecs47-pc47_62"></a>
## Pc47 62

Fresh fast wrapper or reused table. Reserve five literals, replace only with strictly longer matches and emit final tail.

Dictionary bound enforced differently outside documented domain.

**Compared paths** · lz4.rs:796–897 vs LZ4.java:517–594

**Commits** · `eb76a889c`

- lz4.rs L796 (`crates/lucene-codecs/src/lz4.rs#L796`) · M53962, M53963, M53964

<a id="pcodecs47-pc47_65"></a>
## Pc47 65

Default to 256 attempts, use little endian words and multiplicative hash with checked two-byte probes.

Separate optional parser.

**Compared paths** · lz4_hc.rs:56–89 vs LZ4.java:62–78

**Commits** · `37f8609e2`

- lz4_hc.rs L56 (`crates/lucene-codecs/src/lz4_hc.rs#L56`) · M53965, M53966, M53967, M53968

<a id="pcodecs47-pc47_69"></a>
## Pc47 69

Count equal low bytes forward and high bytes backward using eight-byte XOR then scalar tails within both bounds.

Backward matching is additional. Later commit widened comparisons.

**Compared paths** · lz4_hc.rs:95–137 vs LZ4.java:75–78

**Commits** · `37f8609e2`, `c9d514af3`

- lz4_hc.rs L95 (`crates/lucene-codecs/src/lz4_hc.rs#L95`) · M53969, M53970

<a id="pcodecs47-pc47_71"></a>
## Pc47 71

Allocate 32768 heads and 65536 deltas. Advance virtual base beyond a window after each block and clear on rebase.

Avoids ordinary per-block clears.

**Compared paths** · lz4_hc.rs:142–194 vs LZ4.java:408–449,480–490

**Commits** · `37f8609e2`

- lz4_hc.rs L142 (`crates/lucene-codecs/src/lz4_hc.rs#L142`) · M53971, M53972, M53973, M53974

<a id="pcodecs47-pc47_75"></a>
## Pc47 75

Charge each candidate, filter on two bytes near best length, verify four and extend in both directions.

Full match does not end traversal.

**Compared paths** · lz4_hc.rs:207–259 vs LZ4.java:450–504

**Commits** · `37f8609e2`

- lz4_hc.rs L207 (`crates/lucene-codecs/src/lz4_hc.rs#L207`) · M53975

<a id="pcodecs47-pc47_76"></a>
## Pc47 76

Search near earlier match ends, correct overlaps, discard crowded candidates and emit through shared encoder. Plain wrapper omits dictionary.

Three-match lookahead and short literal cutoff differ.

**Compared paths** · lz4_hc.rs:273–432 vs LZ4.java:529–594

**Commits** · `37f8609e2`

- lz4_hc.rs L273 (`crates/lucene-codecs/src/lz4_hc.rs#L273`) · M53976, M53977

<a id="pcodecs47-pc47_78"></a>
## Pc47 78

Generate seeded tokens, decode through both Rust paths and compare sizes against fast and chained tables for two larger samples.

Local comparisons cannot guarantee universal ratio gains.

**Compared paths** · lz4_hc.rs:443–534 vs LZ4.java:87–148,529–594

**Commits** · `37f8609e2`

- lz4_hc.rs L443 (`crates/lucene-codecs/src/lz4_hc.rs#L443`) · M53978, M53979, M53980

<a id="pcodecs47-pc47_81"></a>
## Pc47 81

Compare repeated dictionary data with plain, vary lengths over 300 calls and cover runs, noise and large dictionaries.

All use zero dictionary offset.

**Compared paths** · lz4_hc.rs:537–570 vs LZ4.java:529–594

**Commits** · `37f8609e2`

- lz4_hc.rs L537 (`crates/lucene-codecs/src/lz4_hc.rs#L537`) · M53981, M53982

<a id="pcodecs47-pc47_83"></a>
## Pc47 83

Force a high base then check round trip and reduced base.

No stale entries seeded.

**Compared paths** · lz4_hc.rs:573–581 vs LZ4.java:415–440

**Commits** · `37f8609e2`

- lz4_hc.rs L573 (`crates/lucene-codecs/src/lz4_hc.rs#L573`) · M53983

<a id="pcodecs47-pc47_84"></a>
## Pc47 84

Use defaults 8 and 32, delegate disk writing and expose a direct in-memory open.

Java can bypass materialization for merge context. Rust API here is explicitly direct.

**Compared paths** · memory/direct.rs:37–111 vs DirectPostingsFormat.java:73–119

**Commits** · `47281911b`

- direct.rs L37 (`crates/lucene-codecs/src/memory/direct.rs#L37`) · M53984, M53985, M53986, M53987, M53988

<a id="pcodecs47-pc47_89"></a>
## Pc47 89

Open BlockTree, checksum supplied streams, bind posting inputs and load each field into a sorted map.

Whole-file work precedes queries on this path.

**Compared paths** · memory/direct.rs:115–180 vs DirectPostingsFormat.java:104–132

**Commits** · `47281911b`

- direct.rs L115 (`crates/lucene-codecs/src/memory/direct.rs#L115`) · M53989, M53990

<a id="pcodecs47-pc47_91"></a>
## Pc47 91

Iterate sorted keys, borrow field by name, return count and display it.

Ordering follows native string comparison.

**Compared paths** · memory/direct.rs:183–201 vs DirectPostingsFormat.java:133–160

**Commits** · `47281911b`

- direct.rs L183 (`crates/lucene-codecs/src/memory/direct.rs#L183`) · M53991, M53992, M53993, M53994

<a id="pcodecs47-pc47_95"></a>
## Pc47 95

Low stores document count and narrow occurrence total. High derives count from IDs and retains long total.

Widening a truncated low total cannot restore high bits.

**Compared paths** · memory/direct.rs:234–251 vs DirectPostingsFormat.java:818–832

**Commits** · `47281911b`

- direct.rs L234 (`crates/lucene-codecs/src/memory/direct.rs#L234`) · M53995, M53996

<a id="pcodecs47-pc47_97"></a>
## Pc47 97

Grow prefix counters, close mismatching and shortened runs, then close final runs and reverse destinations.

Rust appends to per-term vectors while Java copies prior destinations.

**Compared paths** · memory/direct.rs:288–365 vs DirectPostingsFormat.java:552–640

**Commits** · `47281911b`

- direct.rs L288 (`crates/lucene-codecs/src/memory/direct.rs#L288`) · M53997, M53998, M53999

<a id="pcodecs47-pc47_100"></a>
## Pc47 100

Decode each term and pack rare postings with optional offsets and payload lengths. Split frequent postings into columns and flatten skips after count checks.

Rust stages decoded occurrences and converts offsets after enumeration.

**Compared paths** · memory/direct.rs:372–541 vs DirectPostingsFormat.java:292–497

**Commits** · `47281911b`

- direct.rs L372 (`crates/lucene-codecs/src/memory/direct.rs#L372`) · M54000

<a id="pcodecs47-pc47_101"></a>
## Pc47 101

Slice the shared byte pool using adjacent offsets and compare unsigned bytes then length.

No term copy needed on lookup.

**Compared paths** · memory/direct.rs:546–570 vs DirectPostingsFormat.java:535–552,705–722

**Commits** · `47281911b`

- direct.rs L546 (`crates/lucene-codecs/src/memory/direct.rs#L546`) · M54001, M54002, M54003, M54004

<a id="pcodecs47-pc47_105"></a>
## Pc47 105

Expose term count, aggregate totals, document count and stored index capabilities.

Constant-time metadata reads.

**Compared paths** · memory/direct.rs:573–610 vs DirectPostingsFormat.java:652–696

**Commits** · `47281911b`

- direct.rs L573 (`crates/lucene-codecs/src/memory/direct.rs#L573`) · M54005, M54006, M54007, M54008, M54009, M54010, M54011, M54012

<a id="pcodecs47-pc47_113"></a>
## Pc47 113

Start before first term or require NORMAL and pass runnable, transitions, suffix and optional start to intersection.

Rust explicitly rejects absent automaton components.

**Compared paths** · memory/direct.rs:613–650 vs DirectPostingsFormat.java:641–655

**Commits** · `47281911b`

- direct.rs L613 (`crates/lucene-codecs/src/memory/direct.rs#L613`) · M54013, M54014

<a id="pcodecs47-pc47_115"></a>
## Pc47 115

Dispatch by low or high layout and requested positions, selecting a one to four integer stride for skipped occurrences.

Borrowed enum values replace Java object reuse.

**Compared paths** · memory/direct.rs:655–700 vs DirectPostingsFormat.java:836–924

**Commits** · `47281911b`

- direct.rs L655 (`crates/lucene-codecs/src/memory/direct.rs#L655`) · M54015

<a id="pcodecs47-pc47_116"></a>
## Pc47 116

Format term count, posting count, occurrences and documents.

Pure diagnostic.

**Compared paths** · memory/direct.rs:704–713 vs DirectPostingsFormat.java:520–534

**Commits** · `47281911b`

- direct.rs L704 (`crates/lucene-codecs/src/memory/direct.rs#L704`) · M54016

<a id="pcodecs47-pc47_117"></a>
## Pc47 117

Filter invalid ordinals and advance through the term pool, saturating at end.

Rust bounds repeated exhaustion.

**Compared paths** · memory/direct.rs:725–743 vs DirectPostingsFormat.java:705–722

**Commits** · `47281911b`

- direct.rs L725 (`crates/lucene-codecs/src/memory/direct.rs#L725`) · M54017, M54018

<a id="pcodecs47-pc47_119"></a>
## Pc47 119

Binary search a half-open interval and map insertion point to found, next or end. End leaves prior ordinal untouched.

Same logarithmic search as inclusive Java bounds.

**Compared paths** · memory/direct.rs:749–777 vs DirectPostingsFormat.java:732–777

**Commits** · `47281911b`

- direct.rs L749 (`crates/lucene-codecs/src/memory/direct.rs#L749`) · M54019, M54020

