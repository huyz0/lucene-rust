# IDVersion term traversal, version bounds and fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs44-pc44_flags"></a>
## Pc44 flags

Reject negative lengths and cast through unsigned representations to unpack logical shifts.

Uses small fixed shift counts for flags and offsets.

**Compared paths** · idversion/terms_enum.rs:47–59 ↔ IDVersionSegmentTermsEnumFrame.java:151–166,281–284,338–340

**Commits** · `f7ed85112`

- terms_enum.rs L47 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L47`) · M53699, M53700, M53701

<a id="pcodecs44-pc44_term_storage"></a>
## Pc44 term storage

Grow reusable bytes with a logical length. Retain the tail on shortening for comparisons during reseek. Return zero if a backing byte is absent.

Storage follows the longest requested size.

**Compared paths** · idversion/terms_enum.rs:61–97 ↔ BytesRefBuilder.java:34–60, IDVersionSegmentTermsEnum.java:244,541–548

**Commits** · `f7ed85112`

- terms_enum.rs L70 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L70`) · M53702, M53703, M53704, M53705, M53706

<a id="pcodecs44-pc44_term_copy"></a>
## Pc44 term copy

Copy an entire term or overwrite its suffix after a preserved prefix. Set the resulting logical length.

Linear in copied bytes plus buffer growth.

**Compared paths** · idversion/terms_enum.rs:99–113 ↔ BytesRefBuilder.java:102–121, IDVersionSegmentTermsEnumFrame.java:683–688

**Commits** · `f7ed85112`

- terms_enum.rs L100 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L100`) · M53707, M53708

<a id="pcodecs44-pc44_frame_state"></a>
## Pc44 frame state

Start with unknown total term frequency. Load floor count and first unsigned lead label. Leaf entry count gives the metadata ordinal, while mixed blocks count only direct terms.

Floor descriptors are retained for backward seeks.

**Compared paths** · idversion/terms_enum.rs:155–185 ↔ IDVersionSegmentTermsEnumFrame.java:92–116

**Commits** · `f7ed85112`, `ebc1194db`

- terms_enum.rs L155 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L155`) · M53709, M53710, M53711

<a id="pcodecs44-pc44_block_loading"></a>
## Pc44 block loading

Skip an already loaded block. Otherwise parse counts and tags, bound reads by the remaining input, refill suffix and metadata vectors, reset decode counters and remember the next offset.

Block bytes are loaded together. Metadata values remain lazy.

**Compared paths** · idversion/terms_enum.rs:188–212,487–494 ↔ IDVersionSegmentTermsEnumFrame.java:138–205

**Commits** · `f7ed85112`

- terms_enum.rs L188 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L188`) · M53712, M53726

<a id="pcodecs44-pc44_floors"></a>
## Pc44 floors

Rewind to original file pointer and flags. Consume increasing threshold labels and pointer deltas in forward scans, using 256 after the last byte label.

A target ending at the frame prefix stays in the initial floor.

**Compared paths** · idversion/terms_enum.rs:215–227,295–326 ↔ IDVersionSegmentTermsEnumFrame.java:208–218,309–379

**Commits** · `f7ed85112`, `ebc1194db`

- terms_enum.rs L215 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L215`) · M53713, M53719

<a id="pcodecs44-pc44_entry_bytes"></a>
## Pc44 entry bytes

Advance only when the requested suffix length fits. Compare unsigned slices directly and fill the term from the selected span.

Retained range applies to the current block.

**Compared paths** · idversion/terms_enum.rs:232–239,287–289,382–390 ↔ IDVersionSegmentTermsEnumFrame.java:511–522,616–623,683–688

**Commits** · `f7ed85112`

- terms_enum.rs L232 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L232`) · M53714, M53718, M53722, M53723

<a id="pcodecs44-pc44_walk_entries"></a>
## Pc44 walk entries

Select leaf or mixed format. Read the length, splice the suffix, advance term count only for direct entries and resolve child pointers as backward deltas.

A child signals the outer stack to descend.

**Compared paths** · idversion/terms_enum.rs:242–282 ↔ IDVersionSegmentTermsEnumFrame.java:255–303

**Commits** · `f7ed85112`, `ebc1194db`

- terms_enum.rs L242 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L242`) · M53715, M53716, M53717

<a id="pcodecs44-pc44_decode_metadata"></a>
## Pc44 decode metadata

Decode unit frequencies, variable integer doc IDs and an absolute first version followed by signed zigzag deltas.

Work follows newly decoded entries in this block.

**Compared paths** · idversion/terms_enum.rs:332–350 ↔ IDVersionSegmentTermsEnumFrame.java:381–415, IDVersionPostingsReader.java:53–63

**Commits** · `f7ed85112`, `ebc1194db`

- terms_enum.rs L332 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L332`) · M53720

<a id="pcodecs44-pc44_parent_position"></a>
## Pc44 parent position

If the remembered child differs, skip suffix spans and direct terms until the backward child code matches. Restore child pointer and parent metadata position.

Linear scan in skipped parent entries.

**Compared paths** · idversion/terms_enum.rs:355–379 ↔ IDVersionSegmentTermsEnumFrame.java:431–462

**Commits** · `f7ed85112`, `ebc1194db`

- terms_enum.rs L355 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L355`) · M53721

<a id="pcodecs44-pc44_scan_term"></a>
## Pc44 scan term

Scan to the first unsigned suffix at least as large as the target. Track direct terms separately from children and distinguish equality, a larger successor and exhaustion.

Only ceiling requests descent when a greater entry names a child.

**Compared paths** · idversion/terms_enum.rs:395–483 ↔ IDVersionSegmentTermsEnumFrame.java:475–564,569–680

**Commits** · `f7ed85112`, `ebc1194db`

- terms_enum.rs L395 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L395`) · M53724, M53725

<a id="pcodecs44-pc44_stack_access"></a>
## Pc44 stack access

Initialize an unloaded cursor with static ordinal -1 and the root arc. Select static or stack storage through optional indices. Grow the frame stack by depth and reuse it across calls.

A state-restored cursor and a fresh cursor can both use the static frame.

**Compared paths** · idversion/terms_enum.rs:524–574 ↔ IDVersionSegmentTermsEnum.java:73–135

**Commits** · `f7ed85112`

- terms_enum.rs L524 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L524`) · M53727, M53728, M53729, M53730, M53731, M53732

<a id="pcodecs44-pc44_arc_slots"></a>
## Pc44 arc slots

Ensure the requested arc slot exists, seek an unsigned byte from the preceding arc and replace the slot on success.

Slots persist up to the deepest indexed prefix examined on this cursor.

**Compared paths** · idversion/terms_enum.rs:577–581,722–737 ↔ IDVersionSegmentTermsEnum.java:138–149,451–454,794–797

**Commits** · `f7ed85112`, `379a21199`

- terms_enum.rs L577 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L577`) · M53733, M53742

<a id="pcodecs44-pc44_frame_index"></a>
## Pc44 frame index

Append byte outputs in a reusable accumulator and add numeric outputs. Merge final output into scratch and unpack pointer, floor flags, direct-term flag and inverted version bound.

Index-derived pushes receive the full paired output.

**Compared paths** · idversion/terms_enum.rs:584–630 ↔ IDVersionSegmentTermsEnum.java:153–170,552–568

**Commits** · `f7ed85112`, `ebc1194db`

- terms_enum.rs L584 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L584`) · M53734, M53735, M53736

<a id="pcodecs44-pc44_frame_pointer"></a>
## Pc44 frame pointer

Reuse a frame for the same original pointer, rewinding if the prefix crosses the retained boundary. Other pointers reset load state. Dispatch reads to the current frame.

A pointer-only push has no paired FST output.

**Compared paths** · idversion/terms_enum.rs:633–674 ↔ IDVersionSegmentTermsEnum.java:175–207,1091–1106

**Commits** · `f7ed85112`

- terms_enum.rs L633 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L633`) · M53737, M53738, M53739

<a id="pcodecs44-pc44_successor_descent"></a>
## Pc44 successor descent

Dispatch the block scan. On a ceiling landing on a larger child, iterate through first child entries until reaching its first actual term.

Stack grows by block depth without recursive calls.

**Compared paths** · idversion/terms_enum.rs:678–718 ↔ IDVersionSegmentTermsEnumFrame.java:465–467,628–648

**Commits** · `f7ed85112`

- terms_enum.rs L678 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L678`) · M53740, M53741

<a id="pcodecs44-pc44_prefix_reuse"></a>
## Pc44 prefix reuse

Replay shared indexed bytes, rebuild outputs and remember the last final frame. Compare remaining bytes, keep forward position, rewind on backward movement and recognize an existing equal term.

Reuse stops at valid_index_prefix. Cold and static starts re-enter at the root.

**Compared paths** · idversion/terms_enum.rs:746–810 ↔ IDVersionSegmentTermsEnum.java:269–437,648–780

**Commits** · `f7ed85112`

- terms_enum.rs L746 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L746`) · M53743

<a id="pcodecs44-pc44_exact_threshold"></a>
## Pc44 exact threshold

Default minimum is zero. Check a cached term or follow index arcs, choose the floor, check presence and bounds before loading and decode the matched term for the inclusive minimum test.

version() reads state directly after a successful version seek or postings access.

**Compared paths** · idversion/terms_enum.rs:816–911 ↔ IDVersionSegmentTermsEnum.java:223–238,375–403,447–620

**Commits** · `f7ed85112`

- terms_enum.rs L816 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L816`) · M53744, M53745, M53746, M53747

<a id="pcodecs44-pc44_ceiling"></a>
## Pc44 ceiling

Walk the shared and new index prefix, load the selected block and return the three-way seek status. If exhausted locally, restore target bytes and request the global successor.

No version lower bound.

**Compared paths** · idversion/terms_enum.rs:919–964 ↔ IDVersionSegmentTermsEnum.java:626–648,790–890

**Commits** · `f7ed85112`

- terms_enum.rs L919 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L919`) · M53748, M53749

<a id="pcodecs44-pc44_next"></a>
## Pc44 next

Initialize root on first input read, catch up from saved state when needed, advance floors and pop exhausted children. Restore parent positions and descend to the next term. Return a borrowed slice.

Root exhaustion clears logical term and prefix state.

**Compared paths** · idversion/terms_enum.rs:972–1026 ↔ IDVersionSegmentTermsEnum.java:1016–1114

**Commits** · `f7ed85112`

- terms_enum.rs L972 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L972`) · M53750, M53751

<a id="pcodecs44-pc44_posting"></a>
## Pc44 posting

Return one for both frequencies. Decode metadata for postings, selecting a one-document or one-position iterator carrying the version.

Rust returns a value by variant. Java can reset a compatible iterator.

**Compared paths** · idversion/terms_enum.rs:1029–1051 ↔ IDVersionSegmentTermsEnum.java:1117–1139, IDVersionPostingsReader.java:66–92

**Commits** · `f7ed85112`

- terms_enum.rs L1029 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L1029`) · M53752, M53753, M53754

<a id="pcodecs44-pc44_state"></a>
## Pc44 state

Capture decoded state by value, or install it on the static frame, copy term bytes and clear the indexed-prefix boundary. Repositioning on the same existing term is skipped.

Caller must supply compatible state and matching term bytes.

**Compared paths** · idversion/terms_enum.rs:1055–1072 ↔ IDVersionSegmentTermsEnum.java:1149–1176, TermsEnum.java:97–116

**Commits** · `f7ed85112`

- terms_enum.rs L1055 (`crates/lucene-codecs/src/idversion/terms_enum.rs#L1055`) · M53755, M53756

<a id="pcodecs44-pc44_fixture_setup"></a>
## Pc44 fixture setup

Build one position with a big-endian version payload for each posting, supply field zero, fixed segment identity and suffix, open with maxDoc 100 and extract illegal-argument messages.

Helpers model a single ID field.

**Compared paths** · idversion/tests.rs:19–63 ↔ IDVersionPostingsFormat.java:67–115, IDVersionPostingsWriter.java:65–148, VersionBlockTreeTermsReader.java:55–147

**Commits** · `f7ed85112`

- tests.rs L19 (`crates/lucene-codecs/src/idversion/tests.rs#L19`) · M53757, M53758, M53759, M53760, M53761, M53762

<a id="pcodecs44-pc44_fixture_nested"></a>
## Pc44 fixture nested

Generate 72 sorted IDs with nested suffix variants and version equal to three times doc ID. Write and open using block sizes two and three.

Exercises small blocks and shared prefixes.

**Compared paths** · idversion/tests.rs:66–93 ↔ VersionBlockTreeTermsWriter.java:453–563,791–812

**Commits** · `f7ed85112`

- tests.rs L66 (`crates/lucene-codecs/src/idversion/tests.rs#L66`) · M53763, M53764

<a id="pcodecs44-pc44_format_limits"></a>
## Pc44 format limits

Check default and invalid block sizes, a valid custom pair, maximum version round trip, exact bytes for one and rejection outside the permitted range.

Constructor and payload encoding checks.

**Compared paths** · idversion/tests.rs:96–125 ↔ IDVersionPostingsFormat.java:57–80,111–123

**Commits** · `f7ed85112`

- tests.rs L96 (`crates/lucene-codecs/src/idversion/tests.rs#L96`) · M53765, M53766

<a id="pcodecs44-pc44_single_postings"></a>
## Pc44 single postings

Check initial state, unit frequency and cost, advances and exhaustion for a single document and position. Check version nine and absent offsets.

Includes a repeated target beyond usual forward-only usage.

**Compared paths** · idversion/tests.rs:128–151 ↔ SingleDocsEnum.java:29–86, SinglePostingsEnum.java:35–98

**Commits** · `f7ed85112`

- tests.rs L128 (`crates/lucene-codecs/src/idversion/tests.rs#L128`) · M53767

<a id="pcodecs44-pc44_invalid_inputs"></a>
## Pc44 invalid inputs

Check rejection messages for absent positions, enabled vectors, missing or incorrectly sized payload, invalid versions, repeated document IDs or extra occurrences.

Direct writer validation cases.

**Compared paths** · idversion/tests.rs:154–206 ↔ IDVersionPostingsWriter.java:65–160, TestIDVersionPostingsFormat.java:378–398,473–539,560–642

**Commits** · `f7ed85112`

- tests.rs L154 (`crates/lucene-codecs/src/idversion/tests.rs#L154`) · M53768

<a id="pcodecs44-pc44_live_docs"></a>
## Pc44 live docs

Check omission of an all-deleted field and survival of b at document two with version three after filtering. Verify min and max bound the survivor.

Uses fixed live masks.

**Compared paths** · idversion/tests.rs:209–240 ↔ IDVersionPostingsWriter.java:87–114, TestIDVersionPostingsFormat.java:456–473

**Commits** · `f7ed85112`

- tests.rs L209 (`crates/lucene-codecs/src/idversion/tests.rs#L209`) · M53769

<a id="pcodecs44-pc44_field_summary"></a>
## Pc44 field summary

Check successful integrity, field min and max, frequency sums, document count, size and pointer values against the nested fixture.

One field and one occurrence per document.

**Compared paths** · idversion/tests.rs:243–258 ↔ VersionFieldReader.java:108–170

**Commits** · `f7ed85112`

- tests.rs L243 (`crates/lucene-codecs/src/idversion/tests.rs#L243`) · M53770

<a id="pcodecs44-pc44_seek_walk"></a>
## Pc44 seek walk

Compare the full walk to input, then use a fresh cursor per ID to check exact seeks, inclusive and excessive thresholds, ceiling around suffixed terms and missing targets.

The threshold checks follow an exact seek on each cursor.

**Compared paths** · idversion/tests.rs:261–297 ↔ IDVersionSegmentTermsEnum.java:238–621,626–890,1016–1107

**Commits** · `f7ed85112`

- tests.rs L261 (`crates/lucene-codecs/src/idversion/tests.rs#L261`) · M53771

<a id="pcodecs44-pc44_saved_state"></a>
## Pc44 saved state

Restore states for bcx and aby, inspect singleton postings and check initialized and fresh successor paths returning ac and aa respectively.

Cross-cursor restoration has narrower portability than same-cursor reuse.

**Compared paths** · idversion/tests.rs:300–325 ↔ IDVersionSegmentTermsEnum.java:1016–1054,1149–1176, TermsEnum.java:102–108

**Commits** · `f7ed85112`

- tests.rs L300 (`crates/lucene-codecs/src/idversion/tests.rs#L300`) · M53772

<a id="pcodecs44-pc44_reader_errors"></a>
## Pc44 reader errors

Check invalid statistics, field mapping, duplicate names, suffix, damaged index and truncated terms. Conditionally inspect integrity of a modified terms file after opening.

The explicit integrity assertion depends on open success.

**Compared paths** · idversion/tests.rs:328–400 ↔ VersionBlockTreeTermsReader.java:96–181,241–247

**Commits** · `f7ed85112`

- tests.rs L328 (`crates/lucene-codecs/src/idversion/tests.rs#L328`) · M53773

<a id="pcodecs44-pc44_synthetic_files"></a>
## Pc44 synthetic files

Construct terms and index headers, directory pointers and footers, control single-field code lengths and extract reader errors.

Synthetic files isolate directory parsing.

**Compared paths** · idversion/tests.rs:403–448 ↔ VersionBlockTreeTermsReader.java:121–148,202–205

**Commits** · `f7ed85112`

- tests.rs L403 (`crates/lucene-codecs/src/idversion/tests.rs#L403`) · M53774, M53775, M53776, M53777

<a id="pcodecs44-pc44_malformed_directory"></a>
## Pc44 malformed directory

Check rejection of negative field count, wrong postings header, overlong root code, missing empty index output and invalid pointers.

The Java root-output assumption uses an assertion.

**Compared paths** · idversion/tests.rs:451–484 ↔ VersionBlockTreeTermsReader.java:111–181, VersionFieldReader.java:55–107, IDVersionSegmentTermsEnum.java:1024

**Commits** · `f7ed85112`

- tests.rs L451 (`crates/lucene-codecs/src/idversion/tests.rs#L451`) · M53778

