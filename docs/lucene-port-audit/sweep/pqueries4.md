# Value adapters, sort and document value access

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries4-pq4-bridge_double_reads"></a>
## Pq4 bridge double reads

A double read advances to the requested doc and substitutes zero on absence. Existence checks the exact advance independently. Rust binds the producer through prepared function state.

Requires forward access and the corresponding context. Neither test distinguishes a stored zero by value alone.

**Compared paths** · ValueSource.java:316–327 vs function/queries.rs:900–915,921–943

**Commits** · `951494268`

- ValueSource.java L316 (`java/queries/src/java/org/apache/lucene/queries/function/ValueSource.java#L316`) · M32266, M32267

<a id="pqueries4-pq4-bridge_double_order"></a>
## Pq4 bridge double order

Java delegates sorting to the wrapped producer. Rust consults native_sort_field and otherwise builds the generic source sort, whose column construction supplies a leaf without a score cell.

The fallback concerns wrappers without a native descriptor.

**Compared paths** · ValueSource.java:331–335 vs function/queries.rs:921–949,966–1018 and function/mod.rs:1271–1276

**Commits** · `951494268`

- ValueSource.java L331 (`java/queries/src/java/org/apache/lucene/queries/function/ValueSource.java#L331`) · M32268

<a id="pqueries4-pq4-bridge_double_identity"></a>
## Pq4 bridge double identity

Java forwards equality and hash to the producer and describes the source via its string form. Rust delegates description and compares dynamic value sources through their description strings.

Description work depends on the wrapped source. The bridge also recognizes its own reverse conversion.

**Compared paths** · ValueSource.java:337–353 vs function/queries.rs:934–953 and function/mod.rs:1286–1288

**Commits** · `951494268`

- ValueSource.java L337 (`java/queries/src/java/org/apache/lucene/queries/function/ValueSource.java#L337`) · M32269, M32270, M32271

<a id="pqueries4-pq4-source_order_prepare"></a>
## Pq4 source order prepare

Java turns a rewriteable sort into a prepared comparator source with a fresh context. Rust registers the custom source and its explicit rewrite prepares sortable longs by physical doc in each leaf.

Preparation scales with total maxDoc for the generic Rust path. A native sort can use another comparator.

**Compared paths** · ValueSource.java:369–383 vs function/queries.rs:961–1018 and top_field.rs:367–383

**Commits** · `951494268`, `3953a0eba`

- ValueSource.java L369 (`java/queries/src/java/org/apache/lucene/queries/function/ValueSource.java#L369`) · M32272, M32273, M32274

<a id="pqueries4-pq4-source_order_factory"></a>
## Pq4 source order factory

The Java factory retains the context and supplies a double array of numHits slots. The Rust factory distinguishes unprepared state from a prepared map shared across comparators with hit storage managed by the collector.

Prepared columns are separate from requested top K. The unprepared comparator reports its state during leaf opening.

**Compared paths** · ValueSource.java:389–415 vs function/queries.rs:982–990,1022–1060

**Commits** · `951494268`

- ValueSource.java L389 (`java/queries/src/java/org/apache/lucene/queries/function/ValueSource.java#L389`) · M32275, M32276, M32277

<a id="pqueries4-pq4-source_order_slots"></a>
## Pq4 source order slots

Java binds leaf values and copies one double per selected slot. Rust binds the column by doc base, retrieves a sortable long as a custom key and writes the selected slot. Comparisons use the corresponding key ordering.

One prepared read per retrieval. Column lookup requires the reader layout used at rewrite.

**Compared paths** · ValueSource.java:417–435,447–450 vs function/queries.rs:1063–1102 and top_field.rs:3737–3751,4176–4214

**Commits** · `951494268`

- ValueSource.java L417 (`java/queries/src/java/org/apache/lucene/queries/function/ValueSource.java#L417`) · M32278, M32280, M32281, M32284

<a id="pqueries4-pq4-source_order_boundaries"></a>
## Pq4 source order boundaries

Java stores top and bottom doubles and compares them with the requested document. Rust stores custom keys in collector state and compares through the custom comparator or its default value comparison, applying the direction multiplier.

Per-key work is bounded after preparation. Later sort keys are consulted only for ties.

**Compared paths** · ValueSource.java:422–425,437–445,452–456 vs top_field.rs:165–210,4103–4174 and function/queries.rs:1063–1102

**Commits** · `951494268`

- ValueSource.java L422 (`java/queries/src/java/org/apache/lucene/queries/function/ValueSource.java#L422`) · M32279, M32282, M32283, M32285

<a id="pqueries4-pq4-function_approximation_cost"></a>
## Pq4 function approximation cost

Both expose the full leaf as the approximation and evaluate a predicate per candidate. A range costs five plus the source cost. Rust represents the unconditional variant with no matcher and zero match cost.

The estimate guides planning. Sparse matches alone do not shrink this approximation.

**Compared paths** · ValueSourceScorer.java:45–67,107–110 vs function/queries.rs:125–196 and exec/function.rs:190–217

**Commits** · `951494268`, `fdcbd8d08`

- ValueSourceScorer.java L45 (`java/queries/src/java/org/apache/lucene/queries/function/ValueSourceScorer.java#L45`) · M32286, M32287, M32288, M32289, M32295

<a id="pqueries4-pq4-function_approximation_iterator"></a>
## Pq4 function approximation iterator

Java exposes both exact and two-phase iterators over the same current document. Rust advances the approximation directly and exact helpers skip rejected docs. Its batch predicate merges ordered matched IDs back into keep flags.

The batch merge assumes ascending candidates. Exact access can inspect every intervening rejection.

**Compared paths** · ValueSourceScorer.java:69–82 vs exec/function.rs:190–216,265–286 and exec/mod.rs:462–481

**Commits** · `951494268`, `fdcbd8d08`

- ValueSourceScorer.java L69 (`java/queries/src/java/org/apache/lucene/queries/function/ValueSourceScorer.java#L69`) · M32290, M32291, M32292

<a id="pqueries4-pq4-function_range_scores"></a>
## Pq4 function range scores

Both use float values, floor negative infinity and NaN at negative maximum finite float and expose positive infinity as the maximum. Rust applies this normalization to batches of live runs as well.

The score bound supplies no finite pruning threshold. This concerns the range scorer and its own scoring rule.

**Compared paths** · ValueSourceScorer.java:84–97 vs function/queries.rs:198–210 and exec/function.rs:218–261

**Commits** · `951494268`, `fdcbd8d08`

- ValueSourceScorer.java L84 (`java/queries/src/java/org/apache/lucene/queries/function/ValueSourceScorer.java#L84`) · M32293, M32294

<a id="pqueries4-pq4-bool_native_casts"></a>
## Pq4 bool native casts

Java subclasses supply boolVal. Rust wraps a typed trait object with the corresponding getter. The six primitive numeric conversions map true to one and false to zero with one boolean read.

Numeric projections alone do not convey presence.

**Compared paths** · BoolDocValues.java:32–67 vs function/docvalues.rs:546–574,624–626

**Commits** · `951494268`

- BoolDocValues.java L32 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/BoolDocValues.java#L32`) · M32296, M32297, M32298, M32299, M32300, M32301, M32302, M32303

<a id="pqueries4-pq4-bool_display_and_object"></a>
## Pq4 bool display and object

Both format lowercase boolean text, guard the object result by exists and compose the source description with the text. Rust uses an explicit null enum variant.

Formatting costs scale with the description. The text getter reads the primitive directly.

**Compared paths** · BoolDocValues.java:69–82 vs function/docvalues.rs:575–592

**Commits** · `951494268`

- BoolDocValues.java L69 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/BoolDocValues.java#L69`) · M32304, M32305, M32306

<a id="pqueries4-pq4-bool_mutable_filler"></a>
## Pq4 bool mutable filler

Both read the boolean and existence separately into reusable mutable state. Rust replaces the boolean enum variant while Java mutates its fields.

Constant-size output, with getter work dependent on the source.

**Compared paths** · BoolDocValues.java:84–100 vs function/docvalues.rs:593–607

**Commits** · `951494268`

- BoolDocValues.java L84 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/BoolDocValues.java#L84`) · M32307, M32308, M32309

<a id="pqueries4-pq4-term_docvalues_open"></a>
## Pq4 term docvalues open

Both accept an existing sorted cursor or obtain one by field. Java wraps runtime failures in a field-specific exception. Rust converts get_sorted errors into an IllegalState message naming the field and cause.

Cursor construction depends on the codec. Java checked I/O and Rust error propagation have different type boundaries.

**Compared paths** · DocTermsIndexDocValues.java:44–52,190–206 vs function/docvalues.rs:717–754

**Commits** · `951494268`

- DocTermsIndexDocValues.java L44 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/DocTermsIndexDocValues.java#L44`) · M32310, M32311, M32327, M32328

<a id="pqueries4-pq4-term_docvalues_presence"></a>
## Pq4 term docvalues presence

Both maintain a nondecreasing doc ID, advance only when the cursor is behind, and use minus one for a gap. Existence and boolean results test ordinal presence. The number of ordinals comes from dictionary cardinality.

A repeated lookup can reuse the current cursor. Backwards document requests fail.

**Compared paths** · DocTermsIndexDocValues.java:54–69,73–86,109–112 vs function/docvalues.rs:756–773,784–793,809–811

**Commits** · `951494268`

- DocTermsIndexDocValues.java L54 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/DocTermsIndexDocValues.java#L54`) · M32312, M32314, M32315, M32316, M32319

<a id="pqueries4-pq4-term_docvalues_projection"></a>
## Pq4 term docvalues projection

Both clear the requested byte target and return a presence flag. Java copies a looked-up BytesRef and uses spare characters for text. Rust obtains owned bytes before extending the target and decodes text via from_utf8_lossy. The concrete object representation is nullable text.

Work is proportional to term length. Byte projection avoids any text-decoding policy. EX142 confirmed by cache and conjunction. A million reads of one 128-byte sorted term allocate 128 MB cumulative intermediate bytes plus target copies. Group filler transfers the new vector directly without second copy. Java reuses a builder. See reader/segment.rs:719–721, function/docvalues.rs:794–802,851–863 and 2066cf8ba,60169da32.

**Compared paths** · DocTermsIndexDocValues.java:88–107,114–115,162–165 vs function/docvalues.rs:775–780,794–814,847–850 and reader/segment.rs:719–721

**Commits** · `951494268`, `2066cf8ba`, `60169da32`

- DocTermsIndexDocValues.java L88 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/DocTermsIndexDocValues.java#L88`) · M32317, M32318, M32320, M32323

<a id="pqueries4-pq4-term_docvalues_ord_range"></a>
## Pq4 term docvalues ord range

Rust specializes the Java toTerm hook to identity. Both locate dictionary bounds once, adjust exclusive exact endpoints or round absent ones inward, then test existing ordinals using float comparison.

Single precision constrains ordinal resolution for large dictionaries. This checks membership independent of scoring support.

**Compared paths** · DocTermsIndexDocValues.java:71,117–160 vs function/docvalues.rs:717–721,815–846 and function/mod.rs:743–746

**Commits** · `951494268`

- DocTermsIndexDocValues.java L71 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/DocTermsIndexDocValues.java#L71`) · M32313, M32321, M32322

<a id="pqueries4-pq4-term_docvalues_filler"></a>
## Pq4 term docvalues filler

The Java filler clears and refills a mutable byte builder and sets existence from the ordinal. Rust transfers the owned lookup vector into a replacement string variant and uses the option to set presence.

Present empty bytes remain distinct from missing. Lookup storage varies by cursor implementation.

**Compared paths** · DocTermsIndexDocValues.java:167–187 vs function/docvalues.rs:775–780,851–864 and reader/segment.rs:719–721

**Commits** · `951494268`, `2066cf8ba`, `60169da32`

- DocTermsIndexDocValues.java L167 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/DocTermsIndexDocValues.java#L167`) · M32324, M32325, M32326

<a id="pqueries4-pq4-double_native_casts"></a>
## Pq4 double native casts

Both derive numeric getters and nonzero boolean from the native double. Rust converts via i32 before narrowing to byte or short, matching the saturating conversion then truncation, with NaN mapping to integer zero.

One native read per conversion. Rounding to float or integral values can discard information.

**Compared paths** · DoubleDocValues.java:34–69 vs function/docvalues.rs:33–42,462–489,538–540

**Commits** · `951494268`

- DoubleDocValues.java L34 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/DoubleDocValues.java#L34`) · M32329, M32330, M32331, M32332, M32333, M32334, M32335, M32336

<a id="pqueries4-pq4-double_native_representation"></a>
## Pq4 double native representation

The default textual result uses double formatting, the object representation tests existence and the diagnostic string combines a source description and the primitive text.

The Rust formatting helper has separate handling for very small values. No exhaustive floating-point rendering check is implied.

**Compared paths** · DoubleDocValues.java:71–84 vs function/docvalues.rs:490–507

**Commits** · `951494268`, `b8f703fd8`

- DoubleDocValues.java L71 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/DoubleDocValues.java#L71`) · M32337, M32338, M32339

<a id="pqueries4-pq4-double_native_intervals"></a>
## Pq4 double native intervals

Both parse bounds once with infinity defaults and exclude missing values. Java picks one of four predicate implementations, Rust uses two inclusion flags for the same four comparison combinations over doubles.

The ordinary comparisons reject NaN. Bound text acceptance depends on the parser and is separate from the comparison.

**Compared paths** · DoubleDocValues.java:86–147 vs function/docvalues.rs:523–532 and function/mod.rs:186–237,620–631,710–734

**Commits** · `951494268`

- DoubleDocValues.java L86 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/DoubleDocValues.java#L86`) · M32340, M32341, M32342, M32343, M32344

<a id="pqueries4-pq4-double_native_fill"></a>
## Pq4 double native fill

Java creates a mutable double holder. Rust creates the corresponding tagged value. Both read double first then existence for each fill, keeping constant-sized output.

The two reads can share underlying cursor state. This row covers the outer filler method.

**Compared paths** · DoubleDocValues.java:149–165 vs function/docvalues.rs:508–522

**Commits** · `951494268`

- DoubleDocValues.java L149 (`java/queries/src/java/org/apache/lucene/queries/function/docvalues/DoubleDocValues.java#L149`) · M32345

