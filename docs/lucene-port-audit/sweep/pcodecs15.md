# BlockTree writing and ordinal intersection

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs15-pc15_freeze"></a>
## Pc15 freeze

Serialize at the relative index offset. Leaf flags encode term and floor presence, sole children carry a label and backward delta, multiple children share a width selected from the earliest child. Output and floor data follow each header.

Sorted byte labels and already written children bound work to fanout and floor data.

**Compared paths** · blocktree_writer.rs:264–348 ↔ TrieBuilder.java:356–462

**Commits** · `9d7d0c664`

- blocktree_writer.rs L264 (`crates/lucene-codecs/src/blocktree_writer.rs#L264`) · M51377

<a id="pcodecs15-pc15_strategy"></a>
## Pc15 strategy

Compute bytes for bitmap, explicit labels excluding the first, or maximum plus missing labels. Strictly smaller replacement preserves tie order. Emit from ascending labels in time bounded by the byte alphabet.

At least two distinct labels are assumed. Selection concerns storage, not lookup time.

**Compared paths** · blocktree_writer.rs:355–419 ↔ TrieBuilder.java:486–566,579–607,651–681

**Commits** · `9d7d0c664`

- blocktree_writer.rs L355 (`crates/lucene-codecs/src/blocktree_writer.rs#L355`) · M51378, M51379, M51380

<a id="pcodecs15-pc15_stats"></a>
## Pc15 stats

Accumulate df-one runs when total frequency is one or frequencies omitted. Flush odd run tokens for count minus one, otherwise encode even df and optional excess total frequency. Constant state beyond output.

Flush at the block end. Inputs come from validated term statistics.

**Compared paths** · blocktree_writer.rs:503–522 ↔ Lucene103BlockTreeTermsWriter.java:512–541

**Commits** · `9d7d0c664`

- blocktree_writer.rs L503 (`crates/lucene-codecs/src/blocktree_writer.rs#L503`) · M51381, M51382

<a id="pcodecs15-pc15_columns"></a>
## Pc15 columns

TermColumns declares length, byte and statistic access by absolute index, ordered metadata encoding and optional release. WholeTerms borrows a slice and delegates metadata to the caller. The streaming implementation translates absolute indices into a window.

Rust interfaces and default release hook have no direct Java methods. Java associates a TermState with each pending term.

**Compared paths** · blocktree_writer.rs:530–562, postings_writer.rs:857–902 ↔ Lucene103BlockTreeTermsWriter.java:772–804,981–1012

**Commits** · `930731c0f`

- blocktree_writer.rs L532 (`crates/lucene-codecs/src/blocktree_writer.rs#L532`) · M51383, M51384, M51385, M51386, M51387, M51388, M51389, M51390, M51391

<a id="pcodecs15-pc15_lifecycle"></a>
## Pc15 lifecycle

Wrap a nonempty whole field or initialize an incremental writer over existing output. Keep column access and permit recovering an empty field output. At finish consume arrivals, push two empty sentinels, compile root and save trie once.

Whole-field entry requires sorted unique inputs. Scratch and index have separate lifetimes.

**Compared paths** · blocktree_writer.rs:605–663,695–717 ↔ Lucene103BlockTreeTermsWriter.java:558–570,965–978,1060–1094

**Commits** · `930731c0f`, `9d7d0c664`

- blocktree_writer.rs L605 (`crates/lucene-codecs/src/blocktree_writer.rs#L605`) · M51392, M51393, M51394, M51397, M51398

<a id="pcodecs15-pc15_stream"></a>
## Pc15 stream

Consume unseen terms by absolute index, reuse text buffer, append pending indices, then scan pending entries to locate the earliest referenced term. Notify the source of the contiguous prefix that may be released.

Release depends on unresolved prefixes and batching. Only the streaming source drops entries.

**Compared paths** · blocktree_writer.rs:668–693, postings_writer.rs:897–901,1054–1080 ↔ Lucene103BlockTreeTermsWriter.java:685–692,990–1012

**Commits** · `930731c0f`

- blocktree_writer.rs L668 (`crates/lucene-codecs/src/blocktree_writer.rs#L668`) · M51395, M51396

<a id="pcodecs15-pc15_prefix"></a>
## Pc15 prefix

Close divergent prefixes deepest first using pending stack length at each opening. Split only at changes of suffix lead when minimum and remaining maximum permit. Preserve per-block term and child flags. Replace the range by its first compiled block.

Floor runs depend on label distribution. Costs include scanning pending entries for each closed prefix.

**Compared paths** · blocktree_writer.rs:727–820 ↔ Lucene103BlockTreeTermsWriter.java:572–693,1016–1058

**Commits** · `9d7d0c664`, `930731c0f`

- blocktree_writer.rs L727 (`crates/lucene-codecs/src/blocktree_writer.rs#L727`) · M51399, M51400, M51401

<a id="pcodecs15-pc15_block"></a>
## Pc15 block

Collect leaf lengths or tagged term and child lengths with backward offsets. Reuse scratch for suffixes, statistics and metadata. Try LZ4 for average suffix above six and accept below three quarters, otherwise try lowercase packing when eligible. Repeated length bytes use one value.

Short prefixes and short suffixes skip these compression attempts. Metadata depends on supplied encoder.

**Compared paths** · blocktree_writer.rs:831–966 ↔ Lucene103BlockTreeTermsWriter.java:712–966

**Commits** · `9d7d0c664`, `de8c5d718`, `ce1e62a3a`, `930731c0f`

- blocktree_writer.rs L831 (`crates/lucene-codecs/src/blocktree_writer.rs#L831`) · M51402

<a id="pcodecs15-pc15_zstd"></a>
## Pc15 zstd

Collect suffix and section bytes as plain input. Sample at positive stride or form a bare frame and count variable-length token and lengths. Replace block only when full framed body saves at least one eighth. Compression failure leaves original bytes.

RustZstd104 is opt-in with a training pass. Java comparison concerns ordinary block layout only.

**Compared paths** · blocktree_writer.rs:977–1034, postings_writer.rs:1249–1275,1334–1371 ↔ Lucene103BlockTreeTermsWriter.java:891–963

**Commits** · `0423a08bf`, `930731c0f`

- blocktree_writer.rs L977 (`crates/lucene-codecs/src/blocktree_writer.rs#L977`) · M51403, M51404

<a id="pcodecs15-pc15_compile"></a>
## Pc15 compile

Record follower count, lead labels, term flags and file deltas from first block. Create trie for first prefix and append child indexes in floor order, transferring them to the returned block.

Cost includes transferring accumulated child entries. In-memory Rust trie retains whole keys before serialization.

**Compared paths** · blocktree_writer.rs:1043–1078 ↔ Lucene103BlockTreeTermsWriter.java:457–498, TrieBuilder.java:113–165

**Commits** · `9d7d0c664`

- blocktree_writer.rs L1043 (`crates/lucene-codecs/src/blocktree_writer.rs#L1043`) · M51405

<a id="pcodecs15-pc15_test_labels"></a>
## Pc15 test labels

Construct term-bearing outputs and check pointer widths, strategy selection including a tie, byte counts for four label sets across all strategies, an encoded reverse gap list and bitmap offsets crossing a byte boundary.

Source-level test intent. Length agreement with a local formula does not check all label lookups against Java.

**Compared paths** · blocktree_writer.rs:1086–1160 ↔ TrieBuilder.java:464–485,489–680

**Commits** · `9d7d0c664`

- blocktree_writer.rs L1086 (`crates/lucene-codecs/src/blocktree_writer.rs#L1086`) · M51406, M51407, M51408, M51409, M51410, M51411

<a id="pcodecs15-pc15_test_trie"></a>
## Pc15 test trie

Check one empty-key leaf at a nonzero file start with a little-endian pointer, relative root and eight padding bytes. Check which empty output survives appending and retain a nonempty child.

The repeated empty append exercises Rust behavior outside Java's strict key-order assertion. No serialized multi-child fixture in these helpers.

**Compared paths** · blocktree_writer.rs:1163–1198 ↔ TrieBuilder.java:93–116,309–337,356–374

**Commits** · `9d7d0c664`

- blocktree_writer.rs L1163 (`crates/lucene-codecs/src/blocktree_writer.rs#L1163`) · M51412, M51413

<a id="pcodecs15-pc15_test_stats"></a>
## Pc15 test stats

Check expected bytes for two singleton runs separated by df one with frequency three, then a docs-only sequence that ignores the supplied total frequency.

Tests local run and frequency encoding, without a postings round trip.

**Compared paths** · blocktree_writer.rs:1201–1222 ↔ Lucene103BlockTreeTermsWriter.java:512–541

**Commits** · `9d7d0c664`

- blocktree_writer.rs L1201 (`crates/lucene-codecs/src/blocktree_writer.rs#L1201`) · M51414

<a id="pcodecs15-pc15_ord_floor"></a>
## Pc15 ord floor

Initialize a frame at a depth, obtain the first outgoing transition or negative maximum, consume relative floor offsets and ordinal deltas, and skip followers below the transition range. An accepting prefix must admit its empty suffix. Loading replaces three buffers and resets entry and metadata cursors.

The ordinal deltas are consumed without providing random-access ordinals. Suffix positions and term state are frame-local.

**Compared paths** · blocktreeords/intersect.rs:57–195 ↔ OrdsIntersectTermsEnumFrame.java:97–233

**Commits** · `7728f15c3`

- intersect.rs L57 (`crates/lucene-codecs/src/blocktreeords/intersect.rs#L57`) · M51415, M51416, M51417, M51418, M51419

<a id="pcodecs15-pc15_ord_entry"></a>
## Pc15 ord entry

Decode a leaf length or tagged suffix, check the entry span, advance the suffix cursor, and consume the backward child delta and child term count when present. Metadata catches up to the entry number for a leaf or real term count otherwise.

Ordinary suffix slicing relies on currently valid frame offsets. Metadata cost depends on preceding terms in this block.

**Compared paths** · blocktreeords/intersect.rs:201–257 ↔ OrdsIntersectTermsEnumFrame.java:237–316

**Commits** · `7728f15c3`

- intersect.rs L201 (`crates/lucene-codecs/src/blocktreeords/intersect.rs#L201`) · M51420, M51421, M51422

<a id="pcodecs15-pc15_ord_stack"></a>
## Pc15 ord stack

Seed depth zero from the FST root, state zero and root code. Access the active frame by index. To descend, follow one arc per added prefix byte, accumulate outputs, require a final arc, reuse or grow the stack and load its block. Debug formatting exposes field, term and stack index.

Rust stores a dynamic frame stack. Debug formatting is local. The normal automaton is supplied already compiled.

**Compared paths** · blocktreeords/intersect.rs:274–373 ↔ OrdsIntersectTermsEnum.java:60–112,126–187

**Commits** · `7728f15c3`, `360f4e3ba`

- intersect.rs L274 (`crates/lucene-codecs/src/blocktreeords/intersect.rs#L274`) · M51423, M51424, M51425, M51426, M51427

<a id="pcodecs15-pc15_ord_stats"></a>
## Pc15 ord stats

Borrow the reconstructed term or decode the current frame through its term ordinal to return a copied state, frequencies and posting metadata. Delegate retrieval to the field reader with explicit flags and document input.

The Rust return object owns document and frequency arrays. Java exposes a postings iterator. Singleton metadata bypasses document input.

**Compared paths** · blocktreeords/intersect.rs:376–422, reader.rs:393–411 ↔ OrdsIntersectTermsEnum.java:120–124,189–219

**Commits** · `7728f15c3`

- intersect.rs L376 (`crates/lucene-codecs/src/blocktreeords/intersect.rs#L376`) · M51428, M51429, M51430, M51431, M51432, M51433

<a id="pcodecs15-pc15_ord_restrictions"></a>
## Pc15 ord restrictions

Reject ordinal retrieval and seek requests in constant time on the intersection iterator, matching the restriction on Java exact, ordinal and ceiling seeks.

This restriction concerns the automaton iterator. The ordinary field iterator has different capabilities.

**Compared paths** · blocktreeords/intersect.rs:428–439 ↔ OrdsIntersectTermsEnum.java:521–539

**Commits** · `7728f15c3`

- intersect.rs L428 (`crates/lucene-codecs/src/blocktreeords/intersect.rs#L428`) · M51434, M51435

<a id="pcodecs15-pc15_ord_start"></a>
## Pc15 ord start

Step the suffix from the current automaton state, reconstruct text at the prefix boundary and scan to a supplied start. Descend when a sub-block prefix matches. Save offsets, child pointer and term ordinal before each entry for rollback on overshoot.

The start must be accepted. Crossing a floor changes the suffix buffer and must be considered when checking saved offsets.

**Compared paths** · blocktreeords/intersect.rs:442–513 ↔ OrdsIntersectTermsEnum.java:222–325,506–520

**Commits** · `7728f15c3`

- intersect.rs L442 (`crates/lucene-codecs/src/blocktreeords/intersect.rs#L442`) · M51436, M51437, M51438

<a id="pcodecs15-pc15_ord_walk"></a>
## Pc15 ord walk

Iterate depth first across floor followers, popping exhausted frames. Advance transition maxima using the leading byte, stop dead tails, test a required common suffix across prefix and suffix, step the remaining bytes, then descend or return accepted text.

Traversal depends on visited entries, surviving suffix lengths and depth. Exhaustion uses None.

**Compared paths** · blocktreeords/intersect.rs:520–592 ↔ OrdsIntersectTermsEnum.java:327–504

**Commits** · `7728f15c3`, `360f4e3ba`

- intersect.rs L520 (`crates/lucene-codecs/src/blocktreeords/intersect.rs#L520`) · M51439, M51440

<a id="pcodecs15-pc15_ord_errors"></a>
## Pc15 ord errors

Produce corruption errors and read an unsigned byte at the current cursor with bounds checking. Convert reader and writer failures to the hosting interfaces, preserving storage and respective posting errors while wrapping remaining format diagnostics.

Local error variants have no one-to-one Java counterpart. The reference uses input methods and exceptions.

**Compared paths** · blocktreeords/mod.rs:140–142,250–268,369–375 ↔ OrdsBlockTreeTermsReader.java:64–173, OrdsIntersectTermsEnumFrame.java:145–184

**Commits** · `7728f15c3`, `359f5273c`

- mod.rs L140 (`crates/lucene-codecs/src/blocktreeords/mod.rs#L140`) · M51441, M51448, M51449, M51456

<a id="pcodecs15-pc15_ord_format"></a>
## Pc15 ord format

Use default limits 25 and 48 or validate caller-supplied limits through write options. Expose both thresholds, registered format name, ordered dictionary extensions and a display name with the historical block size.

The display constant is separate from the Lucene104 postings block size. The format registry is Rust-specific.

**Compared paths** · blocktreeords/mod.rs:153–175,290–321 ↔ BlockTreeOrdsPostingsFormat.java:43–66, OrdsBlockTreeTermsWriter.java:101–106,173

**Commits** · `7728f15c3`, `359f5273c`

- mod.rs L153 (`crates/lucene-codecs/src/blocktreeords/mod.rs#L153`) · M51442, M51443, M51444, M51450, M51451, M51452, M51453

<a id="pcodecs15-pc15_ord_write"></a>
## Pc15 ord write

Build the ordinal dictionary with configured thresholds, connect field states emitted by the postings writer, then finish terms and FST files. The trait path takes erased inputs and explicit options, while direct writing derives settings from segment state.

Both entry points pass per-field states through a callback. File ownership and validation differ from Java's consumer lifecycle.

**Compared paths** · blocktreeords/mod.rs:177–195,328–352, terms_dictionary.rs:122–140 ↔ BlockTreeOrdsPostingsFormat.java:68–83, OrdsBlockTreeTermsWriter.java:805–846

**Commits** · `7728f15c3`, `359f5273c`

- mod.rs L177 (`crates/lucene-codecs/src/blocktreeords/mod.rs#L177`) · M51445, M51454

<a id="pcodecs15-pc15_ord_read"></a>
## Pc15 ord read

Direct open transfers the terms file and borrows the index during construction. The dictionary adapter expects two files, opens a copy and enumerates fields, owning term bytes with frequency and posting metadata for conversion. Work follows all dictionary entries and key lengths.

Direct iteration and the foreign dictionary adapter have different lifetimes. Conversion reuses posting files and omits ordinal-specific reader operations.

**Compared paths** · blocktreeords/mod.rs:197–246,358–365, per_field_postings.rs:1221–1252 ↔ BlockTreeOrdsPostingsFormat.java:85–98, OrdsBlockTreeTermsReader.java:64–173

**Commits** · `7728f15c3`, `359f5273c`

- mod.rs L197 (`crates/lucene-codecs/src/blocktreeords/mod.rs#L197`) · M51446, M51447, M51455

