# BlockTree query paths, opening and trie construction

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs14-tree_fuzzy_paths"></a>
## Tree fuzzy paths

Compiled Levenshtein iteration uses the trie walk and records accepted edits. A prefix scan can instead run the bounded matcher directly. Tightening never increases the budget. Rust restarts a reduced compiled walk and filters through the remembered term, while Java computes an automaton floor and starts from there.

Edit distance is meaningful after a yield. Restart work depends on the smaller language before that boundary.

**Compared paths** · blocktree.rs:3217–3246,3896–3904,3956–4005 and blocktree/fuzzy_walk.rs:15–46 vs FuzzyTermsEnum.java:176–267

**Commits** · `536939dfa`, `ce1e62a3a`, `d58091e01`

- blocktree.rs L3217 (`crates/lucene-codecs/src/blocktree.rs#L3217`) · M51297, M51328, M51329, M51330, M51331, M51332, M51333

<a id="pcodecs14-tree_regexp_dispatch"></a>
## Tree regexp dispatch

The stats adapter strips posting pointers from results. Compiled patterns without literal prefixes may select an n-gram candidate walk. Other compiled patterns traverse the trie. A missing eager DFA selects lazy NFA determinization or a single complexity error.

N-grams and the explicit lazy state budget are Rust mechanisms. A refusal to build the NFA differs from exhausting the lazy budget while walking.

**Compared paths** · blocktree.rs:3255–3303,4721–4748 vs CompiledAutomaton.java:240–265,348–359 and FieldReader.java:163–179

**Commits** · `6ab95984d`, `7867edc49`, `2c2c56f54`

- blocktree.rs L3255 (`crates/lucene-codecs/src/blocktree.rs#L3255`) · M51298, M51299, M51352, M51353

<a id="pcodecs14-tree_regex_test_controls"></a>
## Tree regex test controls

Hidden helpers inspect successful side-index initialization and force the lazy automaton with a caller-specified limit if the pattern has an NFA.

Test hooks only. The forced lazy path bypasses eager total-language simplification.

**Compared paths** · blocktree.rs:3308–3332 vs FieldReader.java:163–179, IntersectTermsEnum.java:74–124

**Commits** · `6ab95984d`, `7867edc49`

- blocktree.rs L3308 (`crates/lucene-codecs/src/blocktree.rs#L3308`) · M51300, M51301

<a id="pcodecs14-tree_posting_arrays"></a>
## Tree posting arrays

An exact seek returns absence or statistics with pointers. A pulsed term supplies a singleton directly. Other terms need a document input and decode posting arrays with requested flags. The state-taking helper skips the seek.

Owned results grow with document frequency. Java delegates to its posting cursor. The pulsed helper receives total term frequency independently of flags.

**Compared paths** · blocktree.rs:3339–3373,3434–3447 vs SegmentTermsEnum.java:990–1014 and Lucene104PostingsReader.java:256–284,640–653

**Commits** · `620d7c108`, `eb76a889c`

- blocktree.rs L3339 (`crates/lucene-codecs/src/blocktree.rs#L3339`) · M51302, M51303, M51307

<a id="pcodecs14-tree_posting_cursor"></a>
## Tree posting cursor

After the term-state lookup the convenience cursor route hands metadata, frequency and flags to the on-demand document decoder. The default requests frequencies and impacts.

This path uses the multi-document constructor. The separate state-taking lazy_postings_for helper dispatches singletons.

**Compared paths** · blocktree.rs:3378–3404 and postings.rs:1143–1158 vs SegmentTermsEnum.java:990–1000 and Lucene104PostingsReader.java:256–284,900–967

**Commits** · `082f85bf1`, `eb76a889c`

- blocktree.rs L3378 (`crates/lucene-codecs/src/blocktree.rs#L3378`) · M51304, M51305

<a id="pcodecs14-tree_reuse_postings"></a>
## Tree reuse postings

Fills an existing Postings container without requesting impacts. A validated singleton clears all previous arrays before inserting its document and frequency. Other terms delegate to read_postings_into.

Storage reuse depends on decoder generation and existing capacity. A reused output is still an array of results.

**Compared paths** · blocktree.rs:3451–3481 vs SegmentTermsEnum.java:990–1000 and Lucene104PostingsReader.java:256–284,640–653

**Commits** · `4e5d6dbe3`

- blocktree.rs L3451 (`crates/lucene-codecs/src/blocktree.rs#L3451`) · M51308

<a id="pcodecs14-tree_full_positions"></a>
## Tree full positions

Both paths read posting frequencies first. One returns occurrence records grouped per document and one returns flat integer positions, start offsets and postings. Decoded storage scales with the requested posting list and occurrences.

Whole-term retrieval. Flat storage avoids a position vector per document and omits occurrence extras.

**Compared paths** · blocktree.rs:3410–3430,3624–3645 vs Lucene104PostingsReader.java:900–924,1295–1346

**Commits** · `e6a1b00fd`, `a8979055d`

- blocktree.rs L3410 (`crates/lucene-codecs/src/blocktree.rs#L3410`) · M51306, M51312

<a id="pcodecs14-tree_selected_positions"></a>
## Tree selected positions

Maps requested posting indices to ranges via supplied frequencies and total occurrence count. Missing terms return empty values and zero boundaries. Current-format decoding skips untouched full blocks. The full-record version includes offsets and payloads.

The document input parameter is unused here. Ordinals need physical posting order and matching complete frequencies. Retired decoders have separate position handling.

**Compared paths** · blocktree.rs:3490–3554 and postings.rs:2072–2144,2622–2690,2808–2934 vs Lucene104PostingsReader.java:926–968,1295–1346

**Commits** · `e33494493`, `eb76a889c`

- blocktree.rs L3490 (`crates/lucene-codecs/src/blocktree.rs#L3490`) · M51309, M51310

<a id="pcodecs14-tree_document_occurrences"></a>
## Tree document occurrences

Tests term presence and singleton document equality. Reads all occurrences of a matching singleton through the selected-document helper, otherwise forwards document ID and posting metadata to the skip-aware decoder.

Returned data includes every occurrence in the selected document. Skip capability depends on postings format.

**Compared paths** · blocktree.rs:3574–3618 and postings.rs:2895–2916 vs Lucene104PostingsReader.java:926–968,1295–1346

**Commits** · `1cee6b512`, `eb76a889c`

- blocktree.rs L3574 (`crates/lucene-codecs/src/blocktree.rs#L3574`) · M51311

<a id="pcodecs14-tree_field_collection_views"></a>
## Tree field collection views

A vector holds opened fields in supplied order or starts empty. One view clones descriptors excluding named fields, another assigns an exact-lookup exclusion set to one field. Clones share backing files while copying owned boundaries.

The exclusions target exact lookups. Iteration retains its own semantics. These reader-view constructors are Rust-specific.

**Compared paths** · blocktree.rs:2820–2845,3656–3688,3834–3836 vs Lucene103BlockTreeTermsReader.java:260–301 and FieldReader.java:60–104

**Commits** · `a4db3a8d3`, `ee9ad583c`, `80e1059c1`

- blocktree.rs L3656 (`crates/lucene-codecs/src/blocktree.rs#L3656`) · M51313, M51314, M51315, M51323

<a id="pcodecs14-tree_group_merge"></a>
## Tree group merge

Consumes opened groups, checks each arriving name against accumulated fields and stores the group's three document, position and payload bases before appending. Java keeps separate delegates by suffix.

Group order controls enumeration. Duplicate detection work depends on prior fields. Does not itself concatenate posting files.

**Compared paths** · blocktree.rs:3696–3708 and per_field_postings.rs:1189–1214 vs PerFieldPostingsFormat.java:292–340

**Commits** · `4ba88df68`

- blocktree.rs L3696 (`crates/lucene-codecs/src/blocktree.rs#L3696`) · M51316

<a id="pcodecs14-tree_legacy_field_state"></a>
## Tree legacy field state

Constructs a dictionary field over a retired FST, retaining the declared posting generation, statistics, bounds, options and shared terms input. Initializes scratch and side-index state, zero posting bases and no exclusions.

Construction consumes supplied metadata. The accessor reports the posting generation and does not decode a block.

**Compared paths** · blocktree.rs:3715–3749 vs Lucene90BlockTreeTermsReader.java:181–226 and FieldReader.java:60–88

**Commits** · `ee9ad583c`, `31cb1cb9a`, `0423a08bf`

- blocktree.rs L3715 (`crates/lucene-codecs/src/blocktree.rs#L3715`) · M51317, M51318

<a id="pcodecs14-tree_field_statistics_and_lookup"></a>
## Tree field statistics and lookup

Updating a named field replaces the collection totals but retains the number of terms represented. Both update and lookup search the field vector by name. Full enumeration borrows descriptors in their stored order.

LiveSegment uses the update for a subset of terms. Java uses an indexed map for lookup and a separate ordered list for iteration.

**Compared paths** · blocktree.rs:3758–3782, live_segment.rs:189–207 vs Lucene103BlockTreeTermsReader.java:260–300 and FieldReader.java:139–161

**Commits** · `a4db3a8d3`, `3be66526f`, `ecdbdbfb2`

- blocktree.rs L3758 (`crates/lucene-codecs/src/blocktree.rs#L3758`) · M51319, M51320, M51321

<a id="pcodecs14-tree_transfer_dictionary"></a>
## Tree transfer dictionary

Maps each name to field metadata and walks every term, copying its bytes and retaining statistics and posting pointers in transfer structures. State is decoded at the current position without a new seek.

A full conversion used by wrappers. Cost grows with term vocabulary, field metadata lookup and owned bytes.

**Compared paths** · blocktree.rs:3791–3827 and lucene-test-framework/src/codecs/bloom.rs:142–162 vs Lucene103BlockTreeTermsReader.java:287–301, SegmentTermsEnum.java:881–968,1038–1046 and BloomFilteringPostingsFormat.java:145–213

**Commits** · `359f5273c`, `83d4d9810`

- blocktree.rs L3791 (`crates/lucene-codecs/src/blocktree.rs#L3791`) · M51322

<a id="pcodecs14-tree_matcher_interface"></a>
## Tree matcher interface

The matcher contract requires acceptance for one term. Defaults expose a static cost flag and no prefix or seek hint. A matcher with a proof can specify an exclusive skip target or end of the language.

The required matches declaration has no body. This internal trait permits a scan even without a DFA.

**Compared paths** · blocktree.rs:3845–3881 vs AutomatonTermsEnum.java:129–145,195–227 and IntersectTermsEnum.java:376–446

**Commits** · `eb76a889c`, `536939dfa`, `7867edc49`

- blocktree.rs L3861 (`crates/lucene-codecs/src/blocktree.rs#L3861`) · M51324, M51325, M51326, M51327

<a id="pcodecs14-tree_matcher_filter"></a>
## Tree matcher filter

An optional incremental walker screens candidates before the exact matcher, retaining a dead-prefix depth for the last rejected term. With a DFA the depth can drive next-live-byte seeking. Without one the inner matcher supplies any prefix proof.

Incremental rejection requires the DFA to cover all true matches. The separate trie traversal does not use this filter for every query.

**Compared paths** · blocktree.rs:4030–4083 vs AutomatonTermsEnum.java:129–145,195–262 and IntersectTermsEnum.java:376–446

**Commits** · `7867edc49`, `d58091e01`

- blocktree.rs L4030 (`crates/lucene-codecs/src/blocktree.rs#L4030`) · M51334, M51335, M51336, M51337, M51338

<a id="pcodecs14-tree_scan_intersection"></a>
## Tree scan intersection

Starts at the first key or seeks to a literal prefix. Acceptances copy bytes and obtain posting state, then advance. Rejections step or seek past dead prefixes. An exclusive bound increments the last non-FF byte after trimming. Saturating counters track skip credit and can disable jumps after warmup.

An all-FF or empty prefix has no finite upper bound. A decode error ends this walk. Heuristic changes affect work, not the intended accepted language.

**Compared paths** · blocktree.rs:4122–4308,4757–4773 vs AutomatonTermsEnum.java:129–145,195–262 and IntersectTermsEnum.java:364–446

**Commits** · `536939dfa`, `7867edc49`, `7a67a654b`, `eb76a889c`

- blocktree.rs L4122 (`crates/lucene-codecs/src/blocktree.rs#L4122`) · M51339, M51340, M51341, M51342, M51354

<a id="pcodecs14-tree_dfa_stack"></a>
## Tree dfa stack

Initializes a cursor and automaton without loading entries. Per-depth arrays grow together and record the current state, optional trie node and whether later entries are dead. A separate visited collection tracks loaded block addresses.

Depth storage is reused across siblings. The address collection follows visited blocks.

**Compared paths** · blocktree.rs:4358–4381 vs IntersectTermsEnum.java:74–124,138–195 and IntersectTermsEnumFrame.java:123–139

**Commits** · `6ab95984d`, `31cb1cb9a`, `d58091e01`

- blocktree.rs L4358 (`crates/lucene-codecs/src/blocktree.rs#L4358`) · M51343, M51344

<a id="pcodecs14-tree_dfa_floors"></a>
## Tree dfa floors

For known floor data, uses first live label to skip floors while retaining the initial block if the prefix itself is accepted. Non-floor traversal loads sequentially. A successful load is registered before returning.

Absence of viable labels ends the frame unless an empty suffix remains eligible. An exhausted determinization budget is an error.

**Compared paths** · blocktree.rs:4388–4437 and blocktree/wildcard_walk.rs:136–156 vs IntersectTermsEnumFrame.java:106–170

**Commits** · `6ab95984d`, `463052801`, `d58091e01`

- blocktree.rs L4388 (`crates/lucene-codecs/src/blocktree.rs#L4388`) · M51345, M51346

<a id="pcodecs14-tree_dfa_traversal"></a>
## Tree dfa traversal

Depth-first traversal pops exhausted frames, rejects labels outside live bounds, steps suffix bytes, and pushes a child after checking trie and block pointers. Accepted terminal keys return owned bytes and decoded posting state. A traversal error ends iteration.

Bounds may be reused while scanning rejected entries. The UTF-8 shortcut is specific to an eligible automaton state. Java also passes a common suffix from the compiled automaton.

**Compared paths** · blocktree.rs:4443–4570,4625–4634 vs IntersectTermsEnum.java:166–199,364–548 and IntersectTermsEnumFrame.java:245–322

**Commits** · `6ab95984d`, `d58091e01`, `1d63ce32b`

- blocktree.rs L4443 (`crates/lucene-codecs/src/blocktree.rs#L4443`) · M51347, M51349

<a id="pcodecs14-tree_compiled_dispatch"></a>
## Tree compiled dispatch

Empty returns no term, all iterates the dictionary and snapshots state, single consumes its pending key and performs one lookup, and normal delegates to the automaton walk.

The no-match cases and errors consume pending state. All returned term keys are owned.

**Compared paths** · blocktree.rs:3192–3211,4587–4618 vs CompiledAutomaton.java:348–359 and FieldReader.java:163–179

**Commits** · `a2d493b08`

- blocktree.rs L4587 (`crates/lucene-codecs/src/blocktree.rs#L4587`) · M51348

<a id="pcodecs14-tree_ngram_selection"></a>
## Tree ngram selection

Eligible wide walks increment a relaxed counter and may build a shared index after two earlier requests. Term count is capped at two million and candidates at one eighth of the vocabulary for this route. Candidate terms are verified against the DFA and looked up for state.

Rust-specific accelerator. Build failure can fall back to a trie walk. Counts and term lengths both affect cost.

**Compared paths** · blocktree.rs:3269–3289,4640–4716 vs IntersectTermsEnum.java:376–448,527–548

**Commits** · `6ab95984d`

- blocktree.rs L4657 (`crates/lucene-codecs/src/blocktree.rs#L4657`) · M51350, M51351

<a id="pcodecs14-tree_read_bounds"></a>
## Tree read bounds

Bounds length-prefixed byte strings and regions by available bytes before allocation or reading. Reads a single total for DOCS or separate occurrence and document-frequency sums otherwise.

Segment metadata decoding only. Complete footer checks happen at a higher level.

**Compared paths** · blocktree.rs:4786–4820,5255–5270 vs Lucene103BlockTreeTermsReader.java:168–182,247–255 and SegmentTermsEnumFrame.java:162–236

**Commits** · `a4db3a8d3`, `eb76a889c`, `ee9ad583c`

- blocktree.rs L4786 (`crates/lucene-codecs/src/blocktree.rs#L4786`) · M51355, M51356, M51363

<a id="pcodecs14-tree_node_io"></a>
## Tree node io

Checked byte and eight-byte reads use little-endian order. Child pointer deltas reconstruct only the indicated one to eight bytes by shifting and combining them.

The width derives from a three-bit header. Java can read an entire padded word and mask it.

**Compared paths** · blocktree.rs:4863–4903 vs TrieReader.java:85–111,220–224

**Commits** · `95d70f346`, `eb76a889c`

- blocktree.rs L4863 (`crates/lucene-codecs/src/blocktree.rs#L4863`) · M51357, M51358, M51359

<a id="pcodecs14-tree_node_shape"></a>
## Tree node shape

Dispatches on the low two bits. Leaf nodes decode a pointer and flags, single children add label and backward delta with optional encoded output, and plural children add strategy, width and optional floor position derived from the child count.

The first word is read at node load. Referenced tables are checked at use. No child enumeration required.

**Compared paths** · blocktree.rs:4927–5079 vs TrieReader.java:85–184

**Commits** · `95d70f346`, `eb76a889c`

- blocktree.rs L4927 (`crates/lucene-codecs/src/blocktree.rs#L4927`) · M51360

<a id="pcodecs14-tree_child_lookup"></a>
## Tree child lookup

A leaf has no child. Single children require the stored label, and multi-child nodes use the minimum directly or compute rank via byte popcounts or binary search over present or absent labels. A checked backward delta locates the next node.

One byte of label space bounds all three strategies. Java uses masked word popcounts for the bitmap strategy.

**Compared paths** · blocktree.rs:5097–5141,5180–5253 vs TrieReader.java:186–227 and TrieBuilder.java:518–646

**Commits** · `95d70f346`, `eb76a889c`

- blocktree.rs L5097 (`crates/lucene-codecs/src/blocktree.rs#L5097`) · M51361, M51362

<a id="pcodecs14-tree_unpack_lowercase"></a>
## Tree unpack lowercase

Copies the packed section, recombines the upper two bits from three byte groups, maps every output byte back into the original range and patches delta-coded exceptions with explicit index bounds.

Linear in unpacked length and exception count. No assertion about compiler vectorization.

**Compared paths** · blocktree.rs:5287–5321 vs LowercaseAsciiCompression.java:131–160 and CompressionAlgorithm.java:34–39

**Commits** · `5f1cb3f46`, `7eb360aa0`

- blocktree.rs L5287 (`crates/lucene-codecs/src/blocktree.rs#L5287`) · M51364

<a id="pcodecs14-tree_test_decode"></a>
## Tree test decode

Full decode recursively loads physical blocks and visits each entry and child with a cloned prefix. It rejects depth over 10000 and uses Lucene104 metadata with zero bases.

Test-only path without Zstd. Excludes production traversal.

**Compared paths** · blocktree.rs:5332–5406 vs SegmentTermsEnumFrame.java:162–236,321–385,464–508 and SegmentTermsEnum.java:881–968

**Commits** · `a4db3a8d3`, `fa3554ead`, `a3eb9553e`

- blocktree.rs L5332 (`crates/lucene-codecs/src/blocktree.rs#L5332`) · M51365, M51366

<a id="pcodecs14-tree_dictionary_open"></a>
## Tree dictionary open

Open copies tim and tip, while open_shared uses shared inputs. Identifies old codecs and Zstd, checks embedded postings header, block size, counts, bounds, root offsets and node shape. Reads optional dictionary and checks metadata CRC.

Terms and index footer lengths and checksum syntax are separate from full file verification. Physical term blocks wait until lookup.

**Compared paths** · blocktree.rs:5414–5676 vs Lucene103BlockTreeTermsReader.java:106–237, FieldReader.java:60–87 and TrieReader.java:78–85

**Commits** · `a4db3a8d3`, `eb76a889c`, `ee9ad583c`, `0423a08bf`

- blocktree.rs L5414 (`crates/lucene-codecs/src/blocktree.rs#L5414`) · M51367, M51368

<a id="pcodecs14-tree_trie_insert"></a>
## Tree trie insert

Retains empty output separately and nonempty keys as owned complete byte vectors. Append moves sorted entries at higher levels. Java records prefix deltas.

Transient representation during index construction.

**Compared paths** · blocktree_writer.rs:121–150 vs TrieBuilder.java:93–165

**Commits** · `9d7d0c664`

- blocktree_writer.rs L121 (`crates/lucene-codecs/src/blocktree_writer.rs#L121`) · M51369, M51370

<a id="pcodecs14-tree_trie_frontier"></a>
## Tree trie frontier

Compares adjacent common lengths, freezes child before parent and resets frontier. Saves relative root plus eight-byte padding. Java retains prefix lengths.

Maximum key depth bounds the frontier, separate from retained key storage.

**Compared paths** · blocktree_writer.rs:158–215 vs TrieBuilder.java:263–269,309–354

**Commits** · `9d7d0c664`, `5110155b8`

- blocktree_writer.rs L158 (`crates/lucene-codecs/src/blocktree_writer.rs#L158`) · M51371, M51372, M51373

<a id="pcodecs14-tree_trie_output"></a>
## Tree trie output

Leading zeros determine width after setting the lowest bit to ensure one byte. Writes low bytes in little-endian order. Encodes nonleaf file pointer shifted by two with floor and terms flags.

Debug assertions check width and pointer below 2^62.

**Compared paths** · blocktree_writer.rs:219–254 vs TrieBuilder.java:460–485

**Commits** · `9d7d0c664`

- blocktree_writer.rs L219 (`crates/lucene-codecs/src/blocktree_writer.rs#L219`) · M51374, M51375, M51376

