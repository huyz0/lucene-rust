# Substring block search, suggestions and term grams

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs80-substring_posting_write"></a>
## Substring posting write

Expand builder vints into scratch, emit LSB-first 128-delta chunks with a width byte, then replace the list with fixed little-endian words if the latter occupy fewer bytes. Work is linear in entries plus bitmap words when selected.

The trigram table is specific to Substring90. Stock BINARY writes raw values and an optional document presence index.

**Compared paths** · substring.rs:287–344 vs Lucene90DocValuesConsumer.java:631–669

**Commits** · `cd0e5770f`

- substring.rs L287 (`crates/lucene-codecs/src/substring.rs#L287`) · M56544, M56545

<a id="pcodecs80-substring_data_write"></a>
## Substring data write

Partition ascending document IDs by shift, visit each value for headers and per-element grams, revisit for raw bytes, compress each nonempty block with LZ4, sort and deduplicate its keys and build postings. Write monotone addresses, sorted gram rows and concatenated payloads.

The producer callback must be stable across both passes. Empty blocks still have addresses. Java lacks this optional representation.

**Compared paths** · substring.rs:355–450,167–195 vs Lucene90DocValuesConsumer.java:631–683

**Commits** · `cd0e5770f`, `fcb579fe6`

- substring.rs L355 (`crates/lucene-codecs/src/substring.rs#L355`) · M56546

<a id="pcodecs80-substring_entry_open"></a>
## Substring entry open

Check shift, counts and signed region bounds, read monotone address metadata and open borrowed block, table and posting slices with constant-time access to size and shift. Individual block payloads remain compressed.

Region checks are local. Java variable-size binary fields use direct monotone addresses for individual values.

**Compared paths** · substring.rs:455–502,570–597 vs Lucene90DocValuesProducer.java:1370–1388

**Commits** · `cd0e5770f`

- substring.rs L455 (`crates/lucene-codecs/src/substring.rs#L455`) · M56547, M56548, M56554, M56555, M56556, M56557

<a id="pcodecs80-substring_block_access"></a>
## Substring block access

Construct a reusable empty block with negative ID via new. Borrow its sorted document list, address individual values by parallel start and end arrays, binary-search document IDs or take the full concatenated value region.

Ordinal reads require a valid slot. Reuse and data source identity matter to callers of the direct codec API.

**Compared paths** · substring.rs:504–546 vs Lucene90DocValuesProducer.java:1380–1389

**Commits** · `cd0e5770f`

- substring.rs L519 (`crates/lucene-codecs/src/substring.rs#L519`) · M56549, M56550, M56551, M56552, M56553

<a id="pcodecs80-substring_gram_table"></a>
## Substring gram table

Parse three fixed little-endian fields from a 16-byte row, binary-search gram keys in logarithmic time and return the posting tail starting at a checked offset.

The direct decoder expects a valid table index. Java traverses terms using transitions rather than gram rows.

**Compared paths** · substring.rs:599–634 vs IntersectTermsEnum.java:430–448

**Commits** · `cd0e5770f`

- substring.rs L602 (`crates/lucene-codecs/src/substring.rs#L602`) · M56558, M56559, M56560

<a id="pcodecs80-substring_gram_decode"></a>
## Substring gram decode

Enumerate set bits by clearing the lowest set bit or decode packed deltas in chunks, adding one per gap. Validate the selected representation and final block bound. Subsequent filters can borrow bitset bytes directly.

List counts come from metadata. Runtime scales with decoded entries and, for bitmap enumeration, words.

**Compared paths** · substring.rs:636–725 vs IntersectTermsEnum.java:448–506

**Commits** · `cd0e5770f`

- substring.rs L640 (`crates/lucene-codecs/src/substring.rs#L640`) · M56561, M56562

<a id="pcodecs80-substring_candidate_intersection"></a>
## Substring candidate intersection

Return All for an empty gram set or no blocks for a missing key. Order grams by frequency, announce postings, materialize the rarest list and retain ascending IDs using word probes or a two-pointer intersection. Stop once estimated decode work exceeds block savings.

The heuristic uses 700 decodes per block and can leave extra candidates. The matcher still verifies actual values. Java has no block-gram intersection here.

**Compared paths** · substring.rs:727–776,951–962 vs IntersectTermsEnum.java:448–506

**Commits** · `cd0e5770f`, `c20b8b64f`

- substring.rs L733 (`crates/lucene-codecs/src/substring.rs#L733`) · M56563, M56570

<a id="pcodecs80-substring_prefetch"></a>
## Substring prefetch

Announce a small gram table wholesale, cap individual and combined posting slices, and batch consecutive requests for candidate blocks using monotone addresses. Ignore failed prefetch and skip empty ranges. The first compressed block can exceed the byte window.

Prefetch hints depend on store implementation. The Java producer asks for the first address page separately.

**Compared paths** · substring.rs:778–851 vs Lucene90DocValuesProducer.java:1370–1379

**Commits** · `c20b8b64f`

- substring.rs L780 (`crates/lucene-codecs/src/substring.rs#L780`) · M56564, M56565, M56566

<a id="pcodecs80-substring_block_decompression"></a>
## Substring block decompression

Reuse the cached block number, otherwise clear vectors, check addresses and decompressed length, ask the optional reserver and decode into the reusable buffer. Reconstruct document IDs and byte boundaries, then binary-search for value lookups.

Costs scale with block bytes and document count. The reservation applies to decompressed length. Java reads a value from its field-bound bytes slice.

**Compared paths** · substring.rs:853–948 vs Lucene90DocValuesProducer.java:1380–1389

**Commits** · `cd0e5770f`, `c20b8b64f`, `28f34c2c9`

- substring.rs L855 (`crates/lucene-codecs/src/substring.rs#L855`) · M56567, M56568, M56569

<a id="pcodecs80-substring_regexp_dfa"></a>
## Substring regexp dfa

Run byte transitions from the compiled start state, stopping at a dead state. On an accepting state for all UTF-8 suffixes, validate the rest in one call. Otherwise test the final state after consuming all bytes.

Runs on a single stored value. The Java terms path can reuse automaton states across common prefixes.

**Compared paths** · substring.rs:998–1013 vs RegexpQuery.java:166–194, IntersectTermsEnum.java:498–517

**Commits** · `cd0e5770f`

- substring.rs L1000 (`crates/lucene-codecs/src/substring.rs#L1000`) · M56571

<a id="pcodecs80-substring_glob_segments"></a>
## Substring glob segments

Split on stars, anchor both ends, choose each middle segment's longest literal and use its hits to propose full segment comparisons. Question marks occupy one ASCII byte. For non-ASCII values with a question mark, delegate to the code-point-aware wildcard matcher.

Anchor occurrences may overlap. Full comparisons scale with proposed starts and segment width. Java compiles wildcard syntax to an automaton.

**Compared paths** · substring.rs:1037–1142 vs WildcardQuery.java:84–113

**Commits** · `cd0e5770f`

- substring.rs L1037 (`crates/lucene-codecs/src/substring.rs#L1037`) · M56572, M56573, M56574, M56575

<a id="pcodecs80-substring_wildcard_syntax"></a>
## Substring wildcard syntax

Parse escapes including a trailing backslash, coalesce consecutive stars and concatenate literal UTF-8 bytes. Quote all metacharacters for literal queries. Lowercase ASCII into reusable scratch or allocate lowercase Unicode text.

Case normalization is part of this field's query contract. Java WildcardQuery itself interprets the supplied pattern directly.

**Compared paths** · substring.rs:1151–1201 vs WildcardQuery.java:84–113

**Commits** · `cd0e5770f`

- substring.rs L1152 (`crates/lucene-codecs/src/substring.rs#L1152`) · M56576, M56577, M56578

<a id="pcodecs80-substring_wildcard_build"></a>
## Substring wildcard build

Build boundary-aware folded literal trigrams, omit unsafe non-ASCII grams for case-insensitive matching and deduplicate keys. Dispatch special forms to equality, prefix, suffix, contains or any-value tests and attach a longest-run prefilter to general globs.

Both contains and exact quote caller text. Literal extraction can leave no useful gram for short inputs.

**Compared paths** · substring.rs:1203–1272 vs WildcardQuery.java:84–113

**Commits** · `cd0e5770f`

- substring.rs L1209 (`crates/lucene-codecs/src/substring.rs#L1209`) · M56579, M56580, M56581

<a id="pcodecs80-substring_regexp_build"></a>
## Substring regexp build

Parse explicit or default syntax flags, derive required trigram keys and literal filters, exclude unsafe folds and optionally retain a compiled DFA. Fallback keeps the parsed matcher.

Filter selection and exact matching are separate. Java builds an automaton with syntax and match flags and a determinization budget.

**Compared paths** · substring.rs:1274–1336 vs RegexpQuery.java:166–194

**Commits** · `cd0e5770f`, `61e3308b4`

- substring.rs L1277 (`crates/lucene-codecs/src/substring.rs#L1277`) · M56582, M56583

<a id="pcodecs80-substring_test_value"></a>
## Substring test value

Expose mandatory grams and the Any specialization. Split joined values at the reserved byte, lowercase when requested and dispatch each element to specialized string, wildcard or regex matching. Stop at first match.

The 0xff separator assumes text elements. Java term matching receives distinct terms.

**Compared paths** · substring.rs:1338–1374 vs WildcardQuery.java:84–113, RegexpQuery.java:166–194

**Commits** · `cd0e5770f`, `fcb579fe6`

- substring.rs L1339 (`crates/lucene-codecs/src/substring.rs#L1339`) · M56584, M56585, M56586, M56587

<a id="pcodecs80-substring_collect_values"></a>
## Substring collect values

Search concatenated block bytes for literal occurrences, reject hits straddling document boundaries and verify relevant elements when required. Reuse a folded block buffer for ASCII and fall back to per-document checks when Unicode lowercasing may change offsets.

At most one emitted ID per document. The Java comparator is pattern interpretation only.

**Compared paths** · substring.rs:1376–1446 vs WildcardQuery.java:84–113, RegexpQuery.java:166–194

**Commits** · `cd0e5770f`, `fcb579fe6`

- substring.rs L1381 (`crates/lucene-codecs/src/substring.rs#L1381`) · M56588, M56589, M56590

<a id="pcodecs80-codec_suggest_limits"></a>
## Codec suggest limits

Check direct decoding at signed extremes and legal endpoints. Exercise an FST containing the maximum signed output through lookup and request usize::MAX results on a four-hit prefix.

The large-cost integration assertion checks result length. The reserve fixture exercises a large request with few actual matches.

**Compared paths** · suggest/tests.rs:14–40 vs WFSTCompletionLookup.java:183–198,257–266

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L14 (`crates/lucene-codecs/src/suggest/tests.rs#L14`) · M56591, M56592

<a id="pcodecs80-codec_suggest_weights"></a>
## Codec suggest weights

Use eight terms including a tie and overlapping prefixes. Check six weight round trips, reversed ordering, typed exact lookups and one missing key.

The Rust tests cover a wider unsigned domain than Java accepts. They use a locally built FST.

**Compared paths** · suggest/tests.rs:42–82 vs WFSTCompletionLookup.java:237–266

**Commits** · `dae987f06`, `03b6c7c59`

- tests.rs L42 (`crates/lucene-codecs/src/suggest/tests.rs#L42`) · M56593, M56594, M56595, M56596

<a id="pcodecs80-codec_suggest_build_cases"></a>
## Codec suggest build cases

Reverse the input, try both orders of unequal weights for the same key and test empty input through empty-prefix lookup. Check individual surviving costs.

The reverse-order case probes one named key. These small examples do not exercise external sorting.

**Compared paths** · suggest/tests.rs:90–122,323–326 vs WFSTCompletionLookup.java:100–130,162–164

**Commits** · `dae987f06`, `eb76a889c`, `03b6c7c59`

- tests.rs L90 (`crates/lucene-codecs/src/suggest/tests.rs#L90`) · M56597, M56598, M56608

<a id="pcodecs80-codec_suggest_order_cases"></a>
## Codec suggest order cases

Assert weighted suffix order for a two-result cutoff and the full prefix. Compare an empty continuation against a longer equal-weight suffix both when both fit and when one must be evicted.

The cutoff case exercises the heap tie direction. Input keys are ASCII.

**Compared paths** · suggest/tests.rs:125–197 vs WFSTCompletionLookup.java:194–213, Util.java:213–251

**Commits** · `dae987f06`, `463052801`, `03b6c7c59`

- tests.rs L125 (`crates/lucene-codecs/src/suggest/tests.rs#L125`) · M56599, M56600, M56601

<a id="pcodecs80-codec_suggest_prefix_cases"></a>
## Codec suggest prefix cases

Cover a terminal exact prefix, two absent prefixes, zero and oversized counts, and empty-prefix enumeration with a maximum weight and monotonicity check.

Both absent prefixes exceed the last fixture key. Java asserts a positive requested count.

**Compared paths** · suggest/tests.rs:200–260 vs WFSTCompletionLookup.java:151–213

**Commits** · `dae987f06`, `03b6c7c59`

- tests.rs L200 (`crates/lucene-codecs/src/suggest/tests.rs#L200`) · M56602, M56603, M56604, M56605, M56606

<a id="pcodecs80-codec_suggest_exact_first"></a>
## Codec suggest exact first

Check that a lighter exact hit consumes the first slot, including when only one slot remains. Compare both modes on a nonterminal prefix, a terminal-only result and a miss.

These are expected-output assertions on a small fixed dictionary.

**Compared paths** · suggest/tests.rs:267–320 vs WFSTCompletionLookup.java:185–198

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L267 (`crates/lucene-codecs/src/suggest/tests.rs#L267`) · M56607

<a id="pcodecs80-codec_suggest_weight_codec"></a>
## Codec suggest weight codec

Invert weight by subtraction from u32::MAX into i64 and recover its low 32 bits by wrapping subtraction. This reverses order and round-trips every legal input of this API.

The Java ceiling is Integer.MAX_VALUE. Equal numeric weights in the two helpers have different costs.

**Compared paths** · suggest.rs:115–131 vs WFSTCompletionLookup.java:256–267

**Commits** · `dae987f06`, `eb76a889c`

- suggest.rs L115 (`crates/lucene-codecs/src/suggest.rs#L115`) · M56609, M56610

<a id="pcodecs80-codec_suggest_build"></a>
## Codec suggest build

Copy entries into owned storage, sort by key ascending and weight descending, deduplicate by key and encode costs for the typed byte FST builder. Java keeps the first key from a sorted iterator and adds it to an incremental compiler.

The Rust codec helper documents a small in-memory dictionary. This scope excludes the separate lucene-suggest crate.

**Compared paths** · suggest.rs:154–165 vs WFSTCompletionLookup.java:100–130

**Commits** · `dae987f06`, `eb76a889c`

- suggest.rs L154 (`crates/lucene-codecs/src/suggest.rs#L154`) · M56611

<a id="pcodecs80-codec_suggest_lookup"></a>
## Codec suggest lookup

Handle an exact hit before ranking, then seek the ceiling and enumerate the prefix. Reverse a weight-first ordering with opposite suffix tie direction so heap eviction preserves smaller suffixes. Cap initial reserve and sort survivors by descending weight then ascending suffix.

Lookup work follows prefix population even for small requested counts. Java uses a bounded shortest-path search and returns full keys.

**Compared paths** · suggest.rs:188–297,310–320 vs WFSTCompletionLookup.java:151–234, Util.java:205–251,340–404

**Commits** · `dae987f06`, `eb76a889c`, `463052801`

- suggest.rs L188 (`crates/lucene-codecs/src/suggest.rs#L188`) · M56612, M56613, M56614

<a id="pcodecs80-term_ngram_keys"></a>
## Term ngram keys

Pad with symbol 256, append all two- and three-symbol windows and tag lengths in the key's high bits. Fixed shifts use nine bits per symbol.

Input symbols must fit the byte-plus-boundary alphabet. Java compares automaton transitions and common suffixes on the term dictionary.

**Compared paths** · term_ngram.rs:35–59 vs IntersectTermsEnum.java:430–506

**Commits** · `6ab95984d`

- term_ngram.rs L35 (`crates/lucene-codecs/src/term_ngram.rs#L35`) · M56615, M56616, M56617

<a id="pcodecs80-term_ngram_build"></a>
## Term ngram build

Feed sorted terms to a builder, retaining concatenated term bytes and ordinal offsets. Encode unique grams per term as delta postings and flatten lists at finish. Term slices and term counts use offsets and gram counts use a map.

Offsets have a 32-bit representation. Lookup requires a valid term ordinal. This is a Rust-specific auxiliary dictionary.

**Compared paths** · term_ngram.rs:79–102,195–235 vs IntersectTermsEnum.java:430–506

**Commits** · `6ab95984d`

- term_ngram.rs L79 (`crates/lucene-codecs/src/term_ngram.rs#L79`) · M56618, M56619, M56620, M56621

<a id="pcodecs80-term_ngram_candidates"></a>
## Term ngram candidates

Sort gram keys by count, decode ascending vInt ordinal lists, reject an oversized first list, return early for a missing gram and compact a copy of the first list via ascending intersections. The term walk verifies candidates.

No keys or a broad first list signal a fallback. The limit applies to the rarest list and does not bound combined decoded lists.

**Compared paths** · term_ngram.rs:111–164, blocktree/wildcard_walk.rs:12–29 vs IntersectTermsEnum.java:430–506

**Commits** · `6ab95984d`, `9d8a0f527`

- term_ngram.rs L111 (`crates/lucene-codecs/src/term_ngram.rs#L111`) · M56622, M56623

