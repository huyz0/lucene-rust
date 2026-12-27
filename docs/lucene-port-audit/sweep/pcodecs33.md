# FST decoding and navigation

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs33-fst_integer_adapter_tests"></a>
## Fst integer adapter tests

Enumerates five keys with shared prefixes and suffixes in sorted order and checks positive integer outputs via typed lookup. Also seeks between four string-valued keys and beyond both ends, including exact hits and misses.

Four big-endian bytes per integer. Native BYTE4 arc ranges fall outside these fixtures.

**Compared paths** · fst/tests.rs:2365–2430 vs IntsRefFSTEnum.java:43–89,116–124

**Commits** · `cc4c87f55`, `03b6c7c59`

- tests.rs L2365 (`crates/lucene-codecs/src/fst/tests.rs#L2365`) · M52816, M52817

<a id="pcodecs33-fst_arc_properties"></a>
## Fst arc properties

Flags expose independent final and last states. Positive target means child arcs. Scalar label and address reads accompany borrowed slices for both output kinds.

No traversal or output copy by these getters.

**Compared paths** · fst.rs:147–149,592–623 vs FST.java:228–235,275–294,409–411,565–567

**Commits** · `f3c8b03b9`

- fst.rs L147 (`crates/lucene-codecs/src/fst.rs#L147`) · M52818, M52838, M52839, M52840, M52841, M52842, M52843, M52844, M52845

<a id="pcodecs33-fst_reverse_slice_reader"></a>
## Fst reverse slice reader

Starts at zero, sets absolute positions and subtracts signed skip lengths. Single-byte reads decrement the cursor. Bulk read checks one descending interval, borrows its bytes and traverses them in reverse.

Bounds enforced on access. Saturation and errors differ from Java array indexing at invalid positions.

**Compared paths** · fst.rs:173–244 vs ReverseBytesReader.java:24–53

**Commits** · `f3c8b03b9`, `e9eaa96de`

- fst.rs L173 (`crates/lucene-codecs/src/fst.rs#L173`) · M52819, M52820, M52821, M52822, M52823, M52824, M52825

<a id="pcodecs33-fst_cursor_varints"></a>
## Fst cursor varints

Assembles low seven-bit groups while continuation bits remain, limiting reverse reads to five bytes for integers and ten for longs. Java loops until the marker clears.

Guards bound malformed runs without checking canonical high bits. Byte-output reader only.

**Compared paths** · fst.rs:252–310 vs DataInput.java:127–135,205–213

**Commits** · `f3c8b03b9`, `eb76a889c`

- fst.rs L252 (`crates/lucene-codecs/src/fst.rs#L252`) · M52826, M52827

<a id="pcodecs33-fst_byte_output_io"></a>
## Fst byte output io

Signed length must fit the reverse cursor before a read or skip. Skip adjusts position in constant time. Read allocates a byte vector and fills it in logical order.

Empty outputs need no payload allocation. The separate typed reader handles other output types.

**Compared paths** · fst.rs:312–350 vs ByteSequenceOutputs.java:121–140

**Commits** · `f3c8b03b9`, `eb76a889c`, `e9eaa96de`

- fst.rs L312 (`crates/lucene-codecs/src/fst.rs#L312`) · M52828, M52829, M52830

<a id="pcodecs33-fst_presence_rank"></a>
## Fst presence rank

Computes bitmap length with widened arithmetic. Test reads one byte. Rank counts preceding bits, masking low bits of a partial byte. Whole-byte counting runs over a borrowed slice in chunks.

Prefix rank work depends on label distance from the first arc.

**Compared paths** · fst.rs:355–422 vs FST.java:354–380,573–576 and BitTableUtil.java:38–91

**Commits** · `97863170d`, `e9eaa96de`

- fst.rs L355 (`crates/lucene-codecs/src/fst.rs#L355`) · M52831, M52832, M52833, M52834

<a id="pcodecs33-fst_presence_neighbors"></a>
## Fst presence neighbors

Masks the current byte and scans over zero bytes for strict successor or predecessor. Leading and trailing zeros identify the neighbor. A negative skip reverses the reader direction for predecessor search.

Worst case proportional to the byte gap. Initial successor accepts −1. A missing neighbor uses a negative sentinel.

**Compared paths** · fst.rs:432–515 vs BitTableUtil.java:107–157

**Commits** · `97863170d`, `c6e8ed1a7`

- fst.rs L432 (`crates/lucene-codecs/src/fst.rs#L432`) · M52835, M52836

<a id="pcodecs33-fst_sequence_add"></a>
## Fst sequence add

Two nonempty slices use one allocation sized to the combined length. The one-sided cases copy the populated slice, where Java can return its existing reference.

Used for cumulative outputs on the traversal stack. Direct byte lookup extends an accumulator separately.

**Compared paths** · fst.rs:519–534 vs ByteSequenceOutputs.java:96–113

**Commits** · `f3c8b03b9`, `6d87ed7e9`

- fst.rs L519 (`crates/lucene-codecs/src/fst.rs#L519`) · M52837

<a id="pcodecs33-fst_body_ownership"></a>
## Fst body ownership

Owned and borrowed representations expose a common byte slice and cheap metadata and reverse cursor access. The internal parts constructor combines existing metadata with a borrowed body.

Caller supplies a matching body when bypassing parsing.

**Compared paths** · fst.rs:690–695,909–914,924–937 vs FST.java:419–441,514–516,1148–1151

**Commits** · `188c067de`, `31cb1cb9a`, `f3c8b03b9`

- fst.rs L690 (`crates/lucene-codecs/src/fst.rs#L690`) · M52847, M52852, M52854, M52855, M52856

<a id="pcodecs33-fst_metadata_and_load"></a>
## Fst metadata and load

Checks header version and input type, bounds empty output length and decodes its reversed serialization. Reads root address and body size, then copies the payload, borrows the next slice or borrows at a separate body offset.

Empty-output metadata is owned even in borrowed mode. Loading does not walk all nodes.

**Compared paths** · fst.rs:723–902 vs FST.java:419–441,455–494 and OnHeapFSTStore.java:39–81

**Commits** · `188c067de`, `ee9ad583c`, `eb76a889c`

- fst.rs L723 (`crates/lucene-codecs/src/fst.rs#L723`) · M52848, M52849, M52850, M52851

<a id="pcodecs33-fst_input_label"></a>
## Fst input label

BYTE1 and BYTE2 decode unsigned labels. BYTE2 swaps for pre-little-endian formats. BYTE4 reads a variable integer and refuses negative values.

END_LABEL is synthetic and absent from the wire label alphabet.

**Compared paths** · fst.rs:949–983 vs FST.java:546–562

**Commits** · `f3c8b03b9`, `fd8523062`

- fst.rs L949 (`crates/lucene-codecs/src/fst.rs#L949`) · M52857

<a id="pcodecs33-fst_node_bounds"></a>
## Fst node bounds

The corruption helper centralizes error creation. Array headers require positive counts and strides. Widened arithmetic checks byte span and the exclusive end of implied labels against per-type limits.

Direct addressing distinguishes logical range and physical presence. Java uses relative lookup indices for implied labels.

**Compared paths** · fst.rs:633–635,996–1058 vs FST.java:718–742,1035–1090

**Commits** · `eb76a889c`

- fst.rs L633 (`crates/lucene-codecs/src/fst.rs#L633`) · M52846, M52858, M52859, M52860

<a id="pcodecs33-fst_virtual_root"></a>
## Fst virtual root

Starts at the metadata root with a last arc. Empty-key acceptance adds the final flag independently of whether the output has bytes. Nonempty final output is owned by the synthetic arc.

Java assigns the metadata output by reference.

**Compared paths** · fst.rs:1061–1076 vs FST.java:590–609

**Commits** · `f3c8b03b9`

- fst.rs L1061 (`crates/lucene-codecs/src/fst.rs#L1061`) · M52861

<a id="pcodecs33-fst_decode_target"></a>
## Fst decode target

Derives or reads the label, opens flagged normal and final outputs, then distinguishes terminal nodes, implicit next-node targets and explicit addresses. To locate an implicit target it skips siblings or computes the fixed array extent.

List work grows with remaining siblings. Direct array extent uses count of present bits.

**Compared paths** · fst.rs:1080–1177 vs FST.java:936–984,1122–1146

**Commits** · `f3c8b03b9`, `97863170d`, `2607740eb`

- fst.rs L1080 (`crates/lucene-codecs/src/fst.rs#L1080`) · M52862, M52863

<a id="pcodecs33-fst_ranked_slots"></a>
## Fst ranked slots

Records the presence pointer before skipping the table. Reads a slot by rank while keeping the logical label offset. Last uses total set bits minus one and range minus one.

The final label is present in a valid direct node. Count work spans the bitmap.

**Compared paths** · fst.rs:1184–1230,1546–1567 vs FST.java:582–587,862–893

**Commits** · `97863170d`, `c6e8ed1a7`

- fst.rs L1184 (`crates/lucene-codecs/src/fst.rs#L1184`) · M52864, M52865, M52872

<a id="pcodecs33-fst_binary_arc_search"></a>
## Fst binary arc search

Probes explicit labels by fixed-stride offsets using unsigned midpoints. Lookup decodes a matching slot. The enumeration variant starts at the current slot and encodes a miss as −1 minus insertion position to recover a strict predecessor.

Logarithmic probes per node plus output decode on selection. The first slot can already be the correct predecessor.

**Compared paths** · fst.rs:1242–1305,1512–1523,1733–1803 vs FST.java:832–840,1054–1079, Util.java:903–927 and FSTEnum.java:541–555

**Commits** · `d6943930c`, `c6e8ed1a7`, `eb76a889c`

- fst.rs L1242 (`crates/lucene-codecs/src/fst.rs#L1242`) · M52866, M52870, M52876, M52877

<a id="pcodecs33-fst_direct_arc_search"></a>
## Fst direct arc search

Checks logical range and presence before computing rank for an exact label. For a floor search, takes the last arc above range or finds the preceding bit and recomputes rank on movement.

Rank scans bytes before the selected label. In-range holes avoid rank on exact misses.

**Compared paths** · fst.rs:1318–1351,1807–1841 vs FST.java:1035–1054 and FSTEnum.java:501–520

**Commits** · `97863170d`, `c6e8ed1a7`

- fst.rs L1318 (`crates/lucene-codecs/src/fst.rs#L1318`) · M52867, M52878

<a id="pcodecs33-fst_continuous_arc_search"></a>
## Fst continuous arc search

Every index is present, so subtraction yields a slot in constant time. The lookup seeds the previous index for the shared advancing decoder. Strict floor selects the prior slot or the final one beyond the range.

Checked header, byte extent and label range precede reads. No presence vector.

**Compared paths** · fst.rs:1368–1400,1527–1541,1571–1576,1845–1871 vs FST.java:847–854,896–898,1080–1091 and FSTEnum.java:523–539

**Commits** · `2607740eb`, `c6e8ed1a7`, `eb76a889c`

- fst.rs L1368 (`crates/lucene-codecs/src/fst.rs#L1368`) · M52868, M52871, M52873, M52879

<a id="pcodecs33-fst_arc_dispatch"></a>
## Fst arc dispatch

Handles an accepted prefix as a synthetic end arc. Otherwise dispatches by node type. The variable list stops on equality, larger label or last flag and skips intervening outputs and targets. The byte adapter opens a new cursor for one step.

List scans scale with sibling count. Lookup on a terminal node has no real outgoing arc.

**Compared paths** · fst.rs:919–922,1418–1491 vs FST.java:1010–1120

**Commits** · `f3c8b03b9`, `31cb1cb9a`

- fst.rs L919 (`crates/lucene-codecs/src/fst.rs#L919`) · M52853, M52869

<a id="pcodecs33-fst_boundary_arc_navigation"></a>
## Fst boundary arc navigation

Last-target navigation returns a virtual end at a final leaf, otherwise jumps to the last slot or skips list entries. Peeking after a virtual end parses the next header. Ordinary peeks read the next label or infer it by arithmetic or bit search.

Peeking requires a nonlast arc and preserves its fields. Sparse next-label cost depends on bitmap gaps.

**Compared paths** · fst.rs:1582–1725 vs FST.java:617–681,780–830

**Commits** · `c6e8ed1a7`, `eb76a889c`

- fst.rs L1582 (`crates/lucene-codecs/src/fst.rs#L1582`) · M52874, M52875

<a id="pcodecs33-fst_arc_iteration"></a>
## Fst arc iteration

Starts a node by setting array indices or a linked position, advances by stride, next set bit or next address, and emits an accepted prefix ahead of its continuations. Transition after a synthetic end resumes at its saved node.

Rust returns a new arc for ordinary advance via a clone. Java can mutate the current arc in place.

**Compared paths** · fst.rs:1890–2044 vs FST.java:693–748,767–777,901–929

**Commits** · `6d87ed7e9`, `97863170d`, `2607740eb`

- fst.rs L1890 (`crates/lucene-codecs/src/fst.rs#L1890`) · M52880, M52881, M52882, M52883

<a id="pcodecs33-fst_iterator_views"></a>
## Fst iterator views

Byte enumeration requires BYTE1. Raw label enumeration accepts each input alphabet. The integer adapter wraps the byte traversal to read keys serialized as groups of four bytes.

These constructors set up traversal state. Representation-specific key reconstruction occurs later.

**Compared paths** · fst.rs:2050–2080 vs BytesRefFSTEnum.java:40–62 and IntsRefFSTEnum.java:43–57

**Commits** · `6d87ed7e9`, `fd8523062`, `cc4c87f55`

- fst.rs L2050 (`crates/lucene-codecs/src/fst.rs#L2050`) · M52884, M52885, M52886

<a id="pcodecs33-fst_lookup_accumulator"></a>
## Fst lookup accumulator

Byte keys and integer labels share an exact traversal. A missing arc fails immediately. Only a final arc contributes the final output and yields a result. The standalone exact seeks delegate to lookup without changing enumerator position.

Confirmed by cache and conjunction. For 4096 nested prefixes of repeated a, with an equal-length output of repeated byte 1, fst_compiler.rs:817–864 pushes one byte per arc. A longest-key lookup grows one output vector. Java ByteSequenceOutputs.java:96–110 allocates 8390655 cumulative bytes in joined prefixes of lengths 2 through 4096. This excludes compiling and decoding individual arcs.

**Compared paths** · fst.rs:2087–2162 vs Util.java:47–95 and ByteSequenceOutputs.java:96–113

**Commits** · `f3c8b03b9`, `c6e8ed1a7`, `fd8523062`, `379a21199`, `e9eaa96de`

- fst.rs L2087 (`crates/lucene-codecs/src/fst.rs#L2087`) · M52887, M52888, M52889, M52890, M52891

<a id="pcodecs33-fst_enumerator_state"></a>
## Fst enumerator state

Initializes the synthetic root and an empty accumulated output. Arc and output vectors grow by depth and reuse existing slots. A real descent must target an address strictly below the containing node, consistent with bottom-up construction.

The descending address check guards traversal of malformed cycles. Live bytes also depend on the size of the cumulative outputs stored at each depth.

**Compared paths** · fst.rs:2221–2292 vs FSTEnum.java:31–56,686–725,749–755

**Commits** · `6d87ed7e9`, `eb76a889c`

- fst.rs L2221 (`crates/lucene-codecs/src/fst.rs#L2221`) · M52892, M52893, M52894, M52895

