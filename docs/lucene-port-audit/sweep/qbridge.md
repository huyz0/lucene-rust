# Payload scoring, span fixtures and value source contracts

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="qbridge-payload_state"></a>
## Payload state

Initialize accumulator, delegate approximation movement and cost. Confirm inner then save first position, rejecting exhaustion. Collector reset empty since scoring resets per document.

Always two phase.

**Compared paths** · spans/payloads.rs:479–533 and PayloadScoreQuery.java:202–240, FilterSpans.java:132–169

**Commits** · `4f1a01cc0`

- payloads.rs L479 (`crates/lucene-search/src/spans/payloads.rs#L479`) · M81614, M81615, M81616, M81617, M81618, M81619, M81620, M81621, M81622

<a id="qbridge-payload_position"></a>
## Payload position

Replay saved first position then advance inner. Hide both bounds before replay and set exhaustion together. Delegate width and collection.

Constant local state.

**Compared paths** · spans/payloads.rs:534–569 and FilterSpans.java:77–123

**Commits** · `4f1a01cc0`

- payloads.rs L534 (`crates/lucene-search/src/spans/payloads.rs#L534`) · M81623, M81624, M81625, M81626, M81627

<a id="qbridge-payload_callbacks"></a>
## Payload callbacks

Reset count and sum per document. Temporary collector borrows decoder and copies scalars back after traversal. Java spans own callbacks.

No decoder deep copy per position.

**Compared paths** · spans/payloads.rs:571–587 and PayloadScoreQuery.java:218–245

**Commits** · `4f1a01cc0`

- payloads.rs L571 (`crates/lucene-search/src/spans/payloads.rs#L571`) · M81628, M81629

<a id="qbridge-payload_clip"></a>
## Payload clip

Nonnegative factors pass. Negative and NaN score zero with distinct explanations.

Span multiplication separate.

**Compared paths** · spans/payloads.rs:592–624 and PayloadScoreQuery.java:259–281

**Commits** · `4f1a01cc0`

- payloads.rs L592 (`crates/lucene-search/src/spans/payloads.rs#L592`) · M81630, M81631

<a id="qbridge-span_test_shapes"></a>
## Span test shapes

Fixtures cover display, field rejection, negative exclusion, masks, rewrite detection, conversion and inclusion versus complete term extraction.

Empty near alone differs from leading empty OR.

**Compared paths** · spans/tests.rs:5–148 and SpanOrQuery.java, SpanNearQuery.java, SpanNotQuery.java

**Commits** · `4f1a01cc0`

- tests.rs L5 (`crates/lucene-search/src/spans/tests.rs#L5`) · M81632, M81633, M81634, M81635, M81636

<a id="qbridge-span_test_cursor"></a>
## Span test cursor

Fixture leaf uses postings and live mask. Walk confirms candidates and checks bounds. Collector saves terms, positions and bytes. Assertions cover containment order, payload replay, missing positions, single-child near and unresolved prefix.

Test copies only.

**Compared paths** · spans/tests.rs:150–337 and Spans.java, SpanCollector.java, ContainSpans.java

**Commits** · `1aef5b722`, `4f1a01cc0`

- tests.rs L150 (`crates/lucene-search/src/spans/tests.rs#L150`) · M81637, M81638, M81639, M81640, M81641, M81642

<a id="qbridge-span_test_search"></a>
## Span test search

Fixture rewrites wrapped prefixes, checks top-one ordering, display escaping, short payloads, zero filter scores and Classic phrase and span explanations. Distinguishes missing term from misaligned positions.

Some searches only require success.

**Compared paths** · spans/tests.rs:343–583 and SpanMultiTermQueryWrapper.java, SpanWeight.java, PhraseWeight.java

**Commits** · `1aef5b722`, `04219143d`

- tests.rs L343 (`crates/lucene-search/src/spans/tests.rs#L343`) · M81643

<a id="qbridge-span_test_gap"></a>
## Span test gap

Checks gap width, skipping, doc reset, zero cost and contribution to leaf count but not scoring terms.

Gap and empty sentinel.

**Compared paths** · spans/tests.rs:588–609 and SpanNearQuery.java GapSpans

**Commits** · `3d126e452`

- tests.rs L588 (`crates/lucene-search/src/spans/tests.rs#L588`) · M81644

<a id="qbridge-span_test_budget"></a>
## Span test budget

Distinguish checked counting from copying. Single explicit positional document probes expansion limit plus one and two. Split prefixes and mixed top terms check shared accounting.

Source only.

**Compared paths** · spans/tests.rs:615–810 and IndexSearcher.java clause visitor, SpanMultiTermQueryWrapper.java

**Commits** · `677b9fbec`, `aa6b74bca`

- tests.rs L615 (`crates/lucene-search/src/spans/tests.rs#L615`) · M81645, M81646, M81647, M81648, M81649

<a id="qbridge-span_test_wrapped"></a>
## Span test wrapped

Compare prefix hit count through function scoring, inspect parent join and simulate 32 reversed leaves at three overlap strides with limits zero through 1024. Verify retained size and final keys.

Helper checks omit dictionary traversal.

**Compared paths** · spans/tests.rs:815–877 and SpanMultiTermQueryWrapper.java:193–240

**Commits** · `44aa117ec`, `774c47c43`

- tests.rs L815 (`crates/lucene-search/src/spans/tests.rs#L815`) · M81650, M81651

<a id="qbridge-value_cursor"></a>
## Value cursor

Exact advancement gates scalar access. Optional double batching defaults false. Fill zips slices, records presence and writes only present values, ignoring scores.

Caller supplies aligned lengths and reads only valid slots.

**Compared paths** · values_source.rs:55–98 and DoubleValues.java:26–33, LongValues.java

**Commits** · `b50ad70cb`, `fdcbd8d08`

- values_source.rs L55 (`crates/lucene-search/src/values_source.rs#L55`) · M82373, M82374, M82375, M82376, M82377, M82378

<a id="qbridge-value_constants"></a>
## Value constants

Empty always absent, constant always present. Both advertise batching. Invalid empty read yields zero where Java throws.

Gated clients never read that zero.

**Compared paths** · values_source.rs:106–131 and DoubleValues.java:58–68, DoubleValuesSource.java ConstantValuesSource

**Commits** · `b50ad70cb`, `fdcbd8d08`

- values_source.rs L106 (`crates/lucene-search/src/values_source.rs#L106`) · M82379, M82380, M82381, M82382, M82383, M82384

<a id="qbridge-value_context"></a>
## Value context

Represent searcher, standalone reader at ordinal zero or execution leaf. Attach vectors separately. Validate required reader, searcher and vector access. Doc base defaults zero without matching segment.

Borrowed handles. Standalone contexts lack global search state.

**Compared paths** · values_source.rs:155–188,217–271 and LeafReaderContext.java, DoubleValuesSource.java:55–59

**Commits** · `1b22f4b95`, `951494268`, `b50ad70cb`, `f242113db`

- values_source.rs L155 (`crates/lucene-search/src/values_source.rs#L155`) · M82385, M82386, M82387, M82388, M82390, M82391, M82392, M82393, M82394, M82395

<a id="qbridge-value_mask"></a>
## Value mask

Native filter preparation requires execution context and max doc, rewrites and clones into MUST then requests bits. Universal result fills all words. Engine iterates set bits into bounded masks.

Engine extension. Full result needs ceiling maxDoc divided by 64 words.

**Compared paths** · values_source.rs:192–211 and engine/function_score.rs:715–751, DoubleValuesSource.java getValues

**Commits** · `35fed5e71`

- values_source.rs L192 (`crates/lucene-search/src/values_source.rs#L192`) · M82389

<a id="qbridge-value_source_contract"></a>
## Value source contract

Require values, score dependency, cacheability and description. Default no searcher dependency or rewrite replacement. Key defaults to description where Java requires equality and hashing.

Hidden state may need stronger identity.

**Compared paths** · values_source.rs:278–322 and DoubleValuesSource.java:47–121

**Commits** · `b50ad70cb`, `3953a0eba`, `9622ab516`, `951494268`

- values_source.rs L278 (`crates/lucene-search/src/values_source.rs#L278`) · M82396, M82397, M82398, M82399, M82400, M82401, M82402

<a id="qbridge-value_source_helpers"></a>
## Value source helpers

Default no wrapped boost, downcast, scored children or exposed function source. Consumers specialize via overrides.

Binding depends on wrappers exposing children.

**Compared paths** · values_source.rs:330–351 and DoubleValuesSource.java, FunctionScoreQuery.java

**Commits** · `5a5347c47`, `39d12f5ed`, `951494268`

- values_source.rs L330 (`crates/lucene-search/src/values_source.rs#L330`) · M82403, M82404, M82405, M82406

<a id="qbridge-value_source_explain"></a>
## Value source explain

Supply constant score input and request exact value. Return double match or described no-match. Rust takes input from public float slot where Java reads Number.doubleValue.

See EX172 for precise inputs.

**Compared paths** · values_source.rs:355–372 and DoubleValuesSource.java:69–78

**Commits** · `b50ad70cb`, `951494268`

- values_source.rs L355 (`crates/lucene-search/src/values_source.rs#L355`) · M82407

<a id="qbridge-long_contract"></a>
## Long contract

Require values, score dependency, cacheability and label. Default no searcher, no rewrite replacement and no known constant. Java constant recognition uses implementation type.

Provider controls cost.

**Compared paths** · values_source.rs:377–404 and LongValuesSource.java:41–70

**Commits** · `b50ad70cb`, `3953a0eba`, `951494268`, `42b0f900b`

- values_source.rs L377 (`crates/lucene-search/src/values_source.rs#L377`) · M82408, M82409, M82410, M82411, M82412, M82413, M82414

