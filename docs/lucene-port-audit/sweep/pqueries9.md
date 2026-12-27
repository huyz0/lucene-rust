# Extrema, multi-source functions and numeric selectors

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries9-pq9-max-doc"></a>
## Pq9 max doc

Render maxdoc(), prepare top count then expose constant int. Java stores searcher and reads maxDoc per leaf.

Java class equality corresponds to fixed description here.

**Compared paths** · MaxDocValueSource.java:36–61 and function/valuesource/terms.rs:609–639

**Commits** · `951494268`

- MaxDocValueSource.java L36 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/MaxDocValueSource.java#L36`) · M32666, M32667, M32668, M32669, M32670

<a id="pqueries9-pq9-max-float"></a>
## Pq9 max float

Fold present children from negative infinity preserving NaN and positive zero preference. Zero if empty.

Linear evaluation, short circuit any-presence.

**Compared paths** · MaxFloatFunction.java:25–59 and function/valuesource/functions.rs:24–38,347–361,411–426

**Commits** · `951494268`

- MaxFloatFunction.java L25 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/MaxFloatFunction.java#L25`) · M32671, M32672, M32673, M32674

<a id="pqueries9-pq9-min-float"></a>
## Pq9 min float

Fold from positive infinity. Preserve NaN and negative zero preference. Require any child for presence, zero if none.

Full evaluation visits all children.

**Compared paths** · MinFloatFunction.java:25–59 and function/valuesource/functions.rs:39–53,347–361,432–447

**Commits** · `951494268`

- MinFloatFunction.java L25 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/MinFloatFunction.java#L25`) · M32675, M32676, M32677, M32678

<a id="pqueries9-pq9-multi-bool"></a>
## Pq9 multi bool

Prepare and open ordered children then invoke boolean hook with doc and values. Rust stores named shared callback in place of subclass.

One handle per input per leaf.

**Compared paths** · MultiBoolFunction.java:35–56,106–111 and function/valuesource/functions.rs:91–101,1172–1227 and function/mod.rs:1250–1254

**Commits** · `951494268`

- MultiBoolFunction.java L35 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/MultiBoolFunction.java#L35`) · M32679, M32680, M32681, M32682, M32683, M32688

<a id="pqueries9-pq9-multi-bool-display"></a>
## Pq9 multi bool display

Render name and comma-separated document values or descriptions. Java identity includes subclass and children. Rust display includes name and children.

The closure itself is absent from formatted text.

**Compared paths** · MultiBoolFunction.java:58–104 and function/valuesource/functions.rs:75–90,1207–1226

**Commits** · `951494268`

- MultiBoolFunction.java L58 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/MultiBoolFunction.java#L58`) · M32684, M32685, M32686, M32687

<a id="pqueries9-pq9-multi-float"></a>
## Pq9 multi float

Static trait carries name, document evaluation and default all-present check. Open ordered children and delegate. Default batch calls scalar per document.

Specific operations may override presence and batching.

**Compared paths** · MultiFloatFunction.java:35–54,73–90,99–104 and function/valuesource/functions.rs:283–306,347–361,459–499

**Commits** · `951494268`, `fdcbd8d08`

- MultiFloatFunction.java L35 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/MultiFloatFunction.java#L35`) · M32689, M32690, M32691, M32692, M32694, M32695, M32696, M32698

<a id="pqueries9-pq9-multi-float-display"></a>
## Pq9 multi float display

Use ordered child text and function name. Java compares class, name and child array. Rust uses generic source identity.

No local class hash.

**Compared paths** · MultiFloatFunction.java:56–71,92–95,106–116 and function/valuesource/functions.rs:75–90,481–499

**Commits** · `951494268`

- MultiFloatFunction.java L56 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/MultiFloatFunction.java#L56`) · M32693, M32697, M32699, M32700

<a id="pqueries9-pq9-multi-base"></a>
## Pq9 multi base

Trait exposes name and source slice. DefFunction uses common open and description helpers and default weight traversal.

Java supplies class and child equality. Rust uses descriptions.

**Compared paths** · MultiFunction.java:34–43,101–126,164–181 and function/valuesource/functions.rs:84–101,507–522,585–605 and function/mod.rs:1250–1254

**Commits** · `951494268`

- MultiFunction.java L34 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/MultiFunction.java#L34`) · M32701, M32702, M32703, M32708, M32709, M32714, M32715, M32716

<a id="pqueries9-pq9-multi-exists"></a>
## Pq9 multi exists

Short circuit all and any in order. Empty input gives true and false respectively.

Two-source cases use slice or inline conditions.

**Compared paths** · MultiFunction.java:51–99 and function/valuesource/functions.rs:55–73,243–245

**Commits** · `951494268`

- MultiFunction.java L51 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/MultiFunction.java#L51`) · M32704, M32705, M32706, M32707

<a id="pqueries9-pq9-multi-values"></a>
## Pq9 multi values

Hold opened child values, delegate default float filler and join all rendered children in order.

Rust collects child strings before joining. Java appends to one builder.

**Compared paths** · MultiFunction.java:132–162 and function/valuesource/functions.rs:75–83,578–590 and function/mod.rs:834–849

**Commits** · `951494268`

- MultiFunction.java L132 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/MultiFunction.java#L132`) · M32710, M32711, M32712, M32713

<a id="pqueries9-pq9-multi-dim"></a>
## Pq9 multi dim

Require dimension implemented as child count for vector source.

Rust uses usize.

**Compared paths** · MultiValueSource.java:30 and function/valuesource/vectors.rs:413–416,497–501

**Commits** · `951494268`

- MultiValueSource.java L30 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/MultiValueSource.java#L30`) · M32717

<a id="pqueries9-pq9-multi-double"></a>
## Pq9 multi double

Typed nonnull field and selector, optional missing value for native sort only. Select first for MIN or consume all values for MAX. Undo sortable sign transform for reads and encode missing sort key. Java keys by class, field and selector. Rust display omits missing policy too.

Sort collection cost separate from value selection. See EX129.

**Compared paths** · MultiValuedDoubleFieldSource.java:42–86 and function/valuesource/fields.rs:211–316,650–666,1066–1125

**Commits** · `951494268`

- MultiValuedDoubleFieldSource.java L42 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/MultiValuedDoubleFieldSource.java#L42`) · M32718, M32719, M32720, M32721, M32722, M32723, M32724

<a id="pqueries9-pq9-multi-float-field"></a>
## Pq9 multi float field

Typed nonnull field and selector, optional missing value for native sort only. Select first for MIN or consume all values for MAX. Undo sortable sign transform for reads and encode missing sort key. Java keys by class, field and selector. Rust display omits missing policy too.

Sort collection cost separate from value selection. See EX129.

**Compared paths** · MultiValuedFloatFieldSource.java:42–85 and function/valuesource/fields.rs:211–316,650–666,928–989

**Commits** · `951494268`

- MultiValuedFloatFieldSource.java L42 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/MultiValuedFloatFieldSource.java#L42`) · M32725, M32726, M32727, M32728, M32729, M32730, M32731

<a id="pqueries9-pq9-multi-int"></a>
## Pq9 multi int

Typed nonnull field and selector, optional missing value for native sort only. Select first for MIN or consume all values for MAX. Keep integer representation. Java keys by class, field and selector. Rust display omits missing policy too.

EX144 confirmed by disjunction. NUMERIC field k,MIN=1 and SORTED_NUMERIC k=2 selected with MIN both print int(k,MIN). Two scored required [1,1] ranges retain first under query.rs:1910 and admit the doc. Java exact class comparison keeps both and rejects.

**Compared paths** · MultiValuedIntFieldSource.java:42–85 and function/valuesource/fields.rs:211–316,650–666,588–649

**Commits** · `951494268`

- MultiValuedIntFieldSource.java L42 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/MultiValuedIntFieldSource.java#L42`) · M32732, M32733, M32734, M32735, M32736, M32737, M32738

<a id="pqueries9-pq9-multi-long"></a>
## Pq9 multi long

Typed nonnull field and selector, optional missing value for native sort only. Select first for MIN or consume all values for MAX. Keep integer representation. Java keys by class, field and selector. Rust display omits missing policy too.

Sort collection cost separate from value selection. See EX129.

**Compared paths** · MultiValuedLongFieldSource.java:42–85 and function/valuesource/fields.rs:211–316,650–666,762–821

**Commits** · `951494268`

- MultiValuedLongFieldSource.java L42 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/MultiValuedLongFieldSource.java#L42`) · M32739, M32740, M32741, M32742, M32743, M32744, M32745

