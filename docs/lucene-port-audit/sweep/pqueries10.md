# Query-backed functions, normalization and scaling

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries10-norm_source_identity"></a>
## Norm source identity

Both store one field and render norm(field). Java equality and hashing depend on class and field, while Rust dynamic source comparison uses the rendered description.

Work scales with field name length. Comparison of different source kinds depends on their own descriptions.

**Compared paths** · NormValueSource.java:45–56,99–110 vs function/valuesource/terms.rs:640–659,713–715 and function/mod.rs:1286–1288

**Commits** · `951494268`

- NormValueSource.java L45 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/NormValueSource.java#L45`) · M32746, M32747, M32748, M32752, M32753

<a id="pqueries10-norm_source_weight"></a>
## Norm source weight

Java retains the searcher in context. Rust resolves TFIDF similarity from the leaf. Both construct a scorer with unit statistics and frequency, use the exact norm when available and one otherwise, and guard document ordering.

A compatible similarity is required. Reverse access produces a Java assertion error or Rust IllegalState.

**Compared paths** · NormValueSource.java:58–97 vs function/valuesource/terms.rs:31–35,661–712 and similarities.rs:2322–2323

**Commits** · `951494268`

- NormValueSource.java L58 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/NormValueSource.java#L58`) · M32749, M32750, M32751

<a id="pqueries10-numdocs_source"></a>
## Numdocs source

Both expose the reader-wide live count as a constant integer. Java asks the top reader during value creation. Rust sums leaf counts during weight preparation and retrieves saved state on each leaf. The fixed name represents the argument-free source.

Preparation visits all leaves and depends on their num_docs implementations. Direct Rust access expects the prepared context.

**Compared paths** · NumDocsValueSource.java:32–57 vs function/valuesource/terms.rs:565–603 and function/mod.rs:1123–1129,1286–1288

**Commits** · `951494268`

- NumDocsValueSource.java L32 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/NumDocsValueSource.java#L32`) · M32754, M32755, M32756, M32757, M32758

<a id="pqueries10-power_pair"></a>
## Power pair

The two inputs supply float values in base then exponent order. Java calls Math.pow, Rust widens to f64, uses powf and narrows to f32. The typed operator carries the pow name.

A single exponentiation per evaluation. Identical numerical library results across platforms have not been established.

**Compared paths** · PowFloatFunction.java:29–41 vs function/valuesource/functions.rs:181–204,216–244,256–274

**Commits** · `951494268`

- PowFloatFunction.java L29 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/PowFloatFunction.java#L29`) · M32759, M32760, M32761

<a id="pqueries10-product_fold"></a>
## Product fold

Both multiply in source order starting at one. The Rust batch operation initializes output with one and folds each child batch through reusable scratch, preserving each row’s operand order.

Work scales with sources times requested documents. Scratch is proportional to batch length, with empty input returning the multiplicative identity.

**Compared paths** · ProductFloatFunction.java:25–41 vs function/valuesource/functions.rs:323–360,384–404,452–498

**Commits** · `951494268`, `fdcbd8d08`

- ProductFloatFunction.java L25 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ProductFloatFunction.java#L25`) · M32762, M32763, M32764

<a id="pqueries10-query_value_construction"></a>
## Query value construction

Java retains a non-null query and float default. Rust accepts an owned clause, stores it alongside a structurally rewritten clone and exposes the original by reference and default by value.

The Rust constructor performs work proportional to owned query data plus any rewrite. Reader-specific setup is separate.

**Compared paths** · QueryValueSource.java:41–56 vs function/valuesource/query.rs:21–47

**Commits** · `951494268`

- QueryValueSource.java L41 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/QueryValueSource.java#L41`) · M32765, M32766, M32767

<a id="pqueries10-query_value_identity"></a>
## Query value identity

Java hashes the query and tests both query equality and default float. Rust formats the clause and default to form the query source description used in source comparison.

Rendering costs depend on clause shape. Some extended query displays consist of the type name.

**Compared paths** · QueryValueSource.java:58–61,69–79 vs function/valuesource/query.rs:88–94, explain.rs:377–398 and function/mod.rs:1286–1288

**Commits** · `951494268`, `c49f72709`

- QueryValueSource.java L58 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/QueryValueSource.java#L58`) · M32768, M32770, M32771

<a id="pqueries10-query_value_binding"></a>
## Query value binding

Java resolves or creates a context weight through reader-aware rewrite in COMPLETE mode. Rust exposes inner queries for statistics, clones original and rewritten clauses for leaf values and builds a COMPLETE scorer on first use.

Preparation may depend on top-level searcher state. Rust per-leaf storage depends on query ownership and size.

**Compared paths** · QueryValueSource.java:63–67,81–86,104–129 vs function/valuesource/query.rs:28–36,72–113,128–133 and function/mod.rs:1537–1574

**Commits** · `951494268`

- QueryValueSource.java L63 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/QueryValueSource.java#L63`) · M32769, M32772, M32773

<a id="pqueries10-query_value_probe"></a>
## Query value probe

Both reject descending document requests, build at most one scorer per value instance, advance a lagging approximation and memoize the two-phase answer for the current ID. Scalar and object projections return the default for misses.

The match flag is cached independently of the score. Repeated scalar access can call score again.

**Compared paths** · QueryValueSource.java:131–180 vs function/valuesource/query.rs:114–151

**Commits** · `951494268`

- QueryValueSource.java L131 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/QueryValueSource.java#L131`) · M32774, M32775, M32776

<a id="pqueries10-query_value_fill"></a>
## Query value fill

Both expose a mutable float paired with presence. Matches store the score and misses store the default with presence false. Diagnostic output includes the query, default and current projection.

The filler shares traversal state with the other getters. Description work depends on the clause.

**Compared paths** · QueryValueSource.java:182–217 vs function/valuesource/query.rs:152–179 and function/docvalues.rs:234–237

**Commits** · `951494268`, `c49f72709`

- QueryValueSource.java L182 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/QueryValueSource.java#L182`) · M32777, M32778, M32779, M32780

<a id="pqueries10-range_map_setup"></a>
## Range map setup

Both wrap constant targets and optional defaults as sources or accept supplied sources directly. Their description lists the source, bounds, target and optional default. Java uses structural equality with bit-based hashes for bounds. Rust compares descriptions.

Description cost depends on every branch. Java primitive equality and printed floats have distinct signed-zero and NaN policies.

**Compared paths** · RangeMapFloatFunction.java:39–70,110–134 vs function/valuesource/functions.rs:759–806,856–867 and function/mod.rs:1286–1288

**Commits** · `951494268`

- RangeMapFloatFunction.java L39 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/RangeMapFloatFunction.java#L39`) · M32781, M32782, M32783, M32788, M32789

<a id="pqueries10-range_map_dispatch"></a>
## Range map dispatch

Both weight only the mapped input and open the input, target and supplied default at leaf binding. Inclusive bounds select the target, otherwise the default or original value. Diagnostics render all branches.

Scalar dispatch reads only the selected branch after testing the input. All branch setup requirements still apply.

**Compared paths** · RangeMapFloatFunction.java:72–108 vs function/valuesource/functions.rs:808–879

**Commits** · `951494268`

- RangeMapFloatFunction.java L72 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/RangeMapFloatFunction.java#L72`) · M32784, M32785, M32786, M32787

<a id="pqueries10-reciprocal_value"></a>
## Reciprocal value

Both keep three coefficients, propagate child weight and presence and evaluate a divided by the sum of b and m times the child. Rust can transform a child float batch in place before optional widening.

The denominator has no explicit zero guard. Work is linear in values read.

**Compared paths** · ReciprocalFloatFunction.java:53–73,82–85 vs function/valuesource/functions.rs:686–724,736–744,754–757 and function/mod.rs:1250–1255

**Commits** · `951494268`, `fdcbd8d08`

- ReciprocalFloatFunction.java L53 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ReciprocalFloatFunction.java#L53`) · M32790, M32791, M32792, M32793, M32795

<a id="pqueries10-reciprocal_description"></a>
## Reciprocal description

Both render an arithmetic expression using the child description or per-document string. Java compares the child and coefficient values and hashes float bits. Rust dynamic comparison renders the source expression.

Formatting costs depend on the child. Textual comparison inherits the float formatter’s treatment of signed zero.

**Compared paths** · ReciprocalFloatFunction.java:75–78,87–107 vs function/valuesource/functions.rs:725–733,745–753 and function/mod.rs:1286–1288

**Commits** · `951494268`

- ReciprocalFloatFunction.java L75 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ReciprocalFloatFunction.java#L75`) · M32794, M32796, M32797, M32798

<a id="pqueries10-scale_descriptor"></a>
## Scale descriptor

Both store a source plus output bounds and render scale with these three arguments. Java equality checks source and bounds, and hashing uses float bits. Rust comparison uses descriptions.

The descriptor is independent of the observed extrema, which are specific to a reader.

**Compared paths** · ScaleFloatFunction.java:45–54,153–168 vs function/valuesource/functions.rs:886–900,1092–1099 and function/mod.rs:1286–1288

**Commits** · `951494268`

- ScaleFloatFunction.java L45 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ScaleFloatFunction.java#L45`) · M32799, M32800, M32807, M32808

<a id="pqueries10-scale_projection"></a>
## Scale projection

Java reads or creates the context extrema. Rust uses a prepared state and can initialize extrema under a mutex on first access, with a query-source fast path visiting exact scorer hits. Both delegate presence, use zero multiplier for zero span and apply the same affine projection and diagnostic fields.

The first access may scan across all leaves. Existence and finite extrema govern calibration, while the runtime projection still reads the child.

**Compared paths** · ScaleFloatFunction.java:102–146 vs function/valuesource/functions.rs:982–1014,1044–1091 and function/valuesource/query.rs:49–70

**Commits** · `951494268`, `daf328d9e`

- ScaleFloatFunction.java L102 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/ScaleFloatFunction.java#L102`) · M32802, M32803, M32804, M32805

<a id="pqueries10-unary_bool_setup"></a>
## Unary bool setup

Java stores a child source and supplies abstract name and predicate hooks. Rust holds a name and shared callable, enumerating the single child for weight creation.

Callable and child determine the evaluation cost. The hook accepts the current document and its child values.

**Compared paths** · SimpleBoolFunction.java:37–43,79–82 vs function/valuesource/functions.rs:1115–1137,1165–1170 and function/mod.rs:1250–1255

**Commits** · `951494268`

- SimpleBoolFunction.java L37 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/SimpleBoolFunction.java#L37`) · M32809, M32810, M32811, M32818

<a id="pqueries10-unary_bool_access"></a>
## Unary bool access

Both bind the child once per value instance and invoke the predicate per boolean read. The per-document diagnostic embeds the child string in the operation name.

Default presence is inherited from the boolean base. A predicate can explicitly inspect child presence.

**Compared paths** · SimpleBoolFunction.java:45–60 vs function/valuesource/functions.rs:1139–1161 and function/docvalues.rs:546–555

**Commits** · `951494268`

- SimpleBoolFunction.java L45 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/SimpleBoolFunction.java#L45`) · M32812, M32813, M32814

<a id="pqueries10-unary_bool_identity"></a>
## Unary bool identity

Java checks the concrete class and source, and combines child and name hashes. Rust dynamic comparison uses the name with the child description.

The callable body is not part of that description. Formatting work scales with nested sources. EX144 confirmed by cache and conjunction. Two scored MUST [1,1] ranges on SimpleBoolFunction p returning true then SimpleFloatFunction p returning zero, both over const(1), render p(const(1.0)). Java SimpleBoolFunction:72–77 and SingleFunction:44–49 distinguish classes. Rust keeps the accepting first clause. Custom callbacks only.

**Compared paths** · SimpleBoolFunction.java:62–77 vs function/valuesource/functions.rs:1162–1167 and function/mod.rs:1286–1288

**Commits** · `951494268`

- SimpleBoolFunction.java L62 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/SimpleBoolFunction.java#L62`) · M32815, M32816, M32817

<a id="pqueries10-unary_float_access"></a>
## Unary float access

Java implements the scalar operation through a subclass and Rust through a shared float callable. Both bind the child values before per-document evaluation and format the child diagnostic inside the operation name.

One callback per scalar evaluation. Child and callback behavior determine total cost.

**Compared paths** · SimpleFloatFunction.java:28–49 vs function/valuesource/functions.rs:115–166

**Commits** · `951494268`

- SimpleFloatFunction.java L28 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/SimpleFloatFunction.java#L28`) · M32819, M32820, M32821, M32822, M32823

<a id="pqueries10-single_function_base"></a>
## Single function base

Java stores one source, delegates naming and combines source and name hashes. The Rust trait exposes name and source and its concrete simple float implementation carries the child and renders the same unary form.

Dynamic comparison relies on descriptions. This group covers the base through hashCode.

**Compared paths** · SingleFunction.java:28–42 vs function/valuesource/functions.rs:107–113,127–135,160–174 and function/mod.rs:1286–1288

**Commits** · `951494268`

- SingleFunction.java L28 (`java/queries/src/java/org/apache/lucene/queries/function/valuesource/SingleFunction.java#L28`) · M32824, M32825, M32826, M32827

