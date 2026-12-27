# Function branches, joins and literal values

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries8-float-vector"></a>
## Float vector

Require exact cursor document then fetch vector by ordinal, otherwise absent. Java reuses iterator, Rust maintains ordinal and current document.

EX161 covers advancement over skipped ordinals.

**Compared paths** · FloatKnnVectorFieldSource.java:68–80 and function/valuesource/vectors.rs:74–90,118–143

**Commits** · `951494268`

- FloatKnnVectorFieldSource.java L68 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/FloatKnnVectorFieldSource.java#L68`) · M32586, M32587

<a id="pqueries8-float-vector-meta"></a>
## Float vector meta

Field name with typed prefix identifies the source in Rust description. Java compares class and field.

No standalone Rust equals or hash pair.

**Compared paths** · FloatKnnVectorFieldSource.java:84–100 and function/valuesource/vectors.rs:210–235

**Commits** · `951494268`

- FloatKnnVectorFieldSource.java L84 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/FloatKnnVectorFieldSource.java#L84`) · M32588, M32589, M32590

<a id="pqueries8-float-sim"></a>
## Float sim

Read both vectors, return zero if either missing and otherwise dispatch to similarity. Rust validates length at runtime where Java asserts.

EX151 covers owned operands. Runtime check deliberately added for unequal lengths.

**Compared paths** · FloatVectorSimilarityFunction.java:28–47 and function/valuesource/vectors.rs:279–297,317–354

**Commits** · `951494268`, `f472d8705`

- FloatVectorSimilarityFunction.java L28 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/FloatVectorSimilarityFunction.java#L28`) · M32591, M32592

<a id="pqueries8-idf-stat"></a>
## Idf stat

Preserve display and indexed term separately. Rust hoists global docFreq and maxDoc to weight creation then applies idf per leaf and widens float to double.

Potential saving on repeated leaf setup. Requires prepared context.

**Compared paths** · IDFValueSource.java:39–60 and function/valuesource/terms.rs:118–131,186–234

**Commits** · `951494268`

- IDFValueSource.java L39 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/IDFValueSource.java#L39`) · M32593, M32594, M32595

<a id="pqueries8-idf-sim"></a>
## Idf sim

Select by display field and reject unavailable TFIDF. Rust dispatches recursively through per-field wrapper instead of explicit loop.

Wrapper depth determines call depth.

**Compared paths** · IDFValueSource.java:63–72 and function/valuesource/terms.rs:27–35 and similarities.rs:590,2322–2324

**Commits** · `951494268`

- IDFValueSource.java L63 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/IDFValueSource.java#L63`) · M32596

<a id="pqueries8-if-init"></a>
## If init

Three sources prepared in order, with leaf values opened even for the unused branch.

EX163 covers cost of query-backed branches.

**Compared paths** · IfFunction.java:36–49,155–160 and function/valuesource/functions.rs:1311–1336,1384–1408 and function/mod.rs:1250–1254

**Commits** · `951494268`

- IfFunction.java L36 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/IfFunction.java#L36`) · M32597, M32598, M32615

<a id="pqueries8-if-scalar"></a>
## If scalar

Test condition for each byte, short, float, int, long, double, string, boolean, bytes, object or presence read. Evaluate selected branch only.

Byte target forwarded directly. No condition cache assumed.

**Compared paths** · IfFunction.java:50–105 and function/valuesource/functions.rs:1337–1371

**Commits** · `951494268`

- IfFunction.java L50 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/IfFunction.java#L50`) · M32599, M32600, M32601, M32602, M32603, M32604, M32605, M32606, M32607, M32608, M32609

<a id="pqueries8-if-display"></a>
## If display

Use default float filler. Render all three values in document text and all three descriptions in static text.

Text can visit an unselected branch.

**Compared paths** · IfFunction.java:107–136 and function/valuesource/functions.rs:1371–1400 and function/mod.rs:834–849

**Commits** · `951494268`

- IfFunction.java L107 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/IfFunction.java#L107`) · M32610, M32611, M32612

<a id="pqueries8-if-key"></a>
## If key

Java compares all ordered children and hashes with multiplier 31. Rust combines child descriptions in order.

Nested source identity depends on descriptions.

**Compared paths** · IfFunction.java:138–153 and function/valuesource/functions.rs:1392–1407 and function/mod.rs:1286–1288

**Commits** · `951494268`

- IfFunction.java L138 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/IfFunction.java#L138`) · M32613, M32614

<a id="pqueries8-int-meta"></a>
## Int meta

Typed field description and native Int sort carrying reverse flag. Java checks class and field.

Avoids generic full-column comparator.

**Compared paths** · IntFieldSource.java:35–47,93–105 and function/valuesource/fields.rs:506–520,572–586

**Commits** · `951494268`

- IntFieldSource.java L35 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/IntFieldSource.java#L35`) · M32616, M32617, M32618, M32624, M32625

<a id="pqueries8-int-read"></a>
## Int read

Forward numeric column, low 32 bits or zero, decimal text even for absent zero. Presence remains separate. Rust caches current value and can fill batch scratch.

Range batch skips absent documents.

**Compared paths** · IntFieldSource.java:49–91 and function/valuesource/fields.rs:89–105,178–197,444–501,558–571 and function/docvalues.rs:303–305

**Commits** · `951494268`, `8b532aeac`, `fdcbd8d08`

- IntFieldSource.java L49 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/IntFieldSource.java#L49`) · M32619, M32620, M32621, M32622, M32623

<a id="pqueries8-join-display"></a>
## Join display

Both field names in joindf description. Java compares them individually, Rust uses generic source comparison.

Names are inserted without escaping. EX144 confirmed by cache. Scored MUST [1,1] on (a, b:(c) then (a:(b, c) both print joindf(a:(b:(c)). One doc with sorted a=x and indexed b:(c=x has frequencies 1 and 0. Java rejects. Rust function/queries.rs:119 and query.rs:1371,1396,1910 retain the first and admit it. Use separate typed field keys.

**Compared paths** · JoinDocFreqValueSource.java:44–52,88–99 and function/valuesource/fields.rs:1430–1448,1505–1509

**Commits** · `951494268`

- JoinDocFreqValueSource.java L44 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/JoinDocFreqValueSource.java#L44`) · M32626, M32627, M32630, M32631

<a id="pqueries8-join-values"></a>
## Join values

Read sorted ordinal in forward order and return zero on missing key. Java seeks target terms on demand. Rust precomputes positive frequencies shared across leaves.

EX141 covers repeated negative probes. Positive reuse may help repeated keys at the cost of retained term bytes.

**Compared paths** · JoinDocFreqValueSource.java:54–86 and function/valuesource/fields.rs:1450–1527 and function/mod.rs:1135–1146

**Commits** · `951494268`

- JoinDocFreqValueSource.java L54 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/JoinDocFreqValueSource.java#L54`) · M32628, M32629

<a id="pqueries8-linear-eval"></a>
## Linear eval

One child prepared and opened. Multiply float by slope then add intercept. Pass through existence, format expression with child. Batch applies same arithmetic in place.

Double batch widens float result.

**Compared paths** · LinearFloatFunction.java:37–73 and function/valuesource/functions.rs:612–684

**Commits** · `951494268`, `fdcbd8d08`

- LinearFloatFunction.java L37 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/LinearFloatFunction.java#L37`) · M32632, M32633, M32634, M32635, M32636, M32637, M32638

<a id="pqueries8-linear-key"></a>
## Linear key

Java compares both coefficients numerically and source structurally, hashes coefficient bits. Rust identity uses formatted coefficients and child description.

Numeric and textual identity are distinct for signed zero.

**Compared paths** · LinearFloatFunction.java:75–91 and function/valuesource/functions.rs:671–683 and function/mod.rs:1286–1288

**Commits** · `951494268`

- LinearFloatFunction.java L75 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/LinearFloatFunction.java#L75`) · M32639, M32640

<a id="pqueries8-literal-source"></a>
## Literal source

Return stored literal directly. Rust UTF8 string already exposes bytes, Java stores separate bytes. Description wraps literal in typed prefix.

Java compares string and hashes with class contribution.

**Compared paths** · LiteralValueSource.java:36–44,69–89 and function/valuesource/constants.rs:205–219,248–255

**Commits** · `951494268`

- LiteralValueSource.java L36 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/LiteralValueSource.java#L36`) · M32641, M32642, M32647, M32648, M32649

<a id="pqueries8-literal-read"></a>
## Literal read

Expose string, copy bytes into supplied target and return raw literal as document text.

EX453 distinguishes owned string copies from buffer reuse.

**Compared paths** · LiteralValueSource.java:46–67 and function/valuesource/constants.rs:222–250

**Commits** · `951494268`

- LiteralValueSource.java L46 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/LiteralValueSource.java#L46`) · M32643, M32644, M32645, M32646

<a id="pqueries8-long-meta"></a>
## Long meta

Typed field description, native Long comparator and reverse flag. Java compares runtime class and field.

Rust uses generic identity for the source.

**Compared paths** · LongFieldSource.java:35–42,56–59,125–137 and function/valuesource/fields.rs:707–760

**Commits** · `951494268`

- LongFieldSource.java L35 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/LongFieldSource.java#L35`) · M32650, M32651, M32655, M32663, M32664

<a id="pqueries8-long-convert"></a>
## Long convert

Parse external text through long trait hook and represent present long as typed object or decimal text.

Rust conversion lives on value implementation rather than overridable source methods.

**Compared paths** · LongFieldSource.java:44–54,113–116 and function/docvalues.rs:411–414,432–443 and function/valuesource/fields.rs:697–705

**Commits** · `951494268`

- LongFieldSource.java L44 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/LongFieldSource.java#L44`) · M32652, M32653, M32654, M32661

<a id="pqueries8-long-read"></a>
## Long read

Read forward raw i64 and use zero if absent. Preserve null object and absent string separately. Rust caches current document and can batch float conversion.

Batch scratch depends on requested documents.

**Compared paths** · LongFieldSource.java:61–111,120–123 and function/valuesource/fields.rs:89–105,178–197,669–705,729–745

**Commits** · `951494268`, `8b532aeac`, `fdcbd8d08`

- LongFieldSource.java L61 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/LongFieldSource.java#L61`) · M32656, M32657, M32658, M32659, M32660, M32662

<a id="pqueries8-maxdoc-name"></a>
## Maxdoc name

Return fixed lowercase maxdoc function name.

Name only.

**Compared paths** · MaxDocValueSource.java:32–34 and function/valuesource/terms.rs:609–618

**Commits** · `951494268`

- MaxDocValueSource.java L32 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/MaxDocValueSource.java#L32`) · M32665

