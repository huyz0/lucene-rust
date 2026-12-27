# UniformSplit shared-term writing, term state and fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs87-pc87_57098"></a>
## Pc87 57098

Expose stored version and verify entire shared block file via common helper.

Scope documented as dictionary half only. Java separately calls postings integrity.

**Compared paths** · uniformsplit/sharedterms/reader.rs:177–188 vs UniformSplitTermsReader.java:276–282

**Commits** · `bff714c77`

- reader.rs L177 (`crates/lucene-codecs/src/uniformsplit/sharedterms/reader.rs#L177`) · M57098, M57099

<a id="pcodecs87-pc87_57100"></a>
## Pc87 57100

Expose field debug name, local metadata and shared union separately. Delegate per-field aggregate statistics.

Constant-time borrows. Union statistics do not replace per-field counts.

**Compared paths** · uniformsplit/sharedterms/reader.rs:200–241 vs UniformSplitTerms.java:95–117

**Commits** · `bff714c77`

- reader.rs L200 (`crates/lucene-codecs/src/uniformsplit/sharedterms/reader.rs#L200`) · M57100, M57101, M57102, M57103, M57104, M57105, M57106, M57107

<a id="pcodecs87-pc87_57108"></a>
## Pc87 57108

Find minimum through fresh field iterator, copy bytes, borrow maximum from metadata and delegate feature predicates.

Cost of first shared line search depends on field distribution. Java also iterates for minimum.

**Compared paths** · uniformsplit/sharedterms/reader.rs:247–274 vs Terms.java:143–145 and UniformSplitTerms.java:95–143

**Commits** · `bff714c77`

- reader.rs L247 (`crates/lucene-codecs/src/uniformsplit/sharedterms/reader.rs#L247`) · M57108, M57109, M57110, M57111, M57112, M57113

<a id="pcodecs87-pc87_57114"></a>
## Pc87 57114

Wrap iterator and automaton traversal with field filtering. Merging reader instead uses union metadata. Delegate postings by decoded state.

Merge sees other fields deliberately. Per-field query must filter lines.

**Compared paths** · uniformsplit/sharedterms/reader.rs:277–312 vs STUniformSplitTerms.java:54–92

**Commits** · `bff714c77`

- reader.rs L277 (`crates/lucene-codecs/src/uniformsplit/sharedterms/reader.rs#L277`) · M57114, M57115, M57116, M57117

<a id="pcodecs87-pc87_57137"></a>
## Pc87 57137

Serialize states, mark membership in boolean array then visit all group fields to update first and last block pointers.

Java tracks touched fields in set. Dense array scan scales with entire schema per block.

**Compared paths** · uniformsplit/sharedterms/writer.rs:38–60 vs STBlockWriter.java:98–122

**Commits** · `bff714c77`, `83d4d9810`

- writer.rs L38 (`crates/lucene-codecs/src/uniformsplit/sharedterms/writer.rs#L38`) · M57137, M57138

<a id="pcodecs87-pc87_57139"></a>
## Pc87 57139

Debug reports field and byte counts. Initialize both output headers and postings terms header. Resolve and clone field metadata by number with common dictionary start.

Lookup scans schema for each field. Outputs retained in memory.

**Compared paths** · uniformsplit/sharedterms/writer.rs:76–142 vs STUniformSplitTermsWriter.java:147–190

**Commits** · `bff714c77`, `83d4d9810`

- writer.rs L76 (`crates/lucene-codecs/src/uniformsplit/sharedterms/writer.rs#L76`) · M57139, M57140

<a id="pcodecs87-pc87_57141"></a>
## Pc87 57141

Find metadata slot by number, require increasing term then increasing field, accumulate statistics and states on one line.

One linear lookup per single-term callback. Copies last term to each participating field.

**Compared paths** · uniformsplit/sharedterms/writer.rs:154–201 vs 164–179 and STUniformSplitTermsWriter.java:225–240

**Commits** · `bff714c77`, `83d4d9810`

- writer.rs L154 (`crates/lucene-codecs/src/uniformsplit/sharedterms/writer.rs#L154`) · M57141

<a id="pcodecs87-pc87_57142"></a>
## Pc87 57142

Finalize merge doc counts via per-field bitset cardinality before normal finish.

One ordered-map lookup and potential full bitset pass per field.

**Compared paths** · uniformsplit/sharedterms/writer.rs:206–216 vs STUniformSplitTermsWriter.java:327–349

**Commits** · `bff714c77`, `83d4d9810`

- writer.rs L206 (`crates/lucene-codecs/src/uniformsplit/sharedterms/writer.rs#L206`) · M57142

<a id="pcodecs87-pc87_57143"></a>
## Pc87 57143

Compute distinguishing prefix, clone term, transfer state vector to pending block and apply split policy.

State ownership avoids copying elements but next line starts with empty capacity.

**Compared paths** · uniformsplit/sharedterms/writer.rs:220–237 vs STBlockWriter.java:70–85

**Commits** · `bff714c77`, `83d4d9810`

- writer.rs L220 (`crates/lucene-codecs/src/uniformsplit/sharedterms/writer.rs#L220`) · M57143

<a id="pcodecs87-pc87_57144"></a>
## Pc87 57144

Flush pending line and tail, serialize populated fields only, omit dictionary when empty, seal both outputs.

Buffered metadata and full segment files coexist.

**Compared paths** · uniformsplit/sharedterms/writer.rs:245–278 vs 147–158 and STUniformSplitTermsWriter.java:255–275

**Commits** · `bff714c77`, `83d4d9810`

- writer.rs L245 (`crates/lucene-codecs/src/uniformsplit/sharedterms/writer.rs#L245`) · M57144

<a id="pcodecs87-pc87_57118"></a>
## Pc87 57118

Build ten-doc mixed docs and frequency fields with overlapping x,y,z and disjoint w. Count distinct docs with an ordered set and own returned UTF8 strings.

Small sorted fixture exercises shared lines without sparse high field numbers.

**Compared paths** · uniformsplit/sharedterms/tests.rs:25–100 vs STBlockReader.java:50–170

**Commits** · `bff714c77`

- tests.rs L25 (`crates/lucene-codecs/src/uniformsplit/sharedterms/tests.rs#L25`) · M57118, M57119, M57120, M57121, M57122, M57123, M57124, M57125

<a id="pcodecs87-pc87_57126"></a>
## Pc87 57126

Compare per-field walks, miss on another field, restore cached state and advance, inspect statistics and postings.

Checks positioning across collisions.

**Compared paths** · uniformsplit/sharedterms/tests.rs:103–182 vs STBlockReader.java:50–170

**Commits** · `bff714c77`

- tests.rs L103 (`crates/lucene-codecs/src/uniformsplit/sharedterms/tests.rs#L103`) · M57126

<a id="pcodecs87-pc87_57127"></a>
## Pc87 57127

Compile normal range w through z, filter lines and exclude start w on c. Reject seeking.

Separates DFA acceptance from field membership.

**Compared paths** · uniformsplit/sharedterms/tests.rs:184–222 vs STIntersectBlockReader.java:45–85

**Commits** · `bff714c77`

- tests.rs L184 (`crates/lucene-codecs/src/uniformsplit/sharedterms/tests.rs#L184`) · M57127, M57128

<a id="pcodecs87-pc87_57129"></a>
## Pc87 57129

Walk union, check participating states and final postings, reject seeks.

Sequential merge contract.

**Compared paths** · uniformsplit/sharedterms/tests.rs:224–265 vs STMergingBlockReader.java:45–90

**Commits** · `bff714c77`

- tests.rs L224 (`crates/lucene-codecs/src/uniformsplit/sharedterms/tests.rs#L224`) · M57129

<a id="pcodecs87-pc87_57130"></a>
## Pc87 57130

Check empty metadata and dictionary, unknown field, unsorted or repeated entries and invalid settings.

Input validation distinct from empty byte strings.

**Compared paths** · uniformsplit/sharedterms/tests.rs:267–314 vs STUniformSplitTermsWriter.java:147–190

**Commits** · `bff714c77`

- tests.rs L267 (`crates/lucene-codecs/src/uniformsplit/sharedterms/tests.rs#L267`) · M57130, M57131

<a id="pcodecs87-pc87_57132"></a>
## Pc87 57132

Feed states directly and require term order then increasing field numbers.

Covers bad ordering before block emission.

**Compared paths** · uniformsplit/sharedterms/tests.rs:316–339 vs STUniformSplitTermsWriter.java:225–240

**Commits** · `bff714c77`

- tests.rs L316 (`crates/lucene-codecs/src/uniformsplit/sharedterms/tests.rs#L316`) · M57132, M57133

<a id="pcodecs87-pc87_57134"></a>
## Pc87 57134

Combine extreme block pointers and max z then reject inconsistent dictionary offsets.

Checks common dictionary invariant.

**Compared paths** · uniformsplit/sharedterms/tests.rs:341–366 vs UnionFieldMetadataBuilder.java:40–70

**Commits** · `bff714c77`

- tests.rs L341 (`crates/lucene-codecs/src/uniformsplit/sharedterms/tests.rs#L341`) · M57134

<a id="pcodecs87-pc87_57135"></a>
## Pc87 57135

Exercise singleton negative encoding, multiple IDs, first and middle gaps, absent and unknown fields and truncation.

Targets state selection without a full disk walk.

**Compared paths** · uniformsplit/sharedterms/tests.rs:368–436 vs STBlockLine.java:75–180

**Commits** · `bff714c77`

- tests.rs L368 (`crates/lucene-codecs/src/uniformsplit/sharedterms/tests.rs#L368`) · M57135, M57136

<a id="pcodecs87-pc87_57145"></a>
## Pc87 57145

Initialize empty metadata, reject negative file pointers and reset block bases.

Constant state across terms in a block.

**Compared paths** · uniformsplit/term_state.rs:31–68 vs DeltaBaseTermStateSerializer.java:65–100

**Commits** · `154b220e1`

- term_state.rs L31 (`crates/lucene-codecs/src/uniformsplit/term_state.rs#L31`) · M57145, M57146, M57147

<a id="pcodecs87-pc87_57148"></a>
## Pc87 57148

Emit df, optional frequency excess, singleton or doc delta, option-dependent position and pay offsets and final marker.

Byte layout depends on exact option boundaries.

**Compared paths** · uniformsplit/term_state.rs:69–118 vs DeltaBaseTermStateSerializer.java:101–150

**Commits** · `154b220e1`

- term_state.rs L69 (`crates/lucene-codecs/src/uniformsplit/term_state.rs#L69`) · M57148

<a id="pcodecs87-pc87_57149"></a>
## Pc87 57149

Reconstruct singleton at df one and last position pointer above block size with matching option gates.

No postings expansion.

**Compared paths** · uniformsplit/term_state.rs:119–159 vs DeltaBaseTermStateSerializer.java:130–190

**Commits** · `154b220e1`

- term_state.rs L119 (`crates/lucene-codecs/src/uniformsplit/term_state.rs#L119`) · M57149

<a id="pcodecs87-pc87_57150"></a>
## Pc87 57150

Check missing companion and typed EOF, postings and write errors plus fallback format context.

Diagnostic adapter only.

**Compared paths** · uniformsplit/tests/dictionary_adapter.rs:7 vs PostingsFormat.java:93–102

**Commits** · `8d85cb797`

- dictionary_adapter.rs L7 (`crates/lucene-codecs/src/uniformsplit/tests/dictionary_adapter.rs#L7`) · M57150

<a id="pcodecs87-pc87_57151"></a>
## Pc87 57151

Pair XOR with checksum and provide unconditional failures and format construction.

Exercise codec callbacks.

**Compared paths** · uniformsplit/tests.rs:33–72 vs UniformSplitTermsWriter.java:100–165

**Commits** · `154b220e1`

- tests.rs L33 (`crates/lucene-codecs/src/uniformsplit/tests.rs#L33`) · M57151, M57152, M57153, M57154, M57155

<a id="pcodecs87-pc87_57156"></a>
## Pc87 57156

Build docs and frequency inputs, omit absent fields and reopen via matching suffix and segment ID.

Fixture retains full arrays.

**Compared paths** · uniformsplit/tests.rs:73–160 vs UniformSplitTermsWriter.java:100–165

**Commits** · `154b220e1`

- tests.rs L73 (`crates/lucene-codecs/src/uniformsplit/tests.rs#L73`) · M57156, M57157, M57158, M57159

<a id="pcodecs87-pc87_57160"></a>
## Pc87 57160

Generate large and prefix series including empty term and probes for hits and misses.

Bounded deterministic coverage.

**Compared paths** · uniformsplit/tests.rs:161–211 vs BlockReader.java:110–180

**Commits** · `154b220e1`

- tests.rs L161 (`crates/lucene-codecs/src/uniformsplit/tests.rs#L161`) · M57160, M57161

<a id="pcodecs87-pc87_57162"></a>
## Pc87 57162

Compare metadata, FST, walks and postings, ceiling against partition, state every seventeenth, reverse and reused seeks, DFA vs filtered exclusive suffix.

Independent expected order mitigates symmetric codec mistakes.

**Compared paths** · uniformsplit/tests.rs:213–371 vs BlockReader.java:110–250

**Commits** · `154b220e1`

- tests.rs L213 (`crates/lucene-codecs/src/uniformsplit/tests.rs#L213`) · M57162

<a id="pcodecs87-pc87_57163"></a>
## Pc87 57163

Compile patterns and run default, 8/2, 3/0, 990/10 and XOR 16/3 cases including singleton and empty bytes. Check postings and reject unsupported automata and seeks.

Small sample within large block configurations.

**Compared paths** · uniformsplit/tests.rs:373–446 vs IntersectBlockReader.java:85–155

**Commits** · `154b220e1`

- tests.rs L373 (`crates/lucene-codecs/src/uniformsplit/tests.rs#L373`) · M57163, M57164, M57165

<a id="pcodecs87-pc87_57166"></a>
## Pc87 57166

Check parameter and encoder pairing, 2/1 prefix-dependent split refusal, 3/2 tail refusal, missing field and injected error.

Failure coverage limited by first failed callback.

**Compared paths** · uniformsplit/tests.rs:448–522 vs BlockWriter.java:95–175

**Commits** · `154b220e1`

- tests.rs L448 (`crates/lucene-codecs/src/uniformsplit/tests.rs#L448`) · M57166, M57167

<a id="pcodecs87-pc87_57168"></a>
## Pc87 57168

Reseal altered metadata and vary field count, doc totals, offsets, version and decoder behavior.

Recomputed footer isolates structural checks.

**Compared paths** · uniformsplit/tests.rs:524–653 vs UniformSplitTermsReader.java:100–200

**Commits** · `154b220e1`

- tests.rs L524 (`crates/lucene-codecs/src/uniformsplit/tests.rs#L524`) · M57168, M57169, M57170

<a id="pcodecs87-pc87_57171"></a>
## Pc87 57171

Locate first block then corrupt count, middle and state pointers and force missing block.

Targets deferred validation.

**Compared paths** · uniformsplit/tests.rs:655–760 vs BlockReader.java:110–250

**Commits** · `154b220e1`

- tests.rs L655 (`crates/lucene-codecs/src/uniformsplit/tests.rs#L655`) · M57171, M57172

<a id="pcodecs87-pc87_57173"></a>
## Pc87 57173

Replace dictionary with first-block target and intersect k1[5-9]0.

Successful empty walk bypasses assertion.

**Compared paths** · uniformsplit/tests.rs:762–797 vs IntersectBlockReader.java:85–155

**Commits** · `154b220e1`

- tests.rs L762 (`crates/lucene-codecs/src/uniformsplit/tests.rs#L762`) · M57173

<a id="pcodecs87-pc87_57174"></a>
## Pc87 57174

Check prefix and empty seeds, invalid lines, header and length bounds.

Local corruption cases.

**Compared paths** · uniformsplit/tests.rs:799–856 vs BlockLine.java:50–110

**Commits** · `154b220e1`

- tests.rs L799 (`crates/lucene-codecs/src/uniformsplit/tests.rs#L799`) · M57174

<a id="pcodecs87-pc87_57175"></a>
## Pc87 57175

Roundtrip position and payload states at df three and totals 400 and nine plus reset.

Covers both sides of final marker gate.

**Compared paths** · uniformsplit/tests.rs:858–904 vs DeltaBaseTermStateSerializer.java:101–190

**Commits** · `154b220e1`

- tests.rs L858 (`crates/lucene-codecs/src/uniformsplit/tests.rs#L858`) · M57175

<a id="pcodecs87-pc87_57176"></a>
## Pc87 57176

Abstract line-state encoding and block pointer updates behind generic sink for ordinary and shared writers.

Static dispatch permits distinct state layouts without duplicating split algorithm.

**Compared paths** · uniformsplit/writer.rs:56–64 vs BlockWriter.java:195–280

**Commits** · `154b220e1`

- writer.rs L56 (`crates/lucene-codecs/src/uniformsplit/writer.rs#L56`) · M57176, M57177

