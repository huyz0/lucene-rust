# Variable-gap index, BlockTerms writer and term walks

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs10-pc10_test_seek"></a>
## Pc10 test seek

Derive exact, ceiling and end from binary search over source terms. Compare fresh exact and ceiling lookups plus successor, statistics and fixed-gap ordinals. Another loop reuses an enum for sorted targets, repeats successful seeks and goes beyond the last term.

These tests check answers. They do not count block loads or instrument reuse. The reference is a sorted corpus.

**Compared paths** · blockterms/tests.rs:233–315, reader.rs:500–685 ↔ BlockTermsReader.java:367–586

**Commits** · `ab8b69af9`

- tests.rs L233 (`crates/lucene-codecs/src/blockterms/tests.rs#L233`) · M50998, M50999, M51000

<a id="pcodecs10-pc10_test_next_ord"></a>
## Pc10 test next ord

Check complete forward iteration, sampled frequencies and repeated EOF. Reverse-seek each fixed ordinal at gaps 1, 4 and 32, verify successor and invalid ordinals. Expect variable-gap ordinal access to fail.

The Rust enum represents end with None. No Java fixture is executed here.

**Compared paths** · blockterms/tests.rs:318–376, reader.rs:693–740,819–859 ↔ BlockTermsReader.java:606–648,711–741 and VariableGapTermsIndexReader.java:139–152

**Commits** · `ab8b69af9`

- tests.rs L318 (`crates/lucene-codecs/src/blockterms/tests.rs#L318`) · M51001, M51002, M51003

<a id="pcodecs10-pc10_test_states"></a>
## Pc10 test states

Capture every enumerated state, restore every seventh in a new enum and check statistics, continuation and fixed ordinal. Decode both singleton and multi-document frequencies and verify field capabilities, totals, name ordering and integrity invocation.

Restoring a saved state is checked through outputs. The test does not count reads. No positions or offsets are retrieved.

**Compared paths** · blockterms/tests.rs:379–445, reader.rs:748–807 ↔ BlockTermsReader.java:228–282,606–637,676–707

**Commits** · `ab8b69af9`

- tests.rs L379 (`crates/lucene-codecs/src/blockterms/tests.rs#L379`) · M51004, M51005

<a id="pcodecs10-pc10_test_index_fields"></a>
## Pc10 test index fields

Pair a two-field dictionary with a one-field index to exercise iteration without indexed seeks. Check field listings and absent fields, fixed interval and ordinal rounding, and variable-gap empty prefix and exhaustion.

The mismatched files deliberately exercise an omitted field. Only forward access is expected on it.

**Compared paths** · blockterms/tests.rs:448–489, reader.rs:500–525,819–859 ↔ BlockTermsReader.java:367–380,711–722, FixedGapTermsIndexReader.java:148–234 and VariableGapTermsIndexReader.java:102–162

**Commits** · `ab8b69af9`

- tests.rs L448 (`crates/lucene-codecs/src/blockterms/tests.rs#L448`) · M51006, M51007

<a id="pcodecs10-pc10_test_gap_policy"></a>
## Pc10 test gap policy

Check interval and frequency selection and field resets. Exercise missing active field, fixed interval zero, invalid prefix and FST order, missing FieldInfo, debug formatting and prefix boundary examples.

Several checks target Rust lifecycle errors. The tests cover selected out-of-order examples only.

**Compared paths** · blockterms/tests.rs:492–587, fixed_gap.rs:67–98, variable_gap.rs:51–129,196–258 ↔ FixedGapTermsIndexWriter.java:63–67,140–181 and VariableGapTermsIndexWriter.java:84–143,221–235,277–291

**Commits** · `ab8b69af9`

- tests.rs L492 (`crates/lucene-codecs/src/blockterms/tests.rs#L492`) · M51008, M51009, M51010

<a id="pcodecs10-pc10_test_tib"></a>
## Pc10 test tib

Rebuild directory entries, trailer pointers and checksums. Exercise bad counts, duplicate and unknown fields, inconsistent totals, invalid starts, truncated files and wrong block size. Contrast deferred content checksum with open-time metadata checks.

The shared error assertion accepts Store or Fst variants. It does not require a specific reason within those classes.

**Compared paths** · blockterms/tests.rs:590–690, reader.rs:174–243 ↔ BlockTermsReader.java:102–179 and BlockTermsWriter.java:153–180

**Commits** · `ab8b69af9`

- tests.rs L590 (`crates/lucene-codecs/src/blockterms/tests.rs#L590`) · M51011, M51012, M51013, M51014, M51015

<a id="pcodecs10-pc10_test_index_errors"></a>
## Pc10 test index errors

Extract and reserialize the fixed index directory to alter counts, fields, offsets and interval. For variable gap, substitute a header, shift a body offset and synthesize duplicate metadata and FST bodies with new checksums.

These cases exercise structural validation of small synthetic files. Rust additionally validates decoded prefix ranges on open.

**Compared paths** · blockterms/tests.rs:697–801, fixed_gap.rs:293–382, variable_gap.rs:285–349 ↔ FixedGapTermsIndexReader.java:94–142,251–284 and VariableGapTermsIndexReader.java:57–99

**Commits** · `ab8b69af9`

- tests.rs L697 (`crates/lucene-codecs/src/blockterms/tests.rs#L697`) · M51016, M51017, M51018, M51019

<a id="pcodecs10-pc10_test_bad_blocks"></a>
## Pc10 test bad blocks

Hand-encode suffix, stats and metadata blobs and substitute them in a field. Exercise end markers, invalid term counts and prefixes, missing metadata, out-of-range restored state and a wrong file header. Also check debug names.

Test intent only. Failures can surface at seek, statistics access or iteration depending on the corrupted part.

**Compared paths** · blockterms/tests.rs:805–904, reader.rs:693–737,819–952 ↔ BlockTermsWriter.java:304–360 and BlockTermsReader.java:606–648,690–730,763–845

**Commits** · `ab8b69af9`

- tests.rs L805 (`crates/lucene-codecs/src/blockterms/tests.rs#L805`) · M51020, M51021, M51022, M51023

<a id="pcodecs10-pc10_selector_contract"></a>
## Pc10 selector contract

Reset the selector at every field to pick the first term. Count from one after a pick, consulting either just the interval or also doc frequency reaching the threshold. A frequency pick resets the interval.

Constant state and work per term. Variable selectors take integer thresholds directly.

**Compared paths** · blockterms/variable_gap.rs:37–112 ↔ VariableGapTermsIndexWriter.java:64–143

**Commits** · `ab8b69af9`

- variable_gap.rs L37 (`crates/lucene-codecs/src/blockterms/variable_gap.rs#L37`) · M51024, M51025, M51026, M51027, M51028, M51029, M51030, M51031

<a id="pcodecs10-pc10_vg_headers"></a>
## Pc10 vg headers

Write metadata and body headers with matching versions and segment identity. Reset policy and seed the FST with empty input pointing to the first block.

Debug displays buffer lengths. Rust owns output arrays and tracks one active field.

**Compared paths** · blockterms/variable_gap.rs:157–207 ↔ VariableGapTermsIndexWriter.java:178–215,248–257

**Commits** · `ab8b69af9`

- variable_gap.rs L157 (`crates/lucene-codecs/src/blockterms/variable_gap.rs#L157`) · M51033, M51034, M51035

<a id="pcodecs10-pc10_vg_selection"></a>
## Pc10 vg selection

Apply policy and force selection of the first. Remember immediate predecessor including unselected terms. Add the shortest distinguishing prefix with block pointer, avoiding duplicate empty input.

Prefix comparison is linear to the first difference. Input must be sorted.

**Compared paths** · blockterms/variable_gap.rs:120–129,211–240 ↔ VariableGapTermsIndexWriter.java:221–235,259–291

**Commits** · `ab8b69af9`

- variable_gap.rs L120 (`crates/lucene-codecs/src/blockterms/variable_gap.rs#L120`) · M51032, M51036, M51037

<a id="pcodecs10-pc10_vg_finalize"></a>
## Pc10 vg finalize

Compile field FST, writing field number, body offset and metadata to .tmv. Append body to .tiv. Close with negative one terminator and two footers.

Work scales with compiled bytes. Rust splits a combined serialization. Java accepts separate destinations.

**Compared paths** · blockterms/variable_gap.rs:244–266, fst_util.rs:300–317, fst_compiler.rs:1290–1315,1327–1349 ↔ VariableGapTermsIndexWriter.java:294–321 and FST.java:524–527

**Commits** · `ab8b69af9`, `1dbed7c72`

- variable_gap.rs L244 (`crates/lucene-codecs/src/blockterms/variable_gap.rs#L244`) · M51038, M51039

<a id="pcodecs10-pc10_vg_open"></a>
## Pc10 vg open

Verify checksums, headers and contiguous offsets, resolve field numbers, read one FST per field and reject duplicate names. Check final cursors against footers.

Both load bodies at open. Rust scans FieldInfos by number and retains a BTreeMap by name.

**Compared paths** · blockterms/variable_gap.rs:285–349, fst_util.rs:230–237 ↔ VariableGapTermsIndexReader.java:45–99

**Commits** · `ab8b69af9`

- variable_gap.rs L285 (`crates/lucene-codecs/src/blockterms/variable_gap.rs#L285`) · M51040

<a id="pcodecs10-pc10_vg_cursor"></a>
## Pc10 vg cursor

List field names, return a byte FST enum if present, expose current prefix and find the floor pointer or advance to its successor. Debug includes the prefix.

No ordinal support. Rust uses None at EOF and an error for absent floor. Empty input normally provides a floor.

**Compared paths** · blockterms/variable_gap.rs:352–411 and fst_util/fst_enum.rs:39–112,178–207 ↔ VariableGapTermsIndexReader.java:102–166

**Commits** · `ab8b69af9`

- variable_gap.rs L352 (`crates/lucene-codecs/src/blockterms/variable_gap.rs#L352`) · M51041, M51042, M51043, M51044, M51045, M51046, M51047

<a id="pcodecs10-pc10_block_headers"></a>
## Pc10 block headers

Write terms and postings headers. On close serialize field summaries, omit total frequencies for DOCS, append directory position and checksum and close the terms index. Debug reports field and byte counts.

Rust returns owned dictionary and companion outputs. Java closes index, main output and posting writer as directory resources.

**Compared paths** · blockterms/writer.rs:38–43,62–82,218–236 ↔ BlockTermsWriter.java:87–116,154–181

**Commits** · `ab8b69af9`

- writer.rs L38 (`crates/lucene-codecs/src/blockterms/writer.rs#L38`) · M51048, M51051, M51054

<a id="pcodecs10-pc10_block_field"></a>
## Pc10 block field

Visit precomputed field states in order. Accumulate frequencies and pending row indexes, flush before each new index term, terminate with zero and record nonempty summaries. Java accumulates docsSeen while iterating.

Block length follows selector output. Rust consumes a supplied document count. Posting writer prepares full-field columns before callback. Confirmed by cache. For one 100000 term block Rust pushes 100000 pending indices. Java BlockTermsWriter:251–255 repeatedly constructs entries for every remaining spare slot after growth. Cost depends on array slack and interval.

**Compared paths** · blockterms/writer.rs:96–152, blockterms/mod.rs:269–289, postings_writer.rs:1721–1745,1893–1910 ↔ BlockTermsWriter.java:117–149,205–284

**Commits** · `ab8b69af9`, `ce1e62a3a`, `ac04e49f8`

- writer.rs L96 (`crates/lucene-codecs/src/blockterms/writer.rs#L96`) · M51052

<a id="pcodecs10-pc10_block_flush"></a>
## Pc10 block flush

Take minimum common prefix with prior block’s last term. Write checked lengths and three blobs containing suffixes, frequencies and posting metadata. Reset absolute metadata on the first row and return the last term to seed the next block.

Scratch is cleared between blobs in a block. Java retains a resettable byte writer per field. Prefix comparisons and encoded data determine work.

**Compared paths** · blockterms/writer.rs:47–58,163–210 ↔ BlockTermsWriter.java:286–360

**Commits** · `ab8b69af9`

- writer.rs L47 (`crates/lucene-codecs/src/blockterms/writer.rs#L47`) · M51049, M51050, M51053

<a id="pcodecs10-pc10_ahead_slots"></a>
## Pc10 ahead slots

Track both successful lookups and misses in a bounded list. Scan for byte equality, skip duplicate and overlength entries and rotate replacements through eight buffers. A test-only iterator exposes remembered terms.

Rust prefetch reuse is local to scratch state, with a 64-byte admission limit. Java term states associate term data with reader leaves instead.

**Compared paths** · blocktree/ahead.rs:5–45 ↔ TermStates.java:96–120,185–205

**Commits** · `8d3b4de12`

- ahead.rs L23 (`crates/lucene-codecs/src/blocktree/ahead.rs#L23`) · M51055, M51056, M51057

<a id="pcodecs10-pc10_ahead_lookup"></a>
## Pc10 ahead lookup

Respect hidden terms, consult remembered results or perform exact lookup and read stats and pointers, then save the result for a subsequent lookup. Propagate seek and metadata errors.

The ahead API is intended for infallibly readable terms files. Scratch contention may select temporary state, so a later cache hit is not guaranteed.

**Compared paths** · blocktree/ahead.rs:50–77 and blocktree.rs:2867–2898,2966–2984 ↔ SegmentTermsEnum.java:504–512,1038–1044 and TermStates.java:107–118

**Commits** · `8d3b4de12`

- ahead.rs L50 (`crates/lucene-codecs/src/blocktree/ahead.rs#L50`) · M51058, M51059

<a id="pcodecs10-pc10_fuzzy"></a>
## Pc10 fuzzy

Yield accepted bytes and saved posting state or project to statistics. After a narrower DFA restart skip previously reached terms. Under a single-edit DFA distinguish equality after UTF-8 validation, otherwise confirm distance under current budget. Scan fallback delegates to its matcher.

Java positions the replacement enum using a floor term. Rust restarts the walk and filters through resume_after. Work depends on accepted and revisited terms.

**Compared paths** · blocktree/fuzzy_walk.rs:8–49 and blocktree.rs:3217–3246,3970–3990 ↔ FuzzyTermsEnum.java:176–186,194–281,311–313 and IntersectTermsEnum.java:364–537

**Commits** · `ce1e62a3a`, `d58091e01`

- fuzzy_walk.rs L8 (`crates/lucene-codecs/src/blocktree/fuzzy_walk.rs#L8`) · M51060, M51061

<a id="pcodecs10-pc10_position_cursor"></a>
## Pc10 position cursor

Resolve a term once or use supplied stats and pointers. Check positional index options, open a document cursor with frequencies and pass total frequency, payload and offset flags to the position cursor.

Inputs and state must describe the same leaf and field. The lazy helper excludes pulsed singletons, which Java handles through the posting enum.

**Compared paths** · blocktree/positions.rs:12–57 ↔ SegmentTermsEnum.java:990–999,1016–1044 and Lucene104PostingsReader.java:256–264,422–428,504,643,1296

**Commits** · `1d63ce32b`

- positions.rs L12 (`crates/lucene-codecs/src/blocktree/positions.rs#L12`) · M51062, M51063

<a id="pcodecs10-pc10_test_trie"></a>
## Pc10 test trie

Probe all 256 labels at a node. Expand floor boundaries through production frame movement and recurse with a mutable prefix to list physical blocks containing terms. Skip entries with only child references.

Test-only traversal with a depth guard at 10,000. Prefix copies occur when recording blocks. Production lookup follows the selected path.

**Compared paths** · blocktree/tests.rs:18–92 ↔ Lucene103BlockTreeTermsWriter.java:466–484,572–669 and SegmentTermsEnumFrame.java:111–135

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L18 (`crates/lucene-codecs/src/blocktree/tests.rs#L18`) · M51064, M51065, M51066

<a id="pcodecs10-pc10_test_files"></a>
## Pc10 test files

Construct field metadata and an uncompressed one-block dictionary with trie root and checksums. Encode lengths, statistics, mock posting pointers and overrideable counts, region lengths or signed pointer encodings.

One field with artificial doc count and pointers. This helper targets term lookup and metadata without producing real postings.

**Compared paths** · blocktree/tests.rs:96–321 ↔ Lucene103BlockTreeTermsWriter.java:712–970,1072–1094 and Lucene103BlockTreeTermsReader.java:144–234

**Commits** · `a4db3a8d3`, `03b6c7c59`

- tests.rs L96 (`crates/lucene-codecs/src/blocktree/tests.rs#L96`) · M51067, M51068, M51069, M51070

<a id="pcodecs10-pc10_test_exact"></a>
## Pc10 test exact

Check field totals, bounds, exact hits, misses and absent fields. Compare first byte hints for keys sharing a block. Verify equal extrema and inferred total frequency for a DOCS singleton.

The convenience lookup maps errors to misses. Synthetic files only.

**Compared paths** · blocktree/tests.rs:325–364,617–634 ↔ Lucene103BlockTreeTermsReader.java:144–220 and SegmentTermsEnum.java:253–279,504–512

**Commits** · `a4db3a8d3`, `03b6c7c59`, `8d3b4de12`

- tests.rs L325 (`crates/lucene-codecs/src/blocktree/tests.rs#L325`) · M51071, M51077

<a id="pcodecs10-pc10_test_wildcard"></a>
## Pc10 test wildcard

Check ordered results for prefixes, question marks, mandatory tails, infix wildcards, exact and unrestricted patterns. Count ceiling seeks for two shapes.

Five ASCII keys in one synthetic block. Seek counters address dispatch only.

**Compared paths** · blocktree/tests.rs:367–444 ↔ IntersectTermsEnum.java:364–537 and WildcardQuery.java:78–115

**Commits** · `7a67a654b`, `d58091e01`, `7434475f4`

- tests.rs L367 (`crates/lucene-codecs/src/blocktree/tests.rs#L367`) · M51072

<a id="pcodecs10-pc10_test_fuzzy"></a>
## Pc10 test fuzzy

Build sixty ASCII substitutions, check the first fifty in lexical order under iterator take and compare cardinality with no limit or a large limit.

Only iterator output is tested. Competitive selection and a later exact winner are outside these assertions.

**Compared paths** · blocktree/tests.rs:446–505 and multi_term_expansion.rs:315–345,383–442 ↔ FuzzyTermsEnum.java:194–277 and TopTermsRewrite.java:94–158

**Commits** · `ab9283754`, `03b6c7c59`, `d58091e01`

- tests.rs L461 (`crates/lucene-codecs/src/blocktree/tests.rs#L461`) · M51073

<a id="pcodecs10-pc10_test_regexp"></a>
## Pc10 test regexp

Check prefixes, alternation and whole-term matches. Compare ordered intersection for ten patterns over 3,000 sorted strings with brute-force filtering via the same matcher.

Tests check enumeration equivalence. The common matcher provides no independent regex-language oracle. No skip count asserted.

**Compared paths** · blocktree/tests.rs:508–604 ↔ RegexpQuery.java:120–170 and IntersectTermsEnum.java:364–537

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L508 (`crates/lucene-codecs/src/blocktree/tests.rs#L508`) · M51074, M51075

<a id="pcodecs10-pc10_test_upper"></a>
## Pc10 test upper

Check exclusive prefix bounds including empty, all-maximum bytes, discarded trailing maximum bytes and ordinary increment.

The Rust byte-bound helper serves prefix ranges. Java represents prefixes through automaton transitions.

**Compared paths** · blocktree/tests.rs:607–614 ↔ PrefixQuery.java:40–78 and IntersectTermsEnum.java:364–437

**Commits** · `03b6c7c59`

- tests.rs L607 (`crates/lucene-codecs/src/blocktree/tests.rs#L607`) · M51076

