# Memory readers and matching

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="omreader-omreader_materialize"></a>
## Omreader materialize

A cold directory view registers the fields, writes the explicit document through a noncompound Lucene104 writer, commits, opens the reader and installs it in a OnceLock. Warm calls reuse it.

Rust codec adapter. Java creates the leaf over the index's existing field structures. Cold cost depends on whole document size.

**Compared paths** · memory/reader.rs:365–391 ↔ MemoryIndex.java:1023–1028,1569–1585

**Commits** · `b87afc61b`

- reader.rs L365 (`crates/lucene-search/src/memory/reader.rs#L365`) · M78377, M78378

<a id="omreader-omreader_searcher"></a>
## Omreader searcher

Select the postings-only memory view when available. Otherwise open segments and points, collect field names and norms, install index similarity and invoke the callback.

Java disables caching on its direct leaf. Rust rebuilds the temporary searcher and per-field inputs on each segment invocation.

**Compared paths** · memory/reader.rs:395–418 ↔ MemoryIndex.java:1023–1028,1574–1586

**Commits** · `17879c70d`, `ac04e49f8`, `b87afc61b`

- reader.rs L395 (`crates/lucene-search/src/memory/reader.rs#L395`) · M78379, M78380

<a id="omreader-omreader_matches"></a>
## Omreader matches

Require local doc zero. Delegate to the in-heap MatchesLeaf dispatcher, whose codec hook invokes leaf_matches on the searcher's first segment.

Cost and available inputs depend on dispatch. This API returns positional evidence when available.

**Compared paths** · memory/reader.rs:428–440 ↔ MemoryIndex.java:1569–1586,1916–1927, Weight.java:62–86

**Commits** · `17879c70d`

- reader.rs L428 (`crates/lucene-search/src/memory/reader.rs#L428`) · M78381, M78382

<a id="omreader-omreader_search"></a>
## Omreader search

Clone and rewrite the clause, short-circuit match-none, preserve a Boolean query or wrap a leaf in MUST. Request one hit and retry on the directory path for missing reader or point inputs. Extract first score or zero, or test nonempty hits for membership.

Work includes query copy and top-one scoring. Java uses a COMPLETE collector, the Rust membership helper distinguishes zero-score hits.

**Compared paths** · memory/reader.rs:443–502 ↔ MemoryIndex.java:1052–1092, IndexSearcher.java:725–759

**Commits** · `1025c02cf`, `17879c70d`, `b87afc61b`, `3d126e452`, `4c5e67d72`

- reader.rs L443 (`crates/lucene-search/src/memory/reader.rs#L443`) · M78383, M78384, M78385, M78386, M78387

<a id="omreader-omreader_hash"></a>
## Omreader hash

Mix the length, little-endian 8-byte words and padded remainder by rotate, xor and wrapping multiply. Select high bits to spread short common-prefix terms. Java uses seeded MurmurHash3 and masks low bits.

Linear in term bytes. Bucket placements need not agree, ordinals follow insertion.

**Compared paths** · memory/term_hash.rs:29–41,59–61 ↔ BytesRefHash.java:369–388,472–474

**Commits** · `a0861906e`, `b87afc61b`

- term_hash.rs L29 (`crates/lucene-search/src/memory/term_hash.rs#L29`) · M78388, M78391

<a id="omreader-omreader_term_pool"></a>
## Omreader term pool

Linear probing resolves equal terms by pool slice. Keep end offsets and ordinals plus one in a power-of-two table, doubling before the prospective load exceeds half. Reinsert ordinals while keeping first-seen order.

Constant-time slice access. Rehash rereads term bytes. Java stores part of the hash in the table and uses a block pool.

**Compared paths** · memory/term_hash.rs:45–56,64–102 ↔ MemoryIndex.java:914,962, BytesRefHash.java:330–354,369–388,433–468

**Commits** · `a0861906e`, `b87afc61b`

- term_hash.rs L45 (`crates/lucene-search/src/memory/term_hash.rs#L45`) · M78389, M78390, M78392, M78393

<a id="omreader-omreader_hash_examples"></a>
## Omreader hash examples

Probe-count helper and examples specify mean below two probes for 676 shared-prefix words and ordinal stability over 1000 inserts, reverse lookup, growth and empty keys.

Test intent only. Distribution examples do not establish a worst-case bound.

**Compared paths** · memory/term_hash.rs:110–158 ↔ BytesRefHash.java:330–354,369–388,433–468

**Commits** · `a0861906e`, `b87afc61b`

- term_hash.rs L110 (`crates/lucene-search/src/memory/term_hash.rs#L110`) · M78394, M78395, M78396

<a id="omreader-omreader_token_setup"></a>
## Omreader token setup

Construct standard analyzer, term clause, token increments, offsets and end attributes, plus a whitespace analyzer decoding pipe-separated payloads.

Test helpers only. They provide inputs for token and leaf cases.

**Compared paths** · memory/tests.rs:14–36,294–306 ↔ MemoryIndex.java:479–489,935–994

**Commits** · `b87afc61b`, `17879c70d`

- tests.rs L14 (`crates/lucene-search/src/memory/tests.rs#L14`) · M78397, M78398, M78399, M78400, M78416

<a id="omreader-omreader_token_examples"></a>
## Omreader token examples

Specify position and offset gaps, overlap counts, an empty first value, binary term positions, nonempty payload retention and refusal of invalid positions when building the Rust reader.

Test intent only. Java streams record increments during addition and the Rust codec build has its own checks.

**Compared paths** · memory/tests.rs:39–125 ↔ MemoryIndex.java:588–615,912–994

**Commits** · `b87afc61b`

- tests.rs L39 (`crates/lucene-search/src/memory/tests.rs#L39`) · M78401, M78402, M78403, M78404, M78405

<a id="omreader-omreader_lifecycle_examples"></a>
## Omreader lifecycle examples

Specify frozen reader reuse, refusal of mutation, reset, similarity identity and norm invalidation, zero scores on misses, membership and Boolean hits, and one directory document.

Test intent only. No numeric similarity parity inferred from relative score differences.

**Compared paths** · memory/tests.rs:128–187 ↔ MemoryIndex.java:1004–1015,1037–1092,2232–2250

**Commits** · `b87afc61b`, `8d85cb797`

- tests.rs L128 (`crates/lucene-search/src/memory/tests.rs#L128`) · M78406, M78407

<a id="omreader-omreader_fields_examples"></a>
## Omreader fields examples

Specify numeric insertion, set uniqueness, storage and keyword search, changed point dimensions, document-wide field addition and keyword offsets.

Test intent only. Numeric observations concern the pre-freeze state.

**Compared paths** · memory/tests.rs:190–227,272–288 ↔ MemoryIndex.java:532–577,615–646,700–724,831–906

**Commits** · `b87afc61b`

- tests.rs L190 (`crates/lucene-search/src/memory/tests.rs#L190`) · M78408, M78409, M78415

<a id="omreader-omreader_refusal_examples"></a>
## Omreader refusal examples

A custom field supplies its name and untokenized type, declares binary inversion and returns no stream. Exercise missing indexed value and analyzer errors and the Rust vector-field refusal.

Test intent only. Java also defines vector value storage.

**Compared paths** · memory/tests.rs:230–269 ↔ MemoryIndex.java:588–615,645–647,761–806

**Commits** · `b87afc61b`

- tests.rs L230 (`crates/lucene-search/src/memory/tests.rs#L230`) · M78410, M78411, M78412, M78413, M78414

<a id="omreader-omreader_matches_examples"></a>
## Omreader matches examples

Specify document-one rejection, absent occurrences outside doc zero, position support, absence of field options, expansion dispatch and codec term matches.

Test intent only. Direct helper errors are Rust API expectations.

**Compared paths** · memory/tests.rs:313–329 ↔ MemoryIndex.java:1569–1585,2154–2163, Weight.java:62–86

**Commits** · `17879c70d`

- tests.rs L313 (`crates/lucene-search/src/memory/tests.rs#L313`) · M78417

<a id="omreader-omreader_leaf_fixture"></a>
## Omreader leaf fixture

Construct a one-document reader with payload and plain fields, five doc-value kinds, points, keyword and six stored value types. Visitor returns outside, inside or crossing and records doc IDs or packed copies.

Test helpers only. Point recording owns copies.

**Compared paths** · memory/tests.rs:332–403 ↔ MemoryIndex.java:588–647,753–759,1703–1709

**Commits** · `17879c70d`

- tests.rs L332 (`crates/lucene-search/src/memory/tests.rs#L332`) · M78418, M78419, M78420, M78421

<a id="omreader-omreader_stored_callbacks"></a>
## Omreader stored callbacks

Test visitor specifies stop before skip, otherwise accept. Record field number, type and value for text, bytes and four numeric kinds.

Test helpers only. Sequence and tag representation serve the Rust comparison.

**Compared paths** · memory/tests.rs:416–449 ↔ MemoryIndex.java:2166–2196

**Commits** · `17879c70d`

- tests.rs L416 (`crates/lucene-search/src/memory/tests.rs#L416`) · M78422, M78423, M78424, M78425, M78426, M78427, M78428

<a id="omreader-omreader_duel_examples"></a>
## Omreader duel examples

Build snapshots of statistics, seeks, postings with several flags, norms, repeated multi-value doc reads and point metadata. Compare memory and directory snapshots, field order and stored callbacks including skip and stop.

Test intent only. Two Rust readers are compared, without a Java runtime oracle.

**Compared paths** · memory/tests.rs:453–634 ↔ MemoryIndex.java:1608–1709,1836–1927,2166–2196

**Commits** · `17879c70d`

- tests.rs L453 (`crates/lucene-search/src/memory/tests.rs#L453`) · M78429, M78430

<a id="omreader-omreader_edges_examples"></a>
## Omreader edges examples

Specify singleton reader metadata, unavailable APIs, unpositioned term access, bad ordinals, exhausted doc values, point intersection relations and estimates, 1D order and 2D extrema.

Test intent only. These include Rust-specific absence and error contracts.

**Compared paths** · memory/tests.rs:637–716 ↔ MemoryIndex.java:1569–1626,1703–1727,1836–1927,2140–2163

**Commits** · `17879c70d`

- tests.rs L637 (`crates/lucene-search/src/memory/tests.rs#L637`) · M78431

<a id="omreader-omreader_vector_occ"></a>
## Omreader vector occ

Check positive frequency, full position and offset arrays, checked span arithmetic and nonnegative lexicographic order by position, start and clipped span. Return copied positions and offsets.

O(freq) time and output. Noncanonical input declines the fast path.

**Compared paths** · memory/vector.rs:27–46 ↔ TokenStreamFromTermVector.java:149–182,309–333

**Commits** · `17879c70d`

- vector.rs L27 (`crates/lucene-search/src/memory/vector.rs#L27`) · M78432

<a id="omreader-omreader_vector_reader"></a>
## Omreader vector reader

For a nonempty vector with positions, offsets and short valid UTF-8 terms, build postings directly. Sort and deduplicate a position copy to derive overlaps, compute norm and return a one-document reader without payloads.

Requires term-vector dictionary order. O(n log n) position sort and O(n) extra position storage for n occurrences, independent of gaps. Java replays positioned tokens.

**Compared paths** · memory/vector.rs:56–115 ↔ TokenStreamFromTermVector.java:110–235,257–288, MemoryIndex.java:935–994

**Commits** · `17879c70d`, `4c5e67d72`

- vector.rs L56 (`crates/lucene-search/src/memory/vector.rs#L56`) · M78433

<a id="omreader-omreader_mlt_stats"></a>
## Omreader mlt stats

Expose doc frequency, field doc count and maximum documents. Directory adapter delegates frequency and maximum, adds per-segment field counts with absent fields contributing zero, and propagates read errors.

One leaf pass for counts or frequencies. Includes deleted postings and supports SimpleText field statistics.

**Compared paths** · mlt.rs:46–70, directory_reader.rs:2072–2104,3252–3256 ↔ BaseCompositeReader.java:165–168,197–205,236–246, LeafReader.java:81–88,117–123

**Commits** · `ec5be733e`, `ac04e49f8`

- mlt.rs L48 (`crates/lucene-search/src/mlt.rs#L48`) · M78440, M78441, M78442, M78443, M78444, M78445

<a id="omreader-omreader_mlt_searcher"></a>
## Omreader mlt searcher

Searcher adapter seeks the term in each present dictionary, adds its posting frequency, sums field counts from available dictionaries and delegates maximum document count.

O(leaves) field probes plus term seeks. Ordinary complete dictionaries are the comparison basis.

**Compared paths** · mlt.rs:74–95 ↔ MoreLikeThis.java:625–657, BaseCompositeReader.java:197–205,236–246

**Commits** · `ec5be733e`

- mlt.rs L74 (`crates/lucene-search/src/mlt.rs#L74`) · M78446, M78447, M78448

<a id="omreader-omreader_mlt_order"></a>
## Omreader mlt order

Hash UTF-16 units by wrapping base 31, spread high bits and mask into a modeled 75-percent load table starting at 16. Sort pairs of bucket and insertion index to drive order-sensitive queue ties.

O(n log n) with O(n) temporaries. Java delegates iteration to HashMap. Rust explicitly excludes tree bins.

**Compared paths** · mlt.rs:99–136 ↔ MoreLikeThis.java:625–675,766–836

**Commits** · `ec5be733e`, `843b2efd6`

- mlt.rs L99 (`crates/lucene-search/src/mlt.rs#L99`) · M78449, M78450, M78451

<a id="omreader-omreader_mlt_values"></a>
## Omreader mlt values

Return owned text for strings and shared strings, format integers directly and floating values through Java-format helpers, and skip binary values.

Linear in output text. Shared storage is a Rust extension and formatting details are delegated.

**Compared paths** · mlt.rs:141–152 ↔ MoreLikeThis.java:712–737, Field.java:264–271

**Commits** · `4c5e67d72`, `c49f72709`, `d3957da31`

- mlt.rs L141 (`crates/lucene-search/src/mlt.rs#L141`) · M78452

<a id="omreader-omreader_mlt_frequencies"></a>
## Omreader mlt frequencies

Retain first-seen field and term order in arrays. Locate fields by a linear scan. Within a field use a hash index into parallel word and frequency arrays with wrapping addition on repeats.

Java uses nested maps. Rust stores a distinct word in both the hash index and ordered list.

**Compared paths** · mlt.rs:172–198 ↔ MoreLikeThis.java:766–836

**Commits** · `ec5be733e`

- mlt.rs L172 (`crates/lucene-search/src/mlt.rs#L172`) · M78453, M78454

<a id="omreader-omreader_mlt_defaults"></a>
## Omreader mlt defaults

Build the settings over statistics and optionally retain a directory reader. Default to contents, 5000 parsed tokens, minimum frequencies 2 and 5, 25 terms, unbounded maximum frequency, no analyzer, no stop list and no boosting.

Java also takes a custom TFIDFSimilarity. Rust's queue uses ClassicSimilarity.

**Compared paths** · mlt.rs:221–246 ↔ MoreLikeThis.java:156–273,295–302

**Commits** · `ec5be733e`

- mlt.rs L221 (`crates/lucene-search/src/mlt.rs#L221`) · M78455, M78456

<a id="omreader-omreader_mlt_helpers_examples"></a>
## Omreader mlt helpers examples

Specify stored number strings and binary omission, UTF-16 hash examples, order across resizing and equal hashes, and replacement plus pop order for a two-entry queue.

Test intent only. Finite examples do not exhaust Java map iteration or decimal rendering.

**Compared paths** · mlt/tests.rs:10–81 ↔ MoreLikeThis.java:625–675,712–737,929–938

**Commits** · `cf85e49ba`, `ec5be733e`

- tests.rs L10 (`crates/lucene-search/src/mlt/tests.rs#L10`) · M78434, M78435, M78436

<a id="omreader-omreader_mlt_fixture_examples"></a>
## Omreader mlt fixture examples

Open a fixture directory, compare reader and searcher statistics for present and absent terms, and specify field discovery, overflow, document bounds, no reader or analyzer, zero interesting terms, word filters and token budget.

Test intent only. The comparison uses both Rust adapters over the same ordinary index.

**Compared paths** · mlt/tests.rs:82–163 ↔ MoreLikeThis.java:405–407,554–590,625–657,801–855

**Commits** · `cf85e49ba`, `ec5be733e`

- tests.rs L82 (`crates/lucene-search/src/mlt/tests.rs#L82`) · M78437, M78438

<a id="omreader-omreader_mlt_query_examples"></a>
## Omreader mlt query examples

Specify display, clone equality, analyzer identity, debug label, stop words, a full required fraction after Boolean rewrite and conversion to the Rust extended clause.

Test intent only. Specific input and fraction.

**Compared paths** · mlt/tests.rs:168–201 ↔ MoreLikeThisQuery.java:51–87,171–181

**Commits** · `cf85e49ba`, `ec5be733e`

- tests.rs L168 (`crates/lucene-search/src/mlt/tests.rs#L168`) · M78439

