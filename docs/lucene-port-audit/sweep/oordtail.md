# Ordinal maps and related search helpers

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="oordtail-ord_test_cursors"></a>
## Ord test cursors

A cursor fixture reuses borrowed byte storage and can inject a read error. Its adapter passes mutable cursor references to the streaming merge.

Exercises consumption before mutation of the source buffer. No actual codec I/O.

**Compared paths** · ordinal_map/tests.rs:209–229 vs TermsEnumIndex.java:83–96, OrdinalMap.java:268–276

**Commits** · `536939dfa`, `cf85e49ba`

- tests.rs L209 (`crates/lucene-search/src/ordinal_map/tests.rs#L209`) · M78778, M78779

<a id="oordtail-ord_test_merges"></a>
## Ord test merges

Compare slice and streaming maps across empty, overlapping and fan-out inputs. Three equal-weight dictionaries separately check direct ordinal sequences [2,4], [0,4], [1,3] and the tie representative.

Both Rust builders share the merger. The three explicit expected slices add a separate byte-order check.

**Compared paths** · ordinal_map/tests.rs:237–280 vs OrdinalMap.java:268–331,400–424

**Commits** · `536939dfa`, `cf85e49ba`

- tests.rs L237 (`crates/lucene-search/src/ordinal_map/tests.rs#L237`) · M78780, M78781

<a id="oordtail-ord_test_failures"></a>
## Ord test failures

Checks propagation of a corruption error during priming and during advancement, and a zero-size mapping for zero cursors.

Injected failure only. Does not exercise downstream recovery or cache behavior.

**Compared paths** · ordinal_map/tests.rs:285–317 vs OrdinalMap.java:268–276,313–324

**Commits** · `536939dfa`, `cf85e49ba`

- tests.rs L285 (`crates/lucene-search/src/ordinal_map/tests.rs#L285`) · M78782, M78783, M78784

<a id="oordtail-ord_test_order"></a>
## Ord test order

Both input forms supply descending keys to exercise the debug assertion guarding strict dictionary order.

Sorted enumeration is a precondition. These assertions do not specify release error behavior.

**Compared paths** · ordinal_map/tests.rs:325–334 vs TermsEnumIndex.java:83–96, OrdinalMap.java:268–275

**Commits** · `536939dfa`, `cf85e49ba`

- tests.rs L325 (`crates/lucene-search/src/ordinal_map/tests.rs#L325`) · M78785, M78786

<a id="oordtail-ord_test_owners"></a>
## Ord test owners

Checks weighted owner selection and round trips for 2, 8, 128 and 1024 leaves plus an extra dictionary, including the equal-largest pair and an additional unique key.

The method is in captured local changes at source/local-source.patch:2119 onward. Commit names test file history only.

**Compared paths** · ordinal_map/tests.rs:337–351 vs OrdinalMap.java:61–111,127–155,284–298,412–418

**Commits** · `cf85e49ba`

- tests.rs L337 (`crates/lucene-search/src/ordinal_map/tests.rs#L337`) · M78787

<a id="oordtail-ord_cursor_forms"></a>
## Ord cursor forms

The trait declares a fallible borrowed next key. One implementation delegates to the codec and the slice adapter increments only on successful access. Local ordinals are implicit call counts.

Dense local dictionaries only. Java can consume enumerators that provide gapped ordinals.

**Compared paths** · ordinal_map.rs:88–112 vs TermsEnumIndex.java:83–96, OrdinalMap.java:159–167,289–311

**Commits** · `536939dfa`

- ordinal_map.rs L88 (`crates/lucene-search/src/ordinal_map.rs#L88`) · M78788, M78789, M78790

<a id="oordtail-ord_heap_push"></a>
## Ord heap push

Allocate one heap index per active leaf. Compare external current bytes lexicographically then break ties on input index. Peek is constant time and insertion bubbles up in logarithmic comparisons.

Byte comparison cost depends on shared prefixes. Java uses a cached prefix before its full comparison.

**Compared paths** · ordinal_map.rs:129–165 vs OrdinalMap.java:49–58,268–276, TermsEnumIndex.java:83–96,129–150

**Commits** · `536939dfa`

- ordinal_map.rs L129 (`crates/lucene-search/src/ordinal_map.rs#L129`) · M78791, M78792, M78793, M78794

<a id="oordtail-ord_heap_advance"></a>
## Ord heap advance

Advancing a sorted root needs one downward sift. Removal replaces the root with the last leaf then chooses the lesser child until order holds, with logarithmic comparisons.

Assumes the caller only updates the current minimum key and keeps the external key array valid.

**Compared paths** · ordinal_map.rs:171–206 vs OrdinalMap.java:313–324, PriorityQueue.java:226–233,258–266,317–340

**Commits** · `536939dfa`

- ordinal_map.rs L171 (`crates/lucene-search/src/ordinal_map.rs#L171`) · M78795, M78796, M78797

<a id="oordtail-ord_gauge"></a>
## Ord gauge

The relaxed byte gauge is paired with a lifetime handle per new map. The formula counts eight bytes per forward slot and twelve per global slot. Plain map clones share the handle.

This is per-map slot accounting. Java estimates retained mapping structures using its own compressed representation.

**Compared paths** · ordinal_map.rs:230–270 vs OrdinalMap.java:334–397,426–429

**Commits** · `886b61bd4`, `1651c7133`

- ordinal_map.rs L237 (`crates/lucene-search/src/ordinal_map.rs#L237`) · M78798, M78799

<a id="oordtail-ord_build_entry"></a>
## Ord build entry

Materialized input is adapted to cursors and the infallible result unwrapped. Streaming input delegates to the common fallible merge. Debug checks require strictly increasing terms.

Production callers must uphold the order precondition. No separate sort of term lists is performed.

**Compared paths** · ordinal_map.rs:293–334 vs OrdinalMap.java:127–176,268–276

**Commits** · `536939dfa`, `7b249a977`

- ordinal_map.rs L293 (`crates/lucene-search/src/ordinal_map.rs#L293`) · M78800, M78801

<a id="oordtail-ord_stream_merge"></a>
## Ord stream merge

Prime reusable per-leaf buffers and copy each new distinct key while draining equal minima into dense forward arrays. Advance or pop each contributing root. Optional dictionary retention ends when either term count or byte budget is exceeded. Merge uses logarithmic comparisons per local term.

The final representative call at lines 426–429 includes captured changes. Comparison counts exclude byte-copy cost and inverse construction.

**Compared paths** · ordinal_map.rs:340–429 vs OrdinalMap.java:268–335

**Commits** · `536939dfa`, `7b249a977`, `886b61bd4`

- ordinal_map.rs L340 (`crates/lucene-search/src/ordinal_map.rs#L340`) · M78802, M78803

<a id="oordtail-ord_cache_remap"></a>
## Ord cache remap

Reuse forward array handles for existing leaves and binary partition the remaining retained keys for each increasing new term. A missing term or missing owner can decline reuse. Inverse reuse requires an unchanged prefix and additions no larger than the smallest old nonempty dictionary.

Captured changes refine inverse reuse. This cache reuse operation has no direct counterpart in Java's fresh build.

**Compared paths** · ordinal_map.rs:441–506 vs OrdinalMap.java:127–176,268–335

**Commits** · `7b249a977`, `886b61bd4`

- ordinal_map.rs L441 (`crates/lucene-search/src/ordinal_map.rs#L441`) · M78804

<a id="oordtail-ord_weighted_owners"></a>
## Ord weighted owners

Sort segments by decreasing dictionary length then input order. Fill unassigned inverse slots on first sight and stop between leaves once all global keys have owners. Reject incomplete ownership. Cost is leaf sorting plus at most all forward entries and global initialization.

Captured source/local-source.patch adds the weighted helper. Commits describe the surrounding remap history. Java applies segment weights during its merge.

**Compared paths** · ordinal_map.rs:511–542 vs OrdinalMap.java:61–111,127–155,284–298

**Commits** · `7b249a977`, `886b61bd4`

- ordinal_map.rs L511 (`crates/lucene-search/src/ordinal_map.rs#L511`) · M78805

<a id="oordtail-ord_forward_access"></a>
## Ord forward access

Counts read array lengths. Segment access borrows a slice and individual lookups use checked conversions and indexing for optional direct i64 translations in constant time.

Java can expose an identity or delta-based view. These accessors do not resolve bytes.

**Compared paths** · ordinal_map.rs:546–572 vs OrdinalMap.java:350–395,404–405,422–424

**Commits** · `eb76a889c`, `7b249a977`

- ordinal_map.rs L546 (`crates/lucene-search/src/ordinal_map.rs#L546`) · M78806, M78807, M78808, M78809

<a id="oordtail-ord_inverse_access"></a>
## Ord inverse access

Optional indexed loads return the representative input segment and its local ordinal in constant time. Java maps weighted segment indices back and subtracts a stored delta.

Representative selection belongs to construction. Invalid Rust indices can produce absence.

**Compared paths** · ordinal_map.rs:577–591 vs OrdinalMap.java:412–419

**Commits** · `eb76a889c`, `7b249a977`

- ordinal_map.rs L577 (`crates/lucene-search/src/ordinal_map.rs#L577`) · M78810, M78811

<a id="oordtail-phrase_test_thresholds"></a>
## Phrase test thresholds

For 2000 sampled weights and 20 values each, the test compares an inverse competitive threshold with direct score comparison at nearby float boundaries. Zero and above-ceiling cases are covered.

Targets the Rust binary search inversion only. Java uses a direct similarity score.

**Compared paths** · phrase_scorer/tests.rs:9–44, phrase_scorer.rs:649–668 vs BM25Similarity.java:221–237, PhraseScorer.java:56–68

**Commits** · `44cae8a76`, `cf85e49ba`

- tests.rs L9 (`crates/lucene-search/src/phrase_scorer/tests.rs#L9`) · M78812

<a id="oordtail-phrase_test_collection"></a>
## Phrase test collection

Build deterministic postings and compare an unpruned all-hits collector and a top-five collector with threshold one against per-doc positional frequency and weight 1.5, sorting by descending score then ascending doc. Covers exact, sloppy, repeated, nine-slot and two orientations of a singleton pair.

No norms or deletes. The reference uses Rust frequency and scoring helpers, so this checks collection and wiring without an independent Java oracle.

**Compared paths** · phrase_scorer/tests.rs:58–250 vs PhraseScorer.java:56–95, ExactPhraseMatcher.java:96–182, SloppyPhraseMatcher.java:154–196, TopScoreDocCollector.java:97–163

**Commits** · `7867edc49`, `cf85e49ba`, `bea7bd0ba`

- tests.rs L58 (`crates/lucene-search/src/phrase_scorer/tests.rs#L58`) · M78813, M78814, M78815, M78816

<a id="oordtail-phrase_test_legs"></a>
## Phrase test legs

Fake legs expose list length and slot, advancing by indexed reads with a counter. The helper clones input position lists into separate leg cursors.

Fixture read counts exclude decoding, impacts and live documents.

**Compared paths** · phrase_scorer/tests.rs:260–282 vs ExactPhraseMatcher.java:96–145

**Commits** · `a7119ad47`

- tests.rs L260 (`crates/lucene-search/src/phrase_scorer/tests.rs#L260`) · M78817, M78818, M78819, M78820

<a id="oordtail-phrase_test_frequency"></a>
## Phrase test frequency

Across 3000 sampled nonempty lists of width two to eight, vary the lead and compare streamed exact counts with buffered counts, including first-match continuation and spaced offsets.

The sampled oracle is a Rust implementation over synthetic positions.

**Compared paths** · phrase_scorer/tests.rs:287–340 vs ExactPhraseMatcher.java:148–182, PhraseScorer.java:66–95

**Commits** · `a7119ad47`, `4bc4af6b8`

- tests.rs L287 (`crates/lucene-search/src/phrase_scorer/tests.rs#L287`) · M78821

<a id="oordtail-phrase_test_exhaustion"></a>
## Phrase test exhaustion

Use a singleton lead against a thousand common positions and bound the number of reads after the short list exhausts.

Negative synthetic coordinates exercise arithmetic only. The eight-read bound belongs to the fixture.

**Compared paths** · phrase_scorer/tests.rs:346–360 vs ExactPhraseMatcher.java:134–179

**Commits** · `a7119ad47`

- tests.rs L346 (`crates/lucene-search/src/phrase_scorer/tests.rs#L346`) · M78822

<a id="oordtail-phrase_test_continuation"></a>
## Phrase test continuation

Rotate widths two, three and nine on aligned positions with offsets twice the slot. Check that the first match consumes one read per leg and frequency resumes on the same cursors for counts through 65536.

Constructed dense exact matches only. This does not test sloppy movement or compressed decoding.

**Compared paths** · phrase_scorer/tests.rs:363–385 vs PhraseScorer.java:66–95, ExactPhraseMatcher.java:148–182

**Commits** · `4bc4af6b8`

- tests.rs L363 (`crates/lucene-search/src/phrase_scorer/tests.rs#L363`) · M78823

