# Doc values generations and field metadata fixtures

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs29-pc29_binary_overlay_roundtrip"></a>
## Pc29 binary overlay roundtrip

Round-trip variable byte lengths, a present zero-length string, a removal and unsorted repeated IDs. The repeated ID must keep the final bytes and appear only once in the map.

Tests the standalone Rust serialization. Java supplies the update and reset semantics.

**Compared paths** · doc_values_updates/tests.rs:345–379 ↔ DocValuesFieldUpdates.java:287–328,446–465, BinaryDocValuesFieldUpdates.java:94–100

**Commits** · `eb76a889c`

- tests.rs L345 (`crates/lucene-codecs/src/doc_values_updates/tests.rs#L345`) · M52495, M52496, M52497

<a id="pcodecs29-pc29_binary_overlay_envelope"></a>
## Pc29 binary overlay envelope

Check that numeric and binary standalone readers reject each other's files. Check rejection with a different segment ID and a changed checksum byte.

The codec names are Rust-specific. This probes the file envelope.

**Compared paths** · doc_values_updates/tests.rs:382–399 ↔ CodecUtil.java:470–473,560–579

**Commits** · `eb76a889c`

- tests.rs L382 (`crates/lucene-codecs/src/doc_values_updates/tests.rs#L382`) · M52498, M52499

<a id="pcodecs29-pc29_binary_overlay_bounds"></a>
## Pc29 binary overlay bounds

Check typed errors for descending IDs and a negative binary length. A short input advertising large count and byte length is expected to return EOF.

The combined fixture observes the resulting error without measuring reservations.

**Compared paths** · doc_values_updates/tests.rs:402–445 ↔ DocValuesFieldUpdates.java:446–465, BinaryDocValuesFieldUpdates.java:94–100

**Commits** · `eb76a889c`, `463052801`

- tests.rs L402 (`crates/lucene-codecs/src/doc_values_updates/tests.rs#L402`) · M52500, M52501, M52502

<a id="pcodecs29-pc29_binary_overlay_resolve"></a>
## Pc29 binary overlay resolve

Use an empty base entry and no base bytes. Exercise one update map, newer assignments replacing older ones, fallback to an earlier assignment, resets in different generations and the no-generation case.

Unassigned IDs in this fixture already resolve to absent. The real base-column merge checks are separate.

**Compared paths** · doc_values_updates/tests.rs:451–541 ↔ DocValuesFieldUpdates.java:153–212, ReadersAndUpdates.java:733–764

**Commits** · `eb76a889c`

- tests.rs L451 (`crates/lucene-codecs/src/doc_values_updates/tests.rs#L451`) · M52503, M52504, M52505, M52506, M52507

<a id="pcodecs29-pc29_generation_helpers"></a>
## Pc29 generation helpers

Generate an ordinary numeric base, parse and own the entry and bytes. Construct minimal number-zero metadata for numeric and binary tests, read every requested document and own binary results for comparison.

The helpers construct field records directly and decode with Rust readers.

**Compared paths** · doc_values_updates/tests.rs:550–616 ↔ Lucene90DocValuesProducer.java:338–420,875–900,1320–1347

**Commits** · `eb76a889c`

- tests.rs L550 (`crates/lucene-codecs/src/doc_values_updates/tests.rs#L550`) · M52508, M52509, M52510, M52511, M52512, M52513

<a id="pcodecs29-pc29_numeric_merge_tests"></a>
## Pc29 numeric merge tests

Compare a four-document replacement and removal to the complete expected column. Check set, reset and set again at one ID, and one set on an absent base.

The update order is given by the caller. No buffered packet ordering is tested.

**Compared paths** · doc_values_updates/tests.rs:619–647 ↔ ReadersAndUpdates.java:516–536,733–764, DocValuesFieldUpdates.java:446–465

**Commits** · `eb76a889c`

- tests.rs L619 (`crates/lucene-codecs/src/doc_values_updates/tests.rs#L619`) · M52514, M52515, M52516

<a id="pcodecs29-pc29_merge_doc_bounds"></a>
## Pc29 merge doc bounds

Supply invalid negative and high numeric IDs and an ID equal to the binary document count. Check error returns for both helpers.

No base is present. These assertions concern input ranges.

**Compared paths** · doc_values_updates/tests.rs:650–658 ↔ DocValuesFieldUpdates.java:366–397

**Commits** · `eb76a889c`

- tests.rs L650 (`crates/lucene-codecs/src/doc_values_updates/tests.rs#L650`) · M52517

<a id="pcodecs29-pc29_numeric_generation_tests"></a>
## Pc29 numeric generation tests

Round-trip three supplied numeric column shapes with all values, a hole and all resets. Compare optional values across each whole column.

Readback checks observable values without asserting exact metadata marker bytes.

**Compared paths** · doc_values_updates/tests.rs:661–687 ↔ Lucene90DocValuesConsumer.java:463–480, Lucene90DocValuesProducer.java:875–900

**Commits** · `eb76a889c`

- tests.rs L661 (`crates/lucene-codecs/src/doc_values_updates/tests.rs#L661`) · M52518, M52519, M52520

<a id="pcodecs29-pc29_binary_generation_tests"></a>
## Pc29 binary generation tests

Check preservation of empty binary data alongside a missing row, then parse a dense three-row base, replace one row and remove another while checking the untouched row.

Direct helpers exercise value semantics without the segment generation registry.

**Compared paths** · doc_values_updates/tests.rs:690–726 ↔ ReadersAndUpdates.java:455–483, Lucene90DocValuesConsumer.java:631–688

**Commits** · `eb76a889c`, `83d4d9810`

- tests.rs L690 (`crates/lucene-codecs/src/doc_values_updates/tests.rs#L690`) · M52521, M52522

<a id="pcodecs29-pc29_generation_suffix"></a>
## Pc29 generation suffix

Write with a generation-specific suffix and compare metadata parsing under matching, empty and different generation suffixes.

This reads the metadata header only. Physical naming and commit publication are separate responsibilities.

**Compared paths** · doc_values_updates/tests.rs:729–739 ↔ SegmentDocValuesProducer.java:83–94, Lucene90DocValuesProducer.java:91–112

**Commits** · `eb76a889c`

- tests.rs L729 (`crates/lucene-codecs/src/doc_values_updates/tests.rs#L729`) · M52523

<a id="pcodecs29-pc29_numeric_standalone"></a>
## Pc29 numeric standalone

Copy and stably order updates by ID, retain the last value per run and encode presence followed by optional long. Verify header and footer, increasing IDs and legacy assignments when reading a map. Memory scales with buffered entries.

A Rust standalone format used by an explicit soft-delete helper. Java uses packed updates and original ordinals for stable tie resolution.

**Compared paths** · doc_values_updates.rs:104–207, soft_deletes.rs:301–307 ↔ NumericDocValuesFieldUpdates.java:106–117, DocValuesFieldUpdates.java:288–328,446–465

**Commits** · `141c4e073`, `eb76a889c`, `463052801`

- doc_values_updates.rs L114 (`crates/lucene-codecs/src/doc_values_updates.rs#L114`) · M52524, M52525

<a id="pcodecs29-pc29_numeric_lookup"></a>
## Pc29 numeric lookup

Visit one map or walk an oldest-first input in reverse until the first key, including a reset. Decode the base only on complete absence. Cost is up to one lookup per generation plus the fallback.

Caller supplies the chain. This path is independent of the segment producer's managed overlays.

**Compared paths** · doc_values_updates.rs:220–267 ↔ DocValuesFieldUpdates.java:153–212, ReadersAndUpdates.java:733–764

**Commits** · `141c4e073`, `0277f4435`, `eb76a889c`

- doc_values_updates.rs L220 (`crates/lucene-codecs/src/doc_values_updates.rs#L220`) · M52526, M52527

<a id="pcodecs29-pc29_binary_standalone"></a>
## Pc29 binary standalone

Sort cloned update pairs stably, retain the last per document and serialize presence plus length and bytes. Require version one, bound the declared lengths against remaining data, reject non-increasing IDs and verify the footer.

Storage grows with all cloned input bytes before deduplication. Java buffers values using offsets and lengths with a shared byte builder.

**Compared paths** · doc_values_updates.rs:269–388 ↔ BinaryDocValuesFieldUpdates.java:77–100, DocValuesFieldUpdates.java:288–328,446–465

**Commits** · `eb76a889c`, `463052801`

- doc_values_updates.rs L289 (`crates/lucene-codecs/src/doc_values_updates.rs#L289`) · M52528, M52529

<a id="pcodecs29-pc29_binary_lookup"></a>
## Pc29 binary lookup

Return borrowed bytes from the first matching update, with a reset taking precedence over older entries. Resolve the base through the borrowed binary accessor only after missing every supplied map.

The lifetime ties results to supplied maps or original bytes. Base fallback requires a representation supporting that accessor.

**Compared paths** · doc_values_updates.rs:393–421, doc_values.rs:2507–2514 ↔ DocValuesFieldUpdates.java:153–212, ReadersAndUpdates.java:455–483

**Commits** · `eb76a889c`, `cd0e5770f`

- doc_values_updates.rs L393 (`crates/lucene-codecs/src/doc_values_updates.rs#L393`) · M52530, M52531

<a id="pcodecs29-pc29_merge_numeric"></a>
## Pc29 merge numeric

Read current values using one ascending cursor, or initialize absent rows. Validate each packet ID and overwrite rows in arrival order. Output length equals the segment's document count for valid inputs.

Java merges populated IDs in iterator order. The Rust helper owns a complete optional-value vector even for sparse columns.

**Compared paths** · doc_values_updates.rs:427–478, field_updates.rs:375–398 ↔ ReadersAndUpdates.java:516–536,690–764

**Commits** · `eb76a889c`

- doc_values_updates.rs L450 (`crates/lucene-codecs/src/doc_values_updates.rs#L450`) · M52532

<a id="pcodecs29-pc29_merge_binary"></a>
## Pc29 merge binary

Read every current row with a reusable binary reader and copy present payloads. Clone incoming assignments by ID after bounds checks, preserving empty values and removals.

The output owns payloads independently of reader scratch and input updates. Cost includes all base values before replacement.

**Compared paths** · doc_values_updates.rs:480–506, field_updates.rs:582–598 ↔ ReadersAndUpdates.java:455–483,690–764

**Commits** · `eb76a889c`, `cd0e5770f`

- doc_values_updates.rs L483 (`crates/lucene-codecs/src/doc_values_updates.rs#L483`) · M52533

<a id="pcodecs29-pc29_numeric_generation"></a>
## Pc29 numeric generation

Check for full presence, collect either flat longs or indexed present pairs, and pass the supplied field number, segment ID and generation suffix to the writer. The skip variant always builds pairs and requests skip metadata for that field.

Full-generation output uses the default three-file format. Java writer eligibility for skip-indexed updates is a separate check in FieldInfos.java:610–618.

**Compared paths** · doc_values_updates.rs:508–581, field_updates.rs:384–399 ↔ Lucene90DocValuesConsumer.java:181–195,295–350,463–481

**Commits** · `eb76a889c`, `0345d0e15`

- doc_values_updates.rs L524 (`crates/lucene-codecs/src/doc_values_updates.rs#L524`) · M52534, M52535

<a id="pcodecs29-pc29_binary_generation"></a>
## Pc29 binary generation

Consume the optional-byte column. Move dense values or present ID and value pairs into the respective single-field writer. The sparse codec path validates IDs by sorting a copy.

Input ownership permits direct moves in this layer. Overall memory also depends on the delegated sparse writer and returned files.

**Compared paths** · doc_values_updates.rs:583–617, doc_values.rs:4380–4385,4655–4668 ↔ Lucene90DocValuesConsumer.java:631–691

**Commits** · `eb76a889c`, `83d4d9810`

- doc_values_updates.rs L587 (`crates/lucene-codecs/src/doc_values_updates.rs#L587`) · M52536

<a id="pcodecs29-pc29_field_bytes"></a>
## Pc29 field bytes

Seed one docs-only field with no generation, dimensions or attributes. Append its name, number, flags, typed options, optional skip byte, little-endian generation, empty map and point and vector descriptors.

The synthetic builder permits inconsistent combinations rejected by normal construction.

**Compared paths** · field_infos/tests.rs:26–63 ↔ Lucene94FieldInfosFormat.java:427–457

**Commits** · `840866483`

- tests.rs L26 (`crates/lucene-codecs/src/field_infos/tests.rs#L26`) · M52537, M52538

<a id="pcodecs29-pc29_fnm_bytes"></a>
## Pc29 fnm bytes

Set a deterministic ID, empty suffix and current version. Construct the header, field count, field records, footer magic and algorithm, then append the calculated checksum.

Independent byte assembly is used for parser fixtures. Version and field layout are independently configurable.

**Compared paths** · field_infos/tests.rs:74–102 ↔ Lucene94FieldInfosFormat.java:410–459

**Commits** · `840866483`

- tests.rs L74 (`crates/lucene-codecs/src/field_infos/tests.rs#L74`) · M52539, M52540

<a id="pcodecs29-pc29_fnm_scalars"></a>
## Pc29 fnm scalars

Encode seven bits per byte with a continuation flag and unsigned right shifts, then use this encoding for the byte length of UTF-8 strings.

Test utilities also support synthetic signed bit patterns.

**Compared paths** · field_infos/tests.rs:105–122 ↔ DataOutput.java:198–205,271–275

**Commits** · `840866483`

- tests.rs L105 (`crates/lucene-codecs/src/field_infos/tests.rs#L105`) · M52541, M52542

<a id="pcodecs29-pc29_basic_fields"></a>
## Pc29 basic fields

Parse zero records and one field named id. Check cardinality, name and docs-only indexing.

Small current-version fixtures without attributes.

**Compared paths** · field_infos/tests.rs:125–139 ↔ Lucene94FieldInfosFormat.java:147–160,185–195,247

**Commits** · `840866483`

- tests.rs L125 (`crates/lucene-codecs/src/field_infos/tests.rs#L125`) · M52543, M52544

<a id="pcodecs29-pc29_field_uniqueness"></a>
## Pc29 field uniqueness

Supply duplicate names or numbers and two distinct fields with the same singleton metadata role. Require the corresponding collection-level error and diagnostic.

Two-field fixtures constrain uniqueness without addressing validation cost on wide schemas.

**Compared paths** · field_infos/tests.rs:146–195, field_infos.rs:591–635 ↔ FieldInfos.java:88–137,153–172

**Commits** · `eb76a889c`

- tests.rs L146 (`crates/lucene-codecs/src/field_infos/tests.rs#L146`) · M52545, M52546, M52547, M52548

<a id="pcodecs29-pc29_metadata_roles"></a>
## Pc29 metadata roles

Mark one soft-deletes and one different parent field, resolve names and numbers and check a missing name. A plain field must leave both roles absent.

Only metadata identity and lookup are checked.

**Compared paths** · field_infos/tests.rs:201–223 ↔ FieldInfos.java:124–137,302–309,330–332

**Commits** · `eb76a889c`

- tests.rs L201 (`crates/lucene-codecs/src/field_infos/tests.rs#L201`) · M52549, M52550

<a id="pcodecs29-pc29_number_and_flags"></a>
## Pc29 number and flags

Check a negative field number with its offending name and an unused high flag bit with the corresponding error.

One representative of each category.

**Compared paths** · field_infos/tests.rs:226–245 ↔ Lucene94FieldInfosFormat.java:154–171

**Commits** · `840866483`

- tests.rs L226 (`crates/lucene-codecs/src/field_infos/tests.rs#L226`) · M52551, M52552

<a id="pcodecs29-pc29_flag_versions"></a>
## Pc29 flag versions

Reject a parent bit under format zero and a skip bit under format one. Check acceptance of the parent bit in the current layout.

Version checks occur before decoding the options. Only the format-one fixture explicitly omits the later skip-type byte.

**Compared paths** · field_infos/tests.rs:248–268,296–307, field_infos.rs:724–742 ↔ Lucene94FieldInfosFormat.java:164–194,467–479

**Commits** · `840866483`

- tests.rs L248 (`crates/lucene-codecs/src/field_infos/tests.rs#L248`) · M52553, M52554, M52556

<a id="pcodecs29-pc29_field_count"></a>
## Pc29 field count

Check two inconsistent count encodings with updated checksums. The negative case must identify a negative count and the large positive case must produce a different error.

Reader reservations are capped by remaining bytes. Assertions inspect errors without allocation instrumentation.

**Compared paths** · field_infos/tests.rs:271–293, field_infos.rs:699–706 ↔ Lucene94FieldInfosFormat.java:147–149

**Commits** · `463052801`

- tests.rs L271 (`crates/lucene-codecs/src/field_infos/tests.rs#L271`) · M52555

<a id="pcodecs29-pc29_dv_flags"></a>
## Pc29 dv flags

Accept numeric values with range skip metadata. Reject range skip or a non-default update generation on a field lacking doc values.

Field construction and update eligibility are separate contracts.

**Compared paths** · field_infos/tests.rs:310–334,653–663 ↔ FieldInfo.java:160–174, Lucene94FieldInfosFormat.java:188–195

**Commits** · `840866483`

- tests.rs L310 (`crates/lucene-codecs/src/field_infos/tests.rs#L310`) · M52557, M52558, M52574

<a id="pcodecs29-pc29_enum_options"></a>
## Pc29 enum options

Exercise invalid integer tags for index options, doc-values type, skip type, vector encoding and similarity. Each fixture expects its corresponding typed error.

One value immediately above the valid set for each enum.

**Compared paths** · field_infos/tests.rs:337–394 ↔ Lucene94FieldInfosFormat.java:290–352,390–408

**Commits** · `840866483`

- tests.rs L337 (`crates/lucene-codecs/src/field_infos/tests.rs#L337`) · M52559, M52560, M52561, M52562, M52563

<a id="pcodecs29-pc29_point_dimensions"></a>
## Pc29 point dimensions

Set one data and one index dimension of eight bytes. Check parsed data dimensions and byte width.

The two counts are equal in this file fixture, with distinct counts in the separate setter check.

**Compared paths** · field_infos/tests.rs:397–407 ↔ Lucene94FieldInfosFormat.java:202–210

**Commits** · `840866483`

- tests.rs L397 (`crates/lucene-codecs/src/field_infos/tests.rs#L397`) · M52564

<a id="pcodecs29-pc29_payload_rules"></a>
## Pc29 payload rules

Compare payload eligibility under docs and frequencies versus indexing positions. Both synthetic records and direct checked construction exercise rejection and acceptance.

The inputs are indexed so the non-indexed normalization step cannot clear the payload flag.

**Compared paths** · field_infos/tests.rs:412–433,496–511 ↔ FieldInfo.java:106–114,137–143

**Commits** · `840866483`, `536939dfa`

- tests.rs L412 (`crates/lucene-codecs/src/field_infos/tests.rs#L412`) · M52565, M52566, M52570

<a id="pcodecs29-pc29_normalize_flags"></a>
## Pc29 normalize flags

For an unindexed field check that term vectors, payloads and omit-norms flags clear before validation. Exercise flags separately and combined in bytes and combined via setters.

Construction normalizes these flags. Raw unchecked records have separate behavior.

**Compared paths** · field_infos/tests.rs:444–463,483–493, field_infos.rs:431–439 ↔ FieldInfo.java:106–114

**Commits** · `536939dfa`

- tests.rs L444 (`crates/lucene-codecs/src/field_infos/tests.rs#L444`) · M52567, M52569

<a id="pcodecs29-pc29_field_seed_setters"></a>
## Pc29 field seed setters

Check the default field's type, number and vector defaults. Exercise indexing options, flags, sorted numeric range metadata, attributes, two data dimensions with one indexed dimension, byte vectors and distinct role setters.

Getter and constructor checks on metadata only. No file round trip in these two cases.

**Compared paths** · field_infos/tests.rs:468–480,556–608 ↔ FieldInfo.java:84–125, FieldInfos.java:574–594

**Commits** · `536939dfa`

- tests.rs L468 (`crates/lucene-codecs/src/field_infos/tests.rs#L468`) · M52568, M52572

<a id="pcodecs29-pc29_field_constraints"></a>
## Pc29 field constraints

Collect ten invalid field definitions covering incompatible skip and generation metadata, negative or inconsistent point dimensions and widths, negative vector dimension and conflicting field roles. Require a per-field consistency error.

The fixtures rely on concrete Rust enums. Java has additional checks on nullable references.

**Compared paths** · field_infos/tests.rs:514–553, field_infos.rs:468–505 ↔ FieldInfo.java:160–235

**Commits** · `536939dfa`

- tests.rs L514 (`crates/lucene-codecs/src/field_infos/tests.rs#L514`) · M52571

<a id="pcodecs29-pc29_collection_constructor"></a>
## Pc29 collection constructor

Build collections via the public constructor and check per-field payload constraints, duplicate names and numbers, repeated roles and flag normalization on an unindexed field.

Small collections exercise validation and normalization. Java receives previously constructed field instances.

**Compared paths** · field_infos/tests.rs:611–650, field_infos.rs:536–549,591–635 ↔ FieldInfo.java:106–125, FieldInfos.java:88–137,153–172

**Commits** · `536939dfa`

- tests.rs L611 (`crates/lucene-codecs/src/field_infos/tests.rs#L611`) · M52573

