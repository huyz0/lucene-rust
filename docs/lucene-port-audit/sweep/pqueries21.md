# MoreLikeThis

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries21-mlt_constructor_model"></a>
## Mlt constructor model

Default constructors keep an index reader and score candidates using Classic IDF. Rust over accepts just the statistics provider. Java also exposes model accessors and a model-taking constructor.

The selection call in Rust uses Classic explicitly. Search-time similarity for generated queries is separate.

**Compared paths** · MoreLikeThis.java:295–310,660 vs mlt.rs:202–245,414 and similarities.rs:241–249,505–508

**Commits** · `ec5be733e`

- MoreLikeThis.java L295 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThis.java#L295`) · M33558, M33559, M33560, M33561

<a id="pqueries21-mlt_boost_policy"></a>
## Mlt boost policy

Rust public settings replace trivial accessors. Both start with boosting disabled and a factor of one. The first removed score supplies the divisor when applying the factor.

Constant work setting these options. Formula comparison assumes finite positive scores.

**Compared paths** · MoreLikeThis.java:281–292,416–428,600–606 vs mlt.rs:209–210,237–238,367–375

**Commits** · `ec5be733e`

- MoreLikeThis.java L281 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThis.java#L281`) · M33556, M33557, M33571, M33572

<a id="pqueries21-mlt_analyzer_fields"></a>
## Mlt analyzer fields

Both start with no analyzer and a contents field list. Clearing the list to null or None enables deferred discovery on the document and map paths.

Rust owns field names and borrows an analyzer. Raw text entry uses a separate field.

**Compared paths** · MoreLikeThis.java:318–330,436–449 vs mlt.rs:205,211,233,239,339–357,495–502

**Commits** · `ec5be733e`

- MoreLikeThis.java L318 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThis.java#L318`) · M33562, M33563, M33573, M33574

<a id="pqueries21-mlt_frequency_limits"></a>
## Mlt frequency limits

Direct thresholds cover minimum source term frequency and minimum and maximum index document frequency. Percentage assignment computes maxDoc times percentage divided by 100 in a wide integer before checked conversion to 32 bits.

Percentage replaces the absolute maximum. Aggregating maxDoc depends on the statistics provider.

**Compared paths** · MoreLikeThis.java:338–407 vs mlt.rs:34–40,206–208,234–236,248–254,401–413

**Commits** · `ec5be733e`

- MoreLikeThis.java L338 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThis.java#L338`) · M33564, M33565, M33566, M33567, M33568, M33569, M33570

<a id="pqueries21-mlt_word_limits"></a>
## Mlt word limits

Zero disables each length check. Both use UTF-16 units and consult the optional stop set. Rust computes length from the UTF-8 term and stores string keys.

The Rust length calculation walks the term. Only textual keys compared here.

**Compared paths** · MoreLikeThis.java:457–509,844–853 vs mlt.rs:213–215,241–243,522–533

**Commits** · `ec5be733e`

- MoreLikeThis.java L457 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThis.java#L457`) · M33575, M33576, M33577, M33578, M33579, M33580, M33596

<a id="pqueries21-mlt_size_limits"></a>
## Mlt size limits

Query term and per-input token limits are plain properties defaulting to 25 and 5000. One bounds the candidate heap and the other gates analysis before noise filtering.

Base Rust limits use unsigned sizes. The separate query wrapper accepts a signed term limit.

**Compared paths** · MoreLikeThis.java:517–546 vs mlt.rs:33–42,212,216,240,244,387–389,509–512

**Commits** · `ec5be733e`

- MoreLikeThis.java L517 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThis.java#L517`) · M33581, M33582, M33583, M33584

<a id="pqueries21-mlt_document_entry"></a>
## Mlt document entry

Document and map calls resolve indexed fields when absent, retain names and turn a candidate queue into optional terms. Rust walks leaf field metadata and tests previously collected names in a vector.

Discovery requires an actual reader. Calls reuse resolved names until settings are replaced.

**Compared paths** · MoreLikeThis.java:554–575 vs mlt.rs:262–265,286–298,339–357

**Commits** · `ec5be733e`

- MoreLikeThis.java L554 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThis.java#L554`) · M33585, M33586

<a id="pqueries21-mlt_text_entry"></a>
## Mlt text entry

Readers or texts contribute analyzer frequencies to a shared field map. A single text may instead supply an interesting-terms request using the same queue construction.

The query-producing call accepts multiple texts and applies its token budget separately to each.

**Compared paths** · MoreLikeThis.java:583–589,879–883 vs mlt.rs:272–279,314–323

**Commits** · `ec5be733e`

- MoreLikeThis.java L583 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThis.java#L583`) · M33587, M33597

<a id="pqueries21-mlt_query_assembly"></a>
## Mlt query assembly

Candidates are popped from the low-score end and converted to SHOULD terms, optionally boosted relative to the first score. Rust checks clause count at append and Java catches the builder exception.

Clause count and heap capacity are separate bounds. Removing each candidate costs up to logarithmic heap work.

**Compared paths** · MoreLikeThis.java:592–617 vs mlt.rs:360–383,590–594

**Commits** · `ec5be733e`

- MoreLikeThis.java L592 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThis.java#L592`) · M33588

<a id="pqueries21-mlt_queue_selection"></a>
## Mlt queue selection

Capacity is the smaller of the configured limit and total per-field key count. Frequency thresholds filter before TF times IDF. Only a stronger score replaces a full heap root. Rust sorts synthetic bucket positions to model Java encounter order.

No tree-bin model. Unknown field document count falls back to maxDoc in Rust and numDocs in Java. Concrete readers here supply counts.

**Compared paths** · MoreLikeThis.java:625–686 vs mlt.rs:46–95,98–136,386–435

**Commits** · `ec5be733e`, `c49f72709`, `843b2efd6`

- MoreLikeThis.java L625 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThis.java#L625`) · M33589, M33590

<a id="pqueries21-mlt_describe_params"></a>
## Mlt describe params

Java formats seven settings including joined fields. The same settings are readable from Rust MoreLikeThis. Debug formatting in this file belongs to MoreLikeThisQuery.

No corresponding base parameter string method identified. Diagnostic scope.

**Compared paths** · MoreLikeThis.java:689–705 vs mlt.rs:201–245,614–626

**Commits** · `ec5be733e`

- MoreLikeThis.java L689 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThis.java#L689`) · M33591

<a id="pqueries21-mlt_document_terms"></a>
## Mlt document terms

Rust locates the local ID by walking leaves and loads its term vectors once. Java requests vectors per field. Both prefer vector frequencies and otherwise retrieve the stored document for each missing vector and analyze text values.

Only the document entry point needs location. Stored binary values are skipped. Rust collects owned strings for each selected field.

**Compared paths** · MoreLikeThis.java:712–740 vs mlt.rs:141–151,439–485,537–552

**Commits** · `ec5be733e`, `c49f72709`, `d3957da31`

- MoreLikeThis.java L712 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThis.java#L712`) · M33592

<a id="pqueries21-mlt_field_map"></a>
## Mlt field map

Each configured field contributes frequencies from all its values. Java looks up collections by name and converts non-null objects to strings. Rust accepts string vectors and searches pairs for the first matching field.

Equivalent input comparison assumes unique names. A slice lookup can visit every supplied pair per field.

**Compared paths** · MoreLikeThis.java:742–758 vs mlt.rs:286–299

**Commits** · `ec5be733e`

- MoreLikeThis.java L742 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThis.java#L742`) · M33593

<a id="pqueries21-mlt_vector_counts"></a>
## Mlt vector counts

Each vector term passes through UTF-8 conversion and noise filtering before its frequency is added. Rust stores first-seen words, indices and wrapping counters instead of mutable integer wrappers.

Valid textual terms assumed. This path uses vector frequency without imposing the analyzer token budget.

**Compared paths** · MoreLikeThis.java:766–792,963–969 vs mlt.rs:162–181,456–464

**Commits** · `ec5be733e`

- MoreLikeThis.java L766 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThis.java#L766`) · M33594, M33604, M33605

<a id="pqueries21-mlt_analyzed_counts"></a>
## Mlt analyzed counts

Analyzer presence is checked before opening a stream. Reset, token increments, cap check, noise filtering, token frequency addition and end follow the same sequence.

Each call can consume a token beyond the budget before breaking. Tokenizer preparation costs depend on the analyzer.

**Compared paths** · MoreLikeThis.java:801–836 vs mlt.rs:171–181,489–520

**Commits** · `ec5be733e`

- MoreLikeThis.java L801 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThis.java#L801`) · M33595

<a id="pqueries21-mlt_interesting_terms"></a>
## Mlt interesting terms

Both entry points obtain a queue, pop in ascending retained score order and stop at the term budget. Java reserves an output list by configured maximum. Rust grows output on demand and clones each popped record.

The queue itself is separately bounded by total distinct candidates and the configured maximum. Confirmed by conjunction. With one eligible term and max_query_terms 100000000 Java reserves 100 million list slots at lines 889 and 914. Rust caps the heap by distinct count at 387–389 and grows output on demand at 326–333.

**Compared paths** · MoreLikeThis.java:888–901,913–926 vs mlt.rs:305–336,590–594

**Commits** · `ec5be733e`

- MoreLikeThis.java L888 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThis.java#L888`) · M33598, M33599

<a id="pqueries21-mlt_heap_records"></a>
## Mlt heap records

ScoreTerm retains term, field and score. Java mutates the root object and Rust replaces the indexed record. Both heaps use strict score less-than and repair the root after replacement.

Heap work scales logarithmically per insertion or replacement. Rust owns field and term strings.

**Compared paths** · MoreLikeThis.java:930–956 vs mlt.rs:154–160,416–430,555–595 and intervals/iterators.rs:254–267

**Commits** · `ec5be733e`

- MoreLikeThis.java L930 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThis.java#L930`) · M33600, M33601, M33602, M33603

<a id="pqueries21-mlt_wrapper_settings"></a>
## Mlt wrapper settings

Wrapper construction stores analyzer, text, field names, a separate field argument and settings. Defaults include a fraction of 0.3, minimum frequency one, five maximum terms and an unset document threshold sentinel. Rust uses public fields and an Arc analyzer.

The base object and its wrapper have separate defaults. Java can assign nulls in setters where Rust requires values.

**Compared paths** · MoreLikeThisQuery.java:36–57,89–151 vs mlt.rs:599–612,644–663

**Commits** · `ec5be733e`

- MoreLikeThisQuery.java L51 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThisQuery.java#L51`) · M33606, M33609, M33610, M33611, M33612, M33613, M33614, M33615, M33616, M33617, M33618, M33619, M33620, M33621, M33622, M33623, M33624

<a id="pqueries21-mlt_wrapper_rewrite"></a>
## Mlt wrapper rewrite

A temporary selector receives the configured fields, analyzer, limits and stop words and analyzes the explicit field text. Java rebuilds the Boolean query and Rust updates the generated query directly. Both scale clause count by the configured fraction and truncate.

Rust clones the field list and optional stop set and validates negative limits during rewrite. Java can defer invalid minimum checks.

**Compared paths** · MoreLikeThisQuery.java:59–79 vs mlt.rs:670–697

**Commits** · `ec5be733e`

- MoreLikeThisQuery.java L59 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThisQuery.java#L59`) · M33607

<a id="pqueries21-mlt_wrapper_display"></a>
## Mlt wrapper display

Both emit the literal like prefix and the input text without field names. Rust streams the text into the formatter.

Rendering scales with text length. Output excludes selection settings.

**Compared paths** · MoreLikeThisQuery.java:84–87 vs mlt.rs:700–705

**Commits** · `ec5be733e`

- MoreLikeThisQuery.java L84 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThisQuery.java#L84`) · M33608

<a id="pqueries21-mlt_wrapper_equality"></a>
## Mlt wrapper equality

Both compare text, field list, explicit field, thresholds and stop words. Java hashes the same attributes and compares canonical float bits. Rust uses PartialEq with Arc identity for analyzer and numerical float equality.

Equality can traverse the settings collections. No standalone Rust Hash implementation identified for this wrapper.

**Compared paths** · MoreLikeThisQuery.java:153–182 vs mlt.rs:629–642

**Commits** · `ec5be733e`

- MoreLikeThisQuery.java L153 (`java/queries/src/java/org/apache/lucene/queries/mlt/MoreLikeThisQuery.java#L153`) · M33625, M33626, M33627

