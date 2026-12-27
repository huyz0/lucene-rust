# Completion, compound files and compression

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs21-pc21_test_default"></a>
## Pc21 test default

Inspect pending count before and after finish, and false empty field finish preserving prior output.

Rust debug text assertion. No lookup exercised.

**Compared paths** · lucene-codecs/src/completion/tests.rs:173–185 ↔ NRTSuggesterBuilder.java:86–107 CompletionFieldsConsumer.java:190–197

**Commits** · `8d85cb797`

- tests.rs L173 (`crates/lucene-codecs/src/completion/tests.rs#L173`) · M51857

<a id="pcodecs21-pc21_error"></a>
## Pc21 error

Wrap messages for invalid arguments and malformed data at caller-selected sites.

Rust categories differ from Java exception types.

**Compared paths** · lucene-codecs/src/completion.rs:39–45 ↔ NRTSuggester.java:329–340 CompletionFieldsConsumer.java:220–228

**Commits** · `8d74c6d14`

- completion.rs L39 (`crates/lucene-codecs/src/completion.rs#L39`) · M51858, M51859

<a id="pcodecs21-pc21_weight"></a>
## Pc21 weight

Reverse nonnegative weights in the signed int domain for minimum-first traversal, using the same subtraction to recover.

Decode uses wrapping long arithmetic without Java debug assertion.

**Compared paths** · lucene-codecs/src/completion.rs:49–61 ↔ NRTSuggester.java:329–340

**Commits** · `8d74c6d14`

- completion.rs L49 (`crates/lucene-codecs/src/completion.rs#L49`) · M51860, M51861

<a id="pcodecs21-pc21_payload"></a>
## Pc21 payload

Append separator and variable document ID to surface bytes. Return position of first separator.

Rust supplies an already sliced surface and returns None if absent. Java parser also decodes characters.

**Compared paths** · lucene-codecs/src/completion.rs:64–75 ↔ NRTSuggester.java:346–370

**Commits** · `8d74c6d14`

- completion.rs L64 (`crates/lucene-codecs/src/completion.rs#L64`) · M51862, M51863

<a id="pcodecs21-pc21_builder"></a>
## Pc21 builder

Default creates paired positive integer and byte sequence compiler with byte labels, zero paths and empty queue. Starting a term copies analyzed bytes and appends zero.

Rust debug reports pending count and maximum paths.

**Compared paths** · lucene-codecs/src/completion.rs:111–144 ↔ NRTSuggesterBuilder.java:45–69

**Commits** · `8d74c6d14`

- completion.rs L111 (`crates/lucene-codecs/src/completion.rs#L111`) · M51865, M51866, M51867, M51868

<a id="pcodecs21-pc21_offer"></a>
## Pc21 offer

Build payload then encode weight and sift strictly smaller values toward heap root. Equal weights do not displace parents.

Array order matters because finish iterates rather than polling.

**Compared paths** · lucene-codecs/src/completion.rs:147–171 ↔ NRTSuggesterBuilder.java:75–78,136–141

**Commits** · `8d74c6d14`

- completion.rs L147 (`crates/lucene-codecs/src/completion.rs#L147`) · M51869, M51870

<a id="pcodecs21-pc21_dedup"></a>
## Pc21 dedup

Enumerate queue array, append dedup arc labels. On full level write sentinel then extend key. Limit grows as twice depth plus one, multiplied by depth past five and capped at 255. Record maximum queue size.

Compiler receives owned label vector and payload copy. Java uses reusable integer scratch and clears queue.

**Compared paths** · lucene-codecs/src/completion.rs:80–89,179–210 ↔ NRTSuggesterBuilder.java:81–100,124–134

**Commits** · `8d74c6d14`

- completion.rs L80 (`crates/lucene-codecs/src/completion.rs#L80`) · M51864, M51871

<a id="pcodecs21-pc21_store"></a>
## Pc21 store

No compiled paths means no bytes. Otherwise append saved FST followed by maximum paths, end symbol and separator.

Rust builds serialized bytes before append. Java writes through DataOutput.

**Compared paths** · lucene-codecs/src/completion.rs:214–223 ↔ NRTSuggesterBuilder.java:103–117 FST.java:524–527

**Commits** · `8d74c6d14`

- completion.rs L214 (`crates/lucene-codecs/src/completion.rs#L214`) · M51872

<a id="pcodecs21-pc21_field"></a>
## Pc21 field

Track frequency plus one maximum per term and global min and max weight. Decode length, surface, weight minus one and type per position. Reject mixed types and reset empty minimum on finish.

Caller supplies grouped TermDoc payloads where Java receives a posting stream.

**Compared paths** · lucene-codecs/src/completion.rs:246–301 ↔ CompletionFieldsConsumer.java:169–233

**Commits** · `8d74c6d14`

- completion.rs L246 (`crates/lucene-codecs/src/completion.rs#L246`) · M51873, M51874, M51875, M51876

<a id="pcodecs21-pc21_files"></a>
## Pc21 files

Initialize dictionary header and capture offset before each nonempty field. Emit delegate name, count, field number, offset, bounds, type and both footers.

Delegate postings and field number resolution supplied externally.

**Compared paths** · lucene-codecs/src/completion.rs:326–402 ↔ CompletionFieldsConsumer.java:61–115,121–158

**Commits** · `8d74c6d14`

- completion.rs L326 (`crates/lucene-codecs/src/completion.rs#L326`) · M51877, M51878, M51879

<a id="pcodecs21-pc21_order"></a>
## Pc21 order

Replay UTF16 string hash spread, initial capacity 16, 75 percent growth and crowded bucket resizes below 64. Stable sort by final bucket.

Explicitly excludes Java treeified bucket order. Names assumed distinct.

**Compared paths** · lucene-codecs/src/completion.rs:417–447 ↔ CompletionFieldsConsumer.java:55,110–113,146–154

**Commits** · `8d74c6d14`

- completion.rs L417 (`crates/lucene-codecs/src/completion.rs#L417`) · M51880

<a id="pcodecs21-pc21_load"></a>
## Pc21 load

Read FST prefix then path maximum, ignored end label and payload separator. Require at least one path.

Java uses off heap store and does not explicitly check positive path count here.

**Compared paths** · lucene-codecs/src/completion.rs:470–488 ↔ NRTSuggester.java:309–325

**Commits** · `8d74c6d14`

- completion.rs L470 (`crates/lucene-codecs/src/completion.rs#L470`) · M51881

<a id="pcodecs21-pc21_open"></a>
## Pc21 open

Check headers, dictionary footer shape, index checksum and offsets. Store file-order metadata and lazy slots.

Delegate string retained for caller, Java resolves format and field names during open.

**Compared paths** · lucene-codecs/src/completion.rs:508–568 ↔ CompletionFieldsProducer.java:77–121 CompletionsTermsReader.java:49–58

**Commits** · `8d74c6d14`

- completion.rs L508 (`crates/lucene-codecs/src/completion.rs#L508`) · M51882

<a id="pcodecs21-pc21_lazy"></a>
## Pc21 lazy

Find field number then return shared cached FST or load from its offset, retaining successful value only.

OnceLock guards publication. Java synchronizes whole load method.

**Compared paths** · lucene-codecs/src/completion.rs:572–584 ↔ CompletionsTermsReader.java:64–70 CompletionFieldsProducer.java:180–186

**Commits** · `8d74c6d14`, `130521083`

- completion.rs L572 (`crates/lucene-codecs/src/completion.rs#L572`) · M51883

<a id="pcodecs21-pc21_test_cfe"></a>
## Pc21 test cfe

Build vint UTF8 strings, little-endian entry offsets and lengths, big-endian magic and CRC.

Synthetic entries isolate reader behavior from the writer.

**Compared paths** · lucene-codecs/src/compound_format/tests.rs:4–56 ↔ Lucene90CompoundReader.java:117–157 Lucene90CompoundFormat.java:93–106

**Commits** · `03b6c7c59`

- tests.rs L4 (`crates/lucene-codecs/src/compound_format/tests.rs#L4`) · M51884, M51885, M51886, M51887

<a id="pcodecs21-pc21_test_cfe_parse"></a>
## Pc21 test cfe parse

Exercise empty table, duplicate .fnm and wrong segment ID against Java header and map checks.

Small examples only.

**Compared paths** · lucene-codecs/src/compound_format/tests.rs:59–86 ↔ Lucene90CompoundReader.java:117–157

**Commits** · `03b6c7c59`

- tests.rs L59 (`crates/lucene-codecs/src/compound_format/tests.rs#L59`) · M51888, M51889, M51890

<a id="pcodecs21-pc21_test_slice"></a>
## Pc21 test slice

Read hello and world members and check unknown name and out-of-range offsets 1000 and -8.

Checks slice boundaries, independent of integrity verification.

**Compared paths** · lucene-codecs/src/compound_format/tests.rs:89–122,169–179,211–217 ↔ Lucene90CompoundReader.java:173–201

**Commits** · `03b6c7c59`

- tests.rs L89 (`crates/lucene-codecs/src/compound_format/tests.rs#L89`) · M51891, M51892, M51897, M51900

<a id="pcodecs21-pc21_test_extent"></a>
## Pc21 test extent

Check valid and empty data, length and ID errors and maximal signed extents.

Rust saturation case tests error outcome only.

**Compared paths** · lucene-codecs/src/compound_format/tests.rs:125–166,186–195 ↔ Lucene90CompoundReader.java:81–106

**Commits** · `03b6c7c59`

- tests.rs L125 (`crates/lucene-codecs/src/compound_format/tests.rs#L125`) · M51893, M51894, M51895, M51896, M51898

<a id="pcodecs21-pc21_test_count"></a>
## Pc21 test count

Inject maximal count into CFE and require failure.

Footer is stale, so error alone cannot isolate count guard.

**Compared paths** · lucene-codecs/src/compound_format/tests.rs:200–206 ↔ Lucene90CompoundReader.java:142–155

**Commits** · `03b6c7c59`

- tests.rs L200 (`crates/lucene-codecs/src/compound_format/tests.rs#L200`) · M51899

<a id="pcodecs21-pc21_test_headers"></a>
## Pc21 test headers

Calculate framed header sizes including 127 ASCII bytes and construct framed members.

ASCII single byte length subset.

**Compared paths** · lucene-codecs/src/compound_format/tests.rs:227–249 ↔ CodecUtil.java:155–157,274–310

**Commits** · `03b6c7c59`

- tests.rs L227 (`crates/lucene-codecs/src/compound_format/tests.rs#L227`) · M51901, M51902

<a id="pcodecs21-pc21_test_pack"></a>
## Pc21 test pack

Check three-member size order, empty and singleton compounds, zero-body framing and 64-byte offsets.

Ordinary member paths.

**Compared paths** · lucene-codecs/src/compound_format/tests.rs:252–310,360–408 ↔ Lucene90CompoundFormat.java:122–165

**Commits** · `03b6c7c59`

- tests.rs L252 (`crates/lucene-codecs/src/compound_format/tests.rs#L252`) · M51903, M51904, M51910, M51911

<a id="pcodecs21-pc21_test_bad_member"></a>
## Pc21 test bad member

Reject mismatched segment ID, bad magic, corrupted checksum, truncated and empty members.

Pre-copy validation compared with streaming validation.

**Compared paths** · lucene-codecs/src/compound_format/tests.rs:313–357 ↔ Lucene90CompoundFormat.java:138–155

**Commits** · `03b6c7c59`

- tests.rs L313 (`crates/lucene-codecs/src/compound_format/tests.rs#L313`) · M51905, M51906, M51907, M51908, M51909

<a id="pcodecs21-pc21_test_names"></a>
## Pc21 test names

Exercise 200 entries crossing count vint boundary, ties, empty and non-ASCII names and duplicate read failure.

Inputs already stripped unlike Java filenames.

**Compared paths** · lucene-codecs/src/compound_format/tests.rs:411–486 ↔ Lucene90CompoundFormat.java:125–165 Lucene90CompoundReader.java:142–155

**Commits** · `03b6c7c59`

- tests.rs L411 (`crates/lucene-codecs/src/compound_format/tests.rs#L411`) · M51912, M51913, M51914

<a id="pcodecs21-pc21_test_page"></a>
## Pc21 test page

Check large flat vector page alignment and ordinary 64-byte alignment.

Small vector checked by content, Java applies uniform 64-byte rule.

**Compared paths** · lucene-codecs/src/compound_format/tests.rs:489–517 ↔ Lucene90CompoundFormat.java:136

**Commits** · `6cf15f7a7`

- tests.rs L489 (`crates/lucene-codecs/src/compound_format/tests.rs#L489`) · M51915

<a id="pcodecs21-pc21_directory"></a>
## Pc21 directory

Parse IDs, offsets, lengths and footer into ordered Vec, cap initial reserve by remaining bytes /17 and scan for duplicates and ID lookup.

Java map avoids repeated linear scans.

**Compared paths** · lucene-codecs/src/compound_format.rs:73–120 ↔ Lucene90CompoundReader.java:117–157,175–176,220–229

**Commits** · `f6da40990`, `463052801`

- compound_format.rs L73 (`crates/lucene-codecs/src/compound_format.rs#L73`) · M51916, M51917, M51918

<a id="pcodecs21-pc21_extent"></a>
## Pc21 extent

Validate ID, version, checksum structure and expected size via saturated maximal end plus footer or header for empty.

Size check alone does not establish nonoverlap or authenticate member bytes.

**Compared paths** · lucene-codecs/src/compound_format.rs:129–165 ↔ Lucene90CompoundReader.java:81–106,255–257

**Commits** · `eb76a889c`

- compound_format.rs L129 (`crates/lucene-codecs/src/compound_format.rs#L129`) · M51919

<a id="pcodecs21-pc21_member"></a>
## Pc21 member

Resolve member and borrow bounded bytes, including names in missing member diagnostics.

Java opens contextual input slices.

**Compared paths** · lucene-codecs/src/compound_format.rs:178–192 ↔ Lucene90CompoundReader.java:173–215

**Commits** · `0402bbc5f`

- compound_format.rs L178 (`crates/lucene-codecs/src/compound_format.rs#L178`) · M51920

<a id="pcodecs21-pc21_pack"></a>
## Pc21 pack

Stable ascending size sort, verify magic, ID and CRC before copying aligned members, emit stripped names and both footers.

Java priority queue ties unspecified and streams while re-emitting framing.

**Compared paths** · lucene-codecs/src/compound_format.rs:228–265,324–347 ↔ Lucene90CompoundFormat.java:111–165 CodecUtil.java:274–310

**Commits** · `011a64cd2`

- compound_format.rs L228 (`crates/lucene-codecs/src/compound_format.rs#L228`) · M51921, M51923

<a id="pcodecs21-pc21_align"></a>
## Pc21 align

Align to 64, promote large recognized vector members to 4096, and keep paged Zstd at ordinary alignment when it fits remaining page.

Java uniform alignment. Page promotion adds up to 4032 isolated padding bytes.

**Compared paths** · lucene-codecs/src/compound_format.rs:291–317 ↔ Lucene90CompoundFormat.java:136

**Commits** · `6cf15f7a7`, `93dac5d43`, `8708ab6d1`

- compound_format.rs L291 (`crates/lucene-codecs/src/compound_format.rs#L291`) · M51922

<a id="pcodecs21-pc21_factors"></a>
## Pc21 factors

Label modes and select sanity factors 255 LZ4, 1032 DEFLATE, 1 dummy and 32768 Zstd.

Rust-specific checks, no equivalent Java mode contract.

**Compared paths** · lucene-codecs/src/compression.rs:63–87 ↔ CompressionMode.java:44–113

**Commits** · `fbe0f2264`, `b834cd0f7`

- compression.rs L63 (`crates/lucene-codecs/src/compression.rs#L63`) · M51924, M51925

<a id="pcodecs21-pc21_compress"></a>
## Pc21 compress

Fast LZ4 optionally uses HC during merges, FastDecompression uses high table, HighCompression resets raw deflate and prefixes length, Dummy copies and presets delegate.

Rust adds ten-block and single paged Zstd modes.

**Compared paths** · lucene-codecs/src/compression.rs:143–199,489–495 ↔ CompressionMode.java:153–185,267–298 DeflateWithPresetDictCompressionMode.java:204–226

**Commits** · `37f8609e2`, `fbe0f2264`, `b834cd0f7`

- compression.rs L143 (`crates/lucene-codecs/src/compression.rs#L143`) · M51926, M51936

<a id="pcodecs21-pc21_prepare"></a>
## Pc21 prepare

Prepare or clear dictionary at selected level, keep unchanged level and replace context dropping prepared dictionary on change.

Bundled OpenSearch Java reader only, no Lucene core writer equivalent.

**Compared paths** · lucene-codecs/src/compression.rs:207–236 ↔ ZstdPagedCompressionMode.java:30–37

**Commits** · `37f8609e2`

- compression.rs L207 (`crates/lucene-codecs/src/compression.rs#L207`) · M51927, M51928

<a id="pcodecs21-pc21_scratch"></a>
## Pc21 scratch

Take and grow TLS bytes, expose shared and mutable slices and on drop prefer larger nested buffer within 4 MiB capacity.

Thread retention differs from Java decoder instance scratch.

**Compared paths** · lucene-codecs/src/compression.rs:252–295 ↔ LZ4WithPresetDictCompressionMode.java:88–143 DeflateWithPresetDictCompressionMode.java:108–155

**Commits** · `56efe64f5`, `77f7a8545`

- compression.rs L252 (`crates/lucene-codecs/src/compression.rs#L252`) · M51929, M51930, M51931, M51932

<a id="pcodecs21-pc21_decompress"></a>
## Pc21 decompress

Plain LZ4 and DEFLATE decode fully into output then compact and truncate range preserving prefix, Dummy borrows requested subset and skips unit, other modes delegate.

Java LZ4 stops after requested end with possible overshoot. Rust zero original consumes no framing.

**Compared paths** · lucene-codecs/src/compression.rs:306–386 ↔ CompressionMode.java:127–140,203–244

**Commits** · `fbe0f2264`, `56efe64f5`

- compression.rs L306 (`crates/lucene-codecs/src/compression.rs#L306`) · M51933, M51934

<a id="pcodecs21-pc21_paged"></a>
## Pc21 paged

Return for zero original, borrow and advance frame by declared length, skip decode on empty request, else decode with optional dictionary and compact.

Bundled OpenSearch Java reader copies compressed bytes and exposes offset.

**Compared paths** · lucene-codecs/src/compression.rs:390–424 ↔ ZstdPagedCompressionMode.java:54–74

**Commits** · `37f8609e2`

- compression.rs L390 (`crates/lucene-codecs/src/compression.rs#L390`) · M51935

