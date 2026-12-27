# Ordinal outputs, reader and frames

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs16-pc16_ords_length"></a>
## Pc16 ords length

Reject negative sizes. Cast to unsigned before shifting header counts or pointer deltas then restore signed representation.

Call sites shift fixed counts within the word width.

**Compared paths** · blocktreeords/mod.rs:378–390 ↔ OrdsSegmentTermsEnumFrame.java:171–190,374–376

**Commits** · `7728f15c3`

- mod.rs L378 (`crates/lucene-codecs/src/blocktreeords/mod.rs#L378`) · M51457, M51458, M51459

<a id="pcodecs16-pc16_ords_load"></a>
## Pc16 ords load

Seek to block, unpack count and last floor flag then suffix length and leaf flag. Copy suffix, stats and metadata into reusable buffers. Capture next pointer.

Explicit empty block rejection where Java asserts. Length checked against remaining input before copying.

**Compared paths** · blocktreeords/mod.rs:393–448 ↔ OrdsSegmentTermsEnumFrame.java:157–230

**Commits** · `7728f15c3`

- mod.rs L393 (`crates/lucene-codecs/src/blocktreeords/mod.rs#L393`) · M51460, M51461

<a id="pcodecs16-pc16_ords_value"></a>
## Pc16 ords value

Represent output as bytes and two inclusive bounds, last ordinal recovered by subtracting stored end from signed maximum. Empty bytes and zero bounds denote no output.

Value equality substitutes for Java canonical object identity.

**Compared paths** · blocktreeords/outputs.rs:35–58 ↔ FSTOrdsOutputs.java:33–57,196–215

**Commits** · `7728f15c3`

- outputs.rs L35 (`crates/lucene-codecs/src/blocktreeords/outputs.rs#L35`) · M51462, M51463, M51464

<a id="pcodecs16-pc16_ords_range"></a>
## Pc16 ords range

Common output combines shared leading bytes and minimum components, thus uniting ordinal ranges. Subtract removes prefix and differences both bounds.

Assumes valid prefix relation as Java asserts. Rust materializes vectors where Java retains byte views.

**Compared paths** · blocktreeords/outputs.rs:61–86 ↔ FSTOrdsOutputs.java:61–129

**Commits** · `7728f15c3`

- outputs.rs L61 (`crates/lucene-codecs/src/blocktreeords/outputs.rs#L61`) · M51465, M51466

<a id="pcodecs16-pc16_ords_append"></a>
## Pc16 ords append

Owned add clones prefix then delegates to mutable update. In place case appends bytes and adds both ordinals. Identity handled separately.

In place use permits buffer reuse. No byte savings assumed for standalone add.

**Compared paths** · blocktreeords/outputs.rs:88–102 ↔ FSTOrdsOutputs.java:132–151

**Commits** · `7728f15c3`

- outputs.rs L88 (`crates/lucene-codecs/src/blocktreeords/outputs.rs#L88`) · M51467, M51468

<a id="pcodecs16-pc16_ords_wire"></a>
## Pc16 ords wire

Write length, frame bytes and two variable longs. Reverse reader restores logical byte order. Skip bypasses frame bytes but consumes ordinal pair.

Read rejects negative length. Skipping relies on subsequent read for range errors.

**Compared paths** · blocktreeords/outputs.rs:104–129 ↔ FSTOrdsOutputs.java:155–193

**Commits** · `7728f15c3`, `ad013329d`

- outputs.rs L104 (`crates/lucene-codecs/src/blocktreeords/outputs.rs#L104`) · M51469, M51470, M51471

<a id="pcodecs16-pc16_ords_format"></a>
## Pc16 ords format

Display reports field count and named delegate or term, posting, position and document counts. Debug lists field, term count and root pointer.

Rust diagnostic formatting only. Delegate rendered as fixed codec name.

**Compared paths** · blocktreeords/reader.rs:51–57,257–274 ↔ OrdsBlockTreeTermsReader.java:242–249 OrdsFieldReader.java:183–193

**Commits** · `7728f15c3`

- reader.rs L51 (`crates/lucene-codecs/src/blocktreeords/reader.rs#L51`) · M51472, M51480, M51481

<a id="pcodecs16-pc16_ords_directory"></a>
## Pc16 ords directory

Length-prefixed owned bytes and directory pointer from eight bytes before footer. Check length and offset bounds before slicing.

Additional upper bound on directory offset.

**Compared paths** · blocktreeords/reader.rs:61–84 ↔ OrdsBlockTreeTermsReader.java:188–207

**Commits** · `7728f15c3`

- reader.rs L61 (`crates/lucene-codecs/src/blocktreeords/reader.rs#L61`) · M51473, M51474

<a id="pcodecs16-pc16_ords_open"></a>
## Pc16 ords open

Validate paired headers, full index checksum, delegate header and block size. Check terms footer structure, parse summaries, derive root pointer, load per-field FST and reject duplicate names.

Field number resolution uses FieldInfos. Missing root output rejected explicitly. Terms file shared across field readers.

**Compared paths** · blocktreeords/reader.rs:98–222 ↔ OrdsBlockTreeTermsReader.java:59–186 OrdsFieldReader.java:58–104

**Commits** · `7728f15c3`

- reader.rs L98 (`crates/lucene-codecs/src/blocktreeords/reader.rs#L98`) · M51475

<a id="pcodecs16-pc16_ords_lookup"></a>
## Pc16 ords lookup

Both ordered maps implement lookup by field name, iteration over keys and direct size.

Map traversal follows each runtime string ordering.

**Compared paths** · blocktreeords/reader.rs:225–237 ↔ OrdsBlockTreeTermsReader.java:218–232

**Commits** · `7728f15c3`

- reader.rs L225 (`crates/lucene-codecs/src/blocktreeords/reader.rs#L225`) · M51476, M51477, M51478

<a id="pcodecs16-pc16_ords_integrity"></a>
## Pc16 ords integrity

Explicit integrity validates entire terms file. The index file was verified during open.

Java also invokes delegate integrity. Rust documents postings checks as caller responsibility.

**Compared paths** · blocktreeords/reader.rs:244–252 ↔ OrdsBlockTreeTermsReader.java:234–240

**Commits** · `7728f15c3`

- reader.rs L244 (`crates/lucene-codecs/src/blocktreeords/reader.rs#L244`) · M51479

<a id="pcodecs16-pc16_ords_stats"></a>
## Pc16 ords stats

Borrow field info and stored min and max bytes. Return stored term count, total frequency, posting count and document count.

Java fallback for absent extrema concerns older files. Current reader requires both.

**Compared paths** · blocktreeords/reader.rs:279–311 ↔ OrdsFieldReader.java:58–76,108–125,155–172

**Commits** · `7728f15c3`

- reader.rs L279 (`crates/lucene-codecs/src/blocktreeords/reader.rs#L279`) · M51482, M51483, M51484, M51485, M51486, M51487, M51488

<a id="pcodecs16-pc16_ords_options"></a>
## Pc16 ords options

Exclude NONE and DOCS for frequencies. Position and offset checks use explicit subsumption. Payload capability comes from field metadata.

Custom frequencies subsume frequencies without implying positions.

**Compared paths** · blocktreeords/reader.rs:314–334 ↔ OrdsFieldReader.java:128–147 IndexOptions.java:61–72

**Commits** · `7728f15c3`

- reader.rs L314 (`crates/lucene-codecs/src/blocktreeords/reader.rs#L314`) · M51489, M51490, M51491, M51492

<a id="pcodecs16-pc16_ords_root"></a>
## Pc16 ords root

Expose root output, decoded block pointer and index start pointer directly.

Borrowed root code uses directory values rather than a fresh traversal.

**Compared paths** · blocktreeords/reader.rs:337–349 ↔ OrdsFieldReader.java:35–46,68–91

**Commits** · `7728f15c3`

- reader.rs L337 (`crates/lucene-codecs/src/blocktreeords/reader.rs#L337`) · M51493, M51494, M51495

<a id="pcodecs16-pc16_ords_iterator"></a>
## Pc16 ords iterator

Iterator starts with fresh enum. Intersection requires NORMAL and passes runnable, transition accessor, common suffix and optional start to specialized walker.

Rust rejects missing automaton interfaces explicitly.

**Compared paths** · blocktreeords/reader.rs:352–385 ↔ OrdsFieldReader.java:150–152,175–180

**Commits** · `7728f15c3`, `360f4e3ba`

- reader.rs L352 (`crates/lucene-codecs/src/blocktreeords/reader.rs#L352`) · M51496, M51497

<a id="pcodecs16-pc16_ords_postings"></a>
## Pc16 ords postings

Pulsed singletons derive both doc and frequency from metadata. Otherwise dispatch with field options, payload flag and consumer flags.

Direct API returns owned docs and frequencies. Java delegates to reusable postings enum.

**Compared paths** · blocktreeords/reader.rs:393–412 ↔ OrdsSegmentTermsEnum.java:1032–1041 Lucene104PostingsReader.java:256–282,640–650

**Commits** · `7728f15c3`

- reader.rs L393 (`crates/lucene-codecs/src/blocktreeords/reader.rs#L393`) · M51498

<a id="pcodecs16-pc16_ords_state"></a>
## Pc16 ords state

Construct frame with supplied ordinal and blank state. Start total frequency at minus one and use empty postings metadata until first absolute decode.

Java requests delegate state and initializes byte arrays up front. Rust starts with empty vectors.

**Compared paths** · blocktreeords/segment_enum.rs:46–54,198–203 ↔ OrdsSegmentTermsEnumFrame.java:105–110

**Commits** · `7728f15c3`

- segment_enum.rs L46 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L46`) · M51499, M51508

<a id="pcodecs16-pc16_ords_buffer"></a>
## Pc16 ords buffer

Logical length independent of allocated bytes preserves trailing data for seeks. Grow before writes. Fill replaces suffix starting after prefix.

Out of allocation byte lookup defaults to zero where Java depends on prior growth.

**Compared paths** · blocktreeords/segment_enum.rs:66–109 ↔ BytesRefBuilder.java:39–62,102–116,155–160 OrdsSegmentTermsEnumFrame.java:810–815

**Commits** · `7728f15c3`

- segment_enum.rs L66 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L66`) · M51500, M51501, M51502, M51503, M51504, M51505, M51506

<a id="pcodecs16-pc16_ords_metadata"></a>
## Pc16 ords metadata

Leaf limits metadata by next entry, nonleaf uses term count. Decode df then optionally total frequency delta and postings to requested ordinal. First record absolute, later records relative.

Recreates a slice cursor at saved byte position per term. Statistics and postings advance together.

**Compared paths** · blocktreeords/segment_enum.rs:115–151,227–233,406–418 ↔ OrdsSegmentTermsEnumFrame.java:133–135,490–532

**Commits** · `7728f15c3`

- segment_enum.rs L115 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L115`) · M51507, M51511, M51522

<a id="pcodecs16-pc16_ords_floorhead"></a>
## Pc16 ords floorhead

Copy floor bytes following output code then parse follower count, unsigned next label and starting ordinal relative to original.

Reuses frame allocation.

**Compared paths** · blocktreeords/segment_enum.rs:207–224 ↔ OrdsSegmentTermsEnumFrame.java:112–122

**Commits** · `7728f15c3`

- segment_enum.rs L207 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L207`) · M51509, M51510

<a id="pcodecs16-pc16_ords_block"></a>
## Pc16 ords block

Load only for next entry minus one. Reset three byte positions and block-local counts. Rewind restores original pointer, ordinal and flags then replays floor header.

Same forced reload as Java ords implementation.

**Compared paths** · blocktreeords/segment_enum.rs:236–271 ↔ OrdsSegmentTermsEnumFrame.java:157–249

**Commits** · `7728f15c3`

- segment_enum.rs L236 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L236`) · M51512, M51513

<a id="pcodecs16-pc16_ords_advance"></a>
## Pc16 ords advance

Check remaining suffix bytes, copy into term, update existence. Leaf increments ordinal. Mixed block terms advance one, child pointer entries advance by subtree count and store backward pointer.

Entry guard returns errors instead of relying on assertions.

**Compared paths** · blocktreeords/segment_enum.rs:276–341 ↔ OrdsSegmentTermsEnumFrame.java:287–339

**Commits** · `7728f15c3`

- segment_enum.rs L276 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L276`) · M51514, M51515, M51516, M51517, M51518

<a id="pcodecs16-pc16_ords_floorscan"></a>
## Pc16 ords floorscan

Unify label and ordinal scans with predicates. Track relative file pointer, term flag, cumulative ordinals and last block sentinels. Invalidate loaded block only if pointer changes.

Label lookup ignores targets no longer than prefix. Both scans include equality at next boundary.

**Compared paths** · blocktreeords/segment_enum.rs:348–403 ↔ OrdsSegmentTermsEnumFrame.java:344–488

**Commits** · `7728f15c3`

- segment_enum.rs L348 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L348`) · M51519, M51520, M51521

<a id="pcodecs16-pc16_ords_skipchild"></a>
## Pc16 ords skipchild

Reuse matching last child. Otherwise scan parent codes, skip suffixes, advance by child counts or one real term, and stop on matching delta.

Parent exhaustion returns error.

**Compared paths** · blocktreeords/segment_enum.rs:423–454 ↔ OrdsSegmentTermsEnumFrame.java:548–582

**Commits** · `7728f15c3`

- segment_enum.rs L423 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L423`) · M51523

<a id="pcodecs16-pc16_ords_leafseek"></a>
## Pc16 ords leafseek

Unsigned byte comparison after shared prefix. Linear leaf scan increments ordinal, copies matching or ceiling suffix, and fills final term on exact-only exhaustion.

Linear within leaf, no fixed-width optimization in either ords path.

**Compared paths** · blocktreeords/segment_enum.rs:457–509 ↔ OrdsSegmentTermsEnumFrame.java:595–686,810–815

**Commits** · `7728f15c3`

- segment_enum.rs L457 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L457`) · M51524, M51525, M51526

<a id="pcodecs16-pc16_ords_mixedseek"></a>
## Pc16 ords mixedseek

Track prior ordinal before consuming each child count. On greater child during ceiling return prior ordinal so caller descends. Equal and ordinary greater entries fill term directly.

Descent split across frame and outer enum unlike inline Java.

**Compared paths** · blocktreeords/segment_enum.rs:516–564 ↔ OrdsSegmentTermsEnumFrame.java:690–808

**Commits** · `7728f15c3`

- segment_enum.rs L516 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L516`) · M51527

<a id="pcodecs16-pc16_ords_newenum"></a>
## Pc16 ords newenum

Fresh unpositioned enum holds static frame, root FST arc, empty traversal stack and lazy input flag. Debug identifies field, current bytes and frame.

Rust debug exposes different details from Java string formatting.

**Compared paths** · blocktreeords/segment_enum.rs:589–615 ↔ OrdsSegmentTermsEnum.java:72–113,1139–1143

**Commits** · `7728f15c3`

- segment_enum.rs L589 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L589`) · M51528, M51529

<a id="pcodecs16-pc16_ords_frames"></a>
## Pc16 ords frames

None denotes static frame. Shared and mutable accessors select static or indexed frame. Push grows initialized frame slots up to current ordinal plus one.

Java overallocates and initializes spare frame objects. Rust grows vector capacity separately.

**Compared paths** · blocktreeords/segment_enum.rs:617–654 ↔ OrdsSegmentTermsEnum.java:121–135,151–177

**Commits** · `7728f15c3`

- segment_enum.rs L617 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L617`) · M51530, M51531, M51532, M51533, M51534, M51535

<a id="pcodecs16-pc16_ords_arcs"></a>
## Pc16 ords arcs

Grow arc vector through requested index. Newly introduced slots use first arc values. Java allocates empty arc holders.

Slot growth bounded by longest prefix traversed in one enum.

**Compared paths** · blocktreeords/segment_enum.rs:657–661 ↔ OrdsSegmentTermsEnum.java:136–148,1104–1119 FST.java:590–605

**Commits** · `7728f15c3`

- segment_enum.rs L657 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L657`) · M51536

