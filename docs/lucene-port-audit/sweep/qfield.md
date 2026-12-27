# Selection, binary fields and join frequency

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="qfield-multi-floating"></a>
## Multi floating

Both bind selector and optional missing value, read a selected view of the appropriate floating type and apply the optional replacement when sorting. Rust encodes that replacement in sortable bits.

The missing replacement is for sorting. Value access distinguishes presence. Selector cost belongs to the underlying view.

**Compared paths** · function/valuesource/fields.rs:923–987,1076–1123 and MultiValuedFloatFieldSource.java:35–79, MultiValuedDoubleFieldSource.java:35–80

**Commits** · `951494268`, `fdcbd8d08`

- fields.rs L923 (`crates/lucene-search/src/function/valuesource/fields.rs#L923`) · M76620, M76621, M76622, M76623, M76624, M76625, M76626, M76636, M76637, M76638, M76639, M76640, M76641

<a id="qfield-double-source"></a>
## Double source

Both reinterpret raw bits and return zero when absent while reporting existence separately. Java exposes a native double sort. Rust explicitly uses the source comparator to avoid interpreting raw bits as sortable values. A separate visit path narrows existing values for float consumers.

The fallback trades native specialization for encoding compatibility. Narrowing in the visitor is specific to float consumers.

**Compared paths** · function/valuesource/fields.rs:996–1063 and DoubleFieldSource.java:35–84

**Commits** · `951494268`, `daf328d9e`

- fields.rs L996 (`crates/lucene-search/src/function/valuesource/fields.rs#L996`) · M76627, M76628, M76629, M76630, M76631, M76632, M76633, M76634, M76635

<a id="qfield-enum-mapping"></a>
## Enum mapping

Rust shares both mappings by Arc. Both prefer exact string keys, then a recognized integer and otherwise minus one. A missing numeric value reads as zero with a separate existence flag. Range endpoints use the mapping before constructing an integer matcher.

Expected constant map access plus string processing. Existence matters when zero names a real label. Parsing arbitrary Unicode digits is a separate helper concern.

**Compared paths** · function/valuesource/fields.rs:1143–1240 and EnumFieldSource.java:41–181

**Commits** · `951494268`

- fields.rs L1143 (`crates/lucene-search/src/function/valuesource/fields.rs#L1143`) · M76642, M76643, M76644, M76645, M76646, M76647, M76648, M76649, M76650, M76651, M76652

<a id="qfield-binary-field"></a>
## Binary field

Both choose binary values by metadata and otherwise use an ordinal view. The binary path enforces forward access and treats an empty value as present but unavailable to the bytes accessor. The filler preserves the existence flag.

A present empty value and a missing value can share text output. UTF-8 conversion here assumes valid text.

**Compared paths** · function/valuesource/fields.rs:1255–1368 and BytesRefFieldSource.java:35–142

**Commits** · `951494268`

- fields.rs L1255 (`crates/lucene-search/src/function/valuesource/fields.rs#L1255`) · M76653, M76654, M76655, M76656, M76657, M76658, M76659, M76660, M76661, M76662, M76663, M76664

<a id="qfield-sorted-set-view"></a>
## Sorted set view

Both default to MIN and wrap the selected ordinal in a terms-index view. Rust maps four selectors to corresponding native keyword sort selectors, preserving reverse order.

Dictionary lookup and ordinal traversal are delegated. This group checks selector propagation.

**Compared paths** · function/valuesource/fields.rs:1381–1427 and SortedSetFieldSource.java:37–82

**Commits** · `951494268`

- fields.rs L1381 (`crates/lucene-search/src/function/valuesource/fields.rs#L1381`) · M76665, M76666, M76667, M76668, M76669, M76670

<a id="qfield-join-frequency"></a>
## Join frequency

Both enforce forward document order, translate sorted ordinals and use reader-wide frequency in the second field, with zero on a miss. Java seeks on demand. Rust populates a context map of positive frequencies at weight creation.

Repeated keys can amortize retained entries. Construction is sensitive to vocabulary size, leaf count and overlap with the target field.

**Compared paths** · function/valuesource/fields.rs:1447–1531, function/mod.rs:1135–1145 and JoinDocFreqValueSource.java:44–85

**Commits** · `951494268`

- fields.rs L1447 (`crates/lucene-search/src/function/valuesource/fields.rs#L1447`) · M76671, M76672, M76673, M76674, M76675, M76676, M76677

<a id="qfield-selector-test"></a>
## Selector test

The fixture compares sequential and exact positioning on separate selector views, tests ordinal round trips and missing lookups, and pins selector names.

Both paths can share the same selection bug. This checks consistency.

**Compared paths** · function/valuesource/fields.rs:1541–1590, SortedNumericSelector.java:43–99 and SortedSetSelector.java:48–94

**Commits** · `951494268`

- fields.rs L1541 (`crates/lucene-search/src/function/valuesource/fields.rs#L1541`) · M76678

<a id="qfield-extrema"></a>
## Extrema

The helpers preserve Java Math semantics by handling a first NaN explicitly, returning the second on failed comparisons and choosing signed zero according to the operation.

Constant work independent of how many sources feed the caller.

**Compared paths** · function/valuesource/functions.rs:26–53 and MinFloatFunction.java, MaxFloatFunction.java

**Commits** · `951494268`

- functions.rs L26 (`crates/lucene-search/src/function/valuesource/functions.rs#L26`) · M76679, M76680

<a id="qfield-existence-composition"></a>
## Existence composition

All stops at the first missing value and any at the first existing value. Empty lists yield true and false respectively.

At most one existence request per child, in source order.

**Compared paths** · function/valuesource/functions.rs:56–73 and MultiFunction.java:51–75

**Commits** · `951494268`

- functions.rs L56 (`crates/lucene-search/src/function/valuesource/functions.rs#L56`) · M76681, M76682

<a id="qfield-source-arrays"></a>
## Source arrays

Both open children once per binding and render names and ordered arguments. Rust collects component strings before joining them and materializes a vector of borrowed sources. Java appends to a builder.

Rendering retains the child strings through the join. Capacity depends on arity and text length.

**Compared paths** · function/valuesource/functions.rs:76–101 and MultiFunction.java:101–161

**Commits** · `951494268`

- functions.rs L76 (`crates/lucene-search/src/function/valuesource/functions.rs#L76`) · M76683, M76684, M76685, M76686

<a id="qfield-simple-float"></a>
## Simple float

A shared closure represents the Java abstract per-document operation. It receives the document and the bound child values. Source accessors and descriptions preserve the unary relationship.

Binding incurs one child lookup and shares the callable. Per-document costs depend on the callback.

**Compared paths** · function/valuesource/functions.rs:110–174, SimpleFloatFunction.java:27–55 and SingleFunction.java:28–63

**Commits** · `951494268`

- functions.rs L110 (`crates/lucene-search/src/function/valuesource/functions.rs#L110`) · M76687, M76688, M76689, M76690, M76691, M76692, M76693, M76694, M76695, M76696

<a id="qfield-dual-float"></a>
## Dual float

Rust stores both source handles and selects a static operation by type. Division applies single-precision division in operand order as in Java.

No special denominator guard. The caller owns missing-value checks.

**Compared paths** · function/valuesource/functions.rs:185–213, DualFloatFunction.java:30–60 and DivFloatFunction.java:25–42

**Commits** · `951494268`

- functions.rs L185 (`crates/lucene-search/src/function/valuesource/functions.rs#L185`) · M76697, M76698, M76699

