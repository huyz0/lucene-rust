# FOR and patched FOR blocks and FST traversal fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs31-pc31_mask"></a>
## Pc31 mask

Repeat low mask into half words and bytes, select by lane width. Java uses mask tables.

Rust computes via shifts with explicit full width handling.

**Compared paths** · for_util.rs:109–123,1214–1220 vs lucene104/ForUtil.java:37–55,194–208

**Commits** · `e6a1b00fd`, `e4ad67325`

- for_util.rs L109 (`crates/lucene-codecs/src/for_util.rs#L109`) · M52655, M52656, M52657, M52691

<a id="pcodecs31-pc31_lanes"></a>
## Pc31 lanes

Expand 64 words into four quarters or 128 into two halves high lane first. Collapse reverses by OR and left shift.

In-place source prefix consumed before overwrite. Fit required.

**Compared paths** · for_util.rs:136–159,1197–1212 vs lucene104/ForUtil.java:57–88

**Commits** · `e6a1b00fd`, `e4ad67325`

- for_util.rs L136 (`crates/lucene-codecs/src/for_util.rs#L136`) · M52658, M52659, M52689, M52690

<a id="pcodecs31-pc31_split"></a>
## Pc31 split

Bulk little endian read then shift entire contiguous spans before masking residuals. Signed division matches Java at zero shift.

Rust slices separate high and residual destinations. Generated machine instructions unmeasured.

**Compared paths** · for_util.rs:192–246 vs PostingDecodingUtil.java:44–65

**Commits** · `6772dee50`, `2abdafbc6`

- for_util.rs L192 (`crates/lucene-codecs/src/for_util.rs#L192`) · M52660

<a id="pcodecs31-pc31_wide"></a>
## Pc31 wide

First eight times width words supply high fields then combine residuals, carrying partially consumed bits to next slot. Width 32 fills all slots so no residual loop.

Java slow path indexes 32 element mask array. Full unsigned width is a Rust extension.

**Compared paths** · for_util.rs:280–335 vs lucene104/ForUtil.java:168–193

**Commits** · `e6a1b00fd`

- for_util.rs L280 (`crates/lucene-codecs/src/for_util.rs#L280`) · M52661

<a id="pcodecs31-pc31_byte"></a>
## Pc31 byte

Widths one, two and four split 8,16,32 words into front lanes and final residual slice. Width eight reads 64 words directly.

Expand performed by dispatch.

**Compared paths** · for_util.rs:348–356,393–396,499–501 vs lucene104/ForUtil.java:324–331,344–347,388–391

**Commits** · `e6a1b00fd`, `2abdafbc6`

- for_util.rs L348 (`crates/lucene-codecs/src/for_util.rs#L348`) · M52662, M52663, M52665, M52669

<a id="pcodecs31-pc31_byteodd"></a>
## Pc31 byteodd

Widths three and five recombine groups of three into two and five into three. Six packs triples of two-bit tails, seven consumes seven single bits.

Masks preserve independent byte lanes through reconstruction.

**Compared paths** · for_util.rs:371–391,411–497 vs lucene104/ForUtil.java:332–343,348–387

**Commits** · `e6a1b00fd`

- for_util.rs L371 (`crates/lucene-codecs/src/for_util.rs#L371`) · M52664, M52666, M52667, M52668

<a id="pcodecs31-pc31_half"></a>
## Pc31 half

Widths nine, ten and eleven split 72,80,88 words with seven, six and five residual bits per lane. Groups reconstruct seven from nine, three from five and five from eleven.

Unrolled shift and mask sequence follows Java.

**Compared paths** · for_util.rs:516–682 vs lucene104/ForUtil.java:392–461

**Commits** · `e6a1b00fd`

- for_util.rs L516 (`crates/lucene-codecs/src/for_util.rs#L516`) · M52670, M52671, M52672

<a id="pcodecs31-pc31_halfwide"></a>
## Pc31 halfwide

Twelve combines three nibbles. Thirteen reconstructs three outputs per thirteen tails. Fourteen and fifteen join seven pairs or fifteen bits. Sixteen reads 128 words.

Dispatch expands both half words.

**Compared paths** · for_util.rs:697–877 vs lucene104/ForUtil.java:462–534

**Commits** · `e6a1b00fd`

- for_util.rs L697 (`crates/lucene-codecs/src/for_util.rs#L697`) · M52673, M52674, M52675, M52676, M52677

<a id="pcodecs31-pc31_dispatch"></a>
## Pc31 dispatch

New and default zero a fixed 256 word scratch. Decode validates 1 through 32 and dispatches narrow kernels followed by expansion or generic wide path.

Scratch reusable per decoder.

**Compared paths** · for_util.rs:898–1004 vs lucene104/ForUtil.java:89–101,252–321

**Commits** · `e6a1b00fd`

- for_util.rs L898 (`crates/lucene-codecs/src/for_util.rs#L898`) · M52678, M52679, M52680

<a id="pcodecs31-pc31_patchread"></a>
## Pc31 patchread

Low five bits select repeated VInt or 32 bytes per bit. High three count two byte patches ORed by index. Skip advances over identical valid framing.

Java skip uses VLong for repeated value. Valid nonnegative int domain agrees.

**Compared paths** · for_util.rs:1040–1070,1129–1155 vs lucene104/PForUtil.java:108–134 ForUtil.java:164

**Commits** · `e6a1b00fd`, `eb76a889c`

- for_util.rs L1040 (`crates/lucene-codecs/src/for_util.rs#L1040`) · M52682, M52684, M52685

<a id="pcodecs31-pc31_write"></a>
## Pc31 write

Collapse lanes by width. Fill shifted strips then merge remaining lane fragments across adjacent inputs. Write up to sixteen little endian words per output call.

Java emits each integer. Caller buffer mutated in both.

**Compared paths** · for_util.rs:1096–1119,1251–1328 vs lucene104/ForUtil.java:90–162

**Commits** · `e4ad67325`, `83d4d9810`

- for_util.rs L1096 (`crates/lucene-codecs/src/for_util.rs#L1096`) · M52683, M52692

<a id="pcodecs31-pc31_scratch"></a>
## Pc31 scratch

Free functions share thread local decoder scratch. Failed mutable borrow uses fresh decoder for nested calls.

One KiB scratch per initialized thread plus borrow state. Reentrant access isolated.

**Compared paths** · for_util.rs:1160–1190,1336–1338,1379–1381 vs lucene104/ForUtil.java:89–101 PForUtil.java:50–57

**Commits** · `83d4d9810`

- for_util.rs L1160 (`crates/lucene-codecs/src/for_util.rs#L1160`) · M52686, M52687, M52688, M52693, M52696

<a id="pcodecs31-pc31_patchwrite"></a>
## Pc31 patchwrite

Width minimum one, histogram descends at most eight bits while at most seven exceptions. Mask patched values then test equality. Pre-shift patches for repeated bases at most eight bits.

Fixed stack histogram and patch storage. Requires 31 bit values.

**Compared paths** · for_util.rs:1354–1361,1383–1504 vs lucene104/PForUtil.java:50–105 PackedInts.java:803–807

**Commits** · `e4ad67325`, `83d4d9810`

- for_util.rs L1354 (`crates/lucene-codecs/src/for_util.rs#L1354`) · M52694, M52695, M52697

<a id="pcodecs31-pc31_fstwire"></a>
## Pc31 fstwire

Local seven bit variable integer and long encoders use logical shifts. Reverse logical arc bytes and return highest address for backward reader.

Fixture bypasses file header.

**Compared paths** · fst/tests.rs:16–69 vs FST.java:901–968 DataOutput.java:150–196

**Commits** · `03b6c7c59`

- tests.rs L16 (`crates/lucene-codecs/src/fst/tests.rs#L16`) · M52698, M52699, M52700

<a id="pcodecs31-pc31_fstchain"></a>
## Pc31 fstchain

Build nonempty chain from terminal stop with optional final output back through explicit targets. Attach typed owned body with supplied version and empty output.

Synthetic metadata isolates traversal.

**Compared paths** · fst/tests.rs:81–147,186–229 vs FST.java:455–503,901–968

**Commits** · `fd8523062`, `03b6c7c59`

- tests.rs L81 (`crates/lucene-codecs/src/fst/tests.rs#L81`) · M52701, M52702, M52703, M52705

<a id="pcodecs31-pc31_fstlabels"></a>
## Pc31 fstlabels

Encode BYTE2 with version controlled byte order. Check modern and legacy labels, BYTE4 variable integers including supplementary code points, prefix and wrong final label.

Independent label encoding in hand built chain.

**Compared paths** · fst/tests.rs:154–178,232–284 vs FST.java:546–561 Util.java:47–71

**Commits** · `fd8523062`, `03b6c7c59`

- tests.rs L154 (`crates/lucene-codecs/src/fst/tests.rs#L154`) · M52704, M52706, M52707, M52708, M52709

<a id="pcodecs31-pc31_lookup"></a>
## Pc31 lookup

Compare byte and integer lookups, exact seek and enumeration for cat. Check final output, wrong label, prefix and extension, and refusal of byte lookup with BYTE2 metadata.

Single chain only.

**Compared paths** · fst/tests.rs:287–347,374–378 vs Util.java:47–96 FST.java:1010–1035

**Commits** · `fd8523062`, `03b6c7c59`

- tests.rs L287 (`crates/lucene-codecs/src/fst/tests.rs#L287`) · M52710, M52711, M52712, M52713, M52714, M52715, M52719

<a id="pcodecs31-pc31_empty"></a>
## Pc31 empty

Empty lookup distinguishes absent output from present empty bytes and nonempty result.

Acceptance independent of payload length.

**Compared paths** · fst/tests.rs:350–371 vs Util.java:47–96 FST.java:1010–1029

**Commits** · `03b6c7c59`

- tests.rs L350 (`crates/lucene-codecs/src/fst/tests.rs#L350`) · M52716, M52717, M52718

<a id="pcodecs31-pc31_direct"></a>
## Pc31 direct

Build presence bitmap and ordered fixed slots for present labels only, one output byte each. Probe gaps, outside labels, valid labels and ordered iteration.

Small single-node array.

**Compared paths** · fst/tests.rs:395–441,633–696 vs FST.java:718–743,862–892,1038–1055

**Commits** · `97863170d`, `03b6c7c59`

- tests.rs L395 (`crates/lucene-codecs/src/fst/tests.rs#L395`) · M52720, M52730, M52731, M52732

<a id="pcodecs31-pc31_badarray"></a>
## Pc31 badarray

Reject zero and negative counts or widths, million slots exceeding available bytes and range beyond BYTE1 alphabet.

Malformed synthetic headers only.

**Compared paths** · fst/tests.rs:450–498 vs FST.java:718–743,1038–1055

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L450 (`crates/lucene-codecs/src/fst/tests.rs#L450`) · M52721, M52722, M52723

<a id="pcodecs31-pc31_presence"></a>
## Pc31 presence

Mutate presence padding and verify no extra arc. Zero table or missing lower arc yields corruption during iteration, floor in gap or descent from above range.

Tests distinct entry paths for inconsistent bit tables.

**Compared paths** · fst/tests.rs:505–591 vs FST.java:862–892,901–920

**Commits** · `eb76a889c`, `b6f54d6a1`

- tests.rs L505 (`crates/lucene-codecs/src/fst/tests.rs#L505`) · M52724, M52725, M52726, M52727

<a id="pcodecs31-pc31_cycle"></a>
## Pc31 cycle

Force explicit arc to its own verified node address and require iteration error. Negative BYTE4 label must fail lookup.

Reject invalid bodies before continued traversal.

**Compared paths** · fst/tests.rs:599–630 vs FST.java:546–561,901–973

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L599 (`crates/lucene-codecs/src/fst/tests.rs#L599`) · M52728, M52729

<a id="pcodecs31-pc31_continuous"></a>
## Pc31 continuous

Construct implicit consecutive labels with padded final slots and no presence map. Verify five outputs and probes before and after range including byte limits.

Small dense node only.

**Compared paths** · fst/tests.rs:712–774 vs FST.java:730–736,847–861,1054–1070

**Commits** · `03b6c7c59`

- tests.rs L712 (`crates/lucene-codecs/src/fst/tests.rs#L712`) · M52733, M52734, M52735

