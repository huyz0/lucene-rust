# UniformSplit dictionary browsing, field metadata and intersection

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs85-us_dict_write"></a>
## Us dict write

Serialize a compiled positive-integer FST into a temporary byte vector and append directly or pass to the dictionary encoder and prefix encoded bytes with a vLong length. Java streams unencoded FST bytes to the dictionary output.

Compressed paths in both ports can also need temporary storage.

**Compared paths** · uniformsplit/dictionary.rs:61–76 vs FSTDictionary.java:59–71

**Commits** · `154b220e1`, `1dbed7c72`

- dictionary.rs L61 (`crates/lucene-codecs/src/uniformsplit/dictionary.rs#L61`) · M56938

<a id="pcodecs85-us_dict_read"></a>
## Us dict read

Take the FST prefix directly or decode a length-bounded slice first. In both cases own the FST body in the returned dictionary. Java selects an off-heap store for eligible unencoded fields.

Requires the caller to locate the field in the dictionary file. Encoded streams require a matching decoder.

**Compared paths** · uniformsplit/dictionary.rs:84–95, fst_util.rs:216–223 vs FSTDictionary.java:78–102

**Commits** · `154b220e1`, `ab8b69af9`

- dictionary.rs L84 (`crates/lucene-codecs/src/uniformsplit/dictionary.rs#L84`) · M56939

<a id="pcodecs85-us_floor_browser"></a>
## Us floor browser

Borrow the immutable FST, construct a reusable BytesRefFstEnum and seek the greatest key at or below a term. Return its file pointer or minus one before the first key. Debug prints the cursor type.

Floor positioning chooses a candidate block. It does not establish that the requested term exists.

**Compared paths** · uniformsplit/dictionary.rs:98–131 vs FSTDictionary.java:105–122

**Commits** · `154b220e1`

- dictionary.rs L98 (`crates/lucene-codecs/src/uniformsplit/dictionary.rs#L98`) · M56940, M56941, M56942, M56943

<a id="pcodecs85-us_field_stats"></a>
## Us field stats

Classify frequency support, initialize counters and negative pointer sentinels, add positive total frequencies only and advance document-frequency sums and term count with Java-style wrapping. Rust accepts a distinct document count from its input.

The Java writer tracks docsSeen over the posting stream. The supplied Rust count is a caller responsibility.

**Compared paths** · uniformsplit/field_metadata.rs:10–63 vs FieldMetadata.java:61–105,138–140

**Commits** · `154b220e1`

- field_metadata.rs L10 (`crates/lucene-codecs/src/uniformsplit/field_metadata.rs#L10`) · M56944, M56945, M56946

<a id="pcodecs85-us_field_access"></a>
## Us field access

Return constant-time references or scalars for the field, term and document statistics, dictionary and boundary-block addresses and final term. The last term is borrowed.

The docCount accessor reads a stored value. Java also has a separate mutable writer case using cardinality.

**Compared paths** · uniformsplit/field_metadata.rs:65–108 vs FieldMetadata.java:122–188

**Commits** · `154b220e1`

- field_metadata.rs L66 (`crates/lucene-codecs/src/uniformsplit/field_metadata.rs#L66`) · M56947, M56948, M56949, M56950, M56951, M56952, M56953, M56954, M56955

<a id="pcodecs85-us_field_serialization"></a>
## Us field serialization

Serialize field number, statistics with a conditional total-minus-doc frequency, three pointers and length-prefixed final key. Resolve the field number on read, reconstruct totals, check term count and document bounds, then copy the bounded final key.

Checks on pointer regions are performed by consumers. The Rust read path clones FieldInfo.

**Compared paths** · uniformsplit/field_metadata.rs:110–194 vs FieldMetadata.java:196–312

**Commits** · `154b220e1`, `ebc1194db`

- field_metadata.rs L111 (`crates/lucene-codecs/src/uniformsplit/field_metadata.rs#L111`) · M56956, M56957

<a id="pcodecs85-us_intersect_setup"></a>
## Us intersect setup

Acquire byte and transition views and retain an optional starting key. Infinite languages use only the common suffix length. Finite languages follow single-label transitions until branching or acceptance, accounting for overlap at a final state. Debug prints reader and block order.

Requires a NORMAL compiled automaton with correct finiteness information.

**Compared paths** · uniformsplit/intersect.rs:50–100,324–355 vs IntersectBlockReader.java:103–163

**Commits** · `154b220e1`, `360f4e3ba`

- intersect.rs L51 (`crates/lucene-codecs/src/uniformsplit/intersect.rs#L51`) · M56958, M56959, M56970

<a id="pcodecs85-us_intersect_entry"></a>
## Us intersect entry

Compute a seek target after the optional starting key, floor-seek its block or choose the first block before all keys, check the final term and initialize state storage. Iterate matching lines and block changes until a hit or end.

An input start term is exclusive. The first call may provision a dictionary browser.

**Compared paths** · uniformsplit/intersect.rs:102–151 vs IntersectBlockReader.java:165–197

**Commits** · `154b220e1`

- intersect.rs L107 (`crates/lucene-codecs/src/uniformsplit/intersect.rs#L107`) · M56960, M56961

<a id="pcodecs85-us_intersect_scanning"></a>
## Us intersect scanning

Reuse matching prefix states across delta-encoded terms, apply minimum length and common suffix filters, and run the automaton from the retained state. After four failures with enough lines left, compare a calculated target against one lookahead line to choose a seek or continued scan. Reset counters on block movement.

The seek path refuses a pointer before the current block. A target may remain within the same block. Infinite linear ranges disable the jump heuristic.

**Compared paths** · uniformsplit/intersect.rs:153–275 vs IntersectBlockReader.java:205–344

**Commits** · `154b220e1`

- intersect.rs L158 (`crates/lucene-codecs/src/uniformsplit/intersect.rs#L158`) · M56962, M56963

<a id="pcodecs85-us_intersect_results"></a>
## Us intersect results

Delegate key and metadata access and postings reads to the positioned block reader. Reject caller-driven ceiling seeks on the intersection. The Rust postings result owns arrays while Java returns a postings enum.

Metadata requires a matching line. This direct interface is separate from converted BlockTree dictionaries.

**Compared paths** · uniformsplit/intersect.rs:277–321 vs BlockReader.java:510–540, IntersectBlockReader.java:346–364

**Commits** · `154b220e1`

- intersect.rs L278 (`crates/lucene-codecs/src/uniformsplit/intersect.rs#L278`) · M56964, M56965, M56966, M56967, M56968, M56969

<a id="pcodecs85-us_intersect_cycles"></a>
## Us intersect cycles

Convert state IDs to indexes, allocate a generation array only for infinite languages, grow it for newly discovered states and compare current generation on lookup. Check the exclusive upper bound to decide when to stay linear.

The state index helper expects nonnegative IDs for successful transitions.

**Compared paths** · uniformsplit/intersect.rs:380–431 vs IntersectBlockReader.java:370–408

**Commits** · `154b220e1`, `360f4e3ba`

- intersect.rs L381 (`crates/lucene-codecs/src/uniformsplit/intersect.rs#L381`) · M56971, M56972, M56973, M56974, M56975

<a id="pcodecs85-us_intersect_seek_keys"></a>
## Us intersect seek keys

Start at empty if accepted or copy the current term and produce its successor. Replay bytes up to a loop position to locate the upper transition label and bound the linear interval. Leave 255 unchanged at the alphabet edge.

The returned key is owned by Rust. Java returns the builder's current view.

**Compared paths** · uniformsplit/intersect.rs:433–482 vs IntersectBlockReader.java:410–469

**Commits** · `154b220e1`

- intersect.rs L434 (`crates/lucene-codecs/src/uniformsplit/intersect.rs#L434`) · M56976, M56977

<a id="pcodecs85-us_intersect_successor"></a>
## Us intersect successor

Save successive states while stepping the key, increment the first rejecting byte where possible and descend by the smallest accepted labels until acceptance or a cycle. On a dead end increment the rightmost non-255 byte and truncate. Infinite backtracking restarts at zero and clears visited stamps on generation wrap.

Successor construction assumes a runnable without transitions to dead states. It may emit a useful prefix rather than a complete accepted term.

**Compared paths** · uniformsplit/intersect.rs:484–589 vs IntersectBlockReader.java:471–619

**Commits** · `154b220e1`, `360f4e3ba`

- intersect.rs L485 (`crates/lucene-codecs/src/uniformsplit/intersect.rs#L485`) · M56978, M56979, M56980

<a id="pcodecs85-us_codec_contract"></a>
## Us codec contract

Expose shared encoder and decoder contracts over complete buffers, with dictionary and field metadata hooks falling back to the ordinary encoder. Java supplies an input and length, and writes encoded output by callback.

These declarations describe a plug-in interface. Actual compression, allocation and failure semantics depend on the supplied implementation.

**Compared paths** · uniformsplit/mod.rs:169–204 vs BlockEncoder.java:32–52, BlockDecoder.java:34–47, UniformSplitTermsWriter.java:303–308

**Commits** · `154b220e1`, `ac04e49f8`

- mod.rs L176 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L176`) · M56982, M56983, M56984, M56985

<a id="pcodecs85-us_format_config"></a>
## Us format config

Default to a 32-line target with delta 3. Validate signs, require delta below target, cap the widened sum at 1000 and require an encoder and decoder together. Accessors and Debug expose block geometry and placement preference.

The heap flag is informational here. Some combinations that pass validation may still fail during the final split.

**Compared paths** · uniformsplit/mod.rs:206–329 vs UniformSplitPostingsFormat.java:58–112,164–174, UniformSplitTermsWriter.java:241–263

**Commits** · `154b220e1`

- mod.rs L211 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L211`) · M56986, M56987, M56988, M56989, M56990, M56991, M56992

<a id="pcodecs85-us_format_io"></a>
## Us format io

Select postings options for the entire segment, construct the dictionary writer, deliver validated field states to the block writer and return postings and dictionary files. Opening passes the supplied block bytes and shared decoder to the terms reader.

Rust file APIs operate on complete in-memory byte representations. Opening requires a matching read state.

**Compared paths** · uniformsplit/mod.rs:331–377 vs UniformSplitPostingsFormat.java:114–162, UniformSplitTermsWriter.java:265–281

**Commits** · `154b220e1`

- mod.rs L336 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L336`) · M56993, M56994

<a id="pcodecs85-us_format_guards"></a>
## Us format guards

Wrap local format errors as store corruption, convert signed lengths to addressable sizes and take checked slices, advancing the offset only on success.

Checks establish local bounds. Payload meaning is determined by the caller.

**Compared paths** · uniformsplit/mod.rs:165–167,380–394 vs UniformSplitTermsReader.java:220–249, FSTDictionary.java:78–86

**Commits** · `154b220e1`

- mod.rs L165 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L165`) · M56981, M56995, M56996

<a id="pcodecs85-us_registered_write"></a>
## Us registered write

Expose the registered name and ordered .ustd and .ustb extensions. Delegate erased inputs to the format's writer, which derives postings options from segment state, and return dictionary files in registry order.

Java exposes the format through its fields consumer. Both rely on segment-wide field information.

**Compared paths** · uniformsplit/mod.rs:419–440 vs UniformSplitPostingsFormat.java:40–50,114–129

**Commits** · `359f5273c`

- mod.rs L420 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L420`) · M56997, M56998, M56999

<a id="pcodecs85-us_registered_read"></a>
## Us registered read

Require exactly two dictionary file slices. Open an owned block file, iterate names, copy every term and its posting state into dictionary fields and return them to the common conversion path.

Opening this adapter enumerates the whole vocabulary. Direct UniformSplitTermsReader does not perform that conversion.

**Compared paths** · uniformsplit/mod.rs:442–481 vs UniformSplitPostingsFormat.java:131–144, UniformSplitTerms.java:68–85

**Commits** · `359f5273c`

- mod.rs L442 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L442`) · M57000

<a id="pcodecs85-us_error_adapters"></a>
## Us error adapters

Preserve native store errors and matching reader or writer errors. Convert the remaining variants to a dictionary message and include the format name for reader errors.

This mapping bridges Rust error domains. Java propagates I/O errors from its codec factories.

**Compared paths** · uniformsplit/mod.rs:484–503 vs UniformSplitPostingsFormat.java:114–145

**Commits** · `359f5273c`

- mod.rs L485 (`crates/lucene-codecs/src/uniformsplit/mod.rs#L485`) · M57001, M57002

<a id="pcodecs85-us_reader_identity"></a>
## Us reader identity

Lookup terms in an ordered name map, iterate its keys and borrow field metadata and FieldInfo. Return stored version and field count. Debug for the reader collects names while field Debug reports name and term count.

Java uses a hash map with a separate sorted name list. Enumeration order follows the respective string comparison rules.

**Compared paths** · uniformsplit/reader.rs:35–68,134–152,311–320 vs UniformSplitTermsReader.java:151–167,284–297, UniformSplitTerms.java:55–65

**Commits** · `154b220e1`

- reader.rs L36 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L36`) · M57003, M57004, M57007, M57008, M57009, M57010, M57016, M57017

<a id="pcodecs85-us_reader_directory"></a>
## Us reader directory

Open files, validate each dictionary pointer against the checked body, load its FST and insert a field sharing the block bytes and decoder. Duplicate names replace previous entries as in Java.

Rust materializes every dictionary on open. Java constructs suppliers and opens the actual FST on first use.

**Compared paths** · uniformsplit/reader.rs:85–132,175–193 vs UniformSplitTermsReader.java:177–207, FSTDictionary.java:142–166

**Commits** · `154b220e1`

- reader.rs L98 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L98`) · M57006, M57013

<a id="pcodecs85-us_reader_integrity"></a>
## Us reader integrity

Compute the block footer offset by checked subtraction and verify the checksum over the full file. Dictionary checksum was verified at open.

This direct integrity method covers the dictionary pair. Java also calls the postings reader. Rust postings checks are separate.

**Compared paths** · uniformsplit/reader.rs:154–173 vs UniformSplitTermsReader.java:275–282

**Commits** · `154b220e1`

- reader.rs L160 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L160`) · M57011, M57012

<a id="pcodecs85-us_reader_headers"></a>
## Us reader headers

Check matching versions, segment identity, suffix, dictionary checksum, postings header and block size, retrieve the block file checksum and locate metadata by the trailing fixed-width pointer. Decode metadata via the supplied decoder only from version one onward.

Retrieving the block checksum is separate from verifying it. The helper is also used by the shared-terms variant.

**Compared paths** · uniformsplit/reader.rs:70–83,207–283 vs UniformSplitTermsReader.java:112–150,214–249,299–303

**Commits** · `154b220e1`, `bff714c77`

- reader.rs L72 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L72`) · M57005, M57014

<a id="pcodecs85-us_reader_field_loop"></a>
## Us reader field loop

Preallocate at most one record slot per remaining input byte and deserialize the advertised number of fields with the segment's descriptors and maximum document count.

The capacity cap bounds only the initial reservation. Field-specific validation occurs in the metadata serializer.

**Compared paths** · uniformsplit/reader.rs:286–309 vs UniformSplitTermsReader.java:251–263

**Commits** · `154b220e1`

- reader.rs L288 (`crates/lucene-codecs/src/uniformsplit/reader.rs#L288`) · M57015

