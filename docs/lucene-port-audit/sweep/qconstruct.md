# Query construction, rewrites and automatic stop words

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="qconstruct-regexp_setup"></a>
## Regexp setup

Store field and pattern with ALL default or override flags. Compile bytes on request versus automaton at Java construction.

Error timing differs.

**Compared paths** · query.rs:321–341 and RegexpQuery.java

**Commits** · `b9010ed12`

- query.rs L321 (`crates/lucene-search/src/query.rs#L321`) · M79055, M79056, M79057

<a id="qconstruct-point_setup"></a>
## Point setup

Store field and two i64 endpoints in place of packed arrays.

Fixed dimension.

**Compared paths** · query.rs:393–399 and LongPoint.java newRangeQuery

**Commits** · `8c7c2c6eb`

- query.rs L393 (`crates/lucene-search/src/query.rs#L393`) · M79059

<a id="qconstruct-span_setup"></a>
## Span setup

Legacy variants hold field and bytes or collect child lists for unions and proximity with unsigned slop and order. Java checks fields in compound constructors.

Linear collection. Downstream validation separate.

**Compared paths** · query.rs:470–499 and SpanNearQuery.java, SpanOrQuery.java

**Commits** · `be5b0f16a`

- query.rs L470 (`crates/lucene-search/src/query.rs#L470`) · M79060, M79061, M79062

<a id="qconstruct-match_setup"></a>
## Match setup

Universal stores bound where Java uses leaf maxDoc. Empty match reason replaceable.

Construction only.

**Compared paths** · query.rs:534–567 and MatchAllDocsQuery.java, MatchNoDocsQuery.java

**Commits** · `eb77dae34`

- query.rs L534 (`crates/lucene-search/src/query.rs#L534`) · M79063, M79064, M79065

<a id="qconstruct-termset_setup"></a>
## Termset setup

Unstable sort owned byte vectors then deduplicate. Validate strict order by adjacent comparison. Java packs sorted terms with prefix coding.

Shared prefixes favor Java storage. Rust avoids unpacking on direct access.

**Compared paths** · query.rs:614–633 and TermInSetQuery.java packTerms

**Commits** · `f98390824`, `e6d623afb`

- query.rs L614 (`crates/lucene-search/src/query.rs#L614`) · M79066, M79067

<a id="qconstruct-rewrite_shapes"></a>
## Rewrite shapes

Skip structural work for leaves. Composite presence triggers child passes. Strip nested constants and boosts for unscored work, repeat Boolean simplification, fold boost chains, wrap zero boosts, remove unit boosts and prune no-hit disjuncts. Tie one promotes multiple disjuncts to SHOULD.

Java reaches simplifications over repeated rewrites. Reader-dependent expansion separate.

**Compared paths** · query.rs:746–877,1650–1662 and ConstantScoreQuery.java:42–74, BoostQuery.java:76–100, DisjunctionMaxQuery.java:264–292, BooleanQuery.java:307–341

**Commits** · `daf328d9e`, `73cf8c23e`, `3f59e1f06`

- query.rs L746 (`crates/lucene-search/src/query.rs#L746`) · M79068, M79069, M79070, M79106

<a id="qconstruct-clause_moves"></a>
## Clause moves

Move concrete queries into variants. Boolean, dismax, constant and boost use boxes for recursive layout. Java references Query.

No traversal. Allocation per new box.

**Compared paths** · query.rs:881–973 and Query.java

**Commits** · `48cc63b1f`

- query.rs L881 (`crates/lucene-search/src/query.rs#L881`) · M79071, M79072, M79073, M79074, M79075, M79076, M79077, M79078, M79079, M79080, M79081, M79082, M79083, M79084, M79085, M79086

<a id="qconstruct-structural_keys"></a>
## Structural keys

Typed leaf hash with zero normalization, recursive composite hash and eligibility checks exclude NaN and unsupported extensions from total equality. Collisions still require equality.

See EX156 for nested costs.

**Compared paths** · query.rs:1074–1164 and BooleanQuery.java clauseSets

**Commits** · `3f59e1f06`, `774c47c43`

- query.rs L1074 (`crates/lucene-search/src/query.rs#L1074`) · M79087, M79088, M79089, M79090, M79091

<a id="qconstruct-membership_plan"></a>
## Membership plan

Scan small lists or single probes. Otherwise use term keys or mixed set with partial comparison fallback. Dedup supplies empty intersection target.

Threshold eight bounds small scans. Ambiguous probes can cost more.

**Compared paths** · query.rs:1175–1262 and BooleanQuery.java clauseSets

**Commits** · `774c47c43`, `681dbc9c4`

- query.rs L1175 (`crates/lucene-search/src/query.rs#L1175`) · M79092, M79094, M79095, M79096, M79097

<a id="qconstruct-sum_boosts"></a>
## Sum boosts

Unwrap in double precision. Scan up to eight or sixteen for numeric ranges only, then specialized maps. Keep original on no duplicates, else clone representatives in first-seen order and narrow sums once, skipping unit wrappers.

Map space follows distinct keys. Clone cost depends on tree.

**Compared paths** · query.rs:1345–1429 and BooleanQuery.java:438–501

**Commits** · `3f59e1f06`, `eb76a889c`

- query.rs L1345 (`crates/lucene-search/src/query.rs#L1345`) · M79099, M79100

<a id="qconstruct-boolean_shape"></a>
## Boolean shape

Default empty groups. Preserve one universal filter if all filters universal without MUST. Lone positive excludes prohibitions and checks minimum against occurrence. Pure disjunction checks group shape.

Filter removal scans filters.

**Compared paths** · query.rs:1435–1473 and BooleanQuery.java:164,285,387

**Commits** · `10e28bfb2`, `431fdfbb6`

- query.rs L1435 (`crates/lucene-search/src/query.rs#L1435`) · M79101, M79102, M79103, M79104

<a id="qconstruct-boolean_inputs"></a>
## Boolean inputs

Extend four occurrence vectors and set unsigned minimum directly. Java guards incremental additions.

See EX158.

**Compared paths** · query.rs:2088–2118 and BooleanQuery.java:74–115

**Commits** · `48cc63b1f`

- query.rs L2088 (`crates/lucene-search/src/query.rs#L2088`) · M79107, M79108, M79109, M79110, M79111

<a id="qconstruct-phrase_setup"></a>
## Phrase setup

Store terms and slop with optional positions. Require nonnegative nondecreasing offsets. Check relative consecutiveness with widened arithmetic. Accessor clones or generates positions.

Implicit saves stored array. Materialization linear per call.

**Compared paths** · query.rs:2166–2231 and PhraseQuery.java:115–153,304–316

**Commits** · `60030fbfc`, `b1446c567`

- query.rs L2166 (`crates/lucene-search/src/query.rs#L2166`) · M79112, M79113, M79114, M79115, M79116

<a id="qconstruct-multi_setup"></a>
## Multi setup

Group alternatives per slot with adjustable slop. Explicit positions checked and owned, else materialize consecutive offsets.

Array cost follows slots. See EX159.

**Compared paths** · query.rs:2283–2333 and MultiPhraseQuery.java:104–136

**Commits** · `eb76a889c`, `b1446c567`

- query.rs L2283 (`crates/lucene-search/src/query.rs#L2283`) · M79117, M79118, M79119, M79120

<a id="qconstruct-constant_setup"></a>
## Constant setup

Box clause and carry score directly. Java carries boost in weight.

Effective score determined later.

**Compared paths** · query.rs:2400–2405 and ConstantScoreQuery.java

**Commits** · `27dcac4d7`

- query.rs L2400 (`crates/lucene-search/src/query.rs#L2400`) · M79122

<a id="qconstruct-stop_threshold"></a>
## Stop threshold

Default 40 percent, indexed fields or supplied subset. Convert live doc fraction through f32 and truncate as Java for ordinary percentages.

Independent of vocabulary size.

**Compared paths** · query_auto_stop_word_analyzer.rs:42–86 and QueryAutoStopWordAnalyzer.java:52–132

**Commits** · `ba740c028`

- query_auto_stop_word_analyzer.rs L42 (`crates/lucene-search/src/query_auto_stop_word_analyzer.rs#L42`) · M79125, M79126, M79127, M79128

<a id="qconstruct-stop_collection"></a>
## Stop collection

Scan dictionaries with strict frequency cutoff and build lookup sets eagerly.

See EX157.

**Compared paths** · query_auto_stop_word_analyzer.rs:94–124 and QueryAutoStopWordAnalyzer.java:132–146

**Commits** · `ba740c028`

- query_auto_stop_word_analyzer.rs L94 (`crates/lucene-search/src/query_auto_stop_word_analyzer.rs#L94`) · M79129

<a id="qconstruct-stop_export"></a>
## Stop export

Clone and sort field strings or all field-word pairs. Java exports hash entries without ordering.

Diagnostic calls pay comparison cost for deterministic order.

**Compared paths** · query_auto_stop_word_analyzer.rs:128–147 and QueryAutoStopWordAnalyzer.java getStopWords

**Commits** · `ba740c028`

- query_auto_stop_word_analyzer.rs L128 (`crates/lucene-search/src/query_auto_stop_word_analyzer.rs#L128`) · M79130, M79131

<a id="qconstruct-stop_wrap"></a>
## Stop wrap

Delegate analyzer and reuse strategy, preserving source and adding StopFilter for selected fields using shared Arc.

Reuse amortizes eager sets across components.

**Compared paths** · query_auto_stop_word_analyzer.rs:150–175 and QueryAutoStopWordAnalyzer.java:156–164

**Commits** · `ba740c028`

- query_auto_stop_word_analyzer.rs L150 (`crates/lucene-search/src/query_auto_stop_word_analyzer.rs#L150`) · M79132, M79133, M79134

<a id="qconstruct-builder_error"></a>
## Builder error

Format analysis failure as illegal argument. Java wraps runtime failure with cause.

Error path only.

**Compared paths** · query_builder.rs:34–36 and QueryBuilder.java:258,367

**Commits** · `902ef1c09`

- query_builder.rs L34 (`crates/lucene-search/src/query_builder.rs#L34`) · M79135

