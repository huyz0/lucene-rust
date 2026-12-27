# BKD traversal, estimation, range collection and leaf decoding

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs56-pc56_54661"></a>
## Pc56 54661

Borrow traversal buffers, decode root pointer, walk and return scratch after either result.

Caller owns scratch between calls.

**Compared paths** · points.rs:779–798 vs PointValues.java:348–376

**Commits** · `71b85606f`, `9cadb54e4`, `416498942`, `1ee67dcd9`

- points.rs L779 (`crates/lucene-codecs/src/points.rs#L779`) · M54661

<a id="pcodecs56-pc56_54662"></a>
## Pc56 54662

Represent each cell by bounds, split state, position and inherited pointer. Check shape and produce independent child nodes with opposing delta signs.

Shape does not identify a segment.

**Compared paths** · points.rs:805–908 vs BKDReader.java:284–365,389–493

**Commits** · `71b85606f`, `9cadb54e4`, `416498942`, `1ee67dcd9`

- points.rs L805 (`crates/lucene-codecs/src/points.rs#L805`) · M54662, M54663, M54664

<a id="pcodecs56-pc56_54665"></a>
## Pc56 54665

Decode leaves with fresh scratch. Inner nodes explicitly do nothing.

This helper alone does not enumerate subtrees.

**Compared paths** · points.rs:915–933 vs BKDReader.java:618–663

**Commits** · `71b85606f`, `9cadb54e4`, `416498942`, `1ee67dcd9`

- points.rs L915 (`crates/lucene-codecs/src/points.rs#L915`) · M54665

<a id="pcodecs56-pc56_54666"></a>
## Pc56 54666

Compute subtree size from geometry, announce representable sizes and descend for IDs only.

Recursive add_all has no growth flag.

**Compared paths** · points.rs:942–979 vs BKDReader.java:526–618

**Commits** · `71b85606f`, `9cadb54e4`, `416498942`, `1ee67dcd9`

- points.rs L942 (`crates/lucene-codecs/src/points.rs#L942`) · M54666, M54667

<a id="pcodecs56-pc56_54668"></a>
## Pc56 54668

Estimate relative to a bound and restore buffers.

Bound permits early stopping without clamping.

**Compared paths** · points.rs:983–1003 vs PointValues.java:385–439

**Commits** · `71b85606f`, `9cadb54e4`, `416498942`, `1ee67dcd9`

- points.rs L983 (`crates/lucene-codecs/src/points.rs#L983`) · M54668

<a id="pcodecs56-pc56_54669"></a>
## Pc56 54669

Validate indexed byte width, build inclusive matcher and collect leaf-order IDs or estimate counts.

Collection retains repeated IDs.

**Compared paths** · points.rs:1015–1088 vs PointRangeQuery.java:141–208

**Commits** · `71b85606f`, `9cadb54e4`, `416498942`, `1ee67dcd9`

- points.rs L1015 (`crates/lucene-codecs/src/points.rs#L1015`) · M54669, M54670, M54671, M54672

<a id="pcodecs56-pc56_54673"></a>
## Pc56 54673

Require scalar ID, value and cell callbacks with loops for batches and repeated values.

Inside-node shortcut and unordered permission default off.

**Compared paths** · points.rs:1102–1139 vs PointValues.java:289–338

**Commits** · `71b85606f`, `9cadb54e4`, `416498942`, `1ee67dcd9`

- points.rs L1102 (`crates/lucene-codecs/src/points.rs#L1102`) · M54673, M54674, M54675, M54676, M54677, M54678, M54679

<a id="pcodecs56-pc56_54680"></a>
## Pc56 54680

Forward suffix runs to optional specialization and decline compact ranges and bitsets by default. Growth and count hooks default empty.

Extensions require opt-in.

**Compared paths** · points.rs:1142–1181 vs PointValues.java:297–341

**Commits** · `71b85606f`, `9cadb54e4`, `416498942`, `1ee67dcd9`

- points.rs L1142 (`crates/lucene-codecs/src/points.rs#L1142`) · M54680, M54681, M54682, M54683, M54684, M54685

<a id="pcodecs56-pc56_54686"></a>
## Pc56 54686

Unpack split dimension, prefix and delta using wide arithmetic. Check child ID, pointer addition and conversion before seeking.

Checks arithmetic, independent of field ownership.

**Compared paths** · points.rs:1209–1278 vs BKDReader.java:688–746

**Commits** · `eb76a889c`, `1ee67dcd9`, `2b1ed367c`, `536939dfa`, `6ef8ef556`

- points.rs L1209 (`crates/lucene-codecs/src/points.rs#L1209`) · M54686, M54687, M54688, M54689

<a id="pcodecs56-pc56_54690"></a>
## Pc56 54690

Initialize fresh root state or take reusable vectors, reset bounds and signs and lazily extend per-level stack.

Reuse retains high-water capacity.

**Compared paths** · points.rs:1360–1421 vs BKDReader.java:313–340

**Commits** · `eb76a889c`, `1ee67dcd9`, `2b1ed367c`, `536939dfa`, `6ef8ef556`

- points.rs L1360 (`crates/lucene-codecs/src/points.rs#L1360`) · M54690, M54691, M54692, M54693

<a id="pcodecs56-pc56_54695"></a>
## Pc56 54695

Borrow cell bounds and classify leaves by node ID threshold.

Independent node snapshot.

**Compared paths** · points.rs:1540–1552 vs BKDReader.java:389–404,526–541

**Commits** · `eb76a889c`, `1ee67dcd9`, `2b1ed367c`, `536939dfa`, `6ef8ef556`

- points.rs L1540 (`crates/lucene-codecs/src/points.rs#L1540`) · M54695, M54696, M54697

<a id="pcodecs56-pc56_54698"></a>
## Pc56 54698

Save only changed dimension or tail and restore sign and bounds. Specialize fixed copies through eight bytes and reuse scratch.

Larger dimensions use general slice copies.

**Compared paths** · points.rs:1584–1660 vs BKDReader.java:389–493,695–717

**Commits** · `eb76a889c`, `1ee67dcd9`, `2b1ed367c`, `536939dfa`, `6ef8ef556`

- points.rs L1584 (`crates/lucene-codecs/src/points.rs#L1584`) · M54698, M54699, M54700, M54701, M54702, M54703

<a id="pcodecs56-pc56_54704"></a>
## Pc56 54704

Apply signed first-byte delta, copy remaining split bytes and derive right position from left byte span.

Right position checked again when sought.

**Compared paths** · points.rs:1667–1772 vs BKDReader.java:688–746

**Commits** · `eb76a889c`, `1ee67dcd9`, `2b1ed367c`, `536939dfa`, `6ef8ef556`

- points.rs L1667 (`crates/lucene-codecs/src/points.rs#L1667`) · M54704

<a id="pcodecs56-pc56_54705"></a>
## Pc56 54705

Outside costs zero, inside exact size, crossing leaf half rounded up. Pass remaining budget right only if needed.

Saturating aggregation.

**Compared paths** · points.rs:1780–1868 vs PointValues.java:414–439

**Commits** · `eb76a889c`, `1ee67dcd9`, `2b1ed367c`, `536939dfa`, `6ef8ef556`

- points.rs L1780 (`crates/lucene-codecs/src/points.rs#L1780`) · M54705

<a id="pcodecs56-pc56_54706"></a>
## Pc56 54706

Return inside counts by geometry, invoke count hook and delegate crossing leaf values to visitor.

Return excludes contributions handled by crossing callbacks.

**Compared paths** · points.rs:1872–1932 vs PointValues.java:354–377

**Commits** · `eb76a889c`, `1ee67dcd9`, `2b1ed367c`, `536939dfa`, `6ef8ef556`

- points.rs L1872 (`crates/lucene-codecs/src/points.rs#L1872`) · M54706

<a id="pcodecs56-pc56_54707"></a>
## Pc56 54707

Skip split suffixes without rebuilding bounds. Try unordered packed, range or bitset delivery then decode explicit IDs.

Fallback can revisit the same bytes.

**Compared paths** · points.rs:1939–1992 vs BKDReader.java:587–618

**Commits** · `eb76a889c`, `1ee67dcd9`, `2b1ed367c`, `536939dfa`, `6ef8ef556`

- points.rs L1939 (`crates/lucene-codecs/src/points.rs#L1939`) · M54707

<a id="pcodecs56-pc56_54708"></a>
## Pc56 54708

Compare unsigned dimensions for exclusion or enclosure and try fixed-width containment before scalar point checks.

Assumes correctly sized cells.

**Compared paths** · points.rs:2009–2052 vs PointRangeQuery.java:100–208

**Commits** · `eb76a889c`, `1ee67dcd9`, `2b1ed367c`, `536939dfa`, `6ef8ef556`

- points.rs L2009 (`crates/lucene-codecs/src/points.rs#L2009`) · M54708, M54709

<a id="pcodecs56-pc56_54710"></a>
## Pc56 54710

Append single, slice and consecutive hits. Test crossing values and reserve announced space.

No local deduplication.

**Compared paths** · points.rs:2063–2090 vs PointRangeQuery.java:150–208

**Commits** · `eb76a889c`, `1ee67dcd9`, `2b1ed367c`, `536939dfa`, `6ef8ef556`

- points.rs L2063 (`crates/lucene-codecs/src/points.rs#L2063`) · M54710, M54711, M54712, M54713, M54714, M54715

<a id="pcodecs56-pc56_54716"></a>
## Pc56 54716

Cap initial pointer capacity by available index bytes. Walk both branches in sequence and skip split suffixes.

Decoder materializes all leaf pointers in this helper.

**Compared paths** · points.rs:2097–2192 vs BKDReader.java:688–747

**Commits** · `ac48e734c`, `eb76a889c`, `7867edc49`, `e9eaa96de`, `ee9ad583c`

- points.rs L2097 (`crates/lucene-codecs/src/points.rs#L2097`) · M54716, M54717, M54718, M54719

<a id="pcodecs56-pc56_54720"></a>
## Pc56 54720

Check count against leaf limit and copy each dimension after its common prefix.

Zero count passes this check.

**Compared paths** · points.rs:2207–2242 vs BKDReader.java:664–683,899–917

**Commits** · `ac48e734c`, `eb76a889c`, `7867edc49`, `e9eaa96de`, `ee9ad583c`

- points.rs L2207 (`crates/lucene-codecs/src/points.rs#L2207`) · M54720, M54721

<a id="pcodecs56-pc56_54722"></a>
## Pc56 54722

Default to crossing, expand repeated values and copy each packed value into owned point output.

Materialization path only.

**Compared paths** · points.rs:2249–2286 vs BKDReader.java:802–881

**Commits** · `ac48e734c`, `eb76a889c`, `7867edc49`, `e9eaa96de`, `ee9ad583c`

- points.rs L2249 (`crates/lucene-codecs/src/points.rs#L2249`) · M54722, M54723, M54724, M54725, M54726, M54727, M54728

<a id="pcodecs56-pc56_54729"></a>
## Pc56 54729

Adapt leaf events to visitor suffixes, scalar, repeated, inside, bounds and growth callbacks.

Visitor controls batch handling.

**Compared paths** · points.rs:2294–2318 vs BKDReader.java:802–881

**Commits** · `ac48e734c`, `eb76a889c`, `7867edc49`, `e9eaa96de`, `ee9ad583c`

- points.rs L2294 (`crates/lucene-codecs/src/points.rs#L2294`) · M54729, M54730, M54731, M54732, M54733, M54734

<a id="pcodecs56-pc56_54735"></a>
## Pc56 54735

Decode IDs and prefixes. Deliver constant runs, prune multidimensional bounds, expand low-cardinality and byte runs and offer one-byte suffix batches.

Supported versions use cardinality layout. Overshoots are checked before slicing.

**Compared paths** · points.rs:2321–2558 vs BKDReader.java:802–979

**Commits** · `ac48e734c`, `eb76a889c`, `7867edc49`, `e9eaa96de`, `ee9ad583c`

- points.rs L2321 (`crates/lucene-codecs/src/points.rs#L2321`) · M54735, M54736

<a id="pcodecs56-pc56_54737"></a>
## Pc56 54737

Check remaining bytes and expose fresh current-version decode for tests.

Test helper excludes historical layouts.

**Compared paths** · points.rs:2583–2599 vs DocIdsWriter.java:240–270

**Commits** · `ac48e734c`, `eb76a889c`, `7867edc49`, `e9eaa96de`, `ee9ad583c`

- points.rs L2583 (`crates/lucene-codecs/src/points.rs#L2583`) · M54737, M54738

<a id="pcodecs56-pc56_54739"></a>
## Pc56 54739

Recognize continuous IDs or checked bitset extent and cardinality. Return list fallback on unsupported shapes.

Fallback requires caller rewind.

**Compared paths** · points.rs:2633–2678 vs DocIdsWriter.java:443–493

**Commits** · `ac48e734c`, `eb76a889c`, `7867edc49`, `e9eaa96de`, `ee9ad583c`

- points.rs L2633 (`crates/lucene-codecs/src/points.rs#L2633`) · M54739

<a id="pcodecs56-pc56_54740"></a>
## Pc56 54740

Dispatch signed tags including historical scalar 24-bit blocks and delta vints. Read bounded chunks for 32-bit words.

Continuous arithmetic mirrors wrapping Java addition.

**Compared paths** · points.rs:2680–2728 vs DocIdsWriter.java:240–270

**Commits** · `ac48e734c`, `eb76a889c`, `7867edc49`, `e9eaa96de`, `ee9ad583c`

- points.rs L2680 (`crates/lucene-codecs/src/points.rs#L2680`) · M54740, M54741

