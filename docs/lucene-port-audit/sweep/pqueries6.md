# Comparison, vector constants and term statistics

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries6-pqueries6-comparison-hooks"></a>
## Pqueries6 comparison hooks

The constructor stores two ordered sources and an operator name. An Arc callback with two mutable value cursors replaces abstract comparison dispatch. Setup copies handles independently of the number of documents.

The supplied operator name identifies its semantics by convention. The concrete Rust hook has no separate name accessor.

**Compared paths** · ComparisonBoolFunction.java:35–48 and function/valuesource/functions.rs:1230–1258, valuesource/mod.rs:7–11

**Commits** · `951494268`

- ComparisonBoolFunction.java L35 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ComparisonBoolFunction.java#L35`) · M32426, M32427, M32428

<a id="pqueries6-pqueries6-comparison-leaf"></a>
## Pqueries6 comparison leaf

Both implementations obtain two child views per leaf, call the supplied comparator for boolVal, format labels from the two document strings and implement exists by testing the left child before the right.

Testing presence is a separate operation. The comparison hook determines whether either child is read when evaluating a value.

**Compared paths** · ComparisonBoolFunction.java:50–73 and function/valuesource/functions.rs:1260–1292

**Commits** · `951494268`

- ComparisonBoolFunction.java L50 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ComparisonBoolFunction.java#L50`) · M32429, M32430, M32431, M32432

<a id="pqueries6-pqueries6-comparison-identity"></a>
## Pqueries6 comparison identity

Java compares runtime class, operator name and both operands, mixing their hashes in order. Rust renders the same operator and operand sequence for generic source comparison after a pointer identity check.

Rendering costs scale with expanded label size. Semantics of a user callback cannot be inferred from its label.

**Compared paths** · ComparisonBoolFunction.java:75–94 and function/valuesource/functions.rs:1293–1300, function/mod.rs:52–58,1286–1288

**Commits** · `951494268`

- ComparisonBoolFunction.java L75 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ComparisonBoolFunction.java#L75`) · M32433, M32434, M32435

<a id="pqueries6-pqueries6-comparison-weight"></a>
## Pqueries6 comparison weight

Java explicitly prepares lhs then rhs. Rust returns two ordered references to the trait default which recursively creates child weights in that order.

Shared child occurrences remain separately traversable within this call. Context storage is a separate operation.

**Compared paths** · ComparisonBoolFunction.java:96–100 and function/valuesource/functions.rs:1301–1303, function/mod.rs:1250–1254

**Commits** · `951494268`

- ComparisonBoolFunction.java L96 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ComparisonBoolFunction.java#L96`) · M32436

<a id="pqueries6-pqueries6-byte-constant-constructor"></a>
## Pqueries6 byte constant constructor

The Java source keeps the non-null input array. Rust takes ownership of a byte vector preserving the same bit patterns. Neither constructor iterates over the dimensions.

Java can observe subsequent caller mutations of its array. Rust moves its input.

**Compared paths** · ConstKnnByteVectorValueSource.java:31–33 and function/valuesource/constants.rs:315–325

**Commits** · `951494268`

- ConstKnnByteVectorValueSource.java L31 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ConstKnnByteVectorValueSource.java#L31`) · M32437

<a id="pqueries6-pqueries6-byte-constant-leaf"></a>
## Pqueries6 byte constant leaf

The source is document independent. Java returns the held array and formats on request. Rust clones the bytes into a leaf object, renders a signed byte list for the label and returns owned bytes on each getter. Document text appends the displayed list to the source label.

Vector cloning and formatting both scale with width. These getters perform no vector comparison.

**Compared paths** · ConstKnnByteVectorValueSource.java:35–54,69–72 and function/valuesource/constants.rs:327–362, function/mod.rs:261–265

**Commits** · `951494268`

- ConstKnnByteVectorValueSource.java L35 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ConstKnnByteVectorValueSource.java#L35`) · M32438, M32439, M32440, M32441, M32444

<a id="pqueries6-pqueries6-byte-constant-identity"></a>
## Pqueries6 byte constant identity

Java tests class and array equality and hashes the byte sequence. Rust compares source identities then labels containing the source type and full ordered signed list.

The Rust label describes the entire vector even when the first byte differs. No general Java hash contract is implemented.

**Compared paths** · ConstKnnByteVectorValueSource.java:56–67 and function/valuesource/constants.rs:356–361, function/mod.rs:54–58,1286–1288

**Commits** · `951494268`

- ConstKnnByteVectorValueSource.java L56 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ConstKnnByteVectorValueSource.java#L56`) · M32442, M32443

<a id="pqueries6-pqueries6-float-constant-constructor"></a>
## Pqueries6 float constant constructor

Both retain a vector after checking each float for finiteness. Rust reports the first invalid component and moves the accepted allocation into the source.

This is a linear validation pass. Compatibility with an eventual comparison operand is checked separately.

**Compared paths** · ConstKnnFloatValueSource.java:32–34 and function/valuesource/constants.rs:256–276

**Commits** · `951494268`

- ConstKnnFloatValueSource.java L32 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ConstKnnFloatValueSource.java#L32`) · M32445

<a id="pqueries6-pqueries6-float-constant-leaf"></a>
## Pqueries6 float constant leaf

Java captures the source array for all document lookups and uses Arrays.toString for display. Rust clones the vector and builds its description per leaf, returns an owned clone on demand and formats each element for string access.

Per-leaf work and per-evaluation work have separate multiplicities. Display includes the full vector. EX151 confirmed by disjunction and cache. Two 1024-component constant vectors over 10000 one-doc leaves generate 40960000 component strings at setup as children and parent both render labels. Initial clones total 81.92 MB float or 20.48 MB byte, apart from per-hit copies. See vectors.rs:387–402 and constants.rs:297–311,345–361.

**Compared paths** · ConstKnnFloatValueSource.java:36–55,70–73 and function/valuesource/constants.rs:278–313, function/mod.rs:255–259

**Commits** · `951494268`

- ConstKnnFloatValueSource.java L36 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ConstKnnFloatValueSource.java#L36`) · M32446, M32447, M32448, M32449, M32452

<a id="pqueries6-pqueries6-float-constant-identity"></a>
## Pqueries6 float constant identity

Java hashes class and array contents and compares arrays with an identity shortcut. Rust uses pointer identity or a full formatted class and component list. Distinct-source comparison can traverse the whole width.

Finite inputs only. This is the source contract, independent of vector score similarity.

**Compared paths** · ConstKnnFloatValueSource.java:57–68 and function/valuesource/constants.rs:307–312, function/mod.rs:54–58,1286–1288

**Commits** · `951494268`

- ConstKnnFloatValueSource.java L57 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ConstKnnFloatValueSource.java#L57`) · M32450, M32451

<a id="pqueries6-pqueries6-constant-contract"></a>
## Pqueries6 constant contract

The six abstract getters correspond to typed trait methods for int, long, float, double, object and boolean constants without a document parameter. ObjectVal represents the Java Number variant.

These declarations do not choose a concrete cast or allocation strategy.

**Compared paths** · ConstNumberSource.java:23–33 and function/valuesource/constants.rs:14–23

**Commits** · `951494268`

- ConstNumberSource.java L23 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ConstNumberSource.java#L23`) · M32453, M32454, M32455, M32456, M32457, M32458

<a id="pqueries6-pqueries6-float-scalar"></a>
## Pqueries6 float scalar

The source stores a float and its widened double once and displays the original float inside const parentheses. Both scalar fields have fixed storage.

Float formatting is delegated to java_float in Rust.

**Compared paths** · ConstValueSource.java:30–38 and function/valuesource/constants.rs:25–39,86–88

**Commits** · `951494268`

- ConstValueSource.java L30 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ConstValueSource.java#L30`) · M32459, M32460

<a id="pqueries6-pqueries6-float-scalar-leaf"></a>
## Pqueries6 float scalar leaf

Rust copies the two scalar values and the preformatted label into a leaf adapter. The numeric methods ignore the doc ID, return the original or widened value and cast directly from the float for both signed integer widths.

Integer conversions truncate towards zero and saturate out of range. No per-document column is needed.

**Compared paths** · ConstValueSource.java:40–62 and function/valuesource/constants.rs:41–62,74–84

**Commits** · `951494268`

- ConstValueSource.java L40 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ConstValueSource.java#L40`) · M32461, M32462, M32463, M32464, M32465

<a id="pqueries6-pqueries6-float-scalar-view"></a>
## Pqueries6 float scalar view

Both document text methods return the source label, object lookup yields a float and boolean lookup compares against zero. The Rust label is cloned and ObjectVal retains the float tag.

Either sign of zero is false. NaN compares unequal to zero.

**Compared paths** · ConstValueSource.java:64–77 and function/valuesource/constants.rs:63–71

**Commits** · `951494268`

- ConstValueSource.java L64 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ConstValueSource.java#L64`) · M32466, M32467, M32468

<a id="pqueries6-pqueries6-float-scalar-identity"></a>
## Pqueries6 float scalar identity

Java compares a float numerically after the type check and hashes its canonical float bits. Rust source equivalence uses identity or the formatted constant description.

Signed zero, NaN and cross-type labels require separating numeric comparison from text comparison.

**Compared paths** · ConstValueSource.java:81–91 and function/valuesource/constants.rs:86–88, function/mod.rs:52–58,159–171,1286–1288

**Commits** · `951494268`

- ConstValueSource.java L81 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ConstValueSource.java#L81`) · M32469, M32470

<a id="pqueries6-pqueries6-float-scalar-source"></a>
## Pqueries6 float scalar source

The source implements all six getters directly with integer casts, stored float and double loads, tagged float object and nonzero truth test. No leaf context is required.

The direct getter path and the per-leaf adapter use the same scalar input.

**Compared paths** · ConstValueSource.java:93–121 and function/valuesource/constants.rs:91–109

**Commits** · `951494268`

- ConstValueSource.java L93 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ConstValueSource.java#L93`) · M32471, M32472, M32473, M32474, M32475, M32476

<a id="pqueries6-pqueries6-default-source"></a>
## Pqueries6 default source

An ordered collection of sources under the fixed name def determines fallback priority. Rust moves a vector of shared source handles into the concrete function.

Construction does not validate arity or open child values.

**Compared paths** · DefFunction.java:34–41 and function/valuesource/functions.rs:514–525,599–606

**Commits** · `951494268`

- DefFunction.java L34 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DefFunction.java#L34`) · M32477, M32478

<a id="pqueries6-pqueries6-default-leaf"></a>
## Pqueries6 default leaf

Both prepare every child on leaf entry. For N positive children, the lookup tests presence on at most N minus one children in order and otherwise selects the final child unconditionally.

An empty collection has no fallback. Rust reports an argument error at lookup while Java indexes a negative slot.

**Compared paths** · DefFunction.java:43–58 and function/valuesource/functions.rs:91–97,531–547,585–590

**Commits** · `951494268`

- DefFunction.java L43 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DefFunction.java#L43`) · M32479, M32480

<a id="pqueries6-pqueries6-default-numeric"></a>
## Pqueries6 default numeric

The macro generates typed byte, short, float, int, long and double getters. Each selects a source afresh and calls the corresponding getter directly as in Java.

No scalar coercion occurs inside the dispatcher. Several getters on one document can repeat the presence walk.

**Compared paths** · DefFunction.java:60–88 and function/valuesource/functions.rs:549–567

**Commits** · `951494268`

- DefFunction.java L60 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DefFunction.java#L60`) · M32481, M32482, M32483, M32484, M32485, M32486

<a id="pqueries6-pqueries6-default-other"></a>
## Pqueries6 default other

String, bool and object lookups reuse the same selector. The byte-buffer getter forwards the caller target and returns the child status directly.

Storage and missing-value conventions follow the selected child, including the last fallback.

**Compared paths** · DefFunction.java:90–108 and function/valuesource/functions.rs:568–575

**Commits** · `951494268`

- DefFunction.java L90 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DefFunction.java#L90`) · M32487, M32488, M32489, M32490

<a id="pqueries6-pqueries6-default-presence"></a>
## Pqueries6 default presence

Explicit presence short-circuits across all child views. Both inherit the generic float filler, which stores the selected float without updating the mutable presence bit.

An explicit exists call and the filler are separate APIs. The filler has no source-specific type selection.

**Compared paths** · DefFunction.java:110–125, FunctionValues.java:151–164 and function/valuesource/functions.rs:65–73,576–583, function/mod.rs:832–845

**Commits** · `951494268`

- DefFunction.java L110 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DefFunction.java#L110`) · M32491, M32492

<a id="pqueries6-pqueries6-divide"></a>
## Pqueries6 divide

Java subclasses a dual float function. Rust specializes a generic two-source adapter with the div marker and name. It reads the left and right float values in order and returns their IEEE single-precision quotient.

Zero divisors follow floating-point division. Presence is separately defined by both inputs. EX144 confirmed by disjunction and cache. Field pairs (“a),int(b”, “c”) with values (4,2) and (“a”, “b),int(c”) with values (1,2) both render div(int(a),int(b),int(c)). Two MUST [2,2] ranges keep first and admit despite second quotient 0.5. Java compares operands separately.

**Compared paths** · DivFloatFunction.java:29–41 and function/valuesource/functions.rs:181–214,226–227,237–274

**Commits** · `951494268`

- DivFloatFunction.java L29 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DivFloatFunction.java#L29`) · M32493, M32494, M32495

<a id="pqueries6-pqueries6-doc-frequency-spec"></a>
## Pqueries6 doc frequency spec

Both maintain display field and value separately from the indexed field and raw term bytes. Rust owns those four values and renders the docfreq label using the display pair.

Description generation does not seek the term dictionary.

**Compared paths** · DocFreqValueSource.java:41–55 and function/valuesource/terms.rs:102–116,133–161,174–176

**Commits** · `951494268`

- DocFreqValueSource.java L41 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DocFreqValueSource.java#L41`) · M32496, M32497, M32498

<a id="pqueries6-pqueries6-doc-frequency-state"></a>
## Pqueries6 doc frequency state

Java stores the searcher in its weight context and requests composite docFreq in each getValues. Rust aggregates indexed term frequencies by dictionary seek and sums maxDoc when creating the source context, then obtains a constant integer from that state on each leaf.

Counts include deleted documents. The Rust state belongs to a specific source identity and prepared reader view. Confirmed by disjunction and cache. For one shared source and 1000 populated leaves in complete scoring, Java BaseCompositeReader:197–206 receives a composite df request per leaf, one million child calls. Rust function/mod.rs:1111–1117,1135–1145,1567–1574 prepares once, 1000 seeks plus 1000 maxDoc reads. This can favor many-leaf searches.

**Compared paths** · DocFreqValueSource.java:57–68, BaseCompositeReader.java:197–206 and function/valuesource/terms.rs:118–131,163–181, function/mod.rs:1111–1117,1135–1145,1567–1574

**Commits** · `951494268`

- DocFreqValueSource.java L57 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DocFreqValueSource.java#L57`) · M32499, M32500

<a id="pqueries6-pqueries6-doc-frequency-identity"></a>
## Pqueries6 doc frequency identity

Java hashes and compares the concrete class and indexed field and term bytes. Rust generic source equality short-circuits on identity before comparing the two descriptions built from display parameters.

The display pair and the indexed pair are independent inputs. Weight context keys use a separate identity rule. EX144 confirmed by disjunction and cache. Identical display terms with indexed a then b, one doc only a, MUST [1,1] twice. Java distinguishes indexed bytes, Rust retains first and admits.

**Compared paths** · DocFreqValueSource.java:70–81 and function/valuesource/terms.rs:112–116,174–176, function/mod.rs:52–58,1286–1288

**Commits** · `951494268`

- DocFreqValueSource.java L70 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DocFreqValueSource.java#L70`) · M32501, M32502

<a id="pqueries6-pqueries6-doc-frequency-integer"></a>
## Pqueries6 doc frequency integer

Java initializes the integer and converted numeric and string representations once. Rust stores the integer and source description, casts to a float at lookup and returns the original integer directly. Both methods ignore document ID.

Only construction, float and integer getters are credited here. Float precision follows single-precision integer conversion.

**Compared paths** · DocFreqValueSource.java:91–109 and function/valuesource/terms.rs:37–70

**Commits** · `951494268`

- DocFreqValueSource.java L91 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DocFreqValueSource.java#L91`) · M32503, M32504, M32505

