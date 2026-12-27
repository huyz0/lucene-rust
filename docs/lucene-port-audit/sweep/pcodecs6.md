# Bit vectors and BKD spill

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs6-pcodecs6-bit-format"></a>
## Pcodecs6 bit format

The format exposes fixed dimension ceiling 1024, standard graph defaults 16 and 100, matching name and rendering. The shared connection validator accepts 1 in the pinned release. Beam and connection checks are constant time.

The two-argument constructor has no Java worker or executor settings.

**Compared paths** · bitvectors/mod.rs:188–252, hnsw.rs:91–102, HnswBitVectorsFormat.java:60–135,160–173

**Commits** · `caee20625`, `15e7c6fc0`, `f52e66566`

- mod.rs L188 (`crates/lucene-codecs/src/bitvectors/mod.rs#L188`) · M50761, M50762, M50763, M50764, M50765, M50766

<a id="pcodecs6-pcodecs6-bit-write"></a>
## Pcodecs6 bit write

After BYTE validation Rust writes flat files, reopens them and builds an ordinal graph per eligible field using the Hamming scorer. Java switches from buffering to graph replay when enough vectors arrive. Both use the graph threshold.

Standalone byte-oriented Rust flush path. Merge seeding and a sorted flush map are outside this API.

**Compared paths** · bitvectors/mod.rs:265–323, HnswBitVectorsFormat.java:139–148,183–203, Lucene99HnswVectorsWriter.java:714–724,802–836

**Commits** · `caee20625`

- mod.rs L265 (`crates/lucene-codecs/src/bitvectors/mod.rs#L265`) · M50767

<a id="pcodecs6-pcodecs6-bit-reader"></a>
## Pcodecs6 bit reader

Format open delegates to paired flat and graph readers. Counts come from the graph field entry and byte values from the flat reader. Field lookup uses numbers where Java resolves names.

Borrowed file slices supplied by callers. No automatic writer selection inferred.

**Compared paths** · bitvectors/mod.rs:329–377, HnswBitVectorsFormat.java:151–157, Lucene99HnswVectorsReader.java:291–303,435–437

**Commits** · `caee20625`, `847767c22`

- mod.rs L329 (`crates/lucene-codecs/src/bitvectors/mod.rs#L329`) · M50768, M50769, M50770, M50771

<a id="pcodecs6-pcodecs6-bit-search"></a>
## Pcodecs6 bit search

XOR population counts give normalized similarities regardless of declared metric. Search selects graph or exhaustive work by size and filter cost, then remaps retained ordinals to documents. Java translates during collection.

Rust expects ordinal acceptance bits. Its scorer checks target width before the zero-hit shortcut.

**Compared paths** · bitvectors/mod.rs:386–404, hnsw_vectors.rs:1435–1595, Lucene99HnswVectorsReader.java:330–402, FlatBitVectorsScorer.java:61–96

**Commits** · `caee20625`

- mod.rs L386 (`crates/lucene-codecs/src/bitvectors/mod.rs#L386`) · M50772

<a id="pcodecs6-pcodecs6-bit-oracle"></a>
## Pcodecs6 bit oracle

Seeded random bytes populate evenly spaced document IDs. The reference exhaustively scores equal-bit fractions and sorts all hits by score then document before truncation.

Local oracle uses linear storage and comparison sorting. Tests do not simulate merge concurrency.

**Compared paths** · bitvectors/tests.rs:11–59, FlatBitVectorsScorer.java:66–96, Lucene99HnswVectorsReader.java:371–402

**Commits** · `caee20625`

- tests.rs L11 (`crates/lucene-codecs/src/bitvectors/tests.rs#L11`) · M50773, M50774, M50775, M50776

<a id="pcodecs6-pcodecs6-bit-contracts"></a>
## Pcodecs6 bit contracts

Checks names, defaults, maximum accepted parameters, invalid zero and upper-overflow cases and refusal of float vector inputs.

Boundary maxConn 1 is not exercised by these assertions.

**Compared paths** · bitvectors/tests.rs:62–109, HnswBitVectorsFormat.java:106–135,160–173,193–198

**Commits** · `caee20625`, `f52e66566`

- tests.rs L62 (`crates/lucene-codecs/src/bitvectors/tests.rs#L62`) · M50777, M50778

<a id="pcodecs6-pcodecs6-bit-recall"></a>
## Pcodecs6 bit recall

Small sparse and larger dense fields compare exhaustive branches exactly. Approximate hits are checked for score and order. A separate k=50 walk uses a tie-aware top-five score floor and aggregate 80 percent target.

Seeded sample. Oversampled recall is separate from direct k=5 recall.

**Compared paths** · bitvectors/tests.rs:112–176, Lucene99HnswVectorsReader.java:347–402, FlatBitVectorsScorer.java:73–76

**Commits** · `caee20625`

- tests.rs L112 (`crates/lucene-codecs/src/bitvectors/tests.rs#L112`) · M50779

<a id="pcodecs6-pcodecs6-bit-score-errors"></a>
## Pcodecs6 bit score errors

Fixtures exercise ordinal re-targeting, self and complementary scores, sparse document identity, invalid dimensions, unknown fields, mismatched suffix and a footer-byte change in each file.

Footer damage and identity checks cover selected reader errors only.

**Compared paths** · bitvectors/tests.rs:179–244, FlatBitVectorsScorer.java:44–59,73–95, Lucene99HnswVectorsReader.java:296–316

**Commits** · `caee20625`

- tests.rs L179 (`crates/lucene-codecs/src/bitvectors/tests.rs#L179`) · M50780, M50781

<a id="pcodecs6-pcodecs6-bkd-config"></a>
## Pcodecs6 bkd config

Checked construction bounds data and index dimensions and leaf size, then derives packed widths and adds four bytes per doc ID. Rust applies the 16-byte PointValues ceiling directly. Java BKDConfig itself only checks positivity for dimension width.

This covers checked configuration. Standard field limits also apply above the codec.

**Compared paths** · bkd_writer.rs:67–141, BKDConfig.java:56–110, PointValues.java:106–112

**Commits** · `5941fe446`

- bkd_writer.rs L67 (`crates/lucene-codecs/src/bkd_writer.rs#L67`) · M50782, M50783, M50784, M50785, M50786

<a id="pcodecs6-pcodecs6-bkd-prefix"></a>
## Pcodecs6 bkd prefix

Rust compares leading byte pairs until mismatch, proportional to common prefix length. Java dispatches to fixed-width XOR and leading-zero calculations for four and eight bytes.

Dimension widths bound the scan. No measured throughput inference.

**Compared paths** · bkd_writer.rs:146–150, BKDUtil.java:32–66

**Commits** · `5941fe446`

- bkd_writer.rs L148 (`crates/lucene-codecs/src/bkd_writer.rs#L148`) · M50787

<a id="pcodecs6-pcodecs6-bkd-doc-encoding"></a>
## Pcodecs6 bkd doc encoding

A linear scan computes extrema and strict ordering. Contiguous and dense sorted IDs precede delta16, version-gated grouped 21-bit, grouped 24-bit or raw 32-bit encoding. Partial groups have separate tails. Rust constructs branch-local scratch, Java reuses an array.

Assumes nonempty, valid leaf IDs at start offset zero. Version controls grouping.

**Compared paths** · bkd_writer.rs:179–273, DocIdsWriter.java:63–175

**Commits** · `5941fe446`, `ebc1194db`

- bkd_writer.rs L179 (`crates/lucene-codecs/src/bkd_writer.rs#L179`) · M50789

<a id="pcodecs6-pcodecs6-bkd-legacy24"></a>
## Pcodecs6 bkd legacy24

Eight 24-bit IDs are spliced into three long words, then tails write high short and low byte. Rust widens each group into a temporary vector. Java uses local variables.

Older BKD versions only. No compiler allocation claim.

**Compared paths** · bkd_writer.rs:277–297, DocIdsWriter.java:177–204

**Commits** · `5941fe446`

- bkd_writer.rs L277 (`crates/lucene-codecs/src/bkd_writer.rs#L277`) · M50790

<a id="pcodecs6-pcodecs6-bkd-bitwords"></a>
## Pcodecs6 bkd bitwords

Word-align the first ID, round up the represented span, write offset and count, then stream one word and intervening zeros at a time. Temporary state is constant.

Only reached for strictly increasing IDs with suitable density.

**Compared paths** · bkd_writer.rs:155–161,301–326, DocIdsWriter.java:206–237, FixedBitSet.java:88–91

**Commits** · `5941fe446`

- bkd_writer.rs L155 (`crates/lucene-codecs/src/bkd_writer.rs#L155`) · M50788, M50791

<a id="pcodecs6-pcodecs6-bkd-buffer"></a>
## Pcodecs6 bkd buffer

Mutable points have parallel document and fixed-stride value vectors. Access uses stride arithmetic and disjoint swaps exchange complete values. Java's buffered implementation permutes integer ordinals referencing paged bytes.

Depends on fixed-width inputs and synchronized vectors. Different move cost for wide points.

**Compared paths** · bkd_writer.rs:344–386, PointValuesWriter.java:61–102,225–271, MutablePointTreeReaderUtils.java:35–96

**Commits** · `5941fe446`, `690b512c4`

- bkd_writer.rs L344 (`crates/lucene-codecs/src/bkd_writer.rs#L344`) · M50792, M50793, M50794, M50795, M50796, M50797, M50798

<a id="pcodecs6-pcodecs6-bkd-heap"></a>
## Pcodecs6 bkd heap

A preallocated byte block holds packed-value plus big-endian ID records. Append increments a count, reads return slices or unsigned bytes, and swaps exchange the complete record. Java uses a reusable scratch record.

Allocation scales with configured capacity times record width. Callers provide valid offsets.

**Compared paths** · bkd_writer.rs:403–442, HeapPointWriter.java:41–110

**Commits** · `5941fe446`

- bkd_writer.rs L403 (`crates/lucene-codecs/src/bkd_writer.rs#L403`) · M50799, M50800, M50801, M50802, M50803, M50804

<a id="pcodecs6-pcodecs6-bkd-slice"></a>
## Pcodecs6 bkd slice

A shared mutable point store allows left and right ranges to reference the same heap writer after partitioning. Java PathSlice stores the writer reference directly.

Local reference counting and dynamic borrow checks apply to the Rust store.

**Compared paths** · bkd_writer.rs:457–469, BKDRadixSelector.java:110–122,584–585

**Commits** · `5941fe446`

- bkd_writer.rs L467 (`crates/lucene-codecs/src/bkd_writer.rs#L467`) · M50805

<a id="pcodecs6-pcodecs6-bkd-start"></a>
## Pcodecs6 bkd start

Constructor converts the heap budget to record capacity, requires room for at least a leaf, allocates document bits and bound buffers, and defers point storage. Count, finished flag and bounds are direct reads. Distinct documents require bitset cardinality.

Direct Java equivalent uses a tracking directory. Rust carries a deterministic selection seed.

**Compared paths** · bkd_writer.rs:530–580,624–636, BKDWriter.java:158–232,929–953

**Commits** · `5941fe446`, `dec2598cf`

- bkd_writer.rs L530 (`crates/lucene-codecs/src/bkd_writer.rs#L530`) · M50807, M50808, M50811, M50812, M50813

<a id="pcodecs6-pcodecs6-bkd-text-start"></a>
## Pcodecs6 bkd text start

The text writer supplies its dimension-adjusted heap limit. Taking points marks completion, transfers the store, closes it and returns one slice spanning actual points.

Text writer owns empty-input and repeated-finish checks.

**Compared paths** · bkd_writer.rs:585–612,640–652, simpletext/bkd_writer.rs:78–106,130–144, SimpleTextBKDWriter.java:128–172,637–655

**Commits** · `dec2598cf`

- bkd_writer.rs L585 (`crates/lucene-codecs/src/bkd_writer.rs#L585`) · M50809, M50814

<a id="pcodecs6-pcodecs6-bkd-partition-dim"></a>
## Pcodecs6 bkd partition dim

Optional callback replaces split selection. The normal scan first favors sufficiently underused, nonconstant dimensions, then compares unsigned maximum-minus-minimum spans with first tie retained.

Override must select an indexed dimension. Default work is linear in indexed width.

**Compared paths** · bkd_writer.rs:618–621,883–909, BKDWriter.java:1592–1620

**Commits** · `5941fe446`, `fbe0f2264`

- bkd_writer.rs L618 (`crates/lucene-codecs/src/bkd_writer.rs#L618`) · M50810, M50824

<a id="pcodecs6-pcodecs6-bkd-temp"></a>
## Pcodecs6 bkd temp

Rust lists existing names, increments a writer-local base36 suffix, creates output and records file names. The cleanup helper compares recorded names to a fresh list. Java uses directory temp creation and tracking.

Directory size affects lookup cost. Cleanup depends on the enclosing writer lifecycle.

**Compared paths** · bkd_writer.rs:485–497,659–693, OfflinePointWriter.java:42–54, FSDirectory.java:220–236, BKDWriter.java:1011–1021,1547–1555

**Commits** · `5941fe446`, `dec2598cf`

- bkd_writer.rs L485 (`crates/lucene-codecs/src/bkd_writer.rs#L485`) · M50806, M50815, M50816

<a id="pcodecs6-pcodecs6-bkd-store"></a>
## Pcodecs6 bkd store

Each partition writer receives at most half the record budget on heap. Offline append counts records, close writes a codec footer and checksum, and destroy removes the named file. Heap stores copy records into fixed slots.

The initial point writer has a separate full-budget threshold.

**Compared paths** · bkd_writer.rs:695–727,761–770, OfflinePointWriter.java:57–88,109–124, BKDRadixSelector.java:573–582

**Commits** · `5941fe446`

- bkd_writer.rs L695 (`crates/lucene-codecs/src/bkd_writer.rs#L695`) · M50817, M50818, M50819, M50821

<a id="pcodecs6-pcodecs6-bkd-offline"></a>
## Pcodecs6 bkd offline

Range checking excludes the footer. Rust opens a backing input then slices by record offsets, checking the footer on whole reads. Java advances a reusable buffer and verifies on close after consuming a whole-file reader.

Backing input may be owned or mapped depending on the Rust directory.

**Compared paths** · bkd_writer.rs:737–757, OfflinePointReader.java:59–103,107–155

**Commits** · `5941fe446`, `83d4d9810`

- bkd_writer.rs L737 (`crates/lucene-codecs/src/bkd_writer.rs#L737`) · M50820

<a id="pcodecs6-pcodecs6-bkd-append"></a>
## Pcodecs6 bkd append

Length and count checks precede store choice. First point initializes extrema, others update per indexed dimension. Rust stages packed bytes and big-endian ID into a record, then counts points and tracks valid doc IDs.

Heap or disk choice uses the declared upper bound. Caller supplies in-range IDs.

**Compared paths** · bkd_writer.rs:777–826, BKDWriter.java:222–268, HeapPointWriter.java:64–77, OfflinePointWriter.java:57–71

**Commits** · `5941fe446`

- bkd_writer.rs L777 (`crates/lucene-codecs/src/bkd_writer.rs#L777`) · M50822

<a id="pcodecs6-pcodecs6-bkd-finish"></a>
## Pcodecs6 bkd finish

Finish rejects repeated completion, returns early with zero points, closes the active writer and reserves leaf and split metadata before recursive construction. The returned plan carries leaf offsets for index emission. Java builds monotonic packed offsets.

Plan storage depends on leaf count. Output data ownership differs from Java IndexOutput.

**Compared paths** · bkd_writer.rs:832–878, BKDWriter.java:930–1034

**Commits** · `5941fe446`

- bkd_writer.rs L832 (`crates/lucene-codecs/src/bkd_writer.rs#L832`) · M50823

<a id="pcodecs6-pcodecs6-bkd-build"></a>
## Pcodecs6 bkd build

Leaves compute dimension prefixes, count leading suffix byte diversity, sort the least diverse dimension, calculate adjacent distinctness and emit IDs then values. Internal nodes refresh selected bounds periodically, partition, record splits and recurse left before right while tracking per-axis depth.

Balanced recursion, repeated partition work and leaf sorting. Rust stages leaf values and IDs separately.

**Compared paths** · bkd_writer.rs:914–1072, BKDWriter.java:1922–2118

**Commits** · `5941fe446`

- bkd_writer.rs L914 (`crates/lucene-codecs/src/bkd_writer.rs#L914`) · M50825

<a id="pcodecs6-pcodecs6-bkd-load-leaf"></a>
## Pcodecs6 bkd load leaf

Heap slices keep their original start and end. An offline leaf is copied record by record into a fresh heap block, its file destroyed, then exposed at start zero.

The copying branch expects the offline store to belong to this partition.

**Compared paths** · bkd_writer.rs:1078–1099, BKDWriter.java:1623–1635,1945–1955

**Commits** · `5941fe446`, `83d4d9810`

- bkd_writer.rs L1078 (`crates/lucene-codecs/src/bkd_writer.rs#L1078`) · M50826

<a id="pcodecs6-pcodecs6-bkd-refresh"></a>
## Pcodecs6 bkd refresh

Every fourth split below the root with more than two indexed dimensions can recompute exact extrema. Rust takes an owned contiguous snapshot of heap or offline records. Java scans through a PointReader.

Linear work in selected record bytes. This concerns the add and finish path.

**Compared paths** · bkd_writer.rs:1008–1018,1104–1144, BKDWriter.java:1878–1916,2025–2039

**Commits** · `5941fe446`, `83d4d9810`

- bkd_writer.rs L1104 (`crates/lucene-codecs/src/bkd_writer.rs#L1104`) · M50827, M50828

<a id="pcodecs6-pcodecs6-bkd-balance"></a>
## Pcodecs6 bkd balance

Leading-zero arithmetic identifies the last full level. Assign half the full leaves and as many remaining leaves as fit to the left subtree in constant time.

Only called for inner nodes.

**Compared paths** · bkd_writer.rs:1150–1157, BKDWriter.java:877–893

**Commits** · `5941fe446`

- bkd_writer.rs L1150 (`crates/lucene-codecs/src/bkd_writer.rs#L1150`) · M50829

<a id="pcodecs6-pcodecs6-bkd-radix-key"></a>
## Pcodecs6 bkd radix key

The key comprises split dimension, data-only dimensions and big-endian doc ID. Prefix-aware offsets select remaining dimension or record suffix bytes. Swaps act on whole points.

Excluded indexed dimensions do not break ties. Prefix may extend into the suffix.

**Compared paths** · bkd_writer.rs:1174–1186,1254–1257, BKDRadixSelector.java:66–79,415–429,490–504

**Commits** · `5941fe446`

- bkd_writer.rs L1174 (`crates/lucene-codecs/src/bkd_writer.rs#L1174`) · M50830, M50831, M50837

<a id="pcodecs6-pcodecs6-bkd-pivot"></a>
## Pcodecs6 bkd pivot

Fallback comparisons conditionally compare the split dimension before comparing data and ID suffixes. Rust stages both parts on pivot change. Java can omit copying exhausted dimension bytes.

Pivot comparisons preserve unsigned order. Cost scales with equal leading bytes.

**Compared paths** · bkd_writer.rs:1204–1247, BKDRadixSelector.java:431–470,507–544

**Commits** · `5941fe446`

- bkd_writer.rs L1204 (`crates/lucene-codecs/src/bkd_writer.rs#L1204`) · M50832, M50833, M50834, M50835, M50836

<a id="pcodecs6-pcodecs6-bkd-select-sort"></a>
## Pcodecs6 bkd select sort

Selection and sorting skip the known prefix and use radix operations with introselect or introsort fallback keyed by remaining bytes. Selection copies the split value at the requested rank.

Seeded shuffle fallback can change tie order relative to unseeded Java.

**Compared paths** · bkd_writer.rs:1262–1345, BKDRadixSelector.java:408–484,488–549

**Commits** · `5941fe446`

- bkd_writer.rs L1262 (`crates/lucene-codecs/src/bkd_writer.rs#L1262`) · M50838, M50839

<a id="pcodecs6-pcodecs6-bkd-partition"></a>
## Pcodecs6 bkd partition

Heap partition returns two ranges over a shared writer. Offline partition allocates child stores by side count, invokes histogram partitioning, closes stores and returns independent zero-based slices.

Half-budget threshold applies independently to each side. Histogram internals are separate declarations.

**Compared paths** · bkd_writer.rs:1352–1417, BKDRadixSelector.java:96–134,573–585

**Commits** · `5941fe446`

- bkd_writer.rs L1352 (`crates/lucene-codecs/src/bkd_writer.rs#L1352`) · M50840

