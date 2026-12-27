# Reader doc values and wrappers

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="ordv-ordv-one-ord"></a>
## Ordv one ord

Consume a pending sorted ordinal once, widen counts and signed lookup results to 64 bits and delegate dictionary reads through a checked 32-bit ordinal.

The underlying field is SORTED. Extra reads fail explicitly in Rust and do not describe a positioned single-value call.

**Compared paths** · SingletonSortedSetDocValues.java:55–75,102–115 and reader/doc_values.rs:303–322

**Commits** · `5c90b6bee`, `01ce80dd9`

- doc_values.rs L303 (`crates/lucene-search/src/reader/doc_values.rs#L303`) · M79508, M79509, M79510, M79511

<a id="ordv-ordv-one-long"></a>
## Ordv one long

Forward document ID, cost and movement to the numeric cursor. Set pending after a successful exact seek or a document before exhaustion, report one value and clear pending on read.

Constant wrapper state. Count is meaningful only when positioned on a value.

**Compared paths** · SingletonSortedNumericDocValues.java:46–96 and reader/doc_values.rs:333–371

**Commits** · `5c90b6bee`

- doc_values.rs L333 (`crates/lucene-search/src/reader/doc_values.rs#L333`) · M79512, M79513, M79514, M79515, M79516, M79517, M79518

<a id="ordv-ordv-direct"></a>
## Ordv direct

Borrow a NumericReader from matching metadata and field data, using the absence of addresses to identify a singleton sorted numeric encoding. Avoid a boxed cursor on that path.

A missing entry or other type leaves no direct column. Java identifies a singleton by matching the value and document counts.

**Compared paths** · DocValues.java:189–198,243–251,301–313, Lucene90DocValuesProducer.java:2008–2013 and reader/doc_values.rs:384–418

**Commits** · `39d12f5ed`

- doc_values.rs L384 (`crates/lucene-search/src/reader/doc_values.rs#L384`) · M79519, M79520

<a id="ordv-ordv-ordinals"></a>
## Ordv ordinals

Pair a sorted dictionary with an optional direct ordinal column. Read the column with checked i32 conversion, otherwise advance the iterator exactly and report an ordinal only on a hit.

Ascending document contract. The separate dictionary handle need not be positioned by a direct column lookup.

**Compared paths** · DocValues.java:280–289, Lucene90DocValuesProducer.java:1481–1535 and reader/doc_values.rs:434–491

**Commits** · `39d12f5ed`, `107b42380`

- doc_values.rs L434 (`crates/lucene-search/src/reader/doc_values.rs#L434`) · M79521, M79522, M79523, M79524, M79525

<a id="ordv-ordv-column-fixtures"></a>
## Ordv column fixtures

Fixtures assert empty iterator and ordinal sentinels, compare each fixture document against advanceExact and ordValue, cover unavailable columns and overflow, and enumerate six type names.

Static inspection of assertions. The direct ordinal example uses the sk field and a missing field.

**Compared paths** · DocValues.java:42–166,280–289, DocValuesType.java:18–65 and reader/doc_values.rs:498–563

**Commits** · `5c90b6bee`, `107b42380`

- doc_values.rs L498 (`crates/lucene-search/src/reader/doc_values.rs#L498`) · M79526, M79527, M79528

<a id="ordv-ordv-dictionary"></a>
## Ordv dictionary

Dispatch count, ordinal and byte lookups by dictionary kind. Check the narrower sorted ordinal, preserve sorted-set width and sign-extend the insertion result.

Lookup cost belongs to the dictionary. The adapter receives an owned term on successful ordinal lookup.

**Compared paths** · SortedDocValues.java:48–90, SortedSetDocValues.java:54–96 and reader/doc_values_terms_enum.rs:25–50

**Commits** · `eb19dcc11`

- doc_values_terms_enum.rs L25 (`crates/lucene-search/src/reader/doc_values_terms_enum.rs#L25`) · M79529, M79530, M79531

<a id="ordv-ordv-intersect"></a>
## Ordv intersect

Both constructors take ownership of a cursor, start at ordinal minus one without a current term, and forward a byte DFA to AutomatonTermsEnum with no starting key.

Corresponds to the NORMAL automaton branch. Java also handles specialized compiled forms outside this interface.

**Compared paths** · SortedDocValues.java:95–96,129–139, SortedSetDocValues.java:101–102,109–119 and reader/doc_values_terms_enum.rs:64–88

**Commits** · `eb19dcc11`

- doc_values_terms_enum.rs L64 (`crates/lucene-search/src/reader/doc_values_terms_enum.rs#L64`) · M79532, M79533, M79534, M79535

<a id="ordv-ordv-walk"></a>
## Ordv walk

Increment ordinal until the value count, exposing a borrowed view of the owned current key. Exact hits copy the requested key. Ceiling misses decode the negative insertion point and read that ordinal unless at end.

Failed exact seek leaves prior Rust state. Exhaustion clears the Rust key and further next calls stay exhausted. Java does not specify term access while unpositioned.

**Compared paths** · SortedDocValuesTermsEnum.java:36–64,74–86, SortedSetDocValuesTermsEnum.java:36–64,74–86 and reader/doc_values_terms_enum.rs:92–136

**Commits** · `eb19dcc11`

- doc_values_terms_enum.rs L92 (`crates/lucene-search/src/reader/doc_values_terms_enum.rs#L92`) · M79536, M79537, M79538, M79539

<a id="ordv-ordv-state"></a>
## Ordv state

Report the current ordinal, reject unsupported statistics and postings, and save one ordinal in term state. Restore via ordinal seek after checking state kind and bounds, without comparing term bytes.

Caller must reuse the right dictionary. The two generic adapters differ in the width used for explicit seeks. Codec-specific term iterators can override Java defaults.

**Compared paths** · SortedDocValuesTermsEnum.java:67–71,88–125, SortedSetDocValuesTermsEnum.java:67–71,88–125 and reader/doc_values_terms_enum.rs:138–182

**Commits** · `eb19dcc11`, `d9611e379`

- doc_values_terms_enum.rs L138 (`crates/lucene-search/src/reader/doc_values_terms_enum.rs#L138`) · M79540, M79541, M79542, M79543, M79544, M79545, M79546, M79547

<a id="ordv-ordv-test-dictionaries"></a>
## Ordv test dictionaries

An exhausted zero-cost document iterator supplies both dictionary traits from three ordered byte strings. The fixture uses no positioned ordinal or document values and copies a key by ordinal.

These mock methods isolate dictionary access from document movement. They do not validate codec decoding.

**Compared paths** · SortedDocValues.java:45–90, SortedSetDocValues.java:40–96 and reader/doc_values_terms_enum.rs:193–242

**Commits** · `eb19dcc11`

- doc_values_terms_enum.rs L193 (`crates/lucene-search/src/reader/doc_values_terms_enum.rs#L193`) · M79548, M79549, M79550, M79551, M79552, M79553, M79554, M79555, M79556, M79557, M79558, M79559, M79560

<a id="ordv-ordv-test-walk"></a>
## Ordv test walk

Fixtures cover sequential ordinals, end stability, ceiling insertion, exact misses, out-of-range ordinals and unsupported postings. An h or w prefix DFA must retain original ordinals 1 and 2.

The DFA case covers sorted values. The oversized ordinal case calls the dictionary directly.

**Compared paths** · SortedDocValuesTermsEnum.java:36–106, SortedSetDocValuesTermsEnum.java:36–106, SortedDocValues.java:129–139 and reader/doc_values_terms_enum.rs:245–309

**Commits** · `eb19dcc11`

- doc_values_terms_enum.rs L245 (`crates/lucene-search/src/reader/doc_values_terms_enum.rs#L245`) · M79561, M79562, M79563

<a id="ordv-ordv-test-restore"></a>
## Ordv test restore

Exhaust both wrapped document cursors, save the middle key, reach dictionary end, restore by ordinal and resume. Reject empty and out-of-bounds states while preserving the last valid key.

Fixture checks both wrapper kinds with the same dictionary. It does not establish cross-reader state portability.

**Compared paths** · SortedDocValuesTermsEnum.java:110–125, SortedSetDocValuesTermsEnum.java:110–125 and reader/doc_values_terms_enum.rs:312–348

**Commits** · `579febbee`

- doc_values_terms_enum.rs L312 (`crates/lucene-search/src/reader/doc_values_terms_enum.rs#L312`) · M79564

<a id="ordv-ordv-deadline"></a>
## Ordv deadline

A thread-safe predicate tests strict expiry. Positive millisecond allowances become checked monotonic deadlines. The check helper formats the operation and timeout on failure.

Rust uses no deadline for negative or unrepresentable allowances. Java exposes reset and checks thread interruption separately.

**Compared paths** · QueryTimeout.java:21–35, QueryTimeoutImpl.java:38–65, ExitableDirectoryReader.java:918–932 and reader/exitable.rs:45–91

**Commits** · `2066cf8ba`

- exitable.rs L45 (`crates/lucene-search/src/reader/exitable.rs#L45`) · M79565, M79566, M79567, M79568, M79569

<a id="ordv-ordv-outer"></a>
## Ordv outer

Create a directory filter and wrap each leaf with a clone of the shared timeout handle. Leaf operations can borrow that predicate. Directory cache identity follows the inner reader.

Setup scales with leaf count. Sharing the checker does not imply shared document positions or per-cursor sampling counters.

**Compared paths** · ExitableDirectoryReader.java:53–79,945–969 and reader/exitable.rs:101–152

**Commits** · `2066cf8ba`, `2fb6707cd`

- exitable.rs L101 (`crates/lucene-search/src/reader/exitable.rs#L101`) · M79570, M79571, M79572, M79573, M79574, M79575

<a id="ordv-ordv-wrapping"></a>
## Ordv wrapping

Box a timeout-aware terms object or doc-values cursor for each present field. Binary advance checks the supplied target while numeric and sorted advance check the resulting document. Exact movement checks its target.

Java also handles singleton unwrapping. Wrapping itself does not move the cursor or test a deadline.

**Compared paths** · ExitableDirectoryReader.java:90–99,112–331 and reader/exitable.rs:156–202,388–430

**Commits** · `2066cf8ba`

- exitable.rs L156 (`crates/lucene-search/src/reader/exitable.rs#L156`) · M79576, M79577, M79578, M79579, M79580, M79581

<a id="ordv-ordv-point-vector"></a>
## Ordv point vector

Borrow the checker for point values and byte vectors. Initialize a per-vector-wrapper atomic threshold at zero. The filter advertises unchanged cache identity.

These factories cover value access. Nearest-neighbor search dispatch also depends on the leaf filter and availability of the segment reader.

**Compared paths** · ExitableDirectoryReader.java:82–88,99–109,352–359 and reader/exitable.rs:203–212,224–237

**Commits** · `2066cf8ba`

- exitable.rs L203 (`crates/lucene-search/src/reader/exitable.rs#L203`) · M79582, M79584, M79585

<a id="ordv-ordv-term-sampling"></a>
## Ordv term sampling

Obtain the inner plain or intersected terms cursor first, passing the DFA and starting term through, then construct the sampling wrapper with its initial check. Dictionary size is delegated.

Cursor construction precedes the first check. Java separately considers thread interruption. Reading metadata does not count as stepping through terms.

**Compared paths** · ExitableDirectoryReader.java:864–935 and reader/exitable.rs:251–269,312–339

**Commits** · `2066cf8ba`

- exitable.rs L251 (`crates/lucene-search/src/reader/exitable.rs#L251`) · M79586, M79587, M79588

