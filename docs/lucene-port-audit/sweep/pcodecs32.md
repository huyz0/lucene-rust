# FST lookup and suffix sharing fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs32-pc32_array"></a>
## Pc32 array

Continuous traversal checks increasing labels. Padded binary slots for acfmz test hits, holes and sorted iteration with outputs.

Synthetic root avoids compiler layout selection.

**Compared paths** · fst/tests.rs:777–882,1731–1742 vs FST.java:832–861,1010–1105

**Commits** · `2607740eb`, `d6943930c`

- tests.rs L777 (`crates/lucene-codecs/src/fst/tests.rs#L777`) · M52736, M52737, M52738, M52739, M52786

<a id="pcodecs32-pc32_header"></a>
## Pc32 header

Check codec and input type rejection, valid metadata, reversed empty output acceptance and width tags.

Reading tags alone exercises no wide-label descent.

**Compared paths** · fst/tests.rs:885–925,1069–1114 vs FST.java:455–503

**Commits** · `f3c8b03b9`

- tests.rs L885 (`crates/lucene-codecs/src/fst/tests.rs#L885`) · M52740, M52741, M52742, M52751, M52752

<a id="pcodecs32-pc32_lengths"></a>
## Pc32 lengths

Impossible empty and body lengths, negative length and truncated body probe reader bounds. Borrowed input reports store failure where owned reports corruption.

Rejection compared independently of exception class.

**Compared paths** · fst/tests.rs:928–972,1033–1066 vs FST.java:455–503

**Commits** · `eb76a889c`, `188c067de`

- tests.rs L928 (`crates/lucene-codecs/src/fst/tests.rs#L928`) · M52743, M52744, M52745, M52749, M52750

<a id="pcodecs32-pc32_payload"></a>
## Pc32 payload

Oversized output relative to backward cursor, excess continuation bytes, broken typed payload and invalid start probe deferred decoding errors.

Malformed bytes, no valid lookup throughput inference.

**Compared paths** · fst/tests.rs:975–1030,1117–1125 vs FST.java:901–980

**Commits** · `eb76a889c`

- tests.rs L975 (`crates/lucene-codecs/src/fst/tests.rs#L975`) · M52746, M52747, M52748, M52753

<a id="pcodecs32-pc32_variable"></a>
## Pc32 variable

Long outputs cross single byte length boundary. Deep chain forces target address beyond one byte.

Boundary examples do not cover maximum lengths.

**Compared paths** · fst/tests.rs:1128–1156,1637–1652 vs FST.java:901–980

**Commits** · `f3c8b03b9`, `1203cb8ff`

- tests.rs L1128 (`crates/lucene-codecs/src/fst/tests.rs#L1128`) · M52754, M52755, M52756, M52778

<a id="pcodecs32-pc32_access"></a>
## Pc32 access

Exercise concatenation with empty operands and expose decoded arc state via getters.

Value equality independent of sharing.

**Compared paths** · fst/tests.rs:1161–1186 vs ByteSequenceOutputs.java:97–110 and FST.java:150–260

**Commits** · `f3c8b03b9`

- tests.rs L1161 (`crates/lucene-codecs/src/fst/tests.rs#L1161`) · M52757, M52758

<a id="pcodecs32-pc32_siblings"></a>
## Pc32 siblings

Logical b child below z sibling and a target-next arc test skipping to node boundary including sibling final bytes.

List layout only.

**Compared paths** · fst/tests.rs:1205–1288 vs FST.java:901–980

**Commits** · `f3c8b03b9`

- tests.rs L1205 (`crates/lucene-codecs/src/fst/tests.rs#L1205`) · M52759, M52760, M52761

<a id="pcodecs32-pc32_stop"></a>
## Pc32 stop

Separate nonfinal stop rejection from flagged zero length output decoding.

Handcrafted flags bypass normal writer.

**Compared paths** · fst/tests.rs:1291–1318 vs FST.java:901–980

**Commits** · `f3c8b03b9`

- tests.rs L1291 (`crates/lucene-codecs/src/fst/tests.rs#L1291`) · M52762, M52763

<a id="pcodecs32-pc32_round"></a>
## Pc32 round

Compare in-memory and serialized results on singleton, no entries, accepted empty, prefix pairs and seven sorted app through z keys.

Rust empty object differs from Java null compiler result.

**Compared paths** · fst/tests.rs:1327–1439 vs Util.java:47–96 and FSTCompiler.java:995–1015

**Commits** · `1203cb8ff`

- tests.rs L1327 (`crates/lucene-codecs/src/fst/tests.rs#L1327`) · M52764, M52765, M52766, M52767, M52768, M52769, M52770

<a id="pcodecs32-pc32_order"></a>
## Pc32 order

Builder expects errors for decreasing or repeated keys. Java asserts order and delegates duplicate merging to outputs.

Simplified builder contract only.

**Compared paths** · fst/tests.rs:1442–1457 vs FSTCompiler.java:844–939

**Commits** · `1203cb8ff`

- tests.rs L1442 (`crates/lucene-codecs/src/fst/tests.rs#L1442`) · M52771, M52772

<a id="pcodecs32-pc32_many"></a>
## Pc32 many

Numbered keys exercise larger addresses and both readers through serialized output.

Two hundred keys, same implementation on each side.

**Compared paths** · fst/tests.rs:1460–1513 vs FST.java:901–980

**Commits** · `1203cb8ff`, `188c067de`

- tests.rs L1460 (`crates/lucene-codecs/src/fst/tests.rs#L1460`) · M52773, M52774

<a id="pcodecs32-pc32_borrow"></a>
## Pc32 borrow

Compare values, check body pointer and length within backing storage and force mapped directory input.

Body sharing evidence excludes output buffers and page residency.

**Compared paths** · fst/tests.rs:1523–1634 vs FST.java:455–503

**Commits** · `188c067de`, `31cb1cb9a`

- tests.rs L1523 (`crates/lucene-codecs/src/fst/tests.rs#L1523`) · M52775, M52776, M52777

<a id="pcodecs32-pc32_iter"></a>
## Pc32 iter

Collect byte pairs on empty, singleton, empty-key and mixed sets. Require repeated None after exhaustion and reject wide input at byte iterator creation.

Fused behavior pertains to this adapter.

**Compared paths** · fst/tests.rs:1656–1728,1745–1749 vs FSTEnum.java:96–119

**Commits** · `6d87ed7e9`, `fd8523062`

- tests.rs L1656 (`crates/lucene-codecs/src/fst/tests.rs#L1656`) · M52779, M52780, M52781, M52782, M52783, M52784, M52785, M52787

<a id="pcodecs32-pc32_exact"></a>
## Pc32 exact

Exact app and bandana, nonterminal appl miss, empty accepted root vs completely empty set and neighbors around w.

Checks acceptance separately from path existence.

**Compared paths** · fst/tests.rs:1759–1772,1893–1927 vs FSTEnum.java:640–685

**Commits** · `c6e8ed1a7`

- tests.rs L1759 (`crates/lucene-codecs/src/fst/tests.rs#L1759`) · M52788, M52798, M52799

<a id="pcodecs32-pc32_ceil"></a>
## Pc32 ceil

Nonterminal appl advances to apple, low bound to app, beyond z misses and banana stays exact.

Byte targets only.

**Compared paths** · fst/tests.rs:1775–1820 vs FSTEnum.java:123–317

**Commits** · `c6e8ed1a7`

- tests.rs L1775 (`crates/lucene-codecs/src/fst/tests.rs#L1775`) · M52789, M52790, M52791, M52792

<a id="pcodecs32-pc32_floor"></a>
## Pc32 floor

appl returns app, bane backs to bandana, outside bounds gives z or none, band stays exact.

Small shared-prefix fixture.

**Compared paths** · fst/tests.rs:1823–1862 vs FSTEnum.java:318–638

**Commits** · `c6e8ed1a7`

- tests.rs L1823 (`crates/lucene-codecs/src/fst/tests.rs#L1823`) · M52793, M52794, M52795, M52796

<a id="pcodecs32-pc32_resume"></a>
## Pc32 resume

Rewind application to ap then advance to c. Exhaustion followed by each seek form must restore successor iteration.

Explicit reseek distinct from plain next after exhaustion.

**Compared paths** · fst/tests.rs:1865–1890,1930–1980 vs FSTEnum.java:67–119

**Commits** · `c6e8ed1a7`

- tests.rs L1865 (`crates/lucene-codecs/src/fst/tests.rs#L1865`) · M52797, M52800, M52801, M52802

<a id="pcodecs32-pc32_sharing"></a>
## Pc32 sharing

Compare node addresses for bat and cat, mop group and eight prefixes before identical 44 byte suffix. Also bound encoded size and recheck outputs.

Single size point. See EX674.

**Compared paths** · fst/tests.rs:1996–2149 vs FSTCompiler.java:379–410

**Commits** · `9293de68f`

- tests.rs L1996 (`crates/lucene-codecs/src/fst/tests.rs#L1996`) · M52803, M52804, M52805, M52806

<a id="pcodecs32-pc32_pairs"></a>
## Pc32 pairs

Integer zero and pair components round trip, including empty second and prefix miss. Distinct bat and cat outputs require distinct child addresses here.

Preencoded values differ from compiler output pushing.

**Compared paths** · fst/tests.rs:2156–2297 vs FSTCompiler.java:908–939

**Commits** · `bcde467eb`

- tests.rs L2156 (`crates/lucene-codecs/src/fst/tests.rs#L2156`) · M52807, M52808, M52809, M52810

<a id="pcodecs32-pc32_ints"></a>
## Pc32 ints

Check big endian ordering and decode, reject negative labels, enumerate empty and singleton inputs.

Byte encoding adapter distinct from native integer arcs.

**Compared paths** · fst/tests.rs:2302–2362 vs IntsRefFSTEnum.java:43–109

**Commits** · `cc4c87f55`

- tests.rs L2302 (`crates/lucene-codecs/src/fst/tests.rs#L2302`) · M52811, M52812, M52813, M52814, M52815

