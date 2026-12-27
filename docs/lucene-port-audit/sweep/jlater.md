# Java field sorting, vectors and fuzzy queries

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="jlater-field_relevance_after"></a>
## Field relevance after

Java compares current score against the top value with Float.compare and asserts the score is not NaN. Rust converts the cursor and cached document score to descending integer keys then compares top against the document under the reverse multiplier.

This is the score comparison only. Other sort keys and document ID decide cursor ties.

**Compared paths** · FieldComparator.java:203–208, top_field.rs:892–898,1307–1314,4062–4072,4150–4173

**Commits** · `1ee67dcd9`

- FieldComparator.java L203 (`java/core/src/java/org/apache/lucene/search/FieldComparator.java#L203`) · M20026

<a id="jlater-field_binary_slots"></a>
## Field binary slots

Java initializes value and mutable scratch references per hit, requests a binary column per leaf, reads by advanceExact and needs no scorer. Rust owns optional slot buffers and borrows column bytes for a present document. Missing values have separate state.

A missing column differs from an incompatible doc-values type. A present empty byte string is not missing.

**Compared paths** · FieldComparator.java:228–241,271–280,318–319, DocValues.java:262–269, top_field.rs:1238–1245,2834–2874,3736

**Commits** · `1b22f4b95`

- FieldComparator.java L228 (`java/core/src/java/org/apache/lucene/search/FieldComparator.java#L228`) · M20027, M20028, M20032, M20033, M20039

<a id="jlater-field_binary_compare"></a>
## Field binary compare

Both compare slots, bottom and top by unsigned lexicographic order with two missing values equal and a configurable sign for a single missing value. Rust handles two short slices as padded big-endian words with length tiebreak and otherwise compares slices.

Common prefixes bound the byte comparison cost. Sort reversal is applied by the caller.

**Compared paths** · FieldComparator.java:243–254,299–316, top_field.rs:966–974,1016–1052,4117–4122,4153–4158

**Commits** · `1b22f4b95`, `3fc8e43d9`

- FieldComparator.java L243 (`java/core/src/java/org/apache/lucene/search/FieldComparator.java#L243`) · M20029, M20030, M20037, M20038

<a id="jlater-field_binary_copy"></a>
## Field binary copy

Java owns copied bytes in reusable per-slot builders and holds bottom and cursor references. Rust overwrites an existing vector for consecutive present values, clears the option on missing and clones bytes for cursor, bottom and returned values.

Storage depends on retained byte lengths and slot capacity. A missing assignment can drop the Rust buffer.

**Compared paths** · FieldComparator.java:256–268,282–297, top_field.rs:1314–1319,1385–1399,4188–4198,4222–4227

**Commits** · `1b22f4b95`

- FieldComparator.java L256 (`java/core/src/java/org/apache/lucene/search/FieldComparator.java#L256`) · M20031, M20034, M20035, M20036

<a id="jlater-field_custom_factory"></a>
## Field custom factory

Java asks the source for a comparator with field name, hit count, pruning and direction. The Rust trait returns a boxed comparator for field, hit count and direction. The collector tracks pruning separately and owns custom slot values.

Abstract factory signature only. Individual custom implementations may add their own state.

**Compared paths** · FieldComparatorSource.java:32–33, top_field.rs:229–245,415–428,1215–1225,1246–1259

**Commits** · `1b22f4b95`

- FieldComparatorSource.java L32 (`java/core/src/java/org/apache/lucene/search/FieldComparatorSource.java#L32`) · M20040

<a id="jlater-field_doc_result"></a>
## Field doc result

Java extends ScoreDoc with optionally supplied fields, optional shard index and array rendering. Rust carries document ID, encoded sort keys and optional parallel term bytes. A score sort stores float bits in the key array.

The Rust result format does not expose Java's separate shard and score members here.

**Compared paths** · FieldDoc.java:49–74, top_field.rs:821–834,1369–1399

**Commits** · `1ee67dcd9`, `1b22f4b95`

- FieldDoc.java L49 (`java/core/src/java/org/apache/lucene/search/FieldDoc.java#L49`) · M20041, M20042, M20043, M20044

<a id="jlater-field_queue_entry"></a>
## Field queue entry

Java entries carry slot and document with a NaN score placeholder and render the slot. Completion extracts each comparator's slot value. Rust caches an additional plain key and constructs encoded values and term bytes when producing results.

Extraction visits every sort key for each returned hit and can copy byte values.

**Compared paths** · FieldValueHitQueue.java:37–45,205–213, top_field.rs:1059–1067,1369–1410

**Commits** · `1ee67dcd9`, `3fc8e43d9`

- FieldValueHitQueue.java L37 (`java/core/src/java/org/apache/lucene/search/FieldValueHitQueue.java#L37`) · M20059, M20060, M20071

<a id="jlater-field_queue_order"></a>
## Field queue order

Java specializes a single comparator and otherwise visits keys until one differs. Both apply reversal and treat the larger document ID as worse on a complete tie. Rust can combine a direction-adjusted plain key and ID into a wide comparison for heap maintenance.

Generic heap comparisons cost up to the number of keys plus the compared values' intrinsic cost. Admission and merge order are independent.

**Compared paths** · FieldValueHitQueue.java:58–118,192–193, top_field.rs:1016–1034,1069–1133

**Commits** · `1ee67dcd9`, `3fc8e43d9`

- FieldValueHitQueue.java L58 (`java/core/src/java/org/apache/lucene/search/FieldValueHitQueue.java#L58`) · M20061, M20062, M20063, M20064, M20070

<a id="jlater-field_queue_setup"></a>
## Field queue setup

Java requires nonempty sort, stores direction signs and comparators, and obtains per-leaf comparators. Both permit equal-value skipping on a sole primary key and use strict primary pruning for multiple keys, leaving later keys unpruned. Rust further restricts eligible types.

Comparator slots grow with requested hits times field count. Pruning can be disabled.

**Compared paths** · FieldValueHitQueue.java:122–184,216–218, top_field.rs:1209–1278,1433–1438,3736–3745

**Commits** · `1ee67dcd9`, `1b22f4b95`

- FieldValueHitQueue.java L122 (`java/core/src/java/org/apache/lucene/search/FieldValueHitQueue.java#L122`) · M20065, M20066, M20067, M20068, M20069, M20072

<a id="jlater-filter_matches_forward"></a>
## Filter matches forward

The Rust wrapper stores a boxed iterator and forwards next, both positions, both offsets, nested matches and query to it, matching the Java delegation with no second occurrence list.

Offsets in the Rust trait are plain values. Fallible methods propagate results.

**Compared paths** · FilterMatchesIterator.java:33–70, matches.rs:348–376

**Commits** · `4f0de322b`

- FilterMatchesIterator.java L33 (`java/core/src/java/org/apache/lucene/search/FilterMatchesIterator.java#L33`) · M20088, M20089, M20090, M20091, M20092, M20093, M20094, M20095

<a id="jlater-filter_scorable"></a>
## Filter scorable

Java wraps an existing score provider, delegates scoring and exposes one FILTER child. Rust collectors receive scores directly and coordinate threshold propagation separately, suppressing pruning in a multiple-collector run outside TopScores.

This maps the role in collection. No corresponding child-inspection API is inferred.

**Compared paths** · FilterScorable.java:39–51, collectors.rs:8–22,148–156,180–196

**Commits** · `c0ac74bf5`

- FilterScorable.java L39 (`java/core/src/java/org/apache/lucene/search/FilterScorable.java#L39`) · M20096, M20097, M20098

<a id="jlater-filter_docs"></a>
## Filter docs

Java requires a delegate, starts unpositioned and repeatedly tests candidates after next or advance until accepted or exhausted. Cost is inherited. Rust exact helpers likewise move once and confirm successive candidates on two-phase scorers without testing the end sentinel.

The Rust functions operate on a borrowed scorer. Their work after seeking depends on rejected candidates.

**Compared paths** · FilteredDocIdSetIterator.java:33–86, exec/mod.rs:462–481

**Commits** · `a3e670e82`, `eadc7c786`

- FilteredDocIdSetIterator.java L33 (`java/core/src/java/org/apache/lucene/search/FilteredDocIdSetIterator.java#L33`) · M20112, M20113, M20114, M20115, M20116, M20117

<a id="jlater-float_similarity_adaptive"></a>
## Float similarity adaptive

Java overloads supply defaults for strategy, decay and optional filter and render the first target component plus parameters. Rust uses a typed target, decay and result threshold with no explicit traversal bound, default decay constant 0.5 and an adaptive collector.

Leaf filters are supplied separately. Java rendering assumes a nonempty target.

**Compared paths** · FloatVectorSimilarityQuery.java:58–121, vector_query.rs:2933–2950,2975–2999,3223–3245

**Commits** · `e795e7001`

- FloatVectorSimilarityQuery.java L58 (`java/core/src/java/org/apache/lucene/search/FloatVectorSimilarityQuery.java#L58`) · M20118, M20119, M20120, M20121, M20122

<a id="jlater-float_similarity_explicit"></a>
## Float similarity explicit

The deprecated explicit form fixes decay at zero, rejects a traversal threshold above the result threshold and passes both to a dedicated collector. Java convenience forms can equate the thresholds, and identity and display include the traversal value. Rust stores it as an option.

The greater-than test alone does not reject a NaN traversal value. Collector construction is separate.

**Compared paths** · FloatVectorSimilarityQuery.java:145–228, vector_query.rs:2933–2945,2951–2970,3230–3239

**Commits** · `e795e7001`, `0f0aa1e0c`

- FloatVectorSimilarityQuery.java L145 (`java/core/src/java/org/apache/lucene/search/FloatVectorSimilarityQuery.java#L145`) · M20123, M20124, M20125, M20126, M20127, M20128, M20129, M20130

<a id="jlater-float_similarity_target"></a>
## Float similarity target

Java requires a nonnull finite float target, compares array contents and combines array and inherited hashes. Rust owns a generic target vector, checks similarity and decay in the shared constructor and checks dimension on opening the flat scorer.

Target validation and floating-point identity are distinct from scoring valid indexed vectors.

**Compared paths** · FloatVectorSimilarityQuery.java:231–240,266–278, VectorUtil.java:459–466, vector_query.rs:2932–2945,2975–2999, vectors.rs:2452–2467

**Commits** · `e795e7001`, `eb76a889c`

- FloatVectorSimilarityQuery.java L231 (`java/core/src/java/org/apache/lucene/search/FloatVectorSimilarityQuery.java#L231`) · M20131, M20134, M20135

<a id="jlater-float_similarity_dispatch"></a>
## Float similarity dispatch

Java requests a float scorer for an existing vector field and passes acceptance and visit budget to the reader for approximate search. Rust chooses a leaf graph, handles absent fields and encoding and uses a special scorer for GraphReader::Quantized or a flat scorer otherwise.

Scorer choice depends on codec representation. GraphReader::ScalarQuantized and GraphReader::Quantized are different variants.

**Compared paths** · FloatVectorSimilarityQuery.java:242–264, vector_query.rs:382–411,3098–3113,3145–3164,3206–3253

**Commits** · `e795e7001`, `0f0aa1e0c`, `3b0b1c71a`

- FloatVectorSimilarityQuery.java L242 (`java/core/src/java/org/apache/lucene/search/FloatVectorSimilarityQuery.java#L242`) · M20132, M20133

<a id="jlater-float_value_source"></a>
## Float value source

Java stores field and target, checks the field when values are absent, obtains the reader scorer and uses field and vector contents for identity and display. Rust opens vector metadata, clones the target for each value reader and scores from the flat representation with the field similarity.

The Rust public source is a trait object. A display string does not specify a structural equality contract.

**Compared paths** · FloatVectorSimilarityValuesSource.java:34–70, values_source.rs:1089–1115,1195–1270

**Commits** · `b50ad70cb`, `774c47c43`

- FloatVectorSimilarityValuesSource.java L34 (`java/core/src/java/org/apache/lucene/search/FloatVectorSimilarityValuesSource.java#L34`) · M20136, M20137, M20138, M20139, M20140

<a id="jlater-float_full_source_metadata"></a>
## Float full source metadata

Both accept field, target and optional similarity override and need no incoming scores. Java rewrites to itself, hashes and compares the three inputs and declares cacheability. Rust also marks the source cacheable and requires an opened vector context.

Java display calls name on the optional function. Rust explicitly renders its absence.

**Compared paths** · FullPrecisionFloatVectorSimilarityValuesSource.java:48–70,122–162, values_source.rs:1331–1391

**Commits** · `b50ad70cb`

- FullPrecisionFloatVectorSimilarityValuesSource.java L48 (`java/core/src/java/org/apache/lucene/search/FullPrecisionFloatVectorSimilarityValuesSource.java#L48`) · M20141, M20142, M20143, M20149, M20150, M20151, M20152, M20153, M20154

<a id="jlater-float_full_source_seek"></a>
## Float full source seek

Java checks dimension then uses a rescorer or explicitly compares a raw vector under the override. Both advance only forward, allowing the current document again. Rust gallops then bisects ordinal mappings and obtains the current vector on demand for similarity computation.

Gap seeking is logarithmic in ordinal distance in the Rust adapter. Reading a float vector here uses the allocating codec convenience method.

**Compared paths** · FullPrecisionFloatVectorSimilarityValuesSource.java:72–120, values_source.rs:1117–1184,1236–1261,1342–1357, vectors.rs:1512–1517

**Commits** · `b50ad70cb`, `774c47c43`

- FullPrecisionFloatVectorSimilarityValuesSource.java L72 (`java/core/src/java/org/apache/lucene/search/FullPrecisionFloatVectorSimilarityValuesSource.java#L72`) · M20144, M20145, M20146, M20147, M20148

<a id="jlater-fuzzy_prefix_split"></a>
## Fuzzy prefix split

Java checks edit bounds and nonnegative prefix then decodes code points, remembers whole length and removes a clamped prefix. Rust uses unsigned inputs, a separate edit check and decoded characters to record both character and byte prefix lengths.

Equivalent unit for well-formed scalar text. Byte inputs and unpaired Java UTF-16 surrogates have different representation limits.

**Compared paths** · FuzzyAutomatonBuilder.java:37–57,79–89, query.rs:235–269, fuzzy.rs:332–349,604–608

**Commits** · `eb76a889c`, `7867edc49`

- FuzzyAutomatonBuilder.java L37 (`java/core/src/java/org/apache/lucene/search/FuzzyAutomatonBuilder.java#L37`) · M20155, M20158, M20159

<a id="jlater-fuzzy_build_automata"></a>
## Fuzzy build automata

Java builds one maximum-edit automaton or the entire ladder with a shared suffix builder and translates complexity exceptions. Rust builds the maximum lazily, caches the compiled form, constructs lower budgets as needed and converts a prefixed Levenshtein automaton to a byte DFA.

The Rust DFA builder can return absence, including for a replacement character in the pattern. A fallback matcher can then handle the edit comparison.

**Compared paths** · FuzzyAutomatonBuilder.java:59–77, fuzzy.rs:368–420,507–532

**Commits** · `7867edc49`, `b87afc61b`, `a0db05b7c`

- FuzzyAutomatonBuilder.java L59 (`java/core/src/java/org/apache/lucene/search/FuzzyAutomatonBuilder.java#L59`) · M20156, M20157

