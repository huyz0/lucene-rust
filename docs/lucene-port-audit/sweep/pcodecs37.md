# Typed FST traversal, completion queues and edit distance fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs37-pc37_slots"></a>
## Pc37 slots

Expose slot, range and reverse start. Test flags and positive child addresses.

Direct range includes gaps.

**Compared paths** · fst_util.rs:143–162 vs FST.java:228–294,409–411

**Commits** · `379a21199`

- fst_util.rs L143 (`crates/lucene-codecs/src/fst_util.rs#L143`) · M53136, M53137, M53138, M53139, M53140

<a id="pcodecs37-pc37_owner"></a>
## Pc37 owner

Move compiler body and metadata, deep copy on explicit clone. Debug emits size instead of bytes.

Debug still prints empty output.

**Compared paths** · fst_util.rs:174–207 vs FST.java:419–453

**Commits** · `379a21199`

- fst_util.rs L174 (`crates/lucene-codecs/src/fst_util.rs#L174`) · M53141, M53142, M53143

<a id="pcodecs37-pc37_load"></a>
## Pc37 load

Check combined remainder or separate body before copying exact prefix. Return consumed offsets. Plain read ignores suffix.

Owned body even for resident input.

**Compared paths** · fst_util.rs:210–247,295–297 vs FST.java:419–503

**Commits** · `379a21199`, `ab8b69af9`

- fst_util.rs L210 (`crates/lucene-codecs/src/fst_util.rs#L210`) · M53144, M53145, M53146, M53147, M53149

<a id="pcodecs37-pc37_metadata"></a>
## Pc37 metadata

Reverse optional final bytes, read three width tags and root and length. Decode unsigned byte, little endian short or VInt.

Version floor differs.

**Compared paths** · fst_util.rs:251–292,335–341 vs FST.java:455–503,546–561

**Commits** · `379a21199`

- fst_util.rs L251 (`crates/lucene-codecs/src/fst_util.rs#L251`) · M53148, M53155

<a id="pcodecs37-pc37_save"></a>
## Pc37 save

Clone into compiled object for combined save then detach body for split form.

EX550 covers variable gap copies.

**Compared paths** · fst_util.rs:300–317 vs FST.java:524–526,1214–1246

**Commits** · `1dbed7c72`, `ab8b69af9`

- fst_util.rs L300 (`crates/lucene-codecs/src/fst_util.rs#L300`) · M53150, M53151

<a id="pcodecs37-pc37_views"></a>
## Pc37 views

Borrow empty output and reverse reader. Synthetic root is last and final exactly when empty accepted, with payload flag only for nonidentity.

Root construction clones final value.

**Compared paths** · fst_util.rs:320–363 vs FST.java:590–613

**Commits** · `379a21199`

- fst_util.rs L320 (`crates/lucene-codecs/src/fst_util.rs#L320`) · M53152, M53153, M53154, M53156

<a id="pcodecs37-pc37_header"></a>
## Pc37 header

Set fixed stride, range and initial minus one indices, skip rounded bitmap and read base where implicit. List retains address.

Expansion checks first flag only.

**Compared paths** · fst_util.rs:365–380,466–516 vs FST.java:718–759

**Commits** · `379a21199`

- fst_util.rs L365 (`crates/lucene-codecs/src/fst_util.rs#L365`) · M53157, M53158, M53159, M53162, M53163, M53164

<a id="pcodecs37-pc37_last"></a>
## Pc37 last

Terminal maps to END. List skips payloads then backs up one byte. Packed and continuous index last slot, direct counts set bits.

List cost follows fanout.

**Compared paths** · fst_util.rs:385–440,675–693 vs FST.java:617–679,886–898

**Commits** · `379a21199`

- fst_util.rs L385 (`crates/lucene-codecs/src/fst_util.rs#L385`) · M53160, M53173, M53174

<a id="pcodecs37-pc37_virtual"></a>
## Pc37 virtual

Expose prefix before real children and preserve child address for next. Explicit END requires final follow.

Synthetic first carries final bit differently from explicit END.

**Compared paths** · fst_util.rs:443–464,519–533,782–796 vs FST.java:693–716,765–778,988–1010

**Commits** · `379a21199`

- fst_util.rs L443 (`crates/lucene-codecs/src/fst_util.rs#L443`) · M53161, M53165, M53177

<a id="pcodecs37-pc37_peek"></a>
## Pc37 peek

After END parse first label, packed skips flags, direct finds next bit, continuous adds one, list uses next address.

No output decode.

**Compared paths** · fst_util.rs:538–576 vs FST.java:780–829

**Commits** · `379a21199`

- fst_util.rs L538 (`crates/lucene-codecs/src/fst_util.rs#L538`) · M53166

<a id="pcodecs37-pc37_indexed"></a>
## Pc37 indexed

Subtract physical slot times stride. Continuous aliases indexed read. Direct ranks preceding bits and keeps both positions.

Assumes present label.

**Compared paths** · fst_util.rs:581–630 vs FST.java:832–882

**Commits** · `379a21199`

- fst_util.rs L581 (`crates/lucene-codecs/src/fst_util.rs#L581`) · M53167, M53168, M53169, M53170

<a id="pcodecs37-pc37_select"></a>
## Pc37 select

Popcount and select rank by clearing earlier bits. blocktreeords/segment_enum.rs:1188–1233 uses one select after binary search versus Java sequential direct scan.

BYTE1 bounds bitmap to 32 bytes. Confirmed by conjunction.

**Compared paths** · fst_util.rs:633–672 vs OrdsSegmentTermsEnum.java:1206,1255–1285

**Commits** · `7728f15c3`

- fst_util.rs L633 (`crates/lucene-codecs/src/fst_util.rs#L633`) · M53171, M53172

<a id="pcodecs37-pc37_decode"></a>
## Pc37 decode

Reuse sequential physical rank, infer or read label, decode both payloads. Stop gives sentinel, adjacent crosses remaining slots or list, else read VLong.

No topology validation.

**Compared paths** · fst_util.rs:700–779,905–922 vs FST.java:901–985,1122–1145

**Commits** · `379a21199`

- fst_util.rs L700 (`crates/lucene-codecs/src/fst_util.rs#L700`) · M53175, M53176, M53179

<a id="pcodecs37-pc37_lookup"></a>
## Pc37 lookup

Check END and leaves, widen offsets before bitmap or continuous lookup, bisect packed labels, stop list at larger label.

Relative offset avoids EX690.

**Compared paths** · fst_util.rs:802–903 vs FST.java:1010–1120

**Commits** · `379a21199`

- fst_util.rs L802 (`crates/lucene-codecs/src/fst_util.rs#L802`) · M53178

<a id="pcodecs37-pc37_rank"></a>
## Pc37 rank

Offset for membership. Count full or prefix via borrowed slice then mask low remaining bits.

Same rank as Java word reads.

**Compared paths** · fst_util.rs:926–963 vs BitTableUtil.java:38–90

**Commits** · `379a21199`, `e9eaa96de`

- fst_util.rs L926 (`crates/lucene-codecs/src/fst_util.rs#L926`) · M53180, M53181, M53182

<a id="pcodecs37-pc37_neighbor"></a>
## Pc37 neighbor

Exclusive successor handles minus one and byte boundary. Predecessor masks below label and skips back two after consuming one byte.

Gap length governs scans.

**Compared paths** · fst_util.rs:972–1038 vs BitTableUtil.java:107–156

**Commits** · `379a21199`

- fst_util.rs L972 (`crates/lucene-codecs/src/fst_util.rs#L972`) · M53183, M53184

<a id="pcodecs37-pc37_get"></a>
## Pc37 get

Fold outputs in place and add final only on acceptance. Byte wrapper widens first.

Append capable algebras avoid repeated concatenation.

**Compared paths** · fst_util.rs:1044–1064 vs Util.java:47–96

**Commits** · `379a21199`, `130521083`

- fst_util.rs L1044 (`crates/lucene-codecs/src/fst_util.rs#L1044`) · M53185, M53186

<a id="pcodecs37-pc37_order"></a>
## Pc37 order

Break output ties by input. Custom comparator and mutable partial hook support boosted completion.

Comparator equality controls uniqueness.

**Compared paths** · fst_util.rs:1141–1178 vs Util.java:152–207,417–419

**Commits** · `379a21199`, `8d74c6d14`, `130521083`

- fst_util.rs L1141 (`crates/lucene-codecs/src/fst_util.rs#L1141`) · M53187, M53188, M53189

<a id="pcodecs37-pc37_enqueue"></a>
## Pc37 enqueue

Check skipped label and worst before adding outputs. Copy extended input, clear queued arc output, filter, bisect and insert unique path, evict worst.

Middle insert depends on queue size.

**Compared paths** · fst_util.rs:1183–1229 vs Util.java:209–252

**Commits** · `130521083`, `41cb95545`

- fst_util.rs L1183 (`crates/lucene-codecs/src/fst_util.rs#L1183`) · M53190

<a id="pcodecs37-pc37_start"></a>
## Pc37 start

Default zero boost, absent context and unknown payload. Scan children including optional synthetic END.

Empty filter applies only to start.

**Compared paths** · fst_util.rs:1232–1277 vs Util.java:254–291

**Commits** · `379a21199`, `8d74c6d14`

- fst_util.rs L1232 (`crates/lucene-codecs/src/fst_util.rs#L1232`) · M53191, M53192

<a id="pcodecs37-pc37_best"></a>
## Pc37 best

Pop best, recheck partial, follow first zero edge and queue alternatives. Drop queue on final equal-depth slot. Count greedy rejections for completeness. Wrapper sets depth to N.

Queued END handled separately. Missing zero returns error.

**Compared paths** · fst_util.rs:1282–1386 vs Util.java:294–410,456–470

**Commits** · `379a21199`, `130521083`

- fst_util.rs L1282 (`crates/lucene-codecs/src/fst_util.rs#L1282`) · M53193, M53194

<a id="pcodecs37-pc37_ceiling"></a>
## Pc37 ceiling

Direct finds exact or next present, continuous offsets, packed bisects from current index using insertion slot on miss. Otherwise scan.

Synthetic END first forces scan.

**Compared paths** · fst_util.rs:1392–1482 vs Util.java:819–925

**Commits** · `379a21199`

- fst_util.rs L1392 (`crates/lucene-codecs/src/fst_util.rs#L1392`) · M53195, M53196

<a id="pcodecs37-pc37_graph"></a>
## Pc37 graph

Visit addresses by level, mark expanded nodes, final transitions and adjacent targets. Print ordinary ASCII except quote and backslash, else hex.

Full string in Rust versus incremental writer.

**Compared paths** · fst_util.rs:1488–1633 vs Util.java:500–725

**Commits** · `379a21199`

- fst_util.rs L1488 (`crates/lucene-codecs/src/fst_util.rs#L1488`) · M53197, M53198, M53199

<a id="pcodecs37-pc37_unicode"></a>
## Pc37 unicode

Encode units or scalars. Raw adapter combines valid pairs and preserves unpaired surrogates numerically.

Only raw slice represents malformed units.

**Compared paths** · fst_util.rs:1636–1668 vs Util.java:728–775

**Commits** · `379a21199`

- fst_util.rs L1636 (`crates/lucene-codecs/src/fst_util.rs#L1636`) · M53200, M53201, M53202

<a id="pcodecs37-pc37_bytes"></a>
## Pc37 bytes

Widen unsigned or narrow low byte. Java asserts signed byte minimum through 255.

Rust accepts broader values.

**Compared paths** · fst_util.rs:1671–1679 vs Util.java:777–798

**Commits** · `379a21199`

- fst_util.rs L1671 (`crates/lucene-codecs/src/fst_util.rs#L1671`) · M53203, M53204

<a id="pcodecs37-pc37_weighted"></a>
## Pc37 weighted

Check hit, missing and prefix rejection, b c ab cost order, completeness and graph sink.

Six keys with distinct costs.

**Compared paths** · fst_util.rs:1687–1724 vs Util.java:47–96,456–470

**Commits** · `379a21199`

- fst_util.rs L1687 (`crates/lucene-codecs/src/fst_util.rs#L1687`) · M53205, M53206

<a id="pcodecs37-pc37_format"></a>
## Pc37 format

Check supplementary pair, lone surrogate, minus one conversion, invalid header, one key roundtrip and truncation.

Modern writer.

**Compared paths** · fst_util.rs:1727–1755 vs Util.java:718–798 and FST.java:455–503

**Commits** · `379a21199`

- fst_util.rs L1727 (`crates/lucene-codecs/src/fst_util.rs#L1727`) · M53207, M53208

<a id="pcodecs37-pc37_editbasic"></a>
## Pc37 editbasic

Identity including empty, substitution under both modes and leading or trailing insertion and deletion.

ASCII distance only.

**Compared paths** · fuzzy/tests.rs:5–26 vs FuzzyQuery.java:27–57,82–109

**Commits** · `776c0d23d`

- tests.rs L5 (`crates/lucene-codecs/src/fuzzy/tests.rs#L5`) · M53209, M53210, M53211, M53212

<a id="pcodecs37-pc37_editswap"></a>
## Pc37 editswap

Adjacent swap costs one or two by flag, disjoint swaps two, kitten to sitting three.

Three exceeds Java query budget. No overlapping swap example.

**Compared paths** · fuzzy/tests.rs:33–47 vs FuzzyQuery.java:27–57,82–109

**Commits** · `776c0d23d`

- tests.rs L33 (`crates/lucene-codecs/src/fuzzy/tests.rs#L33`) · M53213, M53214, M53215

