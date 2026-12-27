# Ordinal navigation, writing and Bloom sizing

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs17-ords-push"></a>
## Ords push

Accumulate final output and decode pointer flags, starting ordinal and optional floor data. Matching loaded pointer rewinds when prefix exceeds reuse threshold, otherwise initializes ordinal and cursors.

Threshold compares prefix length with saved direction marker as in Java.

**Compared paths** · OrdsSegmentTermsEnum.java:151–210 and lucene-codecs/src/blocktreeords/segment_enum.rs:664–707

**Commits** · `7728f15c3`

- segment_enum.rs L664 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L664`) · M51537, M51538, M51539

<a id="pcodecs17-ords-scan"></a>
## Ords scan

Load and advance through active or static frame. Leaf delegates straight scan. For a ceiling child, push its pointer with prior ordinal and descend leftmost until term.

State and term buffers split for borrowing.

**Compared paths** · OrdsSegmentTermsEnum.java:680–706 OrdsSegmentTermsEnumFrame.java:585–595,690–772 and lucene-codecs/src/blocktreeords/segment_enum.rs:710–772

**Commits** · `7728f15c3`

- segment_enum.rs L710 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L710`) · M51540, M51541, M51542

<a id="pcodecs17-ords-prefix"></a>
## Ords prefix

Rebuild output through common cached arcs counting finals. Reuse earlier frame on forward seek, rewind for reverse, fast return for equal existing term, otherwise start root.

Byte comparisons include remaining suffix. Arc lookup gets a reader over the index.

**Compared paths** · OrdsSegmentTermsEnum.java:256–390,530–664 and lucene-codecs/src/blocktreeords/segment_enum.rs:776–855

**Commits** · `7728f15c3`

- segment_enum.rs L776 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L776`) · M51543, M51544

<a id="pcodecs17-ords-exact"></a>
## Ords exact

Accumulate output while descending and push final arcs. On missing arc or end select floor and avoid loading if no terms. Otherwise exact scan.

Failed no-term path records prefix and clears existence.

**Compared paths** · OrdsSegmentTermsEnum.java:391–500 and lucene-codecs/src/blocktreeords/segment_enum.rs:863–906

**Commits** · `7728f15c3`

- segment_enum.rs L863 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L863`) · M51545, M51546

<a id="pcodecs17-ords-ceil"></a>
## Ords ceil

Walk final outputs, choose floor, load and scan even when only subblocks. End copies target and calls next to distinguish successor from exhaustion.

Greater child handled by scan descent.

**Compared paths** · OrdsSegmentTermsEnum.java:664–768 and lucene-codecs/src/blocktreeords/segment_enum.rs:914–955

**Commits** · `7728f15c3`

- segment_enum.rs L914 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L914`) · M51547, M51548

<a id="pcodecs17-ords-next"></a>
## Ords next

Initialize root, advance floor or pop and realign parent to child, descend with ordinal before child count. Return borrowed term and one less than next ordinal.

Reposition after ordinal seek copies target. Fresh saved state is a separate case.

**Compared paths** · OrdsSegmentTermsEnum.java:904–1012 and lucene-codecs/src/blocktreeords/segment_enum.rs:963–1027

**Commits** · `7728f15c3`

- segment_enum.rs L963 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L963`) · M51549, M51550, M51551

<a id="pcodecs17-ords-stats"></a>
## Ords stats

Decode to current frame ordinal on demand and project df, total, metadata or owned postings.

Java postings returns a reusable cursor. Rust delegates materialization to field.

**Compared paths** · OrdsSegmentTermsEnum.java:1014–1042 and lucene-codecs/src/blocktreeords/segment_enum.rs:1033–1068

**Commits** · `7728f15c3`

- segment_enum.rs L1033 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L1033`) · M51552, M51553, M51554, M51555, M51556

<a id="pcodecs17-ords-saved"></a>
## Ords saved

Snapshot includes ordinal. Restore supplied metadata in static frame, set term ordinal one beyond saved and reset valid prefix.

Caller supplies compatible state. Fresh iterator next can replace restored position in both ports.

**Compared paths** · OrdsSegmentTermsEnum.java:1058–1089 and lucene-codecs/src/blocktreeords/segment_enum.rs:1074–1094

**Commits** · `7728f15c3`

- segment_enum.rs L1074 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L1074`) · M51557, M51558

<a id="pcodecs17-ords-reverse"></a>
## Ords reverse

Check ordinal range, locate containing prefix, rewind if past target, choose floor by ordinal and advance until target consumed. Clear indexed position for later lexical seek.

Rust verifies landing ordinal and existence.

**Compared paths** · OrdsSegmentTermsEnum.java:1094–1138 and lucene-codecs/src/blocktreeords/segment_enum.rs:1103–1136

**Commits** · `7728f15c3`

- segment_enum.rs L1103 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L1103`) · M51559

<a id="pcodecs17-ords-range"></a>
## Ords range

Keep deepest matching final range. Binary probe fixed and direct addressing slots using ordinal endpoints and skipping output bytes. Java scans direct nodes. Other nodes scan up to last viable range.

Confirmed by tree. BYTE1 fanout at most 256. Presence count and winning label lookup still scan bitmap bytes. Early hits may favor Java. Commit reports a gain without isolating these costs.

**Compared paths** · OrdsSegmentTermsEnum.java:1164–1295 and lucene-codecs/src/blocktreeords/segment_enum.rs:1149–1261

**Commits** · `7728f15c3`

- segment_enum.rs L1149 (`crates/lucene-codecs/src/blocktreeords/segment_enum.rs#L1149`) · M51560

<a id="pcodecs17-ords-adapter-test"></a>
## Ords adapter test

Checks Rust error translation preserving EOF and postings causes and foreign format context.

No direct Java adapter.

**Compared paths** · OrdsBlockTreeTermsReader.java:56–100 and lucene-codecs/src/blocktreeords/tests/dictionary_adapter.rs:7–50

**Commits** · `8d85cb797`

- dictionary_adapter.rs L7 (`crates/lucene-codecs/src/blocktreeords/tests/dictionary_adapter.rs#L7`) · M51561

<a id="pcodecs17-ords-corpus-test"></a>
## Ords corpus test

Docs and optional frequency field. Sorted deduplicated hex keys, fixed suffixes, repeated c chain and binary tail drive local writer and reader.

Same port round trip.

**Compared paths** · OrdsBlockTreeTermsWriter.java:800–825 OrdsBlockTreeTermsReader.java:56–175 and lucene-codecs/src/blocktreeords/tests.rs:22–111

**Commits** · `7728f15c3`

- tests.rs L22 (`crates/lucene-codecs/src/blocktreeords/tests.rs#L22`) · M51562, M51563, M51564, M51565

<a id="pcodecs17-ords-output-test"></a>
## Ords output test

Check common prefix, range algebra, identity, inverted end and serialized bytes plus defaults and invalid sizes.

One hand computed output.

**Compared paths** · FSTOrdsOutputs.java:33–160 BlockTreeOrdsPostingsFormat.java:40–65 and lucene-codecs/src/blocktreeords/tests.rs:114–144

**Commits** · `7728f15c3`

- tests.rs L114 (`crates/lucene-codecs/src/blocktreeords/tests.rs#L114`) · M51566, M51567

<a id="pcodecs17-ords-enum-test"></a>
## Ords enum test

Compare next and ascending ordinals, reverse sampled ord then next, byte probes against binary search and saved postings. Default and small blocks.

Saved state recipient already advanced.

**Compared paths** · OrdsSegmentTermsEnum.java:904–1012,1058–1138 and lucene-codecs/src/blocktreeords/tests.rs:147–289

**Commits** · `7728f15c3`

- tests.rs L147 (`crates/lucene-codecs/src/blocktreeords/tests.rs#L147`) · M51568, M51569, M51570

<a id="pcodecs17-ords-intersect-test"></a>
## Ords intersect test

Compare matches above exclusive starts with runnable filtering. Check metadata, postings and unsupported operations.

Dead starts skipped and same automaton supplies expected membership.

**Compared paths** · OrdsIntersectTermsEnum.java:60–120,400–529 and lucene-codecs/src/blocktreeords/tests.rs:291–387

**Commits** · `7728f15c3`

- tests.rs L291 (`crates/lucene-codecs/src/blocktreeords/tests.rs#L291`) · M51571, M51572, M51573, M51574

<a id="pcodecs17-ords-errors-test"></a>
## Ords errors test

Empty term and singleton traversal, missing field and maxDoc checks, short files, version and checksum cases. Index damage checked at open, dictionary at explicit integrity.

Also checks shifts and short input.

**Compared paths** · OrdsBlockTreeTermsReader.java:56–179,234–240 and lucene-codecs/src/blocktreeords/tests.rs:390–472

**Commits** · `7728f15c3`

- tests.rs L390 (`crates/lucene-codecs/src/blocktreeords/tests.rs#L390`) · M51575, M51576, M51577, M51578

<a id="pcodecs17-ords-dir-test"></a>
## Ords dir test

Read footer pointer, conditional total frequency and separate index positions. Reframe entries and check duplicate, counts, offsets and term lengths.

Reconstructed control before invalid variants.

**Compared paths** · OrdsBlockTreeTermsReader.java:116–175 and lucene-codecs/src/blocktreeords/tests.rs:489–626

**Commits** · `7728f15c3`

- tests.rs L489 (`crates/lucene-codecs/src/blocktreeords/tests.rs#L489`) · M51579, M51580, M51581, M51582

<a id="pcodecs17-ords-headers"></a>
## Ords headers

Pack block pointer with flags. Emit paired headers, accumulate field stats and pending term indices, write split directory with optional totals and min/max plus trailers.

Posting states supplied by caller.

**Compared paths** · OrdsBlockTreeTermsWriter.java:210–241,325–350,922–976 and lucene-codecs/src/blocktreeords/writer.rs:34–38,97–181

**Commits** · `7728f15c3`

- writer.rs L34 (`crates/lucene-codecs/src/blocktreeords/writer.rs#L34`) · M51583, M51584, M51585, M51586

<a id="pcodecs17-ords-compile"></a>
## Ords compile

Encode floor deltas and shift child ordinal ranges. Move expanded entries into parent then compile one FST at root and save empty output. Java compiles each subtree and enumerates it again.

Rust trades intermediate compilation for expanded descriptors.

**Compared paths** · OrdsBlockTreeTermsWriter.java:325–416,864–906 and lucene-codecs/src/blocktreeords/writer.rs:189–227,467–503

**Commits** · `7728f15c3`

- writer.rs L189 (`crates/lucene-codecs/src/blocktreeords/writer.rs#L189`) · M51587, M51593

<a id="pcodecs17-ords-prefix-write"></a>
## Ords prefix write

Initialize counters and prefix stack. Borrow term bytes by index, compare prior term, close eligible suffix groups deepest first then record new prefix starts.

Reusable last term storage. Assumes ordered input.

**Compared paths** · OrdsBlockTreeTermsWriter.java:826–862 and lucene-codecs/src/blocktreeords/writer.rs:244–288

**Commits** · `7728f15c3`

- writer.rs L244 (`crates/lucene-codecs/src/blocktreeords/writer.rs#L244`) · M51588, M51589, M51590

<a id="pcodecs17-ords-floors"></a>
## Ords floors

Split at lead label changes when current count meets minimum and unsplit remainder exceeds maximum. Compile siblings and replace pending range with first.

Final group varies with labels.

**Compared paths** · OrdsBlockTreeTermsWriter.java:454–574 and lucene-codecs/src/blocktreeords/writer.rs:294–368

**Commits** · `7728f15c3`

- writer.rs L294 (`crates/lucene-codecs/src/blocktreeords/writer.rs#L294`) · M51591

<a id="pcodecs17-ords-block"></a>
## Ords block

Emit leaf lengths or tagged mixed suffixes. Child references use backward pointers and total floor counts. Stats omit totals for docs only. Encode metadata for direct terms only.

Local suffix, stats, index and metadata vectors per block.

**Compared paths** · OrdsBlockTreeTermsWriter.java:585–785 and lucene-codecs/src/blocktreeords/writer.rs:374–464

**Commits** · `7728f15c3`

- writer.rs L374 (`crates/lucene-codecs/src/blocktreeords/writer.rs#L374`) · M51592

<a id="pcodecs17-bloom-sizing"></a>
## Bloom sizing

Java style saturating conversions, ties up and NaN zero. Memory chooses greatest fitting mask. Quality picks first collision estimate strictly above target using float product and double log.

Rust caps masks one power earlier to keep mask plus one representable.

**Compared paths** · FuzzySet.java:69–117,309–316 and lucene-codecs/src/bloom/fuzzy_set.rs:69–135

**Commits** · `9f565b464`

- fuzzy_set.rs L69 (`crates/lucene-codecs/src/bloom/fuzzy_set.rs#L69`) · M51594, M51595, M51596, M51597, M51598, M51599

<a id="pcodecs17-bloom-create"></a>
## Bloom create

Checked bit allocation. Widen byte multiplication and doubled optimal bits. Use one probe minimum. Fail if quality has no usable size.

Pinned Java doubles in int and permits zero probes. Distinct at large counts.

**Compared paths** · FuzzySet.java:121–146 and lucene-codecs/src/bloom/fuzzy_set.rs:141–217

**Commits** · `9f565b464`

- fuzzy_set.rs L141 (`crates/lucene-codecs/src/bloom/fuzzy_set.rs#L141`) · M51600, M51601, M51602, M51603

<a id="pcodecs17-bloom-probes"></a>
## Bloom probes

Both add and contains step through low plus i times high hash halves using wrapping and mask. Negative result stops at first clear bit.

Work bounded by stored probe count.

**Compared paths** · FuzzySet.java:164–178,227–236 and lucene-codecs/src/bloom/fuzzy_set.rs:220–264

**Commits** · `ec3e83ae8`

- fuzzy_set.rs L220 (`crates/lucene-codecs/src/bloom/fuzzy_set.rs#L220`) · M51604, M51605, M51606, M51607, M51608

<a id="pcodecs17-bloom-stream"></a>
## Bloom stream

Serialize count, mask, word length and words. Rust consumes in chunks of 512, drops surplus words and masks unused bits.

Java reads declared array in full. Valid writers use aligned masks.

**Compared paths** · FuzzySet.java:181–212 and lucene-codecs/src/bloom/fuzzy_set.rs:267–332

**Commits** · `ec3e83ae8`

- fuzzy_set.rs L267 (`crates/lucene-codecs/src/bloom/fuzzy_set.rs#L267`) · M51609, M51610

<a id="pcodecs17-bloom-resize"></a>
## Bloom resize

Pick smallest candidate satisfying occupancy target, project set positions by mask without changing probe count. Reject nonshrinking sizes. Collision estimate divides by hashes.

Both divide cardinality by mask rather than allocated bit count.

**Compared paths** · FuzzySet.java:245–325 and lucene-codecs/src/bloom/fuzzy_set.rs:337–387

**Commits** · `ec3e83ae8`

- fuzzy_set.rs L337 (`crates/lucene-codecs/src/bloom/fuzzy_set.rs#L337`) · M51611, M51612, M51613, M51614, M51615

<a id="pcodecs17-bloom-report"></a>
## Bloom report

Show k and cardinality over actual length. Rust accounts eight bytes per word plus fixed 16 bytes like a modeled array.

Excludes spare capacity and enclosing structures.

**Compared paths** · FuzzySet.java:329–340 and lucene-codecs/src/bloom/fuzzy_set.rs:391–407

**Commits** · `ec3e83ae8`

- fuzzy_set.rs L391 (`crates/lucene-codecs/src/bloom/fuzzy_set.rs#L391`) · M51616, M51617

<a id="pcodecs17-bloom-sizing-test"></a>
## Bloom sizing test

Checks first and last masks, rounding boundaries, NaN and infinity and quality refusal.

Rust mask ceiling intentionally differs.

**Compared paths** · FuzzySet.java:69–146 and lucene-codecs/src/bloom/fuzzy_set.rs:416–441

**Commits** · `9f565b464`

- fuzzy_set.rs L416 (`crates/lucene-codecs/src/bloom/fuzzy_set.rs#L416`) · M51618, M51619, M51620

<a id="pcodecs17-bloom-set-test"></a>
## Bloom set test

Membership, negative count, estimate and memory checks. Shrinking retains inserted values and hash count. Round trip compares set and display.

Sampled inputs and same port decoder.

**Compared paths** · FuzzySet.java:164–278 and lucene-codecs/src/bloom/fuzzy_set.rs:444–492

**Commits** · `ec3e83ae8`

- fuzzy_set.rs L444 (`crates/lucene-codecs/src/bloom/fuzzy_set.rs#L444`) · M51621, M51622, M51623

<a id="pcodecs17-bloom-stream-test"></a>
## Bloom stream test

Handbuilt words check negative sizes, insufficient and surplus words and ghost bits. Last case retains 65 bits and divides by 64.

Noncanonical input handling.

**Compared paths** · FuzzySet.java:195–212 and lucene-codecs/src/bloom/fuzzy_set.rs:494–530

**Commits** · `ec3e83ae8`

- fuzzy_set.rs L494 (`crates/lucene-codecs/src/bloom/fuzzy_set.rs#L494`) · M51624, M51625, M51626

