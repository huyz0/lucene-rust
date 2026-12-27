# Reader functions and values adapters

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries3-ir-long-result"></a>
## Ir long result

Constant long always present, no scores or cache, no further rewrite needed.

Java compares parent and value. Rust stores value and display with no local equals/hash pair.

**Compared paths** · IndexReaderFunctions.java:150–193 and function/index_reader_functions.rs:230–258

**Commits** · `951494268`

- IndexReaderFunctions.java L150 (`java/queries/src/java/org/apache/lucene/queries/function/IndexReaderFunctions.java#L150`) · M32186, M32187, M32188, M32189, M32190, M32191, M32192, M32193

<a id="pqueries3-ir-tf"></a>
## Ir tf

Seek once on leaf, empty on missing term or field. Advance only forward and reuse cursor for same doc. Return frequency or docs-only one.

Requires postings input when term present.

**Compared paths** · IndexReaderFunctions.java:201–239 and function/index_reader_functions.rs:266–333

**Commits** · `951494268`

- IndexReaderFunctions.java L201 (`java/queries/src/java/org/apache/lucene/queries/function/IndexReaderFunctions.java#L201`) · M32194, M32195, M32196, M32197, M32198

<a id="pqueries3-ir-tf-meta"></a>
## Ir tf meta

Score independent, cacheable and no global rewrite. Java compares Term directly.

EX440 covers description identity.

**Compared paths** · IndexReaderFunctions.java:241–272 and function/index_reader_functions.rs:317–333

**Commits** · `951494268`

- IndexReaderFunctions.java L241 (`java/queries/src/java/org/apache/lucene/queries/function/IndexReaderFunctions.java#L241`) · M32199, M32200, M32201, M32202, M32203, M32204

<a id="pqueries3-ir-fold"></a>
## Ir fold

Closures aggregate total term frequency, sum of document frequencies or field document count over present leaves with integer accumulation then double conversion.

O(leaves) plus dictionary seeks for term variant.

**Compared paths** · IndexReaderFunctions.java:280–306 and function/index_reader_functions.rs:135–184

**Commits** · `951494268`

- IndexReaderFunctions.java L280 (`java/queries/src/java/org/apache/lucene/queries/function/IndexReaderFunctions.java#L280`) · M32205, M32206, M32207, M32208

<a id="pqueries3-ir-double"></a>
## Ir double

Capture function, reject early reads, rewrite to uncacheable constant without scores.

EX440 covers Java function equality versus default description.

**Compared paths** · IndexReaderFunctions.java:314–355 and function/index_reader_functions.rs:27–68

**Commits** · `951494268`

- IndexReaderFunctions.java L314 (`java/queries/src/java/org/apache/lucene/queries/function/IndexReaderFunctions.java#L314`) · M32209, M32210, M32211, M32212, M32213, M32214, M32215, M32216

<a id="pqueries3-ir-double-result"></a>
## Ir double result

Constant double per leaf with unconditional presence, no scores or segment caching.

Java equality includes value and parent. Rust retains display and scalar.

**Compared paths** · IndexReaderFunctions.java:363–414 and function/index_reader_functions.rs:69–95

**Commits** · `951494268`

- IndexReaderFunctions.java L363 (`java/queries/src/java/org/apache/lucene/queries/function/IndexReaderFunctions.java#L363`) · M32217, M32218, M32219, M32220, M32221, M32222, M32223, M32224, M32225, M32226

<a id="pqueries3-vs-contract"></a>
## Vs contract

Per-leaf getter and description required. Typed identity context instead of object map. Default weight creation walks declared children, empty for leaf sources.

Rust trait has no mandatory Java equals and hashCode methods.

**Compared paths** · ValueSource.java:48–78 and function/mod.rs:1168–1254

**Commits** · `951494268`

- ValueSource.java L48 (`java/queries/src/java/org/apache/lucene/queries/function/ValueSource.java#L48`) · M32227, M32228, M32229, M32230, M32231, M32232, M32233

<a id="pqueries3-vs-score"></a>
## Vs score

Fixed explanation score or lazy score lookup memoized once per doc with zero on absence.

Shared mutable view is local to the leaf.

**Compared paths** · ValueSource.java:86–108 and function/queries.rs:623–670

**Commits** · `951494268`

- ValueSource.java L86 (`java/queries/src/java/org/apache/lucene/queries/function/ValueSource.java#L86`) · M32234, M32235, M32236

<a id="pqueries3-vs-long"></a>
## Vs long

Wrap inner source, set scorer doc before checking existence, read long for current doc.

Rust uses shared scorer handle.

**Compared paths** · ValueSource.java:112–147 and function/queries.rs:824–884

**Commits** · `951494268`

- ValueSource.java L112 (`java/queries/src/java/org/apache/lucene/queries/function/ValueSource.java#L112`) · M32237, M32238, M32239, M32240, M32241

<a id="pqueries3-vs-long-meta"></a>
## Vs long meta

Neither cacheable nor requesting scores. Description delegates. Rust prepares context at rewrite where Java captures searcher.

No explicit inner equals/hash implementation on this wrapper.

**Compared paths** · ValueSource.java:149–180 and function/queries.rs:741–748,854–884

**Commits** · `951494268`

- ValueSource.java L149 (`java/queries/src/java/org/apache/lucene/queries/function/ValueSource.java#L149`) · M32242, M32243, M32244, M32245, M32246, M32247

<a id="pqueries3-vs-double"></a>
## Vs double

Always present even if inner lacks a value. Requests scores and disables cache. Rust enables batch only after dropping temporary leaf and finding no other scorer owners.

Batch assumes no retained dependency on the scorer.

**Compared paths** · ValueSource.java:184–232 and function/queries.rs:702–777,815–820

**Commits** · `951494268`, `fdcbd8d08`

- ValueSource.java L184 (`java/queries/src/java/org/apache/lucene/queries/function/ValueSource.java#L184`) · M32248, M32249, M32250, M32251, M32252, M32253, M32254

<a id="pqueries3-vs-double-meta"></a>
## Vs double meta

Fixed score injected for explanation. Rewrite prepares context, description delegates.

Java compares inner object while Rust inherits source key.

**Compared paths** · ValueSource.java:234–264 and function/queries.rs:775–814

**Commits** · `951494268`

- ValueSource.java L234 (`java/queries/src/java/org/apache/lucene/queries/function/ValueSource.java#L234`) · M32255, M32256, M32257, M32258, M32259

<a id="pqueries3-vs-from"></a>
## Vs from

Unwrap recognized forward adapter or build inverse. Forward score handle and select prepared source, return description and zero for missing float.

Rust prepares rewrite during weight creation instead of per leaf. Free conversion function checks wrapped_value_source on double input. See EX148 for the reverse round trip.

**Compared paths** · ValueSource.java:267–314 and function/queries.rs:887–956

**Commits** · `951494268`

- ValueSource.java L267 (`java/queries/src/java/org/apache/lucene/queries/function/ValueSource.java#L267`) · M32260, M32261, M32262, M32263, M32264, M32265

