# Postings cursors, position skips, consumers and competitive impacts

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs61-pc61_55039"></a>
## Pc61 55039

Enable position tracking before movement and expose indexed frequency capability independently of requested flags.

Rust debug assertion versus Java construction flags.

**Compared paths** · postings.rs:4763–4773 vs Lucene104PostingsReader.java:411–428

**Commits** · `4e24fe93c`, `7aa95ff72`, `7867edc49`, `a3e670e82`

- postings.rs L4763 (`crates/lucene-codecs/src/postings.rs#L4763`) · M55039, M55040

<a id="pcodecs61-pc61_55042"></a>
## Pc61 55042

Expose level zero bytes until requested or reuse decoded pairs. Decode failure clears list. Upper level borrows decoded slice.

Java reuses a buffer with explicit fallback bounds. Empty Rust lists require conservative consumer handling.

**Compared paths** · postings.rs:4788–4825 vs Lucene104PostingsReader.java:1352–1402

**Commits** · `4e24fe93c`, `7aa95ff72`, `7867edc49`, `a3e670e82`

- postings.rs L4788 (`crates/lucene-codecs/src/postings.rs#L4788`) · M55042, M55043, M55044

<a id="pcodecs61-pc61_55045"></a>
## Pc61 55045

Separate span end, last decoded boundary and shallow level zero end which can move ahead.

Tail sentinel alone does not establish exhaustion.

**Compared paths** · postings.rs:4848–4879 vs Lucene104PostingsReader.java:1358–1372

**Commits** · `4e24fe93c`, `7aa95ff72`, `7867edc49`, `a3e670e82`

- postings.rs L4848 (`crates/lucene-codecs/src/postings.rs#L4848`) · M55045, M55046, M55047

<a id="pcodecs61-pc61_55048"></a>
## Pc61 55048

Compare four dense words against remaining span counts like Java. Otherwise find a clear bit or consecutive array run.

Stronger local bound for imperfect runs. Conservative on pending state.

**Compared paths** · postings.rs:4896–4952 vs Lucene104PostingsReader.java:1102–1130

**Commits** · `4e24fe93c`, `7aa95ff72`, `7867edc49`, `a3e670e82`

- postings.rs L4896 (`crates/lucene-codecs/src/postings.rs#L4896`) · M55048

<a id="pcodecs61-pc61_55049"></a>
## Pc61 55049

Combine positional origins with frequency prefix and saved offset. Require position tracking and frequencies.

Widened unsigned sum checks negative inputs. Repeated lookups repeat prefix scan.

**Compared paths** · postings.rs:4973–5006 vs Lucene104PostingsReader.java:872–877,1265–1276

**Commits** · `4e24fe93c`, `7aa95ff72`, `7867edc49`, `a3e670e82`

- postings.rs L4973 (`crates/lucene-codecs/src/postings.rs#L4973`) · M55049

<a id="pcodecs61-pc61_55050"></a>
## Pc61 55050

Array step or advance at block end. Unary bits give one cheap docs-only step then expand.

Frequency cursors expand immediately on next_doc. Java keeps nextSetBit traversal.

**Compared paths** · postings.rs:5036–5093 vs Lucene104PostingsReader.java:900–923

**Commits** · `4e24fe93c`, `7aa95ff72`, `7867edc49`, `a3e670e82`

- postings.rs L5036 (`crates/lucene-codecs/src/postings.rs#L5036`) · M55050

<a id="pcodecs61-pc61_55051"></a>
## Pc61 55051

Probe retained bits with cumulative rank plus lower popcount for frequencies. Exact miss leaves cursor unchanged. Array path uses SIMD lower bound.

Exact probe declines beyond current block. False cannot substitute for ordinary advance.

**Compared paths** · postings.rs:5105–5226 vs Lucene104PostingsReader.java:926–968

**Commits** · `4e24fe93c`, `7aa95ff72`, `7867edc49`, `a3e670e82`

- postings.rs L5105 (`crates/lucene-codecs/src/postings.rs#L5105`) · M55051, M55052

<a id="pcodecs61-pc61_55053"></a>
## Pc61 55053

OR shifted unary ranges into docs-only windows. Packed IDs set individual bits. Return first unconsumed ID.

Frequency flag disables Rust word slicing. Destination size is caller precondition.

**Compared paths** · postings.rs:5239–5328 vs Lucene104PostingsReader.java:971–1034

**Commits** · `4e24fe93c`, `7aa95ff72`, `7867edc49`, `a3e670e82`

- postings.rs L5239 (`crates/lucene-codecs/src/postings.rs#L5239`) · M55053

<a id="pcodecs61-pc61_55054"></a>
## Pc61 55054

Exhaustion clears pending state and bounds. Slow advance handles idempotent targets then shallow select, refill and search or generation-specific tail.

Full block unreachable target can mean corruption. Tail exhaustion is normal. See EX887.

**Compared paths** · postings.rs:5331–5512 vs Lucene104PostingsReader.java:640–665,881–968

**Commits** · `4e24fe93c`, `7aa95ff72`, `7867edc49`, `a3e670e82`

- postings.rs L5331 (`crates/lucene-codecs/src/postings.rs#L5331`) · M55054, M55055

<a id="pcodecs61-pc61_55057"></a>
## Pc61 55057

Scan cloned reader with checked header extents, bypass skipped bodies, retain selected impact bytes and pending coordinates.

No-position route. Java copies selected serialized impacts.

**Compared paths** · postings.rs:5675–5751 vs Lucene104PostingsReader.java:820–877

**Commits** · `4e24fe93c`, `7aa95ff72`, `7867edc49`, `a3e670e82`

- postings.rs L5675 (`crates/lucene-codecs/src/postings.rs#L5675`) · M55057

<a id="pcodecs61-pc61_55058"></a>
## Pc61 55058

Use trailing skipTo plus one and compare consumed count before seeking and updating position origin.

Short terms omit skip list. Unknown final extent uses unbounded pending end until refill.

**Compared paths** · postings.rs:5763–5876 vs Lucene99PostingsReader.java:479–535

**Commits** · `4e24fe93c`, `7aa95ff72`, `7867edc49`, `a3e670e82`

- postings.rs L5763 (`crates/lucene-codecs/src/postings.rs#L5763`) · M55058

<a id="pcodecs61-pc61_55060"></a>
## Pc61 55060

Use next set bit and rank only for frequencies. Recover docs-only index on conversion by counting earlier words then expand once.

Bounded by encoded block. Java keeps unary form for scalar iteration.

**Compared paths** · postings.rs:5969–6052 vs Lucene104PostingsReader.java:913–967

**Commits** · `4e24fe93c`, `7aa95ff72`, `7867edc49`, `a3e670e82`

- postings.rs L5969 (`crates/lucene-codecs/src/postings.rs#L5969`) · M55060, M55061

<a id="pcodecs61-pc61_55063"></a>
## Pc61 55063

Initialize origins, generation sentinels and tail count. Opt into current payloads before first read. Sum skipped lengths.

Borrow only on matching document and positive length. Legacy opt-in unsupported.

**Compared paths** · postings.rs:6213–6308 vs Lucene104PostingsReader.java:411–449,542–547,1278–1287,1340–1346

**Commits** · `7867edc49`, `2e2170b21`, `1561bf12a`, `7aa95ff72`

- postings.rs L6213 (`crates/lucene-codecs/src/postings.rs#L6213`) · M55063, M55064, M55065, M55066

<a id="pcodecs61-pc61_55067"></a>
## Pc61 55067

Derive current origin and transfer caller vector to independent occurrence walk with boxed scratch, restoring ownership on returned error.

Repeated calls reuse allocation but seek and unpack again.

**Compared paths** · postings.rs:6325–6370 vs Lucene104PostingsReader.java:1134–1176,1265–1319

**Commits** · `7867edc49`, `2e2170b21`, `1561bf12a`, `7aa95ff72`

- postings.rs L6325 (`crates/lucene-codecs/src/postings.rs#L6325`) · M55067

<a id="pcodecs61-pc61_55068"></a>
## Pc61 55068

Delegate document state and movement, expose shallow access and default missing frequency to one.

Position state synchronized lazily. Fallback does not authorize unpositioned reads.

**Compared paths** · postings.rs:6375–6404 vs Lucene104PostingsReader.java:579–581,900–968

**Commits** · `7867edc49`, `2e2170b21`, `1561bf12a`, `7aa95ff72`

- postings.rs L6375 (`crates/lucene-codecs/src/postings.rs#L6375`) · M55068, M55069, M55070, M55071, M55072, M55073

<a id="pcodecs61-pc61_55074"></a>
## Pc61 55074

Inline addition when buffered without payloads. Sum intervening positions and unread counts within generation then commit if they fit.

Exact boundary can begin a document then defer refill.

**Compared paths** · postings.rs:6415–6498 vs Lucene104PostingsReader.java:1265–1276,1295–1320

**Commits** · `7867edc49`, `2e2170b21`, `1561bf12a`, `7aa95ff72`

- postings.rs L6415 (`crates/lucene-codecs/src/postings.rs#L6415`) · M55074, M55075, M55076

<a id="pcodecs61-pc61_55077"></a>
## Pc61 55077

Slow step checks remaining count, refills and updates payload span. Bulk append wraps cumulative deltas and clears payload on movement.

Empty refill guard differs from tracking an already consumed nonempty tail.

**Compared paths** · postings.rs:6502–6576 vs Lucene104PostingsReader.java:1253–1262,1295–1320

**Commits** · `7867edc49`, `2e2170b21`, `1561bf12a`, `7aa95ff72`

- postings.rs L6502 (`crates/lucene-codecs/src/postings.rs#L6502`) · M55077, M55078

<a id="pcodecs61-pc61_55079"></a>
## Pc61 55079

Resynchronize on generation changes by reuse or seek. Accumulate skips in u64 then skip packed blocks before residual positions.

Current generation can bypass pay. Retired PFor uses its own width.

**Compared paths** · postings.rs:6580–6710 vs Lucene104PostingsReader.java:725–742,1134–1176,1265–1276

**Commits** · `7867edc49`, `2e2170b21`, `1561bf12a`, `7aa95ff72`

- postings.rs L6580 (`crates/lucene-codecs/src/postings.rs#L6580`) · M55079, M55080

<a id="pcodecs61-pc61_55081"></a>
## Pc61 55081

Recognize exact inline tail pointer. Otherwise decode current positions and optional pay or convert legacy words to lanes.

Reset position and payload offsets on refill. Legacy branch copies 128 lanes.

**Compared paths** · postings.rs:6714–6755 vs Lucene104PostingsReader.java:1178–1263

**Commits** · `7867edc49`, `2e2170b21`, `1561bf12a`, `7aa95ff72`

- postings.rs L6714 (`crates/lucene-codecs/src/postings.rs#L6714`) · M55081

<a id="pcodecs61-pc61_55082"></a>
## Pc61 55082

Two docs, twelve terms, payloads, offsets and norms exercise borrowed sources with two suffixes and two dictionary configurations across seven files.

Same encoder oracle isolates plumbing. Second write fails and repeated close succeeds.

**Compared paths** · postings_consumer/tests.rs:9–95 vs Lucene104PostingsWriter.java:145–212

**Commits** · `f87be8332`, `03b6c7c59`

- tests.rs L9 (`crates/lucene-codecs/src/postings_consumer/tests.rs#L9`) · M55082, M55083

<a id="pcodecs61-pc61_55084"></a>
## Pc61 55084

Empty merge checks five, six or seven nonempty files for segment feature combinations.

Names and sizes alone do not validate reopening.

**Compared paths** · postings_consumer/tests.rs:98–135 vs Lucene104PostingsWriter.java:165–208

**Commits** · `f87be8332`, `03b6c7c59`

- tests.rs L98 (`crates/lucene-codecs/src/postings_consumer/tests.rs#L98`) · M55084

<a id="pcodecs61-pc61_55085"></a>
## Pc61 55085

Each occupied output retains byte 19. Closed writer and failed zero-frequency operation reject another write.

Collision checks focus on prior file contents.

**Compared paths** · postings_consumer/tests.rs:138–178 vs Lucene104PostingsWriter.java:151–212

**Commits** · `f87be8332`, `03b6c7c59`

- tests.rs L138 (`crates/lucene-codecs/src/postings_consumer/tests.rs#L138`) · M55085

<a id="pcodecs61-pc61_55086"></a>
## Pc61 55086

Borrowed write and default merge delegate to one operation. Factory supplies scoped sink with explicit close and invalid input errors.

Java merge builds mapped fields. Rust adapter accepts prepared inputs.

**Compared paths** · postings_consumer.rs:35–64 vs FieldsConsumer.java:64–95

**Commits** · `f87be8332`

- postings_consumer.rs L35 (`crates/lucene-codecs/src/postings_consumer.rs#L35`) · M55086, M55087, M55088, M55089, M55090

<a id="pcodecs61-pc61_55091"></a>
## Pc61 55091

Build suffix and file roster from segment features including dictionary trio, closing already opened handles on creation failure.

Rust defers header writes to encoding. Partial files may remain until cleanup.

**Compared paths** · postings_consumer.rs:67–114 vs Lucene104PostingsWriter.java:145–212

**Commits** · `f87be8332`

- postings_consumer.rs L67 (`crates/lucene-codecs/src/postings_consumer.rs#L67`) · M55091, M55092

<a id="pcodecs61-pc61_55093"></a>
## Pc61 55093

One-shot writer filters empty fields, encodes group and sends each file to matching output. Explicit ordered close continues after first failure.

Group vectors live through write loop. Failure leaves writer terminal.

**Compared paths** · postings_consumer.rs:118–188 vs Lucene104PostingsWriter.java:345–357,702–737

**Commits** · `f87be8332`

- postings_consumer.rs L118 (`crates/lucene-codecs/src/postings_consumer.rs#L118`) · M55093, M55094

<a id="pcodecs61-pc61_55095"></a>
## Pc61 55095

Initialize and clear byte maxima, retain overflow capacity, fold 256 maxima and merge wide entries. Signed bytes map to unsigned indexes.

Default norms avoid overflow ordering. Folded spans process frontier entries instead of every document again.

**Compared paths** · postings_writer/impacts.rs:49–85 vs CompetitiveImpactAccumulator.java:38–86

**Commits** · `a09566a8c`, `c3a675c0d`, `534d0da72`

- impacts.rs L49 (`crates/lucene-codecs/src/postings_writer/impacts.rs#L49`) · M55095, M55096, M55097, M55098

<a id="pcodecs61-pc61_55099"></a>
## Pc61 55099

Scan record highs then merge into cloned overflow sorted by frequency and reverse unsigned norm. Reject dominated successor cases and remove dominated predecessors.

Same dominance rule as Java tree. Vector shifts scale with frontier size.

**Compared paths** · postings_writer/impacts.rs:88–143 vs CompetitiveImpactAccumulator.java:102–147

**Commits** · `a09566a8c`, `c3a675c0d`, `534d0da72`

- impacts.rs L88 (`crates/lucene-codecs/src/postings_writer/impacts.rs#L88`) · M55099, M55100

<a id="pcodecs61-pc61_55101"></a>
## Pc61 55101

Quotient selects prior full-block end or stream start, remainder selects position index and payload prefix sum.

Valid layout required. Missing end defaults to zero. Java samples running pointers directly.

**Compared paths** · postings_writer/position_skip.rs:65–102 vs Lucene104PostingsWriter.java:414–421,514–520

**Commits** · `83d4d9810`, `534d0da72`, `c3a675c0d`

- position_skip.rs L65 (`crates/lucene-codecs/src/postings_writer/position_skip.rs#L65`) · M55101, M55102

<a id="pcodecs61-pc61_55103"></a>
## Pc61 55103

Initialize independent pointer bases and count occurrences from block frequencies with layout present. Emit both levels as position delta, byte ordinal and optional pay delta plus VInt.

Absent layout emits nothing. Same occurrence can be sampled at both levels.

**Compared paths** · postings_writer/position_skip.rs:127–204 vs Lucene104PostingsWriter.java:243–249,414–421,514–520

**Commits** · `83d4d9810`, `534d0da72`, `c3a675c0d`

- position_skip.rs L127 (`crates/lucene-codecs/src/postings_writer/position_skip.rs#L127`) · M55103, M55104, M55105, M55106

<a id="pcodecs61-pc61_55107"></a>
## Pc61 55107

Copy position, offset start and length lanes into fixed unsigned scratch for PFor. Payload lengths precede VInt byte count and bytes.

One block of scratch per conversion. Debug shape checks presume validated input.

**Compared paths** · postings_writer/position_skip.rs:213–269 vs Lucene104PostingsWriter.java:344–357

**Commits** · `83d4d9810`, `534d0da72`, `c3a675c0d`

- position_skip.rs L213 (`crates/lucene-codecs/src/postings_writer/position_skip.rs#L213`) · M55107, M55108, M55109

<a id="pcodecs61-pc61_55110"></a>
## Pc61 55110

Check input dominance and strict unsigned frontier ordering across byte, wide and mixed cases with selected expected pairs.

Generic oracle alone permits invented dominating points. Exact byte example supplies stronger constraint.

**Compared paths** · postings_writer/tests.rs:21–99 vs CompetitiveImpactAccumulator.java:64–72,102–147

**Commits** · `03b6c7c59`, `a09566a8c`

- tests.rs L21 (`crates/lucene-codecs/src/postings_writer/tests.rs#L21`) · M55110, M55111, M55112, M55113

<a id="pcodecs61-pc61_55114"></a>
## Pc61 55114

Byte 200 sign extends to minus 56. A second fixture mixes it with norm 1000 to force unsigned overflow comparison.

Two negative-byte table comparisons alone would miss overflow ordering.

**Compared paths** · postings_writer/tests.rs:107–165 vs CompetitiveImpactAccumulator.java:39–50,125–147

**Commits** · `03b6c7c59`, `a09566a8c`

- tests.rs L107 (`crates/lucene-codecs/src/postings_writer/tests.rs#L107`) · M55114, M55115

<a id="pcodecs61-pc61_55116"></a>
## Pc61 55116

Absent or out-of-column norms default to one. Check maximum frequency collapse and implicit and explicit norm deltas including a sign extended byte.

Rust reader round trip covers folding and gaps with no independent byte oracle.

**Compared paths** · postings_writer/tests.rs:171–222 vs Lucene104PostingsWriter.java:543–557

**Commits** · `03b6c7c59`, `a09566a8c`

- tests.rs L171 (`crates/lucene-codecs/src/postings_writer/tests.rs#L171`) · M55116, M55117, M55118

<a id="pcodecs61-pc61_55119"></a>
## Pc61 55119

Flatten payload bytes and lengths, create field descriptors with explicit payload switch then reopen dictionary files and document input.

Helper does not itself reopen position or payload streams.

**Compared paths** · postings_writer/tests.rs:228–290 vs Lucene104PostingsReader.java:84–148

**Commits** · `03b6c7c59`, `a09566a8c`

- tests.rs L228 (`crates/lucene-codecs/src/postings_writer/tests.rs#L228`) · M55119, M55120, M55121, M55122

