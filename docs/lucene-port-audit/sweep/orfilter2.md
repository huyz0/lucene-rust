# Reader adapters

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="orfilter2-orfilter2_postings"></a>
## Orfilter2 postings

Forward advance, cost, frequency, position, offsets and optional payload to the wrapped postings cursor. The wrapper borrows payload bytes and carries no second position cursor.

Constant wrapper work. The same scalar methods underpin the inherited bulk defaults in both languages.

**Compared paths** · reader/filter.rs:628–651 ↔ FilterLeafReader.java:277–313

**Commits** · `2066cf8ba`

- filter.rs L628 (`crates/lucene-search/src/reader/filter.rs#L628`) · M79749, M79750, M79751, M79752, M79753, M79754, M79755

<a id="orfilter2-orfilter2_scalar"></a>
## Orfilter2 scalar

Forward the current long by value and binary bytes by reference. Neither accessor moves the document cursor or copies the binary value.

Requires a positioned underlying reader. No extra presence check in either wrapper.

**Compared paths** · reader/filter.rs:687–701 ↔ FilterNumericDocValues.java:61–62, FilterBinaryDocValues.java:62–63

**Commits** · `2066cf8ba`

- filter.rs L687 (`crates/lucene-search/src/reader/filter.rs#L687`) · M79756, M79757

<a id="orfilter2-orfilter2_sorted"></a>
## Orfilter2 sorted

Forward current ordinal, lookup by ordinal, value count and lookup by key to the same sorted reader. The key lookup uses that reader's implementation even when it has a specialized dictionary seek.

One delegated call each. Rust ordinal lookup returns an owned byte vector with cost dependent on the reader.

**Compared paths** · reader/filter.rs:711–722 ↔ FilterSortedDocValues.java:42–58

**Commits** · `2066cf8ba`

- filter.rs L711 (`crates/lucene-search/src/reader/filter.rs#L711`) · M79758, M79759, M79760, M79761

<a id="orfilter2-orfilter2_plural"></a>
## Orfilter2 plural

Read the underlying per-document count and next numeric value or ordinal. Forward optional borrowed slices of remaining entries through the wrapper, preserving the underlying batch capability.

Java exposes scalar next and count methods here. Rust bulk support depends on the inner cursor.

**Compared paths** · reader/filter.rs:732–758 ↔ FilterSortedNumericDocValues.java:40–46, FilterSortedSetDocValues.java:42–48

**Commits** · `2066cf8ba`, `2fb6707cd`

- filter.rs L732 (`crates/lucene-search/src/reader/filter.rs#L732`) · M79762, M79763, M79764, M79765, M79766, M79767

<a id="orfilter2-orfilter2_set_lookup"></a>
## Orfilter2 set lookup

Pass 64-bit ordinal lookup, dictionary size and key lookup directly through the sorted-set wrapper. Preserves the ability to seek the term dictionary directly.

One dispatch per request. Cost of decoding an owned key remains with the inner lookup.

**Compared paths** · reader/filter.rs:759–767 ↔ FilterSortedSetDocValues.java:52–63

**Commits** · `2066cf8ba`, `01ce80dd9`

- filter.rs L759 (`crates/lucene-search/src/reader/filter.rs#L759`) · M79768, M79769, M79770

<a id="orfilter2-orfilter2_filter_init"></a>
## Orfilter2 filter init

The filter supplies a five-way acceptance result. The iterator starts with either a seek or a sequential step. Its optional initial target is owned by the wrapper, passed to the filter once, and returned unchanged by the default implementation.

Rust exposes the filter by reference. A custom seek policy must supply advancing targets.

**Compared paths** · reader/filtered_terms_enum.rs:37–82 ↔ FilteredTermsEnum.java:51–122

**Commits** · `2066cf8ba`

- filtered_terms_enum.rs L37 (`crates/lucene-search/src/reader/filtered_terms_enum.rs#L37`) · M79771, M79772, M79773, M79774, M79775

<a id="orfilter2-orfilter2_filter_step"></a>
## Orfilter2 filter step

Select seekCeil or next, update the actual term and run the predicate. Yes returns a term, No loops and End stops. The two seek variants switch the next transition to a seek. Rust reuses a growable actual-term buffer and Java tracks a BytesRef reference.

Work includes rejected candidates and in Rust the bytes copied into scratch. The Java increasing-target check is an assertion.

**Compared paths** · reader/filtered_terms_enum.rs:91–135 ↔ FilteredTermsEnum.java:223–268

**Commits** · `2066cf8ba`, `2fb6707cd`

- filtered_terms_enum.rs L91 (`crates/lucene-search/src/reader/filtered_terms_enum.rs#L91`) · M79777, M79778

<a id="orfilter2-orfilter2_no_seeks"></a>
## Orfilter2 no seeks

Reject external ceiling, exact byte, ordinal and state seeks with one unsupported-operation error path. Only the filtering loop drives internal seeks.

Forward-only contract. The underlying reader may itself accept all these seeks.

**Compared paths** · reader/filtered_terms_enum.rs:84–86,141–159 ↔ FilteredTermsEnum.java:155–186,210–211

**Commits** · `2066cf8ba`, `d9611e379`

- filtered_terms_enum.rs L84 (`crates/lucene-search/src/reader/filtered_terms_enum.rs#L84`) · M79776, M79780, M79781, M79782, M79784

<a id="orfilter2-orfilter2_current"></a>
## Orfilter2 current

Once accepted, read the current term, state, frequencies, postings, impacts and ordinal from the wrapped cursor with the original flags. No additional dictionary seek.

Reader support and costs, including any materialization of postings, are inherited.

**Compared paths** · reader/filtered_terms_enum.rs:137–139,153–155,161–179 ↔ FilteredTermsEnum.java:135–146,190–218

**Commits** · `2066cf8ba`, `d9611e379`

- filtered_terms_enum.rs L137 (`crates/lucene-search/src/reader/filtered_terms_enum.rs#L137`) · M79779, M79783, M79785, M79786, M79787, M79788, M79789

<a id="orfilter2-orfilter2_dfa"></a>
## Orfilter2 dfa

Exclude the supplied start term after an initial ceiling seek. Reuse DFA states for a shared prefix. Accepting or viable nonfinal states continue sequentially. For a dead transition, backtrack for a greater live sibling, queue its prefix as a seek, or finish if none exists.

Rust keeps previous bytes and a state path. Java also uses automaton-generated seeks on accept and reject outside linear regions and may precheck a common suffix.

**Compared paths** · reader/filtered_terms_enum.rs:195–241, lucene-codecs/src/automaton.rs:220–282 ↔ Terms.java:64–94, AutomatonTermsEnum.java:79–146,195–240,262–337

**Commits** · `2066cf8ba`

- filtered_terms_enum.rs L195 (`crates/lucene-search/src/reader/filtered_terms_enum.rs#L195`) · M79790, M79791, M79792

<a id="orfilter2-orfilter2_dfa_access"></a>
## Orfilter2 dfa access

Use the filtering cursor for stepping and current-term access, statistics, postings, impacts, ordinal and term state. Ceiling and saved-state seeks reach its unsupported branch.

The Java automaton class inherits the same cursor interface. Per-term work comes from the filtering loop and backing enum.

**Compared paths** · reader/filtered_terms_enum.rs:245–274 ↔ AutomatonTermsEnum.java:48, FilteredTermsEnum.java:135–146,175–218,223–268

**Commits** · `2066cf8ba`, `2fb6707cd`, `eb19dcc11`, `d9611e379`

- filtered_terms_enum.rs L245 (`crates/lucene-search/src/reader/filtered_terms_enum.rs#L245`) · M79793, M79794, M79795, M79796, M79797, M79798, M79799, M79800, M79801, M79802

<a id="orfilter2-orfilter2_hooks"></a>
## Orfilter2 hooks

Default hooks return the input unchanged, decline reordering and supply no extra diagnostics or block-root field. Constant work with no merge-sized tables.

The numeric block-root hook extends the Java block guard for configured nested indexes. Writer policy decides reorder eligibility.

**Compared paths** · reader/merge_readers.rs:40–65 ↔ MergePolicy.java:293–323, IndexWriter.java:5672–5685

**Commits** · `2066cf8ba`, `f67a6ae4b`, `ba430d63a`

- merge_readers.rs L40 (`crates/lucene-search/src/reader/merge_readers.rs#L40`) · M79803, M79804, M79805, M79806

<a id="orfilter2-orfilter2_merge_views"></a>
## Orfilter2 merge views

Wrap every source, then for nonempty eligible merges ask for a mapping over the composite view. A supplied permutation produces local-to-new ID vectors using cumulative maxDoc bases plus one sorted composite. Java installs per-reader mapping functions over the DocMap.

Rust computes one mapped ID per source document including deletions. Requires a correctly sized map. The caller supplies the reorder guard.

**Compared paths** · reader/merge_readers.rs:88–122, reader/sorting.rs:50–96,217–249 ↔ IndexWriter.java:5622–5625,5666–5704, SortingCodecReader.java:427–435

**Commits** · `2066cf8ba`

- merge_readers.rs L88 (`crates/lucene-search/src/reader/merge_readers.rs#L88`) · M79807

<a id="orfilter2-orfilter2_hook_adapter"></a>
## Orfilter2 hook adapter

Store the shared hooks and use a fixed debug label. Delegate the block-root name and expose only the reorder operation to preparation after sources were already wrapped.

One wrapper call per input even for stateful hooks. Rust adapts two crates with separate reader and policy traits.

**Compared paths** · reader/merge_readers.rs:125–154 ↔ MergePolicy.java:293–319, IndexWriter.java:5622–5625,5674–5685

**Commits** · `3c04f441d`, `62640352d`, `ba430d63a`

- merge_readers.rs L128 (`crates/lucene-search/src/reader/merge_readers.rs#L128`) · M79808, M79809, M79810, M79811

<a id="orfilter2-orfilter2_merge_writer"></a>
## Orfilter2 merge writer

Open the source commit in order, wrap each input and preserve its live mask. Request diagnostics using the reorder result. If reordered, walk local maps to reconstruct a global new-to-old vector. Convert errors to messages at the trait boundary.

Work includes opening the sources, cloning live masks and linear map inversion where applicable. The Rust writer interface transfers visibility, order and diagnostics only. Java passes wrapped readers to the merger.

**Compared paths** · reader/merge_readers.rs:156–211, lucene-index/src/merge_policy/api.rs:163–201 ↔ IndexWriter.java:5610–5625,5666–5717

**Commits** · `3ba33e9a8`, `3c04f441d`, `62640352d`, `f67a6ae4b`

- merge_readers.rs L156 (`crates/lucene-search/src/reader/merge_readers.rs#L156`) · M79812

<a id="orfilter2-orfilter2_disi"></a>
## Orfilter2 disi

The cursor starts at minus one, advances forward and ends at maximum signed int. The default bitset fill starts with the current document, setting doc minus offset until the first ID at or beyond the exclusive bound.

One next call per included document. Caller supplies a positioned cursor and enough bits. Offset check is unconditional in Rust.

**Compared paths** · reader/mod.rs:86–115 ↔ DocIdSetIterator.java:111–163,184–210

**Commits** · `2066cf8ba`, `eb19dcc11`

- mod.rs L86 (`crates/lucene-search/src/reader/mod.rs#L86`) · M79813, M79814, M79815, M79816, M79817

<a id="orfilter2-orfilter2_positions"></a>
## Orfilter2 positions

The ordered Rust variants from Positions through All imply position access. Java encodes the same implication in flag bits. The cursor specifies current frequency, next position, last offsets and optional payload.

Interface and flag test only. Unavailable positions and offsets use minus one. Storage and decoding are implementation-specific.

**Compared paths** · reader/mod.rs:138–159 ↔ PostingsEnum.java:34–100

**Commits** · `2066cf8ba`

- mod.rs L138 (`crates/lucene-search/src/reader/mod.rs#L138`) · M79818, M79819, M79820, M79821, M79822, M79823

<a id="orfilter2-orfilter2_batch"></a>
## Orfilter2 batch

Clear two reusable vectors and append up to sixteen current and subsequent IDs below the bound with frequencies converted to floating point. Leave the cursor just past the batch.

Same scalar default limit as Java, whose buffer stores a separate size. Specialized search decoders can use other paths.

**Compared paths** · reader/mod.rs:165–176 ↔ PostingsEnum.java:134–144

**Commits** · `240c10cf7`

- mod.rs L165 (`crates/lucene-search/src/reader/mod.rs#L165`) · M79824

<a id="orfilter2-orfilter2_impacts"></a>
## Orfilter2 impacts

Specify shallow positioning of the impact source and access to competitive frequency and norm pairs by level. Rust returns the boundary directly on shallow advance and an owned level vector on request.

Trait declarations only. Java exposes boundaries through Impacts. Actual level counts and costs depend on implementation.

**Compared paths** · reader/mod.rs:194–196 ↔ ImpactsEnum.java:24–27, ImpactsSource.java:39–49

**Commits** · `2066cf8ba`

- mod.rs L194 (`crates/lucene-search/src/reader/mod.rs#L194`) · M79825, M79826

<a id="orfilter2-orfilter2_arrays"></a>
## Orfilter2 arrays

Take ownership of document IDs, frequencies and optional per-document position lists after checking outer lengths. Initialize both iteration cursors and allow consuming extraction of all arrays. Transfers are constant time.

Rust storage adapter for a postings cursor. Assumes ascending documents. Construction checks outer lengths only and excludes upstream decoding work.

**Compared paths** · reader/mod.rs:218–243 ↔ PostingsEnum.java:72–100, Lucene104PostingsReader.java:261–269

**Commits** · `2066cf8ba`

- mod.rs L218 (`crates/lucene-search/src/reader/mod.rs#L218`) · M79827, M79828

