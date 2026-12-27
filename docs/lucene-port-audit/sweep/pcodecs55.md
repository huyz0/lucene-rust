# Point reader and tree fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs55-pc55_empty_merge"></a>
## Pc55 empty merge

Open triples produced by both merge modes for no fields and one empty source with a positive point-count estimate. Require zero field entries and three files larger than a footer.

This checks operation-level empty output separately from rejecting empty flush fields.

**Compared paths** · points/tests.rs:619–644 ↔ Lucene90PointsWriter.java:198–216,293–319

**Commits** · `276351589`, `03b6c7c59`

- tests.rs L619 (`crates/lucene-codecs/src/points/tests.rs#L619`) · M54581

<a id="pcodecs55-pc55_generic_sort"></a>
## Pc55 generic sort

Send unsorted one-dimensional values 9, 1, 5, 5 with a repeated document through generic merge. Verify count and the multiset of document/value pairs.

The fixture sorts results by document before comparison, removing the evidence of value order.

**Compared paths** · points/tests.rs:647–684 ↔ Lucene90PointsWriter.java:198–218,293, BKDWriter.java:606–639

**Commits** · `276351589`, `03b6c7c59`

- tests.rs L647 (`crates/lucene-codecs/src/points/tests.rs#L647`) · M54582

<a id="pcodecs55-pc55_open_tests"></a>
## Pc55 open tests

Open an empty field directory, reject a different segment ID and require the illegal-number error for a negative nonterminator.

The synthetic empty triple has zero recorded lengths for nonempty files. W0260 covers that discrepancy.

**Compared paths** · points/tests.rs:687–728 ↔ Lucene90PointsReader.java:65–86,92–121

**Commits** · `ac48e734c`, `03b6c7c59`

- tests.rs L687 (`crates/lucene-codecs/src/points/tests.rs#L687`) · M54583, M54584, M54585

<a id="pcodecs55-pc55_single"></a>
## Pc55 single

Flip the sign bit and write a big-endian long key. Verify shape and point pairs from one continuous leaf and a singleton.

Model and output are compared by document for the longer case.

**Compared paths** · points/tests.rs:730–770,871–889 ↔ NumericUtils.java:200–205, BKDWriter.java:606–638, DocIdsWriter.java:84–91

**Commits** · `4f9b072e8`, `03b6c7c59`

- tests.rs L730 (`crates/lucene-codecs/src/points/tests.rs#L730`) · M54586, M54587, M54590

<a id="pcodecs55-pc55_gaps"></a>
## Pc55 gaps

Round-trip 20 ascending IDs skipping multiples of three. Check counts and each decoded point.

The current writer uses a dense bitset for this span. The fixture comment naming 32-bit raw IDs predates the writer replacement.

**Compared paths** · points/tests.rs:773–805 ↔ DocIdsWriter.java:84–103,169,243–264

**Commits** · `4f9b072e8`, `03b6c7c59`

- tests.rs L773 (`crates/lucene-codecs/src/points/tests.rs#L773`) · M54588

<a id="pcodecs55-pc55_multi_field"></a>
## Pc55 multi field

Write two field numbers with different widths and overlapping file access, then compare the per-field documents and bytes independently.

Both numbers are distinct. W0260 addresses duplicate numbers.

**Compared paths** · points/tests.rs:808–868 ↔ Lucene90PointsReader.java:100–108,136–145, BKDWriter.java:455–465

**Commits** · `4f9b072e8`, `03b6c7c59`

- tests.rs L808 (`crates/lucene-codecs/src/points/tests.rs#L808`) · M54589

<a id="pcodecs55-pc55_leaf_shapes"></a>
## Pc55 leaf shapes

Verify counts and flattened points with two full leaves, many leaves, and nine points split over three leaves of capacity four.

The larger input keeps 200 of 300 IDs and forms 50 full leaves despite the 173-point comment. The nine-point input includes a short leaf.

**Compared paths** · points/tests.rs:892–964,1356–1386 ↔ BKDReader.java:526–551, BKDWriter.java:606–638

**Commits** · `0bebe93af`, `03b6c7c59`

- tests.rs L892 (`crates/lucene-codecs/src/points/tests.rs#L892`) · M54591, M54592, M54608

<a id="pcodecs55-pc55_nd_roundtrip"></a>
## Pc55 nd roundtrip

Round-trip two- and three-dimensional keys, covering different coordinate ranges, ID density, widths and leaf capacities.

Checks counts and reconstructed points by document. The exact split sequence is unobserved.

**Compared paths** · points/tests.rs:967–1009,1247–1292 ↔ BKDWriter.java:524–584,1592–1626, BKDReader.java:818–861

**Commits** · `e29f6bdc0`, `03b6c7c59`

- tests.rs L967 (`crates/lucene-codecs/src/points/tests.rs#L967`) · M54593, M54606

<a id="pcodecs55-pc55_selective"></a>
## Pc55 selective

Give the data-only third dimension a wider range than the two indexed dimensions. Require four-byte bounds and complete six-byte point recovery.

This verifies selective storage and decoding. It does not test query validation on this shape.

**Compared paths** · points/tests.rs:1295–1353 ↔ BKDConfig.java:97–105, BKDWriter.java:1592–1626, BKDReader.java:77–90

**Commits** · `f82d3f5fc`, `03b6c7c59`

- tests.rs L1295 (`crates/lucene-codecs/src/points/tests.rs#L1295`) · M54607

<a id="pcodecs55-pc55_tree"></a>
## Pc55 tree

Walk nodes left-first, check root bounds, child outer faces, all leaf values against their cells, and document sequence against a flat decode. Check the total node count and unknown field handling.

The collector copies values for inspection and ignores ID-only calls. The fixture does not independently reconstruct every internal split plane.

**Compared paths** · points/tests.rs:1014–1101,1237–1243 ↔ PointValues.java:249–276, BKDReader.java:619–650

**Commits** · `71b85606f`, `03b6c7c59`

- tests.rs L1014 (`crates/lucene-codecs/src/points/tests.rs#L1014`) · M54594, M54595, M54596, M54603, M54604, M54605

<a id="pcodecs55-pc55_foreign"></a>
## Pc55 foreign

Try a root and child from another reader against absent and incompatible fields, including the same packed width with different dimensions. Verify the original reader still navigates.

Rust passes explicit nodes back to a reader. Java keeps traversal state on the tree itself. The fixture uses different field shapes.

**Compared paths** · points/tests.rs:1104–1158 ↔ BKDReader.java:310–337, PointValues.java:249–276

**Commits** · `9cadb54e4`, `03b6c7c59`

- tests.rs L1104 (`crates/lucene-codecs/src/points/tests.rs#L1104`) · M54597

<a id="pcodecs55-pc55_count_guard"></a>
## Pc55 count guard

Require refusal of the one-dimensional counting shortcut for a two-dimensional field where leaf comparisons may produce ID batches.

The check concerns the specialized count route. General multidimensional intersection remains available.

**Compared paths** · points/tests.rs:1161–1180 ↔ BKDReader.java:836–861, PointRangeQuery.java:364–383

**Commits** · `9cadb54e4`, `03b6c7c59`

- tests.rs L1161 (`crates/lucene-codecs/src/points/tests.rs#L1161`) · M54598

<a id="pcodecs55-pc55_leaf_box"></a>
## Pc55 leaf box

Force tree cells to cross and return each relation for a tighter leaf box. Check one extra comparison per leaf and the resulting ID-only or full-value callback counts.

The visitor distinguishes tighter boxes by absence from the set of tree cells. Equal cell and leaf bounds would not distinguish the two.

**Compared paths** · points/tests.rs:1183–1231 ↔ BKDReader.java:836–861

**Commits** · `71b85606f`, `03b6c7c59`

- tests.rs L1183 (`crates/lucene-codecs/src/points/tests.rs#L1183`) · M54599, M54600, M54601, M54602

<a id="pcodecs55-pc55_threshold"></a>
## Pc55 threshold

Use four and five points with a leaf maximum of four, requiring one and two leaves respectively plus complete point recovery.

The flattened comparison does not assert the exact occupancy of each of the two leaves.

**Compared paths** · points/tests.rs:1389–1454 ↔ BKDWriter.java:606–638, BKDReader.java:526–551

**Commits** · `e088fa4cf`, `03b6c7c59`

- tests.rs L1389 (`crates/lucene-codecs/src/points/tests.rs#L1389`) · M54609, M54610

<a id="pcodecs55-pc55_degenerate"></a>
## Pc55 degenerate

Check multiple leaves containing constant two-dimensional values or variation only in the last of three dimensions.

The assertions verify recovery and leaf counts. They cannot identify every split dimension.

**Compared paths** · points/tests.rs:1457–1523 ↔ BKDWriter.java:1592–1626,1787,2039

**Commits** · `e088fa4cf`, `03b6c7c59`

- tests.rs L1457 (`crates/lucene-codecs/src/points/tests.rs#L1457`) · M54611, M54612

<a id="pcodecs55-pc55_writer_guards"></a>
## Pc55 writer guards

Exercise short, empty and overlong packed arrays, an empty field, invalid indexed dimensions, wrong individual width and an oversized dimension.

Rust validates both its flat writer input and the Java indexing width ceiling. Java BKDConfig by itself only requires a positive width.

**Compared paths** · points/tests.rs:1526–1622,1840–1854 ↔ BKDConfig.java:58–83,97–105, PointValues.java:107–113

**Commits** · `ed17246aa`, `4f9b072e8`, `f82d3f5fc`, `eb76a889c`, `03b6c7c59`

- tests.rs L1526 (`crates/lucene-codecs/src/points/tests.rs#L1526`) · M54613, M54614, M54615, M54616, M54617, M54628

<a id="pcodecs55-pc55_segment_id"></a>
## Pc55 segment id

Require a freshly written point triple to fail open with a different ID.

One mismatching expected ID does not isolate the check on each file.

**Compared paths** · points/tests.rs:1625–1636 ↔ Lucene90PointsReader.java:65–86,92–99

**Commits** · `4f9b072e8`, `03b6c7c59`

- tests.rs L1625 (`crates/lucene-codecs/src/points/tests.rs#L1625`) · M54618

<a id="pcodecs55-pc55_leaf_errors"></a>
## Pc55 leaf errors

Feed invalid counts, negative or overwide prefixes, a compressed dimension filled by its prefix and a negative run after a valid one. Check diagnostics.

Explicit Rust limits guard allocations and indexing. No Java exception identity claim.

**Compared paths** · points/tests.rs:1649–1739 ↔ BKDReader.java:638–670,829–835,867–879,973–997

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L1649 (`crates/lucene-codecs/src/points/tests.rs#L1649`) · M54619, M54620, M54621, M54622

<a id="pcodecs55-pc55_doc_headers"></a>
## Pc55 doc headers

Probe negative and excessive bitset lengths, an oversized word offset and five encodings with too few bytes.

Checks rejection ahead of large reservations.

**Compared paths** · points/tests.rs:1745–1774,1792–1805 ↔ DocIdsWriter.java:243–267,279–316,342–365

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L1745 (`crates/lucene-codecs/src/points/tests.rs#L1745`) · M54623, M54625

<a id="pcodecs55-pc55_bpv21"></a>
## Pc55 bpv21

Require zero extension of the high 22 bits in a three-document word, matching Java unsigned shift by 42.

A set top bit is outside normal 21-bit writer data.

**Compared paths** · points/tests.rs:1781–1787 ↔ DocIdsWriter.java:342–365

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L1781 (`crates/lucene-codecs/src/points/tests.rs#L1781`) · M54624

<a id="pcodecs55-pc55_depth"></a>
## Pc55 depth

Cap initial pointer capacity by packed bytes plus one and reject node-number overflow on a deep path.

Java navigates an index slice. The Rust capacity probe tests a helper directly.

**Compared paths** · points/tests.rs:1810–1833 ↔ BKDReader.java:310–324,512–516,739–746

**Commits** · `eb76a889c`, `03b6c7c59`

- tests.rs L1810 (`crates/lucene-codecs/src/points/tests.rs#L1810`) · M54626, M54627

<a id="pcodecs55-pc55_packed_votes"></a>
## Pc55 packed votes

Assemble delta-16 and packed 21-bit ID blocks at 14 counts, including duplicates and tails. Check ordered decoding, sorted membership with multiplicity, full consumption and one-byte truncation rejection.

The raw-32 marker checks fallback without consuming input. The failure destination starts empty.

**Compared paths** · points/tests.rs:1857–1900 ↔ DocIdsWriter.java:315–365,443–467

**Commits** · `4defc30d8`

- tests.rs L1857 (`crates/lucene-codecs/src/points/tests.rs#L1857`) · M54629

<a id="pcodecs55-pc55_unordered_inside"></a>
## Pc55 unordered inside

Accept only bulk callbacks for included cells and compare sorted IDs for two strides over 2000 points.

Both inputs select 21-bit packing. A lower bound of four callbacks cannot establish exactly one per leaf.

**Compared paths** · points/tests.rs:1906–1958 ↔ PointValues.java:289–320,354–365, BKDReader.java:587–607, DocIdsWriter.java:443–467

**Commits** · `cea55bc79`

- tests.rs L1906 (`crates/lucene-codecs/src/points/tests.rs#L1906`) · M54630, M54631, M54632, M54633, M54634, M54635

<a id="pcodecs55-pc55_unordered_cross"></a>
## Pc55 unordered cross

Force a crossing relation while allowing unordered IDs and verify the document-dependent value on 511 callbacks per stride.

The formula and count leave whole-pair duplicates or substitutions unchecked.

**Compared paths** · points/tests.rs:1961–1998 ↔ PointValues.java:320–338,354–374, BKDReader.java:619–652

**Commits** · `4defc30d8`

- tests.rs L1961 (`crates/lucene-codecs/src/points/tests.rs#L1961`) · M54636, M54637, M54638, M54639, M54640

<a id="pcodecs55-pc55_config"></a>
## Pc55 config

Bound data and indexed dimensions and leaf capacity, then compute full and indexed strides. Rust rejects signed product overflow before allocation.

The usual 16-byte limit applies on indexing. Low-level readers follow BKDConfig and accept wider positive dimensions subject to available metadata.

**Compared paths** · points.rs:153–155,194–248,282–296 ↔ BKDConfig.java:37–40,58–83,97–105

**Commits** · `ac48e734c`, `eb76a889c`

- points.rs L153 (`crates/lucene-codecs/src/points.rs#L153`) · M54641, M54642, M54643, M54644

<a id="pcodecs55-pc55_subtree"></a>
## Pc55 subtree

Double to extreme descendant leaves, account for different depths and substitute the true final leaf size. O(tree height) arithmetic without reading file bytes.

Supported versions 9 and 10 use the unbalanced formula. Rust widens intermediates. Two signed 32-bit counts multiply within signed 64 bits.

**Compared paths** · points.rs:324–370 ↔ BKDReader.java:128–132,327–330,526–551

**Commits** · `536939dfa`, `ee9ad583c`

- points.rs L324 (`crates/lucene-codecs/src/points.rs#L324`) · M54645

<a id="pcodecs55-pc55_reader_views"></a>
## Pc55 reader views

Represent a point-free segment with empty slices or reuse parsed fields over borrowed data and index bytes in constant space.

The borrowed constructor trusts that metadata and files belong together.

**Compared paths** · points.rs:406–426 ↔ Lucene90PointsReader.java:38–42,136–145

**Commits** · `6c3eb8f69`, `7a3d917f3`

- points.rs L406 (`crates/lucene-codecs/src/points.rs#L406`) · M54646, M54647

<a id="pcodecs55-pc55_open"></a>
## Pc55 open

Check index and data headers and footer structure, then parse and checksum metadata. The full reader owns metadata and borrows the other files.

Rust omits the file-length comparisons. W0260 covers the matching fixture.

**Compared paths** · points.rs:430–476, points/metadata.rs:33–46 ↔ Lucene90PointsReader.java:60–122

**Commits** · `ac48e734c`, `7a3d917f3`, `3bd3c71de`

- points.rs L430 (`crates/lucene-codecs/src/points.rs#L430`) · M54648, M54649

<a id="pcodecs55-pc55_field_meta"></a>
## Pc55 field meta

Read versions 9 and 10, validate dimensions and positive leaf count, require both bounds to fit, compare per dimension and read counts and file locations.

Rust retains identical bounds separately and discards the minimum leaf pointer. The index supplies the root pointer.

**Compared paths** · points.rs:478–569 ↔ BKDReader.java:58–115

**Commits** · `ac48e734c`, `eb76a889c`, `ee9ad583c`

- points.rs L478 (`crates/lucene-codecs/src/points.rs#L478`) · M54650

<a id="pcodecs55-pc55_index_slice"></a>
## Pc55 index slice

Convert offset and byte count to unsigned indices, check addition and borrow the packed-index slice in constant time.

Slice bounds alone cannot establish field identity.

**Compared paths** · points.rs:582–596 ↔ BKDReader.java:185–195

**Commits** · `eb76a889c`

- points.rs L582 (`crates/lucene-codecs/src/points.rs#L582`) · M54651

<a id="pcodecs55-pc55_lookup"></a>
## Pc55 lookup

Iterate field numbers in file order or linearly search for the first matching record. Java uses a hash map.

EX354 covers repeated resolution across wide schemas. W0260 covers duplicates.

**Compared paths** · points.rs:600–609 ↔ Lucene90PointsReader.java:38,100–108,136–145

**Commits** · `ac48e734c`, `ed17246aa`

- points.rs L600 (`crates/lucene-codecs/src/points.rs#L600`) · M54652, M54653

<a id="pcodecs55-pc55_materialize"></a>
## Pc55 materialize

Decode leaf pointers before reading data blocks. Retain each leaf with owned points and optional bounds. Flatten by moving points when requested.

Storage grows with every point plus leaf descriptors. Structural checking uses the leaf-preserving path. Pruning queries use callbacks.

**Compared paths** · points.rs:613–643,2280–2286 ↔ BKDReader.java:619–652, CheckIndex.java:2753–2755

**Commits** · `ac48e734c`, `ca00f3ff4`

- points.rs L613 (`crates/lucene-codecs/src/points.rs#L613`) · M54654, M54655

<a id="pcodecs55-pc55_intersect"></a>
## Pc55 intersect

Read the root pointer and start three-way pruning. Reuse buffers per depth and leaf, skipping excluded cells and decoding IDs alone for included ones.

Rust grows its stack on demand. Java allocates depth-indexed arrays up front. A hidden switch disables reuse.

**Compared paths** · points.rs:682–708,1287–1309,1360–1372 ↔ PointValues.java:348–376, BKDReader.java:313–335,587–652

**Commits** · `eb76a889c`, `c9a7ce4ed`

- points.rs L682 (`crates/lucene-codecs/src/points.rs#L682`) · M54656, M54657

<a id="pcodecs55-pc55_estimate"></a>
## Pc55 estimate

Use the comparison traversal without leaf reads. Add subtree sizes for included cells, zero for excluded ones and half rounded up for crossing leaves. Skip siblings after reaching the bound.

A bounded result can exceed its threshold. Crossing many cells still visits the corresponding index nodes.

**Compared paths** · points.rs:730–773,1780–1853 ↔ PointValues.java:385–404,414–435, BKDReader.java:526–551

**Commits** · `536939dfa`, `c9a7ce4ed`

- points.rs L730 (`crates/lucene-codecs/src/points.rs#L730`) · M54658, M54659, M54660

