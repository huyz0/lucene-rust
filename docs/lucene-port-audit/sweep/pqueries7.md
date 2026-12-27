# Constant, numeric, enum and vector fields

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries7-df-int"></a>
## Df int

Widen stored integer exactly to long and double, render decimal or parent=value.

Java precomputes the string. Rust formats on request.

**Compared paths** · DocFreqValueSource.java:111–129 and function/valuesource/terms.rs:39–69

**Commits** · `951494268`

- DocFreqValueSource.java L111 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DocFreqValueSource.java#L111`) · M32506, M32507, M32508, M32509

<a id="pqueries7-df-double"></a>
## Df double

Direct double to float, int and long casts and parent=value formatting.

Rust computes conversions at access.

**Compared paths** · DocFreqValueSource.java:140–178 and function/valuesource/terms.rs:72–100

**Commits** · `951494268`

- DocFreqValueSource.java L140 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DocFreqValueSource.java#L140`) · M32510, M32511, M32512, M32513, M32514, M32515, M32516

<a id="pqueries7-double-const"></a>
## Double const

Cache narrowed float and long, narrow long again for int. Return original double as object, plain text for strVal and const expression as document text.

The intermediate long matters outside i32.

**Compared paths** · DoubleConstValueSource.java:31–81 and function/valuesource/constants.rs:112–182

**Commits** · `951494268`

- DoubleConstValueSource.java L31 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DoubleConstValueSource.java#L31`) · M32517, M32518, M32519, M32520, M32521, M32522, M32523, M32524, M32525, M32526

<a id="pqueries7-double-id"></a>
## Double id

Java compares typed doubles numerically and hashes raw bits. Rust source equivalence uses pointer or description.

EX144 covers equal display across different constant types.

**Compared paths** · DoubleConstValueSource.java:83–94 and function/valuesource/constants.rs:178–180 and function/mod.rs:1286–1288

**Commits** · `951494268`

- DoubleConstValueSource.java L83 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DoubleConstValueSource.java#L83`) · M32527, M32528

<a id="pqueries7-double-access"></a>
## Double access

Typed getters reuse original and narrowed constants. Number stays double and boolean tests nonzero including NaN.

Both signs of zero are false.

**Compared paths** · DoubleConstValueSource.java:96–124 and function/valuesource/constants.rs:183–202

**Commits** · `951494268`

- DoubleConstValueSource.java L96 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DoubleConstValueSource.java#L96`) · M32529, M32530, M32531, M32532, M32533, M32534

<a id="pqueries7-double-meta"></a>
## Double meta

Store field and encode type with field in description. Java exact class check and field hash have no local Rust override.

Generic source comparison uses display.

**Compared paths** · DoubleFieldSource.java:35–42,88–100 and function/valuesource/fields.rs:1011–1064

**Commits** · `951494268`

- DoubleFieldSource.java L35 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DoubleFieldSource.java#L35`) · M32535, M32536, M32542, M32543

<a id="pqueries7-numeric-sort"></a>
## Numeric sort

Java returns native FLOAT or DOUBLE sort. Rust comments explain raw bits versus sortable bits, so both select generic double sorting.

See EX150 on rewrite and EX77 on registration. Confirmed by disjunction. Explicit top_field.rs:367–382 rewrite on 100 million docs with one rare hit retains 800 MB in i64 payload before collection. Java FloatComparator and DoubleComparator:79–106 read candidates. Excludes multivalued selectors.

**Compared paths** · DoubleFieldSource.java:44–47 and FloatFieldSource.java:44–47 and function/valuesource/fields.rs:913–919,1051–1058 and function/queries.rs:967–1017

**Commits** · `951494268`

- DoubleFieldSource.java L44 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DoubleFieldSource.java#L44`) · M32537
- FloatFieldSource.java L44 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/FloatFieldSource.java#L44`) · M32575

<a id="pqueries7-double-leaf"></a>
## Double leaf

Read raw long bits as f64, zero on absence. Reject backward access and cache same-document presence with value. Prefer direct column with iterator fallback.

Java advances and tests current ID. Rust may decode the value for presence alone.

**Compared paths** · DoubleFieldSource.java:49–86 and function/valuesource/fields.rs:89–105,178–197,990–1006,1035–1047

**Commits** · `951494268`, `8b532aeac`

- DoubleFieldSource.java L49 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DoubleFieldSource.java#L49`) · M32538, M32539, M32540, M32541

<a id="pqueries7-dual-setup"></a>
## Dual setup

Store ordered sources and combine name and child descriptions. Rust selects operation through a type parameter.

The hook receives two floats instead of doc and value objects.

**Compared paths** · DualFloatFunction.java:39–52 and function/valuesource/functions.rs:181–227,264–274

**Commits** · `951494268`

- DualFloatFunction.java L39 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DualFloatFunction.java#L39`) · M32544, M32545, M32546, M32547

<a id="pqueries7-dual-eval"></a>
## Dual eval

Prepare both children in order, obtain both leaf handles, evaluate both operands and short circuit presence with AND. Render both document values.

Default weight traversal uses declared children.

**Compared paths** · DualFloatFunction.java:54–85 and function/valuesource/functions.rs:231–277 and function/mod.rs:1250–1254

**Commits** · `951494268`

- DualFloatFunction.java L54 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DualFloatFunction.java#L54`) · M32548, M32549, M32550, M32551, M32552

<a id="pqueries7-dual-key"></a>
## Dual key

Java compares concrete operation class and child equality. Rust generic identity sees operation name and formatted children.

Display does not enforce typed child identity.

**Compared paths** · DualFloatFunction.java:87–102 and function/valuesource/functions.rs:264–277 and function/mod.rs:1286–1288

**Commits** · `951494268`

- DualFloatFunction.java L87 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/DualFloatFunction.java#L87`) · M32553, M32554

<a id="pqueries7-enum-parse"></a>
## Enum parse

Share both maps. Resolve label before parsing ordinal and checking reverse membership. Unknown values use minus one. Absent bound stays open.

Rust takes ownership then shares immutable maps across leaves.

**Compared paths** · EnumFieldSource.java:39–96 and function/valuesource/fields.rs:1133–1186,1232–1235

**Commits** · `951494268`

- EnumFieldSource.java L39 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/EnumFieldSource.java#L39`) · M32555, M32556, M32557, M32558, M32559

<a id="pqueries7-enum-read"></a>
## Enum read

Read numeric ordinal with zero fallback, translate through reverse map and track existence separately.

Missing can display the label for zero but still fails existence.

**Compared paths** · EnumFieldSource.java:98–133 and function/valuesource/fields.rs:178–197,1187–1201,1219–1231

**Commits** · `951494268`, `8b532aeac`

- EnumFieldSource.java L98 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/EnumFieldSource.java#L98`) · M32560, M32561, M32562, M32563

<a id="pqueries7-enum-range"></a>
## Enum range

Resolve bounds once, convert exclusivity to integer offsets, require presence then compare inclusively.

Same integer extreme boundary as EX447.

**Compared paths** · EnumFieldSource.java:135–170 and function/valuesource/fields.rs:1202–1217 and function/mod.rs:636–655,735–737

**Commits** · `951494268`

- EnumFieldSource.java L135 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/EnumFieldSource.java#L135`) · M32564, M32565

<a id="pqueries7-enum-key"></a>
## Enum key

Java includes both dictionaries and field. Rust description includes field only.

EX144 extension confirmed by cache. Scored MUST ranges [red,red] on k with red=1 blue=2 then red=2 blue=1 reject k=1 in Java. Rust function/queries.rs:119 and query.rs:1371,1396,1910 merge before mapping and exec/function.rs:289–311 admits it. Include immutable map identity.

**Compared paths** · EnumFieldSource.java:174–194 and function/valuesource/fields.rs:1232–1235 and function/mod.rs:1286–1288

**Commits** · `951494268`, `3f59e1f06`

- EnumFieldSource.java L174 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/EnumFieldSource.java#L174`) · M32566, M32567

<a id="pqueries7-field-base"></a>
## Field base

Shared Rust trait exposes borrowed field. Concrete types own field and implement description instead of inheriting field description and equality.

Java base compares fields across subclasses subject to overrides.

**Compared paths** · FieldCacheSource.java:28–51 and function/valuesource/fields.rs:28–33,922–926,1060–1064

**Commits** · `951494268`

- FieldCacheSource.java L28 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/FieldCacheSource.java#L28`) · M32568, M32569, M32570, M32571, M32572

<a id="pqueries7-float-meta"></a>
## Float meta

Field stored once, description embeds float type and name. Java checks exact class then field.

No concrete Rust hash and equality pair.

**Compared paths** · FloatFieldSource.java:35–42,88–100 and function/valuesource/fields.rs:873–926

**Commits** · `951494268`

- FloatFieldSource.java L35 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/FloatFieldSource.java#L35`) · M32573, M32574, M32580, M32581

<a id="pqueries7-float-read"></a>
## Float read

Interpret low 32 bits as float, zero on absence, reject backward scalar access. Direct and iterator paths share last result. Batch decodes values with presence mask.

Reusable scratch proportional to batch length. Single-hit calls use scalar route.

**Compared paths** · FloatFieldSource.java:49–86 and function/valuesource/fields.rs:89–105,123–197,829–871,897–908

**Commits** · `951494268`, `8b532aeac`, `fdcbd8d08`

- FloatFieldSource.java L49 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/FloatFieldSource.java#L49`) · M32576, M32577, M32578, M32579

<a id="pqueries7-float-vector-empty"></a>
## Float vector empty

Bind name and request float vectors. Validate encoding if unavailable. Absent field produces empty cursor and no value.

Nonempty cursor cost tracked separately in EX161.

**Compared paths** · FloatKnnVectorFieldSource.java:37–82 and function/valuesource/vectors.rs:37–91,132–143,172–235

**Commits** · `951494268`

- FloatKnnVectorFieldSource.java L37 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/FloatKnnVectorFieldSource.java#L37`) · M32582, M32583, M32584, M32585

