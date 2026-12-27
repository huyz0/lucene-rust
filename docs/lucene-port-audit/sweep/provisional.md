# Provisional observations

[Machine-readable queue](provisional.tsv) · [Plan](plan.md)

## Independent review at the end of the sweep

[Provisional observations](provisional.md) · 206 recorded separately from confirmed findings. Starting at W0276, save observations as they arise. Continue coverage without per-finding or batch review. After all original declarations have been covered, assign independent subagents to challenge each pending observation against source and history. Record reviewer, decision and rationale, merge duplicates and promote only confirmed claims. Preserve prior confirmations.

## W0276-01 · SimpleText flush retains the entire padded binary column

P2 · primary · pending

One 32766-byte all-ff value has 98299 text bytes including brackets. With maxDoc 100000 the row bodies alone require 9829900000 bytes in one Vec, even with 99999 missing documents. Java streams the same padding to IndexOutput.

**Limits** · Disk and CPU amplification are shared. Java memory-backed directories may retain bytes too. This concerns the direct SimpleText writer, distinct from EX987 read cost. Concurrent queries could face memory pressure during flush, with no scoring change inferred.

**History** · Original port prioritized byte-for-byte segment compatibility. No memory rationale in commit. (e4c7ec1f6)

**Follow-up** · Trace directory choice and overlapping flushes before prioritizing streaming output.

Java · SimpleTextDocValuesWriter.java L87 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextDocValuesWriter.java#L87`) · SimpleTextDocValuesWriter.java L291 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextDocValuesWriter.java#L291`) · SimpleTextDocValuesWriter.java L304 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextDocValuesWriter.java#L304`)

Rust · doc_values_writer.rs L215 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L215`) · doc_values_writer.rs L384 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L384`) · doc_values_writer.rs L609 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L609`) · util.rs L179 (`crates/lucene-codecs/src/simpletext/util.rs#L179`)

## W0276-02 · SimpleText caches every formatted multivalue row during output

P2 · primary · pending

Rust materializes per-document slices and String arrays before writing. At ten million populated documents a typical 64-bit layout uses 160 MB in slice descriptors and 240 MB in String headers alone, plus allocated contents. Java resets builders and traverses values again.

**Limits** · Caching avoids repeated formatting and may win for small fields. Capacities and allocator costs vary. This working storage is additional to padded output. No direct effect on other query algorithms.

**History** · Initial parity port reuses binary output for numeric lists. No explicit reason for whole-field caching found. (e4c7ec1f6)

**Follow-up** · Compare two-pass sizing with cached rows across dense columns and high fanout.

Java · SimpleTextDocValuesWriter.java L569 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextDocValuesWriter.java#L569`) · SimpleTextDocValuesWriter.java L692 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextDocValuesWriter.java#L692`) · SimpleTextDocValuesWriter.java L748 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextDocValuesWriter.java#L748`)

Rust · doc_values_writer.rs L498 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L498`) · doc_values_writer.rs L546 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L546`) · doc_values_writer.rs L636 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L636`)

## W0276-03 · SimpleText binary input can silently discard trailing bytes

P2 · primary · pending

For docs [0], lengths [1], bytes ab the splitter consumes a and returns without checking remaining b, contrary to the documented error on lengths that do not add up. Java receives bounded values without this split.

**Limits** · Malformed direct input only. No valid producer discrepancy established. Query sees only the declared prefix.

**History** · Original port introduced flat-column conversion and underflow check together. (e4c7ec1f6)

**Follow-up** · Check all BinaryColumn construction paths for possible inconsistent lengths.

Java · SimpleTextDocValuesWriter.java L253 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextDocValuesWriter.java#L253`)

Rust · doc_values_writer.rs L345 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L345`) · doc_values_writer.rs L623 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L623`) · doc_values_writer.rs L632 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L632`)

## W0276-04 · Zero counts can make SimpleText presence disagree with skip metadata

P2 · primary · pending

Docs [0,1], counts [0,1], one ordinal zero and dictionary [x] pass splitting. Metadata counts two populated documents but blank row zero is skipped. Numeric variant with [7] emits a present empty row, yielding count zero.

**Limits** · Both violate explicit input contracts. Java iterators already guarantee positive counts. No valid writer or normal query regression established.

**History** · Initial port validates total consumption but delegates positive counts to callers. (e4c7ec1f6)

**Follow-up** · Determine if public low-level APIs should reject zero counts.

Java · SortedNumericDocValues.java L35 (`java/core/src/java/org/apache/lucene/index/SortedNumericDocValues.java#L35`) · SortedSetDocValues.java L46 (`java/core/src/java/org/apache/lucene/index/SortedSetDocValues.java#L46`)

Rust · doc_values.rs L3440 (`crates/lucene-codecs/src/doc_values.rs#L3440`) · doc_values.rs L3451 (`crates/lucene-codecs/src/doc_values.rs#L3451`) · doc_values_writer.rs L648 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L648`) · doc_values_writer.rs L540 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L540`) · doc_values_reader.rs L1020 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L1020`) · doc_values_reader.rs L955 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L955`)

## W0276-05 · SimpleText ordinal bounds checks leave dictionary order to callers

P2 · primary · pending

Dictionary [z,a], documents [0,1] and ordinals [0,1] pass range checks. Ordinal one yields a but binary search compares against z first and reports a missing. Likewise in-range repeated ordinals survive set serialization.

**Limits** · Only contract-breaking inputs. Java also expects sorted dictionaries. No production false negative demonstrated.

**History** · Port accepts prepared ordinal columns and reuses order. Commit gives no rationale for partial validation. (e4c7ec1f6)

**Follow-up** · Trace external low-level callers before considering extra linear checks.

Java · SortedSetDocValues.java L26 (`java/core/src/java/org/apache/lucene/index/SortedSetDocValues.java#L26`) · SimpleTextDocValuesWriter.java L717 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextDocValuesWriter.java#L717`)

Rust · doc_values.rs L3427 (`crates/lucene-codecs/src/doc_values.rs#L3427`) · doc_values_writer.rs L661 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L661`) · doc_values_reader.rs L778 (`crates/lucene-codecs/src/simpletext/doc_values_reader.rs#L778`)

## W0277-01 · SimpleText field metadata grows only for records actually read

P2 · cache · pending

Give the .inf reader a first line declaring 100 million fields and no subsequent lines. Rust attempts the first name read with an empty vector and fails on end of input. Java first requests an array with 100 million FieldInfo reference slots.

**Limits** · Favorable Rust behavior on malformed metadata. Valid large schemas may incur vector growth. EX980 concerns the separate compound entry table. No heap size or Java exception type is assumed.

**History** · a907c09a4 supplied the field format. The 722d95992 wiring commit explicitly explains the choice to grow on successfully parsed records. (a907c09a4,722d95992)

**Follow-up** · Retain the incremental allocation guard and cover a truncated file with a large declared count.

Java · SimpleTextFieldInfosFormat.java L91 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldInfosFormat.java#L91`) · SimpleTextFieldInfosFormat.java L94 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldInfosFormat.java#L94`) · SimpleTextFieldInfosFormat.java L97 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldInfosFormat.java#L97`)

Rust · field_infos.rs L47 (`crates/lucene-codecs/src/simpletext/field_infos.rs#L47`) · field_infos.rs L253 (`crates/lucene-codecs/src/simpletext/field_infos.rs#L253`) · field_infos.rs L259 (`crates/lucene-codecs/src/simpletext/field_infos.rs#L259`) · field_infos.rs L261 (`crates/lucene-codecs/src/simpletext/field_infos.rs#L261`) · field_infos.rs L302 (`crates/lucene-codecs/src/simpletext/field_infos.rs#L302`)

## W0277-02 · SimpleText postings retain a full file copy even on noncompound mapped inputs

P2 · cache · pending

Open a noncompound SimpleText segment with indexed fields and a 512 MiB .pst using a mapped directory. The core keeps the original input in its file table and passes a full vector copy to the postings reader. Its Arc slice keeps 512 MiB of logical file bytes in owned storage before the first term lookup. Java reads fields from an input clone while retaining the original input.

**Limits** · Both scan the whole file on open. No claim about mapped residency or transient conversion capacity. EX979 is the compound member copy and EX350 concerns materialization after opening a term cursor.

**History** · a907c09a4 used owned postings data for borrowed cursors. ac04e49f8 integrated this API with the shared input table by copying its bytes. (a907c09a4,ac04e49f8)

**Follow-up** · Pass a shared input or byte range to the postings reader while retaining the existing cursor lifetimes.

Java · SimpleTextFieldsReader.java L75 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L75`) · SimpleTextFieldsReader.java L79 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L79`) · SimpleTextFieldsReader.java L85 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L85`) · SimpleTextFieldsReader.java L95 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L95`)

Rust · simpletext.rs L62 (`crates/lucene-search/src/directory_reader/simpletext.rs#L62`) · simpletext.rs L94 (`crates/lucene-search/src/directory_reader/simpletext.rs#L94`) · simpletext.rs L98 (`crates/lucene-search/src/directory_reader/simpletext.rs#L98`) · simpletext.rs L198 (`crates/lucene-search/src/directory_reader/simpletext.rs#L198`) · simpletext.rs L199 (`crates/lucene-search/src/directory_reader/simpletext.rs#L199`) · fields_reader.rs L34 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L34`) · fields_reader.rs L68 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L68`) · fields_reader.rs L77 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L77`)

## W0277-03 · Cold SimpleText queries can build the same field dictionary concurrently

P2 · cache · pending

Eight threads can observe one empty terms cell before publication. Each may build the same FST and allocate a visited bitmap with one bit per document. With maxDoc 100 million, eight concurrent builds can have 100 million bytes of logical bitmap storage versus 12.5 million for a single build. Java synchronizes the cache check and construction.

**Limits** · Possible scheduling, not a measured peak. Only one dictionary survives in Rust. Warm accesses avoid construction and independent fields can initialize concurrently, whereas Java serializes them together.

**History** · a907c09a4 explicitly accepts a racing build and uses the winning value. ac04e49f8 exposes the terms path to segment statistics. (a907c09a4,ac04e49f8)

**Follow-up** · Serialize initialization per field, preserving retries on failure and independent loading of different fields.

Java · SimpleTextFieldsReader.java L683 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L683`) · SimpleTextFieldsReader.java L729 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L729`) · SimpleTextFieldsReader.java L814 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L814`) · SimpleTextFieldsReader.java L821 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L821`)

Rust · fields_reader.rs L43 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L43`) · fields_reader.rs L102 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L102`) · fields_reader.rs L110 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L110`) · fields_reader.rs L112 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L112`) · fields_reader.rs L201 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L201`) · fields_reader.rs L220 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L220`) · fields_reader.rs L289 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L289`) · simpletext.rs L342 (`crates/lucene-search/src/directory_reader/simpletext.rs#L342`)

## W0277-04 · SimpleText dictionary loading repeats a linear schema lookup per field

P2 · cache · pending

On a fresh reader with 10000 indexed fields each containing one term, calling terms once on every field compares 50005000 field names in field_by_name. The search adapter also loops over all names during cold postings conversion. Java maps names directly to field metadata.

**Limits** · This count excludes the two cache tree lookups and FST construction. Warm calls avoid this schema scan. EX649 concerns metadata validation before loading dictionaries. The standalone terms witness avoids dependencies on other SimpleText search components.

**History** · eb76a889c provided linear metadata lookup. a907c09a4 uses it when resolving an uncached field. d261ab038 requests fields in sequence during conversion. (eb76a889c,a907c09a4,d261ab038)

**Follow-up** · Associate a field index with each directory entry at open using a name index or reuse a shared metadata index.

Java · SimpleTextFieldsReader.java L662 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L662`) · SimpleTextFieldsReader.java L814 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L814`) · FieldInfos.java L331 (`java/core/src/java/org/apache/lucene/index/FieldInfos.java#L331`)

Rust · fields_reader.rs L97 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L97`) · fields_reader.rs L102 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L102`) · fields_reader.rs L107 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L107`) · field_infos.rs L558 (`crates/lucene-codecs/src/field_infos.rs#L558`) · simpletext_search.rs L173 (`crates/lucene-search/src/directory_reader/simpletext_search.rs#L173`) · simpletext_search.rs L174 (`crates/lucene-search/src/directory_reader/simpletext_search.rs#L174`)

## W0277-05 · Cached SimpleText terms duplicate the schema and its attributes

P2 · cache · pending

Use a segment without field updates and 1000 populated indexed fields each with one distinct 128 KiB ASCII attribute value. The core retains the field table, the postings reader owns a clone and each loaded terms object owns a further cloned FieldInfo. After all dictionaries load, the two extra copies account for 250 MiB of attribute value bytes. Java refers to the same table and field entries.

**Limits** · Large attributes are atypical. This counts logical string bytes only, excluding original .inf file storage and transient parsing. EX650 concerns sharing between adjacent records in the binary format.

**History** · a907c09a4 stores owned field metadata at both levels. ac04e49f8 adds the segment core table. Ownership keeps the codec reader independent of the borrowed read state. (a907c09a4,ac04e49f8)

**Follow-up** · Share a table behind an Arc and give each terms entry an index or a shared field reference.

Java · SimpleTextFieldsReader.java L77 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L77`) · SimpleTextFieldsReader.java L649 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L649`) · SimpleTextFieldsReader.java L662 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L662`) · SimpleTextFieldsReader.java L822 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L822`)

Rust · simpletext.rs L72 (`crates/lucene-search/src/directory_reader/simpletext.rs#L72`) · simpletext.rs L103 (`crates/lucene-search/src/directory_reader/simpletext.rs#L103`) · simpletext.rs L197 (`crates/lucene-search/src/directory_reader/simpletext.rs#L197`) · fields_reader.rs L80 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L80`) · fields_reader.rs L110 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L110`) · fields_reader.rs L293 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L293`) · field_infos.rs L267 (`crates/lucene-codecs/src/field_infos.rs#L267`) · field_infos.rs L280 (`crates/lucene-codecs/src/field_infos.rs#L280`) · field_infos.rs L509 (`crates/lucene-codecs/src/field_infos.rs#L509`)

## W0277-06 · SimpleText dictionary construction widens each term into a fresh integer vector

P2 · cache · pending

Call terms on a cold field containing one million unique sorted 128-byte keys. The add_bytes convenience method creates and drops one 128-element integer vector per key. That is 512 million bytes of cumulative temporary integer payload. Java widens the same bytes into one reusable IntsRefBuilder whose capacity stabilizes after the first such key.

**Limits** · Both perform the widening work. The difference is storage churn at construction, separate from EX695 seek buffers. No peak or allocation latency claim.

**History** · 379a21199 introduced the compiler convenience method. a907c09a4 uses it for every completed text term. (379a21199,a907c09a4)

**Follow-up** · Keep a mutable label buffer across compiler additions or pass a reusable scratch builder to add_bytes.

Java · SimpleTextFieldsReader.java L684 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L684`) · SimpleTextFieldsReader.java L690 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L690`) · SimpleTextFieldsReader.java L712 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L712`) · Util.java L777 (`java/core/src/java/org/apache/lucene/util/fst/Util.java#L777`) · IntsRefBuilder.java L82 (`java/core/src/java/org/apache/lucene/util/IntsRefBuilder.java#L82`) · ArrayUtil.java L385 (`java/core/src/java/org/apache/lucene/util/ArrayUtil.java#L385`)

Rust · fields_reader.rs L213 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L213`) · fields_reader.rs L224 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L224`) · fields_reader.rs L265 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L265`) · fst_compiler.rs L781 (`crates/lucene-codecs/src/fst_compiler.rs#L781`) · fst_compiler.rs L782 (`crates/lucene-codecs/src/fst_compiler.rs#L782`)

## W0277-07 · SimpleText terms release large line buffers after building the dictionary

P2 · cache · pending

Load the dictionaries for 100 positional fields each containing one unescaped 1 MiB payload line. Java stores a BytesRefBuilder in each cached terms object. It grows to read the payload and later short lines change the logical length only. The 100 builders together retain at least 100 MiB of byte arrays. Rust uses a local line vector that leaves scope when that field finishes loading.

**Limits** · Favorable Rust retention for line scratch only. Both implementations read the payload bytes during dictionary creation. The Rust file copy and any later postings materialization are independent and can offset this advantage.

**History** · a907c09a4 confines the line buffer to dictionary construction while retaining the FST and field metadata. (a907c09a4)

**Follow-up** · Keep scratch storage separate from the cached terms representation and evaluate file backing independently.

Java · SimpleTextFieldsReader.java L656 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L656`) · SimpleTextFieldsReader.java L686 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L686`) · SimpleTextFieldsReader.java L822 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L822`) · SimpleTextUtil.java L54 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextUtil.java#L54`) · SimpleTextUtil.java L58 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextUtil.java#L58`) · SimpleTextUtil.java L69 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextUtil.java#L69`) · BytesRefBuilder.java L60 (`java/core/src/java/org/apache/lucene/util/BytesRefBuilder.java#L60`) · ArrayUtil.java L446 (`java/core/src/java/org/apache/lucene/util/ArrayUtil.java#L446`)

Rust · fields_reader.rs L192 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L192`) · fields_reader.rs L220 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L220`) · fields_reader.rs L291 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L291`) · util.rs L74 (`crates/lucene-codecs/src/simpletext/util.rs#L74`) · fields_writer.rs L219 (`crates/lucene-codecs/src/simpletext/fields_writer.rs#L219`)

## W0277-08 · SimpleText postings reset builds skip buffers twice even for singleton terms

P2 · cache · pending

Enumerate one million DOCS terms with one document each, opening postings for each term. The document cursor calls skip-reader construction and then reset. Both initialize four one-element vectors of dummy impacts even without skip data. Two million initializations account for eight million one-element impact vectors and two million outer vectors, about 320 MB of cumulative logical contents at 16 bytes per impact and 24 per inner vector header on typical 64-bit Rust. Java allows the previous enum to be reset on the same input, avoiding constructor initialization after the first term.

**Limits** · Java reset also replaces impact buffers, and without explicit reuse Java initializes twice as well. This comparison concerns the reuse-enabled route used by Java's fields writer. Rust does not expose an equivalent reuse parameter. It excludes allocator behavior and line scans.

**History** · a907c09a4 ports both initialization steps with owned buffers. d261ab038 opens a fresh cursor per term during search conversion. (a907c09a4,d261ab038)

**Follow-up** · Use a shared dummy representation until skip data is needed and consider an in-place reset API for callers walking many terms.

Java · SimpleTextFieldsReader.java L249 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L249`) · SimpleTextFieldsReader.java L257 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L257`) · SimpleTextFieldsReader.java L288 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L288`) · SimpleTextFieldsReader.java L302 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L302`) · SimpleTextSkipReader.java L87 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextSkipReader.java#L87`) · SimpleTextSkipReader.java L168 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextSkipReader.java#L168`) · SimpleTextSkipReader.java L179 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextSkipReader.java#L179`) · SimpleTextFieldsWriter.java L129 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsWriter.java#L129`)

Rust · fields_reader.rs L517 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L517`) · fields_reader.rs L566 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L566`) · fields_reader.rs L567 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L567`) · skip.rs L38 (`crates/lucene-codecs/src/simpletext/skip.rs#L38`) · skip.rs L255 (`crates/lucene-codecs/src/simpletext/skip.rs#L255`) · skip.rs L344 (`crates/lucene-codecs/src/simpletext/skip.rs#L344`) · skip.rs L352 (`crates/lucene-codecs/src/simpletext/skip.rs#L352`) · skip.rs L362 (`crates/lucene-codecs/src/simpletext/skip.rs#L362`) · postings.rs L617 (`crates/lucene-codecs/src/postings.rs#L617`) · postings.rs L620 (`crates/lucene-codecs/src/postings.rs#L620`) · simpletext_search.rs L194 (`crates/lucene-search/src/directory_reader/simpletext_search.rs#L194`)

## W0277-09 · SimpleText output buffers the complete escaped postings file

P2 · cache · pending

Write one positional occurrence in each of 100000 documents, each carrying 1024 newline bytes. Every newline emits an escape and the byte itself. Rust retains at least 204800000 bytes of encoded payload in the .pst vector before returning it. During transcode this is additional to the input postings held through the write. Java emits escaped bytes to the directory output incrementally.

**Limits** · Distinct from EX385, which counts source postings before encoding. This is the return type of a byte-producing API, so avoiding the full output requires a different sink. Compare a file-backed Java directory, excluding separate skip buffers and storage internal to the directory.

**History** · a907c09a4 returns a complete file for byte-level interoperability. 0ea7a1ac9 stores that vector in the conversion output list. (a907c09a4,0ea7a1ac9)

**Follow-up** · Offer streaming output for conversion and keep the vector convenience API for callers needing the complete file.

Java · SimpleTextFieldsWriter.java L65 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsWriter.java#L65`) · SimpleTextFieldsWriter.java L200 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsWriter.java#L200`) · SimpleTextFieldsWriter.java L205 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsWriter.java#L205`) · SimpleTextFieldsWriter.java L233 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsWriter.java#L233`) · SimpleTextFieldsWriter.java L246 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsWriter.java#L246`) · SimpleTextUtil.java L43 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextUtil.java#L43`) · SimpleTextUtil.java L46 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextUtil.java#L46`)

Rust · fields_writer.rs L49 (`crates/lucene-codecs/src/simpletext/fields_writer.rs#L49`) · fields_writer.rs L56 (`crates/lucene-codecs/src/simpletext/fields_writer.rs#L56`) · fields_writer.rs L62 (`crates/lucene-codecs/src/simpletext/fields_writer.rs#L62`) · fields_writer.rs L104 (`crates/lucene-codecs/src/simpletext/fields_writer.rs#L104`) · fields_writer.rs L219 (`crates/lucene-codecs/src/simpletext/fields_writer.rs#L219`) · fields_writer.rs L270 (`crates/lucene-codecs/src/simpletext/fields_writer.rs#L270`) · util.rs L55 (`crates/lucene-codecs/src/simpletext/util.rs#L55`) · util.rs L57 (`crates/lucene-codecs/src/simpletext/util.rs#L57`) · simpletext_transcode.rs L156 (`crates/lucene-search/src/simpletext_transcode.rs#L156`) · simpletext_transcode.rs L159 (`crates/lucene-search/src/simpletext_transcode.rs#L159`)

## W0278-01 · SimpleText conversion holds every decoded vector while constructing the text output

P1 · conjunction · pending

Convert a native segment containing 100000 unquantized float vectors of 768 components, all 1.25, with Euclidean similarity. The converter collects every owned row for this field before passing borrowed slices to the writer. The 307200000 logical bytes of floats remain live when the last row is appended to the in-memory vector file of 460900000 bytes before checksum. Each text row uses 768 four-byte numbers, 767 separators and three framing bytes. Byte conversion similarly retains every row. Java merge supplies a merged cursor to the writer and writes through IndexOutput.

**Limits** · At least 768100000 logical bytes for this field across the two structures, excluding headers, ID maps, input files and capacity. Applies to conversion and new SimpleText base publication. Java flush may separately buffer input vectors. EX353 covers repeated row allocations without this simultaneous retention.

**History** · b8122d02d implemented the writer over an ordered row iterator. 0ea7a1ac9 adapted the reader by materializing the rows before invoking it. (0ea7a1ac9,b8122d02d)

**Follow-up** · Feed a fallible row cursor into the writer. Consider a directory-backed output and incremental checksum to bound file storage as well.

Java · BufferingKnnVectorsWriter.java L199 (`java/core/src/java/org/apache/lucene/codecs/BufferingKnnVectorsWriter.java#L199`) · BufferingKnnVectorsWriter.java L204 (`java/core/src/java/org/apache/lucene/codecs/BufferingKnnVectorsWriter.java#L204`) · SimpleTextKnnVectorsWriter.java L67 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsWriter.java#L67`) · SimpleTextKnnVectorsWriter.java L82 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsWriter.java#L82`) · SimpleTextKnnVectorsWriter.java L94 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsWriter.java#L94`) · SimpleTextKnnVectorsWriter.java L104 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsWriter.java#L104`)

Rust · simpletext_writer.rs L238 (`crates/lucene-search/src/simpletext_writer.rs#L238`) · simpletext_writer.rs L242 (`crates/lucene-search/src/simpletext_writer.rs#L242`) · simpletext_transcode.rs L243 (`crates/lucene-search/src/simpletext_transcode.rs#L243`) · simpletext_transcode.rs L248 (`crates/lucene-search/src/simpletext_transcode.rs#L248`) · simpletext_transcode.rs L251 (`crates/lucene-search/src/simpletext_transcode.rs#L251`) · simpletext_transcode.rs L256 (`crates/lucene-search/src/simpletext_transcode.rs#L256`) · segment.rs L1420 (`crates/lucene-search/src/reader/segment.rs#L1420`) · segment.rs L1437 (`crates/lucene-search/src/reader/segment.rs#L1437`) · segment.rs L1794 (`crates/lucene-search/src/reader/segment.rs#L1794`) · vectors.rs L1513 (`crates/lucene-codecs/src/vectors.rs#L1513`) · knn_vectors_writer.rs L69 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L69`) · knn_vectors_writer.rs L96 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L96`) · knn_vectors_writer.rs L132 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L132`)

## W0278-02 · SimpleText vector formatting can create a 200-place decimal for every component

P2 · conjunction · pending

Write 100000 Euclidean rows of 768 floats all equal to 1.25. Its shortest scientific mantissa has three digits and ends in 5. The parity helper calls the 200-place exact formatter before discovering there is no halfway tie. The 76800000 temporary decimal strings contain at least 15360000000 fractional digits cumulatively. Both float and byte writers also collect a vector of owned component strings and join each row. Java delegates each complete row to Arrays.toString.

**Limits** · This is cumulative rendering work, separate from retained file bytes. The exact conversion is bypassed for even last digits and one-digit mantissas. No estimate of JDK formatter internals, timing or peak heap.

**History** · 95971f1ea added closest-even handling. 24fb38e8a refined one-digit subnormals for JDK compatibility. b8122d02d reused that conversion for SimpleText vectors. (95971f1ea,24fb38e8a,b8122d02d)

**Follow-up** · Keep Java's rounding and layout. Detect potential exact ties with integer arithmetic or use a verified shortest-decimal routine, then write into reusable row storage.

Java · SimpleTextKnnVectorsWriter.java L90 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsWriter.java#L90`) · SimpleTextKnnVectorsWriter.java L94 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsWriter.java#L94`) · SimpleTextKnnVectorsWriter.java L112 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsWriter.java#L112`) · SimpleTextKnnVectorsWriter.java L116 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsWriter.java#L116`)

Rust · knn_vectors_writer.rs L96 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L96`) · knn_vectors_writer.rs L121 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L121`) · knn_vectors_writer.rs L132 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L132`) · mod.rs L225 (`crates/lucene-util/src/geo/mod.rs#L225`) · mod.rs L235 (`crates/lucene-util/src/geo/mod.rs#L235`) · mod.rs L236 (`crates/lucene-util/src/geo/mod.rs#L236`) · mod.rs L291 (`crates/lucene-util/src/geo/mod.rs#L291`) · mod.rs L294 (`crates/lucene-util/src/geo/mod.rs#L294`) · mod.rs L297 (`crates/lucene-util/src/geo/mod.rs#L297`)

## W0278-03 · Writing many SimpleText postings fields repeatedly scans both metadata and norms

P2 · conjunction · pending

Pass 10000 distinct indexed fields, each with one posting on document zero, norms enabled and one supplied norm column per field. Every field resolves its number with a linear scan, then scans the norms list by number. Each complete pass over all targets inspects 50005000 entries regardless of list ordering, totaling 100010000 comparisons. Java indexes field names and the SimpleText norms producer delegates to its named field map.

**Limits** · Applies to the direct writer and the converter. Missing norms or omitNorms can eliminate the second scan. Separate from EX384 column storage and EX386 append-time membership checks.

**History** · eb76a889c explicitly omitted metadata maps when consumers were limited. ec3e83ae8 forwards lookup to that slice and a907c09a4 scans norms alongside it. 0ea7a1ac9 invokes this during publication. (eb76a889c,ec3e83ae8,a907c09a4,0ea7a1ac9)

**Follow-up** · Reuse number-indexed metadata and norms views across the field loop. Avoid dense allocation indexed by the maximum number when field numbers are sparse.

Java · SimpleTextFieldsWriter.java L85 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsWriter.java#L85`) · SimpleTextFieldsWriter.java L96 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsWriter.java#L96`) · FieldInfos.java L330 (`java/core/src/java/org/apache/lucene/index/FieldInfos.java#L330`) · SimpleTextNormsFormat.java L66 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextNormsFormat.java#L66`) · SimpleTextDocValuesReader.java L98 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextDocValuesReader.java#L98`) · SimpleTextDocValuesReader.java L239 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextDocValuesReader.java#L239`) · SimpleTextDocValuesReader.java L281 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextDocValuesReader.java#L281`)

Rust · simpletext_transcode.rs L123 (`crates/lucene-search/src/simpletext_transcode.rs#L123`) · simpletext_transcode.rs L147 (`crates/lucene-search/src/simpletext_transcode.rs#L147`) · simpletext_transcode.rs L156 (`crates/lucene-search/src/simpletext_transcode.rs#L156`) · fields_writer.rs L121 (`crates/lucene-codecs/src/simpletext/fields_writer.rs#L121`) · fields_writer.rs L124 (`crates/lucene-codecs/src/simpletext/fields_writer.rs#L124`) · fields_writer.rs L132 (`crates/lucene-codecs/src/simpletext/fields_writer.rs#L132`) · fields_writer.rs L137 (`crates/lucene-codecs/src/simpletext/fields_writer.rs#L137`) · segment_state.rs L34 (`crates/lucene-codecs/src/segment_state.rs#L34`) · field_infos.rs L553 (`crates/lucene-codecs/src/field_infos.rs#L553`) · field_infos.rs L586 (`crates/lucene-codecs/src/field_infos.rs#L586`)

## W0278-04 · SimpleText vector metadata opening repeats a linear name search per field

P2 · conjunction · pending

Open a valid one-document SimpleText segment with 10000 one-dimensional vector fields and no other fields. Even though the destination dictionary is indexed by field number, opening first resolves each distinct name in a linear slice for similarity, requiring 50005000 comparisons. One direct vector-values request per field repeats that many name comparisons. Java uses byName throughout.

**Limits** · Cold metadata setup and direct lookup only. Counts exclude the independent FieldInfos construction cost, names compared byte by byte, and any row parsing. This is separate from the reverse conversion on append in EX386.

**History** · eb76a889c records an intentional metadata scope reduction. b8122d02d used the slice for vector descriptors and ac04e49f8 connected parsed entries to the segment core. (eb76a889c,b8122d02d,ac04e49f8)

**Follow-up** · Index names once per segment, or use validated numbers for metadata and verify that each corresponding name matches.

Java · SimpleTextKnnVectorsReader.java L84 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L84`) · SimpleTextKnnVectorsReader.java L103 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L103`) · SimpleTextKnnVectorsReader.java L119 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L119`) · SimpleTextKnnVectorsReader.java L152 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L152`) · FieldInfos.java L330 (`java/core/src/java/org/apache/lucene/index/FieldInfos.java#L330`)

Rust · simpletext.rs L177 (`crates/lucene-search/src/directory_reader/simpletext.rs#L177`) · simpletext.rs L190 (`crates/lucene-search/src/directory_reader/simpletext.rs#L190`) · knn_vectors_reader.rs L150 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L150`) · knn_vectors_reader.rs L180 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L180`) · knn_vectors_reader.rs L185 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L185`) · knn_vectors_reader.rs L253 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L253`) · field_infos.rs L558 (`crates/lucene-codecs/src/field_infos.rs#L558`) · field_infos.rs L586 (`crates/lucene-codecs/src/field_infos.rs#L586`)

## W0278-05 · Direct SimpleText vector scorers can silently compare different dimensions

P2 · conjunction · pending

Read a two-dimensional Euclidean field with one row [1,9] and call the values view's scorer with [1]. After advancing its iterator, score compares one common component and returns 1 with debug assertions disabled. The float short path uses zip and the byte path explicitly truncates both slices. With debug assertions enabled the length assertion fails. Java checks both lengths and throws IllegalArgumentException even without assertions.

**Limits** · Caller supplied an invalid target to the low-level scorer. The reader's exhaustive search checks the dimension first. This does not establish an ordinary valid query mismatch.

**History** · eb76a889c left dimension assertions in the kernels. 7867edc49 installed the short float path. b8122d02d checks dimensions in search while the separate scorer delegates directly. 463052801 explicitly retained byte prefix behavior. (eb76a889c,7867edc49,b8122d02d,463052801)

**Follow-up** · Check dimensions during scorer construction and expose an argument error consistent with the reader search entry.

Java · SimpleTextKnnVectorsReader.java L365 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L365`) · SimpleTextKnnVectorsReader.java L379 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L379`) · SimpleTextKnnVectorsReader.java L469 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L469`) · SimpleTextKnnVectorsReader.java L482 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L482`) · VectorSimilarityFunction.java L38 (`java/core/src/java/org/apache/lucene/index/VectorSimilarityFunction.java#L38`) · VectorSimilarityFunction.java L43 (`java/core/src/java/org/apache/lucene/index/VectorSimilarityFunction.java#L43`) · VectorUtil.java L106 (`java/core/src/java/org/apache/lucene/util/VectorUtil.java#L106`) · VectorUtil.java L116 (`java/core/src/java/org/apache/lucene/util/VectorUtil.java#L116`)

Rust · knn_vectors_reader.rs L104 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L104`) · knn_vectors_reader.rs L120 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L120`) · knn_vectors_reader.rs L294 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L294`) · knn_vectors_reader.rs L470 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L470`) · knn_vectors_reader.rs L561 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L561`) · vectors.rs L301 (`crates/lucene-codecs/src/vectors.rs#L301`) · vectors.rs L358 (`crates/lucene-codecs/src/vectors.rs#L358`) · vectors.rs L429 (`crates/lucene-codecs/src/vectors.rs#L429`) · vectors.rs L455 (`crates/lucene-codecs/src/vectors.rs#L455`) · simd.rs L309 (`crates/lucene-util/src/simd.rs#L309`) · simd.rs L868 (`crates/lucene-util/src/simd.rs#L868`)

## W0278-06 · The SimpleText vector line fixture writes a pair its own reader refuses

P2 · conjunction · pending

The writes_javas_lines fixture writes two nonempty float rows for field 3 and later an empty entry for the same field. Its expected metadata explicitly repeats 3. The writer emits both entries successfully, but opening them fails the duplicate field-number check. Java asserts uniqueness and replaces the earlier mapping with the empty entry when assertions are disabled.

**Limits** · This is malformed direct writer usage and a limitation of the textual fixture. The production converter visits each metadata field once. A separate reader test rejects duplicate field numbers.

**History** · b8122d02d introduced both the line expectations and duplicate reader guard. 03b6c7c59 moved the reader fixtures. (b8122d02d,03b6c7c59)

**Follow-up** · Use a distinct field for the empty entry, reopen the emitted pair and exercise duplicate field writes as a separate rejection case.

Java · SimpleTextKnnVectorsWriter.java L120 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsWriter.java#L120`) · SimpleTextKnnVectorsReader.java L95 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L95`) · SimpleTextKnnVectorsReader.java L96 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L96`) · SimpleTextKnnVectorsReader.java L131 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L131`)

Rust · knn_vectors_writer.rs L100 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L100`) · knn_vectors_writer.rs L138 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L138`) · knn_vectors_writer.rs L212 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L212`) · knn_vectors_writer.rs L216 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L216`) · knn_vectors_writer.rs L227 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L227`) · knn_vectors_reader.rs L175 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L175`) · tests.rs L177 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader/tests.rs#L177`)

## W0278-07 · Repeated document IDs can enter the direct SimpleText vector file and the hit list

P2 · conjunction · pending

Call write_float_field once on a one-dimensional Euclidean field with rows (0,[1]) and (0,[2]). Both IDs enter the metadata, open accepts them and the direct search with target [1], no mask and an unlimited k=2 collector collects document zero twice at scores 1 and 0.5. Java's buffering addValue rejects the second value for one document.

**Limits** · The direct Rust caller supplied a nonconforming ordinal mapping. Java's final writeField and file reader also trust an already constructed cursor. Ordinary segment conversion relies on the source cursor and should not supply duplicates.

**History** · b8122d02d takes a caller-provided row iterator instead of Java's buffering layer, with explicit checks for encoding and dimension. (b8122d02d)

**Follow-up** · Check strict ascending document IDs before writing rows and validate the same invariant during metadata parsing.

Java · BufferingKnnVectorsWriter.java L239 (`java/core/src/java/org/apache/lucene/codecs/BufferingKnnVectorsWriter.java#L239`) · BufferingKnnVectorsWriter.java L246 (`java/core/src/java/org/apache/lucene/codecs/BufferingKnnVectorsWriter.java#L246`) · SimpleTextKnnVectorsWriter.java L82 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsWriter.java#L82`) · SimpleTextKnnVectorsReader.java L92 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L92`) · SimpleTextKnnVectorsReader.java L206 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L206`)

Rust · knn_vectors_writer.rs L93 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L93`) · knn_vectors_writer.rs L98 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L98`) · knn_vectors_writer.rs L118 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L118`) · knn_vectors_writer.rs L123 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L123`) · knn_vectors_writer.rs L148 (`crates/lucene-codecs/src/simpletext/knn_vectors_writer.rs#L148`) · knn_vectors_reader.rs L172 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L172`) · knn_vectors_reader.rs L308 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L308`) · knn_vectors_reader.rs L331 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L331`) · hnsw.rs L268 (`crates/lucene-codecs/src/hnsw.rs#L268`) · hnsw.rs L363 (`crates/lucene-codecs/src/hnsw.rs#L363`) · hnsw.rs L400 (`crates/lucene-codecs/src/hnsw.rs#L400`)

## W0278-08 · SimpleText vector similarity can be taken from a different field than its values

P2 · conjunction · pending

Use one-dimensional float fields f number 0 Euclidean and g number 1 maximum inner product. In a resealed metadata file change only the name on entry 0 from f to g. Keep f's row [2] and query f with [2]. Both readers key the entry by 0 while obtaining similarity from g. The direct values scorers in both apply maximum inner product and yield 5. Rust's direct reader search also uses that entry, whereas Java's reader search obtains similarity again from f and returns 1.

**Limits** · This requires inconsistent metadata with a valid checksum. Both dimensions agree and the field numbers remain unique. No claim about the separate native search adapter or an ordinary paired writer.

**History** · b8122d02d combined both search encodings around the parsed entry and adopted Java's name-based similarity lookup during opening. (b8122d02d)

**Follow-up** · Check name and number together against a single field before adding the entry, and use its validated similarity consistently.

Java · SimpleTextKnnVectorsReader.java L86 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L86`) · SimpleTextKnnVectorsReader.java L96 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L96`) · SimpleTextKnnVectorsReader.java L103 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L103`) · SimpleTextKnnVectorsReader.java L131 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L131`) · SimpleTextKnnVectorsReader.java L194 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L194`) · SimpleTextKnnVectorsReader.java L377 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L377`)

Rust · knn_vectors_reader.rs L151 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L151`) · knn_vectors_reader.rs L180 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L180`) · knn_vectors_reader.rs L185 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L185`) · knn_vectors_reader.rs L192 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L192`) · knn_vectors_reader.rs L262 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L262`) · knn_vectors_reader.rs L301 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L301`) · knn_vectors_reader.rs L325 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L325`) · knn_vectors_reader.rs L564 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L564`)

## W0278-09 · Direct SimpleText vector views store all elements without a row object per vector

P2 · conjunction · pending

Load a dense one-dimensional float field with 1000000 rows. Both readers parse all rows. Java constructs a float array per row and an outer reference array. Rust appends 1000000 elements to a single growable vector and returns checked borrowed slices. The byte path has the same layout distinction.

**Limits** · Favorable structure for many short rows. The common float payload is 4000000 bytes and ordinal maps are separate. Growth can overallocate, and a separate SegmentReader adapter copies requested rows in EX353. No exact JVM heap measurement.

**History** · b8122d02d specifies a flat array grown one line at a time to avoid preallocating from a recorded count and borrows ordinary decimal text. (b8122d02d)

**Follow-up** · Keep the dense storage and validate the row-access and allocation tradeoff separately from the owning segment adapter.

Java · SimpleTextKnnVectorsReader.java L325 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L325`) · SimpleTextKnnVectorsReader.java L328 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L328`) · SimpleTextKnnVectorsReader.java L351 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L351`) · SimpleTextKnnVectorsReader.java L423 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L423`) · SimpleTextKnnVectorsReader.java L426 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L426`) · SimpleTextKnnVectorsReader.java L453 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L453`)

Rust · knn_vectors_reader.rs L221 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L221`) · knn_vectors_reader.rs L234 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L234`) · knn_vectors_reader.rs L419 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L419`) · knn_vectors_reader.rs L430 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L430`) · knn_vectors_reader.rs L451 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L451`) · knn_vectors_reader.rs L597 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L597`)

## W0278-10 · A truncated SimpleText vector map cannot force Rust's entire declared ordinal allocation

P2 · conjunction · pending

Consider a metadata stream that ends immediately after a valid-looking size 100000000 line. Java requests a 100000000-element int array before reading its first ID. Rust starts an empty list and fails reading the first missing line without requesting that 400000000-byte payload.

**Limits** · Favorable behavior on a truncated file. Both loaders ultimately reject the incomplete stream when enough memory is available. On valid input the Rust list can have spare capacity.

**History** · b8122d02d grows the document map from actual lines while retaining the Java metadata order. (b8122d02d)

**Follow-up** · Preserve incremental growth or limit any initial reservation using the remaining physical bytes.

Java · SimpleTextKnnVectorsReader.java L90 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L90`) · SimpleTextKnnVectorsReader.java L91 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L91`) · SimpleTextKnnVectorsReader.java L93 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L93`)

Rust · knn_vectors_reader.rs L165 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L165`) · knn_vectors_reader.rs L171 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L171`) · knn_vectors_reader.rs L173 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L173`) · util.rs L74 (`crates/lucene-codecs/src/simpletext/util.rs#L74`) · util.rs L88 (`crates/lucene-codecs/src/simpletext/util.rs#L88`)

## W0278-11 · SimpleText live-document serialization keeps the complete text file in memory

P2 · conjunction · pending

Use a 100000000-bit live mask with only the final document deleted. Each set ID produces six prefix bytes, decimal digits and a newline. Documents 10000000 through 99999998 alone require 89999999 times 15 bytes, or 1349999985 bytes, in one Vec before headers, shorter IDs, footer or spare capacity. The checksum hashes the complete accumulated output. Java writes rows to an IndexOutput that can stream to disk.

**Limits** · This concerns a SimpleText deletion generation. Both scan every document, and sparse live masks produce much less text. The output length alone does not measure process residency or a Java in-memory Directory.

**History** · a907c09a4 implemented a returned byte vector and checksum over the completed buffer. 722d95992 wired the codec and 0ea7a1ac9 connected conversion. (a907c09a4,722d95992,0ea7a1ac9)

**Follow-up** · Offer incremental output and checksum state for directory publication. Keep the byte-array entry for small fixtures.

Java · SimpleTextLiveDocsFormat.java L111 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextLiveDocsFormat.java#L111`) · SimpleTextLiveDocsFormat.java L116 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextLiveDocsFormat.java#L116`) · SimpleTextLiveDocsFormat.java L126 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextLiveDocsFormat.java#L126`) · SimpleTextUtil.java L76 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextUtil.java#L76`)

Rust · simpletext_transcode.rs L279 (`crates/lucene-search/src/simpletext_transcode.rs#L279`) · simpletext_transcode.rs L396 (`crates/lucene-search/src/simpletext_transcode.rs#L396`) · live_docs.rs L79 (`crates/lucene-codecs/src/simpletext/live_docs.rs#L79`) · live_docs.rs L83 (`crates/lucene-codecs/src/simpletext/live_docs.rs#L83`) · live_docs.rs L85 (`crates/lucene-codecs/src/simpletext/live_docs.rs#L85`) · live_docs.rs L90 (`crates/lucene-codecs/src/simpletext/live_docs.rs#L90`) · util.rs L107 (`crates/lucene-codecs/src/simpletext/util.rs#L107`)

## W0278-12 · The live-document corruption fixture changes a prefix before the checksum check

P2 · conjunction · pending

In the five-document fixture the seven bytes of the size line occupy indices 0 through 6. Index 8 is the second leading space of the first document tag. Replacing that space with 1 fails the prefix gate before footer verification. The other file truncation removes the checksum newline. Neither case independently requires comparing a syntactically valid but stale checksum.

**Limits** · Test coverage only. The actual checksum comparison is present, and other SimpleText components also use the common helper.

**History** · a907c09a4 and 722d95992 supplied the live-document parser and destructive text cases. (a907c09a4,722d95992)

**Follow-up** · Change the first document ID from 0 to 1 while preserving the tag and old footer, and check the checksum-specific error.

Java · SimpleTextLiveDocsFormat.java L74 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextLiveDocsFormat.java#L74`) · SimpleTextLiveDocsFormat.java L80 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextLiveDocsFormat.java#L80`) · SimpleTextUtil.java L82 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextUtil.java#L82`)

Rust · live_docs.rs L59 (`crates/lucene-codecs/src/simpletext/live_docs.rs#L59`) · live_docs.rs L73 (`crates/lucene-codecs/src/simpletext/live_docs.rs#L73`) · live_docs.rs L116 (`crates/lucene-codecs/src/simpletext/live_docs.rs#L116`) · live_docs.rs L142 (`crates/lucene-codecs/src/simpletext/live_docs.rs#L142`) · live_docs.rs L144 (`crates/lucene-codecs/src/simpletext/live_docs.rs#L144`) · util.rs L127 (`crates/lucene-codecs/src/simpletext/util.rs#L127`)

## W0278-13 · The vector reader fixture omits the advertised reverse conversion and signed byte score

P2 · conjunction · pending

The comment describes a byte field read as floats and the reverse. The test calls both accessors on b, never the byte accessor on f. The byte search for [1,1,1] against [1,-1,2] verifies only one result. A signed dot product of 2 should yield 0.5 plus 2 divided by 98304. A scoring regression could return a different value while preserving this sole hit.

**Limits** · Local coverage gap only. A parser-level check separately covers numeric narrowing, and the high-level segment API filters mismatched encodings.

**History** · b8122d02d added the direct reader fixtures. 03b6c7c59 moved them to a sibling module. (b8122d02d,03b6c7c59)

**Follow-up** · Assert fractional float-to-byte narrowing through a float field and check the returned ID and score for the signed byte search.

Java · SimpleTextKnnVectorsReader.java L150 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L150`) · SimpleTextKnnVectorsReader.java L237 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L237`) · SimpleTextKnnVectorsReader.java L405 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L405`) · SimpleTextKnnVectorsReader.java L506 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextKnnVectorsReader.java#L506`)

Rust · tests.rs L84 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader/tests.rs#L84`) · tests.rs L85 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader/tests.rs#L85`) · tests.rs L87 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader/tests.rs#L87`) · tests.rs L134 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader/tests.rs#L134`) · tests.rs L135 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader/tests.rs#L135`) · tests.rs L233 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader/tests.rs#L233`) · knn_vectors_reader.rs L117 (`crates/lucene-codecs/src/simpletext/knn_vectors_reader.rs#L117`) · vectors.rs L413 (`crates/lucene-codecs/src/vectors.rs#L413`)

## W0279-01 · A renamed noncompound SimpleText segment can fail to open after directory import

P1 · index_review · pending

Java addIndexes can copy a loose SimpleText segment from _0 to _1 without merging. It physically renames the files while the copied _1.si still lists _0.si and _0.inf. Java setFiles remaps those names. The Rust SimpleText branch parses the raw names, opens them as written and then requires _1.inf. Missing old files fail immediately. Even if they exist, the map contains no _1.inf, blocking the entire reader before queries.

**Limits** · Assume compatible input schema, a changed segment name and no subsequent merge. Compound readers use the current name to open the container. The native parse_for_segment path already rewrites filenames and does not establish SimpleText behavior.

**History** · 722d95992 preserves raw names. ac04e49f8 added the SimpleText adapter. 198bbebd0 explicitly explains the directory import rule and applies the helper in another parser. (722d95992,ac04e49f8,198bbebd0)

**Follow-up** · Normalize the typed SimpleText file list with the same helper and cover an unchanged copied si with new loose filenames.

Java · IndexWriter.java L3133 (`java/core/src/java/org/apache/lucene/index/IndexWriter.java#L3133`) · IndexWriter.java L3194 (`java/core/src/java/org/apache/lucene/index/IndexWriter.java#L3194`) · IndexWriter.java L3216 (`java/core/src/java/org/apache/lucene/index/IndexWriter.java#L3216`) · IndexWriter.java L3729 (`java/core/src/java/org/apache/lucene/index/IndexWriter.java#L3729`) · IndexWriter.java L3730 (`java/core/src/java/org/apache/lucene/index/IndexWriter.java#L3730`) · SimpleTextSegmentInfoFormat.java L162 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextSegmentInfoFormat.java#L162`) · SimpleTextSegmentInfoFormat.java L224 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextSegmentInfoFormat.java#L224`) · SegmentInfo.java L318 (`java/core/src/java/org/apache/lucene/index/SegmentInfo.java#L318`) · SegmentInfo.java L351 (`java/core/src/java/org/apache/lucene/index/SegmentInfo.java#L351`)

Rust · segment_info.rs L232 (`crates/lucene-codecs/src/simpletext/segment_info.rs#L232`) · segment_info.rs L235 (`crates/lucene-codecs/src/simpletext/segment_info.rs#L235`) · segment_info.rs L276 (`crates/lucene-codecs/src/simpletext/segment_info.rs#L276`) · segment_info.rs L286 (`crates/lucene-codecs/src/simpletext/segment_info.rs#L286`) · segment_info.rs L679 (`crates/lucene-index/src/segment_info.rs#L679`) · segment_info.rs L755 (`crates/lucene-index/src/segment_info.rs#L755`) · open_segment.rs L44 (`crates/lucene-search/src/directory_reader/open_segment.rs#L44`) · simpletext.rs L44 (`crates/lucene-search/src/directory_reader/simpletext.rs#L44`) · simpletext.rs L60 (`crates/lucene-search/src/directory_reader/simpletext.rs#L60`) · simpletext.rs L62 (`crates/lucene-search/src/directory_reader/simpletext.rs#L62`) · simpletext.rs L66 (`crates/lucene-search/src/directory_reader/simpletext.rs#L66`)

## W0279-02 · SimpleText point metadata processing repeatedly scans all preceding fields

P2 · index_review · pending

One document can contain 10000 distinct point fields, each with one point. The Rust writer searches existing names before each append, giving 49995000 name comparisons. Parsing the offset list repeats that number. Ordinary SimpleText reader initialization then loops over field_names and resolves each through another linear search, adding 50005000 comparisons. Java uses hash maps with expected linear total lookup work for well-distributed names.

**Limits** · Counts describe comparisons, not individual characters or elapsed time. This affects segment creation and opening. Once the adapter stores the trees, a single query need not repeat the list scans. This differs from the separate append metadata route in EX386.

**History** · dec2598cf preserved field order in vectors and emulated Java map output order. ac04e49f8 added the reader loop. No explanation for the repeated scans was found. (dec2598cf,ac04e49f8)

**Follow-up** · Retain ordered vectors for serialization, index names by slot and expose a paired name and tree iterator for adapter initialization.

Java · SimpleTextPointsWriter.java L61 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextPointsWriter.java#L61`) · SimpleTextPointsWriter.java L115 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextPointsWriter.java#L115`) · SimpleTextPointsReader.java L66 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextPointsReader.java#L66`) · SimpleTextPointsReader.java L81 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextPointsReader.java#L81`) · SimpleTextPointsReader.java L95 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextPointsReader.java#L95`) · SimpleTextPointsReader.java L219 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextPointsReader.java#L219`)

Rust · points_writer.rs L163 (`crates/lucene-codecs/src/simpletext/points_writer.rs#L163`) · points_writer.rs L166 (`crates/lucene-codecs/src/simpletext/points_writer.rs#L166`) · points_writer.rs L169 (`crates/lucene-codecs/src/simpletext/points_writer.rs#L169`) · points_reader.rs L51 (`crates/lucene-codecs/src/simpletext/points_reader.rs#L51`) · points_reader.rs L93 (`crates/lucene-codecs/src/simpletext/points_reader.rs#L93`) · points_reader.rs L99 (`crates/lucene-codecs/src/simpletext/points_reader.rs#L99`) · simpletext.rs L170 (`crates/lucene-search/src/directory_reader/simpletext.rs#L170`) · simpletext.rs L171 (`crates/lucene-search/src/directory_reader/simpletext.rs#L171`) · simpletext.rs L172 (`crates/lucene-search/src/directory_reader/simpletext.rs#L172`)

## W0279-03 · Both SimpleText skip readers can reject offsets beyond 2 GiB written by their own format

P1 · index_review · pending

One loose .pst can contain 100000 distinct sorted 22000-byte ASCII singleton terms in field a, one document per term, then field z with one DOCS term in documents zero through eight. The earlier term bytes alone exceed 2.2 billion minus one. Both writers emit the absolute first-block file offset as a long decimal. Looking up the z term and calling advance(1) on a fresh docs iterator forces skip parsing. Both readers parse skipDocFP as a signed 32-bit integer before widening, so the legal offset fails even though the skip list start itself uses a long.

**Limits** · Use sufficient memory, a 64-bit process and a single segment. SimpleText is experimental. This is the direct postings advance route. A sequential route that never calls skip_to need not fail. This does not involve native Lucene104 skip files.

**History** · a907c09a4 ported the multi-level skip format, including Java’s choice of a narrow parser. It reports interoperation on fixtures without evidence of this file size. (a907c09a4)

**Follow-up** · Parse skipDocFP as a long and retain bounds checks. Isolate the signed integer boundary in a codec test independent of any large allocation.

Java · SimpleTextFieldsWriter.java L162 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsWriter.java#L162`) · SimpleTextFieldsWriter.java L216 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsWriter.java#L216`) · SimpleTextSkipWriter.java L45 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextSkipWriter.java#L45`) · SimpleTextSkipWriter.java L85 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextSkipWriter.java#L85`) · SimpleTextFieldsReader.java L708 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L708`) · SimpleTextFieldsReader.java L419 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L419`) · SimpleTextSkipReader.java L136 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextSkipReader.java#L136`) · ArrayUtil.java L95 (`java/core/src/java/org/apache/lucene/util/ArrayUtil.java#L95`) · ArrayUtil.java L109 (`java/core/src/java/org/apache/lucene/util/ArrayUtil.java#L109`)

Rust · fields_writer.rs L99 (`crates/lucene-codecs/src/simpletext/fields_writer.rs#L99`) · fields_writer.rs L181 (`crates/lucene-codecs/src/simpletext/fields_writer.rs#L181`) · fields_writer.rs L247 (`crates/lucene-codecs/src/simpletext/fields_writer.rs#L247`) · skip.rs L155 (`crates/lucene-codecs/src/simpletext/skip.rs#L155`) · skip.rs L204 (`crates/lucene-codecs/src/simpletext/skip.rs#L204`) · fields_reader.rs L262 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L262`) · fields_reader.rs L567 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L567`) · fields_reader.rs L577 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L577`) · fields_reader.rs L641 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L641`) · fields_reader.rs L651 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L651`) · skip.rs L552 (`crates/lucene-codecs/src/simpletext/skip.rs#L552`) · util.rs L230 (`crates/lucene-codecs/src/simpletext/util.rs#L230`)

## W0279-04 · SimpleText file validation permits temporary suffixes rejected by Java

P2 · index_review · pending

Add _4.x.TmP to otherwise valid unsorted _4 metadata and use the raw codec. The Rust writer and reader both apply only the filename pattern, which accepts the name. Java also lowercases the entire filename and rejects a .tmp ending when installing the file list.

**Limits** · Malformed low-level metadata only. This does not show that an ordinary writer emits a temporary file reference or that all directory readers will open the files.

**History** · 722d95992 introduced the explicit pattern check. No reason for omitting the additional suffix restriction was identified. (722d95992)

**Follow-up** · Exercise case variants independently from the regular expression and reject temporary suffixes when checking the file list.

Java · IndexFileNames.java L199 (`java/core/src/java/org/apache/lucene/index/IndexFileNames.java#L199`) · SegmentInfo.java L329 (`java/core/src/java/org/apache/lucene/index/SegmentInfo.java#L329`) · SegmentInfo.java L339 (`java/core/src/java/org/apache/lucene/index/SegmentInfo.java#L339`) · SimpleTextSegmentInfoFormat.java L224 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextSegmentInfoFormat.java#L224`)

Rust · segment_info.rs L170 (`crates/lucene-codecs/src/simpletext/segment_info.rs#L170`) · segment_info.rs L181 (`crates/lucene-codecs/src/simpletext/segment_info.rs#L181`) · segment_info.rs L182 (`crates/lucene-codecs/src/simpletext/segment_info.rs#L182`) · segment_info.rs L276 (`crates/lucene-codecs/src/simpletext/segment_info.rs#L276`) · segment_info.rs L302 (`crates/lucene-codecs/src/simpletext/segment_info.rs#L302`) · tests.rs L143 (`crates/lucene-codecs/src/simpletext/segment_info/tests.rs#L143`)

## W0279-05 · The SimpleText segment metadata round trip uses undecodable sort bytes

P2 · index_review · pending

The fixture describes a reversed long sort on n but encodes bytes 00 0a ff. Both typed SortField readers consume an empty name and then a type length of ten with one byte left. Raw serialization can reproduce the exact bytes because it verifies the provider name and preserves opaque data.

**Limits** · Coverage limit of this fixture only. It checks raw text and file membership. The typed Rust adapter actually decodes sort fields and can reject this input.

**History** · 722d95992 explicitly described the opaque representation as partial. ac04e49f8 added typed interpretation and 03b6c7c59 moved codec tests. (722d95992,ac04e49f8,03b6c7c59)

**Follow-up** · Keep the opaque byte fixture and add an independently serialized valid sort through the typed reader.

Java · SimpleTextSegmentInfoFormat.java L197 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextSegmentInfoFormat.java#L197`) · SortField.java L217 (`java/core/src/java/org/apache/lucene/search/SortField.java#L217`) · SortField.java L218 (`java/core/src/java/org/apache/lucene/search/SortField.java#L218`) · SortField.java L259 (`java/core/src/java/org/apache/lucene/search/SortField.java#L259`)

Rust · tests.rs L18 (`crates/lucene-codecs/src/simpletext/segment_info/tests.rs#L18`) · tests.rs L21 (`crates/lucene-codecs/src/simpletext/segment_info/tests.rs#L21`) · tests.rs L45 (`crates/lucene-codecs/src/simpletext/segment_info/tests.rs#L45`) · tests.rs L52 (`crates/lucene-codecs/src/simpletext/segment_info/tests.rs#L52`) · segment_info.rs L254 (`crates/lucene-codecs/src/simpletext/segment_info.rs#L254`) · segment_info.rs L256 (`crates/lucene-codecs/src/simpletext/segment_info.rs#L256`) · segment_info.rs L660 (`crates/lucene-index/src/segment_info.rs#L660`) · segment_info.rs L876 (`crates/lucene-index/src/segment_info.rs#L876`) · segment_info.rs L941 (`crates/lucene-index/src/segment_info.rs#L941`) · segment_info.rs L1097 (`crates/lucene-index/src/segment_info.rs#L1097`)

## W0279-06 · The focused SimpleText norms round trip does not verify its negative value

P2 · index_review · pending

The test writes 7 for document zero and minus one for document one, checks file integrity and reads only the first value. A writer that substituted a different second value and produced the corresponding checksum could pass these assertions.

**Limits** · Local coverage only. Numeric DocValues tests and Java fixture checks can independently cover the shared implementation. No incorrect decoding is established.

**History** · e4c7ec1f6 implemented norms through the numeric DocValues format and supplied the direct round trip. (e4c7ec1f6)

**Follow-up** · Read the negative norm, check its document and assert exhaustion.

Java · SimpleTextNormsFormat.java L67 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextNormsFormat.java#L67`) · SimpleTextNormsFormat.java L77 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextNormsFormat.java#L77`) · SimpleTextNormsFormat.java L104 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextNormsFormat.java#L104`)

Rust · norms.rs L98 (`crates/lucene-codecs/src/simpletext/norms.rs#L98`) · norms.rs L101 (`crates/lucene-codecs/src/simpletext/norms.rs#L101`) · norms.rs L103 (`crates/lucene-codecs/src/simpletext/norms.rs#L103`) · norms.rs L104 (`crates/lucene-codecs/src/simpletext/norms.rs#L104`) · norms.rs L105 (`crates/lucene-codecs/src/simpletext/norms.rs#L105`)

## W0279-07 · SimpleText distant skips avoid one checksum buffer per entry but still climb only four levels

P2 · index_review · pending

Use one DOCS term covering the first 21600000 documents with uniform impacts and seek directly to document 21599999. The highest level spans 216 postings, requiring 100000 top-level reads in both implementations. Java constructs a new buffered checksum input per entry, requesting 102400000 cumulative buffer bytes on that level. Rust reuses line scratch and computes the footer checksum only on END. Normal entries terminate at impactsEnd.

**Limits** · Both incur linear traversal in the distance divided by 216. Buffer counts describe source allocations before JVM optimization. The checksum is generally buffered without finishing it in Java. No timing or resident memory conclusion.

**History** · a907c09a4 implements skip streams as positions in a borrowed byte slice and records the start of each entry for possible checksum verification. (a907c09a4)

**Follow-up** · Preserve deferred verification and include long-distance advances when comparing the cost of text postings.

Java · SimpleTextSkipWriter.java L39 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextSkipWriter.java#L39`) · SimpleTextSkipWriter.java L42 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextSkipWriter.java#L42`) · MultiLevelSkipListReader.java L117 (`java/core/src/java/org/apache/lucene/codecs/MultiLevelSkipListReader.java#L117`) · MultiLevelSkipListReader.java L123 (`java/core/src/java/org/apache/lucene/codecs/MultiLevelSkipListReader.java#L123`) · MultiLevelSkipListReader.java L154 (`java/core/src/java/org/apache/lucene/codecs/MultiLevelSkipListReader.java#L154`) · SimpleTextSkipReader.java L113 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextSkipReader.java#L113`) · SimpleTextSkipReader.java L120 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextSkipReader.java#L120`) · BufferedChecksumIndexInput.java L33 (`java/core/src/java/org/apache/lucene/store/BufferedChecksumIndexInput.java#L33`) · BufferedChecksum.java L32 (`java/core/src/java/org/apache/lucene/store/BufferedChecksum.java#L32`) · BufferedChecksum.java L42 (`java/core/src/java/org/apache/lucene/store/BufferedChecksum.java#L42`)

Rust · skip.rs L34 (`crates/lucene-codecs/src/simpletext/skip.rs#L34`) · skip.rs L38 (`crates/lucene-codecs/src/simpletext/skip.rs#L38`) · skip.rs L84 (`crates/lucene-codecs/src/simpletext/skip.rs#L84`) · skip.rs L323 (`crates/lucene-codecs/src/simpletext/skip.rs#L323`) · skip.rs L439 (`crates/lucene-codecs/src/simpletext/skip.rs#L439`) · skip.rs L446 (`crates/lucene-codecs/src/simpletext/skip.rs#L446`) · skip.rs L479 (`crates/lucene-codecs/src/simpletext/skip.rs#L479`) · skip.rs L535 (`crates/lucene-codecs/src/simpletext/skip.rs#L535`) · skip.rs L538 (`crates/lucene-codecs/src/simpletext/skip.rs#L538`) · skip.rs L540 (`crates/lucene-codecs/src/simpletext/skip.rs#L540`)

## W0279-08 · Repeated direct SimpleText tail skips can shift quadratically many impact lists

P2 · index_review · pending

Take a term with documents zero through seven and 1000100. Call the public low-level skip_to on consecutive targets 8 through 100007. The first call exhausts the only complete block. Each call inserts another dummy vector at index zero although the exposed level count stays one. Starting with four vectors this entails 5000350000 logical header shifts and 100000 additional vectors before reset. The Java helper also inserts at the front.

**Limits** · Only a direct caller continuing to issue skips after the skip sentinel encounters this growth. Normal SimpleText postings advance_shallow guards against repeat requests after the sentinel. Java’s helper is package-private.

**History** · a907c09a4 reproduced Java’s fallback insertion and the higher-level guard. No separate rationale for retaining old dummy entries was identified. (a907c09a4)

**Follow-up** · Treat exhausted skip state as idempotent and reuse the first impact slot.

Java · SimpleTextSkipReader.java L91 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextSkipReader.java#L91`) · SimpleTextSkipReader.java L104 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextSkipReader.java#L104`) · MultiLevelSkipListReader.java L149 (`java/core/src/java/org/apache/lucene/codecs/MultiLevelSkipListReader.java#L149`) · SimpleTextFieldsReader.java L419 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L419`) · SimpleTextFieldsReader.java L424 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L424`)

Rust · skip.rs L352 (`crates/lucene-codecs/src/simpletext/skip.rs#L352`) · skip.rs L416 (`crates/lucene-codecs/src/simpletext/skip.rs#L416`) · skip.rs L427 (`crates/lucene-codecs/src/simpletext/skip.rs#L427`) · skip.rs L443 (`crates/lucene-codecs/src/simpletext/skip.rs#L443`) · skip.rs L471 (`crates/lucene-codecs/src/simpletext/skip.rs#L471`) · skip.rs L473 (`crates/lucene-codecs/src/simpletext/skip.rs#L473`) · fields_reader.rs L650 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L650`) · fields_reader.rs L655 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L655`)

## W0279-09 · The direct SimpleText impact view can retain a previous term’s upper bound after reset

P2 · index_review · pending

Reset a direct reader onto the skip list of documents zero through eight and skip to one. Its first bound is seven. Reset it with pointer zero and frequency one, then skip to one again. Init resets dummy impacts but only positive pointers clear skip_doc. The second skip is a no-op, so next_skip_doc returns the sentinel while impacts().doc_id_up_to(0) still reports seven. Java’s helper shares this state split.

**Limits** · Direct API consistency issue only. A caller checking has_skip_list can avoid the view, and the ordinary term interface supplies slow impacts when frequency is at most eight. No wrong search result follows here.

**History** · a907c09a4 follows the two layers of Java initialization while exposing the low-level helper publicly. (a907c09a4)

**Follow-up** · Return the conservative view without a skip list or document the precondition on impacts().

Java · SimpleTextSkipReader.java L78 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextSkipReader.java#L78`) · SimpleTextSkipReader.java L168 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextSkipReader.java#L168`) · SimpleTextSkipReader.java L176 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextSkipReader.java#L176`) · SimpleTextSkipReader.java L196 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextSkipReader.java#L196`)

Rust · skip.rs L276 (`crates/lucene-codecs/src/simpletext/skip.rs#L276`) · skip.rs L349 (`crates/lucene-codecs/src/simpletext/skip.rs#L349`) · skip.rs L363 (`crates/lucene-codecs/src/simpletext/skip.rs#L363`) · skip.rs L376 (`crates/lucene-codecs/src/simpletext/skip.rs#L376`) · skip.rs L417 (`crates/lucene-codecs/src/simpletext/skip.rs#L417`) · skip.rs L589 (`crates/lucene-codecs/src/simpletext/skip.rs#L589`) · skip.rs L600 (`crates/lucene-codecs/src/simpletext/skip.rs#L600`) · fields_reader.rs L532 (`crates/lucene-codecs/src/simpletext/fields_reader.rs#L532`)

## W0279-10 · SimpleText point metadata grows leaf offsets only as entries arrive

P2 · index_review · pending

Start from a single one-leaf field with an intact dii. Alter the dim index count to 100000000 without moving the field index start. Java requests a long array with 800000000 payload bytes before reading block pointers. Rust appends decoded offsets one by one and can reject the split count line where it expects a second block pointer, having appended only one entry.

**Limits** · Malformed metadata only. The index file checksum covers dii, while the dim checksum is checked separately. A file with genuinely many pointer lines still requires proportional storage. Java may fail its allocation before reading the unexpected line.

**History** · dec2598cf builds the offset vector incrementally. No specific rationale for this malformed-input behavior was recorded. (dec2598cf)

**Follow-up** · Preserve incremental allocation when optimizing valid metadata reads and cover a large declared count with few actual lines.

Java · SimpleTextPointsReader.java L123 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextPointsReader.java#L123`) · SimpleTextPointsReader.java L143 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextPointsReader.java#L143`) · SimpleTextPointsReader.java L146 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextPointsReader.java#L146`)

Rust · points_reader.rs L56 (`crates/lucene-codecs/src/simpletext/points_reader.rs#L56`) · points_reader.rs L123 (`crates/lucene-codecs/src/simpletext/points_reader.rs#L123`) · points_reader.rs L142 (`crates/lucene-codecs/src/simpletext/points_reader.rs#L142`) · points_reader.rs L143 (`crates/lucene-codecs/src/simpletext/points_reader.rs#L143`) · points_reader.rs L145 (`crates/lucene-codecs/src/simpletext/points_reader.rs#L145`) · util.rs L339 (`crates/lucene-codecs/src/simpletext/util.rs#L339`)

## W0279-11 · A direct SimpleText point writer can encode an out-of-range document while reporting zero documents

P2 · index_review · pending

Give the direct points writer maxDoc one and a single one-byte point for document 64 with size one. The shared BKD append stores the ID and increments point count, skipping the out-of-bounds docs_seen update. SimpleText emits ID 64 in the leaf, point count one and document count zero. Java’s docsSeen.set either asserts or accesses word one in a one-word array.

**Limits** · This deliberately violates the producer’s document ID contract. It identifies a difference in direct writer input validation. No valid indexing path producing this ID was found.

**History** · 5941fe446 explicitly treats out-of-range IDs as caller errors and guards only the bitmap update. dec2598cf delegates SimpleText insertion to that code. (5941fe446,dec2598cf)

**Follow-up** · Validate document range before appending in the public writer or document the unchecked precondition prominently.

Java · SimpleTextPointsWriter.java L104 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextPointsWriter.java#L104`) · SimpleTextBKDWriter.java L145 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextBKDWriter.java#L145`) · SimpleTextBKDWriter.java L241 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextBKDWriter.java#L241`) · FixedBitSet.java L150 (`java/core/src/java/org/apache/lucene/util/FixedBitSet.java#L150`) · FixedBitSet.java L298 (`java/core/src/java/org/apache/lucene/util/FixedBitSet.java#L298`) · FixedBitSet.java L301 (`java/core/src/java/org/apache/lucene/util/FixedBitSet.java#L301`)

Rust · points_writer.rs L156 (`crates/lucene-codecs/src/simpletext/points_writer.rs#L156`) · points_writer.rs L162 (`crates/lucene-codecs/src/simpletext/points_writer.rs#L162`) · bkd_writer.rs L115 (`crates/lucene-codecs/src/simpletext/bkd_writer.rs#L115`) · bkd_writer.rs L815 (`crates/lucene-codecs/src/bkd_writer.rs#L815`) · bkd_writer.rs L819 (`crates/lucene-codecs/src/bkd_writer.rs#L819`) · bkd_writer.rs L822 (`crates/lucene-codecs/src/bkd_writer.rs#L822`) · bkd_writer.rs L210 (`crates/lucene-codecs/src/simpletext/bkd_writer.rs#L210`) · bkd_writer.rs L215 (`crates/lucene-codecs/src/simpletext/bkd_writer.rs#L215`) · bkd_writer.rs L399 (`crates/lucene-codecs/src/simpletext/bkd_writer.rs#L399`)

## W0279-12 · SimpleText point output accumulates all completed fields in memory

P2 · index_review · pending

Write 128 fields each with one 16-byte dimension and one all-ff value for each of 4096 documents. Every value is written as 32 hex characters, 15 spaces and two brackets. The completed dim vector therefore holds at least 25690112 bytes before line prefixes, document IDs or metadata. The heap budget per field does not bound this file buffer. Java streams the same text through its directory output.

**Limits** · This concerns the accumulated finished output, distinct from the per-field input staging in EX976. A Java memory directory can also retain the output. A file-backed destination need not. No peak RSS estimate.

**History** · dec2598cf uses byte vectors for the two output files and targets byte-for-byte compatibility. The commit does not justify keeping all completed fields in memory. (dec2598cf)

**Follow-up** · Consider a directory-output variant that tracks the pointer and checksum, retaining the vector API for small fixtures.

Java · SimpleTextPointsWriter.java L69 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextPointsWriter.java#L69`) · SimpleTextPointsWriter.java L115 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextPointsWriter.java#L115`) · SimpleTextPointsWriter.java L122 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextPointsWriter.java#L122`) · SimpleTextBKDWriter.java L814 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextBKDWriter.java#L814`) · SimpleTextBKDWriter.java L815 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextBKDWriter.java#L815`)

Rust · points_writer.rs L123 (`crates/lucene-codecs/src/simpletext/points_writer.rs#L123`) · points_writer.rs L162 (`crates/lucene-codecs/src/simpletext/points_writer.rs#L162`) · points_writer.rs L178 (`crates/lucene-codecs/src/simpletext/points_writer.rs#L178`) · points_writer.rs L195 (`crates/lucene-codecs/src/simpletext/points_writer.rs#L195`) · bkd_writer.rs L403 (`crates/lucene-codecs/src/simpletext/bkd_writer.rs#L403`) · bkd_writer.rs L406 (`crates/lucene-codecs/src/simpletext/bkd_writer.rs#L406`) · util.rs L177 (`crates/lucene-codecs/src/simpletext/util.rs#L177`)

## W0279-13 · SimpleText stored field indexing bounds initial allocation by the available bytes

P2 · index_review · pending

Pass a checksummed one-document fld and inconsistent maxDoc of 100000000 to the direct reader. A normal document header is at least six bytes, so Rust limits its initial offset reservation to file length divided by six and rejects the count mismatch. Java requests an 800000000-byte long array up front and the final equality check is an assertion.

**Limits** · Malformed inputs only. Full valid files still need an offset per document. This restriction applies to the initial reservation before reading and does not cap all allocations in a corrupt file.

**History** · 722d95992 explicitly explains the reservation bound in terms of the shortest emitted header. (722d95992)

**Follow-up** · Retain the byte bound and explicit mismatch rejection when improving offset sharing.

Java · SimpleTextStoredFieldsReader.java L90 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextStoredFieldsReader.java#L90`) · SimpleTextStoredFieldsReader.java L105 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextStoredFieldsReader.java#L105`) · SimpleTextStoredFieldsReader.java L115 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextStoredFieldsReader.java#L115`)

Rust · stored_fields_reader.rs L52 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L52`) · stored_fields_reader.rs L58 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L58`) · stored_fields_reader.rs L64 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L64`) · stored_fields_reader.rs L65 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L65`) · stored_fields_writer.rs L75 (`crates/lucene-codecs/src/simpletext/stored_fields_writer.rs#L75`)

## W0279-14 · SimpleText stored field visits recreate scratch for every skipped large value in separate calls

P2 · index_review · pending

Store an unescaped 1 MiB binary field before a requested integer. On 1000 visits to that document on the same reader, return No for the binary and Yes for the integer. Both implementations read the skipped line. Rust grows fresh scratch to at least 1 MiB in each call, at least 1000 MiB of cumulative final capacities. Java retains reader scratch originally grown by the opening scan.

**Limits** · One call reuses its scratch for later fields. Rust releases large scratch between calls, reducing retained memory for occasional outliers. Stop avoids consuming the value if the rest of the document is unnecessary. No allocation latency assumption.

**History** · 722d95992 introduced immutable reader visits with local scratch. The commit does not establish a performance motive. (722d95992)

**Follow-up** · Consider streaming past escaped unwanted lines without retaining their values or offering caller-owned reusable scratch.

Java · SimpleTextStoredFieldsReader.java L65 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextStoredFieldsReader.java#L65`) · SimpleTextStoredFieldsReader.java L108 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextStoredFieldsReader.java#L108`) · SimpleTextStoredFieldsReader.java L155 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextStoredFieldsReader.java#L155`) · SimpleTextStoredFieldsReader.java L156 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextStoredFieldsReader.java#L156`)

Rust · stored_fields_reader.rs L96 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L96`) · stored_fields_reader.rs L103 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L103`) · stored_fields_reader.rs L125 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L125`) · stored_fields_reader.rs L126 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L126`) · util.rs L74 (`crates/lucene-codecs/src/simpletext/util.rs#L74`) · util.rs L83 (`crates/lucene-codecs/src/simpletext/util.rs#L83`) · util.rs L338 (`crates/lucene-codecs/src/simpletext/util.rs#L338`)

## W0279-15 · SimpleText binary visitors can consume an accepted value without an extra payload copy

P2 · index_review · pending

Visit one document containing 100 binary fields of 1 MiB each and accept every value with a counting visitor. Rust lends the scratch slice during each callback. Java explicitly allocates and copies each decoded value, an additional 100 MiB of cumulative byte-array payload in this example.

**Limits** · Both scan the escaped text. The advantage depends on synchronous use. A visitor that retains all values must obtain owned storage, and the convenience document method collects fields. No runtime estimate.

**History** · 722d95992 introduced borrowed binary callbacks in the SimpleText stored field implementation. (722d95992)

**Follow-up** · Preserve borrowed visitation for streaming consumers and distinguish those workloads from full document materialization.

Java · SimpleTextStoredFieldsReader.java L167 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextStoredFieldsReader.java#L167`) · SimpleTextStoredFieldsReader.java L174 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextStoredFieldsReader.java#L174`) · SimpleTextStoredFieldsReader.java L175 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextStoredFieldsReader.java#L175`) · SimpleTextStoredFieldsReader.java L176 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextStoredFieldsReader.java#L176`)

Rust · stored_fields_reader.rs L103 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L103`) · stored_fields_reader.rs L122 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L122`) · stored_fields_reader.rs L123 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L123`) · stored_fields_reader.rs L139 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L139`) · stored_fields_reader.rs L157 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L157`) · util.rs L338 (`crates/lucene-codecs/src/simpletext/util.rs#L338`)

## W0280-01 · SimpleText stored fields reject Java hexadecimal floating literals

P2 · primary · pending

A resealed double line containing 0x1p3 is parsed as eight by Java Double.parseDouble grammar. Rust decimal whitelist excludes x and p. The damaged-lines fixture explicitly expects rejection.

**Limits** · Java normal output uses decimal or special tokens. Scope limited to noncanonical files and direct parser callers. Stored-field fetch fails, no scoring impact inferred.

**History** · Original port documents hexadecimal exclusion. No optimization motivation identified. (722d95992)

**Follow-up** · Decide whether compatibility covers all accepted Java spellings or writer output only.

Java · SimpleTextStoredFieldsReader.java L188 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextStoredFieldsReader.java#L188`) · SimpleTextStoredFieldsWriter.java L117 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextStoredFieldsWriter.java#L117`)

Rust · stored_fields_reader.rs L190 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L190`) · stored_fields_reader.rs L219 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L219`) · stored_fields_reader.rs L335 (`crates/lucene-codecs/src/simpletext/stored_fields_reader.rs#L335`)

## W0280-02 · SimpleText transcode holds decoded stored documents alongside the full encoded file

P2 · primary · pending

The loop over maxDoc retains decoded documents until after writing the entire .fld Vec. One million documents with distinct owned 1024-byte binary values require about 1.024 GB of payload and at least as much encoded data concurrently, before headers and escaping. Deleted rows are requested too. Java generic merge feeds a visitor one document at a time.

**Limits** · Transcoding preserves physical IDs unlike a deletion-expunging merge. The comparison concerns buffering. Memory-backed Java output may itself retain bytes. Concurrent searches could experience allocation pressure, no direct ranking change.

**History** · Initial in-memory codec preceded the IndexWriter transcode path. No explicit reason found to keep decoded documents while writing. (722d95992,0ea7a1ac9)

**Follow-up** · Check streaming one source document at a time while preserving original IDs and file order.

Java · StoredFieldsWriter.java L154 (`java/core/src/java/org/apache/lucene/codecs/StoredFieldsWriter.java#L154`) · SimpleTextStoredFieldsWriter.java L59 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextStoredFieldsWriter.java#L59`)

Rust · simpletext_transcode.rs L111 (`crates/lucene-search/src/simpletext_transcode.rs#L111`) · simpletext_transcode.rs L116 (`crates/lucene-search/src/simpletext_transcode.rs#L116`) · simpletext_transcode.rs L118 (`crates/lucene-search/src/simpletext_transcode.rs#L118`) · stored_fields_writer.rs L133 (`crates/lucene-codecs/src/simpletext/stored_fields_writer.rs#L133`)

## W0280-03 · SimpleText term vectors replace Java trees with sorted arrays

P2 · primary · pending

Stable sort then reverse, deduplicate and reverse preserves the last entry for equal keys. Ordered unique terms can benefit from adaptive sorting and contiguous enumeration. Ceiling still takes logarithmic probes.

**Limits** · Unordered input can require temporary sort storage. Many duplicate keys retain all earlier postings until sorting where Java replaces each mapping immediately. Repeated keys are atypical. Limited to vector consumers such as highlighting.

**History** · Original commit targeted byte fidelity. No explicit comparison of map versus sorted vector in history. (e4c7ec1f6)

**Follow-up** · Distinguish already ordered large documents from malformed duplicate-heavy ones.

Java · SimpleTextTermVectorsReader.java L111 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextTermVectorsReader.java#L111`) · SimpleTextTermVectorsReader.java L277 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextTermVectorsReader.java#L277`) · SimpleTextTermVectorsReader.java L352 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextTermVectorsReader.java#L352`)

Rust · term_vectors_reader.rs L145 (`crates/lucene-codecs/src/simpletext/term_vectors_reader.rs#L145`) · term_vectors_reader.rs L167 (`crates/lucene-codecs/src/simpletext/term_vectors_reader.rs#L167`) · term_vectors_reader.rs L258 (`crates/lucene-codecs/src/simpletext/term_vectors_reader.rs#L258`)

## W0280-04 · Term-vector writer accepts missing positions and truncated payload arrays

P2 · primary · pending

For frequency two and positions enabled, Some([1]) errors on the second occurrence but None writes two minus ones. With payloads enabled a short payload list silently becomes absent for the tail. Java pulls each occurrence from the iterator.

**Limits** · Requires inconsistent low-level inputs. Missing per-position payloads can be legitimate. No failure established for well-formed columns or normal indexing.

**History** · Initial writer chose optional arrays with fallback values. No rationale found for treating missing and short position lists differently. (e4c7ec1f6)

**Follow-up** · Check invariant enforcement before this public entry point and distinguish absent payloads from invalid positions.

Java · TermVectorsWriter.java L311 (`java/core/src/java/org/apache/lucene/codecs/TermVectorsWriter.java#L311`) · SimpleTextTermVectorsWriter.java L146 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextTermVectorsWriter.java#L146`)

Rust · term_vectors_writer.rs L177 (`crates/lucene-codecs/src/simpletext/term_vectors_writer.rs#L177`) · term_vectors_writer.rs L210 (`crates/lucene-codecs/src/simpletext/term_vectors_writer.rs#L210`) · term_vectors_writer.rs L217 (`crates/lucene-codecs/src/simpletext/term_vectors_writer.rs#L217`) · tests.rs L231 (`crates/lucene-codecs/src/simpletext/term_vectors_reader/tests.rs#L231`)

## W0281-01 · Single-document chunks allocate fresh arrays despite header pooling

P2 · primary · pending

Every singleton header constructs two nonempty vectors directly. Dropping two such headers can fill an empty worker pool with capacities one and two. A subsequent multi-document read must grow both popped vectors. Java grows reader arrays before branching on chunk size.

**Limits** · Large documents can produce singleton chunks, but decompression may dominate. Multi-document reads benefit from reuse. At most four arrays of 8192 i64s retained per thread, a 256 KiB ceiling excluding active headers and overhead. No scoring effect.

**History** · The commit reports lower allocation on one sorted 100-hit response and timing within noise. No evidence in the message that it isolated singleton-heavy retrieval. (ae3533570)

**Follow-up** · Separate one-document and mixed-chunk fetches in a later allocation comparison.

Java · Lucene90CompressingStoredFieldsReader.java L509 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L509`) · Lucene90CompressingStoredFieldsReader.java L513 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L513`)

Rust · stored_fields.rs L927 (`crates/lucene-codecs/src/stored_fields.rs#L927`) · stored_fields.rs L936 (`crates/lucene-codecs/src/stored_fields.rs#L936`) · stored_fields.rs L938 (`crates/lucene-codecs/src/stored_fields.rs#L938`) · header_pool.rs L23 (`crates/lucene-codecs/src/stored_fields/header_pool.rs#L23`) · header_pool.rs L46 (`crates/lucene-codecs/src/stored_fields/header_pool.rs#L46`)

## W0281-02 · SimpleText hex formatting holds one owned string per input byte

P2 · primary · pending

Rust collects all formatted byte strings, joins them and wraps with brackets. A 32766-byte value implies about 786384 bytes of String descriptors alone at 24 bytes apiece plus individual allocations. Java appends hex fragments to a pre-sized builder.

**Limits** · Java also creates temporary hex strings but does not collect them. Peak working storage here differs from retained complete rows in W0276. Writer and conversion paths only.

**History** · Segment compatibility port introduced the formatting helper. No allocation rationale found. (722d95992)

**Follow-up** · Consider direct formatting into one sized destination and preserve unpadded hex.

Java · BytesRef.java L146 (`java/core/src/java/org/apache/lucene/util/BytesRef.java#L146`) · BytesRef.java L153 (`java/core/src/java/org/apache/lucene/util/BytesRef.java#L153`)

Rust · util.rs L180 (`crates/lucene-codecs/src/simpletext/util.rs#L180`) · util.rs L181 (`crates/lucene-codecs/src/simpletext/util.rs#L181`) · doc_values_writer.rs L629 (`crates/lucene-codecs/src/simpletext/doc_values_writer.rs#L629`)

## W0281-03 · SimpleText checksum generation and checking revisit covered bytes

P2 · primary · pending

After scanning logical lines the integrity helper invokes check_footer which hashes the covered slice. Writing similarly hashes the accumulated output. Java requests the stream checksum. A gigabyte body entails another gigabyte of logical input to Rust CRC after parsing.

**Limits** · This is memory traffic, not necessarily disk reads. Contiguous CRC may outperform incremental updates. Limited to operations performing checksum checks or sealing files.

**History** · Port operates over slices and vectors. No evidence of a measured tradeoff against Java streaming checksums. (a907c09a4,dec2598cf)

**Follow-up** · Distinguish open-time verification from explicit integrity scans.

Java · SimpleTextUtil.java L75 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextUtil.java#L75`) · SimpleTextUtil.java L84 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextUtil.java#L84`) · SimpleTextDocValuesReader.java L943 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextDocValuesReader.java#L943`)

Rust · util.rs L108 (`crates/lucene-codecs/src/simpletext/util.rs#L108`) · util.rs L125 (`crates/lucene-codecs/src/simpletext/util.rs#L125`) · util.rs L163 (`crates/lucene-codecs/src/simpletext/util.rs#L163`) · util.rs L172 (`crates/lucene-codecs/src/simpletext/util.rs#L172`)

## W0281-04 · SimpleText integer tokens reject Java decimal digits outside ASCII

P2 · primary · pending

Java decodes to characters and uses Character.digit. Arabic-Indic one is a decimal digit. Rust evaluates each UTF-8 byte separately and the adjacent fixture explicitly expects rejection of D9 A1.

**Limits** · Only noncanonical text. Standard writers emit ASCII digits. No normal writer interoperability failure established.

**History** · Original tests pin narrower input. No documented performance rationale. (a907c09a4)

**Follow-up** · Decide whether hand-authored SimpleText compatibility includes Java digit spellings.

Java · ArrayUtil.java L91 (`java/core/src/java/org/apache/lucene/util/ArrayUtil.java#L91`) · SimpleTextFieldsReader.java L702 (`java/codecs/src/java/org/apache/lucene/codecs/simpletext/SimpleTextFieldsReader.java#L702`)

Rust · util.rs L263 (`crates/lucene-codecs/src/simpletext/util.rs#L263`) · tests.rs L256 (`crates/lucene-codecs/src/simpletext/tests.rs#L256`)

## W0281-05 · SimpleText impacts fixture exceeds Java iterator guarantees

P2 · primary · pending

The fixture shallow-advances to 200 then advances postings to 115. It also requests impacts before positioning another iterator. Both sequences exceed Java guarantees and could constrain future faithful optimizations.

**Limits** · Rust exposes split accessors and may intentionally support extra behavior. No error inferred on valid search paths.

**History** · Initial postings tests encode these expectations without stating an extension. (a907c09a4)

**Follow-up** · Separate Rust-specific cursor expectations from Java conformance cases.

Java · ImpactsSource.java L35 (`java/core/src/java/org/apache/lucene/index/ImpactsSource.java#L35`) · ImpactsSource.java L44 (`java/core/src/java/org/apache/lucene/index/ImpactsSource.java#L44`)

Rust · tests.rs L467 (`crates/lucene-codecs/src/simpletext/tests.rs#L467`) · tests.rs L471 (`crates/lucene-codecs/src/simpletext/tests.rs#L471`) · tests.rs L480 (`crates/lucene-codecs/src/simpletext/tests.rs#L480`)

## W0281-06 · Stored-fields 32-bit scalar tail fixture pins unsigned widening

P2 · primary · pending

A scalar tail of four FF bytes becomes 4294967295 in Rust but Java assigns signed readInt to long yielding minus one. Java full blocks mask each 32-bit lane. The Rust fixture expects the unsigned scalar value.

**Limits** · Normal field counts and serialized lengths are nonnegative signed ints. Rust relies on nonnegative widening for cumulative offsets. This is a noncanonical input difference, not a demonstrated valid-index issue.

**History** · Original decoder widened unsigned and later coverage commit asserted that behavior. (1493548fd,30be163f0)

**Follow-up** · Retain monotonic offset guarantees while documenting the accepted input domain.

Java · StoredFieldsInts.java L193 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/StoredFieldsInts.java#L193`)

Rust · tests.rs L413 (`crates/lucene-codecs/src/stored_fields/tests.rs#L413`) · tests.rs L417 (`crates/lucene-codecs/src/stored_fields/tests.rs#L417`) · stored_fields.rs L3651 (`crates/lucene-codecs/src/stored_fields.rs#L3651`) · stored_fields.rs L957 (`crates/lucene-codecs/src/stored_fields.rs#L957`)

## W0282-01 · A stored-field chunk cursor can serve the previous reader's document

P2 · cache · pending

Open two valid one-document readers with different string values in field zero. Call ChunkCursor.document on A at doc zero and then on B at doc zero with the same cursor. Since the cached range includes zero, the second call returns A's serialized bytes without consulting B. Java's cached block belongs to the reader. The cursor fixture resets and rereads the same reader, so it cannot detect stale bytes across readers.

**Limits** · Direct public cursor API. Separate cursors or a reset when changing readers avoid it. The writer documents a cursor per source and the built-in merge allocates one per source. No claim that ordinary merges mix documents.

**History** · eb76a889c made the Java block cache an explicit caller-held cursor. The single-reader test moved in 03b6c7c59. (eb76a889c,03b6c7c59)

**Follow-up** · Tie the cursor to a reader or require a stable matching reader identity on cache hits. Check documents with identical IDs and different values across readers.

Java · Lucene90CompressingStoredFieldsReader.java L95 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L95`) · Lucene90CompressingStoredFieldsReader.java L188 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L188`) · Lucene90CompressingStoredFieldsReader.java L468 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L468`) · Lucene90CompressingStoredFieldsReader.java L674 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L674`)

Rust · tests.rs L2320 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2320`) · tests.rs L2350 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2350`) · stored_fields.rs L1695 (`crates/lucene-codecs/src/stored_fields.rs#L1695`) · stored_fields.rs L1707 (`crates/lucene-codecs/src/stored_fields.rs#L1707`) · stored_fields.rs L1712 (`crates/lucene-codecs/src/stored_fields.rs#L1712`) · stored_fields.rs L1725 (`crates/lucene-codecs/src/stored_fields.rs#L1725`) · stored_fields.rs L2760 (`crates/lucene-codecs/src/stored_fields.rs#L2760`) · merge.rs L1626 (`crates/lucene-index/src/merge.rs#L1626`) · merge.rs L1715 (`crates/lucene-index/src/merge.rs#L1715`)

## W0282-02 · Negative stored-field copy bounds can blame a valid document

P2 · cache · pending

Use the test's ten-document compatible reader and pass the range from minus one to five. The public copy method correctly rejects it but constructs DocOutOfRange with the greater endpoint, reporting that doc 5 is outside maxDoc 10. The fixture checks the variant for an excessive upper bound and never exercises this negative lower bound.

**Limits** · Diagnostic defect only on invalid caller input. No data is accepted. Java's routine is private and driven by the merge iterator, so this is a Rust API issue rather than a Java output discrepancy.

**History** · eb76a889c exposed the checked range helper and added its range tests. 03b6c7c59 moved those tests. (eb76a889c,03b6c7c59)

**Follow-up** · Report whichever endpoint failed its bound check. Assert the exact returned ID for negative lower and excessive upper bounds.

Java · Lucene90CompressingStoredFieldsWriter.java L524 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L524`) · Lucene90CompressingStoredFieldsWriter.java L538 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L538`)

Rust · tests.rs L2251 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2251`) · tests.rs L2257 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2257`) · tests.rs L2261 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2261`) · stored_fields.rs L122 (`crates/lucene-codecs/src/stored_fields.rs#L122`) · stored_fields.rs L2770 (`crates/lucene-codecs/src/stored_fields.rs#L2770`) · stored_fields.rs L2805 (`crates/lucene-codecs/src/stored_fields.rs#L2805`) · stored_fields.rs L2806 (`crates/lucene-codecs/src/stored_fields.rs#L2806`)

## W0282-03 · A rejected stored-field chunk can advance the writer's public document count

P2 · cache · pending

The existing test mutates the first chunk count from 1024 to 2048 and requests only the first 1024 documents into an empty writer. The writer emits the rebased header and sets doc_base to 2048 before rejecting the range. No chunk body or index entry is recorded. num_docs now returns 2048 despite the rejection. Java also mutates before throwing in its private merge routine.

**Limits** · Requires malformed input and use of a writer after an error. No transaction or recovery guarantee was found. Aborting and discarding the writer avoids the issue. The test currently checks only the error and no successful publication is claimed.

**History** · eb76a889c exposed bulk copying as a public method and tested the corrupt count. 03b6c7c59 moved the fixture. (eb76a889c,03b6c7c59)

**Follow-up** · Validate bounds before writing the chunk header and advancing doc_base, or document that the writer must be discarded on failure. Verify post-error state if reuse is intended.

Java · Lucene90CompressingStoredFieldsWriter.java L483 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L483`) · Lucene90CompressingStoredFieldsWriter.java L566 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L566`) · Lucene90CompressingStoredFieldsWriter.java L571 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L571`) · Lucene90CompressingStoredFieldsWriter.java L572 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L572`)

Rust · tests.rs L2457 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2457`) · tests.rs L2472 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2472`) · tests.rs L2477 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2477`) · stored_fields.rs L2149 (`crates/lucene-codecs/src/stored_fields.rs#L2149`) · stored_fields.rs L2865 (`crates/lucene-codecs/src/stored_fields.rs#L2865`) · stored_fields.rs L2884 (`crates/lucene-codecs/src/stored_fields.rs#L2884`) · stored_fields.rs L2885 (`crates/lucene-codecs/src/stored_fields.rs#L2885`) · stored_fields.rs L2911 (`crates/lucene-codecs/src/stored_fields.rs#L2911`)

## W0282-04 · The final-field visitor fixture cannot distinguish skipping the value from stopping

P2 · cache · pending

The second visit requests only field zero and verifies a single returned value. The final binary field contains all 64 declared bytes. Replacing the special last-field NO exit with ordinary skip_field would consume that value successfully and give the same assertion result. The comment explicitly says the fixture pins behavior for a truncated final value.

**Limits** · Test coverage only. Current code implements the matching Java shortcut. The first visitor does check STOP callbacks. Later differential tests share the same visit loop, and separate skip tests exercise valid values.

**History** · a09566a8c introduced the visitors and this fixture. 03b6c7c59 moved the tests. (a09566a8c,03b6c7c59)

**Follow-up** · Use an otherwise valid serialized document with the final binary body truncated. Check success on NO for that field and failure on YES.

Java · Lucene90CompressingStoredFieldsReader.java L317 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L317`) · Lucene90CompressingStoredFieldsReader.java L716 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L716`) · Lucene90CompressingStoredFieldsReader.java L720 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L720`)

Rust · tests.rs L1188 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1188`) · tests.rs L1191 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1191`) · tests.rs L1193 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1193`) · tests.rs L1224 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1224`) · stored_fields.rs L1345 (`crates/lucene-codecs/src/stored_fields.rs#L1345`) · stored_fields.rs L1346 (`crates/lucene-codecs/src/stored_fields.rs#L1346`) · stored_fields.rs L3438 (`crates/lucene-codecs/src/stored_fields.rs#L3438`)

## W0282-05 · The stored-field byte-trigger test does not verify when a chunk closes

P2 · cache · pending

Each of the 40 strings has a 10240-byte body plus a short numeric prefix and framing. Seven documents fit below 81920 bytes and eight cross the limit. The expected output has five clean chunks of eight documents. The fixture checks only maxDoc and text values. A writer closing after nine such documents could produce the same values in different chunks.

**Limits** · Test coverage only. The current trigger matches Java. Other tests inspect document-count boundaries, slicing or streamed bytes. These assertions do not check this byte-driven boundary.

**History** · e705169ba added tests for both triggers. 03b6c7c59 moved them. (e705169ba,03b6c7c59)

**Follow-up** · Assert five chunks with bases 0, 8, 16, 24 and 32 and no dirty tail. Check lookups immediately before and after a byte-triggered boundary.

Java · Lucene90StoredFieldsFormat.java L161 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90StoredFieldsFormat.java#L161`) · Lucene90StoredFieldsFormat.java L182 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90StoredFieldsFormat.java#L182`) · Lucene90CompressingStoredFieldsWriter.java L231 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L231`) · Lucene90CompressingStoredFieldsWriter.java L252 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L252`)

Rust · tests.rs L1316 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1316`) · tests.rs L1319 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1319`) · tests.rs L1329 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1329`) · tests.rs L1332 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1332`) · stored_fields.rs L1847 (`crates/lucene-codecs/src/stored_fields.rs#L1847`) · stored_fields.rs L2293 (`crates/lucene-codecs/src/stored_fields.rs#L2293`) · stored_fields.rs L2302 (`crates/lucene-codecs/src/stored_fields.rs#L2302`)

## W0282-06 · Stored-field stream equality does not establish bounded buffering during ordinary chunk writes

P2 · cache · pending

The regular streaming test compares byte-identical buffered and streamed files after finishing and checks a buffered output size above three SPILL_BYTES. Current streaming instead drains completed chunks using STREAM_BYTES of 64 KiB. If the intermediate drain in record_chunk stopped running, finish_streamed would still flush the accumulated bytes and these assertions would accept the same result. The paged test also compares final files only.

**Limits** · Test coverage only. Java emits compressed chunks to its output. The separate Rust high-water check concerns one outsized streamed document and its intra-document spills. No current buffering regression is claimed.

**History** · 90780484f introduced the output comparison. 2c7d57d2b separated the per-stream threshold. 37f8609e2 added paged output and d21bc9b4c exercised oversize streaming. 03b6c7c59 moved the tests. (90780484f,2c7d57d2b,37f8609e2,d21bc9b4c,03b6c7c59)

**Follow-up** · Check spill progress before finish and track the maximum live buffered output across many normal chunks. Allow one complete compressed chunk of overshoot.

Java · Lucene90CompressingStoredFieldsWriter.java L244 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L244`) · Lucene90CompressingStoredFieldsWriter.java L263 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L263`) · Lucene90CompressingStoredFieldsWriter.java L266 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L266`)

Rust · tests.rs L1033 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1033`) · tests.rs L1040 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1040`) · tests.rs L2025 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2025`) · tests.rs L2037 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2037`) · tests.rs L3325 (`crates/lucene-codecs/src/stored_fields/tests.rs#L3325`) · stored_fields.rs L1835 (`crates/lucene-codecs/src/stored_fields.rs#L1835`) · stored_fields.rs L1840 (`crates/lucene-codecs/src/stored_fields.rs#L1840`) · stored_fields.rs L2481 (`crates/lucene-codecs/src/stored_fields.rs#L2481`) · stored_fields.rs L2536 (`crates/lucene-codecs/src/stored_fields.rs#L2536`)

## W0282-07 · Stored-field bulk-copy fixtures can pass after recompressing whole chunks

P2 · cache · pending

The whole-segment test infers that the compressed bodies were copied from the returned documents and sum of chunk counts. A path that decompressed and recompressed each source chunk separately, preserving its boundary and dirty flag, could satisfy every assertion. The partial-range test checks selected documents but does not verify that its one complete middle chunk avoided decoding.

**Limits** · Test coverage only. Direct body copying is implemented. Other tests establish bounds and dirtiness propagation. Even identical encoded bytes from deterministic compression would not prove that no compression ran.

**History** · eb76a889c introduced the bulk and partial copy paths and their fixtures. 03b6c7c59 moved them. (eb76a889c,03b6c7c59)

**Follow-up** · Instrument compressed-body copies and codec calls in tests. Require zero recompression for all complete chunks and restrict document decoding to the partial ends.

Java · Lucene90CompressingStoredFieldsWriter.java L542 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L542`) · Lucene90CompressingStoredFieldsWriter.java L586 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L586`) · Lucene90CompressingStoredFieldsWriter.java L590 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L590`)

Rust · tests.rs L1973 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1973`) · tests.rs L1984 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1984`) · tests.rs L1986 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1986`) · tests.rs L2065 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2065`) · tests.rs L2071 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2071`) · stored_fields.rs L2901 (`crates/lucene-codecs/src/stored_fields.rs#L2901`) · stored_fields.rs L2924 (`crates/lucene-codecs/src/stored_fields.rs#L2924`)

## W0282-08 · The stored-field dirtiness test never isolates the one-percent threshold

P2 · cache · pending

Both readers in the test have every chunk dirty. Moving from one dirty document to 1025 exercises the document threshold but never changes the percentage predicate. Dropping that predicate entirely would pass. Two dirty chunks of 513 documents plus 198 full chunks produce 1026 dirty documents at exactly one percent. Removing one clean chunk raises the fraction above one percent.

**Limits** · Test coverage only. The production predicate matches Java and uses strict greater-than in both limbs. Existing tests establish that dirty counts are accumulated.

**History** · eb76a889c introduced this safety check and the accumulation test. 03b6c7c59 moved the test. (eb76a889c,03b6c7c59)

**Follow-up** · Exercise the 200- and 199-chunk examples and a dirty document count equal to the cap so both strict boundaries are independently observable.

Java · Lucene90CompressingStoredFieldsWriter.java L666 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L666`) · Lucene90CompressingStoredFieldsWriter.java L669 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L669`) · Lucene90CompressingStoredFieldsWriter.java L670 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L670`)

Rust · tests.rs L2197 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2197`) · tests.rs L2204 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2204`) · tests.rs L2212 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2212`) · tests.rs L2218 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2218`) · stored_fields.rs L2269 (`crates/lucene-codecs/src/stored_fields.rs#L2269`) · stored_fields.rs L2270 (`crates/lucene-codecs/src/stored_fields.rs#L2270`)

## W0282-09 · The stored-field single-bit mutation sweep covers two bit positions per byte

P2 · cache · pending

Despite the every-single-bit name, flip_sweep mutates only masks 1 and 128 at each pre-footer byte. Six of eight positions are never selected. For an unchanged 2100-document fixture the random-access stride probes IDs 0, 1021 and 2042. Neither 1024 nor 2048, the starts of the later two chunks, is selected. The .fdm and .fdx rejection floors apply to this sampled set.

**Limits** · Test coverage only. The cursor still visits all IDs up to the reader's declared maxDoc when open succeeds, and a mutation can change that count. Restored checksums intentionally exclude ordinary CRC rejection. This is not evidence of an actual decoder failure.

**History** · eb76a889c added the two-mask mutation helper and aggregate floors. 03b6c7c59 moved them. (eb76a889c,03b6c7c59)

**Follow-up** · Describe the sweep as sampled or cover all eight single-bit masks. Select random-access probes from known chunk boundaries, including their adjacent documents.

Java · Lucene90CompressingStoredFieldsReader.java L673 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L673`) · Lucene90CompressingStoredFieldsReader.java L828 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L828`)

Rust · tests.rs L2790 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2790`) · tests.rs L2798 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2798`) · tests.rs L2813 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2813`) · tests.rs L2814 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2814`) · tests.rs L2825 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2825`) · tests.rs L2832 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2832`) · tests.rs L2834 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2834`) · tests.rs L2842 (`crates/lucene-codecs/src/stored_fields/tests.rs#L2842`)

## W0282-10 · Stored-field NaN round trips do not test canonical output bits

P2 · cache · pending

Both tests feed the default NaN constant and require only is_nan on read. Removing explicit canonicalization from the writer would leave these checks satisfied. Noncanonical payloads and negative NaNs can otherwise emit different data bytes or take the negative-value branch while still decoding as NaN. Java uses floatToIntBits and doubleToLongBits for the outputs.

**Limits** · Test coverage only. Rust currently canonicalizes both widths. Signed-zero and finite branch size checks are separate and remain valuable.

**History** · eb76a889c added the compact encoders and these round trips. 03b6c7c59 moved them. (eb76a889c,03b6c7c59)

**Follow-up** · Use explicit noncanonical bit patterns of both signs and compare encoded bytes with Java canonical NaN encodings.

Java · Lucene90CompressingStoredFieldsWriter.java L363 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L363`) · Lucene90CompressingStoredFieldsWriter.java L398 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L398`)

Rust · tests.rs L1611 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1611`) · tests.rs L1613 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1613`) · tests.rs L1614 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1614`) · tests.rs L1664 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1664`) · tests.rs L1665 (`crates/lucene-codecs/src/stored_fields/tests.rs#L1665`) · stored_fields.rs L3249 (`crates/lucene-codecs/src/stored_fields.rs#L3249`) · stored_fields.rs L3276 (`crates/lucene-codecs/src/stored_fields.rs#L3276`)

## W0283-01 · Spaced fetches in one chunk repeatedly rebuild the full stored-field header

P1 · conjunction · pending

Start on a fresh thread and alternate SegmentReader.stored_document between documents 0 and 4095 for 100000 requests in one BestCompression chunk with 4096 documents each holding one small integer. The gap exceeds eight so no run cache is installed. Every visit fills both count and length arrays, checks their consistency and computes offsets. That is 819200000 logical array entries populated and 409600000 prefix additions. Java checks state.contains and loads both arrays once on a reused reader.

**Limits** · This is repeated header work even for constant arrays. Both readers still decompress the requested data. Nearby document runs and a previously populated chunk can bypass this path. EX618 addresses the index search rather than the two header columns.

**History** · 411701a26 cached decompressed chunks for nearby hits. ae3533570 pooled the array allocations without retaining the decoded state across random visits. (411701a26,ae3533570)

**Follow-up** · Keep the last validated header and its compressed start on the thread, keyed by segment identity and chunk bounds. Share it with random fetches independently of the plaintext cache.

Java · Lucene90StoredFieldsFormat.java L162 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90StoredFieldsFormat.java#L162`) · Lucene90CompressingStoredFieldsReader.java L491 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L491`) · Lucene90CompressingStoredFieldsReader.java L517 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L517`) · Lucene90CompressingStoredFieldsReader.java L521 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L521`) · Lucene90CompressingStoredFieldsReader.java L673 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L673`)

Rust · directory_reader.rs L1636 (`crates/lucene-search/src/directory_reader.rs#L1636`) · directory_reader.rs L1668 (`crates/lucene-search/src/directory_reader.rs#L1668`) · directory_reader.rs L1689 (`crates/lucene-search/src/directory_reader.rs#L1689`) · directory_reader.rs L1704 (`crates/lucene-search/src/directory_reader.rs#L1704`) · directory_reader.rs L1717 (`crates/lucene-search/src/directory_reader.rs#L1717`) · stored_files.rs L95 (`crates/lucene-search/src/directory_reader/stored_files.rs#L95`) · stored_fields.rs L802 (`crates/lucene-codecs/src/stored_fields.rs#L802`) · stored_fields.rs L844 (`crates/lucene-codecs/src/stored_fields.rs#L844`) · stored_fields.rs L938 (`crates/lucene-codecs/src/stored_fields.rs#L938`) · stored_fields.rs L948 (`crates/lucene-codecs/src/stored_fields.rs#L948`) · stored_fields.rs L952 (`crates/lucene-codecs/src/stored_fields.rs#L952`) · stored_fields.rs L966 (`crates/lucene-codecs/src/stored_fields.rs#L966`) · stored_fields.rs L3570 (`crates/lucene-codecs/src/stored_fields.rs#L3570`)

## W0283-02 · Nearby stored-field hits can reuse a single fully decoded chunk

P2 · conjunction · pending

Read documents 0 through 4095 in sequence from one new BestCompression segment on one thread, each with one small stored integer. The first visit decodes a document, the second loads the whole small chunk, and the remaining 4094 visits slice that plaintext. Java's non-merge reader reuses the header but invokes the decompressor separately on every nonempty document.

**Limits** · Positive case for a dense fetch. Two nearby hits alone may pay for an unwanted full chunk. The cached route excludes sliced chunks and chunks above one MiB. No timing claim or comparison to a Java merge instance.

**History** · 411701a26 explicitly introduced reuse for nearby ascending and descending visits. (411701a26)

**Follow-up** · Keep the sequential path while evaluating the threshold independently for sparse fetches.

Java · Lucene90CompressingStoredFieldsReader.java L577 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L577`) · Lucene90CompressingStoredFieldsReader.java L645 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L645`) · Lucene90CompressingStoredFieldsReader.java L673 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L673`)

Rust · directory_reader.rs L1689 (`crates/lucene-search/src/directory_reader.rs#L1689`) · directory_reader.rs L1694 (`crates/lucene-search/src/directory_reader.rs#L1694`) · directory_reader.rs L1704 (`crates/lucene-search/src/directory_reader.rs#L1704`) · directory_reader.rs L1708 (`crates/lucene-search/src/directory_reader.rs#L1708`) · directory_reader.rs L1712 (`crates/lucene-search/src/directory_reader.rs#L1712`) · stored_files.rs L95 (`crates/lucene-search/src/directory_reader/stored_files.rs#L95`) · stored_fields.rs L1186 (`crates/lucene-codecs/src/stored_fields.rs#L1186`) · stored_fields.rs L1199 (`crates/lucene-codecs/src/stored_fields.rs#L1199`) · stored_fields.rs L1674 (`crates/lucene-codecs/src/stored_fields.rs#L1674`)

## W0283-03 · A wide stored-field selection scans the requested numbers for each occurrence

P2 · conjunction · pending

Use DocumentVisitor.for_fields with 10000 distinct field numbers from a second document and visit a first document containing 10000 stored integers with disjoint numbers. Each decision searches the entire copied list. That covers 100000000 integer elements before returning an empty document. Java's varargs visitor builds a HashSet once and does 10000 expected constant-time membership probes.

**Limits** · Positions in the list affect early hits. Small selectors can benefit from contiguous storage. The count is logical elements, independent of compiler vectorization. This is separate from parallel field metadata resolution in EX337.

**History** · a09566a8c introduced the visitor. 3c1e963cc moved the implementation to its own module with linear membership retained. No rationale for wide selections was located. (a09566a8c,3c1e963cc)

**Follow-up** · Keep a short list for tiny selections and switch to a set or sorted membership structure above a measured threshold.

Java · DocumentStoredFieldVisitor.java L47 (`java/core/src/java/org/apache/lucene/document/DocumentStoredFieldVisitor.java#L47`) · DocumentStoredFieldVisitor.java L52 (`java/core/src/java/org/apache/lucene/document/DocumentStoredFieldVisitor.java#L52`) · DocumentStoredFieldVisitor.java L98 (`java/core/src/java/org/apache/lucene/document/DocumentStoredFieldVisitor.java#L98`) · Lucene90CompressingStoredFieldsReader.java L711 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L711`)

Rust · directory_reader.rs L1656 (`crates/lucene-search/src/directory_reader.rs#L1656`) · stored_fields.rs L1342 (`crates/lucene-codecs/src/stored_fields.rs#L1342`) · visitor.rs L121 (`crates/lucene-codecs/src/stored_fields/visitor.rs#L121`) · visitor.rs L147 (`crates/lucene-codecs/src/stored_fields/visitor.rs#L147`) · visitor.rs L154 (`crates/lucene-codecs/src/stored_fields/visitor.rs#L154`)

## W0283-04 · A requested large binary stored field lives twice during document collection

P1 · conjunction · pending

Fetch a single BestSpeed document containing a 100 MiB binary value through SegmentReader.stored_document. The sliced input assembles the whole binary in its buffer, then DocumentVisitor copies it into another Vec. Both 104857600-byte payloads coexist during that callback. Java fills the final byte array from a slice buffer and wraps the same array in StoredField.

**Limits** · At least 200 MiB of plaintext across the two Rust buffers, excluding compressed input and scratch. Applies to a requested binary field with the standard collecting visitor. Skipping and deferring can avoid this, and an inspecting callback need not copy its borrowed slice.

**History** · 50fc90b8d introduced unit-at-a-time decompression to avoid decoding skipped values. It retained the collecting visitor's copy from borrowed input. (a09566a8c,50fc90b8d)

**Follow-up** · Allow binary input to fill the destination directly or transfer an owned complete buffer when it represents exactly one value.

Java · Lucene90CompressingStoredFieldsReader.java L295 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L295`) · Lucene90CompressingStoredFieldsReader.java L591 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L591`) · Lucene90CompressingStoredFieldsReader.java L620 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L620`) · StoredFieldVisitor.java L50 (`java/core/src/java/org/apache/lucene/index/StoredFieldVisitor.java#L50`) · DocumentStoredFieldVisitor.java L62 (`java/core/src/java/org/apache/lucene/document/DocumentStoredFieldVisitor.java#L62`) · StoredField.java L75 (`java/core/src/java/org/apache/lucene/document/StoredField.java#L75`) · Field.java L183 (`java/core/src/java/org/apache/lucene/document/Field.java#L183`)

Rust · directory_reader.rs L1636 (`crates/lucene-search/src/directory_reader.rs#L1636`) · directory_reader.rs L1717 (`crates/lucene-search/src/directory_reader.rs#L1717`) · stored_fields.rs L801 (`crates/lucene-codecs/src/stored_fields.rs#L801`) · stored_fields.rs L838 (`crates/lucene-codecs/src/stored_fields.rs#L838`) · stored_fields.rs L1468 (`crates/lucene-codecs/src/stored_fields.rs#L1468`) · stored_fields.rs L1486 (`crates/lucene-codecs/src/stored_fields.rs#L1486`) · stored_fields.rs L1525 (`crates/lucene-codecs/src/stored_fields.rs#L1525`) · stored_fields.rs L3393 (`crates/lucene-codecs/src/stored_fields.rs#L3393`) · visitor.rs L164 (`crates/lucene-codecs/src/stored_fields/visitor.rs#L164`)

## W0283-05 · A streaming binary visitor still requires a full contiguous value in Rust

P2 · conjunction · pending

Compute a rolling byte sum from a requested 100 MiB binary on one sliced document. Java can override binaryField with StoredFieldDataInput and consume the field in 8192-byte reads using one scratch array plus the decompression slice. In Rust even a consumer retaining only the sum receives one complete borrowed slice, so the decoder first holds 104857600 value bytes.

**Limits** · Separate from the extra owned copy in DocumentVisitor. The native deferral callback reports type and size but cannot consume the contents in pieces. Both implementations must read all requested bytes.

**History** · 50fc90b8d added deferred values for a fetch that may later need them. 3c1e963cc retained the slice callback contract. (50fc90b8d,3c1e963cc)

**Follow-up** · Offer a length-bounded binary reader callback, with the existing borrowed callback as an adapter for small values.

Java · StoredFieldVisitor.java L42 (`java/core/src/java/org/apache/lucene/index/StoredFieldVisitor.java#L42`) · StoredFieldVisitor.java L50 (`java/core/src/java/org/apache/lucene/index/StoredFieldVisitor.java#L50`) · Lucene90CompressingStoredFieldsReader.java L293 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L293`) · Lucene90CompressingStoredFieldsReader.java L600 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L600`) · Lucene90CompressingStoredFieldsReader.java L620 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L620`)

Rust · visitor.rs L52 (`crates/lucene-codecs/src/stored_fields/visitor.rs#L52`) · visitor.rs L86 (`crates/lucene-codecs/src/stored_fields/visitor.rs#L86`) · stored_fields.rs L838 (`crates/lucene-codecs/src/stored_fields.rs#L838`) · stored_fields.rs L1468 (`crates/lucene-codecs/src/stored_fields.rs#L1468`) · stored_fields.rs L1525 (`crates/lucene-codecs/src/stored_fields.rs#L1525`) · stored_fields.rs L3386 (`crates/lucene-codecs/src/stored_fields.rs#L3386`) · stored_fields.rs L3399 (`crates/lucene-codecs/src/stored_fields.rs#L3399`)

## W0283-06 · Skipping an unrequested binary can bypass whole compressed slices

P2 · conjunction · pending

Visit a BestSpeed document with field zero containing 100 MiB of binary followed by field one containing a small integer. Select only the integer. The binary payload alone equals 1280 units of 81920 bytes. Including framing puts the integer in unit 1281. Rust decodes the first and last units and walks 1279 complete intervening units by their compressed lengths. Java's skipBytes loops through fillBuffer, decompressing intervening units.

**Limits** · Positive case for the sliced visitor and preset LZ4. Unit headers still have to be read. A skipped final field permits both implementations to stop immediately. Whole-document materialization bypasses the selective benefit.

**History** · 50fc90b8d explicitly targeted selective fetches of large stored documents through length-based skipping. (50fc90b8d)

**Follow-up** · Preserve zero-length unit skipping and check the number of inflated units on a mixed-field fixture when tests are authorized.

Java · Lucene90StoredFieldsFormat.java L182 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90StoredFieldsFormat.java#L182`) · Lucene90CompressingStoredFieldsReader.java L317 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L317`) · Lucene90CompressingStoredFieldsReader.java L600 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L600`) · Lucene90CompressingStoredFieldsReader.java L633 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L633`)

Rust · stored_fields.rs L1346 (`crates/lucene-codecs/src/stored_fields.rs#L1346`) · stored_fields.rs L1477 (`crates/lucene-codecs/src/stored_fields.rs#L1477`) · stored_fields.rs L1486 (`crates/lucene-codecs/src/stored_fields.rs#L1486`) · stored_fields.rs L1535 (`crates/lucene-codecs/src/stored_fields.rs#L1535`) · stored_fields.rs L1546 (`crates/lucene-codecs/src/stored_fields.rs#L1546`) · stored_fields.rs L3439 (`crates/lucene-codecs/src/stored_fields.rs#L3439`) · compression.rs L735 (`crates/lucene-codecs/src/compression.rs#L735`) · compression.rs L755 (`crates/lucene-codecs/src/compression.rs#L755`) · compression.rs L770 (`crates/lucene-codecs/src/compression.rs#L770`)

## W0283-07 · Batch stored-field range lookup reserves one range per requested document

P2 · conjunction · pending

Call chunk_ranges with ten million ascending document IDs in a BestSpeed segment packed 1024 tiny one-integer documents per chunk except the final chunk. Only 9766 ranges are returned, but the retained result has capacity for ten million two-word ranges, at least 160000000 bytes of reservation on a 64-bit target. Java's per-document prefetch keeps a sixteen-entry ring and streams requests.

**Limits** · Reservation excludes the caller's ID array and does not imply resident pages. The direct batch method is public. Its use inside codec prefetch depends on backend eligibility. Interleaved chunk requests can actually need one entry per document under the adjacency contract.

**History** · 08765a319 added prefetch hints. 9d58af5b8 exposed whole-chunk byte ranges for cold stored fields and reserved the upper bound before collapsing duplicates. (08765a319,9d58af5b8)

**Follow-up** · Start with a small or chunk-count-based estimate, allow growth for interleaved requests and stream ranges to prefetch consumers that do not need to retain them.

Java · Lucene90CompressingStoredFieldsReader.java L82 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L82`) · Lucene90CompressingStoredFieldsReader.java L657 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L657`) · Lucene90CompressingStoredFieldsReader.java L670 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L670`) · Lucene90StoredFieldsFormat.java L160 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90StoredFieldsFormat.java#L160`)

Rust · stored_fields.rs L704 (`crates/lucene-codecs/src/stored_fields.rs#L704`) · stored_fields.rs L709 (`crates/lucene-codecs/src/stored_fields.rs#L709`) · stored_fields.rs L729 (`crates/lucene-codecs/src/stored_fields.rs#L729`) · stored_fields.rs L730 (`crates/lucene-codecs/src/stored_fields.rs#L730`) · stored_fields.rs L733 (`crates/lucene-codecs/src/stored_fields.rs#L733`) · stored_fields.rs L746 (`crates/lucene-codecs/src/stored_fields.rs#L746`)

## W0283-08 · The standalone stored-field integrity check omits the index checksum

P2 · conjunction · pending

Flip only the low bit of the final checksum byte in the fdx of an otherwise intact one-document stored-field triplet. Rust open verifies the shape and the high half of the stored CRC value, which still pass. The public codec reader's check_integrity recomputes only the fdt checksum, so it reports success. Java checks both files in the corresponding method.

**Limits** · Malformed input and standalone codec route only. SegmentReader.check_integrity explicitly adds both files and catches this example. The checksum-only change leaves ordinary lookup results unchanged.

**History** · 1493548fd kept open inexpensive. eb76a889c added a full data-file check to protect verbatim bulk merge. The comment specifically describes the data file. (1493548fd,eb76a889c)

**Follow-up** · Have the explicit codec integrity check recompute the fdx checksum too, while retaining the cheap open path.

Java · Lucene90CompressingStoredFieldsReader.java L828 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L828`) · FieldsIndexReader.java L77 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/FieldsIndexReader.java#L77`) · FieldsIndexReader.java L159 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/FieldsIndexReader.java#L159`)

Rust · stored_fields.rs L534 (`crates/lucene-codecs/src/stored_fields.rs#L534`) · stored_fields.rs L543 (`crates/lucene-codecs/src/stored_fields.rs#L543`) · stored_fields.rs L1248 (`crates/lucene-codecs/src/stored_fields.rs#L1248`) · stored_fields.rs L1262 (`crates/lucene-codecs/src/stored_fields.rs#L1262`) · codec_util.rs L430 (`crates/lucene-store/src/codec_util.rs#L430`) · codec_util.rs L452 (`crates/lucene-store/src/codec_util.rs#L452`) · directory_reader.rs L1543 (`crates/lucene-search/src/directory_reader.rs#L1543`) · directory_reader.rs L1564 (`crates/lucene-search/src/directory_reader.rs#L1564`)

## W0283-09 · Invalid stored-field index slices can pass reader construction

P2 · conjunction · pending

Take a valid nonempty stored-field triplet, set the metadata docsStartPointer one byte above docsEndPointer and regenerate the fdm checksum. The metadata load retains both raw offsets. Rust open succeeds, while a valid document's chunk_range later fails at the slice. Java constructs both random-access slices immediately and ByteBuffersDirectory rejects the negative length.

**Limits** · Corrupt metadata only. The Rust access is bounds checked and a later error remains visible. This concerns when inconsistency is detected, independently of checking the fdx CRC.

**History** · 1493548fd introduced the borrowed-file reader with offsets resolved at use. No rationale for accepting a reversed range on open was located. (1493548fd)

**Follow-up** · Check both monotonic data regions for ordered in-file bounds once during open.

Java · FieldsIndexReader.java L62 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/FieldsIndexReader.java#L62`) · FieldsIndexReader.java L84 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/FieldsIndexReader.java#L84`) · ByteBuffersIndexInput.java L64 (`java/core/src/java/org/apache/lucene/store/ByteBuffersIndexInput.java#L64`) · ByteBuffersIndexInput.java L89 (`java/core/src/java/org/apache/lucene/store/ByteBuffersIndexInput.java#L89`) · ByteBuffersDataInput.java L406 (`java/core/src/java/org/apache/lucene/store/ByteBuffersDataInput.java#L406`)

Rust · stored_fields.rs L494 (`crates/lucene-codecs/src/stored_fields.rs#L494`) · stored_fields.rs L496 (`crates/lucene-codecs/src/stored_fields.rs#L496`) · stored_fields.rs L532 (`crates/lucene-codecs/src/stored_fields.rs#L532`) · stored_fields.rs L543 (`crates/lucene-codecs/src/stored_fields.rs#L543`) · stored_fields.rs L673 (`crates/lucene-codecs/src/stored_fields.rs#L673`) · stored_fields.rs L750 (`crates/lucene-codecs/src/stored_fields.rs#L750`)

## W0283-10 · A contradictory stored-fields mode can be ignored at fetch time

P2 · conjunction · pending

In a stock noncompound segment with FastData, change the segment mode attribute to BEST_COMPRESSION while preserving file identity and valid checksums. Rust stores the suffix and detects the mode from the data header itself. The header is checked against that detected name, so fetching still yields the original values. Java selects HighData from the attribute and rejects the FastData header.

**Limits** · Inconsistent segment metadata only. Normal producer output agrees. Standalone codec open receives no attributes, so the comparison applies to the reader integration. Compressing test formats and Rust-specific Zstd should keep their own dispatch.

**History** · 96cad4210 introduced a second compression mode, fbe0f2264 expanded recognized formats and 3c1e963cc moved the reader glue. No explicit stock-mode cross-check was found. (96cad4210,fbe0f2264,3c1e963cc)

**Follow-up** · At the segment integration boundary, verify the expected header for stock modes when reading a standard Java-format segment.

Java · Lucene90StoredFieldsFormat.java L131 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90StoredFieldsFormat.java#L131`) · Lucene90StoredFieldsFormat.java L157 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90StoredFieldsFormat.java#L157`) · Lucene90CompressingStoredFieldsReader.java L166 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L166`)

Rust · open_segment.rs L374 (`crates/lucene-search/src/directory_reader/open_segment.rs#L374`) · open_segment.rs L388 (`crates/lucene-search/src/directory_reader/open_segment.rs#L388`) · stored_files.rs L186 (`crates/lucene-search/src/directory_reader/stored_files.rs#L186`) · stored_fields.rs L391 (`crates/lucene-codecs/src/stored_fields.rs#L391`) · stored_fields.rs L398 (`crates/lucene-codecs/src/stored_fields.rs#L398`) · stored_fields.rs L437 (`crates/lucene-codecs/src/stored_fields.rs#L437`)

## W0283-11 · A stored field absent from FieldInfos can reach the collecting visitor

P2 · conjunction · pending

Use an otherwise valid segment with a single declared field number zero, no hidden fields and a well-framed stored document containing a small integer tagged with field number one. The binary SegmentReader.stored_document route asks the number-based visitor directly. The collecting visitor accepts and returns the unknown field. Java resolves the number first and throws CorruptIndexException before invoking the visitor.

**Limits** · Only inconsistent stored data and schema. A standalone number-only parser cannot validate a schema it never received. Name-based adapters may handle the result differently. No normal indexing route producing the mismatch is assumed.

**History** · a09566a8c introduced the numeric visitor and 3c1e963cc separated the visitor and segment storage modules. No additional schema resolution was found on the ordinary collecting route. (a09566a8c,3c1e963cc)

**Follow-up** · Validate numbers at the segment boundary with a constant-time field lookup before dispatch, leaving the low-level parser available when no schema exists.

Java · Lucene90CompressingStoredFieldsReader.java L695 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L695`) · Lucene90CompressingStoredFieldsReader.java L702 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L702`) · Lucene90CompressingStoredFieldsReader.java L711 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L711`)

Rust · directory_reader.rs L1636 (`crates/lucene-search/src/directory_reader.rs#L1636`) · directory_reader.rs L1668 (`crates/lucene-search/src/directory_reader.rs#L1668`) · directory_reader.rs L1717 (`crates/lucene-search/src/directory_reader.rs#L1717`) · stored_fields.rs L1336 (`crates/lucene-codecs/src/stored_fields.rs#L1336`) · stored_fields.rs L1342 (`crates/lucene-codecs/src/stored_fields.rs#L1342`) · visitor.rs L138 (`crates/lucene-codecs/src/stored_fields/visitor.rs#L138`) · visitor.rs L153 (`crates/lucene-codecs/src/stored_fields/visitor.rs#L153`) · visitor.rs L169 (`crates/lucene-codecs/src/stored_fields/visitor.rs#L169`)

## W0283-12 · The oversized length error fixture switches to a contiguous reader for the failing case

P2 · conjunction · pending

The valid half skips a 200000-byte binary through a paged reader. The malformed half supplies a standalone contiguous byte slice claiming 262143 binary bytes with only ten available and uses DocumentVisitor.all. It checks the common length error, but the error case never invokes the sliced reader or a selective No decision.

**Limits** · Test intent only. A common length guard still provides useful coverage. A regression in sliced remaining-length tracking could pass this specific error assertion.

**History** · 50fc90b8d introduced lazy large-value reading. 03b6c7c59 moved the fixture without changing the two distinct reader paths. (50fc90b8d,03b6c7c59)

**Follow-up** · Construct the invalid value in an actual sliced document and exercise both selecting and skipping visitors.

Java · Lucene90CompressingStoredFieldsReader.java L591 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L591`) · Lucene90CompressingStoredFieldsReader.java L632 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L632`) · Lucene90CompressingStoredFieldsReader.java L695 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L695`)

Rust · tests.rs L3064 (`crates/lucene-codecs/src/stored_fields/tests.rs#L3064`) · tests.rs L3093 (`crates/lucene-codecs/src/stored_fields/tests.rs#L3093`) · tests.rs L3097 (`crates/lucene-codecs/src/stored_fields/tests.rs#L3097`) · tests.rs L3102 (`crates/lucene-codecs/src/stored_fields/tests.rs#L3102`) · stored_fields.rs L838 (`crates/lucene-codecs/src/stored_fields.rs#L838`) · stored_fields.rs L1306 (`crates/lucene-codecs/src/stored_fields.rs#L1306`) · stored_fields.rs L1535 (`crates/lucene-codecs/src/stored_fields.rs#L1535`) · stored_fields.rs L3418 (`crates/lucene-codecs/src/stored_fields.rs#L3418`)

## W0283-13 · Exact slice boundary fixtures overlook the larger text length prefix

P2 · conjunction · pending

The helper subtracts the serialized overhead of an empty ASCII string with a one-byte length prefix. Each intended large boundary in the three modes uses a three-byte length prefix, with all other fields unchanged. The requested two-slice size becomes two slices plus two bytes and the requested four-slice size minus one becomes four slices plus one. Buffered and streamed outputs are compared on those shifted inputs.

**Limits** · Test-only precision. A genuine exact multiple with no short final slice is not established by the labeled cases. The byte-equivalence and buffer-capacity assertions remain useful for the actual sizes.

**History** · d21bc9b4c introduced slice-by-slice output at twice the target size with a buffered comparison. 03b6c7c59 moved the fixture. (d21bc9b4c,03b6c7c59)

**Follow-up** · Solve for the actual encoded text length and assert serialized_doc_len equals each requested target before the path comparison.

Java · Lucene90CompressingStoredFieldsWriter.java L252 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L252`) · Lucene90CompressingStoredFieldsWriter.java L260 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L260`) · Lucene90CompressingStoredFieldsWriter.java L263 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L263`)

Rust · tests.rs L3107 (`crates/lucene-codecs/src/stored_fields/tests.rs#L3107`) · tests.rs L3161 (`crates/lucene-codecs/src/stored_fields/tests.rs#L3161`) · tests.rs L3198 (`crates/lucene-codecs/src/stored_fields/tests.rs#L3198`) · tests.rs L3199 (`crates/lucene-codecs/src/stored_fields/tests.rs#L3199`) · tests.rs L3200 (`crates/lucene-codecs/src/stored_fields/tests.rs#L3200`) · stored_fields.rs L293 (`crates/lucene-codecs/src/stored_fields.rs#L293`) · stored_fields.rs L3160 (`crates/lucene-codecs/src/stored_fields.rs#L3160`) · stored_fields.rs L3175 (`crates/lucene-codecs/src/stored_fields.rs#L3175`)

## W0284-01 · A single oversized stored document can produce a negative length on readback

P1 · index_review · pending

On a 64-bit process with enough memory, start an empty direct BestSpeed writer and add one document containing four zero-filled 512 MiB binary values, using field numbers zero through three. Each tag is one byte and each length is five. The total is 2147483672. Streaming declines the document because its length exceeds i32. The fallback encodes the entire document and narrows the length to minus 2147483624 in the singleton header. The Rust reader rejects this negative value. Java checks the buffered size with Math.toIntExact before flushing.

**Limits** · An extreme direct codec input beyond a signed length, with individually representable values. The example assumes allocations and compression succeed. No high-level admission guarantee. The important difference is silent output of unreadable bytes instead of an early size error.

**History** · d21bc9b4c introduced the bounded streaming path. The pre-existing buffered path still narrows the length as part of the chunk header. No justification was found for continuing after this range check fails. (eb76a889c,d21bc9b4c,37f8609e2)

**Follow-up** · Check representability before falling back or mutating the writer and also enforce the aggregate chunk limit.

Java · Lucene90CompressingStoredFieldsWriter.java L195 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L195`) · Lucene90CompressingStoredFieldsWriter.java L203 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L203`) · Lucene90CompressingStoredFieldsWriter.java L308 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L308`) · Lucene90CompressingStoredFieldsReader.java L573 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L573`)

Rust · stored_fields.rs L2565 (`crates/lucene-codecs/src/stored_fields.rs#L2565`) · stored_fields.rs L2572 (`crates/lucene-codecs/src/stored_fields.rs#L2572`) · stored_fields.rs L2576 (`crates/lucene-codecs/src/stored_fields.rs#L2576`) · stored_fields.rs L2601 (`crates/lucene-codecs/src/stored_fields.rs#L2601`) · stored_fields.rs L2030 (`crates/lucene-codecs/src/stored_fields.rs#L2030`) · stored_fields.rs L3220 (`crates/lucene-codecs/src/stored_fields.rs#L3220`) · data_output.rs L323 (`crates/lucene-store/src/data_output.rs#L323`) · stored_fields.rs L929 (`crates/lucene-codecs/src/stored_fields.rs#L929`) · stored_fields.rs L930 (`crates/lucene-codecs/src/stored_fields.rs#L930`)

## W0284-02 · The stored field visitor can receive an unknown field number from malformed data

P2 · index_review · pending

With a schema containing only field zero, change the stored tag from zero to eight for a one-byte string x. Serialized bytes 08 01 78 and field count one describe a string for absent field one. The Rust raw parser shifts the tag and an all-fields visitor accepts the numeric identifier. Java’s schema-bound reader resolves FieldInfos and rejects the unknown field before asking the visitor.

**Limits** · The raw Rust codec intentionally takes no schema. A higher-level consumer can add validation. This is a difference in validation boundaries for malformed input and does not establish a search result error.

**History** · The port’s shared visitor loop passes numeric identifiers. 3c1e963cc separated visitor code into its own module without changing this contract. (eb76a889c,50fc90b8d,3c1e963cc)

**Follow-up** · Check field membership at a boundary with FieldInfos available and cover acceptance and rejection paths separately.

Java · Lucene90CompressingStoredFieldsReader.java L700 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L700`) · Lucene90CompressingStoredFieldsReader.java L702 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L702`) · Lucene90CompressingStoredFieldsReader.java L704 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L704`) · Lucene90CompressingStoredFieldsReader.java L711 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L711`)

Rust · stored_fields.rs L101 (`crates/lucene-codecs/src/stored_fields.rs#L101`) · stored_fields.rs L107 (`crates/lucene-codecs/src/stored_fields.rs#L107`) · stored_fields.rs L1330 (`crates/lucene-codecs/src/stored_fields.rs#L1330`) · stored_fields.rs L1336 (`crates/lucene-codecs/src/stored_fields.rs#L1336`) · stored_fields.rs L1342 (`crates/lucene-codecs/src/stored_fields.rs#L1342`) · stored_fields.rs L1571 (`crates/lucene-codecs/src/stored_fields.rs#L1571`) · stored_fields.rs L1584 (`crates/lucene-codecs/src/stored_fields.rs#L1584`) · visitor.rs L153 (`crates/lucene-codecs/src/stored_fields/visitor.rs#L153`) · visitor.rs L160 (`crates/lucene-codecs/src/stored_fields/visitor.rs#L160`)

## W0284-03 · A field header at a slice boundary can inflate a rejected field’s next unit

P2 · index_review · pending

Use a single BestSpeed document with binary field zero of 81915 bytes and binary field one of 81920 bytes. The first tag plus three-byte length and value occupy 81919 bytes. The second tag is the last byte of the first 81920-byte unit and the total qualifies as sliced. Accept the first field and decline the last. The Rust 16-byte window asks for the next unit before testing the last tag. Java can read the one-byte tag from the current unit and return without another refill.

**Limits** · One additional full 81920-byte unit in this layout, with no wrong value. This requires the boundary alignment and enough remaining document data. It is separate from skipping the interior of an unwanted earlier field.

**History** · 50fc90b8d introduced the bounded-window visitor to reuse existing scalar decoders and skip unrequested data. This edge is a cost of lookahead. (50fc90b8d)

**Follow-up** · Try decoding a header within the available suffix first and fall back to refill only on an incomplete scalar.

Java · Lucene90CompressingStoredFieldsReader.java L611 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L611`) · Lucene90CompressingStoredFieldsReader.java L616 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L616`) · Lucene90CompressingStoredFieldsReader.java L700 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L700`) · Lucene90CompressingStoredFieldsReader.java L716 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L716`) · Lucene90CompressingStoredFieldsReader.java L718 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L718`) · Lucene90StoredFieldsFormat.java L182 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90StoredFieldsFormat.java#L182`)

Rust · stored_fields.rs L1330 (`crates/lucene-codecs/src/stored_fields.rs#L1330`) · stored_fields.rs L1345 (`crates/lucene-codecs/src/stored_fields.rs#L1345`) · stored_fields.rs L1369 (`crates/lucene-codecs/src/stored_fields.rs#L1369`) · stored_fields.rs L1462 (`crates/lucene-codecs/src/stored_fields.rs#L1462`) · stored_fields.rs L1480 (`crates/lucene-codecs/src/stored_fields.rs#L1480`) · stored_fields.rs L1486 (`crates/lucene-codecs/src/stored_fields.rs#L1486`) · stored_fields.rs L1509 (`crates/lucene-codecs/src/stored_fields.rs#L1509`) · stored_fields.rs L1510 (`crates/lucene-codecs/src/stored_fields.rs#L1510`) · stored_fields.rs L1847 (`crates/lucene-codecs/src/stored_fields.rs#L1847`)

## W0284-04 · Large native stored documents can stream without buffering a complete plaintext copy

P2 · index_review · pending

Start an empty native BestSpeed writer with a bound filesystem output and no capture. Add one 100 MiB binary field. The serialized length qualifies for streaming. Rust emits the header and fills one reusable 81920-byte plaintext slice, compressing full slices and spilling the encoded output during the document. Java accumulates all plaintext in bufferedDocs and begins slicing when the document is finished.

**Limits** · This excludes the original caller-owned value, output buffering and compression scratch. Paged mode, capture, oversized aggregate lengths and a large document composed solely of smaller fields can bypass this path. Compressor output remains resident if no stream is attached.

**History** · d21bc9b4c explicitly targeted transient plaintext memory for oversized source fields and built on the output streaming introduced by 90780484f. (d21bc9b4c,90780484f)

**Follow-up** · Retain streaming for large contiguous fields. Compare eligibility by whole serialized length when many smaller fields make a wide document large.

Java · Lucene90CompressingStoredFieldsWriter.java L195 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L195`) · Lucene90CompressingStoredFieldsWriter.java L308 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L308`) · Lucene90CompressingStoredFieldsWriter.java L252 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L252`) · Lucene90CompressingStoredFieldsWriter.java L260 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L260`) · Lucene90CompressingStoredFieldsWriter.java L263 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L263`)

Rust · stored_fields.rs L1847 (`crates/lucene-codecs/src/stored_fields.rs#L1847`) · stored_fields.rs L2565 (`crates/lucene-codecs/src/stored_fields.rs#L2565`) · stored_fields.rs L2584 (`crates/lucene-codecs/src/stored_fields.rs#L2584`) · stored_fields.rs L2601 (`crates/lucene-codecs/src/stored_fields.rs#L2601`) · stored_fields.rs L2623 (`crates/lucene-codecs/src/stored_fields.rs#L2623`) · stored_fields.rs L2655 (`crates/lucene-codecs/src/stored_fields.rs#L2655`) · stored_fields.rs L2696 (`crates/lucene-codecs/src/stored_fields.rs#L2696`) · stored_fields.rs L2703 (`crates/lucene-codecs/src/stored_fields.rs#L2703`) · stored_fields.rs L2711 (`crates/lucene-codecs/src/stored_fields.rs#L2711`)

## W0284-05 · Leading partial stored chunks can repeat a floor search for every copied document

P2 · index_review · pending

Consider two deletion-free index-sorted BestSpeed sources, each with 10000 full chunks of 1024 small documents. Choose sort values so each source contributes one document then later the remaining 1023 of each chunk as a contiguous run, alternating A-first, B-first, A-rest, B-rest. With matching field numbers and HC disabled, the initial partial read caches the chunk. Rust still looks up the chunk base through the monotonic index for all 20460000 remainder documents. Java tests its cached range for each. Per-source order is increasing, so Rust’s backwards-order fallback does not apply.

**Limits** · Both implementations can reuse one decompression per chunk. This concerns extra logarithmic searches on already loaded edges, not the packed residual optimization in EX618. A long sequence of whole chunks takes the direct copy route.

**History** · eb76a889c explicitly substituted a chunk boundary test for Java’s loaded-state test, while preserving an external cursor for decompression reuse. (eb76a889c)

**Follow-up** · When the cursor is known to belong to this source, consume the remainder from the cached chunk with a single computed end bound.

Java · Lucene90CompressingStoredFieldsWriter.java L542 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L542`) · Lucene90CompressingStoredFieldsWriter.java L543 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L543`) · Lucene90CompressingStoredFieldsReader.java L469 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L469`) · Lucene90CompressingStoredFieldsReader.java L691 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L691`) · FieldsIndexReader.java L122 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/FieldsIndexReader.java#L122`)

Rust · stored_fields.rs L1282 (`crates/lucene-codecs/src/stored_fields.rs#L1282`) · stored_fields.rs L1289 (`crates/lucene-codecs/src/stored_fields.rs#L1289`) · stored_fields.rs L1712 (`crates/lucene-codecs/src/stored_fields.rs#L1712`) · stored_fields.rs L2814 (`crates/lucene-codecs/src/stored_fields.rs#L2814`) · stored_fields.rs L2815 (`crates/lucene-codecs/src/stored_fields.rs#L2815`) · direct_monotonic.rs L359 (`crates/lucene-codecs/src/direct_monotonic.rs#L359`) · merge.rs L1581 (`crates/lucene-index/src/merge.rs#L1581`) · merge.rs L1713 (`crates/lucene-index/src/merge.rs#L1713`) · merge.rs L1796 (`crates/lucene-index/src/merge.rs#L1796`)

## W0284-06 · Streamed stored fields retain two full chunk index columns until finish

P2 · index_review · pending

Use a stream-backed direct Compressing writer with the registered DummyCompressingStoredFieldsData name, Dummy mode, 1024-byte chunks, block shift ten and a document cap of one. Ten million empty documents force ten million chunks. Two i64 arrays retain 10000001 entries apiece, 160000016 logical bytes before spare capacity and final index encoding. Java streams document counts and pointer deltas to temporary outputs and reads them back into block encoders.

**Limits** · The small cap highlights dependence on chunk count, not a stock mode default. Native large documents can also produce single-document chunks. Java’s temporary files cost I/O and can occupy RAM in a memory directory. Rust avoids those files.

**History** · The early file writer accumulated arrays. 90780484f introduced streaming of merged data files. The index columns still reach finish intact. (7a36b1c92,eb76a889c,90780484f)

**Follow-up** · Consider blockwise or temporary delta streams above a chunk threshold and account for the final encoded arrays when setting memory limits.

Java · FieldsIndexWriter.java L83 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/FieldsIndexWriter.java#L83`) · FieldsIndexWriter.java L87 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/FieldsIndexWriter.java#L87`) · FieldsIndexWriter.java L99 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/FieldsIndexWriter.java#L99`) · FieldsIndexWriter.java L100 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/FieldsIndexWriter.java#L100`) · FieldsIndexWriter.java L127 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/FieldsIndexWriter.java#L127`) · FieldsIndexWriter.java L154 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/FieldsIndexWriter.java#L154`)

Rust · stored_fields.rs L1893 (`crates/lucene-codecs/src/stored_fields.rs#L1893`) · stored_fields.rs L1896 (`crates/lucene-codecs/src/stored_fields.rs#L1896`) · stored_fields.rs L2096 (`crates/lucene-codecs/src/stored_fields.rs#L2096`) · stored_fields.rs L2097 (`crates/lucene-codecs/src/stored_fields.rs#L2097`) · stored_fields.rs L2458 (`crates/lucene-codecs/src/stored_fields.rs#L2458`) · stored_fields.rs L2459 (`crates/lucene-codecs/src/stored_fields.rs#L2459`) · stored_fields.rs L2530 (`crates/lucene-codecs/src/stored_fields.rs#L2530`) · stored_fields.rs L2545 (`crates/lucene-codecs/src/stored_fields.rs#L2545`) · stored_fields.rs L3030 (`crates/lucene-codecs/src/stored_fields.rs#L3030`) · stored_fields.rs L3034 (`crates/lucene-codecs/src/stored_fields.rs#L3034`) · compression.rs L117 (`crates/lucene-codecs/src/compression.rs#L117`)

## W0284-07 · The stored fields bulk path stages a whole compressed chunk before spilling

P2 · index_review · pending

Use matching direct Dummy compressing codecs, no deletions, a filesystem output and a single complete source chunk containing a 100 MiB binary value. This codec stores plaintext. The bulk path appends the complete chunk body to fdt before the 64 KiB spill check. At least 100 MiB of destination payload is buffered in addition to the source. Java’s default copyBytes uses a 16 KiB scratch buffer. After an earlier spill the Rust vector also retains the later large capacity.

**Limits** · The exact volume uses the registered test codec to avoid assumptions about compression ratio. For ordinary codecs the same bound depends on compressed body size. Partial chunks and direct oversized add_document are different paths. A first oversized spill can release the buffer.

**History** · 90780484f targeted whole-merge buffering. 2c7d57d2b lowered the threshold. The bulk body copy still precedes record_chunk and any spill. (90780484f,2c7d57d2b,eb76a889c)

**Follow-up** · Write oversized complete bodies incrementally when a sink is attached, retaining the required rebased header and cumulative pointers.

Java · Lucene90CompressingStoredFieldsWriter.java L578 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L578`) · Lucene90CompressingStoredFieldsWriter.java L586 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L586`) · DataOutput.java L277 (`java/core/src/java/org/apache/lucene/store/DataOutput.java#L277`) · DataOutput.java L284 (`java/core/src/java/org/apache/lucene/store/DataOutput.java#L284`) · DataOutput.java L289 (`java/core/src/java/org/apache/lucene/store/DataOutput.java#L289`)

Rust · stored_fields.rs L1840 (`crates/lucene-codecs/src/stored_fields.rs#L1840`) · stored_fields.rs L2481 (`crates/lucene-codecs/src/stored_fields.rs#L2481`) · stored_fields.rs L2517 (`crates/lucene-codecs/src/stored_fields.rs#L2517`) · stored_fields.rs L2519 (`crates/lucene-codecs/src/stored_fields.rs#L2519`) · stored_fields.rs L2898 (`crates/lucene-codecs/src/stored_fields.rs#L2898`) · stored_fields.rs L2901 (`crates/lucene-codecs/src/stored_fields.rs#L2901`) · stored_fields.rs L2911 (`crates/lucene-codecs/src/stored_fields.rs#L2911`) · compression.rs L162 (`crates/lucene-codecs/src/compression.rs#L162`) · merge.rs L1621 (`crates/lucene-index/src/merge.rs#L1621`) · merge.rs L1713 (`crates/lucene-index/src/merge.rs#L1713`)

## W0284-08 · Paged Zstd training can repeatedly decompress the same large chunk before deduplication

P1 · index_review · pending

Give the public training method one BestSpeed source. Start with 1023 empty stored documents, then one 64 MiB binary value closing their first chunk. Follow with 25 documents each holding 81920 bytes, closing 25 further chunks. The source has 1049 documents. Its 2 MiB share requests 26 samples and even the final sampled ID is floor(25 × 1049 / 26) = 1008. All 26 probes hit the first chunk. Each read inflates that full chunk before duplicate detection, over 1664 MiB cumulatively for one retained prefix of 16 KiB. No later chunk contributes.

**Limits** · This is a Rust paged Zstd extension. Native Java has no equivalent dictionary training. The direct method has no size threshold. The merge branch requires a paged destination and enough compressed source bytes. Training may fail benignly after sampling. Decoded volume is cumulative, not peak.

**History** · 37f8609e2 added a merge-time dictionary to improve page compression. Document spacing approximates chunk sampling poorly when chunk populations are skewed. (37f8609e2)

**Follow-up** · Choose unique chunk IDs before decoding and cap training input or read only the needed prefixes of oversized chunks.

Java · Lucene90StoredFieldsFormat.java L161 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90StoredFieldsFormat.java#L161`) · Lucene90StoredFieldsFormat.java L182 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90StoredFieldsFormat.java#L182`) · Lucene90CompressingStoredFieldsReader.java L538 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L538`) · Lucene90CompressingStoredFieldsReader.java L542 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L542`)

Rust · stored_fields.rs L1169 (`crates/lucene-codecs/src/stored_fields.rs#L1169`) · stored_fields.rs L1175 (`crates/lucene-codecs/src/stored_fields.rs#L1175`) · stored_fields.rs L1847 (`crates/lucene-codecs/src/stored_fields.rs#L1847`) · stored_fields.rs L1848 (`crates/lucene-codecs/src/stored_fields.rs#L1848`) · stored_fields.rs L1934 (`crates/lucene-codecs/src/stored_fields.rs#L1934`) · stored_fields.rs L1959 (`crates/lucene-codecs/src/stored_fields.rs#L1959`) · stored_fields.rs L1965 (`crates/lucene-codecs/src/stored_fields.rs#L1965`) · stored_fields.rs L1966 (`crates/lucene-codecs/src/stored_fields.rs#L1966`) · stored_fields.rs L1967 (`crates/lucene-codecs/src/stored_fields.rs#L1967`) · stored_fields.rs L1974 (`crates/lucene-codecs/src/stored_fields.rs#L1974`) · merge.rs L1649 (`crates/lucene-index/src/merge.rs#L1649`) · merge.rs L1657 (`crates/lucene-index/src/merge.rs#L1657`)

## W0284-09 · The paged Zstd sample target can be exceeded and the gathered bytes copied again

P2 · index_review · pending

Pass 1024 nonempty one-chunk readers to the public trainer, each with one 16384-byte binary field. Every reader contributes at least one sample regardless of its calculated share. At 16384 bytes per prefix the samples occupy 16 MiB, eight times the nominal 2 MiB target. The wrapper joins the already contiguous samples into another 16 MiB vector before training. Both exist during the copy.

**Limits** · An extreme direct fan-in example, separate from repeated chunk decoding. The target controls approximate sampling rather than promising a hard cap. Routine merge fan-in can be much lower. Native Lucene does not train this dictionary.

**History** · 37f8609e2 introduced paged dictionary sampling. 0423a08bf supplied train_dictionary_joined for contiguous input, while this consumer still calls the joining wrapper. (37f8609e2,b834cd0f7,0423a08bf)

**Follow-up** · Track lengths directly and pass the gathered buffer to train_dictionary_joined. Consider an explicit total byte limit or sampling a subset of readers.

Java · Lucene90StoredFieldsFormat.java L161 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90StoredFieldsFormat.java#L161`) · Lucene90StoredFieldsFormat.java L167 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90StoredFieldsFormat.java#L167`) · Lucene90CompressingStoredFieldsWriter.java L606 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L606`)

Rust · stored_fields.rs L83 (`crates/lucene-codecs/src/stored_fields.rs#L83`) · stored_fields.rs L1934 (`crates/lucene-codecs/src/stored_fields.rs#L1934`) · stored_fields.rs L1959 (`crates/lucene-codecs/src/stored_fields.rs#L1959`) · stored_fields.rs L1962 (`crates/lucene-codecs/src/stored_fields.rs#L1962`) · stored_fields.rs L1974 (`crates/lucene-codecs/src/stored_fields.rs#L1974`) · stored_fields.rs L1982 (`crates/lucene-codecs/src/stored_fields.rs#L1982`) · stored_fields.rs L1990 (`crates/lucene-codecs/src/stored_fields.rs#L1990`) · lib.rs L405 (`crates/lucene-zstd/src/lib.rs#L405`) · lib.rs L408 (`crates/lucene-zstd/src/lib.rs#L408`) · lib.rs L411 (`crates/lucene-zstd/src/lib.rs#L411`) · lib.rs L420 (`crates/lucene-zstd/src/lib.rs#L420`)

## W0284-10 · Paged Zstd capture exclusion depends on setter order

P2 · index_review · pending

Create a public ZstdPaged(3) writer, call capture_chunks first, install the same nonempty dictionary used by the test and then add a 700000-byte binary document. Both calls precede any documents. Setting the dictionary leaves the capture vector active. record_chunk pushes a WrittenChunk even though the capture documentation says a dictionary writer captures none. Its temporary reader supplies no dictionary.

**Limits** · The fixture covers dictionary first, then capture. A particular frame may decompress without a dictionary, so the direct reversal proves capture behavior, not universal read failure. Normal merge training and live-buffer capture are separate callers. Native Java has no matching feature.

**History** · ca336c39e added captured chunks for live reads on top of 37f8609e2’s paged mode. The exclusion guard is in the capture method only. (ca336c39e,37f8609e2)

**Follow-up** · Disable active capture when setting the dictionary or reject the reversed order explicitly and exercise both permutations.

Java · Lucene90StoredFieldsFormat.java L161 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90StoredFieldsFormat.java#L161`) · Lucene90CompressingStoredFieldsReader.java L566 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L566`) · Lucene90CompressingStoredFieldsReader.java L590 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L590`)

Rust · stored_fields.rs L1781 (`crates/lucene-codecs/src/stored_fields.rs#L1781`) · stored_fields.rs L1919 (`crates/lucene-codecs/src/stored_fields.rs#L1919`) · stored_fields.rs L2135 (`crates/lucene-codecs/src/stored_fields.rs#L2135`) · stored_fields.rs L2137 (`crates/lucene-codecs/src/stored_fields.rs#L2137`) · stored_fields.rs L2169 (`crates/lucene-codecs/src/stored_fields.rs#L2169`) · stored_fields.rs L2183 (`crates/lucene-codecs/src/stored_fields.rs#L2183`) · stored_fields.rs L2460 (`crates/lucene-codecs/src/stored_fields.rs#L2460`) · stored_fields.rs L2474 (`crates/lucene-codecs/src/stored_fields.rs#L2474`) · tests.rs L267 (`crates/lucene-codecs/src/stored_fields/tests.rs#L267`) · tests.rs L268 (`crates/lucene-codecs/src/stored_fields/tests.rs#L268`) · tests.rs L270 (`crates/lucene-codecs/src/stored_fields/tests.rs#L270`) · packed_fields.rs L388 (`crates/lucene-index/src/index_writer/packed_fields.rs#L388`)

## W0284-11 · The stored fields memory estimate omits retained slice storage and undrained captures

P2 · index_review · pending

A streamed 100 MiB binary value in BestSpeed leaves an 81920-byte or larger reusable plaintext slice outside ram_bytes. Separately, capture on a direct Dummy writer and add a 100 MiB binary field. Until take_captured, at least 100 MiB of retained chunk payload is also excluded from that method. The ordinary fdt and chunk_buf capacities are counted.

**Limits** · The two examples are separate because capture disables slice streaming. Captured values can be charged elsewhere after transfer and the live indexing adapter drains them promptly. Java’s RAM accounting is also selective and has neither of these exact structures.

**History** · 42b8f6911 accounted for buffers and index columns. ca336c39e added capture and d21bc9b4c added the reusable streaming slice. The sum omits both structures. (42b8f6911,ca336c39e,d21bc9b4c)

**Follow-up** · Include owned slice and pending capture capacities while they remain with the writer or define the narrower accounting scope and identify the other owner.

Java · Lucene90CompressingStoredFieldsWriter.java L732 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L732`) · Lucene90CompressingStoredFieldsWriter.java L733 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L733`) · Lucene90CompressingStoredFieldsWriter.java L735 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L735`)

Rust · stored_fields.rs L1748 (`crates/lucene-codecs/src/stored_fields.rs#L1748`) · stored_fields.rs L1914 (`crates/lucene-codecs/src/stored_fields.rs#L1914`) · stored_fields.rs L1919 (`crates/lucene-codecs/src/stored_fields.rs#L1919`) · stored_fields.rs L2199 (`crates/lucene-codecs/src/stored_fields.rs#L2199`) · stored_fields.rs L2211 (`crates/lucene-codecs/src/stored_fields.rs#L2211`) · stored_fields.rs L2472 (`crates/lucene-codecs/src/stored_fields.rs#L2472`) · stored_fields.rs L2671 (`crates/lucene-codecs/src/stored_fields.rs#L2671`) · stored_fields.rs L2696 (`crates/lucene-codecs/src/stored_fields.rs#L2696`) · compression.rs L162 (`crates/lucene-codecs/src/compression.rs#L162`)

## W0285-01 · Sparse substring fields can exceed the advertised write memory bound

P1 · primary · pending

For maxDoc 100000000, default shift five and one one-byte value the request is 48 bytes. Rust allocates 3125001 i64 addresses, 25000008 bytes before other scratch. Empty blocks still receive entries. Concurrent flushes could pressure searches.

**Limits** · Opt-in Rust extension. The commit describes a gram map budget specifically but the helper documents an upper bound besides output. Other caller budgets may exist.

**History** · Scoped reservation uses summed lengths without maxDoc or shift. (28f34c2c9,cd0e5770f)

**Follow-up** · Account separately for sparse addresses at flush and merge.

Java · Lucene90DocValuesConsumer.java L631 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesConsumer.java#L631`)

Rust · substring.rs L70 (`crates/lucene-codecs/src/substring.rs#L70`) · substring.rs L131 (`crates/lucene-codecs/src/substring.rs#L131`) · substring_body.rs L28 (`crates/lucene-codecs/src/doc_values/substring_body.rs#L28`) · substring_body.rs L40 (`crates/lucene-codecs/src/doc_values/substring_body.rs#L40`) · substring.rs L369 (`crates/lucene-codecs/src/substring.rs#L369`) · substring.rs L379 (`crates/lucene-codecs/src/substring.rs#L379`)

## W0285-02 · Lowercased substring trigrams invalidate the one-key-per-byte estimate

P2 · primary · pending

Capital dotted I is C4 B0. Two original bounded windows and three lowered windows from 69 CC 87 give five distinct keys. The 96-byte estimate is smaller than five Vec headers alone on typical 64-bit layouts.

**Limits** · Separate from address overhead. Repeated keys share entries. Extra grams protect case-insensitive recall.

**History** · Original format emits lowercase windows. Later estimate assumes at most one key per byte. (cd0e5770f,28f34c2c9)

**Follow-up** · Include folded windows without sacrificing Unicode recall.

Java · WildcardQuery.java L84 (`java/core/src/java/org/apache/lucene/search/WildcardQuery.java#L84`)

Rust · substring.rs L126 (`crates/lucene-codecs/src/substring.rs#L126`) · substring.rs L176 (`crates/lucene-codecs/src/substring.rs#L176`) · substring.rs L186 (`crates/lucene-codecs/src/substring.rs#L186`) · substring.rs L407 (`crates/lucene-codecs/src/substring.rs#L407`) · term_ngram.rs L38 (`crates/lucene-codecs/src/term_ngram.rs#L38`)

## W0285-03 · Stored document streaming depends on individual field size

P2 · primary · pending

For chunk size C ten binary fields each C/2 fail the single-field gate despite exceeding twice C in total. All bytes enter chunk_buf. One equally large eligible field can use bounded slice buffering.

**Limits** · Java also buffers before slicing. Capture and paged mode are excluded. Limits a Rust advantage for wide documents.

**History** · Commit reports avoiding a copy for 200 MiB text. Cheap gate avoids full preflight on ordinary docs. (d21bc9b4c)

**Follow-up** · Compare equal totals split across many fields.

Java · Lucene90CompressingStoredFieldsWriter.java L256 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L256`) · Lucene90CompressingStoredFieldsWriter.java L308 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsWriter.java#L308`)

Rust · stored_fields.rs L2565 (`crates/lucene-codecs/src/stored_fields.rs#L2565`) · stored_fields.rs L2571 (`crates/lucene-codecs/src/stored_fields.rs#L2571`) · stored_fields.rs L2583 (`crates/lucene-codecs/src/stored_fields.rs#L2583`) · stored_fields.rs L2597 (`crates/lucene-codecs/src/stored_fields.rs#L2597`) · stored_fields.rs L3160 (`crates/lucene-codecs/src/stored_fields.rs#L3160`)

## W0285-04 · Packed stored-field blocks decode in lane order using local scratch

P2 · primary · pending

Java unpacks words to separated positions. Rust loads up to 64 words and appends lanes in destination order. Sequential writes can help vectorization for full 128-value blocks.

**Limits** · Extra scratch and repeated lane reads. Smaller chunks remain scalar.

**History** · Commit reports about 25 percent random access gain for combined changes. Lane order alone was not isolated. (e9eaa96de)

**Follow-up** · Compare widths and partial blocks separately.

Java · StoredFieldsInts.java L142 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/StoredFieldsInts.java#L142`) · StoredFieldsInts.java L167 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/StoredFieldsInts.java#L167`) · StoredFieldsInts.java L188 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/StoredFieldsInts.java#L188`)

Rust · stored_fields.rs L3593 (`crates/lucene-codecs/src/stored_fields.rs#L3593`) · stored_fields.rs L3607 (`crates/lucene-codecs/src/stored_fields.rs#L3607`) · stored_fields.rs L3613 (`crates/lucene-codecs/src/stored_fields.rs#L3613`)

## W0285-05 · Immediate stored string decoding rejects malformed UTF-8 where Java substitutes

P2 · primary · pending

One invalid UTF-8 byte in a string payload produces an immediate error in Rust. Java constructs a replacement string. Skipping or deferring avoids immediate validation.

**Limits** · Noncanonical text only. Valid contiguous input can be borrowed.

**History** · Large document visitor supports deferral. No rationale for differing invalid text policy found. (50fc90b8d,1493548fd)

**Follow-up** · Check deferred decoding for consistent treatment.

Java · Lucene90CompressingStoredFieldsReader.java L297 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingStoredFieldsReader.java#L297`) · DataInput.java L234 (`java/core/src/java/org/apache/lucene/store/DataInput.java#L234`)

Rust · stored_fields.rs L3386 (`crates/lucene-codecs/src/stored_fields.rs#L3386`) · stored_fields.rs L3392 (`crates/lucene-codecs/src/stored_fields.rs#L3392`)

## W0285-06 · Substring limit fixtures stay within the boundaries they target

P2 · primary · pending

The oversized-block test reads a valid one-byte value. Announcement test fits one window. Write estimate checks only arithmetic. These cases cannot establish oversized refusal, multi-window continuation or peak use.

**Limits** · Local fixtures only. Separate coverage may exist. No runtime defect inferred.

**History** · Added with extension memory controls and read hints. (c20b8b64f,28f34c2c9)

**Follow-up** · Locate integration coverage before adding cases.

Java · Lucene90DocValuesConsumer.java L631 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesConsumer.java#L631`)

Rust · tests.rs L313 (`crates/lucene-codecs/src/substring/tests.rs#L313`) · tests.rs L318 (`crates/lucene-codecs/src/substring/tests.rs#L318`) · tests.rs L326 (`crates/lucene-codecs/src/substring/tests.rs#L326`) · tests.rs L336 (`crates/lucene-codecs/src/substring/tests.rs#L336`) · tests.rs L345 (`crates/lucene-codecs/src/substring/tests.rs#L345`) · substring.rs L897 (`crates/lucene-codecs/src/substring.rs#L897`)

## W0286-01 · Default substring blocks can silently skip document zero

P1 · cache · pending

Open a valid SubstringIndex with one document, ID 0 and value x. Pass a fresh Block::default() to value(0). Its derived default has ID 0 and no docs. The cache check succeeds before decompression and value_of returns None. With Block::new() the sentinel is -1 and x is returned. A direct read_block(0) with the default buffer also reports success with zero documents.

**Limits** · Direct public codec API. BinaryReader, SegSubstring and BlockScorer initialize with new and avoid this witness. Java's per-field binary value reader is only an adjacent reference, as Substring90 is Rust-specific.

**History** · cd0e5770f added both initialization routes with different IDs. c20b8b64f introduced the reserving path while retaining the ID hit check. (cd0e5770f,c20b8b64f)

**Follow-up** · Implement Default with the same empty sentinel as new and distinguish uninitialized from loaded in the cache check.

Java · Lucene90DocValuesProducer.java L1380 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1380`) · Lucene90DocValuesProducer.java L1384 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1384`)

Rust · substring.rs L505 (`crates/lucene-codecs/src/substring.rs#L505`) · substring.rs L519 (`crates/lucene-codecs/src/substring.rs#L519`) · substring.rs L871 (`crates/lucene-codecs/src/substring.rs#L871`) · substring.rs L943 (`crates/lucene-codecs/src/substring.rs#L943`) · doc_values.rs L2676 (`crates/lucene-codecs/src/doc_values.rs#L2676`) · segment.rs L1613 (`crates/lucene-search/src/reader/segment.rs#L1613`) · substring.rs L103 (`crates/lucene-search/src/exec/substring.rs#L103`)

## W0286-02 · A reused substring block can return another field's value

P2 · cache · pending

Open two SubstringIndex objects for fields A and B, both with document zero valued x and y respectively. Call A.value(0) and then B.value(0) with the same Block::new() buffer, ending the first borrow. Only the block number is checked so B returns x. The cache hit precedes even the address and bounds checks. Java binary value scratch belongs to the opened field.

**Limits** · The public buffer has no lifetime or source binding. Standard Rust scorers and cursors allocate a buffer per source. Distinct from the default initialization case because both calls use the documented new constructor.

**History** · cd0e5770f cached a decompressed block to reuse across lookups. c20b8b64f retained this optimization when introducing block reservations. (cd0e5770f,c20b8b64f)

**Follow-up** · Bind the reusable cursor to an index instance or invalidate the cached ID whenever the source changes.

Java · Lucene90DocValuesProducer.java L1370 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1370`) · Lucene90DocValuesProducer.java L1384 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1384`)

Rust · substring.rs L505 (`crates/lucene-codecs/src/substring.rs#L505`) · substring.rs L570 (`crates/lucene-codecs/src/substring.rs#L570`) · substring.rs L865 (`crates/lucene-codecs/src/substring.rs#L865`) · substring.rs L871 (`crates/lucene-codecs/src/substring.rs#L871`) · substring.rs L935 (`crates/lucene-codecs/src/substring.rs#L935`) · substring.rs L942 (`crates/lucene-codecs/src/substring.rs#L942`) · substring.rs L103 (`crates/lucene-search/src/exec/substring.rs#L103`)

## W0286-03 · A changed substring pattern compares equal while still executing its original matcher

P1 · cache · pending

Build an Exact substring query for f and a, case sensitive. Change its public pattern to b and compare it to a fresh Exact query for b. Equality uses the current field, kind, pattern, case mode and regexp flags. The private compiled matcher still accepts a and rejects b. On plain binary values [a,b], the fallback scorer consequently returns doc 0 for the edited query and doc 1 for the equal fresh query. Java automaton equality includes the compiled form.

**Limits** · Requires explicit mutation before use. The ordinary constructor builds consistent state. No external cache or FFI behavior assumed. The Lucene automaton is a comparison for equality only.

**History** · cd0e5770f created an owned public pattern and compiled matcher pair. 61e3308b4 also made regexp flags part of the construction and identity. (cd0e5770f,61e3308b4)

**Follow-up** · Make compilation inputs private or recompile atomically on any change and test equality against observable matches.

Java · AutomatonQuery.java L48 (`java/core/src/java/org/apache/lucene/search/AutomatonQuery.java#L48`) · AutomatonQuery.java L99 (`java/core/src/java/org/apache/lucene/search/AutomatonQuery.java#L99`) · AutomatonQuery.java L122 (`java/core/src/java/org/apache/lucene/search/AutomatonQuery.java#L122`) · WildcardQuery.java L75 (`java/core/src/java/org/apache/lucene/search/WildcardQuery.java#L75`)

Rust · extended_query.rs L1144 (`crates/lucene-search/src/extended_query.rs#L1144`) · extended_query.rs L1156 (`crates/lucene-search/src/extended_query.rs#L1156`) · extended_query.rs L1193 (`crates/lucene-search/src/extended_query.rs#L1193`) · extended_query.rs L1209 (`crates/lucene-search/src/extended_query.rs#L1209`) · extended_query.rs L1229 (`crates/lucene-search/src/extended_query.rs#L1229`) · extended.rs L242 (`crates/lucene-search/src/exec/extended.rs#L242`) · substring.rs L34 (`crates/lucene-search/src/exec/substring.rs#L34`) · substring.rs L53 (`crates/lucene-search/src/exec/substring.rs#L53`) · substring.rs L1270 (`crates/lucene-codecs/src/substring.rs#L1270`) · substring.rs L1366 (`crates/lucene-codecs/src/substring.rs#L1366`)

## W0286-04 · Dense substring trigrams expand to a full block ID vector before scoring

P1 · cache · pending

One Substring90 field using shift 0, 100 million live documents all containing abc. A case-sensitive Contains abc query requires just the interior trigram. Every gap delta is zero so its packed list takes one tag and 781250 zero width bytes. candidate_blocks decodes all 100 million u32 block numbers into 400000000 logical bytes and the scorer keeps the vector even if the consumer stops at the first match. A gram-free query already has an implicit All representation.

**Limits** · Rust extension. Java has no equivalent block index. Shift 5 reduces this to 12500000 bytes for the same dense field. Query reservations here are for decompression only. A selective list can accelerate skips.

**History** · cd0e5770f added rarest-first list decoding and a cost guard for later lists. 28f34c2c9 added the block budget after candidate construction. (cd0e5770f,28f34c2c9)

**Follow-up** · Handle guaranteed full coverage with All, or keep dense candidates encoded and iterate or skip by word.

Java · Lucene90DocValuesProducer.java L1384 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1384`) · WildcardQuery.java L84 (`java/core/src/java/org/apache/lucene/search/WildcardQuery.java#L84`)

Rust · doc_values.rs L3951 (`crates/lucene-codecs/src/doc_values.rs#L3951`) · substring.rs L239 (`crates/lucene-codecs/src/substring.rs#L239`) · substring.rs L287 (`crates/lucene-codecs/src/substring.rs#L287`) · substring.rs L326 (`crates/lucene-codecs/src/substring.rs#L326`) · substring.rs L671 (`crates/lucene-codecs/src/substring.rs#L671`) · substring.rs L702 (`crates/lucene-codecs/src/substring.rs#L702`) · substring.rs L750 (`crates/lucene-codecs/src/substring.rs#L750`) · substring.rs L1265 (`crates/lucene-codecs/src/substring.rs#L1265`) · substring.rs L34 (`crates/lucene-search/src/exec/substring.rs#L34`) · substring.rs L75 (`crates/lucene-search/src/exec/substring.rs#L75`) · substring.rs L180 (`crates/lucene-search/src/exec/substring.rs#L180`)

## W0286-05 · Substring scan releases its large block reservation while retaining the buffer

P1 · cache · pending

Set shift 10, populate docs 0 through 1023 with 32766 ASCII bytes each and doc 1024 with one byte. Run a full *?* wildcard value scan with a recording Reserve. Block zero needs at least 33552384 bytes. On entering the next block, Vec::clear and a shorter resize keep that capacity. The previous permit is dropped and replaced by a four-byte permit for the second block, comprising three one-byte header fields and one byte of data. Other queries can receive budget against the same retained capacity.

**Limits** · This concerns live buffer capacity during scorer use, not RSS or an assertion that the callback promised to charge every scratch allocation. A second nonempty block is required. Java's binary scratch does not implement the extension's reservation policy.

**History** · cd0e5770f reused vectors to avoid repeated allocations. c20b8b64f and 28f34c2c9 added reservation hooks based on the logical decompressed length. (cd0e5770f,c20b8b64f,28f34c2c9)

**Follow-up** · Keep a permit for the retained high-water capacity, grow it only when necessary, and release it when shrinking or dropping storage.

Java · Lucene90DocValuesProducer.java L1381 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1381`)

Rust · extended_query.rs L1214 (`crates/lucene-search/src/extended_query.rs#L1214`) · substring.rs L85 (`crates/lucene-search/src/exec/substring.rs#L85`) · substring.rs L183 (`crates/lucene-search/src/exec/substring.rs#L183`) · substring.rs L188 (`crates/lucene-search/src/exec/substring.rs#L188`) · reserve.rs L12 (`crates/lucene-codecs/src/substring/reserve.rs#L12`) · substring.rs L878 (`crates/lucene-codecs/src/substring.rs#L878`) · substring.rs L900 (`crates/lucene-codecs/src/substring.rs#L900`) · substring.rs L906 (`crates/lucene-codecs/src/substring.rs#L906`)

## W0286-06 · Substring wildcard verification retries long overlapping literal matches

P1 · cache · pending

Search a valid 32766-byte ASCII value of all a with a star, 8192 literal a characters, question mark, b, star. Only aaa trigrams are mandatory and the literal prefilter passes. The middle segment uses the long a run to propose starts. At all 24573 starts where 8194 bytes fit, segment_at passes the run and question mark before failing at b. This gives 201351162 logical pattern positions checked for one nonmatch, excluding finder work.

**Limits** · Worst-case repeated content with a question mark. Exact, prefix, suffix and plain contains have other fast paths. Java uses automaton traversal for compiled term wildcards, with its own determinization bounds. No claim that this exact pattern compiles at Java's default budget or of a time ratio.

**History** · cd0e5770f describes the segment walker as linear and added a longest-required-literal prefilter. Leftmost acceptance avoids backing up across accepted segments, but overlapping failed anchors still restart verification. (cd0e5770f)

**Follow-up** · Consider checking discriminating literals around the anchor first or switching to a budgeted automaton when verification work rises.

Java · WildcardQuery.java L84 (`java/core/src/java/org/apache/lucene/search/WildcardQuery.java#L84`) · WildcardQuery.java L113 (`java/core/src/java/org/apache/lucene/search/WildcardQuery.java#L113`) · IntersectTermsEnum.java L498 (`java/core/src/java/org/apache/lucene/codecs/lucene103/blocktree/IntersectTermsEnum.java#L498`)

Rust · substring.rs L86 (`crates/lucene-codecs/src/substring.rs#L86`) · substring.rs L1037 (`crates/lucene-codecs/src/substring.rs#L1037`) · substring.rs L1069 (`crates/lucene-codecs/src/substring.rs#L1069`) · substring.rs L1110 (`crates/lucene-codecs/src/substring.rs#L1110`) · substring.rs L1131 (`crates/lucene-codecs/src/substring.rs#L1131`) · substring.rs L1136 (`crates/lucene-codecs/src/substring.rs#L1136`) · substring.rs L1139 (`crates/lucene-codecs/src/substring.rs#L1139`) · substring.rs L1228 (`crates/lucene-codecs/src/substring.rs#L1228`) · substring.rs L1245 (`crates/lucene-codecs/src/substring.rs#L1245`) · substring.rs L1422 (`crates/lucene-codecs/src/substring.rs#L1422`)

## W0286-07 · A selective wildcard still expands every common gram list at once

P1 · cache · pending

Take one million dictionary terms formed from six decimal digits followed by the same 62-byte sequence of A through Z, a through z and 0 through 9. Append zz to only the final term. Use the public wildcard intersection on the same field three times with star, the 62-byte sequence, star, zz, star. The zz bigram selects one term, so the one-eighth limit passes. All 60 distinct common trigrams then decode into separate million-ordinal vectors before intersection. This adds 240000000 simultaneous logical bytes per lookup beyond the warm index. Java walks the term automaton without these arrays.

**Limits** · Distinct from EX547 which concerns retained index size and rejection of a broad first list. Here the final result contains one term. Assumes ordinary unfiltered fields and enough memory. A warm side index can accelerate more selective grams.

**History** · 6ab95984d introduced the on-demand index and rarest-first ordering. 9d8a0f527 extended it to leading wildcard walks. (6ab95984d,9d8a0f527)

**Follow-up** · Intersect one list at a time. When candidates are few, verify them directly or stream later postings instead of materializing every list.

Java · IntersectTermsEnum.java L430 (`java/core/src/java/org/apache/lucene/codecs/lucene103/blocktree/IntersectTermsEnum.java#L430`) · IntersectTermsEnum.java L448 (`java/core/src/java/org/apache/lucene/codecs/lucene103/blocktree/IntersectTermsEnum.java#L448`) · IntersectTermsEnum.java L498 (`java/core/src/java/org/apache/lucene/codecs/lucene103/blocktree/IntersectTermsEnum.java#L498`)

Rust · blocktree.rs L3179 (`crates/lucene-codecs/src/blocktree.rs#L3179`) · blocktree.rs L4640 (`crates/lucene-codecs/src/blocktree.rs#L4640`) · blocktree.rs L4651 (`crates/lucene-codecs/src/blocktree.rs#L4651`) · wildcard_walk.rs L17 (`crates/lucene-codecs/src/blocktree/wildcard_walk.rs#L17`) · wildcard.rs L155 (`crates/lucene-codecs/src/wildcard.rs#L155`) · term_ngram.rs L117 (`crates/lucene-codecs/src/term_ngram.rs#L117`) · term_ngram.rs L122 (`crates/lucene-codecs/src/term_ngram.rs#L122`) · term_ngram.rs L131 (`crates/lucene-codecs/src/term_ngram.rs#L131`) · term_ngram.rs L155 (`crates/lucene-codecs/src/term_ngram.rs#L155`)

## W0286-08 · The codec suggester enumerates all continuations even for a single winner

P1 · cache · pending

Build terms p000000 through p999999 with equal positive weights, then request one result for p with exact_first false. Rust enumerates all one million continuations, copies six million suffix bytes cumulatively and performs one million heap pushes despite a one-entry result. Java shortestPaths can discard losing equal-cost first branches by input order and then follow the first zero-output arc at each remaining digit when only one result is needed.

**Limits** · This public lucene-codecs helper explicitly targets small dictionaries. The separate lucene-suggest WFST implementation uses shortest_paths. Exact-first with an indexed prefix and count one returns early. Distinct from EX696 construction and EX699 linear root label lookup.

**History** · dae987f06 deliberately chose a bounded heap over full prefix enumeration to reduce implementation complexity. eb76a889c added exact-first and reserve guards. 463052801 corrected suffix ties. (dae987f06,eb76a889c,463052801)

**Follow-up** · Prefer the existing typed shortest-path implementation for large dictionaries. Preserve this helper's unsigned weight range and tie policy.

Java · WFSTCompletionLookup.java L174 (`java/suggest/src/java/org/apache/lucene/search/suggest/fst/WFSTCompletionLookup.java#L174`) · WFSTCompletionLookup.java L198 (`java/suggest/src/java/org/apache/lucene/search/suggest/fst/WFSTCompletionLookup.java#L198`) · Util.java L213 (`java/core/src/java/org/apache/lucene/util/fst/Util.java#L213`) · Util.java L340 (`java/core/src/java/org/apache/lucene/util/fst/Util.java#L340`) · Util.java L362 (`java/core/src/java/org/apache/lucene/util/fst/Util.java#L362`)

Rust · suggest.rs L71 (`crates/lucene-codecs/src/suggest.rs#L71`) · suggest.rs L188 (`crates/lucene-codecs/src/suggest.rs#L188`) · suggest.rs L221 (`crates/lucene-codecs/src/suggest.rs#L221`) · suggest.rs L240 (`crates/lucene-codecs/src/suggest.rs#L240`) · suggest.rs L251 (`crates/lucene-codecs/src/suggest.rs#L251`) · suggest.rs L271 (`crates/lucene-codecs/src/suggest.rs#L271`) · fst.rs L3110 (`crates/lucene-codecs/src/fst.rs#L3110`)

## W0286-09 · The weighted completion helper avoids allocating the requested result count on a narrow prefix

P2 · cache · pending

With the single term ab, prefix a, exact-first disabled and a count of 100 million, Java successfully locates the prefix then requests 100 million reference slots in its result ArrayList before finding the sole completion. Rust reserves 1025 heap slots initially and stores one actual continuation. The extreme-count fixture also exercises a small four-result prefix.

**Limits** · Positive case for this codec API only. Exclude missing prefixes, where Java exits before allocation, and wide prefixes where Rust must still enumerate all continuations. No assumption on Java pointer width or heap limits.

**History** · eb76a889c capped the upfront heap reserve to avoid allocation failures on large caller-supplied counts. 03b6c7c59 moved the test. (eb76a889c,03b6c7c59)

**Follow-up** · Preserve the bounded initial capacity if switching to a different retrieval algorithm.

Java · WFSTCompletionLookup.java L174 (`java/suggest/src/java/org/apache/lucene/search/suggest/fst/WFSTCompletionLookup.java#L174`) · WFSTCompletionLookup.java L183 (`java/suggest/src/java/org/apache/lucene/search/suggest/fst/WFSTCompletionLookup.java#L183`) · WFSTCompletionLookup.java L198 (`java/suggest/src/java/org/apache/lucene/search/suggest/fst/WFSTCompletionLookup.java#L198`)

Rust · suggest.rs L99 (`crates/lucene-codecs/src/suggest.rs#L99`) · suggest.rs L233 (`crates/lucene-codecs/src/suggest.rs#L233`) · suggest.rs L279 (`crates/lucene-codecs/src/suggest.rs#L279`) · tests.rs L36 (`crates/lucene-codecs/src/suggest/tests.rs#L36`)

## W0286-10 · Both no-match completion probes fall beyond the last dictionary key

P2 · cache · pending

The fixture ends at bandit. Both zzz and zzzzzzz give a missing ceiling. The exact-first miss uses zzz as well. Thus these checks do not exercise a successful seek_ceil returning a nonmatching greater key. If the first-key prefix guard stopped checking starts_with, these miss probes would still pass.

**Limits** · Test coverage only. The runtime guard is present. Java seeks the exact prefix and returns empty when that prefix is absent.

**History** · dae987f06 introduced the two out-of-range probes. eb76a889c added exact-first coverage. 03b6c7c59 moved the fixtures. (dae987f06,eb76a889c,03b6c7c59)

**Follow-up** · Include a prefix between keys, such as aq with banana as its ceiling, and require empty results in both modes.

Java · WFSTCompletionLookup.java L174 (`java/suggest/src/java/org/apache/lucene/search/suggest/fst/WFSTCompletionLookup.java#L174`) · WFSTCompletionLookup.java L179 (`java/suggest/src/java/org/apache/lucene/search/suggest/fst/WFSTCompletionLookup.java#L179`)

Rust · tests.rs L42 (`crates/lucene-codecs/src/suggest/tests.rs#L42`) · tests.rs L214 (`crates/lucene-codecs/src/suggest/tests.rs#L214`) · tests.rs L221 (`crates/lucene-codecs/src/suggest/tests.rs#L221`) · tests.rs L317 (`crates/lucene-codecs/src/suggest/tests.rs#L317`) · suggest.rs L222 (`crates/lucene-codecs/src/suggest.rs#L222`) · suggest.rs L259 (`crates/lucene-codecs/src/suggest.rs#L259`)

## W0287-01 · Short binary terms can require millions of separate gram buffers during wildcard index construction

P1 · conjunction · pending

Use all cyclic three-byte windows of an order-three byte de Bruijn sequence, grouped sixteen consecutive windows per eighteen-byte term with two bytes shared across adjacent groups. Sort the resulting 1048576 distinct binary terms. Every one of the 16777216 internal trigrams occurs in just one term. The third eligible prefixless wildcard walk on the same field builds at least that many nonempty posting vectors. Each staging entry has a four-byte key, two four-byte counters and a typically 24-byte Vec header. The new directory reserves sixteen bytes per key before consuming the old map. That accounts for at least 872415232 logical entry bytes of combined live and reserved storage on typical 64-bit layouts, excluding padding, list contents, table slack, boundaries and final postings. Java walks the dictionary without those tables.

**Limits** · The raw vocabulary is only 18874368 bytes. This stresses gram diversity, separate from EX547's repeated long strings. Binary dictionaries are valid even if a UTF-8 wildcard later rejects many candidates. This is a capacity and workload analysis, not a resident-memory measurement.

**History** · 6ab95984d introduced a streamed build with a two-million-term cap. 463052801 switched to Fx hashing using a 100000-term benchmark. 9d8a0f527 reused it for leading wildcards. The cited thirty-byte estimate does not model high gram diversity. (6ab95984d,463052801,9d8a0f527)

**Follow-up** · Track staging and final memory independently. Bound the number of distinct keys and allocated list bytes during construction, use pooled posting storage and fall back to the dictionary walk above the budget.

Java · IntersectTermsEnum.java L414 (`java/core/src/java/org/apache/lucene/codecs/lucene103/blocktree/IntersectTermsEnum.java#L414`) · IntersectTermsEnum.java L448 (`java/core/src/java/org/apache/lucene/codecs/lucene103/blocktree/IntersectTermsEnum.java#L448`) · IntersectTermsEnum.java L498 (`java/core/src/java/org/apache/lucene/codecs/lucene103/blocktree/IntersectTermsEnum.java#L498`)

Rust · blocktree.rs L3179 (`crates/lucene-codecs/src/blocktree.rs#L3179`) · blocktree.rs L4640 (`crates/lucene-codecs/src/blocktree.rs#L4640`) · blocktree.rs L4651 (`crates/lucene-codecs/src/blocktree.rs#L4651`) · blocktree.rs L4672 (`crates/lucene-codecs/src/blocktree.rs#L4672`) · wildcard_walk.rs L17 (`crates/lucene-codecs/src/blocktree/wildcard_walk.rs#L17`) · term_ngram.rs L169 (`crates/lucene-codecs/src/term_ngram.rs#L169`) · term_ngram.rs L184 (`crates/lucene-codecs/src/term_ngram.rs#L184`) · term_ngram.rs L204 (`crates/lucene-codecs/src/term_ngram.rs#L204`) · term_ngram.rs L208 (`crates/lucene-codecs/src/term_ngram.rs#L208`) · term_ngram.rs L222 (`crates/lucene-codecs/src/term_ngram.rs#L222`) · term_ngram.rs L223 (`crates/lucene-codecs/src/term_ngram.rs#L223`) · term_ngram.rs L224 (`crates/lucene-codecs/src/term_ngram.rs#L224`)

## W0287-02 · A warm gram index can reduce a broad wildcard walk to one exact seek

P2 · conjunction · pending

Store the million six-digit decimal keys with the suffix aaa except one ending in zzz. Repeatedly exhaust FieldTerms.intersect_states for *zzz* on the same field. The first two wide walks avoid construction. After the third builds the index, the one required trigram maps to one ordinal, below the 125000 candidate threshold. Each subsequent walk verifies that term and performs one dictionary state lookup. Java's ordinary automaton intersection has no equivalent reverse map and a trailing wildcard provides no mandatory suffix.

**Limits** · Positive case for repeated selective searches. The up-front build scans all keys and retains the side index. A high-frequency gram can instead incur decoding and fallback. No timing or universal speedup claim.

**History** · 6ab95984d designed the side index for repeated no-prefix queries. 463052801 reduced hash costs and 9d8a0f527 reused it for wildcard expansion. (6ab95984d,463052801,9d8a0f527)

**Follow-up** · Preserve selective warm lookups while measuring cold construction and retained charge separately from warm query work.

Java · IntersectTermsEnum.java L414 (`java/core/src/java/org/apache/lucene/codecs/lucene103/blocktree/IntersectTermsEnum.java#L414`) · IntersectTermsEnum.java L448 (`java/core/src/java/org/apache/lucene/codecs/lucene103/blocktree/IntersectTermsEnum.java#L448`) · IntersectTermsEnum.java L498 (`java/core/src/java/org/apache/lucene/codecs/lucene103/blocktree/IntersectTermsEnum.java#L498`)

Rust · blocktree.rs L3179 (`crates/lucene-codecs/src/blocktree.rs#L3179`) · blocktree.rs L4640 (`crates/lucene-codecs/src/blocktree.rs#L4640`) · blocktree.rs L4645 (`crates/lucene-codecs/src/blocktree.rs#L4645`) · blocktree.rs L4667 (`crates/lucene-codecs/src/blocktree.rs#L4667`) · wildcard_walk.rs L17 (`crates/lucene-codecs/src/blocktree/wildcard_walk.rs#L17`) · wildcard_walk.rs L98 (`crates/lucene-codecs/src/blocktree/wildcard_walk.rs#L98`) · wildcard.rs L151 (`crates/lucene-codecs/src/wildcard.rs#L151`) · term_ngram.rs L122 (`crates/lucene-codecs/src/term_ngram.rs#L122`) · term_ngram.rs L131 (`crates/lucene-codecs/src/term_ngram.rs#L131`) · term_ngram.rs L195 (`crates/lucene-codecs/src/term_ngram.rs#L195`) · term_ngram.rs L217 (`crates/lucene-codecs/src/term_ngram.rs#L217`)

## W0287-03 · The gram candidate fixture supplies terms outside dictionary order

P2 · conjunction · pending

The example inserts azz after zz. Its ends-in-z assertion expects ordinals 4, 5 and 6, translating to zz, azz and the binary term. That checks increasing numeric IDs on the supplied sequence, but the terms are not in the byte order required of a dictionary iterator.

**Limits** · Fixture scope. The normal block-tree builder consumes the actual ordered term cursor. No incorrect ordering on production input is implied.

**History** · 6ab95984d introduced the helper and the test together. The module assumes ordered input rather than sorting terms during the build. (6ab95984d)

**Follow-up** · Sort the fixture first, update ordinal expectations and check the candidate term bytes as well as the IDs.

Java · TermsEnum.java L31 (`java/core/src/java/org/apache/lucene/index/TermsEnum.java#L31`) · IntersectTermsEnum.java L414 (`java/core/src/java/org/apache/lucene/codecs/lucene103/blocktree/IntersectTermsEnum.java#L414`)

Rust · term_ngram.rs L74 (`crates/lucene-codecs/src/term_ngram.rs#L74`) · term_ngram.rs L104 (`crates/lucene-codecs/src/term_ngram.rs#L104`) · term_ngram.rs L195 (`crates/lucene-codecs/src/term_ngram.rs#L195`) · term_ngram.rs L268 (`crates/lucene-codecs/src/term_ngram.rs#L268`) · term_ngram.rs L275 (`crates/lucene-codecs/src/term_ngram.rs#L275`) · term_ngram.rs L292 (`crates/lucene-codecs/src/term_ngram.rs#L292`)

## W0287-04 · Hand-built term-vector fixtures use a packed version outside Java's supported range

P2 · conjunction · pending

Both handcrafted metadata builders emit packed version zero and index block shift zero. The positive field-bearing documents use the local reader, which discards the version. Java's field-number iterator checks version two as both its minimum and maximum, and its ordinary monotonic writer requires a shift of at least two.

**Limits** · Test provenance only. The production Rust writer emits version two. W0288 covers the separate reader and bulk-copy version issue. The local fixtures still exercise column decoding independently of the production writer.

**History** · 7a99dbaf7 introduced manually assembled read fixtures. The normal write path was added later. 03b6c7c59 moved the tests into their own file. (7a99dbaf7,1dd4f1117,03b6c7c59)

**Follow-up** · Use a current-version, writer-compatible index layout for positive cross-engine fixtures and mark deliberately synthetic decoder-only fixtures separately.

Java · Lucene90CompressingTermVectorsWriter.java L292 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L292`) · Lucene90CompressingTermVectorsReader.java L172 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L172`) · Lucene90CompressingTermVectorsReader.java L427 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L427`) · PackedInts.java L52 (`java/core/src/java/org/apache/lucene/util/packed/PackedInts.java#L52`) · PackedInts.java L57 (`java/core/src/java/org/apache/lucene/util/packed/PackedInts.java#L57`) · PackedInts.java L680 (`java/core/src/java/org/apache/lucene/util/packed/PackedInts.java#L680`) · DirectMonotonicWriter.java L33 (`java/core/src/java/org/apache/lucene/util/packed/DirectMonotonicWriter.java#L33`) · DirectMonotonicWriter.java L46 (`java/core/src/java/org/apache/lucene/util/packed/DirectMonotonicWriter.java#L46`)

Rust · tests.rs L156 (`crates/lucene-codecs/src/term_vectors/tests.rs#L156`) · tests.rs L159 (`crates/lucene-codecs/src/term_vectors/tests.rs#L159`) · tests.rs L210 (`crates/lucene-codecs/src/term_vectors/tests.rs#L210`) · tests.rs L908 (`crates/lucene-codecs/src/term_vectors/tests.rs#L908`) · tests.rs L911 (`crates/lucene-codecs/src/term_vectors/tests.rs#L911`) · tests.rs L941 (`crates/lucene-codecs/src/term_vectors/tests.rs#L941`) · tests.rs L1685 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1685`) · term_vectors.rs L243 (`crates/lucene-codecs/src/term_vectors.rs#L243`) · term_vectors.rs L1904 (`crates/lucene-codecs/src/term_vectors.rs#L1904`)

## W0287-05 · The term-vector data-length test fails earlier at the shifted footer

P2 · conjunction · pending

Appending a zero after the footer moves the expected footer magic by one byte. The reader checks footer structure before comparing length with maxPointer. The any-error assertion therefore succeeds even if the later length comparison is removed.

**Limits** · Test-only limitation for a positive length mismatch. A separate negative-pointer fixture checks the later diagnostic. Footer-shape rejection is still useful.

**History** · The original open path checks footer structure. eb76a889c addressed the pointer arithmetic edge. The two assertions target different evidence. (7a99dbaf7,eb76a889c,03b6c7c59)

**Follow-up** · Insert a byte before the footer, recompute the data checksum without changing maxPointer and require the specific length error.

Java · Lucene90CompressingTermVectorsReader.java L175 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L175`) · Lucene90CompressingTermVectorsReader.java L179 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L179`)

Rust · tests.rs L324 (`crates/lucene-codecs/src/term_vectors/tests.rs#L324`) · tests.rs L326 (`crates/lucene-codecs/src/term_vectors/tests.rs#L326`) · tests.rs L327 (`crates/lucene-codecs/src/term_vectors/tests.rs#L327`) · term_vectors.rs L232 (`crates/lucene-codecs/src/term_vectors.rs#L232`) · term_vectors.rs L331 (`crates/lucene-codecs/src/term_vectors.rs#L331`) · term_vectors.rs L334 (`crates/lucene-codecs/src/term_vectors.rs#L334`) · codec_util.rs L430 (`crates/lucene-store/src/codec_util.rs#L430`) · codec_util.rs L440 (`crates/lucene-store/src/codec_util.rs#L440`)

## W0287-06 · The term-vector mutation sweep samples every seventh data byte and two masks

P2 · conjunction · pending

The 400-document fixture changes masks 1 and 128 at every seventh data-region byte and both masks at every pre-footer metadata byte. This covers about one in 28 single-bit positions in the data region. A shared lower bound of 660 rejected cases cannot attribute rejections to particular columns or files.

**Limits** · Test coverage only. The full cursor pass over unchanged and successful documents remains useful. Comments still refer to 200 documents and a particular historical case total. No outcome is inferred for unsampled positions.

**History** · eb76a889c introduced the multi-chunk fixture. 03b6c7c59 moved the tests. No rationale was identified for treating a stride-seven sample as exhaustive. (eb76a889c,03b6c7c59)

**Follow-up** · Describe the sampling or cover the remaining strides on a smaller fixture. Track counts by file and use an explicit denominator.

Java · Lucene90CompressingTermVectorsReader.java L367 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L367`) · Lucene90CompressingTermVectorsReader.java L416 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L416`) · Lucene90CompressingTermVectorsReader.java L552 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L552`)

Rust · tests.rs L662 (`crates/lucene-codecs/src/term_vectors/tests.rs#L662`) · tests.rs L685 (`crates/lucene-codecs/src/term_vectors/tests.rs#L685`) · tests.rs L688 (`crates/lucene-codecs/src/term_vectors/tests.rs#L688`) · tests.rs L729 (`crates/lucene-codecs/src/term_vectors/tests.rs#L729`) · tests.rs L737 (`crates/lucene-codecs/src/term_vectors/tests.rs#L737`) · tests.rs L748 (`crates/lucene-codecs/src/term_vectors/tests.rs#L748`) · tests.rs L771 (`crates/lucene-codecs/src/term_vectors/tests.rs#L771`)

## W0287-07 · The field-zero width test verifies readback without checking the encoded width

P2 · conjunction · pending

The test comment proposes inspecting the low five bits of the field-number token. The assertions only read back both documents with the local decoder. That decoder can recover zeros from a zero-bit table when no table bytes are present, so this test alone would not distinguish a matching zero-width encoder.

**Limits** · The current writer explicitly floors the width at one. The separate Java VerifyTermVectors fixture checks the all-zero segment. This is a local test precision issue only.

**History** · 1dd4f1117 added the writer and this fixture. The final comment acknowledges the external Java coverage. 03b6c7c59 moved the test. (1dd4f1117,03b6c7c59)

**Follow-up** · Assert the token width directly after skipping the per-document counts, or identify the local test as a round trip and retain the separate Java verification.

Java · Lucene90CompressingTermVectorsWriter.java L469 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L469`) · Lucene90CompressingTermVectorsReader.java L419 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L419`) · Lucene90CompressingTermVectorsReader.java L427 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L427`)

Rust · tests.rs L1194 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1194`) · tests.rs L1239 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1239`) · tests.rs L1246 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1246`) · tests.rs L1255 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1255`) · term_vectors.rs L622 (`crates/lucene-codecs/src/term_vectors.rs#L622`) · term_vectors.rs L676 (`crates/lucene-codecs/src/term_vectors.rs#L676`) · term_vectors.rs L2002 (`crates/lucene-codecs/src/term_vectors.rs#L2002`) · packed_ints.rs L50 (`crates/lucene-codecs/src/packed_ints.rs#L50`) · packed_ints.rs L85 (`crates/lucene-codecs/src/packed_ints.rs#L85`)

## W0287-08 · Several term-vector round trips exercise inputs excluded by ordinary indexing

P2 · conjunction · pending

The cat then car cases preserve a descending pair. The standalone payload-only and flagged termless cases declare payloads without positions. The native low-level writer accepts these shapes, but normal term enumeration must be strictly increasing and regular indexing requires positions for vector payloads. The local seek implementation also assumes ordered terms.

**Limits** · These are useful low-level layout tests. They cannot by themselves establish ordinary indexed-term lookup or indexer compatibility. The separate 400-document fixture includes ascending terms with positions, offsets and payloads.

**History** · The original decoder used a synthetic shared-prefix pair. 8ce2a61de added payload handling. The common-prefix helper explicitly accommodates caller-built term vectors. (7a99dbaf7,8ce2a61de,eb76a889c,03b6c7c59)

**Follow-up** · Retain clearly labeled low-level cases. Add a sorted pair with repeated positions and verify exact and ceiling seeks after normal indexing.

Java · TermsEnum.java L31 (`java/core/src/java/org/apache/lucene/index/TermsEnum.java#L31`) · TermVectorsConsumerPerField.java L165 (`java/core/src/java/org/apache/lucene/index/TermVectorsConsumerPerField.java#L165`) · Lucene90CompressingTermVectorsReader.java L1135 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L1135`)

Rust · tests.rs L222 (`crates/lucene-codecs/src/term_vectors/tests.rs#L222`) · tests.rs L230 (`crates/lucene-codecs/src/term_vectors/tests.rs#L230`) · tests.rs L1397 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1397`) · tests.rs L1496 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1496`) · tests.rs L1533 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1533`) · tests.rs L1541 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1541`) · term_vectors.rs L1308 (`crates/lucene-codecs/src/term_vectors.rs#L1308`) · term_vectors.rs L1927 (`crates/lucene-codecs/src/term_vectors.rs#L1927`) · indexing.rs L338 (`crates/lucene-index/src/document/indexing.rs#L338`) · explicit.rs L843 (`crates/lucene-index/src/index_writer/explicit.rs#L843`) · explicit.rs L851 (`crates/lucene-index/src/index_writer/explicit.rs#L851`) · term_vector_terms.rs L58 (`crates/lucene-search/src/reader/term_vector_terms.rs#L58`)

## W0287-09 · The empty literal LZ4 case bypasses both the decoder and cursor assertion

P2 · conjunction · pending

For the empty payload the fixture emits a literal token but conditionally skips decompression. The destination is already empty and therefore compares equal regardless of bytes written. Both generic decoder loops read a token before checking whether the requested length is satisfied.

**Limits** · Coverage of a test-only encoder. This is separate from the compressed-unit framing behavior in EX608. No production writer defect is implied.

**History** · 1dd4f1117 introduced the literal helper. Later production compression uses its own compressor, while this test remains a helper check. (1dd4f1117,03b6c7c59)

**Follow-up** · Decode the zero-length literal block and check the consumed input position for all three cases.

Java · LZ4.java L87 (`java/core/src/java/org/apache/lucene/util/compress/LZ4.java#L87`) · LZ4.java L91 (`java/core/src/java/org/apache/lucene/util/compress/LZ4.java#L91`) · LZ4.java L93 (`java/core/src/java/org/apache/lucene/util/compress/LZ4.java#L93`)

Rust · tests.rs L1668 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1668`) · tests.rs L1674 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1674`) · tests.rs L1677 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1677`) · term_vectors.rs L2353 (`crates/lucene-codecs/src/term_vectors.rs#L2353`) · term_vectors.rs L2357 (`crates/lucene-codecs/src/term_vectors.rs#L2357`) · lz4.rs L324 (`crates/lucene-codecs/src/lz4.rs#L324`) · lz4.rs L341 (`crates/lucene-codecs/src/lz4.rs#L341`)

## W0287-10 · The custom term-vector geometry fixture also triggers the dirtiness guard

P2 · conjunction · pending

The input contains one forced dirty chunk of 300 documents. For the default destination, 300 exceeds 128 and one dirty chunk out of one exceeds one percent. The custom destination also raises maxDocsPerChunk to the signed integer limit. Deleting only the chunk-size equality check would therefore still reject the default copy and accept the custom copy.

**Limits** · Test-only gap. Both current implementations compare chunk size as well as dirtiness. The round-trip assertion remains meaningful for the compatible destination.

**History** · eb76a889c added chunk geometry and bulk-copy checks together. The fixture varies both destination thresholds at once. (eb76a889c,03b6c7c59)

**Follow-up** · Hold the document threshold fixed and change only the byte target using fewer than 128 small documents. Assert that too_dirty is false before checking copy eligibility.

Java · Lucene90CompressingTermVectorsWriter.java L951 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L951`) · Lucene90CompressingTermVectorsWriter.java L967 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L967`) · Lucene90CompressingTermVectorsWriter.java L971 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L971`)

Rust · tests.rs L1847 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1847`) · tests.rs L1855 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1855`) · tests.rs L1864 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1864`) · tests.rs L1867 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1867`) · tests.rs L1875 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1875`) · term_vectors.rs L1486 (`crates/lucene-codecs/src/term_vectors.rs#L1486`) · term_vectors.rs L1497 (`crates/lucene-codecs/src/term_vectors.rs#L1497`)

## W0287-11 · The prefix-compression control terms still share leading digits

P2 · conjunction · pending

The purported zero-prefix control starts its forty terms with 0000 through 0039. Each adjacent pair shares at least two leading zeroes, and 36 of 39 share three digits. The fixture compares complete compressed file lengths, which also depend on LZ4 compression of the suffix stream.

**Limits** · The test demonstrates a size difference in this example. It does not establish exact prefix lengths or a zero-prefix baseline. No production ordering issue is implied.

**History** · eb76a889c added the prefix-compression fixture. The current compressor encodes the complete suffix block as well. (eb76a889c,56efe64f5,03b6c7c59)

**Follow-up** · Use distinct leading bytes for the control and check the actual decoded prefix-length column independently of total file size.

Java · Lucene90CompressingTermVectorsWriter.java L351 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L351`) · Lucene90CompressingTermVectorsWriter.java L358 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L358`) · Lucene90CompressingTermVectorsWriter.java L429 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L429`)

Rust · tests.rs L1934 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1934`) · tests.rs L1947 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1947`) · tests.rs L1965 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1965`) · tests.rs L1967 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1967`) · tests.rs L1983 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1983`) · term_vectors.rs L1555 (`crates/lucene-codecs/src/term_vectors.rs#L1555`) · term_vectors.rs L1674 (`crates/lucene-codecs/src/term_vectors.rs#L1674`)

## W0287-12 · The offset ratio fixture cannot distinguish last occurrences from all occurrences

P2 · conjunction · pending

The current vector uses positions 0, 4, 8 and start offsets 0, 24, 48. The last pair gives 48 divided by 8, while summing all occurrences gives 72 divided by 12. Both produce six and identical zero residuals, so changing the aggregation rule would still satisfy the test.

**Limits** · This is a test-only limitation. Both implementations currently aggregate last occurrences. A readback alone need not expose a different predictor when the stored ratio is used on both sides.

**History** · eb76a889c added the measured per-field predictor and the uniform-ratio example. The example specifically checks zero residuals. (eb76a889c,03b6c7c59)

**Follow-up** · Keep the uniform case. Add an intermediate start of 20 while leaving the last start at 48 and check the stored ratio and nonzero residuals.

Java · Lucene90CompressingTermVectorsWriter.java L633 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L633`) · Lucene90CompressingTermVectorsWriter.java L637 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L637`) · Lucene90CompressingTermVectorsWriter.java L653 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L653`)

Rust · tests.rs L1993 (`crates/lucene-codecs/src/term_vectors/tests.rs#L1993`) · tests.rs L2006 (`crates/lucene-codecs/src/term_vectors/tests.rs#L2006`) · tests.rs L2016 (`crates/lucene-codecs/src/term_vectors/tests.rs#L2016`) · tests.rs L2019 (`crates/lucene-codecs/src/term_vectors/tests.rs#L2019`) · term_vectors.rs L2204 (`crates/lucene-codecs/src/term_vectors.rs#L2204`) · term_vectors.rs L2207 (`crates/lucene-codecs/src/term_vectors.rs#L2207`) · term_vectors.rs L2234 (`crates/lucene-codecs/src/term_vectors.rs#L2234`)

## W0288-01 · An empty term-vector document can trigger its neighbors’ entire occurrence decode

P1 · primary · pending

Put one empty document next to another with one short term repeated a million times with positions. Suffix bytes stay small enough to share a chunk. Rust direct document fetch decodes a million i64 position deltas, 8 MB of elements before returning None. Java returns after field counts. Repeated direct reads pay again.

**Limits** · A shared ChunkCursor can amortize dense access. Java still reads counts and for nonempty targets handles all frequencies. Applies to native vector consumers including MoreLikeThis, not ordinary postings scoring.

**History** · Initial port decodes streams globally. Later cursor caches chunks for merges while direct document still calls read_chunk. (7a99dbaf7,eb76a889c)

**Follow-up** · Consider a selected-document path retaining full decode for clustered reads.

Java · Lucene90CompressingTermVectorsReader.java L411 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L411`) · Lucene90CompressingTermVectorsReader.java L711 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L711`) · Lucene90CompressingTermVectorsReader.java L812 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L812`)

Rust · term_vectors.rs L506 (`crates/lucene-codecs/src/term_vectors.rs#L506`) · term_vectors.rs L610 (`crates/lucene-codecs/src/term_vectors.rs#L610`) · term_vectors.rs L800 (`crates/lucene-codecs/src/term_vectors.rs#L800`) · term_vectors.rs L917 (`crates/lucene-codecs/src/term_vectors.rs#L917`) · segment.rs L1833 (`crates/lucene-search/src/reader/segment.rs#L1833`) · mlt.rs L447 (`crates/lucene-search/src/mlt.rs#L447`)

## W0288-02 · Term-vector cursor can return data from another reader

P1 · primary · pending

Read document zero from A then use the same ChunkCursor for document zero in B without resetting. Range membership alone accepts A and document or field can return A contents. Java keeps state inside its reader.

**Limits** · Public helper reuse across readers only. Merge deliberately allocates a cursor per source and documents the rule. Direct segment retrieval does not share this cursor.

**History** · The parity sweep added reader-external caching to reuse decoded chunks across short runs. (eb76a889c)

**Follow-up** · Consider binding cursor lifetime to a single reader and distinguishing metadata rebind from source change.

Java · Lucene90CompressingTermVectorsReader.java L371 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L371`) · Lucene90CompressingTermVectorsReader.java L388 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L388`)

Rust · term_vectors.rs L1238 (`crates/lucene-codecs/src/term_vectors.rs#L1238`) · term_vectors.rs L1252 (`crates/lucene-codecs/src/term_vectors.rs#L1252`) · term_vectors.rs L1262 (`crates/lucene-codecs/src/term_vectors.rs#L1262`) · merge.rs L2456 (`crates/lucene-index/src/merge.rs#L2456`) · merge.rs L2486 (`crates/lucene-index/src/merge.rs#L2486`)

## W0288-03 · Direct term-vector integrity check skips the index checksum

P1 · primary · pending

Open retrieves the tvx checksum without hashing the index. Direct check_integrity hashes only tvd. Altered index payload with intact framing therefore evades this particular check before merge strategy selection. Java also checksums the index.

**Limits** · The wider SegmentReader integrity loop includes the index. An inconsistent pointer can still fail during lookup. No silent result change established.

**History** · The added check explicitly focused on copying compressed data with a fresh footer. No reason found for omitting the index here. (eb76a889c,7a99dbaf7)

**Follow-up** · Compare direct and segment-level verification contracts before adding duplicate I/O.

Java · Lucene90CompressingTermVectorsReader.java L1359 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L1359`) · FieldsIndexReader.java L160 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/FieldsIndexReader.java#L160`)

Rust · term_vectors.rs L320 (`crates/lucene-codecs/src/term_vectors.rs#L320`) · term_vectors.rs L469 (`crates/lucene-codecs/src/term_vectors.rs#L469`) · merge.rs L2444 (`crates/lucene-index/src/merge.rs#L2444`) · directory_reader.rs L1551 (`crates/lucene-search/src/directory_reader.rs#L1551`)

## W0288-04 · Term-vector packing version is discarded before merge eligibility

P2 · primary · pending

Rust ignores packed integer version after reading it. Java passes it into a version-checked field-number iterator and requires a current version for raw copy. Rust writes version two regardless of incoming metadata.

**Limits** · A different version requires nonstandard or incompatible input. Normal current writers use version two. No alternate supported wire version established.

**History** · Reader ignored this from its first port. Later merge checks did not retain the metadata. (7a99dbaf7,eb76a889c)

**Follow-up** · Document accepted versions and align admission with data format.

Java · Lucene90CompressingTermVectorsReader.java L431 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L431`) · PackedInts.java L680 (`java/core/src/java/org/apache/lucene/util/packed/PackedInts.java#L680`) · Lucene90CompressingTermVectorsWriter.java L969 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L969`)

Rust · term_vectors.rs L243 (`crates/lucene-codecs/src/term_vectors.rs#L243`) · term_vectors.rs L1497 (`crates/lucene-codecs/src/term_vectors.rs#L1497`) · term_vectors.rs L1904 (`crates/lucene-codecs/src/term_vectors.rs#L1904`) · merge.rs L2336 (`crates/lucene-index/src/merge.rs#L2336`)

## W0288-05 · Term vector flush stages every positional delta before packing

P2 · primary · pending

Ten million positions for one repeated short term add 80 MB of i64 delta elements over existing positions, excluding growth and encoded bytes. Java feeds delta values incrementally into its block writer. Many occurrences add little to the suffix-based flush trigger.

**Limits** · Both writers retain pending positions. Rust extra staging is most significant for repetitive documents and concurrent merges. No direct ranking effect.

**History** · The sweep port used encode_all on a collected vector. No documented throughput comparison for high frequencies. (eb76a889c)

**Follow-up** · Assess incremental packing while preserving per-term reset.

Java · Lucene90CompressingTermVectorsWriter.java L605 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L605`) · Lucene90CompressingTermVectorsWriter.java L614 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L614`)

Rust · term_vectors.rs L1513 (`crates/lucene-codecs/src/term_vectors.rs#L1513`) · term_vectors.rs L2138 (`crates/lucene-codecs/src/term_vectors.rs#L2138`) · term_vectors.rs L2158 (`crates/lucene-codecs/src/term_vectors.rs#L2158`) · term_vectors.rs L2167 (`crates/lucene-codecs/src/term_vectors.rs#L2167`)

## W0288-06 · Field-slot decode duplicates packed bytes and retains an unused count vector

P2 · primary · pending

The length-prefixed helper returns slices. Rust copies slot, flag and term count streams. Selector zero reads slot offsets twice and pushes counts into an unused vector alongside cumulative offsets. Source-level extra count payload is eight bytes per field instance.

**Limits** · Compiler elimination is unmeasured. These arrays are local scratch, separate from retained decoded chunks. Java uses random-access slices.

**History** · Full chunk indexing was introduced alongside reusable decode state. No reason found to preserve redundant counts. (7a99dbaf7,eb76a889c)

**Follow-up** · Check generated code later and consider borrowing slices and sharing slot decoding.

Java · Lucene90CompressingTermVectorsReader.java L446 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L446`) · Lucene90CompressingTermVectorsReader.java L476 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L476`)

Rust · term_vectors.rs L685 (`crates/lucene-codecs/src/term_vectors.rs#L685`) · term_vectors.rs L702 (`crates/lucene-codecs/src/term_vectors.rs#L702`) · term_vectors.rs L732 (`crates/lucene-codecs/src/term_vectors.rs#L732`) · term_vectors.rs L750 (`crates/lucene-codecs/src/term_vectors.rs#L750`) · term_vectors.rs L766 (`crates/lucene-codecs/src/term_vectors.rs#L766`) · term_vectors.rs L2625 (`crates/lucene-codecs/src/term_vectors.rs#L2625`)

## W0288-07 · Partial term-vector copies search the chunk index repeatedly

P2 · primary · pending

A run from document one through 127 in a 128-document chunk performs 127 leading boundary lookups despite decoded cursor hits. Java checks isLoaded against cached bounds in ordered merge traversal.

**Limits** · Rust can begin at arbitrary partial ranges and reuses decoded metadata. Java still decodes document data on loaded hits. No net throughput ranking inferred.

**History** · Port comments replace cached state with the explicit boundary condition to support partial runs. (eb76a889c)

**Follow-up** · Use cached bounds after first lookup, preserving arbitrary start support.

Java · Lucene90CompressingTermVectorsWriter.java L829 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L829`) · Lucene90CompressingTermVectorsReader.java L372 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L372`)

Rust · term_vectors.rs L1760 (`crates/lucene-codecs/src/term_vectors.rs#L1760`) · term_vectors.rs L476 (`crates/lucene-codecs/src/term_vectors.rs#L476`) · term_vectors.rs L1238 (`crates/lucene-codecs/src/term_vectors.rs#L1238`) · merge.rs L2486 (`crates/lucene-index/src/merge.rs#L2486`)

## W0288-08 · Term-vector prefix coding borrows the previous term

P2 · primary · pending

Rust can retain a borrowed previous term from owned input and only append differing suffix bytes. Java copies each term to reusable storage for the next comparison. Avoided copy volume scales with total term bytes, even for long shared prefixes.

**Limits** · Input terms are already materialized in Rust. Java accepts transient caller buffers. Prefix comparison implementations may differ. No overall indexing speed claim.

**History** · Port resets last term at each field. Borrowing exploits stable field storage. (eb76a889c)

**Follow-up** · Compare full input construction costs before generalizing.

Java · Lucene90CompressingTermVectorsWriter.java L358 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L358`) · Lucene90CompressingTermVectorsWriter.java L368 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L368`)

Rust · term_vectors.rs L1315 (`crates/lucene-codecs/src/term_vectors.rs#L1315`) · term_vectors.rs L1550 (`crates/lucene-codecs/src/term_vectors.rs#L1550`) · term_vectors.rs L1568 (`crates/lucene-codecs/src/term_vectors.rs#L1568`)

## W0288-09 · Term-vector field-number sorting retains all instances before deduplication

P2 · primary · pending

Rust collects all field numbers as i64 then sorts and deduplicates. Java inserts into a primitive set then sorts distinct numbers. For F instances and U unique names Rust stages at least 8F bytes while Java set scales with U.

**Limits** · Compact vector may outperform hashing for small F or near-unique fields. Limited by chunk geometry. No query semantics difference.

**History** · Both paths sort for stable wire order. Commit provides no crossover rationale. (eb76a889c)

**Follow-up** · Compare repeated schemas and one-document chunks separately.

Java · Lucene90CompressingTermVectorsWriter.java L458 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L458`) · Lucene90CompressingTermVectorsWriter.java L465 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L465`)

Rust · term_vectors.rs L1979 (`crates/lucene-codecs/src/term_vectors.rs#L1979`) · term_vectors.rs L1984 (`crates/lucene-codecs/src/term_vectors.rs#L1984`)

## W0288-10 · Term-vector copy error can report a valid endpoint or leave advanced counts

P2 · primary · pending

For maxDoc 300 and range minus one to 10 Rust reports 10 as the offending document. Separately the overshoot fixture requests 128 while the header claims 256. Writer count advances before error and the chunk endpoint is never recorded.

**Limits** · Negative start is a caller error and overshoot requires inconsistent input. Java also advances before checking overshoot. Normal merge abandons failed output.

**History** · Copy port follows Java mutation order but adds explicit public range diagnostic. (eb76a889c)

**Follow-up** · Distinguish invalid start and document writer disposal after failure.

Java · Lucene90CompressingTermVectorsWriter.java L866 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L866`)

Rust · term_vectors.rs L1749 (`crates/lucene-codecs/src/term_vectors.rs#L1749`) · term_vectors.rs L1820 (`crates/lucene-codecs/src/term_vectors.rs#L1820`) · term_vectors.rs L1821 (`crates/lucene-codecs/src/term_vectors.rs#L1821`) · tests.rs L2444 (`crates/lucene-codecs/src/term_vectors/tests.rs#L2444`)

## W0289-01 · Reading one term vector expands every shared term prefix and copies it again for the next term

P1 · index_review · pending

Use one document and one field with 10000 distinct 32000-byte keys at frequency one, no positions. Each has the same 31998-byte prefix and a two-byte big-endian ordinal. Encoded suffixes total at most 51998 bytes. The returned document holds 320000000 key bytes and previous_term clones another 320000000 bytes cumulatively, even if the caller wants only the first key. Java grows one reusable term buffer on iteration and reads only each suffix into it.

**Limits** · The document API returns owned values. A caller retaining every Java key independently would need copies too. This excludes chunk metadata and counts the transient clones cumulatively, not as simultaneous resident memory. Only consumers requesting term vectors are implicated.

**History** · 7a99dbaf7 introduced an owned document reader. eb76a889c checks both slices before joining them. Bounds checking does not bound the aggregate expansion across many keys. (7a99dbaf7,eb76a889c)

**Follow-up** · Offer a field iterator that reuses a key buffer. At minimum use the preceding result as the prefix source in the owned path.

Java · IndexWriter.java L257 (`java/core/src/java/org/apache/lucene/index/IndexWriter.java#L257`) · Lucene90CompressingTermVectorsReader.java L748 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L748`) · Lucene90CompressingTermVectorsReader.java L754 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L754`) · Lucene90CompressingTermVectorsReader.java L1077 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L1077`) · Lucene90CompressingTermVectorsReader.java L1125 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L1125`) · Lucene90CompressingTermVectorsReader.java L1127 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L1127`) · Lucene90CompressingTermVectorsReader.java L1129 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L1129`)

Rust · term_vectors.rs L505 (`crates/lucene-codecs/src/term_vectors.rs#L505`) · term_vectors.rs L506 (`crates/lucene-codecs/src/term_vectors.rs#L506`) · term_vectors.rs L1144 (`crates/lucene-codecs/src/term_vectors.rs#L1144`) · term_vectors.rs L1193 (`crates/lucene-codecs/src/term_vectors.rs#L1193`) · term_vectors.rs L2453 (`crates/lucene-codecs/src/term_vectors.rs#L2453`) · term_vectors.rs L2471 (`crates/lucene-codecs/src/term_vectors.rs#L2471`) · term_vectors.rs L2472 (`crates/lucene-codecs/src/term_vectors.rs#L2472`) · term_vectors.rs L2473 (`crates/lucene-codecs/src/term_vectors.rs#L2473`) · term_vectors.rs L2595 (`crates/lucene-codecs/src/term_vectors.rs#L2595`) · term_vectors.rs L2596 (`crates/lucene-codecs/src/term_vectors.rs#L2596`)

## W0289-02 · Term vector decoding turns a contiguous payload area into one owned vector per occurrence

P1 · index_review · pending

A single term with ten million consecutive positions and one byte of payload at each produces ten million nonempty vectors. With 24-byte vector headers on typical 64-bit Rust the resulting payload lists alone account for 250000000 logical bytes while decoding from the existing byte area. Java uses a 40000004-byte integer index into shared payload bytes and adjusts the current payload view on each occurrence.

**Limits** · This counts retained element storage and byte contents without allocator overhead, positions or other metadata. The copies arise in build_field before any later postings clone such as EX366. Owning separate payloads permits independent mutation.

**History** · The original read path chose independently owned occurrence payloads. The later range checks validate each payload slice before copying it. No size-dependent fallback was found. (7a99dbaf7,eb76a889c)

**Follow-up** · Keep an offset table and a shared byte area. Materialize separate vectors on demand for callers that require ownership.

Java · Lucene90CompressingTermVectorsReader.java L676 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L676`) · Lucene90CompressingTermVectorsReader.java L684 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L684`) · Lucene90CompressingTermVectorsReader.java L1277 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L1277`) · Lucene90CompressingTermVectorsReader.java L1278 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L1278`) · Lucene90CompressingTermVectorsReader.java L1314 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L1314`)

Rust · term_vectors.rs L1208 (`crates/lucene-codecs/src/term_vectors.rs#L1208`) · term_vectors.rs L1210 (`crates/lucene-codecs/src/term_vectors.rs#L1210`) · term_vectors.rs L2569 (`crates/lucene-codecs/src/term_vectors.rs#L2569`) · term_vectors.rs L2578 (`crates/lucene-codecs/src/term_vectors.rs#L2578`) · term_vectors.rs L2579 (`crates/lucene-codecs/src/term_vectors.rs#L2579`) · term_vectors.rs L2602 (`crates/lucene-codecs/src/term_vectors.rs#L2602`)

## W0289-03 · Offset and payload flush constructs three whole occurrence columns before block packing

P2 · index_review · pending

One document with ten million occurrences of one term, positions i, offsets 2i through 2i+1 and one payload byte per occurrence requires ten million i64 start residuals, ten million i64 length residuals and ten million i64 payload lengths. These temporary columns total 240000000 logical bytes cumulatively before encoded block outputs. Java feeds values from existing buffers into a reusable 64-value packer.

**Limits** · The chunk threshold applies after the document. Both implementations also buffer source occurrences. The count excludes position encoding and makes no claim that all three columns coexist. Small documents amortize the allocation differently.

**History** · 8ce2a61de added the offset and payload streams through encode_all. eb76a889c preserves signed wrapping and handles empty inputs without removing those complete columns. (8ce2a61de,eb76a889c)

**Follow-up** · Expose a bounded block sink and feed each column in wire order. Keep signed wrapping and exercise oversized single documents.

Java · Lucene90CompressingTermVectorsWriter.java L76 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L76`) · Lucene90CompressingTermVectorsWriter.java L294 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L294`) · Lucene90CompressingTermVectorsWriter.java L675 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L675`) · Lucene90CompressingTermVectorsWriter.java L694 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L694`) · Lucene90CompressingTermVectorsWriter.java L711 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L711`) · AbstractBlockPackedWriter.java L57 (`java/core/src/java/org/apache/lucene/util/packed/AbstractBlockPackedWriter.java#L57`) · AbstractBlockPackedWriter.java L76 (`java/core/src/java/org/apache/lucene/util/packed/AbstractBlockPackedWriter.java#L76`) · AbstractBlockPackedWriter.java L79 (`java/core/src/java/org/apache/lucene/util/packed/AbstractBlockPackedWriter.java#L79`)

Rust · term_vectors.rs L1667 (`crates/lucene-codecs/src/term_vectors.rs#L1667`) · term_vectors.rs L1668 (`crates/lucene-codecs/src/term_vectors.rs#L1668`) · term_vectors.rs L2242 (`crates/lucene-codecs/src/term_vectors.rs#L2242`) · term_vectors.rs L2267 (`crates/lucene-codecs/src/term_vectors.rs#L2267`) · term_vectors.rs L2280 (`crates/lucene-codecs/src/term_vectors.rs#L2280`) · term_vectors.rs L2282 (`crates/lucene-codecs/src/term_vectors.rs#L2282`) · term_vectors.rs L2298 (`crates/lucene-codecs/src/term_vectors.rs#L2298`) · term_vectors.rs L2309 (`crates/lucene-codecs/src/term_vectors.rs#L2309`) · term_vectors.rs L2314 (`crates/lucene-codecs/src/term_vectors.rs#L2314`) · term_vectors.rs L2321 (`crates/lucene-codecs/src/term_vectors.rs#L2321`) · block_packed.rs L224 (`crates/lucene-codecs/src/block_packed.rs#L224`) · block_packed.rs L232 (`crates/lucene-codecs/src/block_packed.rs#L232`)

## W0289-04 · Recycled term slots can retain hundreds of times the largest document’s position count

P1 · index_review · pending

Use the native callback adapter for 1024 documents, one field each with 1024 sorted keys formed from two big-endian ordinal bytes then eight fixed bytes. Each suffix has at least nine bytes, forcing one document per normal chunk. Enable positions. In zero-based document d give frequency 65536 to ordinal d on even documents and 1023 minus d on odd documents. Give the others frequency one. Appending completed terms in order and popping from the end reverses slot order each document. Thus a distinct original slot reaches 65536 positions on each document. Clearing retains capacity, eventually at least 268435456 bytes in position slots despite at most 66559 occurrences per document. Java grows a single chunk positions array.

**Limits** · Direct or explicitly selected native adapter. The default path without a factory need not use these slots. The documented active callback counter falls to shallow size between documents and omits spare capacity. This is a capacity bound with enough memory, not measured RSS. Reuse can help workloads with stable shapes.

**History** · 83d4d9810 explicitly sought fewer per-term allocations by refilling the preceding document’s vectors. The sum of slot maxima over time can greatly exceed the maximum of their per-document sum. (83d4d9810,5b3583383)

**Follow-up** · Cap retained bytes across slots, consider one flat occurrence buffer, and report the spare pool separately. Exercise a moving high-frequency term alongside a stable workload.

Java · Lucene90CompressingTermVectorsWriter.java L194 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L194`) · Lucene90CompressingTermVectorsWriter.java L197 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L197`) · Lucene90CompressingTermVectorsWriter.java L199 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L199`) · Lucene90CompressingTermVectorsWriter.java L326 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L326`) · Lucene90CompressingTermVectorsWriter.java L331 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L331`) · Lucene90CompressingTermVectorsWriter.java L382 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L382`) · Lucene90CompressingTermVectorsWriter.java L432 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L432`) · Lucene90CompressingTermVectorsWriter.java L1002 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L1002`)

Rust · term_vectors_writer.rs L154 (`crates/lucene-codecs/src/term_vectors_writer.rs#L154`) · term_vectors_writer.rs L156 (`crates/lucene-codecs/src/term_vectors_writer.rs#L156`) · term_vectors_writer.rs L166 (`crates/lucene-codecs/src/term_vectors_writer.rs#L166`) · term_vectors_writer.rs L272 (`crates/lucene-codecs/src/term_vectors_writer.rs#L272`) · term_vectors_writer.rs L347 (`crates/lucene-codecs/src/term_vectors_writer.rs#L347`) · term_vectors_writer.rs L358 (`crates/lucene-codecs/src/term_vectors_writer.rs#L358`) · term_vectors_writer.rs L411 (`crates/lucene-codecs/src/term_vectors_writer.rs#L411`) · term_vectors_writer.rs L458 (`crates/lucene-codecs/src/term_vectors_writer.rs#L458`) · term_vectors_writer.rs L473 (`crates/lucene-codecs/src/term_vectors_writer.rs#L473`) · term_vectors_writer.rs L493 (`crates/lucene-codecs/src/term_vectors_writer.rs#L493`) · term_vectors.rs L1271 (`crates/lucene-codecs/src/term_vectors.rs#L1271`) · term_vectors.rs L1514 (`crates/lucene-codecs/src/term_vectors.rs#L1514`) · term_vectors.rs L1567 (`crates/lucene-codecs/src/term_vectors.rs#L1567`) · tests.rs L93 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L93`) · index_writer.rs L3483 (`crates/lucene-index/src/index_writer.rs#L3483`) · index_writer.rs L3486 (`crates/lucene-index/src/index_writer.rs#L3486`) · index_writer.rs L3492 (`crates/lucene-index/src/index_writer.rs#L3492`)

## W0289-05 · Completed payloads can remain owned after native term vector writer close

P2 · index_review · pending

Use the native adapter with a first document containing 1024 distinct terms, each with a position and a 65536-byte payload, then an empty document. Recycling appends complete terms to spare without clearing their nested byte vectors. No subsequent term pops them. Closing the writer clears active callback state and the encoder but leaves at least 64 MiB of actual payload bytes in spare while the closed writer remains alive. The unfinished-close fixture checks only output lengths. Java copies payloads to a shared area and resets the document payload output.

**Limits** · This differs from idle vector capacity alone. Dropping the Rust writer releases the pool, so scoped helper users need not retain it after returning. Java may retain reusable buffer capacity too. There is no claim of permanently leaked memory.

**History** · The recycling change defers clearing payloads until a slot is reused. The earlier close routine clears the active values but did not acquire a corresponding spare reset. (83d4d9810,5b3583383)

**Follow-up** · Drop nested payload vectors when recycling and release spare on close. Check retained objects directly in the lifecycle fixture.

Java · Lucene90CompressingTermVectorsWriter.java L327 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L327`) · Lucene90CompressingTermVectorsWriter.java L329 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L329`) · Lucene90CompressingTermVectorsWriter.java L377 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L377`) · Lucene90CompressingTermVectorsWriter.java L378 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L378`) · Lucene90CompressingTermVectorsWriter.java L432 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L432`) · Lucene90CompressingTermVectorsWriter.java L436 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L436`)

Rust · term_vectors_writer.rs L154 (`crates/lucene-codecs/src/term_vectors_writer.rs#L154`) · term_vectors_writer.rs L156 (`crates/lucene-codecs/src/term_vectors_writer.rs#L156`) · term_vectors_writer.rs L166 (`crates/lucene-codecs/src/term_vectors_writer.rs#L166`) · term_vectors_writer.rs L272 (`crates/lucene-codecs/src/term_vectors_writer.rs#L272`) · term_vectors_writer.rs L347 (`crates/lucene-codecs/src/term_vectors_writer.rs#L347`) · term_vectors_writer.rs L361 (`crates/lucene-codecs/src/term_vectors_writer.rs#L361`) · term_vectors_writer.rs L420 (`crates/lucene-codecs/src/term_vectors_writer.rs#L420`) · term_vectors_writer.rs L453 (`crates/lucene-codecs/src/term_vectors_writer.rs#L453`) · term_vectors_writer.rs L458 (`crates/lucene-codecs/src/term_vectors_writer.rs#L458`) · term_vectors_writer.rs L473 (`crates/lucene-codecs/src/term_vectors_writer.rs#L473`) · term_vectors_writer.rs L493 (`crates/lucene-codecs/src/term_vectors_writer.rs#L493`) · tests.rs L430 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L430`) · tests.rs L433 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L433`) · tests.rs L434 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L434`) · tests.rs L436 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L436`) · tests.rs L437 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L437`)

## W0289-06 · The term vector callback adapter defers all file emission until segment finish

P2 · index_review · pending

Opening files up front does not bound encoded data by chunk size. Each flush returns the growing output to self.tvd. Only finish transfers completed files to outputs. With the supported DummyCompressingStoredFieldsData name, Dummy mode, 4096-byte threshold and 10000 one-term documents each with a 16384-byte payload, at least 163840000 payload bytes accumulate in the writer even on a file-backed directory. Java passes the vectors output directly to the compressor at each flush.

**Limits** · Dummy is a test codec chosen for exact byte arithmetic. The normal codec retains compressed bytes, whose volume depends on content. A memory directory may retain output in either design. This compares writer-side retention before finish.

**History** · The callback adapter explicitly assembles files at finish around the existing vector-returning encoder. The custom compression support changes encoded size without changing this output boundary. (5b3583383,fbe0f2264,eb76a889c)

**Follow-up** · Allow the encoder to stream completed chunks to an output while tracking addresses, checksums and sticky errors. Keep the complete-file API as an optional sink.

Java · Lucene90CompressingTermVectorsWriter.java L272 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L272`) · Lucene90CompressingTermVectorsWriter.java L276 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L276`) · Lucene90CompressingTermVectorsWriter.java L429 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L429`) · Lucene90CompressingTermVectorsWriter.java L720 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L720`)

Rust · term_vectors_writer.rs L124 (`crates/lucene-codecs/src/term_vectors_writer.rs#L124`) · term_vectors_writer.rs L185 (`crates/lucene-codecs/src/term_vectors_writer.rs#L185`) · term_vectors_writer.rs L188 (`crates/lucene-codecs/src/term_vectors_writer.rs#L188`) · term_vectors_writer.rs L211 (`crates/lucene-codecs/src/term_vectors_writer.rs#L211`) · term_vectors_writer.rs L212 (`crates/lucene-codecs/src/term_vectors_writer.rs#L212`) · term_vectors_writer.rs L213 (`crates/lucene-codecs/src/term_vectors_writer.rs#L213`) · term_vectors_writer.rs L271 (`crates/lucene-codecs/src/term_vectors_writer.rs#L271`) · term_vectors_writer.rs L442 (`crates/lucene-codecs/src/term_vectors_writer.rs#L442`) · term_vectors_writer.rs L443 (`crates/lucene-codecs/src/term_vectors_writer.rs#L443`) · term_vectors_writer.rs L448 (`crates/lucene-codecs/src/term_vectors_writer.rs#L448`) · term_vectors.rs L1437 (`crates/lucene-codecs/src/term_vectors.rs#L1437`) · term_vectors.rs L1453 (`crates/lucene-codecs/src/term_vectors.rs#L1453`) · term_vectors.rs L1603 (`crates/lucene-codecs/src/term_vectors.rs#L1603`) · term_vectors.rs L1673 (`crates/lucene-codecs/src/term_vectors.rs#L1673`) · term_vectors.rs L1675 (`crates/lucene-codecs/src/term_vectors.rs#L1675`) · term_vectors.rs L1677 (`crates/lucene-codecs/src/term_vectors.rs#L1677`) · term_vectors.rs L1680 (`crates/lucene-codecs/src/term_vectors.rs#L1680`) · compression.rs L117 (`crates/lucene-codecs/src/compression.rs#L117`) · compression.rs L162 (`crates/lucene-codecs/src/compression.rs#L162`)

## W0289-07 · Direct term vector callbacks accept adjacent equal nonempty terms

P2 · index_review · pending

Declare two terms in one field without positions, offsets or payloads and supply x twice at frequency one. The adapter checks length, frequency and counts. The encoder uses prefix one and suffix zero for the second entry and the reader reconstructs both entries. Java calls bytesDifference after a nonempty preceding term and throws for equal arrays.

**Limits** · Direct input outside the usual distinct dictionary contract. The witness does not establish duplicate production terms or rejection of every descending pair by Java. The behavior on empty terms differs from this witness.

**History** · The encoder comment explicitly accepts arbitrary plain values including equal terms. The later callback adapter inherits that policy despite having the shape of Java’s ordered callback API. (eb76a889c,5b3583383)

**Follow-up** · Specify whether callbacks require distinct sorted terms. If so reject duplicates before updating the field, while keeping the permissive value helper separate.

Java · Lucene90CompressingTermVectorsWriter.java L354 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L354`) · Lucene90CompressingTermVectorsWriter.java L358 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L358`) · StringHelper.java L43 (`java/core/src/java/org/apache/lucene/util/StringHelper.java#L43`) · StringHelper.java L51 (`java/core/src/java/org/apache/lucene/util/StringHelper.java#L51`) · StringHelper.java L52 (`java/core/src/java/org/apache/lucene/util/StringHelper.java#L52`)

Rust · term_vectors_writer.rs L340 (`crates/lucene-codecs/src/term_vectors_writer.rs#L340`) · term_vectors_writer.rs L356 (`crates/lucene-codecs/src/term_vectors_writer.rs#L356`) · term_vectors_writer.rs L378 (`crates/lucene-codecs/src/term_vectors_writer.rs#L378`) · term_vectors_writer.rs L389 (`crates/lucene-codecs/src/term_vectors_writer.rs#L389`) · term_vectors_writer.rs L271 (`crates/lucene-codecs/src/term_vectors_writer.rs#L271`) · term_vectors.rs L1310 (`crates/lucene-codecs/src/term_vectors.rs#L1310`) · term_vectors.rs L1315 (`crates/lucene-codecs/src/term_vectors.rs#L1315`) · term_vectors.rs L1555 (`crates/lucene-codecs/src/term_vectors.rs#L1555`) · term_vectors.rs L1566 (`crates/lucene-codecs/src/term_vectors.rs#L1566`) · term_vectors.rs L2453 (`crates/lucene-codecs/src/term_vectors.rs#L2453`) · term_vectors.rs L2472 (`crates/lucene-codecs/src/term_vectors.rs#L2472`)

## W0289-08 · Failure opening term vector data leaves different metadata contents

P2 · index_review · pending

With an existing .tvd and no .tvm in a byte-buffer directory, metadata creation succeeds before the data collision. Rust closes the earlier metadata output without ever writing its header. Java writes an index header immediately after metadata creation, before the failing data acquisition. Where the earlier file remains visible after close, one is empty and the other contains a header.

**Limits** · Only the direct failed constructor prior to caller cleanup. The contract assigns deletion of owned files to the caller. A higher-level rollback may remove all differences. There is no claim that either result is readable as a completed segment.

**History** · The adapter preserves acquisition order but defers bytes until finish. The acquisition test checks that listed noncolliding names have length zero. (5b3583383)

**Follow-up** · Document this intentional failure-state difference and verify callers remove only owned outputs. Check the expected set of names in addition to lengths.

Java · Lucene90CompressingTermVectorsWriter.java L259 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L259`) · Lucene90CompressingTermVectorsWriter.java L263 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L263`) · Lucene90CompressingTermVectorsWriter.java L272 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L272`) · Lucene90CompressingTermVectorsWriter.java L304 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L304`) · ByteBuffersDirectory.java L155 (`java/core/src/java/org/apache/lucene/store/ByteBuffersDirectory.java#L155`) · ByteBuffersDirectory.java L158 (`java/core/src/java/org/apache/lucene/store/ByteBuffersDirectory.java#L158`)

Rust · term_vectors_writer.rs L126 (`crates/lucene-codecs/src/term_vectors_writer.rs#L126`) · term_vectors_writer.rs L211 (`crates/lucene-codecs/src/term_vectors_writer.rs#L211`) · term_vectors_writer.rs L212 (`crates/lucene-codecs/src/term_vectors_writer.rs#L212`) · term_vectors_writer.rs L217 (`crates/lucene-codecs/src/term_vectors_writer.rs#L217`) · term_vectors_writer.rs L442 (`crates/lucene-codecs/src/term_vectors_writer.rs#L442`) · term_vectors_writer.rs L453 (`crates/lucene-codecs/src/term_vectors_writer.rs#L453`) · term_vectors_writer.rs L462 (`crates/lucene-codecs/src/term_vectors_writer.rs#L462`) · tests.rs L285 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L285`) · tests.rs L296 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L296`) · tests.rs L299 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L299`)

## W0289-09 · Callback parity fixtures derive expected term vector data from the adapter under test

P2 · index_review · pending

The flag matrix submits a nonempty payload and a missing payload, then takes its expected document from the writer’s private pending state. The direct encoder consumes that clone. Replacing each accepted payload with empty bytes in add_position would affect both expected and actual data, including the readback assertion. The extreme wrapping fixture compares files produced through the same underlying encoder without checking decoded values.

**Limits** · The fixtures still check sequencing, emitted files and consistency with the codec. This is a local assertion limit. Other fixtures may independently exercise payloads. No current data loss is inferred.

**History** · 5b3583383 added the adapter and its equivalence checks. The tests compare the adapter’s captured value to direct encoding as a consistency oracle. (5b3583383,03b6c7c59)

**Follow-up** · Build expected values from the callback arguments independently and check decoded extreme offsets. Include externally generated bytes for a representative combination.

Java · Lucene90CompressingTermVectorsWriter.java L375 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L375`) · Lucene90CompressingTermVectorsWriter.java L378 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L378`) · Lucene90CompressingTermVectorsWriter.java L675 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L675`)

Rust · tests.rs L66 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L66`) · tests.rs L74 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L74`) · tests.rs L82 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L82`) · tests.rs L91 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L91`) · tests.rs L94 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L94`) · tests.rs L95 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L95`) · tests.rs L96 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L96`) · tests.rs L124 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L124`) · tests.rs L233 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L233`) · tests.rs L236 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L236`) · tests.rs L240 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L240`) · tests.rs L244 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L244`) · tests.rs L255 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L255`) · term_vectors_writer.rs L420 (`crates/lucene-codecs/src/term_vectors_writer.rs#L420`)

## W0289-10 · An occurrence-count guard avoids stray predictor bytes for an empty offset field

P2 · index_review · pending

Use one document with two fields, one flagged for offsets with no terms and a second containing x without offsets. No occurrences contribute offsets. Java’s flush condition follows the flag and emits two four-byte coefficients while the reader follows totalOffsets and expects none. Rust skips these bytes, keeping the subsequent term stream aligned.

**Limits** · Favorable difference for synthetic direct input. Ordinary indexing need not supply a flagged empty vector field. The local empty-field fixture does not by itself exercise the mixed nonempty suffix case.

**History** · The source explicitly explains the guard as necessary for the broader plain document API. The callback test also permits fully flagged empty fields. (eb76a889c,5b3583383)

**Follow-up** · Preserve the count-based guard and cover a mixed document with nonempty term bytes following the empty offset field.

Java · Lucene90CompressingTermVectorsWriter.java L632 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L632`) · Lucene90CompressingTermVectorsWriter.java L646 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L646`) · Lucene90CompressingTermVectorsWriter.java L659 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsWriter.java#L659`) · Lucene90CompressingTermVectorsReader.java L589 (`java/core/src/java/org/apache/lucene/codecs/lucene90/compressing/Lucene90CompressingTermVectorsReader.java#L589`)

Rust · term_vectors.rs L2198 (`crates/lucene-codecs/src/term_vectors.rs#L2198`) · term_vectors.rs L2216 (`crates/lucene-codecs/src/term_vectors.rs#L2216`) · term_vectors.rs L2225 (`crates/lucene-codecs/src/term_vectors.rs#L2225`) · tests.rs L139 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L139`) · tests.rs L160 (`crates/lucene-codecs/src/term_vectors_writer/tests.rs#L160`)

## W0289-11 · The document values dictionary cursor disregards the declared maximum term length

P2 · index_review · pending

For an otherwise consistent one-key dictionary containing length five and apple, change the metadata maximum to four. The Rust entry retains the number but the cursor stores only the block maximum and checks the first length against remaining input. It can return all five bytes. Java allocates a four-byte term array then attempts to read five bytes into it. Conversely, inflating only this maximum to 100000000 increases Java’s term and block arrays by roughly 200 MB in total, whereas Rust grows by actual content.

**Limits** · Malformed metadata with all other coordinates valid, including any required checksum updates. The Rust choice avoids trusting a large allocation hint while allowing a contradictory upper bound. This is a direct cursor comparison. The existing first-length test exceeds the physical region as well.

**History** · The initial SORTED reader was extended with per-length range checks. The cursor’s dynamic term storage is independent of maxTermLength, unlike Java’s fixed scratch. (091d6f9f8,eb76a889c,b658a5c64)

**Follow-up** · Enforce the semantic maximum independently of allocation sizing. Cover an in-region term longer than declared and an inflated declaration with small valid data.

Java · Lucene90DocValuesProducer.java L476 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L476`) · Lucene90DocValuesProducer.java L1785 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1785`) · Lucene90DocValuesProducer.java L1789 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1789`) · Lucene90DocValuesProducer.java L1790 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1790`) · Lucene90DocValuesProducer.java L1948 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1948`) · Lucene90DocValuesProducer.java L1949 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1949`)

Rust · terms_dict.rs L88 (`crates/lucene-codecs/src/terms_dict.rs#L88`) · terms_dict.rs L134 (`crates/lucene-codecs/src/terms_dict.rs#L134`) · terms_dict.rs L214 (`crates/lucene-codecs/src/terms_dict.rs#L214`) · terms_dict.rs L217 (`crates/lucene-codecs/src/terms_dict.rs#L217`) · terms_dict.rs L221 (`crates/lucene-codecs/src/terms_dict.rs#L221`) · terms_dict.rs L262 (`crates/lucene-codecs/src/terms_dict.rs#L262`) · terms_dict.rs L269 (`crates/lucene-codecs/src/terms_dict.rs#L269`) · terms_dict.rs L272 (`crates/lucene-codecs/src/terms_dict.rs#L272`) · terms_dict.rs L443 (`crates/lucene-codecs/src/terms_dict.rs#L443`) · terms_dict.rs L448 (`crates/lucene-codecs/src/terms_dict.rs#L448`) · tests.rs L215 (`crates/lucene-codecs/src/terms_dict/tests.rs#L215`) · tests.rs L216 (`crates/lucene-codecs/src/terms_dict/tests.rs#L216`) · tests.rs L223 (`crates/lucene-codecs/src/terms_dict/tests.rs#L223`)

## W0289-12 · The term dictionary body vint test incorrectly attributes its five-byte rejection to the pinned Java reader

P2 · index_review · pending

The fixture submits six continuation bytes of 0x80 followed by 0x01. Rust rejects before consuming byte six. In Java 10.6.1 the block input delegates to the unchecked readVInt loop. Its final shift of 42 on an int is masked to ten, yielding 1024 after consuming seven bytes. The Java primitive does not throw as the fixture comment suggests.

**Limits** · Only malformed body encodings. A later Java length or copy check could still fail. The Rust bound is desirable because standard writers use at most five bytes and unchecked shifts are problematic in Rust.

**History** · The bound is deliberate. The implementation comment acknowledges a stricter rule than its earlier Java baseline. The test name and commentary still imply exact parity. (eb76a889c,03b6c7c59)

**Follow-up** · Retain the guard and describe it as a writer-compatible limit. Distinguish primitive decoding from later dictionary validation.

Java · Lucene90DocValuesProducer.java L1808 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1808`) · ByteArrayDataInput.java L112 (`java/core/src/java/org/apache/lucene/store/ByteArrayDataInput.java#L112`) · ByteArrayDataInput.java L114 (`java/core/src/java/org/apache/lucene/store/ByteArrayDataInput.java#L114`) · DataInput.java L127 (`java/core/src/java/org/apache/lucene/store/DataInput.java#L127`) · DataInput.java L130 (`java/core/src/java/org/apache/lucene/store/DataInput.java#L130`) · DataInput.java L132 (`java/core/src/java/org/apache/lucene/store/DataInput.java#L132`) · DataInput.java L134 (`java/core/src/java/org/apache/lucene/store/DataInput.java#L134`)

Rust · tests.rs L239 (`crates/lucene-codecs/src/terms_dict/tests.rs#L239`) · tests.rs L242 (`crates/lucene-codecs/src/terms_dict/tests.rs#L242`) · tests.rs L244 (`crates/lucene-codecs/src/terms_dict/tests.rs#L244`) · tests.rs L246 (`crates/lucene-codecs/src/terms_dict/tests.rs#L246`) · terms_dict.rs L703 (`crates/lucene-codecs/src/terms_dict.rs#L703`) · terms_dict.rs L704 (`crates/lucene-codecs/src/terms_dict.rs#L704`) · terms_dict.rs L717 (`crates/lucene-codecs/src/terms_dict.rs#L717`) · terms_dict.rs L718 (`crates/lucene-codecs/src/terms_dict.rs#L718`)

## W0289-13 · Dictionary shift and length tests can pass through unrelated downstream errors

P2 · index_review · pending

If the raw reverse shift 64 were masked to zero as in Java, 100 terms would require 101 reverse address values including the sentinel. At block shift two this requires 26 headers of 21 bytes before four coordinates. Only 64 trailing bytes are supplied, so an unrelated EOF would satisfy is_err. Separately, consuming and ignoring the bad extensions still leaves a base prefix of 15 against five bytes or a suffix of 16 against three, both rejected independently.

**Limits** · Applies specifically to the shift-64 row and these extension cases. Other shifts can have enough room. The existing checks can detect panics. This does not imply that current guards are absent.

**History** · The earlier arithmetic hardening introduced these invalid-input fixtures. The error checks do not isolate the particular invariant in each row. (eb76a889c,03b6c7c59)

**Follow-up** · Pad enough valid metadata for the masked case, use adequate preceding and suffix bytes, and check the intended error category or position.

Java · Lucene90DocValuesProducer.java L484 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L484`) · Lucene90DocValuesProducer.java L485 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L485`) · Lucene90DocValuesProducer.java L489 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L489`) · Lucene90DocValuesProducer.java L1804 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1804`) · Lucene90DocValuesProducer.java L1814 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1814`) · DirectMonotonicReader.java L67 (`java/core/src/java/org/apache/lucene/util/packed/DirectMonotonicReader.java#L67`) · DirectMonotonicReader.java L72 (`java/core/src/java/org/apache/lucene/util/packed/DirectMonotonicReader.java#L72`) · DirectMonotonicReader.java L77 (`java/core/src/java/org/apache/lucene/util/packed/DirectMonotonicReader.java#L77`)

Rust · tests.rs L295 (`crates/lucene-codecs/src/terms_dict/tests.rs#L295`) · tests.rs L298 (`crates/lucene-codecs/src/terms_dict/tests.rs#L298`) · tests.rs L306 (`crates/lucene-codecs/src/terms_dict/tests.rs#L306`) · tests.rs L307 (`crates/lucene-codecs/src/terms_dict/tests.rs#L307`) · tests.rs L310 (`crates/lucene-codecs/src/terms_dict/tests.rs#L310`) · terms_dict.rs L106 (`crates/lucene-codecs/src/terms_dict.rs#L106`) · terms_dict.rs L115 (`crates/lucene-codecs/src/terms_dict.rs#L115`) · terms_dict.rs L125 (`crates/lucene-codecs/src/terms_dict.rs#L125`) · terms_dict.rs L129 (`crates/lucene-codecs/src/terms_dict.rs#L129`) · direct_monotonic.rs L116 (`crates/lucene-codecs/src/direct_monotonic.rs#L116`) · direct_monotonic.rs L123 (`crates/lucene-codecs/src/direct_monotonic.rs#L123`) · tests.rs L408 (`crates/lucene-codecs/src/terms_dict/tests.rs#L408`) · tests.rs L409 (`crates/lucene-codecs/src/terms_dict/tests.rs#L409`) · tests.rs L413 (`crates/lucene-codecs/src/terms_dict/tests.rs#L413`) · tests.rs L417 (`crates/lucene-codecs/src/terms_dict/tests.rs#L417`) · tests.rs L432 (`crates/lucene-codecs/src/terms_dict/tests.rs#L432`) · terms_dict.rs L338 (`crates/lucene-codecs/src/terms_dict.rs#L338`) · terms_dict.rs L347 (`crates/lucene-codecs/src/terms_dict.rs#L347`) · terms_dict.rs L357 (`crates/lucene-codecs/src/terms_dict.rs#L357`) · terms_dict.rs L368 (`crates/lucene-codecs/src/terms_dict.rs#L368`)

## W0289-14 · The block length fixture checks a relative limit without bounding a jointly inflated declaration

P2 · index_review · pending

The fixture keeps the metadata maximum at 8192. With both the maximum and the encoded block length at 100000000, three declared terms, first key apple and the same eight trailing zero bytes, Rust accepts the relative bound and resizes a buffer to 100000005 bytes before attempting decompression. Java likewise sizes the block buffer from the maximum before decoding.

**Limits** · A shared malformed-input resource assumption. Logical buffer size does not imply equivalent physical memory use. The current check does reject a single inflated body length against a correct maximum. No normal large-index growth claim.

**History** · The hardening comment explains that decompressed size need not fit in the remaining bytes and therefore uses the metadata maximum as Java does. This assumes the two sizes are not jointly inconsistent with the compressed region. (eb76a889c,03b6c7c59)

**Follow-up** · Document the limit of the current check and consider a conservative expansion bound for this specific LZ4 layout before reserving memory.

Java · Lucene90DocValuesProducer.java L1789 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1789`) · Lucene90DocValuesProducer.java L1790 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1790`)

Rust · tests.rs L382 (`crates/lucene-codecs/src/terms_dict/tests.rs#L382`) · tests.rs L386 (`crates/lucene-codecs/src/terms_dict/tests.rs#L386`) · tests.rs L387 (`crates/lucene-codecs/src/terms_dict/tests.rs#L387`) · tests.rs L393 (`crates/lucene-codecs/src/terms_dict/tests.rs#L393`) · tests.rs L398 (`crates/lucene-codecs/src/terms_dict/tests.rs#L398`) · terms_dict.rs L89 (`crates/lucene-codecs/src/terms_dict.rs#L89`) · terms_dict.rs L90 (`crates/lucene-codecs/src/terms_dict.rs#L90`) · terms_dict.rs L289 (`crates/lucene-codecs/src/terms_dict.rs#L289`) · terms_dict.rs L300 (`crates/lucene-codecs/src/terms_dict.rs#L300`) · terms_dict.rs L307 (`crates/lucene-codecs/src/terms_dict.rs#L307`) · terms_dict.rs L309 (`crates/lucene-codecs/src/terms_dict.rs#L309`)

## W0290-01 · Rewinding within one doc-values dictionary block repeats LZ4 decoding

P1 · primary · pending

On one live dictionary alternate ordinals 63 and 0 for 1000 lookups. Rust decodes the same 64-term block 501 times including the first. Java recognizes the cached compressed start and decodes once, though both still replay prefix steps. Ceiling lookups also restart the block.

**Limits** · Distinct from EX374 which reopens a dictionary. Monotone access or alternating different blocks removes this single-block cache advantage. Upper-level caches can reduce actual calls.

**History** · ac15621cb explicitly reused allocation capacity. It did not retain block identity and compressed end as Java does. (b658a5c64,ac15621cb,7867edc49)

**Follow-up** · Measure same-block nonmonotone access separately from sequential and random multi-block traffic.

Java · Lucene90DocValuesProducer.java L1827 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1827`) · Lucene90DocValuesProducer.java L1953 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1953`) · Lucene90DocValuesProducer.java L1963 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1963`)

Rust · terms_dict.rs L512 (`crates/lucene-codecs/src/terms_dict.rs#L512`) · terms_dict.rs L518 (`crates/lucene-codecs/src/terms_dict.rs#L518`) · terms_dict.rs L309 (`crates/lucene-codecs/src/terms_dict.rs#L309`) · terms_dict.rs L615 (`crates/lucene-codecs/src/terms_dict.rs#L615`) · top_field.rs L3488 (`crates/lucene-search/src/top_field.rs#L3488`)

## W0290-02 · Doc-values dictionary decoding shifts the expanded body after decompression

P2 · primary · pending

After seeding LZ4 with the nonempty first term Rust drains that prefix. The surviving bytes move to index zero. Java resets its block input at the prefix offset. For 63 independent 1 KiB suffixes this moves at least 63 KiB per full block.

**Limits** · No move for empty first term or singleton. Costs depend on suffix bytes and cache locality. Not an extra full-sized allocation.

**History** · Drain survived the later slice decompressor and capacity reuse changes. No specific motivation found. (536939dfa,7867edc49,ac15621cb)

**Follow-up** · Consider retaining prefix and starting block_pos after it.

Java · Lucene90DocValuesProducer.java L1954 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1954`) · Lucene90DocValuesProducer.java L1967 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1967`)

Rust · terms_dict.rs L307 (`crates/lucene-codecs/src/terms_dict.rs#L307`) · terms_dict.rs L308 (`crates/lucene-codecs/src/terms_dict.rs#L308`) · terms_dict.rs L310 (`crates/lucene-codecs/src/terms_dict.rs#L310`)

## W0290-03 · Reverse-index and first-term probes borrow dictionary bytes

P2 · primary · pending

Java reads every probe into mutable term scratch. Rust compares borrowed slices and can stop comparison on the first unequal byte without copying the rest. Particularly relevant for long sampled keys.

**Limits** · Same logarithmic search. Short samples limit benefit. Final block decompression still required.

**History** · Random-access sort dictionary introduced direct region access. No isolated timing evidence. (b658a5c64)

**Follow-up** · Compare key width and common prefix length independently.

Java · Lucene90DocValuesProducer.java L1843 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1843`) · Lucene90DocValuesProducer.java L1874 (`java/core/src/java/org/apache/lucene/codecs/lucene90/Lucene90DocValuesProducer.java#L1874`)

Rust · terms_dict.rs L533 (`crates/lucene-codecs/src/terms_dict.rs#L533`) · terms_dict.rs L550 (`crates/lucene-codecs/src/terms_dict.rs#L550`) · terms_dict.rs L573 (`crates/lucene-codecs/src/terms_dict.rs#L573`) · terms_dict.rs L607 (`crates/lucene-codecs/src/terms_dict.rs#L607`)

## W0290-04 · Registered dictionary formats replace prior readers under the same name

P2 · primary · pending

Register a format sharing a built-in name. Subsequent lookup selects the registered implementation, including for old suffixes. Java keeps the first service for an existing name. Incompatible replacement may make existing segments unreadable.

**Limits** · Requires deliberate name collision. Existing bound readers need not change. Compatible wrappers may rely on this behavior.

**History** · Rust API explicitly documents replacement for foreign formats. No compatibility enforcement identified. (359f5273c)

**Follow-up** · Clarify process-wide registration lifetime and whether persisted names can be replaced.

Java · NamedSPILoader.java L70 (`java/core/src/java/org/apache/lucene/util/NamedSPILoader.java#L70`) · NamedSPILoader.java L102 (`java/core/src/java/org/apache/lucene/util/NamedSPILoader.java#L102`) · PostingsFormat.java L110 (`java/core/src/java/org/apache/lucene/codecs/PostingsFormat.java#L110`)

Rust · terms_dictionary.rs L149 (`crates/lucene-codecs/src/terms_dictionary.rs#L149`) · terms_dictionary.rs L170 (`crates/lucene-codecs/src/terms_dictionary.rs#L170`) · per_field_postings.rs L1240 (`crates/lucene-codecs/src/per_field_postings.rs#L1240`)

## W0290-05 · Format enumeration repeatedly filters the growing list

P2 · primary · pending

For R distinct nonbuiltin registrations all scans 4R plus R times R minus one divided by two prior names under a shared lock. Lookup scans R overrides. Java uses a name map and key view.

**Limits** · R is number of installed formats, independent of vocabulary. With four built-ins and few plugins practical overhead likely small. No known search scoring impact.

**History** · Small built-in registry with dynamic extensions introduced for foreign dictionaries. (359f5273c)

**Follow-up** · Only prioritize if registration count or routing profiles justify a keyed snapshot.

Java · NamedSPILoader.java L102 (`java/core/src/java/org/apache/lucene/util/NamedSPILoader.java#L102`) · NamedSPILoader.java L116 (`java/core/src/java/org/apache/lucene/util/NamedSPILoader.java#L116`)

Rust · terms_dictionary.rs L164 (`crates/lucene-codecs/src/terms_dictionary.rs#L164`) · terms_dictionary.rs L175 (`crates/lucene-codecs/src/terms_dictionary.rs#L175`) · terms_dictionary.rs L179 (`crates/lucene-codecs/src/terms_dictionary.rs#L179`) · per_field_postings.rs L1082 (`crates/lucene-codecs/src/per_field_postings.rs#L1082`) · per_field_postings.rs L1095 (`crates/lucene-codecs/src/per_field_postings.rs#L1095`)

## W0290-06 · Raw UniformSplit blocks avoid copying to per-reader scratch

P2 · primary · pending

Without a decoder Rust retains start and end and borrows block bytes. Java reads the complete block into scratch on a block change. This can reduce bytes copied on cold term seeks even when only a few lines are visited.

**Limits** · Whole-file backing still needed. Both reuse the current block and encoded Rust blocks still require decoding. No end-to-end speed claim.

**History** · Initial UniformSplit port targeted byte and seek parity for raw and encoded groups. No isolated copy-cost data. (154b220e1)

**Follow-up** · Separate raw and encoded dictionaries and account for backing bytes.

Java · BlockReader.java L453 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockReader.java#L453`) · BlockReader.java L455 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockReader.java#L455`)

Rust · block_reader.rs L64 (`crates/lucene-codecs/src/uniformsplit/block_reader.rs#L64`) · block_reader.rs L396 (`crates/lucene-codecs/src/uniformsplit/block_reader.rs#L396`) · block_reader.rs L401 (`crates/lucene-codecs/src/uniformsplit/block_reader.rs#L401`)

## W0291-01 · UniformSplit opening loads every field FST even with off-heap mode selected

P1 · cache · pending

Directly open a valid unencoded UniformSplit dictionary using default settings. Before any field is sought, Rust reads each FST prefix, copies its complete body and retains it with the field. A group with 128 MiB of aggregate FST bodies requires 128 MiB of owned payload even to inspect one field's document count. Java creates suppliers and uses file-backed stores lazily for this configuration.

**Limits** · Both ports checksum the entire dictionary on open. This is retained allocation and parsing, not a claim that Java avoids reading any dictionary bytes. The optional encoded path needs a decoded representation. The ordinary Rust adapter drops the direct reader after translation.

**History** · 154b220e1 explicitly recorded the eager dictionary tradeoff. bff714c77 shared reader infrastructure and ab8b69af9 supplies the owning FST read path. (154b220e1,bff714c77,ab8b69af9)

**Follow-up** · Retain file-backed dictionary slices and materialize a field on first seek. Honor the placement flag or expose the restriction to callers.

Java · UniformSplitPostingsFormat.java L81 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitPostingsFormat.java#L81`) · UniformSplitTermsReader.java L137 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsReader.java#L137`) · UniformSplitTermsReader.java L187 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsReader.java#L187`) · FSTDictionary.java L91 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/FSTDictionary.java#L91`) · FSTDictionary.java L148 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/FSTDictionary.java#L148`) · FSTDictionary.java L159 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/FSTDictionary.java#L159`)

Rust · mod.rs L63 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L63`) · mod.rs L269 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L269`) · mod.rs L376 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L376`) · reader.rs L108 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L108`) · reader.rs L121 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L121`) · reader.rs L192 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L192`) · dictionary.rs L86 (`crates/lucene-codecs/src/uniformsplit/dictionary.rs#L86`) · fst_util.rs L222 (`crates/lucene-codecs/src/fst_util.rs#L222`)

## W0291-02 · Registered UniformSplit open copies the block file and expands every term before conversion

P1 · cache · pending

Open one registered UniformSplit group with one million 128-byte keys distinct in their first eight bytes, one document per key. The adapter owns the entire .ustb while copying 128 MB of keys into DictionaryTerm entries. Each entry also has at least 80 bytes of logical fields on typical x64, counting vector header, frequencies and metadata. With no block encoder every key contributes at least 120 bytes to .ustb, so at least 328 MB coexist, excluding the input mapping and FSTs. Java exposes native terms readers.

**Limits** · Extends EX568 and EX805 to the built-in UniformSplit adapter. Excludes the later second block-tree construction from the simultaneous total. Direct format open alone omits the full enumeration. The module comment saying DirectoryReader does not open this format predates its registration.

**History** · 154b220e1 provided a direct module interface. 359f5273c added the registered conversion for common search and merge handling. (154b220e1,359f5273c)

**Follow-up** · Dispatch directly to a native reader or stream the dictionary conversion and update the module's routing description.

Java · UniformSplitPostingsFormat.java L132 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitPostingsFormat.java#L132`) · UniformSplitTermsReader.java L116 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsReader.java#L116`) · UniformSplitTermsReader.java L155 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsReader.java#L155`) · UniformSplitTerms.java L69 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTerms.java#L69`)

Rust · open_segment.rs L244 (`crates/lucene-search/src/directory_reader/open_segment.rs#L244`) · open_postings.rs L66 (`crates/lucene-search/src/directory_reader/open_postings.rs#L66`) · terms_dictionary.rs L158 (`crates/lucene-codecs/src/terms_dictionary.rs#L158`) · per_field_postings.rs L1175 (`crates/lucene-codecs/src/per_field_postings.rs#L1175`) · per_field_postings.rs L1245 (`crates/lucene-codecs/src/per_field_postings.rs#L1245`) · mod.rs L453 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L453`) · mod.rs L468 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L468`) · mod.rs L471 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L471`) · reader.rs L216 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L216`) · postings_writer.rs L1451 (`crates/lucene-codecs/src/postings_writer.rs#L1451`) · postings.rs L403 (`crates/lucene-codecs/src/postings.rs#L403`) · block_line.rs L79 (`crates/lucene-codecs/src/uniformsplit/block_line.rs#L79`)

## W0291-03 · UniformSplit field metadata lookup scans all earlier descriptors on write and open

P2 · cache · pending

One UniformSplit group containing 10000 distinct indexed fields and matching FieldInfos, each with a single posting. One field-by-number scan for every written or read field sums to 50005000 descriptor comparisons in each operation. Java resolves names through a map on write and numbers through an indexed array on read.

**Limits** · Extends EX576. Counts are source-level descriptor candidates independent of dictionary I/O and field-map insertion. No wall-clock ratio. A small field count has lower absolute cost.

**History** · 154b220e1 reused the shared FieldInfos lookup from the uniform-split serializer and writer. (154b220e1)

**Follow-up** · Share a numeric field index across codecs and avoid cloning unchanged FieldInfo contents on read.

Java · UniformSplitTermsWriter.java L275 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L275`) · FieldMetadata.java L243 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/FieldMetadata.java#L243`) · FieldInfos.java L331 (`java/core/src/java/org/apache/lucene/index/FieldInfos.java#L331`) · FieldInfos.java L345 (`java/core/src/java/org/apache/lucene/index/FieldInfos.java#L345`)

Rust · mod.rs L349 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L349`) · writer.rs L379 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L379`) · segment_state.rs L34 (`crates/lucene-codecs/src/segment_state.rs#L34`) · reader.rs L301 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L301`) · field_metadata.rs L141 (`crates/lucene-codecs/src/uniformsplit/field_metadata.rs#L141`) · field_infos.rs L553 (`crates/lucene-codecs/src/field_infos.rs#L553`)

## W0291-04 · UniformSplit field iteration orders supplementary characters differently

P2 · cache · pending

Use indexed field names U+E000 and U+10000. Rust field_names walks BTreeMap keys in UTF-8 order, U+E000 first. Java sorts the names by String natural order, placing the UTF-16 leading surrogate D800 of U+10000 before E000.

**Limits** · Direct reader enumeration only. Field membership is unchanged. The general Fields API makes no universal order promise. Related EX571 and EX803 concern other dictionaries.

**History** · 154b220e1 used an ordered Rust map to combine lookup and enumeration. bff714c77 retained this choice through reader refactoring. (154b220e1,bff714c77)

**Follow-up** · Where observable ordering parity matters, sort an iteration view using UTF-16 ordering.

Java · UniformSplitTermsReader.java L165 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsReader.java#L165`) · UniformSplitTermsReader.java L285 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsReader.java#L285`) · Fields.java L35 (`java/core/src/java/org/apache/lucene/index/Fields.java#L35`)

Rust · reader.rs L32 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L32`) · reader.rs L116 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L116`) · reader.rs L140 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L140`)

## W0291-05 · UniformSplit writes retain term-state columns for the entire field

P1 · cache · pending

A direct or registered UniformSplit write with 10 million singleton DOCS terms in one field first holds validation records and singleton slots, then appends a document file pointer for every term before calling the dictionary writer. At typical x64 widths of 32, 4 and 8 bytes this is 440000000 logical bytes, even though pending dictionary blocks are small. Java delivers a state per term and periodically flushes pending lines.

**Limits** · Extends EX549 and EX570. Exclude supplied inputs, FST and file storage, no addition across dictionary formats for the same field. The comparison concerns term states, not all memory needed to write a Java index.

**History** · 154b220e1 reused the postings writer for direct output. ac04e49f8 and 359f5273c support shared and routed dictionaries through the common interface. (154b220e1,ac04e49f8,359f5273c)

**Follow-up** · Include this format when introducing incremental validated term delivery.

Java · UniformSplitTermsWriter.java L321 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L321`) · UniformSplitTermsWriter.java L328 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L328`) · UniformSplitTermsWriter.java L332 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L332`) · BlockWriter.java L161 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockWriter.java#L161`)

Rust · mod.rs L349 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L349`) · mod.rs L437 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L437`) · writer.rs L387 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L387`) · postings_writer.rs L1721 (`crates/lucene-codecs/src/postings_writer.rs#L1721`) · postings_writer.rs L1893 (`crates/lucene-codecs/src/postings_writer.rs#L1893`) · postings_writer.rs L2012 (`crates/lucene-codecs/src/postings_writer.rs#L2012`) · postings_writer.rs L2410 (`crates/lucene-codecs/src/postings_writer.rs#L2410`) · blocktree_writer.rs L83 (`crates/lucene-codecs/src/blocktree_writer.rs#L83`)

## W0291-06 · UniformSplit intersection clones both key buffers when jumping after rejections

P2 · cache · pending

Use 100000 groups, each with 1000 common a bytes, four big-endian bytes giving group numbers from zero, then terminal byte 0 through 7. Set target 8 and delta 0. Intersect using a finite NORMAL binary DFA for that prefix, four arbitrary bytes and final byte 6. After the initial block each block rejects four terms, clones the current 1005-byte term and clones the next accepted key. It seeks within the same block because 6 exceeds the lookahead 4. Java borrows both keys around the common copy into its reusable seek buffer. This adds 200997990 bytes of logical copies over 99999 blocks.

**Limits** · Native intersection only. The finite language disables linear-state skipping. Exclude initial seek, ordinary allocation capacity and adapter conversion. No timing estimate.

**History** · 154b220e1 implemented the jump logic. 360f4e3ba retained this ownership pattern when changing automaton dispatch. (154b220e1,360f4e3ba)

**Follow-up** · Borrow the line reader's key and hand off the calculator's seek buffer until the next seek target is needed.

Java · IntersectBlockReader.java L265 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/IntersectBlockReader.java#L265`) · IntersectBlockReader.java L269 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/IntersectBlockReader.java#L269`) · IntersectBlockReader.java L276 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/IntersectBlockReader.java#L276`) · IntersectBlockReader.java L422 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/IntersectBlockReader.java#L422`) · IntersectBlockReader.java L427 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/IntersectBlockReader.java#L427`)

Rust · reader.rs L392 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L392`) · intersect.rs L14 (`crates/lucene-codecs/src/uniformsplit/intersect.rs#L14`) · intersect.rs L212 (`crates/lucene-codecs/src/uniformsplit/intersect.rs#L212`) · intersect.rs L218 (`crates/lucene-codecs/src/uniformsplit/intersect.rs#L218`) · intersect.rs L226 (`crates/lucene-codecs/src/uniformsplit/intersect.rs#L226`) · intersect.rs L266 (`crates/lucene-codecs/src/uniformsplit/intersect.rs#L266`) · intersect.rs L443 (`crates/lucene-codecs/src/uniformsplit/intersect.rs#L443`) · intersect.rs L447 (`crates/lucene-codecs/src/uniformsplit/intersect.rs#L447`) · writer.rs L153 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L153`) · compiled_automaton.rs L228 (`crates/lucene-util/src/automaton/compiled_automaton.rs#L228`)

## W0291-07 · Unencoded UniformSplit dictionary writes copy the FST body three times

P2 · cache · pending

For a field with a 64 MiB FST body, TypedFst clones the body into CompiledFst, serializes into a new buffer, then UniformSplit appends that buffer to its dictionary output. Three body transfers total 192 MiB cumulative. The original, cloned body and serialized temporary coexist during serialization. Java writes metadata and body directly to the dictionary output.

**Limits** · No block encoder. Exclude output capacity growth and file buffering. The clone can die before the final append. Related FST save costs in other formats are separate call sites.

**History** · 154b220e1 added the format, ac04e49f8 shared the dictionary machinery and 1dbed7c72 supplies the owning typed save API. (154b220e1,ac04e49f8,1dbed7c72)

**Follow-up** · Provide a borrowed save-into-output operation for unencoded dictionaries.

Java · UniformSplitTermsWriter.java L370 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L370`) · FSTDictionary.java L61 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/FSTDictionary.java#L61`) · FST.java L524 (`java/core/src/java/org/apache/lucene/util/fst/FST.java#L524`) · FST.java L526 (`java/core/src/java/org/apache/lucene/util/fst/FST.java#L526`)

Rust · writer.rs L419 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L419`) · dictionary.rs L66 (`crates/lucene-codecs/src/uniformsplit/dictionary.rs#L66`) · dictionary.rs L68 (`crates/lucene-codecs/src/uniformsplit/dictionary.rs#L68`) · fst_util.rs L170 (`crates/lucene-codecs/src/fst_util.rs#L170`) · fst_util.rs L306 (`crates/lucene-codecs/src/fst_util.rs#L306`) · fst_compiler.rs L1348 (`crates/lucene-codecs/src/fst_compiler.rs#L1348`)

## W0291-08 · UniformSplit native postings materialize both document and frequency arrays for a first-hit lookup

P2 · cache · pending

One native UniformSplit DOCS field with aa in all 10 million documents. Intersect with a NORMAL automaton accepting aa and ab. Asking for DocsOnly postings for aa still constructs ten million document IDs and ten million frequency entries, 80000000 logical bytes before using the first hit. Java delegates to a reusable postings cursor.

**Limits** · Extends EX553 and EX569. Exclude singletons and ordinary registered-reader conversion. An exhaustive consumer may benefit from contiguous arrays.

**History** · 154b220e1 used the materializing postings API for the direct block reader and its intersection wrapper. (154b220e1)

**Follow-up** · Offer an incremental postings cursor to native callers and keep eager collection opt-in.

Java · BlockReader.java L532 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockReader.java#L532`) · Lucene104PostingsReader.java L256 (`java/core/src/java/org/apache/lucene/codecs/lucene104/Lucene104PostingsReader.java#L256`)

Rust · intersect.rs L310 (`crates/lucene-codecs/src/uniformsplit/intersect.rs#L310`) · block_reader.rs L529 (`crates/lucene-codecs/src/uniformsplit/block_reader.rs#L529`) · reader.rs L434 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L434`) · postings.rs L898 (`crates/lucene-codecs/src/postings.rs#L898`) · postings.rs L1041 (`crates/lucene-codecs/src/postings.rs#L1041`) · postings.rs L1081 (`crates/lucene-codecs/src/postings.rs#L1081`)

## W0291-09 · UniformSplit validates the sum of block settings without integer overflow

P2 · cache · pending

Construct the format with target 2147483647 and delta 1, neither encoder nor decoder. Sign and ordering checks pass. Rust computes 2147483648 in a widened type and rejects the sum above 1000. Java's int sum wraps to -2147483648 so the upper-bound comparison passes.

**Limits** · Positive robustness difference on invalid configuration. This concerns the constructor validation only. No successful index-write claim.

**History** · 154b220e1 explicitly widened the sum for validation. (154b220e1)

**Follow-up** · Retain the widened check and distinguish invalid settings from ordinary format parity.

Java · UniformSplitPostingsFormat.java L104 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitPostingsFormat.java#L104`) · UniformSplitPostingsFormat.java L105 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitPostingsFormat.java#L105`) · UniformSplitTermsWriter.java L256 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L256`)

Rust · mod.rs L133 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L133`) · mod.rs L228 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L228`) · mod.rs L230 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L230`) · mod.rs L299 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L299`)

## W0291-10 · Both UniformSplit writers can accept settings that fail on a small final block

P2 · cache · pending

Target 2 and delta 1 pass constructor checks. A field containing a and ab finishes with two lines and distinguishing prefix lengths 1 and 2. The split search starts at index zero and keeps zero as the minimum, producing an empty first block. Rust returns IllegalArgument. Java fails the start assertion or tries to use the first key of an empty list.

**Limits** · Shared custom-setting limitation already documented by the Rust fixture. With a and b the tied minimum moves to index one in Rust. Default settings avoid this case.

**History** · 154b220e1 intentionally replaced the Java indexing failure with a recoverable error. Its comment about fewer than twice delta lines omits equality. (154b220e1)

**Follow-up** · Document the safe setting range and include the equality case in the explanation of failed splits.

Java · UniformSplitTermsWriter.java L249 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L249`) · BlockWriter.java L165 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockWriter.java#L165`) · BlockWriter.java L170 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockWriter.java#L170`) · BlockWriter.java L184 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockWriter.java#L184`) · BlockWriter.java L282 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockWriter.java#L282`)

Rust · mod.rs L299 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L299`) · mod.rs L222 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L222`) · writer.rs L166 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L166`) · writer.rs L204 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L204`) · writer.rs L219 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L219`) · tests.rs L476 (`crates/lucene-codecs/src/uniformsplit/tests.rs#L476`) · block_line.rs L18 (`crates/lucene-codecs/src/uniformsplit/block_line.rs#L18`)

## W0291-11 · UniformSplit writes reuse the supplied field count instead of rebuilding a bitmap

P2 · cache · pending

For 1000 singleton fields in 100 million documents with correct supplied counts, the Rust dictionary writer transfers each count through its field state. Java creates a maxDoc bitmap for each field and counts its bits for serialization. This represents 12500000 bytes per field, 12500000000 cumulative bitmap bytes and 1562500000 logical word visits for cardinality in that stage.

**Limits** · Positive conditional result. Rust requires the caller to compute the distinct document count. Exclude all upstream preparation and avoid treating sequential allocations as concurrent. Invalid caller counts are outside that contract.

**History** · 154b220e1 used the existing count supplied to the postings writer. (154b220e1)

**Follow-up** · Preserve count reuse and evaluate upstream count preparation separately when estimating the full indexing cost.

Java · UniformSplitTermsWriter.java L321 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L321`) · UniformSplitTermsWriter.java L359 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L359`) · FieldMetadata.java L88 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/FieldMetadata.java#L88`) · FieldMetadata.java L139 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/FieldMetadata.java#L139`) · FieldMetadata.java L223 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/FieldMetadata.java#L223`) · FixedBitSet.java L217 (`java/core/src/java/org/apache/lucene/util/FixedBitSet.java#L217`)

Rust · postings_writer.rs L519 (`crates/lucene-codecs/src/postings_writer.rs#L519`) · postings_writer.rs L1903 (`crates/lucene-codecs/src/postings_writer.rs#L1903`) · writer.rs L384 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L384`) · field_metadata.rs L41 (`crates/lucene-codecs/src/uniformsplit/field_metadata.rs#L41`) · field_metadata.rs L118 (`crates/lucene-codecs/src/uniformsplit/field_metadata.rs#L118`)

## W0292-01 · Opening a registered shared dictionary repeatedly decodes the same field states

P1 · conjunction · pending

Open a SharedTermsUniformSplit group with 1000 fields numbered 0 through 999, each containing the same 10000 unique 128-byte terms once in doc 0. NamedStUniformSplit.read iterates once per field. Each line scans all 1000 IDs and decodes states through the requested rank. That totals 10000000000 first-pass ID reads and 5005000000 repeated ID and state reads to emit 10000000 entries. The resulting dictionary also holds 1280000000 logical key bytes before block-tree conversion. Java opens one shared dictionary supplier and creates term views without this enumeration.

**Limits** · The source-level count includes one state probe per hit because the subsequent term_state call uses the cached state. Direct StUniformSplitPostingsFormat.open skips expansion. The cost recurs at group conversion, not per ordinary search on that converted group. Java clients deliberately enumerating all fields also pay sequential state decoding.

**History** · bff714c77 ported the shared line format. 359f5273c deliberately converted foreign groups to block trees to keep one dictionary type for consumers. No shared-line optimization is evident on this path. (bff714c77,359f5273c)

**Follow-up** · Use the existing union reader once and dispatch each state to its field, or retain the native shared producer. Bound transitional key storage when emitting a block tree.

Java · STUniformSplitTermsReader.java L99 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTermsReader.java#L99`) · STUniformSplitTermsReader.java L110 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTermsReader.java#L110`) · STUniformSplitTermsReader.java L118 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTermsReader.java#L118`) · STBlockLine.java L152 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STBlockLine.java#L152`) · STBlockLine.java L167 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STBlockLine.java#L167`) · STUniformSplitTerms.java L71 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTerms.java#L71`)

Rust · per_field_postings.rs L1174 (`crates/lucene-codecs/src/per_field_postings.rs#L1174`) · per_field_postings.rs L1245 (`crates/lucene-codecs/src/per_field_postings.rs#L1245`) · mod.rs L316 (`crates/lucene-codecs/src/uniformsplit/sharedterms/mod.rs#L316`) · mod.rs L319 (`crates/lucene-codecs/src/uniformsplit/sharedterms/mod.rs#L319`) · mod.rs L332 (`crates/lucene-codecs/src/uniformsplit/sharedterms/mod.rs#L332`) · block_reader.rs L42 (`crates/lucene-codecs/src/uniformsplit/sharedterms/block_reader.rs#L42`) · block_reader.rs L422 (`crates/lucene-codecs/src/uniformsplit/block_reader.rs#L422`) · block_reader.rs L445 (`crates/lucene-codecs/src/uniformsplit/block_reader.rs#L445`) · block_line.rs L148 (`crates/lucene-codecs/src/uniformsplit/sharedterms/block_line.rs#L148`) · block_line.rs L158 (`crates/lucene-codecs/src/uniformsplit/sharedterms/block_line.rs#L158`)

## W0292-02 · Shared-term flush materializes every term and field pair before encoding

P1 · conjunction · pending

Flush 100 fields with the same 100000 sorted terms each, one document per posting. The heap has 100 heads, yet term_major_inputs stores 10000000 singleton descriptors. The postings writer validates every descriptor into a second vector before writing any. On typical 64-bit layouts each descriptor occupies 32 bytes and each FieldStats slot has room for at least two 24-byte Vec headers, even for One. That is at least 800000000 logical bytes across these two vectors together. Java keeps heads and a group for one key and advances after writing the group.

**Limits** · This excludes original terms, postings, output files and block staging. The one-term variant avoids separate heap arrays per stats object. Counts are structural, not measured residency. The specialized shared merge writes one input at a time.

**History** · bff714c77 adapted heap order to a slice of inputs. 359f5273c connected the format to routed writes. ac04e49f8 added inline statistics for the incremental path but the grouped flush still validates the complete slice. (bff714c77,359f5273c,ac04e49f8)

**Follow-up** · Drive PostingsWriter incrementally from the field heap, retaining only the current group. Validate all inputs in a preliminary streaming pass if atomic errors are required.

Java · STUniformSplitTermsWriter.java L165 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTermsWriter.java#L165`) · STUniformSplitTermsWriter.java L171 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTermsWriter.java#L171`) · STUniformSplitTermsWriter.java L177 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTermsWriter.java#L177`) · STUniformSplitTermsWriter.java L192 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTermsWriter.java#L192`) · STUniformSplitTermsWriter.java L225 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTermsWriter.java#L225`)

Rust · mod.rs L160 (`crates/lucene-codecs/src/uniformsplit/sharedterms/mod.rs#L160`) · mod.rs L231 (`crates/lucene-codecs/src/uniformsplit/sharedterms/mod.rs#L231`) · mod.rs L234 (`crates/lucene-codecs/src/uniformsplit/sharedterms/mod.rs#L234`) · mod.rs L238 (`crates/lucene-codecs/src/uniformsplit/sharedterms/mod.rs#L238`) · mod.rs L297 (`crates/lucene-codecs/src/uniformsplit/sharedterms/mod.rs#L297`) · postings_writer.rs L516 (`crates/lucene-codecs/src/postings_writer.rs#L516`) · postings_writer.rs L1721 (`crates/lucene-codecs/src/postings_writer.rs#L1721`) · postings_writer.rs L1743 (`crates/lucene-codecs/src/postings_writer.rs#L1743`) · postings_writer.rs L2232 (`crates/lucene-codecs/src/postings_writer.rs#L2232`) · postings_writer.rs L2385 (`crates/lucene-codecs/src/postings_writer.rs#L2385`)

## W0292-03 · Shared-term flush checks every earlier field number for each new field

P2 · conjunction · pending

Call StUniformSplitPostingsFormat.write with 10000 valid distinct fields and one term in each. All input prefixes are searched before the heap walk. This yields 49995000 number comparisons even though there are only 10000 postings. Java obtains fields from its Fields iterator and associated metadata without pairwise duplicate checks at this stage.

**Limits** · This is the duplicate check alone. It excludes the constructor and downstream term-state field lookups, and remains cheap for narrow schemas. Rust accepts caller-supplied slices that warrant validation.

**History** · bff714c77 introduced the explicit duplicate check alongside conversion to term-major order. 359f5273c reused that writer in routed dictionaries. No reason for a prefix scan over a set was identified. (bff714c77,359f5273c)

**Follow-up** · Populate a set of seen field numbers or reuse a validated number-to-slot map.

Java · STUniformSplitTermsWriter.java L158 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTermsWriter.java#L158`) · STUniformSplitTermsWriter.java L182 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTermsWriter.java#L182`) · STUniformSplitTermsWriter.java L192 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTermsWriter.java#L192`) · FieldInfos.java L330 (`java/core/src/java/org/apache/lucene/index/FieldInfos.java#L330`)

Rust · mod.rs L160 (`crates/lucene-codecs/src/uniformsplit/sharedterms/mod.rs#L160`) · mod.rs L208 (`crates/lucene-codecs/src/uniformsplit/sharedterms/mod.rs#L208`) · mod.rs L211 (`crates/lucene-codecs/src/uniformsplit/sharedterms/mod.rs#L211`) · mod.rs L232 (`crates/lucene-codecs/src/uniformsplit/sharedterms/mod.rs#L232`)

## W0292-04 · Shared merge searches target field metadata twice for each active field on every term

P1 · conjunction · pending

Use the public specialized merge with one unsorted shared source, an identity map and 10000 matching target fields each containing the same 1000 terms. For each union term all targets are located by linear name scan and then by linear number scan. Each complete pass across all fields costs 50005000 comparisons irrespective of field order. This produces 50005000000 name tests plus 50005000000 number tests. Java prepares a hash map of merging field iterators and reuses already associated field metadata.

**Limits** · The name count is equality calls, not character comparisons. This excludes target sorting, subsequent add_term_states lookup and ordinary registered conversion. Foreign or index-sorted inputs take the caller fallback.

**History** · ac04e49f8 added the specialized merge. It reuses source lists and visits active fields but resolves names and numbers again on each key. (ac04e49f8)

**Follow-up** · Map each source field to its retained target metadata once during setup. Group contributions by compact target index and preserve ascending target-number output.

Java · STUniformSplitTermsWriter.java L352 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTermsWriter.java#L352`) · STUniformSplitTermsWriter.java L377 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTermsWriter.java#L377`) · STUniformSplitTermsWriter.java L398 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTermsWriter.java#L398`) · STUniformSplitTermsWriter.java L409 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTermsWriter.java#L409`) · FieldInfos.java L330 (`java/core/src/java/org/apache/lucene/index/FieldInfos.java#L330`) · FieldInfos.java L345 (`java/core/src/java/org/apache/lucene/index/FieldInfos.java#L345`)

Rust · merge.rs L208 (`crates/lucene-codecs/src/uniformsplit/sharedterms/merge.rs#L208`) · merge.rs L301 (`crates/lucene-codecs/src/uniformsplit/sharedterms/merge.rs#L301`) · merge.rs L308 (`crates/lucene-codecs/src/uniformsplit/sharedterms/merge.rs#L308`) · merge.rs L326 (`crates/lucene-codecs/src/uniformsplit/sharedterms/merge.rs#L326`) · segment_state.rs L33 (`crates/lucene-codecs/src/segment_state.rs#L33`) · field_infos.rs L552 (`crates/lucene-codecs/src/field_infos.rs#L552`) · field_infos.rs L557 (`crates/lucene-codecs/src/field_infos.rs#L557`)

## W0292-05 · A single common positional term can dominate a shared merge's working memory

P1 · conjunction · pending

Call the specialized shared merge with one source, identity map, 10000000 documents and one position of a common term in every document. At the last occurrence the decoder still holds source documents and frequencies, mapped pairs, wanted indices and occurrence ranges, respectively 8, 8, 8 and 16 bytes per document on 64-bit systems. A position vector per destination document adds a typical 24-byte header and 4 bytes of logical data each. Together that is 680000000 logical bytes before capacities, allocator overhead, maps or output. Java remaps through reusable postings iterators and forwards occurrence calls directly.

**Limits** · This is one source and one field with no offsets, payloads or deletes. It requires needs_index_sort false and shared readers. It does not assume ordinary IndexWriter uses this specialized API. Streaming inputs bound work across terms but the heaviest current term still matters.

**History** · ac04e49f8 introduced the merge with direct payload callbacks and explicit buffering of the current term and field to fit the Rust postings writer. (ac04e49f8)

**Follow-up** · Feed remapped documents and occurrences directly to a block writer or use bounded batches with persistent position and skip state.

Java · STMergingTermsEnum.java L130 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STMergingTermsEnum.java#L130`) · STMergingTermsEnum.java L164 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STMergingTermsEnum.java#L164`) · STMergingTermsEnum.java L194 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STMergingTermsEnum.java#L194`) · STMergingTermsEnum.java L222 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STMergingTermsEnum.java#L222`) · STMergingBlockReader.java L96 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STMergingBlockReader.java#L96`) · Lucene104PostingsReader.java L256 (`java/core/src/java/org/apache/lucene/codecs/lucene104/Lucene104PostingsReader.java#L256`)

Rust · merge.rs L86 (`crates/lucene-codecs/src/uniformsplit/sharedterms/merge.rs#L86`) · merge.rs L98 (`crates/lucene-codecs/src/uniformsplit/sharedterms/merge.rs#L98`) · merge.rs L131 (`crates/lucene-codecs/src/uniformsplit/sharedterms/merge.rs#L131`) · merge.rs L168 (`crates/lucene-codecs/src/uniformsplit/sharedterms/merge.rs#L168`) · merge.rs L170 (`crates/lucene-codecs/src/uniformsplit/sharedterms/merge.rs#L170`) · merge.rs L174 (`crates/lucene-codecs/src/uniformsplit/sharedterms/merge.rs#L174`) · merge.rs L327 (`crates/lucene-codecs/src/uniformsplit/sharedterms/merge.rs#L327`) · postings.rs L1874 (`crates/lucene-codecs/src/postings.rs#L1874`) · postings.rs L2093 (`crates/lucene-codecs/src/postings.rs#L2093`) · postings.rs L2130 (`crates/lucene-codecs/src/postings.rs#L2130`) · postings.rs L2643 (`crates/lucene-codecs/src/postings.rs#L2643`) · postings.rs L2785 (`crates/lucene-codecs/src/postings.rs#L2785`)

## W0292-06 · Shared line lookup trades temporary ID arrays for repeated variable-length decoding and field searches

P2 · conjunction · pending

Seek a term shared by fields 0 through 9999 on 10000 fresh direct readers for field 9999 over one opened group. Each successful probe decodes 10000 IDs twice, plus 10000 term states with binary field searches. Java decodes IDs only once into an int array and uses indexed number lookup while visiting the same states. Rust avoids 400000000 cumulative bytes of temporary ID array payload but adds 100000000 variable-length ID reads and logarithmic resolution per state.

**Limits** · This is a CPU and allocation tradeoff, not a timing prediction. The second traversal stops at the target, misses can return early and single-field tags avoid the two traversals. Distinct from the registered adapter expanding every field on open.

**History** · bff714c77 documents the choice to avoid allocating from a serialized count. Its seek comparison does not isolate the wide-field case. (bff714c77)

**Follow-up** · Consider a bounded reusable ID scratch space and a dense field lookup for compact number ranges. Keep the current fallback for sparse numbers or unusually wide lines.

Java · STBlockLine.java L152 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STBlockLine.java#L152`) · STBlockLine.java L166 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STBlockLine.java#L166`) · STBlockLine.java L173 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STBlockLine.java#L173`) · STBlockLine.java L227 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STBlockLine.java#L227`) · FieldInfos.java L341 (`java/core/src/java/org/apache/lucene/index/FieldInfos.java#L341`) · FieldInfos.java L345 (`java/core/src/java/org/apache/lucene/index/FieldInfos.java#L345`)

Rust · mod.rs L49 (`crates/lucene-codecs/src/uniformsplit/sharedterms/mod.rs#L49`) · block_line.rs L86 (`crates/lucene-codecs/src/uniformsplit/sharedterms/block_line.rs#L86`) · block_line.rs L93 (`crates/lucene-codecs/src/uniformsplit/sharedterms/block_line.rs#L93`) · block_line.rs L109 (`crates/lucene-codecs/src/uniformsplit/sharedterms/block_line.rs#L109`) · block_line.rs L148 (`crates/lucene-codecs/src/uniformsplit/sharedterms/block_line.rs#L148`) · block_line.rs L159 (`crates/lucene-codecs/src/uniformsplit/sharedterms/block_line.rs#L159`) · block_reader.rs L75 (`crates/lucene-codecs/src/uniformsplit/sharedterms/block_reader.rs#L75`)

## W0293-01 · Shared writer resolves field by linear search per callback

P1 · primary · pending

Java carries field metadata with the cursor. Rust scans from zero for each single-term callback. At 1000 fields with 1000 callbacks each that is 500500000 number comparisons, worse when active fields cluster at the end.

**Limits** · Multi-term callbacks amortize lookup and small groups can favor contiguous scans. Cost is on writes and merges, with indirect contention for searches.

**History** · Shared format introduction prioritizes byte parity. No documented reason for repeated resolution. (bff714c77)

**Follow-up** · Check callback sizes at both entry points and whether cursors can retain a stable metadata index.

Java · STUniformSplitTermsWriter.java L232 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTermsWriter.java#L232`) · STUniformSplitTermsWriter.java L238 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTermsWriter.java#L238`)

Rust · writer.rs L159 (`crates/lucene-codecs/src/uniformsplit/sharedterms/writer.rs#L159`) · mod.rs L238 (`crates/lucene-codecs/src/uniformsplit/sharedterms/mod.rs#L238`) · postings_writer.rs L1899 (`crates/lucene-codecs/src/postings_writer.rs#L1899`) · merge.rs L353 (`crates/lucene-codecs/src/uniformsplit/sharedterms/merge.rs#L353`)

## W0293-02 · Sparse shared blocks revisit every field at flush

P2 · primary · pending

Java tracks touched metadata in a set. Rust takes every flag per block. 100000 blocks each touching one of 10000 fields require one billion flag visits despite only 100000 updates.

**Limits** · Dense blocks avoid hashing and Java set capacity may stay large after a dense block. No direct reader cost.

**History** · Introduced with shared writer without density rationale. (bff714c77)

**Follow-up** · Compare touched field count to group width and evaluate a touched list alongside flags.

Java · STBlockWriter.java L52 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STBlockWriter.java#L52`) · STBlockWriter.java L109 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STBlockWriter.java#L109`) · STBlockWriter.java L115 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STBlockWriter.java#L115`)

Rust · writer.rs L52 (`crates/lucene-codecs/src/uniformsplit/sharedterms/writer.rs#L52`)

## W0293-03 · Shared metadata initialization repeats segment field scans

P2 · primary · pending

For F requested fields in an F-field segment the lookup chain can visit F times (F+1) divided by two entries. Java has indexed number lookup. Paid before term processing even for tiny segments.

**Limits** · Small groups may avoid index allocation. A dense table can waste memory on sparse numbers. No query execution path implicated.

**History** · Writer adopts existing lookup helper without an explicit complexity tradeoff. (bff714c77)

**Follow-up** · Trace repeated segment setup and consider reusing a sparse number map.

Java · FieldInfos.java L345 (`java/core/src/java/org/apache/lucene/index/FieldInfos.java#L345`) · STUniformSplitTermsWriter.java L185 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTermsWriter.java#L185`)

Rust · writer.rs L124 (`crates/lucene-codecs/src/uniformsplit/sharedterms/writer.rs#L124`) · segment_state.rs L34 (`crates/lucene-codecs/src/segment_state.rs#L34`) · field_infos.rs L553 (`crates/lucene-codecs/src/field_infos.rs#L553`)

## W0293-04 · Shared last terms retain separate field buffers

P2 · primary · pending

Java shares the copied term reference across participants. Rust extends each last term separately. A common final 1024-byte term in 1000 fields retains about 1 MB of payload before serialization and each shared occurrence adds copy traffic.

**Limits** · Reusable buffers avoid frequent allocation. Disjoint terms reduce sharing benefit. On-disk per-field representation and query semantics unchanged.

**History** · Ownership chosen in initial port without explicit comparison. (bff714c77)

**Follow-up** · Verify alias lifetime through metadata serialization and compare low and high overlap workloads.

Java · STUniformSplitTermsWriter.java L173 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTermsWriter.java#L173`) · STUniformSplitTermsWriter.java L238 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/sharedterms/STUniformSplitTermsWriter.java#L238`) · FieldMetadata.java L183 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/FieldMetadata.java#L183`)

Rust · writer.rs L185 (`crates/lucene-codecs/src/uniformsplit/sharedterms/writer.rs#L185`) · writer.rs L192 (`crates/lucene-codecs/src/uniformsplit/sharedterms/writer.rs#L192`) · writer.rs L226 (`crates/lucene-codecs/src/uniformsplit/sharedterms/writer.rs#L226`)

## W0293-05 · Backward dictionary fixture accepts silent exhaustion

P2 · primary · pending

On the damaged dictionary a successful empty intersection skips the assertion just like an error. Five arbitrary results also pass instead of exact k150 through k190 in steps of ten.

**Limits** · A test gap only. Corrupt input may legitimately be rejected. No demonstrated valid query loss.

**History** · Initial fixture allows rejection or correct traversal but conflates outcomes. (154b220e1)

**Follow-up** · Distinguish error from clean EOF and check ordered terms on success.

Java · IntersectBlockReader.java L110 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/IntersectBlockReader.java#L110`)

Rust · tests.rs L762 (`crates/lucene-codecs/src/uniformsplit/tests.rs#L762`) · tests.rs L784 (`crates/lucene-codecs/src/uniformsplit/tests.rs#L784`) · tests.rs L793 (`crates/lucene-codecs/src/uniformsplit/tests.rs#L793`)

## W0293-06 · Injected encoder failure misses dictionary stage

P2 · primary · pending

Always failing encoder stops the one-term case during block emission. Empty input omits the field and reaches metadata without a dictionary. Neither establishes dictionary failure propagation.

**Limits** · Local coverage gap only. Separate adapter checks may cover error conversion.

**History** · Original comment names all three stages without selecting an invocation. (154b220e1)

**Follow-up** · Inspect a failure after successful block encoding and require dictionary-specific context.

Java · UniformSplitTermsWriter.java L145 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L145`)

Rust · tests.rs L57 (`crates/lucene-codecs/src/uniformsplit/tests.rs#L57`) · tests.rs L491 (`crates/lucene-codecs/src/uniformsplit/tests.rs#L491`) · writer.rs L277 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L277`) · writer.rs L419 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L419`)

## W0294-01 · Accepted UniformSplit settings can fail on a two-term final block in both implementations

P2 · index_review · pending

Target three and delta two with sorted singleton terms a and b passes validation. Two pending lines fall below the five-line trigger but exceed target minus delta. Finalization computes two minus four and returns IllegalArgument. Java fails an assertion or accesses a negative index. For target two, delta one and terms a and ab the distinguishing lengths one and two select index zero, leaving an empty head.

**Limits** · Nondefault settings only. The second witness depends on the prefixes. Defaults 32 and three avoid both.

**History** · The port explicitly preserves the cut rule and returns typed errors for unsafe cuts. The later in-place shift optimization retained it. (154b220e1,83d4d9810)

**Follow-up** · Reject unsupported combinations earlier or specify a tail fallback. Include both negative and zero starts.

Java · UniformSplitTermsWriter.java L241 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L241`) · UniformSplitTermsWriter.java L249 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L249`) · UniformSplitTermsWriter.java L256 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L256`) · BlockWriter.java L165 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockWriter.java#L165`) · BlockWriter.java L170 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockWriter.java#L170`) · BlockWriter.java L171 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockWriter.java#L171`) · BlockWriter.java L176 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockWriter.java#L176`) · BlockWriter.java L185 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockWriter.java#L185`) · BlockWriter.java L282 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockWriter.java#L282`)

Rust · mod.rs L70 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L70`) · mod.rs L211 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L211`) · mod.rs L222 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L222`) · mod.rs L229 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L229`) · mod.rs L299 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L299`) · writer.rs L153 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L153`) · writer.rs L166 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L166`) · writer.rs L190 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L190`) · writer.rs L204 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L204`) · writer.rs L219 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L219`) · writer.rs L410 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L410`)

## W0294-02 · UniformSplit copies each pending term again to remember its key

P2 · index_review · pending

For one million sorted 128-byte keys, Rust owns a pending-line copy and refills last_term from it. The latter accounts for 128000000 key bytes copied cumulatively plus a 128-byte clone for metadata. Java deep-copies once for the line and references that object in both places.

**Limits** · Refilling can reuse capacity. This counts copies, not one million extra allocations or a second whole-field buffer.

**History** · 83d4d9810 cites refilling the remembered term and shifting leftover lines in place. A distinct key buffer remains. (154b220e1,83d4d9810)

**Follow-up** · Use the last pending line as predecessor where possible and preserve a separate key only when the final line was fully drained.

Java · UniformSplitTermsWriter.java L328 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L328`) · UniformSplitTermsWriter.java L331 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L331`) · UniformSplitTermsWriter.java L332 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L332`) · UniformSplitTermsWriter.java L340 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L340`) · BlockWriter.java L134 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockWriter.java#L134`) · BlockWriter.java L135 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockWriter.java#L135`) · BlockWriter.java L136 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockWriter.java#L136`)

Rust · writer.rs L145 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L145`) · writer.rs L148 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L148`) · writer.rs L150 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L150`) · writer.rs L152 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L152`) · writer.rs L392 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L392`) · writer.rs L394 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L394`) · writer.rs L409 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L409`) · writer.rs L416 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L416`)

## W0294-03 · UniformSplit write rescans field metadata for each field number

P2 · index_review · pending

For 10000 distinct contiguous fields written once in one group, one singleton term each, the callback searches a slice from the start per field. It visits 50005000 field-number entries. Java resolves each iterated field via the FieldInfos name map.

**Limits** · One lookup per field. Small groups can hide this cost. Other indexing work is separate.

**History** · The module port consumes prebuilt postings states keyed by number and resolves through SegmentWriteState. (154b220e1)

**Follow-up** · Provide a shared number-to-field index with support for sparse numbering.

Java · UniformSplitTermsWriter.java L271 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L271`) · UniformSplitTermsWriter.java L275 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L275`) · FieldInfos.java L330 (`java/core/src/java/org/apache/lucene/index/FieldInfos.java#L330`) · FieldInfos.java L331 (`java/core/src/java/org/apache/lucene/index/FieldInfos.java#L331`)

Rust · mod.rs L349 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L349`) · mod.rs L356 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L356`) · writer.rs L376 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L376`) · writer.rs L379 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L379`) · segment_state.rs L33 (`crates/lucene-codecs/src/segment_state.rs#L33`) · segment_state.rs L34 (`crates/lucene-codecs/src/segment_state.rs#L34`) · field_infos.rs L552 (`crates/lucene-codecs/src/field_infos.rs#L552`) · field_infos.rs L553 (`crates/lucene-codecs/src/field_infos.rs#L553`)

## W0294-04 · UniformSplit can skip reconstructing the document bitmap when counts are known

P2 · index_review · pending

For maxDoc 100000000 and 1000 singleton fields each on document zero with known doc_count one, Java allocates 1562500 bitmap words per field then counts them at metadata emission. That is 12500000000 logical bytes allocated and 1562500000 word visits cumulatively. Rust consumes the count directly.

**Limits** · A caller responsible for distinct counts could pay similar costs upstream. An incorrect count of one for a term on both documents of a two-document segment satisfies range checks but violates the input contract.

**History** · The writer documents caller responsibility and supplies the count via its dictionary callback. (154b220e1)

**Follow-up** · Retain the known-count option and verify producer counts. Compare complete construction costs before inferring a timing advantage.

Java · UniformSplitTermsWriter.java L321 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L321`) · UniformSplitTermsWriter.java L358 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L358`) · FieldMetadata.java L88 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/FieldMetadata.java#L88`) · FieldMetadata.java L139 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/FieldMetadata.java#L139`) · FieldMetadata.java L223 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/FieldMetadata.java#L223`) · FixedBitSet.java L150 (`java/core/src/java/org/apache/lucene/util/FixedBitSet.java#L150`) · FixedBitSet.java L220 (`java/core/src/java/org/apache/lucene/util/FixedBitSet.java#L220`) · FixedBitSet.java L221 (`java/core/src/java/org/apache/lucene/util/FixedBitSet.java#L221`)

Rust · mod.rs L349 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L349`) · mod.rs L356 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L356`) · writer.rs L384 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L384`) · writer.rs L417 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L417`) · postings_writer.rs L519 (`crates/lucene-codecs/src/postings_writer.rs#L519`) · postings_writer.rs L523 (`crates/lucene-codecs/src/postings_writer.rs#L523`) · postings_writer.rs L1903 (`crates/lucene-codecs/src/postings_writer.rs#L1903`) · field_metadata.rs L47 (`crates/lucene-codecs/src/uniformsplit/field_metadata.rs#L47`) · field_metadata.rs L118 (`crates/lucene-codecs/src/uniformsplit/field_metadata.rs#L118`) · field_metadata.rs L161 (`crates/lucene-codecs/src/uniformsplit/field_metadata.rs#L161`) · field_metadata.rs L168 (`crates/lucene-codecs/src/uniformsplit/field_metadata.rs#L168`) · reader.rs L343 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L343`)

## W0294-05 · Completed UniformSplit blocks stay in memory until file finalization

P2 · index_review · pending

Use the plain format with one million 128-byte singleton terms, the first three bytes their big-endian ordinal and the rest fixed. Adjacent keys share at most two bytes. At least 126000000 key bytes alone accumulate in block_output even as individual blocks drain. Java can send each block directly to a file-backed output.

**Limits** · Excludes dictionary, postings state and source input. Byte-returning APIs intentionally own both files. In-memory Java directories may also retain file bytes.

**History** · The module-level port returns complete file vectors. Later allocation work addressed pending-block reuse. (154b220e1,83d4d9810)

**Follow-up** · Enable streaming completed blocks and dictionary bytes while tracking output offsets and checksums.

Java · UniformSplitTermsWriter.java L204 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L204`) · UniformSplitTermsWriter.java L211 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/UniformSplitTermsWriter.java#L211`) · BlockWriter.java L228 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockWriter.java#L228`) · BlockWriter.java L229 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockWriter.java#L229`)

Rust · mod.rs L336 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L336`) · mod.rs L358 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L358`) · writer.rs L273 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L273`) · writer.rs L274 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L274`) · writer.rs L319 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L319`) · writer.rs L320 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L320`) · writer.rs L338 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L338`) · writer.rs L404 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L404`) · writer.rs L445 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L445`) · block_line.rs L60 (`crates/lucene-codecs/src/uniformsplit/block_line.rs#L60`) · block_line.rs L80 (`crates/lucene-codecs/src/uniformsplit/block_line.rs#L80`)

## W0294-06 · Custom UniformSplit encoder output can exceed its signed length prefix

P2 · index_review · pending

On a 64-bit host with sufficient memory, let a custom encoder reversibly pad the sole block in a one-term field to 2147483648 bytes while keeping dictionary and metadata encoding small. Rust casts the size to a negative i32 and appends the bytes. Reading the block rejects the negative length before invoking its decoder. Java checks the size with Math.toIntExact.

**Limits** · Extreme custom extension input only, assuming allocation and output construction complete. No ordinary raw block is implicated.

**History** · The port exposes whole encoded vectors and casts their length for the Java vint format. No reason to omit the bound was found. (154b220e1,ac04e49f8)

**Follow-up** · Check the signed size before writing the prefix. Exercise conversion boundaries without multi-gigabyte allocations.

Java · BlockWriter.java L231 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockWriter.java#L231`) · BlockWriter.java L232 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockWriter.java#L232`) · BlockWriter.java L233 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockWriter.java#L233`) · BlockWriter.java L234 (`java/codecs/src/java/org/apache/lucene/codecs/uniformsplit/BlockWriter.java#L234`)

Rust · mod.rs L171 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L171`) · mod.rs L176 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L176`) · writer.rs L277 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L277`) · writer.rs L278 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L278`) · writer.rs L279 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L279`) · block_reader.rs L392 (`crates/lucene-codecs/src/uniformsplit/block_reader.rs#L392`) · block_reader.rs L393 (`crates/lucene-codecs/src/uniformsplit/block_reader.rs#L393`) · block_reader.rs L394 (`crates/lucene-codecs/src/uniformsplit/block_reader.rs#L394`)

## W0294-07 · Different floating-point reduction orders can reverse a maximum inner product ranking

P1 · index_review · pending

Query with 24 ones. Set candidate A to 2^25, 1 and minus 2^25 at zero-based indices 0,1,8 with all others zero. B has only 0.5 at index zero. Java DefaultVectorUtilSupport sums sequentially at length 24, loses the unit and returns dots zero and 0.5. Rust scalar specification and AVX2 group indices zero and eight together, cancelling before the separate unit enters. Dots are one and 0.5. Scores become 2 and 1.5 instead of 1 and 1.5. Exact top one changes.

**Limits** · All components are finite and maximum inner product does not require normalization. This compares the Java default scalar provider, not every Java SIMD provider. Rust is closer to the exact sum here. The issue is cross-provider reproducibility, not proof of inferior accuracy.

**History** · The performance work chose parallel accumulators and a short-vector cutoff to follow a vectorized reduction. Ordinary small-error comparisons do not cover catastrophic cancellation. (7867edc49,72d1c77fb)

**Follow-up** · Keep an explicit cancellation case in a provider-aware parity suite and document whether exact ranking agreement with the Java scalar provider is required.

Java · DefaultFlatVectorScorer.java L187 (`java/core/src/java/org/apache/lucene/codecs/hnsw/DefaultFlatVectorScorer.java#L187`) · VectorSimilarityFunction.java L91 (`java/core/src/java/org/apache/lucene/index/VectorSimilarityFunction.java#L91`) · VectorSimilarityFunction.java L92 (`java/core/src/java/org/apache/lucene/index/VectorSimilarityFunction.java#L92`) · DefaultVectorUtilSupport.java L44 (`java/core/src/java/org/apache/lucene/internal/vectorization/DefaultVectorUtilSupport.java#L44`) · DefaultVectorUtilSupport.java L59 (`java/core/src/java/org/apache/lucene/internal/vectorization/DefaultVectorUtilSupport.java#L59`) · DefaultVectorUtilSupport.java L60 (`java/core/src/java/org/apache/lucene/internal/vectorization/DefaultVectorUtilSupport.java#L60`) · VectorUtil.java L418 (`java/core/src/java/org/apache/lucene/util/VectorUtil.java#L418`)

Rust · vectors.rs L308 (`crates/lucene-codecs/src/vectors.rs#L308`) · vectors.rs L310 (`crates/lucene-codecs/src/vectors.rs#L310`) · vectors.rs L434 (`crates/lucene-codecs/src/vectors.rs#L434`) · vectors.rs L435 (`crates/lucene-codecs/src/vectors.rs#L435`) · vectors.rs L1538 (`crates/lucene-codecs/src/vectors.rs#L1538`) · vectors.rs L1540 (`crates/lucene-codecs/src/vectors.rs#L1540`) · simd.rs L278 (`crates/lucene-util/src/simd.rs#L278`) · simd.rs L285 (`crates/lucene-util/src/simd.rs#L285`) · simd.rs L301 (`crates/lucene-util/src/simd.rs#L301`) · simd.rs L851 (`crates/lucene-util/src/simd.rs#L851`) · simd.rs L853 (`crates/lucene-util/src/simd.rs#L853`) · simd.rs L857 (`crates/lucene-util/src/simd.rs#L857`) · simd.rs L1058 (`crates/lucene-util/src/simd.rs#L1058`) · simd.rs L1061 (`crates/lucene-util/src/simd.rs#L1061`) · simd.rs L1064 (`crates/lucene-util/src/simd.rs#L1064`)

## W0294-08 · A nonzero float vector can trigger the zero-norm cosine guard

P2 · index_review · pending

Compare query [1] with stored [2^-80]. Both are finite and nonzero under the field checks. The stored squared norm 2^-160 rounds to float zero while the dot remains 2^-80. Rust returns cosine zero, score 0.5. The Java scalar denominator is zero, yielding positive infinity with assertions disabled or failing the finite assertion when enabled. A normal aligned vector scores one in either implementation.

**Limits** · The correct mathematical cosine is one. This is an extreme dynamic-range difference for nonzero input, independent of deliberate handling of literal zeros. Normalized inputs avoid it.

**History** · The port deliberately returns zero to keep heap comparisons ordered. The cached query-norm version retained the same guard. (eb76a889c,72d1c77fb)

**Follow-up** · Consider rescaling or recomputing tiny norms in wider arithmetic on the zero-norm branch. Preserve the chosen literal-zero policy.

Java · KnnFloatVectorField.java L53 (`java/core/src/java/org/apache/lucene/document/KnnFloatVectorField.java#L53`) · KnnFloatVectorField.java L105 (`java/core/src/java/org/apache/lucene/document/KnnFloatVectorField.java#L105`) · VectorUtil.java L469 (`java/core/src/java/org/apache/lucene/util/VectorUtil.java#L469`) · VectorUtil.java L471 (`java/core/src/java/org/apache/lucene/util/VectorUtil.java#L471`) · DefaultVectorUtilSupport.java L99 (`java/core/src/java/org/apache/lucene/internal/vectorization/DefaultVectorUtilSupport.java#L99`) · DefaultVectorUtilSupport.java L101 (`java/core/src/java/org/apache/lucene/internal/vectorization/DefaultVectorUtilSupport.java#L101`) · DefaultVectorUtilSupport.java L103 (`java/core/src/java/org/apache/lucene/internal/vectorization/DefaultVectorUtilSupport.java#L103`) · VectorUtil.java L89 (`java/core/src/java/org/apache/lucene/util/VectorUtil.java#L89`) · VectorSimilarityFunction.java L75 (`java/core/src/java/org/apache/lucene/index/VectorSimilarityFunction.java#L75`)

Rust · vectors.rs L329 (`crates/lucene-codecs/src/vectors.rs#L329`) · vectors.rs L330 (`crates/lucene-codecs/src/vectors.rs#L330`) · vectors.rs L339 (`crates/lucene-codecs/src/vectors.rs#L339`) · vectors.rs L340 (`crates/lucene-codecs/src/vectors.rs#L340`) · vectors.rs L399 (`crates/lucene-codecs/src/vectors.rs#L399`) · vectors.rs L433 (`crates/lucene-codecs/src/vectors.rs#L433`) · vectors.rs L1540 (`crates/lucene-codecs/src/vectors.rs#L1540`) · vectors.rs L2319 (`crates/lucene-codecs/src/vectors.rs#L2319`) · tests.rs L217 (`crates/lucene-codecs/src/vectors/tests.rs#L217`) · column.rs L525 (`crates/lucene-index/src/document/column.rs#L525`) · column.rs L527 (`crates/lucene-index/src/document/column.rs#L527`)

## W0294-09 · A reusable flat cosine scorer computes the query norm once

P2 · index_review · pending

For a fixed ordinary float cosine query scored against one million 768-component rows, Java’s default scorer asks for both norms per candidate. Rust’s reusable scorer supplies a stored query norm and computes only the candidate norm and dot. This removes 768000000 per-candidate query-square contributions in exchange for one query setup pass.

**Limits** · Source-level arithmetic only. The setup computes cosine parts even for other similarities and may not pay off for short scans. The separate exhaustive_search loop uses the generic score method and does not get this benefit.

**History** · 72d1c77fb explicitly moved query-norm work to scorer construction or retargeting and retained the same candidate summation layout. (72d1c77fb)

**Follow-up** · Preserve caching for long cosine scans and consider avoiding setup for other similarities. Check exhaustive callers separately.

Java · DefaultFlatVectorScorer.java L177 (`java/core/src/java/org/apache/lucene/codecs/hnsw/DefaultFlatVectorScorer.java#L177`) · DefaultFlatVectorScorer.java L187 (`java/core/src/java/org/apache/lucene/codecs/hnsw/DefaultFlatVectorScorer.java#L187`) · VectorSimilarityFunction.java L75 (`java/core/src/java/org/apache/lucene/index/VectorSimilarityFunction.java#L75`) · DefaultVectorUtilSupport.java L84 (`java/core/src/java/org/apache/lucene/internal/vectorization/DefaultVectorUtilSupport.java#L84`) · DefaultVectorUtilSupport.java L85 (`java/core/src/java/org/apache/lucene/internal/vectorization/DefaultVectorUtilSupport.java#L85`) · DefaultVectorUtilSupport.java L86 (`java/core/src/java/org/apache/lucene/internal/vectorization/DefaultVectorUtilSupport.java#L86`)

Rust · vectors.rs L326 (`crates/lucene-codecs/src/vectors.rs#L326`) · vectors.rs L328 (`crates/lucene-codecs/src/vectors.rs#L328`) · vectors.rs L2303 (`crates/lucene-codecs/src/vectors.rs#L2303`) · vectors.rs L2304 (`crates/lucene-codecs/src/vectors.rs#L2304`) · vectors.rs L2318 (`crates/lucene-codecs/src/vectors.rs#L2318`) · vectors.rs L2319 (`crates/lucene-codecs/src/vectors.rs#L2319`) · vectors.rs L2459 (`crates/lucene-codecs/src/vectors.rs#L2459`) · vectors.rs L2463 (`crates/lucene-codecs/src/vectors.rs#L2463`) · vectors.rs L1540 (`crates/lucene-codecs/src/vectors.rs#L1540`) · simd.rs L966 (`crates/lucene-util/src/simd.rs#L966`)

## W0294-10 · Public vector kernels silently score a common prefix in release builds

P2 · index_review · pending

Call the float or byte dot helper on [1,2] and [3] without debug assertions. Both yield three. The byte distance helper yields four. Java VectorUtil throws for different lengths. Rust checks only a debug assertion at these entry points, then clips or zips.

**Limits** · Invalid direct input. Debug assertions can panic. Checked scorer creation and exhaustive vector APIs reject dimension mismatches, so this does not establish incorrect ordinary search results.

**History** · The byte kernels explicitly retained the prior zip behavior on inconsistent geometry. Float SIMD operates over a common prefix by design. (eb76a889c,7867edc49,56efe64f5)

**Follow-up** · Keep an internal fast path and supply checked public entry points or document their equal-length precondition prominently.

Java · VectorUtil.java L63 (`java/core/src/java/org/apache/lucene/util/VectorUtil.java#L63`) · VectorUtil.java L64 (`java/core/src/java/org/apache/lucene/util/VectorUtil.java#L64`) · VectorUtil.java L106 (`java/core/src/java/org/apache/lucene/util/VectorUtil.java#L106`) · VectorUtil.java L116 (`java/core/src/java/org/apache/lucene/util/VectorUtil.java#L116`) · VectorUtil.java L225 (`java/core/src/java/org/apache/lucene/util/VectorUtil.java#L225`) · DefaultFlatVectorScorer.java L60 (`java/core/src/java/org/apache/lucene/codecs/hnsw/DefaultFlatVectorScorer.java#L60`)

Rust · vectors.rs L302 (`crates/lucene-codecs/src/vectors.rs#L302`) · vectors.rs L303 (`crates/lucene-codecs/src/vectors.rs#L303`) · vectors.rs L309 (`crates/lucene-codecs/src/vectors.rs#L309`) · vectors.rs L310 (`crates/lucene-codecs/src/vectors.rs#L310`) · vectors.rs L359 (`crates/lucene-codecs/src/vectors.rs#L359`) · vectors.rs L364 (`crates/lucene-codecs/src/vectors.rs#L364`) · vectors.rs L371 (`crates/lucene-codecs/src/vectors.rs#L371`) · vectors.rs L372 (`crates/lucene-codecs/src/vectors.rs#L372`) · vectors.rs L1527 (`crates/lucene-codecs/src/vectors.rs#L1527`) · vectors.rs L2453 (`crates/lucene-codecs/src/vectors.rs#L2453`) · simd.rs L805 (`crates/lucene-util/src/simd.rs#L805`) · simd.rs L806 (`crates/lucene-util/src/simd.rs#L806`) · simd.rs L305 (`crates/lucene-util/src/simd.rs#L305`) · tests.rs L392 (`crates/lucene-codecs/src/vectors/tests.rs#L392`) · tests.rs L401 (`crates/lucene-codecs/src/vectors/tests.rs#L401`)

## W0294-11 · Signed byte distance overflows below the documented dimension bound in both ports

P2 · index_review · pending

Use 33026 dimensions, all minus 128 versus all 127. Each squared difference is 65025. The exact sum 2147515650 exceeds signed i32, wrapping to minus 2147451646 in the Rust scalar implementation and Java default implementation. At 33025 dimensions it still fits. The stated bound below 2^18 uses a product bound instead of a squared difference.

**Limits** · Public distance helpers with unusually long input only. Pinned Lucene99 HNSW caps fields at 1024 dimensions. This is shared behavior and a documentation problem outside that cap.

**History** · The byte kernel explicitly preserves Java integer wraparound and repeats Java’s comment. (eb76a889c,56efe64f5)

**Follow-up** · Document the worst-case 33025-component limit and use wider accumulation where a caller accepts longer vectors.

Java · DefaultVectorUtilSupport.java L220 (`java/core/src/java/org/apache/lucene/internal/vectorization/DefaultVectorUtilSupport.java#L220`) · DefaultVectorUtilSupport.java L221 (`java/core/src/java/org/apache/lucene/internal/vectorization/DefaultVectorUtilSupport.java#L221`) · DefaultVectorUtilSupport.java L224 (`java/core/src/java/org/apache/lucene/internal/vectorization/DefaultVectorUtilSupport.java#L224`) · DefaultVectorUtilSupport.java L225 (`java/core/src/java/org/apache/lucene/internal/vectorization/DefaultVectorUtilSupport.java#L225`) · VectorSimilarityFunction.java L43 (`java/core/src/java/org/apache/lucene/index/VectorSimilarityFunction.java#L43`) · Lucene99HnswVectorsFormat.java L325 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99HnswVectorsFormat.java#L325`)

Rust · vectors.rs L345 (`crates/lucene-codecs/src/vectors.rs#L345`) · vectors.rs L346 (`crates/lucene-codecs/src/vectors.rs#L346`) · vectors.rs L358 (`crates/lucene-codecs/src/vectors.rs#L358`) · vectors.rs L360 (`crates/lucene-codecs/src/vectors.rs#L360`) · vectors.rs L365 (`crates/lucene-codecs/src/vectors.rs#L365`) · vector_util.rs L488 (`crates/lucene-util/src/vector_util.rs#L488`) · vector_util.rs L501 (`crates/lucene-util/src/vector_util.rs#L501`) · vector_util.rs L508 (`crates/lucene-util/src/vector_util.rs#L508`) · vector_util.rs L509 (`crates/lucene-util/src/vector_util.rs#L509`)

## W0294-12 · Page-aligned vector data trades single-row locality for substantial padding on tiny fields

P2 · index_review · pending

With 10000 one-component BYTE fields and one document present in every field in one flat file, dense mappings append nothing to the data stream. Between consecutive starts Rust defaults to 4096 bytes versus Java’s four. The 9999 inter-field gaps add 40915908 bytes beyond stock, excluding initial alignment. In contrast, for dense 1024-dimensional float rows starting in a page-aligned standalone mapping, each row fits one page rather than spanning two when starting at byte 64.

**Limits** · A storage and working-set tradeoff. Physical page locality depends on the enclosing file offset and mapping. No guaranteed reduction in page faults or elapsed time. The process-wide stock switch changes subsequent writes.

**History** · 218e56605 explicitly adopted a newer upstream page-alignment idea and provided a stock-fixture switch. Metadata carries offsets, so alignment alone need not affect decoding. (218e56605,c612b166f)

**Follow-up** · Assess padding per field and per segment alongside page crossings. Consider an explicit per-writer option for workloads dominated by tiny fields.

Java · Lucene99FlatVectorsWriter.java L188 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsWriter.java#L188`) · Lucene99FlatVectorsWriter.java L191 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsWriter.java#L191`) · Lucene99FlatVectorsWriter.java L192 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsWriter.java#L192`) · Lucene99FlatVectorsWriter.java L200 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsWriter.java#L200`) · OrdToDocDISIReaderConfiguration.java L81 (`java/core/src/java/org/apache/lucene/codecs/lucene95/OrdToDocDISIReaderConfiguration.java#L81`) · OrdToDocDISIReaderConfiguration.java L83 (`java/core/src/java/org/apache/lucene/codecs/lucene95/OrdToDocDISIReaderConfiguration.java#L83`)

Rust · vectors.rs L263 (`crates/lucene-codecs/src/vectors.rs#L263`) · vectors.rs L269 (`crates/lucene-codecs/src/vectors.rs#L269`) · vectors.rs L271 (`crates/lucene-codecs/src/vectors.rs#L271`) · vectors.rs L276 (`crates/lucene-codecs/src/vectors.rs#L276`) · vectors.rs L281 (`crates/lucene-codecs/src/vectors.rs#L281`) · vectors.rs L282 (`crates/lucene-codecs/src/vectors.rs#L282`) · vectors.rs L581 (`crates/lucene-codecs/src/vectors.rs#L581`) · vectors.rs L1779 (`crates/lucene-codecs/src/vectors.rs#L1779`) · vectors.rs L2057 (`crates/lucene-codecs/src/vectors.rs#L2057`) · vectors.rs L2062 (`crates/lucene-codecs/src/vectors.rs#L2062`) · vectors.rs L2064 (`crates/lucene-codecs/src/vectors.rs#L2064`)

## W0294-13 · Finite float input can become infinity in the half-precision vector extension

P1 · index_review · pending

Use write_flat_vectors for one Euclidean float field, one document, one component 65520 and suffix KNN1040HnswHalfFloatVectorsFormat_0. The input passes the finite check. Nearest-even conversion emits 0x7c00. Reopen with the same suffix and resolve Euclidean similarity. Widening the stored value yields positive infinity. A same-value query loses its zero-distance match. Core Java Lucene99 stores the finite float in four bytes.

**Limits** · OpenSearch extension and direct API. No assertion that a host mapping admits this input or that the Java OpenSearch extension behaves differently. The converter itself follows the chosen rounding rule. The gap concerns writer validation after choosing a narrower format.

**History** · 91f56056b added half storage. The conversion fixture expects infinity at this boundary, whereas the writer’s nonfinite rejection fixture covers only existing nonfinite f32 values at standard width. (91f56056b,2a0253c20)

**Follow-up** · Check the converted representation during preflight and define reject or clip semantics for both flush and full-to-half merge.

Java · VectorEncoding.java L32 (`java/core/src/java/org/apache/lucene/index/VectorEncoding.java#L32`) · KnnFloatVectorField.java L105 (`java/core/src/java/org/apache/lucene/document/KnnFloatVectorField.java#L105`) · Lucene99FlatVectorsWriter.java L217 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsWriter.java#L217`) · Lucene99FlatVectorsWriter.java L218 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsWriter.java#L218`)

Rust · vectors.rs L99 (`crates/lucene-codecs/src/vectors.rs#L99`) · vectors.rs L142 (`crates/lucene-codecs/src/vectors.rs#L142`) · vectors.rs L143 (`crates/lucene-codecs/src/vectors.rs#L143`) · vectors.rs L181 (`crates/lucene-codecs/src/vectors.rs#L181`) · vectors.rs L789 (`crates/lucene-codecs/src/vectors.rs#L789`) · vectors.rs L997 (`crates/lucene-codecs/src/vectors.rs#L997`) · vectors.rs L1469 (`crates/lucene-codecs/src/vectors.rs#L1469`) · vectors.rs L1470 (`crates/lucene-codecs/src/vectors.rs#L1470`) · vectors.rs L1777 (`crates/lucene-codecs/src/vectors.rs#L1777`) · vectors.rs L1784 (`crates/lucene-codecs/src/vectors.rs#L1784`) · vectors.rs L1787 (`crates/lucene-codecs/src/vectors.rs#L1787`) · vectors.rs L2199 (`crates/lucene-codecs/src/vectors.rs#L2199`) · vectors.rs L2201 (`crates/lucene-codecs/src/vectors.rs#L2201`) · vectors.rs L2266 (`crates/lucene-codecs/src/vectors.rs#L2266`) · tests.rs L518 (`crates/lucene-codecs/src/vectors/tests.rs#L518`) · tests.rs L530 (`crates/lucene-codecs/src/vectors/tests.rs#L530`) · tests.rs L763 (`crates/lucene-codecs/src/vectors/tests.rs#L763`)

## W0294-14 · A byte field written with the half-float suffix fails its own reader

P2 · index_review · pending

Use the public flat writer with suffix KNN1040HnswHalfFloatVectorsFormat_0, maxDoc one and a single Euclidean byte vector [1] on document zero. Geometry validation succeeds. The writer appends one byte and records BYTE in half-format metadata. Opening those files with the same suffix rejects the non-FLOAT32 encoding before reading vector data.

**Limits** · Inconsistent direct format choice. The half variant is a host extension outside core Java. No claim that the configured high-level codec pairs a byte field with this suffix.

**History** · The extension uses the suffix to select file headers but dispatches the data write by field encoding. Its reader explicitly enforces a float-only contract. (91f56056b)

**Follow-up** · Reject byte input before emitting a half-format field and apply the same preflight rule to merges.

Java · VectorEncoding.java L29 (`java/core/src/java/org/apache/lucene/index/VectorEncoding.java#L29`) · VectorEncoding.java L32 (`java/core/src/java/org/apache/lucene/index/VectorEncoding.java#L32`) · Lucene99FlatVectorsWriter.java L201 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsWriter.java#L201`) · Lucene99FlatVectorsWriter.java L202 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsWriter.java#L202`)

Rust · vectors.rs L104 (`crates/lucene-codecs/src/vectors.rs#L104`) · vectors.rs L114 (`crates/lucene-codecs/src/vectors.rs#L114`) · vectors.rs L123 (`crates/lucene-codecs/src/vectors.rs#L123`) · vectors.rs L693 (`crates/lucene-codecs/src/vectors.rs#L693`) · vectors.rs L996 (`crates/lucene-codecs/src/vectors.rs#L996`) · vectors.rs L997 (`crates/lucene-codecs/src/vectors.rs#L997`) · vectors.rs L998 (`crates/lucene-codecs/src/vectors.rs#L998`) · vectors.rs L1679 (`crates/lucene-codecs/src/vectors.rs#L1679`) · vectors.rs L1777 (`crates/lucene-codecs/src/vectors.rs#L1777`) · vectors.rs L1803 (`crates/lucene-codecs/src/vectors.rs#L1803`) · vectors.rs L2083 (`crates/lucene-codecs/src/vectors.rs#L2083`) · vectors.rs L2199 (`crates/lucene-codecs/src/vectors.rs#L2199`) · vectors.rs L2201 (`crates/lucene-codecs/src/vectors.rs#L2201`) · vectors.rs L2272 (`crates/lucene-codecs/src/vectors.rs#L2272`) · tests.rs L518 (`crates/lucene-codecs/src/vectors/tests.rs#L518`) · tests.rs L788 (`crates/lucene-codecs/src/vectors/tests.rs#L788`)

## W0294-15 · The flat vector corruption sweep leaks a full data file per mutation

P2 · index_review · pending

Each probe duplicates and leaks the data slice before opening. For data length D and metadata length M with 16-byte footers the sweep retains D times (1 + 2 times (D + M minus 32)) bytes. The three arrays alone hold 9600 + 2400 + 172 bytes. The data mutations therefore retain at least 296315168 bytes on completion, excluding padding, metadata flips and the initial probe.

**Limits** · Test process only. The actual reader borrows data. Larger fixtures increase retention quadratically.

**History** · The helper explicitly avoids threading lifetimes through test code. Repeated opens multiply this cost. (eb76a889c,03b6c7c59)

**Follow-up** · Return a reader borrowing its argument or open inside each probe.

Java · Lucene99FlatVectorsReader.java L143 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsReader.java#L143`) · Lucene99FlatVectorsReader.java L177 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsReader.java#L177`) · Lucene99FlatVectorsReader.java L216 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsReader.java#L216`)

Rust · tests.rs L33 (`crates/lucene-codecs/src/vectors/tests.rs#L33`) · tests.rs L35 (`crates/lucene-codecs/src/vectors/tests.rs#L35`) · tests.rs L36 (`crates/lucene-codecs/src/vectors/tests.rs#L36`) · tests.rs L37 (`crates/lucene-codecs/src/vectors/tests.rs#L37`) · tests.rs L39 (`crates/lucene-codecs/src/vectors/tests.rs#L39`) · tests.rs L40 (`crates/lucene-codecs/src/vectors/tests.rs#L40`) · tests.rs L56 (`crates/lucene-codecs/src/vectors/tests.rs#L56`) · tests.rs L106 (`crates/lucene-codecs/src/vectors/tests.rs#L106`) · tests.rs L114 (`crates/lucene-codecs/src/vectors/tests.rs#L114`) · tests.rs L115 (`crates/lucene-codecs/src/vectors/tests.rs#L115`) · tests.rs L123 (`crates/lucene-codecs/src/vectors/tests.rs#L123`) · tests.rs L173 (`crates/lucene-codecs/src/vectors/tests.rs#L173`) · vectors.rs L687 (`crates/lucene-codecs/src/vectors.rs#L687`) · vectors.rs L689 (`crates/lucene-codecs/src/vectors.rs#L689`)

## W0294-16 · The vector mutation seed has no ranked dense DISI block

P2 · index_review · pending

The 600-document field uses the dense identity marker. The two partial fields have 200 and 86 documents, below the 4096 threshold for a dense DISI block. None of the original data contains the rank table described in the comment. The walk discards mapping results and calls exhaustive search on floats only.

**Limits** · Another 140000-document bulk test covers dense DISI without this sweep. Mutations could induce attempted dense decoding.

**History** · The sweep targets panics and typed errors. Its seed comment overstates the structures present. (eb76a889c,03b6c7c59,ea3011c85)

**Follow-up** · Target rank bytes in a partial field with at least 4096 hits in one block and verify decoded mappings after fixing the leaking helper.

Java · OrdToDocDISIReaderConfiguration.java L81 (`java/core/src/java/org/apache/lucene/codecs/lucene95/OrdToDocDISIReaderConfiguration.java#L81`) · OrdToDocDISIReaderConfiguration.java L90 (`java/core/src/java/org/apache/lucene/codecs/lucene95/OrdToDocDISIReaderConfiguration.java#L90`) · IndexedDISI.java L111 (`java/core/src/java/org/apache/lucene/codecs/lucene90/IndexedDISI.java#L111`) · IndexedDISI.java L120 (`java/core/src/java/org/apache/lucene/codecs/lucene90/IndexedDISI.java#L120`)

Rust · tests.rs L28 (`crates/lucene-codecs/src/vectors/tests.rs#L28`) · tests.rs L29 (`crates/lucene-codecs/src/vectors/tests.rs#L29`) · tests.rs L33 (`crates/lucene-codecs/src/vectors/tests.rs#L33`) · tests.rs L34 (`crates/lucene-codecs/src/vectors/tests.rs#L34`) · tests.rs L35 (`crates/lucene-codecs/src/vectors/tests.rs#L35`) · tests.rs L36 (`crates/lucene-codecs/src/vectors/tests.rs#L36`) · tests.rs L71 (`crates/lucene-codecs/src/vectors/tests.rs#L71`) · tests.rs L80 (`crates/lucene-codecs/src/vectors/tests.rs#L80`) · tests.rs L85 (`crates/lucene-codecs/src/vectors/tests.rs#L85`) · tests.rs L141 (`crates/lucene-codecs/src/vectors/tests.rs#L141`) · tests.rs L1356 (`crates/lucene-codecs/src/vectors/tests.rs#L1356`) · vectors.rs L581 (`crates/lucene-codecs/src/vectors.rs#L581`) · vectors.rs L590 (`crates/lucene-codecs/src/vectors.rs#L590`) · indexed_disi.rs L51 (`crates/lucene-codecs/src/indexed_disi.rs#L51`) · indexed_disi.rs L972 (`crates/lucene-codecs/src/indexed_disi.rs#L972`)

## W0294-17 · The interleaving and mixed-width merge fixtures cannot detect source swaps at equal ordinals

P2 · index_review · pending

Both interleaved sources contain [-1,-0.5] then [0,0.5]. With maps [0,3] and [1,2], reading every vector from A at the expected source ordinal passes the value assertions. The mixed-width sources also share exactly representable values and the streaming test uses one reader twice.

**Limits** · An incorrect source-order concatenation can still be detected. Other append-order cases use distinct values. This is a local coverage limit.

**History** · The interleaving fixture checks mapped order. Later precision and streaming tests reused the same arithmetic progression or reader. (eb76a889c,91f56056b,d43e2d1d2)

**Follow-up** · Tag each source in the values and include a non-exact half value with an independently rounded expectation.

Java · KnnVectorsWriter.java L372 (`java/core/src/java/org/apache/lucene/codecs/KnnVectorsWriter.java#L372`) · KnnVectorsWriter.java L397 (`java/core/src/java/org/apache/lucene/codecs/KnnVectorsWriter.java#L397`) · KnnVectorsWriter.java L402 (`java/core/src/java/org/apache/lucene/codecs/KnnVectorsWriter.java#L402`) · Lucene99FlatVectorsWriter.java L285 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsWriter.java#L285`) · Lucene99FlatVectorsWriter.java L287 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsWriter.java#L287`)

Rust · tests.rs L150 (`crates/lucene-codecs/src/vectors/tests.rs#L150`) · tests.rs L152 (`crates/lucene-codecs/src/vectors/tests.rs#L152`) · tests.rs L609 (`crates/lucene-codecs/src/vectors/tests.rs#L609`) · tests.rs L613 (`crates/lucene-codecs/src/vectors/tests.rs#L613`) · tests.rs L650 (`crates/lucene-codecs/src/vectors/tests.rs#L650`) · tests.rs L663 (`crates/lucene-codecs/src/vectors/tests.rs#L663`) · tests.rs L668 (`crates/lucene-codecs/src/vectors/tests.rs#L668`) · tests.rs L1163 (`crates/lucene-codecs/src/vectors/tests.rs#L1163`) · tests.rs L1164 (`crates/lucene-codecs/src/vectors/tests.rs#L1164`) · tests.rs L1178 (`crates/lucene-codecs/src/vectors/tests.rs#L1178`) · tests.rs L1179 (`crates/lucene-codecs/src/vectors/tests.rs#L1179`) · tests.rs L1205 (`crates/lucene-codecs/src/vectors/tests.rs#L1205`) · tests.rs L1206 (`crates/lucene-codecs/src/vectors/tests.rs#L1206`) · tests.rs L1213 (`crates/lucene-codecs/src/vectors/tests.rs#L1213`)

## W0294-18 · The vector reference fixture omits SIMD remainders and the tie case never cuts a tie

P2 · index_review · pending

The reference fixture uses lengths with remainders 0,1,4,5,7 modulo eight. Remainders two, three and six are absent. The ranking test orders tied documents zero and one at k three, asks for k zero and checks length only at k two. Neither tied candidate must be evicted.

**Limits** · The SIMD utility separately checks every length below 80 against its Rust scalar specification. That comparison differs from this wider reference. Retained tie order is covered.

**History** · The local comments and names claim stronger coverage than the assertions provide. (eb76a889c,03b6c7c59,7867edc49)

**Follow-up** · Add consecutive lengths against the independent reference and require the lower document ID at k one.

Java · DefaultVectorUtilSupport.java L44 (`java/core/src/java/org/apache/lucene/internal/vectorization/DefaultVectorUtilSupport.java#L44`) · DefaultVectorUtilSupport.java L59 (`java/core/src/java/org/apache/lucene/internal/vectorization/DefaultVectorUtilSupport.java#L59`) · NeighborQueue.java L90 (`java/core/src/java/org/apache/lucene/util/hnsw/NeighborQueue.java#L90`) · NeighborQueue.java L116 (`java/core/src/java/org/apache/lucene/util/hnsw/NeighborQueue.java#L116`)

Rust · tests.rs L187 (`crates/lucene-codecs/src/vectors/tests.rs#L187`) · tests.rs L190 (`crates/lucene-codecs/src/vectors/tests.rs#L190`) · tests.rs L191 (`crates/lucene-codecs/src/vectors/tests.rs#L191`) · tests.rs L197 (`crates/lucene-codecs/src/vectors/tests.rs#L197`) · tests.rs L203 (`crates/lucene-codecs/src/vectors/tests.rs#L203`) · tests.rs L341 (`crates/lucene-codecs/src/vectors/tests.rs#L341`) · tests.rs L348 (`crates/lucene-codecs/src/vectors/tests.rs#L348`) · tests.rs L353 (`crates/lucene-codecs/src/vectors/tests.rs#L353`) · tests.rs L358 (`crates/lucene-codecs/src/vectors/tests.rs#L358`) · tests.rs L20 (`crates/lucene-util/src/simd/tests.rs#L20`) · tests.rs L24 (`crates/lucene-util/src/simd/tests.rs#L24`)

## W0295-01 · Raw vector merges hold a full slot plan beside the output document list

P1 · cache · pending

Merge two dense BYTE fields of the same name in two segments with 5 million live rows each and no index sorting. Even with streaming data output the writer keeps ten million three-integer slots through the last run while populating ten million document IDs. Together these represent 160000000 nominal bytes at current widths before capacity and source maps. Java advances one sub-reader at a time and its contiguous DocsWithFieldSet tracks the count without a bitmap.

**Limits** · This example needs no interleaving sort. Interleaved sources can also trigger a full sort in Rust while Java merges sorted substreams. Rust can append each contiguous raw range as one slice. EX954 concerns the separate quantized output.

**History** · eb76a889c plans merged ordinal order for correctness and combines contiguous runs. d43e2d1d2 streams the raw output but leaves the surviving-row plan intact. (eb76a889c,d43e2d1d2)

**Follow-up** · Consider streaming dense ordered runs and merging interleaved heads lazily while preserving the raw copy optimization.

Java · Lucene99FlatVectorsWriter.java L271 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsWriter.java#L271`) · Lucene99FlatVectorsWriter.java L326 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsWriter.java#L326`) · Lucene99FlatVectorsWriter.java L328 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsWriter.java#L328`) · Lucene99FlatVectorsWriter.java L347 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsWriter.java#L347`) · KnnVectorsWriter.java L372 (`java/core/src/java/org/apache/lucene/codecs/KnnVectorsWriter.java#L372`) · KnnVectorsWriter.java L397 (`java/core/src/java/org/apache/lucene/codecs/KnnVectorsWriter.java#L397`) · KnnVectorsWriter.java L477 (`java/core/src/java/org/apache/lucene/codecs/KnnVectorsWriter.java#L477`) · DocsWithFieldSet.java L46 (`java/core/src/java/org/apache/lucene/index/DocsWithFieldSet.java#L46`) · DocsWithFieldSet.java L54 (`java/core/src/java/org/apache/lucene/index/DocsWithFieldSet.java#L54`)

Rust · vector_group.rs L61 (`crates/lucene-index/src/merge/vector_group.rs#L61`) · vector_group.rs L84 (`crates/lucene-index/src/merge/vector_group.rs#L84`) · vectors.rs L1892 (`crates/lucene-codecs/src/vectors.rs#L1892`) · vectors.rs L1939 (`crates/lucene-codecs/src/vectors.rs#L1939`) · vectors.rs L1954 (`crates/lucene-codecs/src/vectors.rs#L1954`) · vectors.rs L1961 (`crates/lucene-codecs/src/vectors.rs#L1961`) · vectors.rs L2006 (`crates/lucene-codecs/src/vectors.rs#L2006`) · vectors.rs L2106 (`crates/lucene-codecs/src/vectors.rs#L2106`)

## W0295-02 · Sparse vector writing widens every document before address compression

P1 · cache · pending

A BYTE field on every second document of a 200 million document segment has 100 million ordinals. Even if the vectors themselves stream to disk, the metadata writer builds a separate 800000000-byte i64 array from the document list before monotonic compression. Java passes one ID at a time to a writer with a buffer of at most 65536 longs. This regular stride needs no packed residual data.

**Limits** · Additional temporary above the existing list. Does not include the prior merge plan, DISI buffers or Java's documents-with-field representation. Only sparse mappings. Extends EX617 to raw vector storage.

**History** · eb76a889c widened the complete list, aa3e879ae exposed the helper across formats and d43e2d1d2 adjusted offsets for streamed output without changing this input shape. (eb76a889c,aa3e879ae,d43e2d1d2)

**Follow-up** · Feed ascending document IDs into an incremental monotonic encoder.

Java · Lucene99FlatVectorsFormat.java L85 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsFormat.java#L85`) · Lucene99FlatVectorsWriter.java L314 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsWriter.java#L314`) · OrdToDocDISIReaderConfiguration.java L101 (`java/core/src/java/org/apache/lucene/codecs/lucene95/OrdToDocDISIReaderConfiguration.java#L101`) · OrdToDocDISIReaderConfiguration.java L108 (`java/core/src/java/org/apache/lucene/codecs/lucene95/OrdToDocDISIReaderConfiguration.java#L108`) · DirectMonotonicWriter.java L72 (`java/core/src/java/org/apache/lucene/util/packed/DirectMonotonicWriter.java#L72`)

Rust · vectors.rs L92 (`crates/lucene-codecs/src/vectors.rs#L92`) · vectors.rs L589 (`crates/lucene-codecs/src/vectors.rs#L589`) · vectors.rs L605 (`crates/lucene-codecs/src/vectors.rs#L605`) · vectors.rs L606 (`crates/lucene-codecs/src/vectors.rs#L606`) · vectors.rs L607 (`crates/lucene-codecs/src/vectors.rs#L607`) · vectors.rs L609 (`crates/lucene-codecs/src/vectors.rs#L609`) · vectors.rs L2030 (`crates/lucene-codecs/src/vectors.rs#L2030`) · vectors.rs L2090 (`crates/lucene-codecs/src/vectors.rs#L2090`) · direct_monotonic.rs L423 (`crates/lucene-codecs/src/direct_monotonic.rs#L423`) · vector_group.rs L61 (`crates/lucene-index/src/merge/vector_group.rs#L61`)

## W0295-03 · A zero byte cosine target returns a half-score hit instead of an empty exhaustive result

P1 · cache · pending

One live document has a valid ordinary BYTE cosine field [1]. Use query target [0], k one and no filter or graph. Rust's explicit zero-norm guard returns zero cosine, so similarity is 0.5 and the unfiltered exact fallback collects the document. With Java's default byte cosine and default flat scorer, zero divided by zero gives NaN. The tail batch maximum is NaN and the competitive comparison fails, giving no hit.

**Limits** · The zero target has undefined mathematical direction. Java's zero-vector document guard does not run on this query target. Restrict the comparison to default Java scalar scoring and ordinary unquantized data. No claim about optimized providers or zero indexed vectors.

**History** · eb76a889c defines a finite fallback. The fixture explains avoiding NaN heap ordering. 463052801 preserved this guard across kernel changes. (eb76a889c,463052801)

**Follow-up** · Document a zero-target policy, ideally rejecting undefined cosine targets before ranking.

Java · KnnByteVectorField.java L53 (`java/core/src/java/org/apache/lucene/document/KnnByteVectorField.java#L53`) · KnnByteVectorQuery.java L96 (`java/core/src/java/org/apache/lucene/search/KnnByteVectorQuery.java#L96`) · AbstractKnnVectorQuery.java L248 (`java/core/src/java/org/apache/lucene/search/AbstractKnnVectorQuery.java#L248`) · KnnByteVectorQuery.java L117 (`java/core/src/java/org/apache/lucene/search/KnnByteVectorQuery.java#L117`) · DefaultFlatVectorScorer.java L207 (`java/core/src/java/org/apache/lucene/codecs/hnsw/DefaultFlatVectorScorer.java#L207`) · VectorSimilarityFunction.java L80 (`java/core/src/java/org/apache/lucene/index/VectorSimilarityFunction.java#L80`) · VectorUtil.java L98 (`java/core/src/java/org/apache/lucene/util/VectorUtil.java#L98`) · DefaultVectorUtilSupport.java L216 (`java/core/src/java/org/apache/lucene/internal/vectorization/DefaultVectorUtilSupport.java#L216`) · RandomVectorScorer.java L51 (`java/core/src/java/org/apache/lucene/util/hnsw/RandomVectorScorer.java#L51`) · Lucene99HnswVectorsReader.java L396 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99HnswVectorsReader.java#L396`)

Rust · vector_query.rs L2305 (`crates/lucene-search/src/vector_query.rs#L2305`) · direct.rs L47 (`crates/lucene-search/src/vector_query/direct.rs#L47`) · vector_query.rs L1461 (`crates/lucene-search/src/vector_query.rs#L1461`) · vector_query.rs L1786 (`crates/lucene-search/src/vector_query.rs#L1786`) · vectors.rs L382 (`crates/lucene-codecs/src/vectors.rs#L382`) · vectors.rs L457 (`crates/lucene-codecs/src/vectors.rs#L457`) · vectors.rs L2401 (`crates/lucene-codecs/src/vectors.rs#L2401`) · hnsw_vectors.rs L1587 (`crates/lucene-codecs/src/hnsw_vectors.rs#L1587`) · tests.rs L217 (`crates/lucene-codecs/src/vectors/tests.rs#L217`)

## W0295-04 · Segment vector counts make four linear field searches

P2 · cache · pending

Look up every field once via SegmentReader.vector_count on one binary segment with 10000 distinct vector fields in a single suffix and one row per field. FieldInfos is searched once by name and once by number. The flat reader scans once to confirm membership and again to get the count. Each full lookup pass visits 50005000 descriptor candidates, or 200020000 across four passes. Java has indexed field lookups and a number map for the codec.

**Limits** · Count only these scans with the first routed instance present and fields visible. Small groups may favor compact lists. EX772 concerns the graph-specific count API rather than this route.

**History** · eb76a889c supplied the flat lookup, 9743511bc routed formats and 847767c22 added the vector count accessor. (eb76a889c,847767c22,9743511bc)

**Follow-up** · Use a number index on wide suffixes and return the matched descriptor from routing.

Java · PerFieldKnnVectorsFormat.java L347 (`java/core/src/java/org/apache/lucene/codecs/perfield/PerFieldKnnVectorsFormat.java#L347`) · Lucene99FlatVectorsReader.java L68 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsReader.java#L68`) · Lucene99FlatVectorsReader.java L194 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsReader.java#L194`) · Lucene99FlatVectorsReader.java L211 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsReader.java#L211`) · Lucene99FlatVectorsReader.java L281 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsReader.java#L281`) · FieldInfos.java L331 (`java/core/src/java/org/apache/lucene/index/FieldInfos.java#L331`)

Rust · directory_reader.rs L1493 (`crates/lucene-search/src/directory_reader.rs#L1493`) · directory_reader.rs L1499 (`crates/lucene-search/src/directory_reader.rs#L1499`) · directory_reader.rs L1264 (`crates/lucene-search/src/directory_reader.rs#L1264`) · directory_reader.rs L1285 (`crates/lucene-search/src/directory_reader.rs#L1285`) · directory_reader.rs L1504 (`crates/lucene-search/src/directory_reader.rs#L1504`) · vectors.rs L879 (`crates/lucene-codecs/src/vectors.rs#L879`) · vectors.rs L891 (`crates/lucene-codecs/src/vectors.rs#L891`)

## W0295-05 · Opening a raw sparse vector scorer duplicates mapping headers three times

P2 · cache · pending

A raw FLOAT32 field with 100 million ordinals on even IDs in 200 million documents uses 1526 monotonic blocks. One direct unfiltered Lucene99 query clones the block metadata in the resolved entry, typed values and scorer. Three times 1526 times 24 bytes gives 109872 cumulative logical bytes on typical x64 above the original descriptors. Java shares the headers and builds a reader array with reusable zero readers for this progression.

**Limits** · Extends EX967 to raw values. Exclude IVF and quantized routes, dense and legacy explicit mappings, and warm-up. Other distributions can increase Java per-block reader allocations. No per-score cloning claim.

**History** · eb76a889c and aa3e879ae use owned ordinal layouts. e795e7001 retains entry cloning in query preparation. (eb76a889c,aa3e879ae,e795e7001)

**Follow-up** · Share immutable sparse layouts through cheap references, including the scorer copy.

Java · OffHeapFloatVectorValues.java L221 (`java/core/src/java/org/apache/lucene/codecs/lucene95/OffHeapFloatVectorValues.java#L221`) · OrdToDocDISIReaderConfiguration.java L211 (`java/core/src/java/org/apache/lucene/codecs/lucene95/OrdToDocDISIReaderConfiguration.java#L211`) · DirectMonotonicReader.java L94 (`java/core/src/java/org/apache/lucene/util/packed/DirectMonotonicReader.java#L94`) · DirectMonotonicReader.java L109 (`java/core/src/java/org/apache/lucene/util/packed/DirectMonotonicReader.java#L109`) · DefaultFlatVectorScorer.java L67 (`java/core/src/java/org/apache/lucene/codecs/hnsw/DefaultFlatVectorScorer.java#L67`)

Rust · direct.rs L30 (`crates/lucene-search/src/vector_query/direct.rs#L30`) · vector_query.rs L777 (`crates/lucene-search/src/vector_query.rs#L777`) · vector_query.rs L1690 (`crates/lucene-search/src/vector_query.rs#L1690`) · vector_query.rs L1716 (`crates/lucene-search/src/vector_query.rs#L1716`) · vectors.rs L471 (`crates/lucene-codecs/src/vectors.rs#L471`) · vectors.rs L487 (`crates/lucene-codecs/src/vectors.rs#L487`) · vectors.rs L980 (`crates/lucene-codecs/src/vectors.rs#L980`) · vectors.rs L2460 (`crates/lucene-codecs/src/vectors.rs#L2460`) · direct_monotonic.rs L29 (`crates/lucene-codecs/src/direct_monotonic.rs#L29`) · direct_monotonic.rs L52 (`crates/lucene-codecs/src/direct_monotonic.rs#L52`)

## W0295-06 · The public sparse ordinal export allocates a full wide copy of the result

P2 · cache · pending

Export the ordinal mapping of 100 million sparse raw vectors. Rust decodes every ID into an 800000000-byte i64 workspace while extending a 400000000-byte i32 output. Java can enumerate the same IDs through a cursor or individual ordToDoc lookups without a field-sized long workspace.

**Limits** · Bulk API only. The caller requested a complete destination. Normal query filtering first uses document-side translation and reaches this fallback only under exceptional conditions such as a mismatched short live mask. Bulk processing can save scalar lookup work.

**History** · ce1e62a3a adopted batch decoding for sparse maps. The monotonic fill API permits bounded runs. (ce1e62a3a)

**Follow-up** · Preserve the bulk decoder but narrow one bounded chunk at a time.

Java · OffHeapFloatVectorValues.java L248 (`java/core/src/java/org/apache/lucene/codecs/lucene95/OffHeapFloatVectorValues.java#L248`) · OffHeapFloatVectorValues.java L272 (`java/core/src/java/org/apache/lucene/codecs/lucene95/OffHeapFloatVectorValues.java#L272`) · OrdToDocDISIReaderConfiguration.java L207 (`java/core/src/java/org/apache/lucene/codecs/lucene95/OrdToDocDISIReaderConfiguration.java#L207`)

Rust · vectors.rs L1275 (`crates/lucene-codecs/src/vectors.rs#L1275`) · vectors.rs L1295 (`crates/lucene-codecs/src/vectors.rs#L1295`) · vectors.rs L1297 (`crates/lucene-codecs/src/vectors.rs#L1297`) · vectors.rs L1400 (`crates/lucene-codecs/src/vectors.rs#L1400`) · direct_monotonic.rs L273 (`crates/lucene-codecs/src/direct_monotonic.rs#L273`) · vector_query.rs L842 (`crates/lucene-search/src/vector_query.rs#L842`) · vector_query.rs L849 (`crates/lucene-search/src/vector_query.rs#L849`) · vector_query.rs L955 (`crates/lucene-search/src/vector_query.rs#L955`)

## W0295-07 · Raw flat exhaustive helpers reserve a queue for the full requested k

P2 · cache · pending

With one ordinary vector and a correctly sized query, FloatVectorValues or ByteVectorValues exhaustive_search at k of 100 million requests 800000008 logical bytes for k plus one packed i64 slots. At usize::MAX divided by eight the requested byte capacity exceeds the platform's vector limit and panics. Java can similarly reserve large legal queues but rejects its largest int in the heap constructor.

**Limits** · EX777 extension through raw value helpers. The panic example exceeds Java's k range. Do not apply this to the normal Lucene99 query path which clamps k to the field population. Capacity is not physical residency.

**History** · eb76a889c used the caller's capacity directly for brute-force helpers. (eb76a889c)

**Follow-up** · Bound both helpers by population before queue construction.

Java · TopKnnCollector.java L45 (`java/core/src/java/org/apache/lucene/search/TopKnnCollector.java#L45`) · TernaryLongHeap.java L56 (`java/core/src/java/org/apache/lucene/util/TernaryLongHeap.java#L56`) · TernaryLongHeap.java L68 (`java/core/src/java/org/apache/lucene/util/TernaryLongHeap.java#L68`)

Rust · vectors.rs L1533 (`crates/lucene-codecs/src/vectors.rs#L1533`) · vectors.rs L1579 (`crates/lucene-codecs/src/vectors.rs#L1579`) · hnsw.rs L223 (`crates/lucene-codecs/src/hnsw.rs#L223`) · ternary_long_heap.rs L28 (`crates/lucene-util/src/ternary_long_heap.rs#L28`) · ternary_long_heap.rs L32 (`crates/lucene-util/src/ternary_long_heap.rs#L32`) · vector_query.rs L1447 (`crates/lucene-search/src/vector_query.rs#L1447`)

## W0295-08 · Flat vector metadata can terminate before the verified footer

P2 · cache · pending

A .vemf with one extra byte after the field terminator and a recomputed valid checksum opens in Rust. Java expects the exact footer length at the parser position. The direct Rust writer can also accept field number minus one followed by a real field. With one valid one-dimensional byte row per field and maxDoc one, the first number terminates parsing and reopening returns no entries.

**Limits** · Malformed metadata or invalid direct inputs only. EX773 concerns graph metadata. Normal field allocation does not use minus one.

**History** · eb76a889c parses field numbers independently of the footer position. a7852e477 separates data integrity scanning from metadata checks. (eb76a889c,a7852e477)

**Follow-up** · Validate field IDs at the writer boundary and require exact metadata exhaustion before the footer.

Java · Lucene99FlatVectorsReader.java L143 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsReader.java#L143`) · Lucene99FlatVectorsReader.java L147 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsReader.java#L147`) · Lucene99FlatVectorsReader.java L188 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsReader.java#L188`) · CodecUtil.java L433 (`java/core/src/java/org/apache/lucene/codecs/CodecUtil.java#L433`) · CodecUtil.java L560 (`java/core/src/java/org/apache/lucene/codecs/CodecUtil.java#L560`) · CodecUtil.java L572 (`java/core/src/java/org/apache/lucene/codecs/CodecUtil.java#L572`)

Rust · vectors.rs L743 (`crates/lucene-codecs/src/vectors.rs#L743`) · vectors.rs L752 (`crates/lucene-codecs/src/vectors.rs#L752`) · vectors.rs L753 (`crates/lucene-codecs/src/vectors.rs#L753`) · vectors.rs L1777 (`crates/lucene-codecs/src/vectors.rs#L1777`) · vectors.rs L2080 (`crates/lucene-codecs/src/vectors.rs#L2080`) · vectors.rs L2201 (`crates/lucene-codecs/src/vectors.rs#L2201`) · vectors.rs L2230 (`crates/lucene-codecs/src/vectors.rs#L2230`)

## W0295-09 · Duplicate raw vector numbers can expose different stored rows

P2 · cache · pending

Use direct write_flat_vectors with two field-zero entries, both dense BYTE Euclidean on document zero of one, dimension one, but bytes 1 and 2 respectively. Both descriptors pass the per-field checks. Reopening in Rust and reading ordinal zero selects the first and returns 1. Java with matching FieldInfo replaces its integer-map entry and exposes 2.

**Limits** · Direct duplicate descriptor input or malformed .vemf only. Normal readers of unique fields agree. EX774 concerns graph metadata.

**History** · eb76a889c combines sequential descriptor publication with first-match retrieval. (eb76a889c)

**Follow-up** · Reject repeated field numbers on write and on read.

Java · Lucene99FlatVectorsReader.java L188 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsReader.java#L188`) · Lucene99FlatVectorsReader.java L194 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsReader.java#L194`) · Lucene99FlatVectorsReader.java L281 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsReader.java#L281`) · Lucene99FlatVectorsReader.java L331 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsReader.java#L331`)

Rust · vectors.rs L759 (`crates/lucene-codecs/src/vectors.rs#L759`) · vectors.rs L879 (`crates/lucene-codecs/src/vectors.rs#L879`) · vectors.rs L922 (`crates/lucene-codecs/src/vectors.rs#L922`) · vectors.rs L1557 (`crates/lucene-codecs/src/vectors.rs#L1557`) · vectors.rs L2080 (`crates/lucene-codecs/src/vectors.rs#L2080`) · vectors.rs L2199 (`crates/lucene-codecs/src/vectors.rs#L2199`) · vectors.rs L2230 (`crates/lucene-codecs/src/vectors.rs#L2230`)

## W0295-10 · Flat vector metadata can override the segment's similarity without a cross-check

P2 · cache · pending

Start with an ordinary raw Euclidean field with two finite one-dimensional float rows 1 and 2. Change only .vemf similarity to maximum inner product, retaining valid metadata checksum. Flat open marks the metric resolved. The field-info step becomes a no-op. A direct unfiltered raw top-one query for 1 with no requested similarity and no graph uses the stored metric and favors row 2 at score 3. Euclidean favors row 1. Java rejects the inconsistent field when reading metadata.

**Limits** · Malformed cross-file input. EX775 concerns the graph descriptor, which does not supply these raw scores. An explicitly requested Euclidean metric catches this mismatch. No claim about all integrity tools.

**History** · eb76a889c documents local shape checks without FieldInfos. 3b0b1c71a caches descriptors. 91f56056b resolves missing host similarity but skips already resolved entries. (eb76a889c,3b0b1c71a,91f56056b)

**Follow-up** · Check dimensions, encoding and metric against the owning FieldInfo when binding the ordinary flat reader.

Java · Lucene99FlatVectorsReader.java L189 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsReader.java#L189`) · Lucene99FlatVectorsReader.java L410 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsReader.java#L410`) · Lucene99FlatVectorsReader.java L420 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsReader.java#L420`) · Lucene99FlatVectorsReader.java L435 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsReader.java#L435`)

Rust · directory_reader.rs L1284 (`crates/lucene-search/src/directory_reader.rs#L1284`) · vector_files.rs L182 (`crates/lucene-search/src/directory_reader/vector_files.rs#L182`) · vector_files.rs L188 (`crates/lucene-search/src/directory_reader/vector_files.rs#L188`) · vectors.rs L773 (`crates/lucene-codecs/src/vectors.rs#L773`) · vectors.rs L793 (`crates/lucene-codecs/src/vectors.rs#L793`) · vectors.rs L1006 (`crates/lucene-codecs/src/vectors.rs#L1006`) · vectors.rs L1012 (`crates/lucene-codecs/src/vectors.rs#L1012`) · vector_query.rs L553 (`crates/lucene-search/src/vector_query.rs#L553`) · vector_query.rs L749 (`crates/lucene-search/src/vector_query.rs#L749`) · vector_query.rs L1716 (`crates/lucene-search/src/vector_query.rs#L1716`)

## W0295-11 · An empty ordinal marker can disagree with visible raw vector rows

P2 · cache · pending

In a valid dense one-row FLOAT32 field replace the docsWithFieldOffset marker minus one with minus two and refresh the metadata checksum. The length and shape still agree. Rust size reports one and ord_to_doc returns zero, so direct exhaustive_search can score the row, yet doc_to_ord returns an empty cursor. Java's load returns an empty values object of size zero.

**Limits** · Inconsistent metadata only. Java's separate descriptor count can still say one. The discrepancy concerns the values views and the two mapping directions.

**History** · eb76a889c separates size and mapping dispatch. aa3e879ae retained the independent marker handling. (eb76a889c,aa3e879ae)

**Follow-up** · Check the empty marker against the count when reading a field.

Java · Lucene99FlatVectorsReader.java L459 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsReader.java#L459`) · OffHeapFloatVectorValues.java L116 (`java/core/src/java/org/apache/lucene/codecs/lucene95/OffHeapFloatVectorValues.java#L116`) · OffHeapFloatVectorValues.java L307 (`java/core/src/java/org/apache/lucene/codecs/lucene95/OffHeapFloatVectorValues.java#L307`) · OffHeapFloatVectorValues.java L316 (`java/core/src/java/org/apache/lucene/codecs/lucene95/OffHeapFloatVectorValues.java#L316`)

Rust · vectors.rs L541 (`crates/lucene-codecs/src/vectors.rs#L541`) · vectors.rs L543 (`crates/lucene-codecs/src/vectors.rs#L543`) · vectors.rs L976 (`crates/lucene-codecs/src/vectors.rs#L976`) · vectors.rs L1020 (`crates/lucene-codecs/src/vectors.rs#L1020`) · vectors.rs L1246 (`crates/lucene-codecs/src/vectors.rs#L1246`) · vectors.rs L1381 (`crates/lucene-codecs/src/vectors.rs#L1381`) · vectors.rs L1408 (`crates/lucene-codecs/src/vectors.rs#L1408`) · vectors.rs L1538 (`crates/lucene-codecs/src/vectors.rs#L1538`)

## W0295-12 · Flat direct exhaustive scans can score borrowed rows without decoding into a row buffer

P2 · cache · pending

For one million distinct ordinals of dimension 768, direct Rust byte exhaustive scoring borrows the mapped rows. Native aligned little-endian float32 can also be borrowed through vector_ref. Java's default ordinary off-heap getters read 768000000 byte components or 3072000000 float payload bytes cumulatively into reusable buffers before scoring those rows.

**Limits** · Favorable codec path. Java reuses its allocation and has a last-ordinal shortcut. Both must read the components for scoring. Excludes specialized Java scorers, unaligned or half floats and Rust's owned leaf trait from EX353.

**History** · eb76a889c supplied byte slices and 56efe64f5 introduced vector_ref to avoid unnecessary float decoding. (eb76a889c,56efe64f5)

**Follow-up** · Preserve borrowed access on score paths, retaining caller scratch for incompatible encodings.

Java · DefaultFlatVectorScorer.java L187 (`java/core/src/java/org/apache/lucene/codecs/hnsw/DefaultFlatVectorScorer.java#L187`) · DefaultFlatVectorScorer.java L207 (`java/core/src/java/org/apache/lucene/codecs/hnsw/DefaultFlatVectorScorer.java#L207`) · OffHeapFloatVectorValues.java L79 (`java/core/src/java/org/apache/lucene/codecs/lucene95/OffHeapFloatVectorValues.java#L79`) · OffHeapFloatVectorValues.java L83 (`java/core/src/java/org/apache/lucene/codecs/lucene95/OffHeapFloatVectorValues.java#L83`) · OffHeapByteVectorValues.java L77 (`java/core/src/java/org/apache/lucene/codecs/lucene95/OffHeapByteVectorValues.java#L77`) · OffHeapByteVectorValues.java L108 (`java/core/src/java/org/apache/lucene/codecs/lucene95/OffHeapByteVectorValues.java#L108`)

Rust · vectors.rs L1484 (`crates/lucene-codecs/src/vectors.rs#L1484`) · vectors.rs L1488 (`crates/lucene-codecs/src/vectors.rs#L1488`) · vectors.rs L1539 (`crates/lucene-codecs/src/vectors.rs#L1539`) · vectors.rs L1557 (`crates/lucene-codecs/src/vectors.rs#L1557`) · vectors.rs L1581 (`crates/lucene-codecs/src/vectors.rs#L1581`) · vector_util.rs L33 (`crates/lucene-util/src/vector_util.rs#L33`)

## W0295-13 · Contiguous raw vector merges bypass per-row float decoding and re-encoding

P2 · cache · pending

Merge two raw float32 fields of the same name, each with 500000 consecutive live ordinals and dimension 768, no sort. Rust recognizes two runs and passes two borrowed ranges covering 3072000000 total bytes to append. Java iterates one million rows, reading floats then putting them through a little-endian buffer before writing.

**Limits** · Favorable payload handling. The merge still visits every ordinal to build its plan. Interleaving and deletions can shorten runs, conversion disables the raw fast path, and output implementations may split writes internally.

**History** · eb76a889c documents coalescing adjacent ordinals as a deliberate improvement. d43e2d1d2 added file streaming. (eb76a889c,d43e2d1d2)

**Follow-up** · Retain coalescing when bounding the merge plan and compare deletion-heavy and contiguous inputs separately.

Java · Lucene99FlatVectorsWriter.java L347 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsWriter.java#L347`) · Lucene99FlatVectorsWriter.java L350 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsWriter.java#L350`) · Lucene99FlatVectorsWriter.java L351 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsWriter.java#L351`) · Lucene99FlatVectorsWriter.java L352 (`java/core/src/java/org/apache/lucene/codecs/lucene99/Lucene99FlatVectorsWriter.java#L352`) · KnnVectorsWriter.java L430 (`java/core/src/java/org/apache/lucene/codecs/KnnVectorsWriter.java#L430`) · OffHeapFloatVectorValues.java L83 (`java/core/src/java/org/apache/lucene/codecs/lucene95/OffHeapFloatVectorValues.java#L83`)

Rust · vector_group.rs L61 (`crates/lucene-index/src/merge/vector_group.rs#L61`) · vector_group.rs L84 (`crates/lucene-index/src/merge/vector_group.rs#L84`) · vectors.rs L1223 (`crates/lucene-codecs/src/vectors.rs#L1223`) · vectors.rs L1975 (`crates/lucene-codecs/src/vectors.rs#L1975`) · vectors.rs L1989 (`crates/lucene-codecs/src/vectors.rs#L1989`) · vectors.rs L2004 (`crates/lucene-codecs/src/vectors.rs#L2004`) · vectors.rs L1728 (`crates/lucene-codecs/src/vectors.rs#L1728`)

## W0297-01 · Auto sampling searches the numeric field list for each document value

P1 · primary · pending

On the document input path with F distinct eligible numeric fields per doc, position visits F(F+1)/2 entries per doc. At 65536 docs and 1000 fields this is 32.8 billion logical comparisons before window statistics. Java default format has no such sampling.

**Limits** · Limited to undecided auto mode. Prebuilt columns avoid the per-document lookup. A few fields may favor a compact vector. Flush delays can compete with refresh and query work.

**History** · Auto selects a shared format for block aggregation. No documented reason for repeated linear resolution. (bef9a92eb)

**Follow-up** · Check field ordinal mapping and whether sampling can reuse column construction.

Java · Lucene104Codec.java L192 (`java/core/src/java/org/apache/lucene/codecs/lucene104/Lucene104Codec.java#L192`)

Rust · adaptive_auto.rs L134 (`crates/lucene-index/src/adaptive_auto.rs#L134`) · index_writer.rs L2504 (`crates/lucene-index/src/index_writer.rs#L2504`) · index_writer.rs L2522 (`crates/lucene-index/src/index_writer.rs#L2522`) · index_writer.rs L2533 (`crates/lucene-index/src/index_writer.rs#L2533`)

## W0297-02 · Wide auto samples recheck presence by linear scan under the chooser lock

P2 · primary · pending

For F present dense fields the membership loop visits F(F+1)/2 elements per flush even with one doc. Missing historical fields each add F failures. Concurrent decision reads use the same mutex.

**Limits** · Only during sampling. Low field counts avoid hash overhead. This is separate from per-document lookup and also applies to prebuilt columns.

**History** · Tail clearing intentionally breaks runs across gaps. Choice of membership structure unexplained. (bef9a92eb)

**Follow-up** · Review generation markers or set membership for frequent small flushes.

Java · Lucene104Codec.java L192 (`java/core/src/java/org/apache/lucene/codecs/lucene104/Lucene104Codec.java#L192`)

Rust · adaptive_auto.rs L139 (`crates/lucene-index/src/adaptive_auto.rs#L139`) · adaptive_auto.rs L153 (`crates/lucene-index/src/adaptive_auto.rs#L153`) · adaptive_auto.rs L157 (`crates/lucene-index/src/adaptive_auto.rs#L157`)

## W0297-03 · The flush crossing the auto threshold can change the persisted format decision

P2 · primary · pending

For 131072 docs, 64 ordered windows of distinct constant values 0 through 63 followed by 64 alternating 0 and 100 gives false in one flush and true in two. Whole slices enter before threshold check.

**Limits** · Only auto mode. No value corruption inferred. More samples may be representative but the same input can select different scan and aggregation tradeoffs across flush sizes.

**History** · Auto aims to choose once across small segments. No explicit rationale for including all threshold overshoot. (bef9a92eb)

**Follow-up** · Compare decision stability with a capped prefix and preserve deliberate handling of absent columns.

Java · Lucene104Codec.java L192 (`java/core/src/java/org/apache/lucene/codecs/lucene104/Lucene104Codec.java#L192`)

Rust · adaptive_auto.rs L149 (`crates/lucene-index/src/adaptive_auto.rs#L149`) · adaptive_auto.rs L161 (`crates/lucene-index/src/adaptive_auto.rs#L161`) · adaptive_auto.rs L189 (`crates/lucene-index/src/adaptive_auto.rs#L189`) · index_writer.rs L2533 (`crates/lucene-index/src/index_writer.rs#L2533`)

## W0297-04 · A single extreme value can qualify an otherwise unclustered index for adaptive encoding

P2 · primary · pending

Alternate 0 and 100 for 65536 docs except one 10000. Median window width stays 100 while whole span becomes 10000. The threshold passes even though every window spans both ordinary values. A filter at 50 gains no pruning from those bounds.

**Limits** · Auto heuristic only. Other aggregation statistics may still help. One column changes format policy across unrelated columns and actual speed is workload dependent.

**History** · Index-wide selection aims to support aggregations over other metrics when a filter clusters. (bef9a92eb)

**Follow-up** · Assess robust reference spans and distributions with rare sentinels.

Java · Lucene104Codec.java L192 (`java/core/src/java/org/apache/lucene/codecs/lucene104/Lucene104Codec.java#L192`)

Rust · adaptive_auto.rs L164 (`crates/lucene-index/src/adaptive_auto.rs#L164`) · adaptive_auto.rs L180 (`crates/lucene-index/src/adaptive_auto.rs#L180`) · adaptive_auto.rs L191 (`crates/lucene-index/src/adaptive_auto.rs#L191`)

## W0297-05 · Equivalent separately constructed search deletes cannot share a packet key

P2 · primary · pending

Repeated independent construction of an equivalent boolean predicate creates distinct Arc addresses. Rust retains each and opens a segment reader per resolution. Java can replace equal query keys. N equivalent submissions can repeat the scorer walk N times within one packet.

**Limits** · Clones share keys and arbitrary closures cannot safely be compared by printed text. Applies to equivalent typed queries with stable equality in Java. Separate from EX211 hit staging.

**History** · Late binding preserves cutoff and failure behavior. Identity deliberately avoids unsafe conflation. (7abe6439c)

**Follow-up** · Trace repeated typed predicates and whether canonical equality is feasible for those builders.

Java · BufferedUpdates.java L110 (`java/core/src/java/org/apache/lucene/index/BufferedUpdates.java#L110`) · FrozenBufferedUpdates.java L387 (`java/core/src/java/org/apache/lucene/index/FrozenBufferedUpdates.java#L387`)

Rust · search.rs L31 (`crates/lucene-index/src/buffered_updates/search.rs#L31`) · search.rs L43 (`crates/lucene-index/src/buffered_updates/search.rs#L43`) · buffered_updates.rs L346 (`crates/lucene-index/src/buffered_updates.rs#L346`) · delete_query.rs L16 (`crates/lucene-search/src/delete_query.rs#L16`) · index_writer.rs L11021 (`crates/lucene-index/src/index_writer.rs#L11021`)

## W0297-06 · Doc values update buffers duplicate keys and repeated values per entry

P2 · primary · pending

Java appends term bytes to pooled storage and retains a single numeric value for uniform updates with a sorted finish path. Rust clones each term including field string, stores a tagged value per entry and sorts destination buckets only. One million identical-value updates retain a million records and individual nonempty key buffers.

**Limits** · Both retain term data. Rust avoids sort work and keeps arrival order for mixed resets. Draining avoids an additional packet copy. Pressure is on indexing and shared memory.

**History** · Later freeze optimization moved entries without changing the per-entry layout. No explicit justification for skipping repeated-value storage. (eb76a889c,a7852e477)

**Follow-up** · Inspect same-field uniform batches and reset semantics before considering compact storage.

Java · FieldUpdatesBuffer.java L182 (`java/core/src/java/org/apache/lucene/index/FieldUpdatesBuffer.java#L182`) · FieldUpdatesBuffer.java L214 (`java/core/src/java/org/apache/lucene/index/FieldUpdatesBuffer.java#L214`) · FieldUpdatesBuffer.java L219 (`java/core/src/java/org/apache/lucene/index/FieldUpdatesBuffer.java#L219`)

Rust · buffered_updates.rs L355 (`crates/lucene-index/src/buffered_updates.rs#L355`) · buffered_updates.rs L365 (`crates/lucene-index/src/buffered_updates.rs#L365`) · buffered_updates.rs L369 (`crates/lucene-index/src/buffered_updates.rs#L369`) · buffered_updates.rs L483 (`crates/lucene-index/src/buffered_updates.rs#L483`)

## W0297-07 · Frozen term deletes keep independent term allocations instead of prefix coding

P2 · primary · pending

Sorted Rust packets retain Arc terms with complete owned field and byte strings. A million distinct keys sharing a 64-byte prefix retain at least 64 MB of repeated prefix bytes alone. Java prefix codes ordered terms.

**Limits** · Shared Arcs avoid duplicating payload across private and global packets and avoid decoding. Incremental cost depends on other owners. No query correctness change.

**History** · Move-on-freeze reduces copying but retains full key representation. (eb76a889c,a7852e477)

**Follow-up** · Compare retained bytes across pending packets for random and common-prefix identifiers.

Java · FrozenBufferedUpdates.java L88 (`java/core/src/java/org/apache/lucene/index/FrozenBufferedUpdates.java#L88`) · FrozenBufferedUpdates.java L90 (`java/core/src/java/org/apache/lucene/index/FrozenBufferedUpdates.java#L90`)

Rust · buffered_updates.rs L437 (`crates/lucene-index/src/buffered_updates.rs#L437`) · buffered_updates.rs L471 (`crates/lucene-index/src/buffered_updates.rs#L471`) · buffered_updates.rs L477 (`crates/lucene-index/src/buffered_updates.rs#L477`)

## W0297-08 · Derived stream default issues generation zero

P2 · primary · pending

Derived Default initializes next_gen to zero while new and Java start at one. Default therefore issues the unpublished flush generation on the first reservation or push.

**Limits** · Writer explicitly calls new. This is a public API discrepancy with no demonstrated production delete loss.

**History** · Original stream implementation distinguishes unpublished packets but gives no separate contract for Default. (eb76a889c)

**Follow-up** · Check external construction and align documented first-generation semantics.

Java · BufferedUpdatesStream.java L55 (`java/core/src/java/org/apache/lucene/index/BufferedUpdatesStream.java#L55`) · BufferedUpdatesStream.java L67 (`java/core/src/java/org/apache/lucene/index/BufferedUpdatesStream.java#L67`)

Rust · buffered_updates.rs L565 (`crates/lucene-index/src/buffered_updates.rs#L565`) · buffered_updates.rs L573 (`crates/lucene-index/src/buffered_updates.rs#L573`) · buffered_updates.rs L588 (`crates/lucene-index/src/buffered_updates.rs#L588`) · buffered_updates.rs L500 (`crates/lucene-index/src/buffered_updates.rs#L500`) · index_writer.rs L5515 (`crates/lucene-index/src/index_writer.rs#L5515`)

