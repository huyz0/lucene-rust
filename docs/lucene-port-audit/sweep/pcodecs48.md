# Direct postings traversal and FST term outputs

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs48-direct_term_seeks"></a>
## Direct term seeks

Byte seeks binary search the sorted offsets, committing a new ordinal only on equality. An ordinal seek positions directly in constant time.

Rust rejects negative and oversized ordinals explicitly. Java narrows to int and indexes the term offsets.

**Compared paths** · memory/direct.rs:734–801 vs DirectPostingsFormat.java:733–798

**Commits** · `47281911b`

- direct.rs L780 (`crates/lucene-codecs/src/memory/direct.rs#L780`) · M54021, M54022

<a id="pcodecs48-direct_term_access"></a>
## Direct term access

The ordinal selects a borrowed term slice and either packed low-frequency postings or per-document high-frequency arrays. Document frequency and total frequency are read from the selected representation.

Off-term Rust gives absent bytes or postings and zero counts. The positions boolean corresponds to the positions feature of Java flags.

**Compared paths** · memory/direct.rs:242–248,655–700,804–830 vs DirectPostingsFormat.java:807–937

**Commits** · `47281911b`

- direct.rs L804 (`crates/lucene-codecs/src/memory/direct.rs#L804`) · M54023, M54024, M54025, M54026, M54027

<a id="pcodecs48-direct_intersect_setup"></a>
## Direct intersect setup

A NORMAL compiled automaton supplies a byte runner, transition accessor and possible common suffix. Initialize the root change ordinal to the field size, transition counters to the initial cursor and term ordinal to minus one. Debug formatting prints cursor coordinates.

The shapes borrow the automaton. Byte lookup is unsigned, with Rust defaulting to zero outside the complete backing array.

**Compared paths** · memory/direct.rs:626–649,847–912 vs DirectPostingsFormat.java:945–982,1220

**Commits** · `47281911b`, `360f4e3ba`

- direct.rs L859 (`crates/lucene-codecs/src/memory/direct.rs#L859`) · M54028, M54029, M54030

<a id="pcodecs48-direct_intersect_resume"></a>
## Direct intersect resume

Advance transitions for consecutive start bytes. Follow prefix skips while available, scan the unindexed end of the run, then back up so the next call excludes the supplied start. The empty start skips an indexed empty term.

The intended start is accepted by the automaton. A dead transition on indexed descent is rejected explicitly in Rust. This does not validate every suffix of a start term.

**Compared paths** · memory/direct.rs:918–1029 vs DirectPostingsFormat.java:983–1138

**Commits** · `47281911b`

- direct.rs L918 (`crates/lucene-codecs/src/memory/direct.rs#L918`) · M54031, M54032

<a id="pcodecs48-direct_intersect_walk"></a>
## Direct intersect walk

Pushed transitions expire at the run boundary. Move to the next possible label by binary search followed by a rewind over equal labels. Apply skips on dead transitions and test the common suffix before running the unindexed tail. Accept the empty key separately.

Frames are reused up to the deepest prefix seen. Traversal depends on label skew, prefix skips and tail rejection, even with identical result counts.

**Compared paths** · memory/direct.rs:1034–1198 vs DirectPostingsFormat.java:1140–1433

**Commits** · `47281911b`, `360f4e3ba`

- direct.rs L1034 (`crates/lucene-codecs/src/memory/direct.rs#L1034`) · M54033, M54034

<a id="pcodecs48-direct_intersect_access"></a>
## Direct intersect access

Expose the current ordinal, bytes, term statistics and selected postings in constant time. The cursor is forward only and both implementations reject seeking to a ceiling.

Rust checks on_term before reading the term array. The raw ordinal remains a cursor coordinate even without an accepted term.

**Compared paths** · memory/direct.rs:1201–1244 vs DirectPostingsFormat.java:1435–1530

**Commits** · `47281911b`

- direct.rs L1201 (`crates/lucene-codecs/src/memory/direct.rs#L1201`) · M54035, M54036, M54037, M54038, M54039, M54040, M54041

<a id="pcodecs48-direct_postings_dispatch"></a>
## Direct postings dispatch

One enum switches among six postings layouts. It forwards document, frequency and cost operations and uses minus one or no payload for unavailable positional features. Low-frequency advances use next_doc repeatedly, high-frequency advances use the indexed arrays.

Metadata features are chosen at enumerator construction. Caller must advance to a valid document and occurrence before asking for their values.

**Compared paths** · memory/direct.rs:1247–1353 vs DirectPostingsFormat.java:836–936,1471–1515,1535–2277

**Commits** · `47281911b`

- direct.rs L1280 (`crates/lucene-codecs/src/memory/direct.rs#L1280`) · M54042, M54043, M54044, M54045, M54046, M54047, M54048, M54049, M54050

<a id="pcodecs48-direct_low_boundaries"></a>
## Direct low boundaries

Signed index conversion and slice lookup protect interleaved array accesses. Document IDs distinguish the initial position, an indexed entry and exhaustion.

An invalid raw integer read returns zero in Rust. Java uses array access after the documented cursor preconditions.

**Compared paths** · memory/direct.rs:1355–1380 vs DirectPostingsFormat.java:1548–1565,1620–1637,1704–1728

**Commits** · `47281911b`

- direct.rs L1356 (`crates/lucene-codecs/src/memory/direct.rs#L1356`) · M54051, M54052, M54053

<a id="pcodecs48-direct_low_docs"></a>
## Direct low docs

Document-only iteration starts one slot before the array, advances by one and reports frequency one. Interleaved document and frequency pairs use stride two and read the second slot. Both costs count document entries.

Each next call takes constant time. Advance through the dispatcher is linear in skipped documents.

**Compared paths** · memory/direct.rs:1382–1444 vs DirectPostingsFormat.java:1535–1675

**Commits** · `47281911b`

- direct.rs L1392 (`crates/lucene-codecs/src/memory/direct.rs#L1392`) · M54054, M54055, M54056, M54057, M54058, M54059, M54060, M54061, M54062, M54063

<a id="pcodecs48-direct_low_skip_positions"></a>
## Direct low skip positions

A positional field requested without positions skips the previous frequency times its occurrence width plus the two document slots. The cursor caches frequency and estimates work from half the stored integer count.

A document step does not read occurrence details. Cost depends on term frequency and stored features.

**Compared paths** · memory/direct.rs:1446–1488 vs DirectPostingsFormat.java:1678–1768

**Commits** · `47281911b`

- direct.rs L1459 (`crates/lucene-codecs/src/memory/direct.rs#L1459`) · M54064, M54065, M54066, M54067, M54068

<a id="pcodecs48-direct_low_position_stream"></a>
## Direct low position stream

Set a one-to-four integer occurrence stride from offsets and payloads. Move past outstanding positions by multiplication when no payloads exist or read outstanding length slots to adjust the payload pointer. Read document and frequency from the next two integers.

The payload cursor is sequential. The cost estimate uses half the integer count regardless of the number of positions left.

**Compared paths** · memory/direct.rs:1490–1582,1608–1610 vs DirectPostingsFormat.java:1770–1851,1897–1900

**Commits** · `47281911b`

- direct.rs L1513 (`crates/lucene-codecs/src/memory/direct.rs#L1513`) · M54069, M54070, M54071, M54072, M54073, M54076

<a id="pcodecs48-direct_low_occurrence"></a>
## Direct low occurrence

Consume a position and optional start, end and payload length. Record the prior payload pointer before advancing it and expose a borrowed slice for positive lengths.

Zero length maps to absent payload. Java asserts there is another position and callers should respect frequency.

**Compared paths** · memory/direct.rs:1584–1606 vs DirectPostingsFormat.java:1853–1895

**Commits** · `47281911b`

- direct.rs L1584 (`crates/lucene-codecs/src/memory/direct.rs#L1584`) · M54074, M54075

<a id="pcodecs48-direct_gallop"></a>
## Direct gallop

Starting at the next unread index, probe with initial step ten and successive doubled steps. Binary search the resulting bracket for the target or the insertion point, with logarithmic probes in the gap.

The document array must be sorted and limited to the field document count. Rust uses wide signed coordinates for the probes.

**Compared paths** · memory/direct.rs:1613–1648 vs DirectPostingsFormat.java:1978–2045,2183–2252

**Commits** · `47281911b`

- direct.rs L1617 (`crates/lucene-codecs/src/memory/direct.rs#L1617`) · M54077

<a id="pcodecs48-direct_high_docs"></a>
## Direct high docs

Step through a flat document array and use the parallel frequency array if present. Advance calls the shared gallop and returns the document at the insertion point or exhaustion. Cost is array length.

No payload or position state is needed. Exhausted cursors are outside the advance precondition.

**Compared paths** · memory/direct.rs:1650–1702 vs DirectPostingsFormat.java:1904–2051

**Commits** · `47281911b`

- direct.rs L1662 (`crates/lucene-codecs/src/memory/direct.rs#L1662`) · M54078, M54079, M54080, M54081, M54082, M54083

<a id="pcodecs48-direct_high_positions"></a>
## Direct high positions

Both sequential and galloping document moves reset the position pointer one stride before the first occurrence. Index the document row with stride one or three and access its payload row by dividing by that stride. The flat document count supplies cost.

Changing documents bypasses unread occurrences. Offsets are meaningful only after next_position and with the three-slot representation.

**Compared paths** · memory/direct.rs:1704–1799 vs DirectPostingsFormat.java:2075–2277

**Commits** · `47281911b`

- direct.rs L1721 (`crates/lucene-codecs/src/memory/direct.rs#L1721`) · M54084, M54085, M54086, M54087, M54088, M54089, M54090, M54091, M54092, M54093

<a id="pcodecs48-memory_fst_algebra"></a>
## Memory fst algebra

The sentinel has no bytes, zero document frequency and total minus one. Only identical entire term outputs share a prefix. Subtract cancels an identical output and add selects the nonempty or later substantive record.

Java uses sentinel identity for absent output. Rust uses structural equality assuming actual terms have positive document frequency. An owned clone includes the metadata bytes.

**Compared paths** · memory/fst_term_outputs.rs:10–80 vs FSTTermOutputs.java:37–64,128–186,273–275

**Commits** · `47281911b`

- fst_term_outputs.rs L33 (`crates/lucene-codecs/src/memory/fst_term_outputs.rs#L33`) · M54094, M54095, M54096, M54097, M54098

<a id="pcodecs48-memory_fst_wire"></a>
## Memory fst wire

Serialize flags plus an inline byte length below 32 or a following variable integer for longer metadata. For fields with frequencies the low statistics bit marks equality and an optional delta extends document frequency. Read the mirrored fields from the reverse input using unsigned shift.

DOCS mode omits total frequency. Empty metadata encodes as absent. The const parameter selects the matching field representation.

**Compared paths** · memory/fst_term_outputs.rs:82–144,163–172 vs FSTTermOutputs.java:112–114,188–250

**Commits** · `47281911b`

- fst_term_outputs.rs L86 (`crates/lucene-codecs/src/memory/fst_term_outputs.rs#L86`) · M54099, M54100

