# FST term dictionaries and memory codec adapters

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs49-pc49_skip_output"></a>
## Pc49 skip output

Read flags and inline byte length or extended vint, skip the indicated bytes, then consume enabled statistics with a possible total-frequency delta selected by the low bit.

Negative extended lengths return an error. An unchecked skip can defer truncation detection to a later read.

**Compared paths** · memory/fst_term_outputs.rs:146–172 ↔ FSTTermOutputs.java:252–270

**Commits** · `47281911b`, `ad013329d`

- fst_term_outputs.rs L146 (`crates/lucene-codecs/src/memory/fst_term_outputs.rs#L146`) · M54101, M54102

<a id="pcodecs49-pc49_writer_header"></a>
## Pc49 writer header

Create the terms and nested postings headers under one segment ID and suffix, start an empty field list and expose current byte and field counts through Debug.

Rust uses an in-memory output vector.

**Compared paths** · memory/fst_terms.rs:55–83 ↔ FSTTermsWriter.java:121–148

**Commits** · `47281911b`

- fst_terms.rs L55 (`crates/lucene-codecs/src/memory/fst_terms.rs#L55`) · M54103, M54104

<a id="pcodecs49-pc49_write_field"></a>
## Pc49 write field

Select DOCS or frequency-aware outputs, feed sorted BYTE1 terms and absolute postings metadata into the compiler, omit empty fields and sum posting statistics with wrapping additions.

Field term states and distinct document count come from the outer writer. Java counts during iteration.

**Compared paths** · memory/fst_terms.rs:91–117,142–161 ↔ FSTTermsWriter.java:155–185,245–285

**Commits** · `47281911b`

- fst_terms.rs L91 (`crates/lucene-codecs/src/memory/fst_terms.rs#L91`) · M54105, M54107

<a id="pcodecs49-pc49_write_summary"></a>
## Pc49 write summary

Encode field count, numbers, term and frequency totals and document counts. Append each saved FST, directory pointer and footer. DOCS stores a single frequency sum.

Finishes fields in caller order.

**Compared paths** · memory/fst_terms.rs:120–138 ↔ FSTTermsWriter.java:189–218

**Commits** · `47281911b`

- fst_terms.rs L120 (`crates/lucene-codecs/src/memory/fst_terms.rs#L120`) · M54106

<a id="pcodecs49-pc49_open"></a>
## Pc49 open

Validate identity, checksum, nested postings header and block size, seek through the trailer, resolve field numbers and load a typed FST per field. Derive both DOCS sums from one value and reject unknown or duplicate fields.

Consumes the terms dictionary independently of postings data. FST byte ownership differs from the Java off-heap implementation.

**Compared paths** · memory/fst_terms.rs:189–273 ↔ FSTTermsReader.java:71–124,186–204, Lucene104PostingsReader.java:176–192

**Commits** · `47281911b`, `ab8b69af9`

- fst_terms.rs L189 (`crates/lucene-codecs/src/memory/fst_terms.rs#L189`) · M54108

<a id="pcodecs49-pc49_field_map"></a>
## Pc49 field map

Look up one field by name, enumerate ordered keys, return count or display the count and delegate name.

Ordering follows each language's ordered string map.

**Compared paths** · memory/fst_terms.rs:276–299 ↔ FSTTermsReader.java:152–166,782–790

**Commits** · `47281911b`

- fst_terms.rs L276 (`crates/lucene-codecs/src/memory/fst_terms.rs#L276`) · M54109, M54110, M54111, M54112

<a id="pcodecs49-pc49_summary_checks"></a>
## Pc49 summary checks

Check document count in segment bounds and require total term frequency at least sum doc frequency at least document count.

Checks the summary against these inequalities without walking every term.

**Compared paths** · memory/fst_terms.rs:303–323 ↔ FSTTermsReader.java:126–150

**Commits** · `47281911b`

- fst_terms.rs L303 (`crates/lucene-codecs/src/memory/fst_terms.rs#L303`) · M54113

<a id="pcodecs49-pc49_field_stats"></a>
## Pc49 field stats

Return cached field information, term count, frequencies and document count. Display names distinguish terms, postings and positions.

These accessors read stored summary values.

**Compared paths** · memory/fst_terms.rs:338–371 ↔ FSTTermsReader.java:179–215,241–259

**Commits** · `47281911b`

- fst_terms.rs L338 (`crates/lucene-codecs/src/memory/fst_terms.rs#L338`) · M54114, M54115, M54116, M54117, M54118, M54119

<a id="pcodecs49-pc49_field_options"></a>
## Pc49 field options

Read frequency, position and offset capabilities by index options and payload availability by the field flag.

Constant work per call.

**Compared paths** · memory/fst_terms.rs:374–394 ↔ FSTTermsReader.java:219–239

**Commits** · `47281911b`

- fst_terms.rs L374 (`crates/lucene-codecs/src/memory/fst_terms.rs#L374`) · M54120, M54121, M54122, M54123

<a id="pcodecs49-pc49_cursor_selection"></a>
## Pc49 cursor selection

Select the typed byte enumerator matching the stored frequencies. Intersections require a NORMAL automaton and a byte runnable, with an optional exclusive start term.

Java Terms.intersect requires an accepted start. Simplified automata use other dispatch.

**Compared paths** · memory/fst_terms.rs:397–437 ↔ FSTTermsReader.java:261–272,344–350

**Commits** · `47281911b`, `360f4e3ba`

- fst_terms.rs L397 (`crates/lucene-codecs/src/memory/fst_terms.rs#L397`) · M54124, M54125

<a id="pcodecs49-pc49_absolute_metadata"></a>
## Pc49 absolute metadata

Decode the current FST output from a fresh absolute postings state using field options and aggregate frequencies. Substitute document frequency when total frequency is absent.

Metadata decode receives the wire statistics and public frequency access applies the DOCS convention.

**Compared paths** · memory/fst_terms.rs:444–456,487–493 ↔ FSTTermsReader.java:304–307,357–367, Lucene104PostingsReader.java:215–254

**Commits** · `47281911b`

- fst_terms.rs L444 (`crates/lucene-codecs/src/memory/fst_terms.rs#L444`) · M54126, M54128

<a id="pcodecs49-pc49_postings"></a>
## Pc49 postings

Both enumerators delegate to the same field decoder. Construct a singleton from metadata or read the group's postings using the caller's flags.

The public result owns document and frequency arrays.

**Compared paths** · memory/fst_terms.rs:464–482,604–606,1046–1048 ↔ FSTTermsReader.java:309–313, Lucene104PostingsReader.java:256–265

**Commits** · `47281911b`

- fst_terms.rs L464 (`crates/lucene-codecs/src/memory/fst_terms.rs#L464`) · M54127, M54138, M54165

<a id="pcodecs49-pc49_enumeration"></a>
## Pc49 enumeration

Advance the typed FST and update current bytes and term output together on success. Clear the optional term when no pair is returned.

Statistics are meaningful only on a positioned cursor.

**Compared paths** · memory/fst_terms.rs:514–540 ↔ FSTTermsReader.java:369–392

**Commits** · `47281911b`

- fst_terms.rs L514 (`crates/lucene-codecs/src/memory/fst_terms.rs#L514`) · M54129, M54130

<a id="pcodecs49-pc49_segment_seek"></a>
## Pc49 segment seek

Dispatch exact and ceiling seeks to the FST, distinguish found, larger and exhausted by the resulting bytes, and reject ordinals.

No deferred seek from a saved state in this Rust interface.

**Compared paths** · memory/fst_terms.rs:546–570,612–614 ↔ FSTTermsReader.java:321–329,394–408

**Commits** · `47281911b`

- fst_terms.rs L546 (`crates/lucene-codecs/src/memory/fst_terms.rs#L546`) · M54131, M54132, M54139

<a id="pcodecs49-pc49_segment_state"></a>
## Pc49 segment state

Expose optional current term, raw output, document and total frequencies and an absolute metadata decoder for the positioned term.

Raw term data and decoded postings metadata are separate accessors.

**Compared paths** · memory/fst_terms.rs:573–598 ↔ FSTTermsReader.java:293–307,352–367

**Commits** · `47281911b`

- fst_terms.rs L573 (`crates/lucene-codecs/src/memory/fst_terms.rs#L573`) · M54133, M54134, M54135, M54136, M54137

<a id="pcodecs49-pc49_intersect_start"></a>
## Pc49 intersect start

Create virtual and root frames and seed the automaton at zero. Accept an empty key when eligible or seek from an exclusive start and defer the next accepted term. Propagate dead states explicitly.

Debug output reports current term and level.

**Compared paths** · memory/fst_terms.rs:640–699 ↔ FSTTermsReader.java:449–500,621–634

**Commits** · `47281911b`, `360f4e3ba`

- fst_terms.rs L640 (`crates/lucene-codecs/src/memory/fst_terms.rs#L640`) · M54140, M54141, M54142

<a id="pcodecs49-pc49_intersect_outputs"></a>
## Pc49 intersect outputs

Accumulate unprocessed arc outputs from the last shared level down to the current frame, then combine the final output if present.

Work follows newly accumulated depth and output copy costs.

**Compared paths** · memory/fst_terms.rs:704–722 ↔ FSTTermsReader.java:519–536

**Commits** · `47281911b`

- fst_terms.rs L704 (`crates/lucene-codecs/src/memory/fst_terms.rs#L704`) · M54143

<a id="pcodecs49-pc49_intersect_seek"></a>
## Pc49 intersect seek

Follow target labels or ceiling siblings, descend a larger prefix and pop to a viable ancestor on failure. Clear the cached decode and compare constructed bytes to derive the public result.

The Java intersection contract permits iteration only. Rust exposes explicit seek methods.

**Compared paths** · memory/fst_terms.rs:724–732,773–816,996–1007 ↔ FSTTermsReader.java:538–548,586–619, Terms.java:51–64

**Commits** · `47281911b`

- fst_terms.rs L724 (`crates/lucene-codecs/src/memory/fst_terms.rs#L724`) · M54144, M54146, M54158, M54159

<a id="pcodecs49-pc49_intersect_walk"></a>
## Pc49 intersect walk

Serve an eligible pending start once. Otherwise traverse children and siblings depth first, pop exhausted frames and accumulate metadata on selected terms.

Work follows arcs examined before the next accepted term.

**Compared paths** · memory/fst_terms.rs:736–768,986–990 ↔ FSTTermsReader.java:550–584

**Commits** · `47281911b`

- fst_terms.rs L736 (`crates/lucene-codecs/src/memory/fst_terms.rs#L736`) · M54145, M54157

<a id="pcodecs49-pc49_intersect_arcs"></a>
## Pc49 intersect arcs

Read a first child, subsequent sibling or least arc at or above a target label. Advance the automaton, skip dead transitions and capture the chosen arc output.

A run of dead siblings can require sequential checks.

**Compared paths** · memory/fst_terms.rs:821–892 ↔ FSTTermsReader.java:636–688

**Commits** · `47281911b`

- fst_terms.rs L821 (`crates/lucene-codecs/src/memory/fst_terms.rs#L821`) · M54147, M54148, M54149

<a id="pcodecs49-pc49_intersect_guards"></a>
## Pc49 intersect guards

Acceptance requires a live accepting automaton state and final FST arc. Extension requires outgoing arcs and a live state. Sibling movement checks the last-arc flag.

Tests operate on existing frames.

**Compared paths** · memory/fst_terms.rs:895–914 ↔ FSTTermsReader.java:690–704

**Commits** · `47281911b`

- fst_terms.rs L895 (`crates/lucene-codecs/src/memory/fst_terms.rs#L895`) · M54150, M54151, M54152, M54153

<a id="pcodecs49-pc49_intersect_stack"></a>
## Pc49 intersect stack

Append a byte on descent after the root, shorten or clear term on ascent, cap accumulated metadata at the retained level and grow reusable frames as needed.

Stack space follows maximum visited depth. Rust initializes a new slot from a frame clone.

**Compared paths** · memory/fst_terms.rs:919–950 ↔ FSTTermsReader.java:706–752

**Commits** · `47281911b`

- fst_terms.rs L919 (`crates/lucene-codecs/src/memory/fst_terms.rs#L919`) · M54154, M54155, M54156

<a id="pcodecs49-pc49_intersect_state"></a>
## Pc49 intersect state

Expose current bytes and accumulated statistics, decoding absolute metadata once for repeated term_metadata calls until cursor movement.

The independent postings method delegates through the field.

**Compared paths** · memory/fst_terms.rs:1010–1040 ↔ FSTTermsReader.java:299–307,502–536

**Commits** · `47281911b`

- fst_terms.rs L1010 (`crates/lucene-codecs/src/memory/fst_terms.rs#L1010`) · M54160, M54161, M54162, M54163, M54164

<a id="pcodecs49-pc49_format"></a>
## Pc49 format

Use FST50 as the format identifier and wrap corruption as a store error. Build postings with a per-field dictionary callback, finish the terms bytes and reopen the latter through the FST reader.

Java manages readers and files together. This entry accepts and returns buffers.

**Compared paths** · memory/mod.rs:110–112,133–171 ↔ FSTPostingsFormat.java:32–71

**Commits** · `47281911b`

- mod.rs L110 (`crates/lucene-codecs/src/memory/mod.rs#L110`) · M54166, M54167, M54168, M54169

<a id="pcodecs49-pc49_dictionary_fields"></a>
## Pc49 dictionary fields

Enumerate each field, capture its flags and document count and collect owned keys, statistics and decoded absolute metadata for conversion to a common dictionary.

The adapter consumes the complete vocabulary before returning.

**Compared paths** · memory/mod.rs:180–207 ↔ FSTTermsReader.java:152–165,261–264,293–297,383–392

**Commits** · `359f5273c`

- mod.rs L180 (`crates/lucene-codecs/src/memory/mod.rs#L180`) · M54170

<a id="pcodecs49-pc49_registry"></a>
## Pc49 registry

Advertise FST50 and the tfp extension. Pass erased inputs through the public writer, preserve posting and store errors and translate remaining failures to dictionary errors.

A single dictionary file accompanies the postings.

**Compared paths** · memory/mod.rs:215–236 ↔ FSTPostingsFormat.java:32–55, FSTTermsWriter.java:109–113

**Commits** · `359f5273c`

- mod.rs L215 (`crates/lucene-codecs/src/memory/mod.rs#L215`) · M54171, M54172, M54173

<a id="pcodecs49-pc49_adapter_read"></a>
## Pc49 adapter read

Require one dictionary file, open and enumerate it, preserve known error classes and identify other failures by format.

The subsequent conversion is specific to the Rust reader architecture.

**Compared paths** · memory/mod.rs:238–260 ↔ FSTPostingsFormat.java:58–71, FSTTermsReader.java:71–119

**Commits** · `359f5273c`

- mod.rs L238 (`crates/lucene-codecs/src/memory/mod.rs#L238`) · M54174

<a id="pcodecs49-pc49_adapter_errors"></a>
## Pc49 adapter errors

Check missing and truncated dictionary handling, update a checksum after altering block size to reach the format error, and check unsorted writer input returns a postings error.

Tests error translation and the configured block size.

**Compared paths** · memory/tests/dictionary_adapter.rs:8–51 ↔ FSTTermsReader.java:85–96, Lucene104PostingsReader.java:176–192

**Commits** · `8d85cb797`

- dictionary_adapter.rs L8 (`crates/lucene-codecs/src/memory/tests/dictionary_adapter.rs#L8`) · M54175

<a id="pcodecs49-pc49_absolute_error"></a>
## Pc49 absolute error

Synthesize a single-key DOCS dictionary with an invalid singleton delta as absolute metadata. The adapter assertion expects a specific postings error after dictionary enumeration.

Deliberately malformed metadata. The check concerns Rust error propagation.

**Compared paths** · memory/tests/dictionary_adapter.rs:54–102 ↔ FSTTermsReader.java:357–367, Lucene104PostingsReader.java:215–244

**Commits** · `8d85cb797`

- dictionary_adapter.rs L54 (`crates/lucene-codecs/src/memory/tests/dictionary_adapter.rs#L54`) · M54176

<a id="pcodecs49-pc49_model_freqs"></a>
## Pc49 model freqs

The deterministic model assigns frequency one for DOCS and occurrence count otherwise, then sums over posting documents.

Fixture expectation helpers only.

**Compared paths** · memory/tests.rs:54–66 ↔ FSTTermsReader.java:299–307, TestFSTPostingsFormat.java:23–29

**Commits** · `47281911b`

- tests.rs L54 (`crates/lucene-codecs/src/memory/tests.rs#L54`) · M54177, M54178

<a id="pcodecs49-pc49_model_data"></a>
## Pc49 model data

Build sorted distinct keys with nested prefixes, dense labels, sparse bytes and optional empty key. Vary posting strides, occurrences, offsets and payloads over 300 document IDs.

Deterministic inputs for Rust tests. Java uses inherited postings tests.

**Compared paths** · memory/tests.rs:72–113 ↔ TestFSTPostingsFormat.java:23–29, FSTTermsWriter.java:170–184

**Commits** · `47281911b`

- tests.rs L72 (`crates/lucene-codecs/src/memory/tests.rs#L72`) · M54179, M54180

