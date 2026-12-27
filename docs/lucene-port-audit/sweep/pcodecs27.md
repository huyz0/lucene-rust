# Numeric and binary readers, windows and skip streams

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs27-pc27_single"></a>
## Pc27 single

Bounds check dense ID, return absent for empty, otherwise new DISI cursor for ordinal. Sorted forwards to the numeric primitive.

Convenient single lookup. Reuse reader to retain state across probes.

**Compared paths** · doc_values.rs:1398–1428,2785–2787 vs Lucene90DocValuesProducer.java:875–931,1628–1630

**Commits** · `90d3ab075`, `091d6f9f8`

- doc_values.rs L1398 (`crates/lucene-codecs/src/doc_values.rs#L1398`) · M52335, M52373

<a id="pcodecs27-pc27_shape"></a>
## Pc27 shape

Build constant or width validated packed view clipped by value count, also usable for sparse ranks. Exclude adaptive and varying layouts.

Unavailable regions defer errors to scalar path.

**Compared paths** · doc_values.rs:1497–1534 vs Lucene90DocValuesProducer.java:875–931

**Commits** · `7867edc49`, `eb8db87a3`

- doc_values.rs L1497 (`crates/lucene-codecs/src/doc_values.rs#L1497`) · M52336, M52337

<a id="pcodecs27-pc27_fast"></a>
## Pc27 fast

Constant fill or decode contiguous packed prefix then table translation or wrapping GCD and minimum. Invalid lookup returns short prefix for retry.

Dense vectorizable loop, tail depends on available load window.

**Compared paths** · doc_values.rs:1541–1609 vs Lucene90DocValuesProducer.java:881–926

**Commits** · `7867edc49`

- doc_values.rs L1541 (`crates/lucene-codecs/src/doc_values.rs#L1541`) · M52338, M52339

<a id="pcodecs27-pc27_open"></a>
## Pc27 open

Reader holds optional sparse cursor and distinct dense or sparse packed view. Entry borrowed, cheap probes return None on unsupported or unavailable fast lane.

Fast result absence alone cannot distinguish fallback from missing.

**Compared paths** · doc_values.rs:1629–1654,1698–1707,1748–1750 vs Lucene90DocValuesProducer.java:875–931

**Commits** · `74549b93e`, `490f70b49`, `b13d57570`

- doc_values.rs L1629 (`crates/lucene-codecs/src/doc_values.rs#L1629`) · M52340, M52343, M52344, M52346

<a id="pcodecs27-pc27_zone"></a>
## Pc27 zone

Adaptive extension checks dense shape and zone flag then alignment before obtaining statistics and count via lazy addresses.

No corresponding stock zone format. Predicate reports eligibility only.

**Compared paths** · doc_values.rs:1664–1695 vs Lucene90DocValuesProducer.java:875–914

**Commits** · `b82fd22ef`

- doc_values.rs L1664 (`crates/lucene-codecs/src/doc_values.rs#L1664`) · M52341, M52342

<a id="pcodecs27-pc27_cached"></a>
## Pc27 cached

Fast probe requires dense in-range ordinal in cached block. General path refreshes varying header as needed, handles zero width and masks local index. Adaptive takes precedence.

Last block cache benefits locality. Java can advance without jump table for adjacent blocks.

**Compared paths** · doc_values.rs:1714–1731,2100–2102,2163–2210 vs Lucene90DocValuesProducer.java:2575–2606

**Commits** · `3fc8e43d9`, `74549b93e`, `690b512c4`

- doc_values.rs L1714 (`crates/lucene-codecs/src/doc_values.rs#L1714`) · M52345, M52353, M52355, M52356

<a id="pcodecs27-pc27_lookup"></a>
## Pc27 lookup

Try dense, current sparse block, then rewind cursor on decreasing doc and resolve ordinal. Direct rank access bypasses DISI. Dispatch adaptive, varying or uniform.

Reset supports out of order calls. Forward runs benefit from retained cursor.

**Compared paths** · doc_values.rs:1753–1847 vs Lucene90DocValuesProducer.java:796–837,875–931

**Commits** · `74549b93e`, `01ce80dd9`, `bbdb8ce56`

- doc_values.rs L1753 (`crates/lucene-codecs/src/doc_values.rs#L1753`) · M52347, M52348, M52349, M52350

<a id="pcodecs27-pc27_visit"></a>
## Pc27 visit

Chunk 256 dense uniform, adaptive or varying values then emit callbacks. Fall back to scalar lookup when no chunk available.

Sparse iteration walks IDs. Java DISI exposes next populated document.

**Compared paths** · doc_values.rs:1863–1926 vs Lucene90DocValuesProducer.java:816–838,889–902

**Commits** · `7867edc49`, `bc63fc6ad`

- doc_values.rs L1863 (`crates/lucene-codecs/src/doc_values.rs#L1863`) · M52351

<a id="pcodecs27-pc27_window"></a>
## Pc27 window

Clear requested presence words and validate interval. Dense fills use straight runs. Sparse word aligned windows try DISI bits then exact probes, decode consecutive ranks and scatter backwards to preserve sources.

Absent slots are unspecified. Crossing end differs by layout.

**Compared paths** · doc_values.rs:1940–2096 vs Lucene90DocValuesProducer.java:816–838,889–902

**Commits** · `2430df263`, `bc63fc6ad`

- doc_values.rs L1940 (`crates/lucene-codecs/src/doc_values.rs#L1940`) · M52352

<a id="pcodecs27-pc27_varyrun"></a>
## Pc27 varyrun

Split spans at block end. Reuse header then fill constant or bulk unpack plus checked scalar tail and wrapped affine transform.

Mask unsigned with shift up to 63 versus Java int. Production shift 14.

**Compared paths** · doc_values.rs:2109–2157,2222–2233 vs Lucene90DocValuesProducer.java:2549–2573,2599–2606

**Commits** · `bc63fc6ad`, `eb76a889c`

- doc_values.rs L2109 (`crates/lucene-codecs/src/doc_values.rs#L2109`) · M52354, M52357

<a id="pcodecs27-pc27_varyread"></a>
## Pc27 varyread

Checked jump position points at absolute block header. Zero bits return delta only. Otherwise read length then slice and decode one masked ordinal.

Java supports sequential header walk. Rust relies on jump offsets written by current consumer.

**Compared paths** · doc_values.rs:2238–2279,2484–2500 vs Lucene90DocValuesProducer.java:2557–2606

**Commits** · `74549b93e`, `d3e70e2b5`

- doc_values.rs L2238 (`crates/lucene-codecs/src/doc_values.rs#L2238`) · M52358, M52363

<a id="pcodecs27-pc27_adaptive"></a>
## Pc27 adaptive

Bound block start, resolve monotonic address, limit final count. Same block hits return cached value. Forward or repeated probes decode 128 values at most while isolated jumps use get_one.

Extension trades one lazy boxed block per active reader against repeated decode work.

**Compared paths** · doc_values.rs:2292–2370 vs Lucene90DocValuesProducer.java:875–918

**Commits** · `bb390cf45`

- doc_values.rs L2292 (`crates/lucene-codecs/src/doc_values.rs#L2292`) · M52359, M52360

<a id="pcodecs27-pc27_adrun"></a>
## Pc27 adrun

Full aligned adaptive blocks go directly into output. Fragments use boxed cache and checked copy. Invalidate before fallible refresh.

Full runs avoid extra copy. Stock Java lacks extension.

**Compared paths** · doc_values.rs:2374–2432 vs Lucene90DocValuesProducer.java:889–902

**Commits** · `bb390cf45`

- doc_values.rs L2374 (`crates/lucene-codecs/src/doc_values.rs#L2374`) · M52361

<a id="pcodecs27-pc27_uncached"></a>
## Pc27 uncached

Adaptive scalar uses get_one, varying follows table offset, uniform constant bypasses data, table indexes checked and delta arithmetic wraps.

Separate from cached iterator. See EX508.

**Compared paths** · doc_values.rs:2437–2469 vs Lucene90DocValuesProducer.java:875–931

**Commits** · `90d3ab075`, `bb390cf45`

- doc_values.rs L2437 (`crates/lucene-codecs/src/doc_values.rs#L2437`) · M52362

<a id="pcodecs27-pc27_binary"></a>
## Pc27 binary

Reject compressed and masked access on borrowed API. Resolve dense rank or fresh sparse cursor then slice fixed stride or adjacent monotonic offsets.

Borrowing avoids Java copy into reusable BytesRef. Java prefetches first page.

**Compared paths** · doc_values.rs:2506–2580 vs Lucene90DocValuesProducer.java:1320–1400

**Commits** · `1d21aef17`, `eb76a889c`

- doc_values.rs L2506 (`crates/lucene-codecs/src/doc_values.rs#L2506`) · M52364, M52365

<a id="pcodecs27-pc27_bsetup"></a>
## Pc27 bsetup

Resolve byte and address slices once and retain DISI for sparse. Optional substring reader allocates reusable block. Variable byte span still requires two address reads.

Setup failure defers to checked read.

**Compared paths** · doc_values.rs:2623–2691 vs Lucene90DocValuesProducer.java:1320–1400

**Commits** · `482574045`, `eb76a889c`, `cd0e5770f`

- doc_values.rs L2623 (`crates/lucene-codecs/src/doc_values.rs#L2623`) · M52366, M52367, M52368

<a id="pcodecs27-pc27_bref"></a>
## Pc27 bref

Reader scoped value_ref decodes optional substring then applies mask to returned storage. Ordinary value rejects masked or compressed. Raw path rewinds DISI and falls back to scalar on unavailable setup.

Host mask returns owned bytes. Extensions lack stock counterpart.

**Compared paths** · doc_values.rs:2696–2779 vs Lucene90DocValuesProducer.java:1320–1400

**Commits** · `60169da32`, `cd0e5770f`

- doc_values.rs L2696 (`crates/lucene-codecs/src/doc_values.rs#L2696`) · M52369, M52370, M52371, M52372

<a id="pcodecs27-pc27_smulti"></a>
## Pc27 smulti

One shot rank via doc ID or DISI. Singleton or bounds checked address pair then collect flat range into owned vector.

Storage proportional to row size. Java exposes lazy nextValue.

**Compared paths** · doc_values.rs:2796–2864 vs Lucene90DocValuesProducer.java:2008–2025,2174–2208

**Commits** · `0a3a5b0ba`, `eb76a889c`

- doc_values.rs L2796 (`crates/lucene-codecs/src/doc_values.rs#L2796`) · M52374

<a id="pcodecs27-pc27_sreader"></a>
## Pc27 sreader

Retain sparse cursor, resolved addresses and fast value array. Clear caller vector before doc or direct checked rank access. Missing sparse documents leave it empty.

Rank access bypasses document translation. Reused capacity follows largest row.

**Compared paths** · doc_values.rs:2903–2989 vs Lucene90DocValuesProducer.java:2008–2078,2174–2208

**Commits** · `b10138e4a`, `688e584ff`, `b13d57570`

- doc_values.rs L2903 (`crates/lucene-codecs/src/doc_values.rs#L2903`) · M52375, M52376, M52377, M52378

<a id="pcodecs27-pc27_spush"></a>
## Pc27 spush

Reuse prior end as start only for consecutive rank. Validate pair and materialize row via packed or cached scalar. Singleton avoids addresses.

Java ordinary advance resolves both bounds but can consume just one value. See EX129.

**Compared paths** · doc_values.rs:2994–3083 vs Lucene90DocValuesProducer.java:2058–2079,2195–2208

**Commits** · `688e584ff`, `690b512c4`

- doc_values.rs L2994 (`crates/lucene-codecs/src/doc_values.rs#L2994`) · M52379

<a id="pcodecs27-pc27_swindow"></a>
## Pc27 swindow

Build presence and bounds scratch then relative u32 offsets and contiguous values. Sparse fast route needs word window. Empty returns all zero offsets, unsupported shapes return false for caller fallback.

Materializes full window. Offset fit checked after decode.

**Compared paths** · doc_values.rs:3103–3229 vs Lucene90DocValuesProducer.java:2008–2025,2058–2079

**Commits** · `b359861a4`

- doc_values.rs L3103 (`crates/lucene-codecs/src/doc_values.rs#L3103`) · M52380

<a id="pcodecs27-pc27_sfilter"></a>
## Pc27 sfilter

Dense stream uses rank identity. Sparse stream from zero converts DISI to words then clears lowest set bit per doc. Other cases call values over accepted IDs.

Sparse memory depends on end. Predicate placement differs across paths.

**Compared paths** · doc_values.rs:3246–3322,3413–3424 vs Lucene90DocValuesProducer.java:2165–2208

**Commits** · `336a968c9`, `1c254a430`

- doc_values.rs L3246 (`crates/lucene-codecs/src/doc_values.rs#L3246`) · M52381, M52382, M52383, M52385

<a id="pcodecs27-pc27_stream"></a>
## Pc27 stream

Rank advances regardless of acceptance. Rejected gap invalidates next address reuse. Accepted rows slice from 256 value read ahead or reuse overflow vector.

Large rows can repeat prefix decode. Requires globally monotonic addresses.

**Compared paths** · doc_values.rs:3326–3403 vs Lucene90DocValuesProducer.java:2058–2079,2174–2208

**Commits** · `336a968c9`, `1c254a430`

- doc_values.rs L3326 (`crates/lucene-codecs/src/doc_values.rs#L3326`) · M52384

<a id="pcodecs27-pc27_skipbuild"></a>
## Pc27 skipbuild

Normalize to sorted numeric rows. Sort sparse pairs and map terms to ordinals. Set variant sorts and deduplicates vocabulary and each row. Flat column copies counts, documents and sorted values. Binary refused.

Java consumes ordered producers incrementally.

**Compared paths** · doc_values.rs:3574–3677 vs Lucene90DocValuesConsumer.java:295–350,959–1015

**Commits** · `074d3d261`

- doc_values.rs L3574 (`crates/lucene-codecs/src/doc_values.rs#L3574`) · M52386, M52387

<a id="pcodecs27-pc27_shape2"></a>
## Pc27 shape2

Match variant to field ID and physical row count. Prebuilt columns follow sparse validation even when all docs are present.

Physical row length alone cannot establish coverage.

**Compared paths** · doc_values.rs:3679–3734 vs Lucene90DocValuesConsumer.java:402–460

**Commits** · `1ec193fdd`, `eb76a889c`

- doc_values.rs L3679 (`crates/lucene-codecs/src/doc_values.rs#L3679`) · M52388, M52389, M52390

<a id="pcodecs27-pc27_defaults"></a>
## Pc27 defaults

Convenience writers delegate with optional skip list and default format. Three file interface refuses separate DISI to avoid losing fourth file.

Default Rust output v2. Java 10.6.1 writes v3.

**Compared paths** · doc_values.rs:3761–3793,4032–4052 vs Lucene90DocValuesConsumer.java:95–166

**Commits** · `1ec193fdd`, `0345d0e15`, `714905005`

- doc_values.rs L3761 (`crates/lucene-codecs/src/doc_values.rs#L3761`) · M52391, M52392, M52412

<a id="pcodecs27-pc27_disi"></a>
## Pc27 disi

Optional presence output redirects DISI appends and returns offsets relative to selected buffer. Deref operations still target value file.

Java uses separate index output.

**Compared paths** · doc_values.rs:3806–3830 vs Lucene90DocValuesConsumer.java:167–187

**Commits** · `3dca853f7`

- doc_values.rs L3806 (`crates/lucene-codecs/src/doc_values.rs#L3806`) · M52393, M52394, M52395, M52396

<a id="pcodecs27-pc27_version"></a>
## Pc27 version

Builder toggles separate presence and selects version three or two. Default 4096 interval, instance zero and standard format with embedded presence.

Compatibility switch. Default is not current Java wire generation.

**Compared paths** · doc_values.rs:3878–3896,3990–3999 vs Lucene90DocValuesFormat.java:147–161,206–226

**Commits** · `3dca853f7`, `714905005`

- doc_values.rs L3878 (`crates/lucene-codecs/src/doc_values.rs#L3878`) · M52397, M52398, M52399, M52409

<a id="pcodecs27-pc27_interval"></a>
## Pc27 interval

Reject interval below two and retain configured size.

Rust fallible constructor replaces exception.

**Compared paths** · doc_values.rs:3905–3919,3965–3967 vs Lucene90DocValuesFormat.java:152–161

**Commits** · `714905005`

- doc_values.rs L3905 (`crates/lucene-codecs/src/doc_values.rs#L3905`) · M52400, M52405

<a id="pcodecs27-pc27_extensions"></a>
## Pc27 extensions

Distinct adaptive and substring names with default base fields. Substring shift capped at implementation maximum. Accessors expose enabled features.

Require compatible reader outside standard format.

**Compared paths** · doc_values.rs:3929–3962 vs Lucene90DocValuesFormat.java:147–161

**Commits** · `bb390cf45`, `cd0e5770f`

- doc_values.rs L3929 (`crates/lucene-codecs/src/doc_values.rs#L3929`) · M52401, M52402, M52403, M52404

<a id="pcodecs27-pc27_identity"></a>
## Pc27 identity

Return or override name and assign grouping instance for per-field suffixes.

Models wrappers and distinct Java object identity.

**Compared paths** · doc_values.rs:3971–3986 vs Lucene90DocValuesFormat.java:152–161

**Commits** · `e9d673cb5`, `fbe0f2264`

- doc_values.rs L3971 (`crates/lucene-codecs/src/doc_values.rs#L3971`) · M52406, M52407, M52408

<a id="pcodecs27-pc27_empty"></a>
## Pc27 empty

Explicit empty field outputs finalize default headers and footers or close versioned writer with optional fourth file.

Separate from empty list rejection in normal writer.

**Compared paths** · doc_values.rs:4006–4025 vs Lucene90DocValuesConsumer.java:95–166

**Commits** · `ac04e49f8`, `539a5dcf3`

- doc_values.rs L4006 (`crates/lucene-codecs/src/doc_values.rs#L4006`) · M52410, M52411

<a id="pcodecs27-pc27_validate"></a>
## Pc27 validate

Reject empty list, mismatched dense counts, duplicate IDs and empty nested dense rows before forwarding in order.

Batch validation overlaps incremental checks.

**Compared paths** · doc_values.rs:4057–4117 vs Lucene90DocValuesConsumer.java:402–460,924–954

**Commits** · `1ec193fdd`, `3dca853f7`

- doc_values.rs L4057 (`crates/lucene-codecs/src/doc_values.rs#L4057`) · M52413

<a id="pcodecs27-pc27_writer"></a>
## Pc27 writer

Prepare versioned metadata, values, skip and optional presence headers. Retain requested skip IDs and initially empty written list.

Independent in-memory file buffers.

**Compared paths** · doc_values.rs:4135–4163 vs Lucene90DocValuesConsumer.java:95–166

**Commits** · `18cc9f6ab`, `3dca853f7`

- doc_values.rs L4135 (`crates/lucene-codecs/src/doc_values.rs#L4135`) · M52414

