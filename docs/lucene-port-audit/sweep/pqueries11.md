# Sorted sets, frequencies and vectors

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries11-pq11_single"></a>
## Pq11 single

Java tests concrete class, name and nested source, then separately forwards weight creation to the child. Rust exposes the child through sources and uses default recursive preparation. Generic source equality checks pointer identity then rendered descriptions.

Comparison cost follows description length if addresses differ. Display equality is a separate criterion from the Java class test.

**Compared paths** · SingleFunction.java:44–54 ↔ function/valuesource/functions.rs:107–174 and function/mod.rs:1250–1255,1285–1289

**Commits** · `951494268`

- SingleFunction.java L44 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/SingleFunction.java#L44`) · M32828, M32829

<a id="pqueries11-pq11_set_sort"></a>
## Pq11 set sort

Both constructors default to MIN or preserve an explicit selector. Java allocates a SortedSetSortField. Rust offers a native string sort with matching selector and direction through the sort dispatcher.

Only sort specification creation, independent of the document iterator and comparator costs.

**Compared paths** · SortedSetFieldSource.java:42–54 ↔ function/valuesource/fields.rs:1371–1391,1412–1421 and function/queries.rs:966–974

**Commits** · `951494268`

- SortedSetFieldSource.java L42 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/SortedSetFieldSource.java#L42`) · M32830, M32831, M32832

<a id="pqueries11-pq11_set_values"></a>
## Pq11 set values

Open sorted-set values as a single-ordinal view. The selected indices are zero, last, lower median or upper median. Rust calls next_ord through that index, delegates term lookup and uses the original bounds' bytes. String conversion supplies the object value or null.

The dictionary must have fewer than 2^31−1 terms. Selector calls are separate from reader decoding on movement. Java unwraps singleton sets when possible. EX315 confirmed by conjunction and disjunction. One million distinct values on a single binary document with default MIN cause 8 MB of ordinal reads for direct ord_val(0). See reader/segment.rs:543–548,817–831 versus SortedSetSelector.java:112–117,158–162. 2066cf8ba introduced full-row loading.

**Compared paths** · SortedSetFieldSource.java:56–72 and SortedSetSelector.java:61–88,112–161 ↔ function/valuesource/fields.rs:340–439,1393–1404 and function/docvalues.rs:759–789,804–845

**Commits** · `951494268`, `2066cf8ba`

- SortedSetFieldSource.java L56 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/SortedSetFieldSource.java#L56`) · M32833, M32834, M32835

<a id="pqueries11-pq11_set_identity"></a>
## Pq11 set identity

Both render the field and selector with the same four selector names. Java combines the superclass hash and selector and checks both class and selector. Rust uses the generic source comparison on the rendered representation.

The Rust selector enum is non-null. No JVM object hash representation is required on the Rust side.

**Compared paths** · SortedSetFieldSource.java:74–95 ↔ function/valuesource/fields.rs:328–338,1405–1411 and function/mod.rs:1285–1289

**Commits** · `951494268`

- SortedSetFieldSource.java L74 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/SortedSetFieldSource.java#L74`) · M32836, M32837, M32838

<a id="pqueries11-pq11_sum"></a>
## Pq11 sum

An ordered list of values feeds a sum starting at 0f. Rust specializes a generic multi-source reduction. The batch loop evaluates each child over all requested docs then accumulates into output in source order using one reusable scratch float per doc.

Work scales with documents times source count before child-specific costs. Batching preserves each document's arithmetic order while changing evaluation order across documents.

**Compared paths** · SumFloatFunction.java:25–41 and MultiFloatFunction.java:74–85 ↔ function/valuesource/functions.rs:323–382,450–451,459–499

**Commits** · `951494268`, `fdcbd8d08`

- SumFloatFunction.java L25 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/SumFloatFunction.java#L25`) · M32839, M32840, M32841

<a id="pqueries11-pq11_sumttf_key"></a>
## Pq11 sumttf key

Keep one indexed field and render sumtotaltermfreq(field). Java uses class and indexed field as its key. Rust stores the owned field and uses pointer or description comparison for value sources.

String creation is proportional to field-name length. Equality of context entries is a distinct concern from query equality.

**Compared paths** · SumTotalTermFreqValueSource.java:37–48,76–86 ↔ function/valuesource/terms.rs:520–550 and function/mod.rs:1285–1289

**Commits** · `951494268`

- SumTotalTermFreqValueSource.java L37 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/SumTotalTermFreqValueSource.java#L37`) · M32842, M32843, M32844, M32848, M32849

<a id="pqueries11-pq11_sumttf_weight"></a>
## Pq11 sumttf weight

Java sums per-leaf Terms statistics in createWeight and caches one constant LongDocValues. Rust visits each leaf's field dictionary, uses wrapping i64 addition and stores WeightedLong in the context, constructing a constant adapter per get_values. Reads are independent of doc ID.

The dictionary and the separate OpenSegment termless statistics have different representations. The comparison here concerns weight creation on the supplied leaf contexts.

**Compared paths** · SumTotalTermFreqValueSource.java:50–74 ↔ function/valuesource/terms.rs:428–462,540–562 and function/mod.rs:1041–1061,1557–1573

**Commits** · `951494268`, `f276c09f1`

- SumTotalTermFreqValueSource.java L50 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/SumTotalTermFreqValueSource.java#L50`) · M32845, M32846, M32847

<a id="pqueries11-pq11_tf_source"></a>
## Pq11 tf source

Keep display and lookup inputs separately, use tf as the display name and resolve the indexed field's TFIDF implementation before exposing a float getter. Java obtains the searcher through context. Rust uses the similarity attached to the leaf.

Both require a TFIDF similarity. Actual tf computation belongs to the selected similarity and can include tf(0).

**Compared paths** · TFValueSource.java:41–70,133–160 ↔ function/valuesource/terms.rs:24–35,102–115,364–426

**Commits** · `951494268`

- TFValueSource.java L41 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/TFValueSource.java#L41`) · M32850, M32851, M32852

<a id="pqueries11-pq11_freq_source"></a>
## Pq11 freq source

A four-part source distinguishes rendered field and value from indexed field and bytes, names itself termfreq and opens one frequency cursor for an integer value adapter per leaf. Rust stores its formatted description with the adapter.

The raw integer source has no similarity requirement. Source construction and leaf cursor construction have separate ownership costs.

**Compared paths** · TermFreqValueSource.java:37–59,122–149 ↔ function/valuesource/terms.rs:102–115,304–362

**Commits** · `951494268`

- TermFreqValueSource.java L37 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/TermFreqValueSource.java#L37`) · M32864, M32865, M32866

<a id="pqueries11-pq11_freq_reset"></a>
## Pq11 freq reset

Both Java implementations recreate the terms iterator and seek the indexed key. Rust shares a TermPostings implementation owning field and term, opens a lazy Freqs cursor on a successful seek and resets at_doc to −1. The initial open and backward movement both use reset.

A found term requires an open postings input. The indexed key is owned per Rust cursor and reused across resets.

**Compared paths** · TFValueSource.java:71–131 and TermFreqValueSource.java:60–120 ↔ function/valuesource/terms.rs:236–278,355–356,418–420

**Commits** · `951494268`

- TFValueSource.java L71 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/TFValueSource.java#L71`) · M32853
- TermFreqValueSource.java L60 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/TermFreqValueSource.java#L60`) · M32867

<a id="pqueries11-pq11_freq_empty"></a>
## Pq11 freq empty

Java dummy postings have zero frequency and cost, −1 positions and offsets and exhausted docID, nextDoc and advance. TF returns null for payload and raw TermFreq throws. Rust represents no postings with None and maps advance to NO_MORE_DOCS.

Only document and frequency behavior is consumed by these getters. There is no exposed Rust dummy payload, positional or cost interface to exercise.

**Compared paths** · TFValueSource.java:84–127 and TermFreqValueSource.java:73–116 ↔ function/valuesource/terms.rs:263–277,286–294

**Commits** · `951494268`

- TFValueSource.java L84 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/TFValueSource.java#L84`) · M32854, M32855, M32856, M32857, M32858, M32859, M32860, M32861, M32862
- TermFreqValueSource.java L73 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/TermFreqValueSource.java#L73`) · M32868, M32869, M32870, M32871, M32872, M32873, M32874, M32875, M32876

<a id="pqueries11-pq11_freq_read"></a>
## Pq11 freq read

Backward requests reopen the cursor. Equal or forward requests advance only if behind the requested document. Read the matching frequency or zero on a miss. TF passes this value through the similarity and raw TermFreq returns it directly.

Rust defaults to one for matching postings without frequency data. Java wraps cursor IO exceptions while Rust propagates Result. Repeated backward access can repeat seeks.

**Compared paths** · TFValueSource.java:133–158 and TermFreqValueSource.java:122–147 ↔ function/valuesource/terms.rs:280–302,339–345,400–407

**Commits** · `951494268`

- TFValueSource.java L133 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/TFValueSource.java#L133`) · M32863
- TermFreqValueSource.java L122 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/TermFreqValueSource.java#L122`) · M32877

<a id="pqueries11-pq11_ttf_key"></a>
## Pq11 ttf key

Retain display field and value plus the actual indexed field and bytes. Render totaltermfreq with the display pair. Java equality and hashing use class and indexed pair. Rust's generic comparison uses address or display representation.

An indexed byte sequence need not be a UTF-8 rendering of the display value. These inputs play different roles in the weight calculation.

**Compared paths** · TotalTermFreqValueSource.java:41–56,83–94 ↔ function/valuesource/terms.rs:102–115,464–505 and function/mod.rs:1285–1289

**Commits** · `951494268`

- TotalTermFreqValueSource.java L41 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/TotalTermFreqValueSource.java#L41`) · M32878, M32879, M32880, M32884, M32885

<a id="pqueries11-pq11_ttf_weight"></a>
## Pq11 ttf weight

For each leaf Java requests totalTermFreq for the indexed Term. Rust seeks the exact bytes in a present field and wrapping-adds the term statistic when found. Store a reader-wide constant, returned for every doc without advancing postings.

One lookup per eligible leaf per weight. The Rust adapter requires a prepared context. A missing key contributes zero.

**Compared paths** · TotalTermFreqValueSource.java:58–81 ↔ function/valuesource/terms.rs:428–462,494–518

**Commits** · `951494268`

- TotalTermFreqValueSource.java L58 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/TotalTermFreqValueSource.java#L58`) · M32881, M32882, M32883

<a id="pqueries11-pq11_vector_field"></a>
## Pq11 vector field

Keep the source description, reject decreasing doc requests, test current doc before advancing and compare resulting docID. Java dispatches to a vector iterator. Rust walks ordinal-to-document mappings for either encoding. A present field without the expected vector encoding is rejected, while absent metadata is allowed.

Advance cost depends on skipped ordinals in Rust. The text method delegates to strVal, which a bare vector need not implement. This is the function package's field check.

**Compared paths** · VectorFieldFunction.java:33–83 ↔ function/valuesource/vectors.rs:35–54,64–161,172–207

**Commits** · `951494268`

- VectorFieldFunction.java L33 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/VectorFieldFunction.java#L33`) · M32886, M32887, M32888, M32889, M32890

<a id="pqueries11-pq11_vector_score"></a>
## Pq11 vector score

Open two operands once per leaf. The abstract Java comparison corresponds to Rust byte and float dispatch. Both operands must exist for exists. Missing vectors score zero, present vectors are dimension checked and scored. Double conversion widens the float, and text and description calls format that score.

Comparison work and temporary operand storage depend on dimension. No assertion of bitwise parity across hardware kernels or custom operands.

**Compared paths** · VectorSimilarityFunction.java:33–77 ↔ function/valuesource/vectors.rs:268–395

**Commits** · `951494268`, `f472d8705`

- VectorSimilarityFunction.java L33 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/VectorSimilarityFunction.java#L33`) · M32891, M32892, M32893, M32894, M32895, M32896, M32897, M32898

<a id="pqueries11-pq11_vector_key"></a>
## Pq11 vector key

Java equality checks class and ordered operands. Java hashing additionally includes the similarity, which also names the description. Rust renders the same ordered expression with similarity name and uses generic source comparison.

Rendered names and concrete operand identity are different comparison criteria. No conclusion about query deduplication follows from the Java hash alone.

**Compared paths** · VectorSimilarityFunction.java:79–100 ↔ function/valuesource/vectors.rs:25–33,396–406 and function/mod.rs:1285–1289

**Commits** · `951494268`

- VectorSimilarityFunction.java L79 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/VectorSimilarityFunction.java#L79`) · M32899, M32900, M32901

<a id="pqueries11-pq11_vector_list"></a>
## Pq11 vector list

Java retains and returns the supplied list. Rust takes ownership of a vector of shared sources and exposes a borrowed slice. Dimension is current length and the function name is vector.

The Java class is deprecated. A Rust caller cannot mutate the stored list through the shared getter.

**Compared paths** · VectorValueSource.java:38–53 ↔ function/valuesource/vectors.rs:413–440,497–500

**Commits** · `951494268`

- VectorValueSource.java L38 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/VectorValueSource.java#L38`) · M32902, M32903, M32904, M32905

<a id="pqueries11-pq11_vector_fill"></a>
## Pq11 vector fill

Open each source once per leaf. Java specializes two components into x and y and otherwise builds an array and loops over its entries. Rust collects boxed values for any width and generates typed zipped fills. The two-component byte getter writes in source order.

With correctly sized output, work is linear in dimension. Java indexes the requested components directly while Rust's zip stops at the shorter slice. Individual other typed getters are tracked separately.

**Compared paths** · VectorValueSource.java:55–186 ↔ function/valuesource/vectors.rs:442–486

**Commits** · `951494268`

- VectorValueSource.java L55 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/VectorValueSource.java#L55`) · M32906, M32907

