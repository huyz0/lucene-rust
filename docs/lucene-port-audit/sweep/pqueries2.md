# Function values and reader statistics

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pqueries2-fv-scalar"></a>
## Fv scalar

Seven scalar accessors require overrides on both sides.

Default unsupported operation only.

**Compared paths** · FunctionValues.java:40–67 and function/mod.rs:757–785

**Commits** · `951494268`

- FunctionValues.java L40 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionValues.java#L40`) · M32132, M32133, M32134, M32135, M32136, M32137, M32138

<a id="pqueries2-fv-vector"></a>
## Fv vector

Boolean tests nonzero int. Both vector getters default to unsupported.

Rust optional owned vectors affect concrete overrides.

**Compared paths** · FunctionValues.java:69–79 and function/mod.rs:786–798

**Commits** · `951494268`

- FunctionValues.java L69 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionValues.java#L69`) · M32139, M32140, M32141

<a id="pqueries2-fv-presence"></a>
## Fv presence

Write UTF8 when present, return false on absence, box float and default exists to true.

Rust clears destination before string evaluation. No guarantee on error assumed.

**Compared paths** · FunctionValues.java:85–104 and function/mod.rs:799–818

**Commits** · `951494268`

- FunctionValues.java L85 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionValues.java#L85`) · M32142, M32143, M32144

<a id="pqueries2-fv-meta"></a>
## Fv meta

Ordinal access and count unsupported, cost 100 and per-document description required.

No ordinal materialization here.

**Compared paths** · FunctionValues.java:110–131 and function/mod.rs:819–833

**Commits** · `951494268`

- FunctionValues.java L110 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionValues.java#L110`) · M32145, M32146, M32147, M32148

<a id="pqueries2-fv-filler"></a>
## Fv filler

Reusable mutable float receives scalar value without changing presence.

Rust caller supplies matching mutable variant.

**Compared paths** · FunctionValues.java:142–165 and function/mod.rs:834–849

**Commits** · `951494268`

- FunctionValues.java L142 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionValues.java#L142`) · M32149, M32150, M32151, M32152, M32153

<a id="pqueries2-fv-array"></a>
## Fv array

Seven multi-value defaults reject unsupported requests.

Cross-document batches are separate.

**Compared paths** · FunctionValues.java:169–196 and function/mod.rs:850–870

**Commits** · `951494268`, `fdcbd8d08`

- FunctionValues.java L169 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionValues.java#L169`) · M32154, M32155, M32156, M32157, M32158, M32159, M32160

<a id="pqueries2-fv-explain"></a>
## Fv explain

Matching explanation uses float and document description.

No presence gate in either default.

**Compared paths** · FunctionValues.java:198–200 and function/mod.rs:871–877

**Commits** · `951494268`

- FunctionValues.java L198 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionValues.java#L198`) · M32161

<a id="pqueries2-fv-all"></a>
## Fv all

Unconditional scorer with zero match cost.

Score sanitization separate from membership.

**Compared paths** · FunctionValues.java:206–218 and function/queries.rs:167–199 and exec/function.rs:190–216

**Commits** · `951494268`

- FunctionValues.java L206 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionValues.java#L206`) · M32162, M32163, M32164

<a id="pqueries2-fv-range"></a>
## Fv range

Absent bounds become infinities. Require existence and compare both endpoints with independently selected inclusivity.

For parsing limits see EX147.

**Compared paths** · FunctionValues.java:228–289 and function/mod.rs:602–614,710–725,878–886 and function/queries.rs:145–165

**Commits** · `951494268`

- FunctionValues.java L228 (`java/queries/src/java/org/apache/lucene/queries/function/FunctionValues.java#L228`) · M32165, M32166, M32167, M32168, M32169

<a id="pqueries2-ir-stat"></a>
## Ir stat

Capture term for top-level seeks or aggregate leaf counts with saturating deleted subtraction. Rewriting original deleted statistic R times over L leaves visits 2RL entries like EX355. Java BaseCompositeReader:142–167 caches. Confirmed by cache.

Rewritten constants cost O(1) per hit. SegmentReader counts stored. See EX440 for identity.

**Compared paths** · IndexReaderFunctions.java:41–78 and function/index_reader_functions.rs:22–134 and function/mod.rs:1111–1148

**Commits** · `951494268`

- IndexReaderFunctions.java L41 (`java/queries/src/java/org/apache/lucene/queries/function/IndexReaderFunctions.java#L41`) · M32170, M32171, M32172, M32173, M32174

<a id="pqueries2-ir-long"></a>
## Ir long

Before rewrite reject value access, request no scores and disable caching. Fold present fields into wrapping i64 total on rewrite.

Java keys on field. Rust represents field in description.

**Compared paths** · IndexReaderFunctions.java:85–134 and function/index_reader_functions.rs:185–222,259–264

**Commits** · `951494268`

- IndexReaderFunctions.java L85 (`java/queries/src/java/org/apache/lucene/queries/function/IndexReaderFunctions.java#L85`) · M32175, M32176, M32177, M32178, M32179, M32180, M32181, M32182, M32183

<a id="pqueries2-ir-long-value"></a>
## Ir long value

Rewritten constant present on every document.

Rust stores description in place of parent.

**Compared paths** · IndexReaderFunctions.java:142–160 and function/index_reader_functions.rs:222–258

**Commits** · `951494268`

- IndexReaderFunctions.java L142 (`java/queries/src/java/org/apache/lucene/queries/function/IndexReaderFunctions.java#L142`) · M32184, M32185

