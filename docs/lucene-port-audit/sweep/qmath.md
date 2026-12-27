# Arithmetic, mapping and scale functions

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="qmath-dual-operation"></a>
## Dual operation

Both bind two children in order, require both for existence and evaluate the power in double before narrowing. Rust uses a type parameter for the operation and forwards names to document formatting.

Same precision stages for ordinary inputs. Platform power functions can differ for special values.

**Compared paths** · functions.rs:221–274, DualFloatFunction.java:30–84, PowFloatFunction.java:25–42

**Commits** · `951494268`

- functions.rs L221 (`crates/lucene-search/src/function/valuesource/functions.rs#L221`) · M76700, M76701, M76702, M76703, M76704, M76705, M76706

<a id="qmath-batch-reductions"></a>
## Batch reductions

Java applies scalar float reductions in source order. Rust preserves zero and one identities and operation order per document while batching child reads. It folds one source at a time through a reusable scratch vector. Default operations fall back to scalar traversal. Widening chunks at 128 floats.

B documents and S sources still require B times S inputs. Scratch capacity follows the largest batch at each active reduction. Potential dispatch savings depend on child specialization.

**Compared paths** · functions.rs:285–403, MultiFloatFunction.java:34–92, SumFloatFunction.java:25–47 and ProductFloatFunction.java:25–47

**Commits** · `951494268`, `fdcbd8d08`

- functions.rs L285 (`crates/lucene-search/src/function/valuesource/functions.rs#L285`) · M76707, M76708, M76709, M76710, M76711, M76712, M76713, M76714, M76715, M76716

<a id="qmath-extreme-values"></a>
## Extreme values

Both skip missing operands, initialize with the opposite infinity, preserve Java min and max semantics and return zero for no contributors. Any existing operand establishes existence.

Existence can stop early. Computing an extreme still checks every source.

**Compared paths** · functions.rs:413–447 and MaxFloatFunction.java:25–60, MinFloatFunction.java:25–60

**Commits** · `951494268`

- functions.rs L413 (`crates/lucene-search/src/function/valuesource/functions.rs#L413`) · M76717, M76718, M76719, M76720

<a id="qmath-multi-binding"></a>
## Multi binding

Both bind an ordered child array per leaf and delegate existence, value and rendering. Rust dispatches scalar and batch operations through the same operation type and carries scratch with the bound values.

One handle per child and scratch reused within the binding. Source enumeration creates a new reference vector.

**Compared paths** · functions.rs:467–511 and MultiFloatFunction.java:33–94, MultiFunction.java:34–55

**Commits** · `951494268`, `fdcbd8d08`

- functions.rs L467 (`crates/lucene-search/src/function/valuesource/functions.rs#L467`) · M76721, M76722, M76723, M76724, M76725, M76726, M76727, M76728, M76729, M76730

<a id="qmath-fallback-source"></a>
## Fallback source

Both test earlier children for existence and delegate typed reads to the first present source or unconditionally to the final fallback. Existence separately checks any child. Empty input produces a Rust argument error on value lookup where Java indexes below zero.

All children are bound. Each read can inspect every child, including repeated reads through different types.

**Compared paths** · functions.rs:522–605 and DefFunction.java:29–115

**Commits** · `951494268`

- functions.rs L522 (`crates/lucene-search/src/function/valuesource/functions.rs#L522`) · M76731, M76732, M76733, M76734, M76735, M76736, M76737, M76738, M76739, M76740

<a id="qmath-linear-transform"></a>
## Linear transform

Both apply source times slope plus intercept and delegate existence. Rust can fill the caller buffer via the child, transform each float in place and widen results in chunks.

Linear work per batch with no separate full result vector for this node. The widened values retain float precision.

**Compared paths** · functions.rs:621–682 and LinearFloatFunction.java:33–75

**Commits** · `951494268`, `fdcbd8d08`

- functions.rs L621 (`crates/lucene-search/src/function/valuesource/functions.rs#L621`) · M76741, M76742, M76743, M76744, M76745, M76746, M76747, M76748, M76749

<a id="qmath-reciprocal-transform"></a>
## Reciprocal transform

Scalar and batch forms preserve a divided by the sum of m times the child and b, along with the child existence policy and operand formatting. Rust transforms a populated batch in place.

No special handling for a zero denominator on either side. Score sanitation by outer queries is separate.

**Compared paths** · functions.rs:695–756 and ReciprocalFloatFunction.java:35–85

**Commits** · `951494268`, `fdcbd8d08`

- functions.rs L695 (`crates/lucene-search/src/function/valuesource/functions.rs#L695`) · M76750, M76751, M76752, M76753, M76754, M76755, M76756, M76757, M76758

<a id="qmath-range-mapping"></a>
## Range mapping

Both constructors can wrap constants. Both bind source, target and optional default before selecting the target for inclusive bounds, falling back to the default or original input. Only the primary source is explicitly weighted.

An unused branch may still require setup. Whether that succeeds depends on how the nested source acquires its state.

**Compared paths** · functions.rs:773–879 and RangeMapFloatFunction.java:36–119

**Commits** · `951494268`

- functions.rs L773 (`crates/lucene-search/src/function/valuesource/functions.rs#L773`) · M76759, M76760, M76761, M76762, M76763, M76764, M76765, M76766

<a id="qmath-global-scale"></a>
## Global scale

Both derive finite extrema across leaves, reset an empty sample to zero and map a constant input to the lower bound. Java checks existence at each document. Rust dispatches visits to the underlying source and shares initialized extrema. The current Rust revision defers compatible reader scans until values are opened and can scan custom views immediately.

A specialized sparse visitor can avoid absent values. First use still depends on the population across the reader. The context must provide the scale state.

**Compared paths** · functions.rs:897–1108 and ScaleFloatFunction.java:34–139

**Commits** · `951494268`, `daf328d9e`

- functions.rs L897 (`crates/lucene-search/src/function/valuesource/functions.rs#L897`) · M76767, M76770, M76771, M76772, M76773, M76774, M76775, M76776, M76777

<a id="qmath-unary-boolean"></a>
## Unary boolean

A shared closure takes the place of the Java abstract predicate. Both bind one source and use its document representation inside the named expression.

The closure cost depends on user logic. Binding clones the name and shares the operation.

**Compared paths** · functions.rs:1130–1161 and SimpleBoolFunction.java:30–64

**Commits** · `951494268`

- functions.rs L1130 (`crates/lucene-search/src/function/valuesource/functions.rs#L1130`) · M76778, M76779, M76780, M76781

