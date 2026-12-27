# Term dictionaries, metadata and skippers

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs26-pc26_test_reject_sparse"></a>
## Pc26 test reject sparse

Exercise maxDoc boundary and empty sorted-set row, duplicate binary doc and invalid sorted numeric doc.

Rust validates rows upstream of Java iterator writing.

**Compared paths** · lucene-codecs/src/doc_values/tests.rs:4160–4185,4721–4738 ↔ Lucene90DocValuesConsumer.java:402–450,631–664,976–1065

**Commits** · `03b6c7c59`

- tests.rs L4160 (`crates/lucene-codecs/src/doc_values/tests.rs#L4160`) · M52257, M52258, M52277

<a id="pcodecs26-pc26_test_dense_set"></a>
## Pc26 test dense set

Require Multi shape and sorted deduplicated resolution for four populated docs.

No direct dense offset check.

**Compared paths** · lucene-codecs/src/doc_values/tests.rs:4188–4216 ↔ Lucene90DocValuesConsumer.java:976–1065

**Commits** · `03b6c7c59`

- tests.rs L4188 (`crates/lucene-codecs/src/doc_values/tests.rs#L4188`) · M52259

<a id="pcodecs26-pc26_test_field_setup"></a>
## Pc26 test field setup

Zip field numbers with types. Reject empty wrapper list, duplicate number and short dense numeric vector.

Rust input guards distinct from closing without adding fields.

**Compared paths** · lucene-codecs/src/doc_values/tests.rs:4224–4243,4288–4314 ↔ Lucene90DocValuesProducer.java:338–359 Lucene90DocValuesConsumer.java:139–158,462–480

**Commits** · `1ec193fdd`, `03b6c7c59`

- tests.rs L4224 (`crates/lucene-codecs/src/doc_values/tests.rs#L4224`) · M52260, M52261, M52263, M52264

<a id="pcodecs26-pc26_test_empty_close"></a>
## Pc26 test empty close

Compare all four v3 files to Java fixture, verify empty metadata and data, skip and presence headers.

No populated field in fixture.

**Compared paths** · lucene-codecs/src/doc_values/tests.rs:4246–4285 ↔ Lucene90DocValuesConsumer.java:139–158 Lucene90DocValuesProducer.java:93–211

**Commits** · `539a5dcf3`, `03b6c7c59`

- tests.rs L4246 (`crates/lucene-codecs/src/doc_values/tests.rs#L4246`) · M52262

<a id="pcodecs26-pc26_test_independent"></a>
## Pc26 test independent

Check independent numeric columns and numeric alongside sorted, resolving ords against decoded terms.

Two numeric case checks file versions too.

**Compared paths** · lucene-codecs/src/doc_values/tests.rs:4317–4361,4480–4519 ↔ Lucene90DocValuesProducer.java:338–359,763–765,1619–1624

**Commits** · `1ec193fdd`, `03b6c7c59`

- tests.rs L4317 (`crates/lucene-codecs/src/doc_values/tests.rs#L4317`) · M52265, M52273

<a id="pcodecs26-pc26_test_empty_marker"></a>
## Pc26 test empty marker

Check -2, numeric rank and jump sentinels, empty binary length extrema without addresses, empty sorted numeric and sorted-set singleton shape.

Rust reads its own bytes against Java layout expectations.

**Compared paths** · lucene-codecs/src/doc_values/tests.rs:4369–4413,4687–4718 ↔ Lucene90DocValuesConsumer.java:462–480,631–684,976–1010

**Commits** · `03b6c7c59`

- tests.rs L4369 (`crates/lucene-codecs/src/doc_values/tests.rs#L4369`) · M52266, M52267, M52276

<a id="pcodecs26-pc26_test_wrappers"></a>
## Pc26 test wrappers

Compare multi-field wrapper emitting one field to each corresponding dense single-field writer for five types.

Shared implementation can agree despite a format error.

**Compared paths** · lucene-codecs/src/doc_values/tests.rs:4416–4477 ↔ Lucene90DocValuesConsumer.java:402–547,631–684,753–759,916–1065

**Commits** · `1ec193fdd`, `03b6c7c59`

- tests.rs L4416 (`crates/lucene-codecs/src/doc_values/tests.rs#L4416`) · M52268, M52269, M52270, M52271, M52272

<a id="pcodecs26-pc26_test_sparse_combined"></a>
## Pc26 test sparse combined

Resolve every doc for sparse binary, sorted, sorted numeric and sorted set including multi ordinals.

Set has a genuinely multiple-valued doc. Does not establish universal sparse Multi shape.

**Compared paths** · lucene-codecs/src/doc_values/tests.rs:4522–4619 ↔ Lucene90DocValuesProducer.java:338–359,412–511

**Commits** · `03b6c7c59`

- tests.rs L4522 (`crates/lucene-codecs/src/doc_values/tests.rs#L4522`) · M52274

<a id="pcodecs26-pc26_test_dense_equivalent"></a>
## Pc26 test dense equivalent

All docs present through sparse API yield matching dense metadata and data for four types. Explicit -1 for multi sorted set.

Two docs, no skip byte comparison.

**Compared paths** · lucene-codecs/src/doc_values/tests.rs:4622–4684 ↔ Lucene90DocValuesConsumer.java:462–480,631–684,976–1065

**Commits** · `03b6c7c59`

- tests.rs L4622 (`crates/lucene-codecs/src/doc_values/tests.rs#L4622`) · M52275

<a id="pcodecs26-pc26_test_dense_combined"></a>
## Pc26 test dense combined

Read all five typed entries and values over three docs plus skip file framing.

Sorting returned set terms before comparison tolerates order changes.

**Compared paths** · lucene-codecs/src/doc_values/tests.rs:4741–4844 ↔ Lucene90DocValuesProducer.java:338–359,412–511

**Commits** · `1ec193fdd`, `03b6c7c59`

- tests.rs L4741 (`crates/lucene-codecs/src/doc_values/tests.rs#L4741`) · M52278

<a id="pcodecs26-pc26_test_seeks"></a>
## Pc26 test seeks

Seek ordinals around 64 and 1024 boundaries in both directions, check 3000-term dictionary hits, insertion points, invalid ordinals and missing index.

Empty dictionary assertions conditional on successful open.

**Compared paths** · lucene-codecs/src/doc_values/tests.rs:4854–4910 ↔ Lucene90DocValuesProducer.java:1689–1707,1921–1973

**Commits** · `8958a4f0c`, `03b6c7c59`

- tests.rs L4854 (`crates/lucene-codecs/src/doc_values/tests.rs#L4854`) · M52279

<a id="pcodecs26-pc26_test_term_mask"></a>
## Pc26 test term mask

Prefix visible terms, keep raw ordinal and cursor access and stored-key seek, propagate failing mask.

Rust presentation layer above Java lookup semantics.

**Compared paths** · lucene-codecs/src/doc_values/tests.rs:4916–4972 ↔ Lucene90DocValuesProducer.java:1689–1707,1921–1973

**Commits** · `60169da32`, `03b6c7c59`

- tests.rs L4916 (`crates/lucene-codecs/src/doc_values/tests.rs#L4916`) · M52280, M52281, M52282

<a id="pcodecs26-pc26_test_binary_mask"></a>
## Pc26 test binary mask

Tag fixed binary values via value_ref, require refusing raw borrowed paths, compare with mask removed.

Rust extension, dense fixed-length case.

**Compared paths** · lucene-codecs/src/doc_values/tests.rs:4977–5015 ↔ Lucene90DocValuesProducer.java:1330–1347

**Commits** · `60169da32`, `03b6c7c59`

- tests.rs L4977 (`crates/lucene-codecs/src/doc_values/tests.rs#L4977`) · M52283, M52284

<a id="pcodecs26-pc26_test_cursor"></a>
## Pc26 test cursor

Compare cursor, bulk, filters, dense and sparse one-shot decoders and source arrays including forward and reverse probes near DISI boundaries.

First sparse multi generator always singleton by modulo. Later odd/even sparse case covers genuine multi windows and filters.

**Compared paths** · lucene-codecs/src/doc_values/tests.rs:5025–5311 ↔ Lucene90DocValuesProducer.java:875–933,1330–1468,2003–2036

**Commits** · `1e72e99cf`, `03b6c7c59`

- tests.rs L5025 (`crates/lucene-codecs/src/doc_values/tests.rs#L5025`) · M52285

<a id="pcodecs26-pc26_test_dvp"></a>
## Pc26 test dvp

Compare v2 and v3 sparse numeric, binary and sorted numeric over all 5000 docs. Validate separate file, unattached error and tuple refusal.

Rust v2 default and opt-in v3 versus Java current v3.

**Compared paths** · lucene-codecs/src/doc_values/tests.rs:5316–5399 ↔ Lucene90DocValuesConsumer.java:170–187 Lucene90DocValuesProducer.java:190–211

**Commits** · `3dca853f7`

- tests.rs L5316 (`crates/lucene-codecs/src/doc_values/tests.rs#L5316`) · M52286, M52287

<a id="pcodecs26-pc26_terms"></a>
## Pc26 terms

Encode blocks of 64 with first-term preset, adjacent prefix and suffix extensions, monotonic pointers and reverse keys every 1024 ordinals.

Borrowed predecessor saves copying. Additional term-slice vector and raw addresses scale with vocabulary versus Java iterators.

**Compared paths** · lucene-codecs/src/doc_values/write_terms.rs:29–160 ↔ Lucene90DocValuesConsumer.java:762–912

**Commits** · `4f078d7a4`, `17a19db63`, `3e0114963`

- write_terms.rs L29 (`crates/lucene-codecs/src/doc_values/write_terms.rs#L29`) · M52288

<a id="pcodecs26-pc26_adaptive"></a>
## Pc26 adaptive

Rust adaptive marker repurposes jump offset as descriptor, lazily loads monotonic block addresses and optional zones and publishes via OnceLock.

Concurrent first access can repeat work before publication. Java standard numeric lacks descriptor.

**Compared paths** · lucene-codecs/src/doc_values.rs:263–311,912–949 ↔ Lucene90DocValuesProducer.java:390–410

**Commits** · `bb390cf45`, `b82fd22ef`

- doc_values.rs L263 (`crates/lucene-codecs/src/doc_values.rs#L263`) · M52289, M52290, M52314

<a id="pcodecs26-pc26_regions"></a>
## Pc26 regions

Select presence bytes from data or separate backing, recognize -2 and -1 and fixed binary length equality.

Callers distinguish empty binary before consuming lengths.

**Compared paths** · lucene-codecs/src/doc_values.rs:317–331,368–386 ↔ Lucene90DocValuesProducer.java:875–912,1316–1445

**Commits** · `90d3ab075`, `1d21aef17`, `3dca853f7`

- doc_values.rs L317 (`crates/lucene-codecs/src/doc_values.rs#L317`) · M52291, M52292, M52293, M52294, M52295, M52296, M52297

<a id="pcodecs26-pc26_attach"></a>
## Pc26 attach

Version 3 switches DISI backing for all five types including both set representations, attach shared handles to marked entries.

Java retains separate input per producer.

**Compared paths** · lucene-codecs/src/doc_values.rs:509–536,576–578 ↔ Lucene90DocValuesProducer.java:190–211

**Commits** · `3dca853f7`

- doc_values.rs L509 (`crates/lucene-codecs/src/doc_values.rs#L509`) · M52298, M52299, M52306

<a id="pcodecs26-pc26_find"></a>
## Pc26 find

Find by field number within each typed Vec. Skipper uses keyed hash map.

Java integer maps avoid linear scan of all same-type entries.

**Compared paths** · lucene-codecs/src/doc_values.rs:540–567 ↔ Lucene90DocValuesProducer.java:63–68,763–765,2003–2005,2611–2615

**Commits** · `90d3ab075`, `1d21aef17`, `091d6f9f8`, `0a3a5b0ba`, `d6fee022c`

- doc_values.rs L538 (`crates/lucene-codecs/src/doc_values.rs#L538`) · M52300, M52301, M52302, M52303, M52304, M52305

<a id="pcodecs26-pc26_meta"></a>
## Pc26 meta

Check header, field existence, skip flag, type dispatch, legacy inference, DISI flag then footer.

Linear field_by_number per entry versus Java array, quadratic for full wide schema.

**Compared paths** · lucene-codecs/src/doc_values.rs:580–646 ↔ Lucene90DocValuesProducer.java:93–124,338–359 FieldInfos.java:341–346

**Commits** · `90d3ab075`, `eb76a889c`, `3dca853f7`

- doc_values.rs L580 (`crates/lucene-codecs/src/doc_values.rs#L580`) · M52307

<a id="pcodecs26-pc26_infer"></a>
## Pc26 infer

Infer one for nonempty unknown numeric, sorted and collapsed multi values. Retain unknown otherwise.

Before v2, stages inferred pairs and scans typed vectors where Java uses maps.

**Compared paths** · lucene-codecs/src/doc_values.rs:661–695 ↔ Lucene90DocValuesProducer.java:289–336

**Commits** · `eb76a889c`

- doc_values.rs L661 (`crates/lucene-codecs/src/doc_values.rs#L661`) · M52308

<a id="pcodecs26-pc26_binary"></a>
## Pc26 binary

Read data and presence, lengths, and monotonic docCount+1 addresses only for variable lengths.

Separate substring marker loads Rust-only block and gram metadata.

**Compared paths** · lucene-codecs/src/doc_values.rs:697–764 ↔ Lucene90DocValuesProducer.java:412–435

**Commits** · `1d21aef17`, `cd0e5770f`

- doc_values.rs L697 (`crates/lucene-codecs/src/doc_values.rs#L697`) · M52309

<a id="pcodecs26-pc26_ord"></a>
## Pc26 ord

Sorted combines numeric ords and terms. Sorted numeric adds addresses if counts differ. Sorted set dispatches single or multi and rejects invalid tag.

Rust widens doc count before adding one.

**Compared paths** · lucene-codecs/src/doc_values.rs:766–823 ↔ Lucene90DocValuesProducer.java:436–511

**Commits** · `091d6f9f8`, `0a3a5b0ba`, `eb76a889c`

- doc_values.rs L766 (`crates/lucene-codecs/src/doc_values.rs#L766`) · M52310, M52311, M52312

<a id="pcodecs26-pc26_numeric"></a>
## Pc26 numeric

Parse presence, count, table up to 256 or negative block shift, width, min, gcd and pointers.

Rust additionally validates shift and uniform widths and dispatches adaptive markers.

**Compared paths** · lucene-codecs/src/doc_values.rs:825–905 ↔ Lucene90DocValuesProducer.java:390–410

**Commits** · `90d3ab075`, `d3e70e2b5`, `bb390cf45`

- doc_values.rs L825 (`crates/lucene-codecs/src/doc_values.rs#L825`) · M52313

<a id="pcodecs26-pc26_check_headers"></a>
## Pc26 check headers

Check codec, ID, suffix and version range, then structural checksum. Isolate skip from v1 and DISI from v3.

Only DISI helper compares metadata version. Java requires equality for each companion on open.

**Compared paths** · lucene-codecs/src/doc_values.rs:955–999,1035–1056 ↔ Lucene90DocValuesProducer.java:129–211

**Commits** · `90d3ab075`, `d6fee022c`, `eb76a889c`, `3dca853f7`

- doc_values.rs L955 (`crates/lucene-codecs/src/doc_values.rs#L955`) · M52315, M52316, M52318

<a id="pcodecs26-pc26_skipmeta"></a>
## Pc26 skipmeta

Read extent, max before min, doc count, last ID and v2+ max multiplicity.

Older empty gives zero, others unknown before inference.

**Compared paths** · lucene-codecs/src/doc_values.rs:1007–1030 ↔ Lucene90DocValuesProducer.java:370–388

**Commits** · `d6fee022c`

- doc_values.rs L1007 (`crates/lucene-codecs/src/doc_values.rs#L1007`) · M52317

<a id="pcodecs26-pc26_advance"></a>
## Pc26 advance

Initialize one unpositioned level, visit coarsest first, jump 8^level intervals, retain enclosing valid levels, sentinel past last doc.

Rust uses fully decoded intervals and treats missing promised interval as exhaustion. Java streams and skips bytes. Forward targets only. See DV01 for eager cross-field construction.

**Compared paths** · lucene-codecs/src/doc_values.rs:1199–1266 ↔ Lucene90DocValuesProducer.java:2611–2669

**Commits** · `eb76a889c`

- doc_values.rs L1199 (`crates/lucene-codecs/src/doc_values.rs#L1199`) · M52320, M52321

<a id="pcodecs26-pc26_range"></a>
## Pc26 range

Initialize at zero, skip through coarsest consecutive disjoint range and advance beyond its last doc.

Rust guards sentinel before increment.

**Compared paths** · lucene-codecs/src/doc_values.rs:1273–1304 ↔ DocValuesSkipper.java:118–136

**Commits** · `eb76a889c`

- doc_values.rs L1273 (`crates/lucene-codecs/src/doc_values.rs#L1273`) · M52322

<a id="pcodecs26-pc26_summaries"></a>
## Pc26 summaries

Expose active level count, inclusive local doc and value extrema, local count and global extrema, count and max multiplicity.

Constant-time fixed arrays and borrowed field summary, require valid level.

**Compared paths** · lucene-codecs/src/doc_values.rs:1308–1363 ↔ Lucene90DocValuesProducer.java:2670–2720

**Commits** · `eb76a889c`

- doc_values.rs L1308 (`crates/lucene-codecs/src/doc_values.rs#L1308`) · M52323, M52324, M52325, M52326, M52327, M52328, M52329, M52330, M52331, M52332

<a id="pcodecs26-pc26_bounds"></a>
## Pc26 bounds

Checked offset plus length or explicit endpoints, fallible usize conversion then bounded borrowed range.

Invalid spans yield generic EOF at zero. Java delegates to input slices and reads.

**Compared paths** · lucene-codecs/src/doc_values.rs:1377–1392 ↔ Lucene90DocValuesProducer.java:1330–1347,1380–1388,2611–2616

**Commits** · `eb76a889c`, `d82040f6e`

- doc_values.rs L1377 (`crates/lucene-codecs/src/doc_values.rs#L1377`) · M52333, M52334

