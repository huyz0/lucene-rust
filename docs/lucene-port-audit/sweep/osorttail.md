# Mapped columns and term vectors

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="osorttail-sorting_array_position"></a>
## Sorting array position

Recounts populated new-document slots for cost. Exact positioning sets the document, resets the per-document cursor and checks presence by index. Java uses a presence bitset when sparse and caches the count.

Only a remapped column uses ArrayDv. Presence and cost refer to values regardless of deletions.

**Compared paths** · reader/sorting.rs:662–672 vs NumericDocValuesWriter.java:261–279,311–332

**Commits** · `2066cf8ba`

- sorting.rs L662 (`crates/lucene-search/src/reader/sorting.rs#L662`) · M80470, M80471

<a id="osorttail-sorting_array_scalar"></a>
## Sorting array scalar

Reads the current optional slot as a copied long or borrowed byte slice. Java loads a long by index or a byte sequence using a stored offset.

Only a positioned document with a value has a defined result for the comparison.

**Compared paths** · reader/sorting.rs:676–684 vs NumericDocValuesWriter.java:268–271 and BinaryDocValuesWriter.java:264–268

**Commits** · `2066cf8ba`

- sorting.rs L676 (`crates/lucene-search/src/reader/sorting.rs#L676`) · M80472, M80473

<a id="osorttail-sorting_array_multiple"></a>
## Sorting array multiple

Reads the length of the current document vector and increments a checked cursor on each successful value read. Java reads a count and advances within packed values.

Sorted order is inherited from the input and checked access reports exhaustion.

**Compared paths** · reader/sorting.rs:688–699 vs SortedNumericDocValuesWriter.java:364–387

**Commits** · `2066cf8ba`

- sorting.rs L688 (`crates/lucene-search/src/reader/sorting.rs#L688`) · M80474, M80475

<a id="osorttail-sorting_ord_cursor"></a>
## Sorting ord cursor

Delegates current ID, movement, cost and exact positioning to the remapped array. Both scan past missing slots on next. Rust additionally scans from an explicit advance target while Java delegates cost and rejects advance.

Only the sorted view with a permutation uses these slots.

**Compared paths** · reader/sorting.rs:710–727 vs SortedDocValuesWriter.java:388–430

**Commits** · `2066cf8ba`

- sorting.rs L710 (`crates/lucene-search/src/reader/sorting.rs#L710`) · M80476, M80477, M80478, M80479, M80480

<a id="osorttail-sorting_ord_dictionary"></a>
## Sorting ord dictionary

Reads a remapped ordinal or minus one and forwards ordinal lookup and value count to the original dictionary. The permutation changes document IDs only.

Rust dictionary lookups return owned bytes.

**Compared paths** · reader/sorting.rs:731–739 vs SortedDocValuesWriter.java:422–440

**Commits** · `2066cf8ba`

- sorting.rs L731 (`crates/lucene-search/src/reader/sorting.rs#L731`) · M80481, M80482, M80483

<a id="osorttail-sorting_set_cursor"></a>
## Sorting set cursor

Current document and movement share ArrayDv with a reset position in each list. Exact lookup tests the slot directly. Rust counts present slots and Java forwards cost to the input.

Sequential scans scale with gaps. Java does not expose advance on this view.

**Compared paths** · reader/sorting.rs:749–766 vs SortedSetDocValuesWriter.java:432–460,473–476

**Commits** · `2066cf8ba`

- sorting.rs L749 (`crates/lucene-search/src/reader/sorting.rs#L749`) · M80484, M80485, M80486, M80487, M80488

<a id="osorttail-sorting_set_dictionary"></a>
## Sorting set dictionary

Reads the count and successive ordinals through the same list cursor as sorted numerics, then looks up terms and dictionary size in the original values. Java uses packed ords and document offsets.

Ordering and uniqueness remain responsibilities of the inner field.

**Compared paths** · reader/sorting.rs:770–781 vs SortedSetDocValuesWriter.java:462–486

**Commits** · `2066cf8ba`

- sorting.rs L770 (`crates/lucene-search/src/reader/sorting.rs#L770`) · M80489, M80490, M80491, M80492

<a id="osorttail-sorting_point_visitor"></a>
## Sorting point visitor

Remaps document IDs for both visit forms without changing packed values or relation comparisons. The later Rust change also forwards the size hint for callers that initialize a bulk adder there.

Java retains the default grow hook on its merge wrapper.

**Compared paths** · reader/sorting.rs:801–819 vs SortingCodecReader.java:182–209

**Commits** · `2066cf8ba`, `9cadb54e4`

- sorting.rs L801 (`crates/lucene-search/src/reader/sorting.rs#L801`) · M80493, M80494, M80495, M80496

<a id="osorttail-sorting_point_queries"></a>
## Sorting point queries

Installs the remapping visitor for both intersection and estimation. Java decorates the point tree and changes visitation at its leaves.

Tree traversal and pruning remain controlled by the underlying points.

**Compared paths** · reader/sorting.rs:823–834 vs SortingCodecReader.java:81–84,122–178

**Commits** · `2066cf8ba`

- sorting.rs L823 (`crates/lucene-search/src/reader/sorting.rs#L823`) · M80497, M80498

<a id="osorttail-sorting_point_metadata"></a>
## Sorting point metadata

Delegates both extrema, data dimensions, index dimensions, bytes per dimension, point total and document total unchanged. A permutation preserves all seven facts.

Per-call work depends on the underlying metadata provider.

**Compared paths** · reader/sorting.rs:835–855 vs SortingCodecReader.java:86–119

**Commits** · `2066cf8ba`

- sorting.rs L835 (`crates/lucene-search/src/reader/sorting.rs#L835`) · M80499, M80500, M80501, M80502, M80503, M80504, M80505

<a id="osorttail-sorting_vector_indices"></a>
## Sorting vector indices

Collects one pair of new document and old ordinal per vector, sorts by document and bounds-checks ordinal indexing. Java populates a map-sized ordinal array and presence bitset in one pass.

Rust storage depends on vector count, Java on maxDoc. Ordering work depends on the permutation.

**Compared paths** · reader/sorting.rs:860–886 vs SortingCodecReader.java:212–262,268–296

**Commits** · `2066cf8ba`

- sorting.rs L860 (`crates/lucene-search/src/reader/sorting.rs#L860`) · M80506, M80507

<a id="osorttail-sorting_float_vectors"></a>
## Sorting float vectors

Preserves dimension and size, returns the remapped document and fetches the original float vector via the corresponding inner ordinal. Java exposes the old ordinal through its document iterator.

Compare retrieval by document. The ordinal spaces differ and the mapping is a permutation.

**Compared paths** · reader/sorting.rs:890–901 vs SortingCodecReader.java:311–348

**Commits** · `2066cf8ba`

- sorting.rs L890 (`crates/lucene-search/src/reader/sorting.rs#L890`) · M80508, M80509, M80510, M80511

<a id="osorttail-sorting_byte_vectors"></a>
## Sorting byte vectors

Reads the underlying byte vector dimension and size. Uses the pair at a new ordinal for document ID or original vector retrieval. Java hands out original ordinals from the reordered iterator.

The caller receives owned bytes in Rust. This view does not implement approximate search.

**Compared paths** · reader/sorting.rs:905–916 vs SortingCodecReader.java:350–378

**Commits** · `2066cf8ba`

- sorting.rs L905 (`crates/lucene-search/src/reader/sorting.rs#L905`) · M80512, M80513, M80514, M80515

<a id="osorttail-vector_terms_cursor"></a>
## Vector terms cursor

Starts unpositioned and borrows terms by current index. Next increments up to the array length, with no term copy. Java reconstructs terms from common prefixes and streamed suffixes.

Rust receives an already decoded field. Unpositioned access is guarded separately.

**Compared paths** · reader/term_vector_terms.rs:30–56 vs Lucene90CompressingTermVectorsReader.java:1076–1132,1164–1167

**Commits** · `eb19dcc11`

- term_vector_terms.rs L30 (`crates/lucene-search/src/reader/term_vector_terms.rs#L30`) · M80516, M80517, M80518, M80519, M80520

<a id="osorttail-vector_terms_ceiling"></a>
## Vector terms ceiling

Uses partition_point on the sorted array and distinguishes exact, in-between and end. Java compares the current bytes and rewinds as necessary before scanning.

Rust has logarithmic term comparisons after decoding. Java can advance directly on a sequential access pattern.

**Compared paths** · reader/term_vector_terms.rs:58–67 vs Lucene90CompressingTermVectorsReader.java:1134–1157

**Commits** · `eb19dcc11`

- term_vector_terms.rs L58 (`crates/lucene-search/src/reader/term_vector_terms.rs#L58`) · M80521

<a id="osorttail-vector_terms_statistics"></a>
## Vector terms statistics

Checks that a term is selected and returns one document and the stored occurrence count widened to a long.

Statistics belong to this single vector field only.

**Compared paths** · reader/term_vector_terms.rs:70–76 vs Lucene90CompressingTermVectorsReader.java:1174–1182

**Commits** · `eb19dcc11`

- term_vector_terms.rs L70 (`crates/lucene-search/src/reader/term_vector_terms.rs#L70`) · M80522, M80523

<a id="osorttail-vector_terms_postings"></a>
## Vector terms postings

Constructs an independent single-document cursor with an owned copy of the selected term and its stored arrays. Java resets a cursor using references and an occurrence base. Both expose stored features regardless of flags.

Rust direct construction moves an owned term. The clone occurs when obtaining postings through the terms enum.

**Compared paths** · reader/term_vector_terms.rs:78–81,95–101 vs Lucene90CompressingTermVectorsReader.java:1184–1202,1224–1247

**Commits** · `eb19dcc11`

- term_vector_terms.rs L78 (`crates/lucene-search/src/reader/term_vector_terms.rs#L78`) · M80524, M80525

<a id="osorttail-vector_postings_document"></a>
## Vector postings document

Transitions from minus one to virtual document zero, then to exhaustion. A positive first target skips the only document and cost is one.

Advance assumes a monotone target beyond the current ID.

**Compared paths** · reader/term_vector_terms.rs:114–134 vs Lucene90CompressingTermVectorsReader.java:1324–1346

**Commits** · `eb19dcc11`

- term_vector_terms.rs L114 (`crates/lucene-search/src/reader/term_vector_terms.rs#L114`) · M80527, M80528, M80529, M80530

<a id="osorttail-vector_postings_occurrences"></a>
## Vector postings occurrences

Checks document and occurrence bounds on each position read. Uses the preceding occurrence index for offsets and optional payload, suppressing empty payloads and returning minus one for unstored coordinates. Java adds lengths for end offsets.

Java checks invalid states on additional getters. Valid stored positions follow the same occurrence order.

**Compared paths** · reader/term_vector_terms.rs:104–110,138–178 vs Lucene90CompressingTermVectorsReader.java:1249–1322

**Commits** · `eb19dcc11`

- term_vector_terms.rs L104 (`crates/lucene-search/src/reader/term_vector_terms.rs#L104`) · M80526, M80531, M80532, M80533, M80534, M80535

<a id="osorttail-vector_terms_fixture_tests"></a>
## Vector terms fixture tests

Fixtures describe two ordered terms with optional positions, offsets and payloads. Assertions cover invalid initial calls, frequency, repeated end, ceiling and exact seeks and unsupported ordinals.

Test intent from source only. Small decoded fixture with no codec loading.

**Compared paths** · reader/term_vector_terms.rs:185–228 vs Lucene90CompressingTermVectorsReader.java:1114–1182

**Commits** · `eb19dcc11`

- term_vector_terms.rs L185 (`crates/lucene-search/src/reader/term_vector_terms.rs#L185`) · M80536, M80537, M80538

<a id="osorttail-vector_postings_fixture_test"></a>
## Vector postings fixture test

Exercises virtual document zero, two positions and their offsets, nonempty and empty payload handling, over-read, repeated exhaustion, omitted features and positive first advance.

Test intent only. Direct cursor construction bypasses field iteration.

**Compared paths** · reader/term_vector_terms.rs:231–258 vs Lucene90CompressingTermVectorsReader.java:1266–1346

**Commits** · `eb19dcc11`

- term_vector_terms.rs L231 (`crates/lucene-search/src/reader/term_vector_terms.rs#L231`) · M80539

<a id="osorttail-reader_test_handles"></a>
## Reader test handles

Opens a named filesystem fixture and wraps a cloned segment by index in either the leaf or codec reader trait handle.

Test setup only, presumes indexed fixtures and valid segment indexes.

**Compared paths** · reader/tests.rs:38–52 vs DirectoryReader.java:60–62 and CodecReader.java:36–57

**Commits** · `2066cf8ba`

- tests.rs L38 (`crates/lucene-search/src/reader/tests.rs#L38`) · M80540, M80541, M80542

<a id="osorttail-reader_test_extractors"></a>
## Reader test extractors

Drains document IDs or document and long pairs until the sentinel, and copies every enumerated term into a UTF-8 string for assertions.

Test helpers expect successful reads and valid text. Storage scales with collected results.

**Compared paths** · reader/tests.rs:55–83 vs DocIdSetIterator.java:111–134, NumericDocValues.java:37 and TermsEnum.java:39,119

**Commits** · `2066cf8ba`

- tests.rs L55 (`crates/lucene-search/src/reader/tests.rs#L55`) · M80543, M80544, M80545

<a id="osorttail-reader_test_timeout"></a>
## Reader test timeout

Initializes a shared countdown and returns exit from the configured check onward using a sequentially consistent increment.

Test helper counts checks rather than elapsed time.

**Compared paths** · reader/tests.rs:94–105 vs QueryTimeout.java:25–32

**Commits** · `2066cf8ba`

- tests.rs L94 (`crates/lucene-search/src/reader/tests.rs#L94`) · M80546, M80547

<a id="osorttail-reader_test_visitor"></a>
## Reader test visitor

Defaults the recording visitor to accepting fields and logs each queried field number before returning the configured visit status.

Test helper only. Java supplies a complete field descriptor.

**Compared paths** · reader/tests.rs:112–121 vs StoredFieldVisitor.java:84–97

**Commits** · `2066cf8ba`

- tests.rs L112 (`crates/lucene-search/src/reader/tests.rs#L112`) · M80548, M80549

