# Postings groups and point configuration and intersection fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs53-postings_route_kinds"></a>
## Postings route kinds

Completion and foreign dictionaries change the delegate. The default ordinal configuration reuses a static instance, while custom block settings validate before obtaining a static reference. Direct and named variants adjust suffix handling independently.

Constructor acceptance alone does not verify reader routing.

**Compared paths** · per_field_postings.rs:239–304 vs PerFieldPostingsFormat.java:204–255 and BlockTreeOrdsPostingsFormat.java:42–60

**Commits** · `d410b0552`, `359f5273c`, `e9d673cb5`

- per_field_postings.rs L239 (`crates/lucene-codecs/src/per_field_postings.rs#L239`) · M54421, M54422, M54423, M54424, M54425

<a id="pcodecs53-postings_route_names"></a>
## Postings route names

A validated optional compression level, numeric instance tag and wrapper name affect routing. Name resolution prefers the wrapper and otherwise chooses by kind and compression. Block sizes and compression feed the write options.

The Zstd dictionary is an extension. Numeric instance tags allow equal settings to be kept separate.

**Compared paths** · per_field_postings.rs:314–353 vs PerFieldPostingsFormat.java:213–254

**Commits** · `0423a08bf`, `25797e5a2`, `fbe0f2264`

- per_field_postings.rs L314 (`crates/lucene-codecs/src/per_field_postings.rs#L314`) · M54426, M54427, M54428, M54429

<a id="pcodecs53-postings_group_files"></a>
## Postings group files

One direct group uses an empty suffix. Otherwise the group uses its indexed name. File enumeration returns slices of buffered outputs and handles dictionaries, completion files, published files and streams separately.

Mixing a direct group with another group fails. Enumerating buffers alone does not list every on-disk file.

**Compared paths** · per_field_postings.rs:383–439,667–696 vs PerFieldPostingsFormat.java:229–254 and FSTTermsReader.java:74–75

**Commits** · `d410b0552`, `359f5273c`, `e9d673cb5`, `90780484f`

- per_field_postings.rs L383 (`crates/lucene-codecs/src/per_field_postings.rs#L383`) · M54430, M54431, M54432, M54435, M54436, M54437

<a id="pcodecs53-postings_buffered_write"></a>
## Postings buffered write

Segment-wide position and payload or offset capabilities govern the streams. Inputs are named and grouped in field order. Termless fields retain their route but skip dictionary records. Each group includes its original member numbers.

An empty segment schema uses input capabilities. The consistency assertion is debug-only.

**Compared paths** · per_field_postings.rs:459–550 vs PerFieldPostingsFormat.java:145–169

**Commits** · `4ba88df68`, `3352b1e28`, `f15b8987f`, `359f5273c`

- per_field_postings.rs L459 (`crates/lucene-codecs/src/per_field_postings.rs#L459`) · M54433

<a id="pcodecs53-postings_stream_write"></a>
## Postings stream write

Grouping and capability checks precede any fill callback. Each eligible group opens optional postings sinks, starts and finishes each field around its count-returning callback and separates streamed filenames from buffered dictionary outputs.

Any non-native group requests fallback before filling a field. Other outputs may stay buffered.

**Compared paths** · per_field_postings.rs:575–663 vs PerFieldPostingsFormat.java:145–195

**Commits** · `9db34fc12`, `90780484f`

- per_field_postings.rs L575 (`crates/lucene-codecs/src/per_field_postings.rs#L575`) · M54434

<a id="pcodecs53-postings_dictionary_dispatch"></a>
## Postings dictionary dispatch

Native block-tree and completion groups dispatch directly. Other dictionaries receive slices of borrowed dynamic term references, field metadata and a suffix-bearing write state. File count is checked before pairing bytes with extensions.

The custom state uses a zero maximum document count. Counting files cannot verify their contents.

**Compared paths** · per_field_postings.rs:706–775 vs PerFieldPostingsFormat.java:151–162 and FSTPostingsFormat.java:42–63

**Commits** · `359f5273c`

- per_field_postings.rs L706 (`crates/lucene-codecs/src/per_field_postings.rs#L706`) · M54438

<a id="pcodecs53-postings_installed_dispatch"></a>
## Postings installed dispatch

Installed consumers receive restricted native group views for either write or merge. Every acquired consumer closes even after an error. The operation error takes priority over the first close error. Other groups use their own writers.

The factory route is optional. Previously published output names differ from buffered slices.

**Compared paths** · per_field_postings.rs:782–910 vs PerFieldPostingsFormat.java:145–202

**Commits** · `f87be8332`

- per_field_postings.rs L782 (`crates/lucene-codecs/src/per_field_postings.rs#L782`) · M54439

<a id="pcodecs53-postings_completion_input"></a>
## Postings completion input

Completion input translates each term's document frequencies into runs of per-occurrence payloads. Missing and malformed payload data is rejected during conversion for the additional completion files.

Work depends on occurrence and payload volume. This reviews conversion only.

**Compared paths** · per_field_postings.rs:915–972 vs CompletionFieldsConsumer.java:60–226

**Commits** · `d410b0552`, `17a19db63`

- per_field_postings.rs L915 (`crates/lucene-codecs/src/per_field_postings.rs#L915`) · M54440, M54441

<a id="pcodecs53-postings_suffix_assignment"></a>
## Postings suffix assignment

UTF-16 name order determines instance encounter order. Matching groups append a member. New groups count earlier instances with the same format name. Attribute output omits direct groups and sorts by field number.

Runtime depends on field count and distinct instances. Numeric tags participate in Rust equality.

**Compared paths** · per_field_postings.rs:979–1026 vs PerFieldPostingsFormat.java:204–255

**Commits** · `4ba88df68`, `fbe0f2264`

- per_field_postings.rs L979 (`crates/lucene-codecs/src/per_field_postings.rs#L979`) · M54442, M54443

<a id="pcodecs53-postings_format_markers"></a>
## Postings format markers

Suffix parsing, registry lookup and markers classify required or unchecked files. Discovery normalizes loose and compound filenames, checks foreign markers against registered names and numeric suffixes, then sorts and deduplicates.

Java routes by field attributes. File matching depends on recognized names and suffix conventions.

**Compared paths** · per_field_postings.rs:1034–1099,1316–1351 vs PerFieldPostingsFormat.java:296–324

**Commits** · `4ba88df68`, `359f5273c`, `0ea7a1ac9`

- per_field_postings.rs L1034 (`crates/lucene-codecs/src/per_field_postings.rs#L1034`) · M54444, M54445, M54446, M54447, M54448, M54449, M54450, M54455

<a id="pcodecs53-postings_group_open"></a>
## Postings group open

Group opening resolves dictionaries, tracks postings stream offsets and combines fields. The shared variant can retain native dictionary backing while combining document, position and payload bytes. Foreign formats dispatch through conversion.

Storage depends on group layout, sharing and conversion.

**Compared paths** · per_field_postings.rs:1130–1219 vs PerFieldPostingsFormat.java:296–339

**Commits** · `4ba88df68`, `e0f00a118`, `359f5273c`

- per_field_postings.rs L1130 (`crates/lucene-codecs/src/per_field_postings.rs#L1130`) · M54451, M54452

<a id="pcodecs53-postings_foreign_conversion"></a>
## Postings foreign conversion

One route rewrites term metadata into native block trees over existing postings. The route for fully exposed postings rebuilds both postings and dictionary and maps writer failures to the foreign dictionary error.

Java retains the delegated producer directly. Re-encoding cost depends on its representation.

**Compared paths** · per_field_postings.rs:1228–1311 vs PerFieldPostingsFormat.java:313–339

**Commits** · `359f5273c`, `0ea7a1ac9`

- per_field_postings.rs L1228 (`crates/lucene-codecs/src/per_field_postings.rs#L1228`) · M54453, M54454

<a id="pcodecs53-bkd_validation_baseline"></a>
## Bkd validation baseline

A fixed segment ID, sign-flipped big-endian long encoding and nine values written four per leaf establish a three-leaf baseline. Locating the encoded BKD header allows localized mutations with expected error text.

A small synthetic shape and in-port writer serve as the control. Static assertion review only.

**Compared paths** · points/config_validation_tests.rs:8–60 vs BKDReader.java:84–125 and BKDConfig.java:56–85

**Commits** · `eb76a889c`, `03b6c7c59`

- config_validation_tests.rs L8 (`crates/lucene-codecs/src/points/config_validation_tests.rs#L8`) · M54456, M54457, M54458, M54459, M54460

<a id="pcodecs53-bkd_config_mutations"></a>
## Bkd config mutations

Mutations target zero and excess dimensions, indexed dimension limits and ordering, nonpositive widths or capacities and the array ceiling. Each case expects an explicit rejection before traversal.

Single shape mutations do not establish behavior for arbitrary combinations.

**Compared paths** · points/config_validation_tests.rs:63–104,154–163 vs BKDConfig.java:56–85

**Commits** · `eb76a889c`, `03b6c7c59`

- config_validation_tests.rs L63 (`crates/lucene-codecs/src/points/config_validation_tests.rs#L63`) · M54461, M54462, M54463, M54464, M54465, M54466, M54470

<a id="pcodecs53-bkd_packed_validation"></a>
## Bkd packed validation

Splicing the variable integer for 2^30 distinguishes product overflow from insufficient file bytes for a representable length. The controls also exercise a zero leaf count and reversed packed bounds.

The tests inspect Rust errors and do not run Java or measure allocations.

**Compared paths** · points/config_validation_tests.rs:110–147,166–185 vs BKDConfig.java:99–106 and BKDReader.java:84–125

**Commits** · `eb76a889c`, `03b6c7c59`

- config_validation_tests.rs L110 (`crates/lucene-codecs/src/points/config_validation_tests.rs#L110`) · M54467, M54468, M54469, M54471, M54472

<a id="pcodecs53-bkd_write_shape_validation"></a>
## Bkd write shape validation

Writer fixtures require InvalidConfig for zero leaf capacity or byte width and for dimensions above the total or indexed maxima.

The assertions identify the error variant, without byte-level interoperability checks.

**Compared paths** · points/config_validation_tests.rs:189–246 vs BKDConfig.java:56–85

**Commits** · `eb76a889c`, `03b6c7c59`

- config_validation_tests.rs L189 (`crates/lucene-codecs/src/points/config_validation_tests.rs#L189`) · M54473, M54474, M54475, M54476

<a id="pcodecs53-bkd_pointer_validation"></a>
## Bkd pointer validation

Fixed-offset assertions verify one-byte shape and count fields before changing the packed index pointer and length. The decode and intersect paths must reject impossible file ranges.

The handcrafted offsets apply only to the nine-point fixture.

**Compared paths** · points/config_validation_tests.rs:261–300 vs BKDReader.java:84–125 and Lucene90PointsReader.java:100–121

**Commits** · `eb76a889c`, `03b6c7c59`

- config_validation_tests.rs L261 (`crates/lucene-codecs/src/points/config_validation_tests.rs#L261`) · M54477, M54478

<a id="pcodecs53-bkd_flip_sweep"></a>
## Bkd flip sweep

An always-crossing visitor, regenerated footer and unwind boundary exercise open, decoding, range lookup and intersection for three bit changes per nonfooter byte in each file. Counters separate rejections and panics.

Each case stops at the first error. Accepted mutations have no semantic output oracle.

**Compared paths** · points/config_validation_tests.rs:308–398 vs Lucene90PointsReader.java:65–121 and PointValues.java:348–378

**Commits** · `eb76a889c`, `03b6c7c59`

- config_validation_tests.rs L308 (`crates/lucene-codecs/src/points/config_validation_tests.rs#L308`) · M54479, M54480, M54481, M54482, M54483

<a id="pcodecs53-bkd_range_oracles"></a>
## Bkd range oracles

A fixed ID and sortable longs build fixture bounds. A delegating visitor counts comparisons, inside IDs and examined values. The reference filters all decoded points against inclusive unsigned bounds in each indexed dimension.

The reference shares the decoder. The inside counter measures visits, despite the leaf-oriented name.

**Compared paths** · points/intersect_tests.rs:8–78 vs PointValues.java:289–338,348–378

**Commits** · `eb76a889c`, `03b6c7c59`

- intersect_tests.rs L8 (`crates/lucene-codecs/src/points/intersect_tests.rs#L8`) · M54484, M54485, M54486, M54487, M54488, M54489, M54490

<a id="pcodecs53-bkd_integer_predicate"></a>
## Bkd integer predicate

Two hundred deterministic bound pairs per width exercise 4- and 8-byte unsigned comparisons, endpoints, high bytes, unsupported shapes and a short input against a byte-wise oracle.

Fixed probes cover a subset of all bit patterns.

**Compared paths** · points/intersect_tests.rs:96–126 vs PointRangeQuery.java:134–147

**Commits** · `def90d7c9`, `03b6c7c59`

- intersect_tests.rs L96 (`crates/lucene-codecs/src/points/intersect_tests.rs#L96`) · M54491

<a id="pcodecs53-bkd_scratch_equivalence"></a>
## Bkd scratch equivalence

Six boxes over 400 three-dimensional points compare reusable and fresh scratch for ordered document results, comparison counts, examined values and estimates. A shared nonempty check controls vacuity.

Both paths use the same traversal. The fixture does not establish allocation savings.

**Compared paths** · points/intersect_tests.rs:129–187 vs PointValues.java:348–378,414–439

**Commits** · `c9a7ce4ed`, `03b6c7c59`

- intersect_tests.rs L129 (`crates/lucene-codecs/src/points/intersect_tests.rs#L129`) · M54492

<a id="pcodecs53-bkd_box_walks"></a>
## Bkd box walks

One-dimensional ranges and two-dimensional signed integer boxes compare sorted IDs against full decode. Narrow and universal ranges add bounds on visited cells, examined values and inside-ID counts.

Sorted comparisons establish membership and multiplicity only. Split-dimension changes are inferred from the input shape.

**Compared paths** · points/intersect_tests.rs:190–303 vs PointValues.java:348–378 and BKDReader.java:587–627

**Commits** · `eb76a889c`, `03b6c7c59`

- intersect_tests.rs L190 (`crates/lucene-codecs/src/points/intersect_tests.rs#L190`) · M54493, M54494, M54495

<a id="pcodecs53-bkd_single_and_repeated"></a>
## Bkd single and repeated

A five-point root leaf checks an inclusive interior range and an outside range. Four hundred points across five repeating values and 100 leaves use original input as the range membership oracle.

No direct instrumentation verifies a particular split encoding or file read count.

**Compared paths** · points/intersect_tests.rs:306–374 vs BKDReader.java:587–627,894–935

**Commits** · `eb76a889c`, `03b6c7c59`

- intersect_tests.rs L306 (`crates/lucene-codecs/src/points/intersect_tests.rs#L306`) · M54496, M54497

<a id="pcodecs53-bkd_bulk_visits"></a>
## Bkd bulk visits

The local visitor classifies disjoint, fully contained and crossing cells and appends accepted IDs. Three 2000-point layouts compare sorted output against the range helper and require range, bitmap and repeated-value callbacks respectively.

Use counts aggregate across four bounds per layout. Only the assigned visitor declarations and enclosing test are credited.

**Compared paths** · points/intersect_tests.rs:381–484 vs DocIdsWriter.java:443–485 and BKDReader.java:894–935

**Commits** · `e9eaa96de`, `03b6c7c59`

- intersect_tests.rs L381 (`crates/lucene-codecs/src/points/intersect_tests.rs#L381`) · M54498, M54499, M54500

