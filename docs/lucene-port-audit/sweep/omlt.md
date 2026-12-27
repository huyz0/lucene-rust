# More Like This and related search

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="omlt-omlt-ratio"></a>
## Omlt ratio

Scale reader maxDoc by signed percentage, divide by 100 before checked conversion to an i32 maximum frequency.

Normal reader counts fit the widened product. Rust saturates extreme custom reader products.

**Compared paths** · MoreLikeThis.java:405–407 and mlt.rs:249–254

**Commits** · `ec5be733e`

- mlt.rs L249 (`crates/lucene-search/src/mlt.rs#L249`) · M78457

<a id="omlt-omlt-input"></a>
## Omlt input

Document and map inputs resolve configured fields before collection. Texts accumulate into one per-field map. Field slices select the first matching entry and feed each value to analysis. Build the ranked query once per request.

Rust accepts strings for map values. Complexity depends on configured fields, matching values and tokens. No arbitrary Java object coercion.

**Compared paths** · MoreLikeThis.java:554–589,742–758 and mlt.rs:262–299

**Commits** · `ec5be733e`

- mlt.rs L262 (`crates/lucene-search/src/mlt.rs#L262`) · M78458, M78459, M78460

<a id="omlt-omlt-words"></a>
## Omlt words

Build the document or analyzed-text queue and pop at most the configured limit, returning words in heap removal order. Storage for results grows with retained words.

Document helper goes directly to retrieval. Automatic field discovery belongs to like_doc and like_fields.

**Compared paths** · MoreLikeThis.java:879–899,913–925 and mlt.rs:305–336

**Commits** · `ec5be733e`

- mlt.rs L305 (`crates/lucene-search/src/mlt.rs#L305`) · M78461, M78462, M78463

<a id="omlt-omlt-discovery"></a>
## Omlt discovery

Reuse configured field names or require the reader and visit indexed fields in leaf order. Retain first occurrences via membership checks in the accumulated name vector and cache it.

Order follows the leaf field descriptors. Linear lookup cost depends on distinct names seen so far.

**Compared paths** · MoreLikeThis.java:555–558,569–572, FieldInfos.java:241–249 and mlt.rs:339–358

**Commits** · `ec5be733e`

- mlt.rs L339 (`crates/lucene-search/src/mlt.rs#L339`) · M78464

<a id="omlt-omlt-clause-output"></a>
## Omlt clause output

Pop weakest retained score first, create SHOULD term queries, optionally scale scores relative to the first pop and stop at the clause cap. Build cost follows emitted term bytes and heap removal.

The denominator is the first popped retained score. No validation of arbitrary scoring inputs is assumed.

**Compared paths** · MoreLikeThis.java:592–617, BooleanQuery.java:74–86 and mlt.rs:362–383

**Commits** · `ec5be733e`

- mlt.rs L362 (`crates/lucene-search/src/mlt.rs#L362`) · M78465

<a id="omlt-omlt-ranking"></a>
## Omlt ranking

Limit heap by word count. Traverse field and word keys in modeled Java hash order, filter source and document frequencies, and compute classic TF times IDF. Strict improvement replaces the weakest entry.

Positive queue sizes use O(K) heap storage plus order vectors. The unknown-field-count fallback calls max_doc. Hash collision ordering depends on the modeled table.

**Compared paths** · MoreLikeThis.java:625–686 and mlt.rs:98–136,386–435

**Commits** · `ec5be733e`, `843b2efd6`

- mlt.rs L386 (`crates/lucene-search/src/mlt.rs#L386`) · M78466

<a id="omlt-omlt-document"></a>
## Omlt document

Locate a global document, open its vectors once, then inspect configured fields. Accumulate vector frequencies after filtering or fetch stored document values for analysis where a vector is unavailable.

Each missing vector may trigger its own stored document access. Rust decodes vector term bytes with lossy UTF-8.

**Compared paths** · MoreLikeThis.java:712–740,766–792 and mlt.rs:439–485

**Commits** · `ec5be733e`, `4c5e67d72`

- mlt.rs L439 (`crates/lucene-search/src/mlt.rs#L439`) · M78467

<a id="omlt-omlt-analysis"></a>
## Omlt analysis

Require analyzer, reset and consume each stream, increment the parsed count before noise filtering and take term-frequency attributes. Apply positive UTF-16 length bounds and exact stop-word membership.

The count resets for each text. UTF-16 length requires traversal of the Rust string.

**Compared paths** · MoreLikeThis.java:801–836,844–853 and mlt.rs:489–533

**Commits** · `ec5be733e`

- mlt.rs L489 (`crates/lucene-search/src/mlt.rs#L489`) · M78468, M78469

<a id="omlt-omlt-location"></a>
## Omlt location

Accumulate segment sizes until a half-open interval contains the requested ID. Return a borrowed segment and rebased local ID. Reject IDs outside all intervals.

Sequential segment lookup in this helper. Java composite readers keep starts for binary search.

**Compared paths** · BaseCompositeReader.java:116–136,262–267, ReaderUtil.java:48–68 and mlt.rs:537–552

**Commits** · `4c5e67d72`

- mlt.rs L537 (`crates/lucene-search/src/mlt.rs#L537`) · M78470

<a id="omlt-omlt-heap"></a>
## Omlt heap

Back the score queue with an item vector and one-based index heap. Size and top use direct access, additions and root replacements sift strictly by score and pop clones the selected record.

Heap operations take O(log K) plus cloning costs. Popped entries remain in the backing vector until queue release.

**Compared paths** · MoreLikeThis.java:929–956, PriorityQueue.java:79–103,187–194,218–236,258–272 and mlt.rs:561–594, intervals/iterators.rs:254–313

**Commits** · `ec5be733e`

- mlt.rs L561 (`crates/lucene-search/src/mlt.rs#L561`) · M78471, M78472, M78473, M78474, M78475, M78476

<a id="omlt-omlt-wrapper"></a>
## Omlt wrapper

Set defaults of 0.3 match fraction, one source occurrence, five terms and inherited minimum document frequency. Compare fields, text, thresholds, stop set and analyzer identity. Display original text and convert to an extended clause.

Debug rendering omits analyzer internals. Float comparison uses native Rust equality.

**Compared paths** · MoreLikeThisQuery.java:36–57,84–87,154–186 and mlt.rs:615–663,702–712

**Commits** · `ec5be733e`, `041d4c096`

- mlt.rs L615 (`crates/lucene-search/src/mlt.rs#L615`) · M78477, M78478, M78479, M78481, M78482

<a id="omlt-omlt-wrapper-rewrite"></a>
## Omlt wrapper rewrite

Create a reader-backed term selector, apply settings, analyze the specified field and set minimum SHOULD count by truncating the product of fraction and clause count. Negative queue sizes are rejected after analysis.

Rust converts the signed minimum to usize during rewrite. Configuration is copied into a temporary selector.

**Compared paths** · MoreLikeThisQuery.java:60–79 and mlt.rs:670–697

**Commits** · `ec5be733e`, `041d4c096`

- mlt.rs L670 (`crates/lucene-search/src/mlt.rs#L670`) · M78480

<a id="omlt-omlt-search-parts"></a>
## Omlt search parts

Construct disjunctions per part, combining groups and selecting positive minima by final clause count. Wrap parts as outer optional clauses. Display flattened words and embed as an extended search clause.

OpenSearch-specific layer over Lucene selection. Input is already analyzed and minimum tables come from the caller. The pinned core wrapper uses a single proportion.

**Compared paths** · MoreLikeThisQuery.java:60–87 and mlt_search.rs:73–97,180–203

**Commits** · `d7676c515`

- mlt_search.rs L73 (`crates/lucene-search/src/mlt_search.rs#L73`) · M78483, M78486, M78487

<a id="omlt-omlt-search-scores"></a>
## Omlt search scores

Use mask cardinality or leaf extent for live count. Require a field, choose the first greatest document frequency, filter frequencies and keep a bounded heap. Normalize optional boosts to first pop and cap emitted clauses per part.

OpenSearch group scoring takes reader-wide live count and maximum frequency across fields. The Lucene MoreLikeThis counterpart scores each field separately.

**Compared paths** · MoreLikeThis.java:592–675, BaseCompositeReader.java:152–161, SegmentReader.java:240–243 and mlt_search.rs:100–175, extended_query.rs:1572–1666

**Commits** · `d7676c515`

- mlt_search.rs L100 (`crates/lucene-search/src/mlt_search.rs#L100`) · M78484, M78485

<a id="omlt-omlt-search-test-tools"></a>
## Omlt search test tools

Open the fixture reader, construct group parameters, inspect nested Boolean clauses and boosts, and independently select the greatest field frequency using reader statistics and live document count.

The fixture oracle shares the Rust similarity calculation. It models group behavior, with no independent Java execution.

**Compared paths** · MoreLikeThis.java:625–675, MoreLikeThisQuery.java:60–79 and mlt_search_tests.rs:10–87

**Commits** · `d7676c515`

- mlt_search_tests.rs L10 (`crates/lucene-search/src/mlt_search_tests.rs#L10`) · M78488, M78489, M78490, M78491, M78492

<a id="omlt-omlt-search-test-selection"></a>
## Omlt search test selection

Read expectations for live totals with deletions, least-first top two words, source and index frequency gates and absent words. The tie fixture uses two equal copies of the same word.

Identical tied words cannot identify which input occurrence survived. This is test intent only.

**Compared paths** · MoreLikeThis.java:639–675 and mlt_search_tests.rs:90–177

**Commits** · `d7676c515`

- mlt_search_tests.rs L90 (`crates/lucene-search/src/mlt_search_tests.rs#L90`) · M78493, M78494, M78495

<a id="omlt-omlt-search-test-shape"></a>
## Omlt search test shape

Assert first-popped normalization with factor two, positive or zero minimum selection, multiple groups, missing-field errors, display and clause conversion.

Minimum tables and group errors apply to the Rust extension. No dynamic checks.

**Compared paths** · MoreLikeThis.java:592–617, MoreLikeThisQuery.java:76–87 and mlt_search_tests.rs:180–244

**Commits** · `d7676c515`

- mlt_search_tests.rs L180 (`crates/lucene-search/src/mlt_search_tests.rs#L180`) · M78496, M78497

<a id="omlt-omlt-search-test-execution"></a>
## Omlt search test execution

Compare wrapper totals and first hundred document IDs with a direct term query. Inspect rewrite shape for a part with three more groups than the clause cap.

The search fixture checks document IDs and totals. It does not compare exact scores or measure scaling.

**Compared paths** · MoreLikeThis.java:608–616, IndexSearcher.java:593–631 and mlt_search_tests.rs:247–288

**Commits** · `d7676c515`

- mlt_search_tests.rs L247 (`crates/lucene-search/src/mlt_search_tests.rs#L247`) · M78498, M78499

<a id="omlt-omlt-bits-index"></a>
## Omlt bits index

Binary search starts, moving forward over equal bases and returning the final duplicate on exact match, otherwise the predecessor. Below the first base return negative one.

O(log L) plus any run of equal bases. The final start is an end marker.

**Compared paths** · ReaderUtil.java:48–68 and multi_bits.rs:30–64

**Commits** · `b8afa45f8`

- multi_bits.rs L30 (`crates/lucene-search/src/multi_bits.rs#L30`) · M78500

<a id="omlt-omlt-bits-access"></a>
## Omlt bits access

Return no mask for entirely unmasked leaves. Otherwise collect borrowed masks and bases plus maxDoc. Route a global ID to the appropriate local mask, defaulting unmasked leaves to live. Derive length and emptiness from the terminal start.

Rust retains the composite wrapper for one masked leaf and handles invalid or truncated ranges as false. Java shortcuts the single leaf.

**Compared paths** · MultiBits.java:52–73,90–100,125–128 and multi_bits.rs:69–113

**Commits** · `b8afa45f8`

- multi_bits.rs L69 (`crates/lucene-search/src/multi_bits.rs#L69`) · M78501, M78502, M78503, M78504

<a id="omlt-omlt-bits-fixture"></a>
## Omlt bits fixture

Read assertions covering duplicate starts for an empty segment, absent and present masks, lower and upper boundary IDs, empty starts, length and a short mask.

Out-of-range and truncated-mask expectations describe Rust defensive behavior.

**Compared paths** · ReaderUtil.java:48–68, MultiBits.java:90–100 and multi_bits.rs:121–158

**Commits** · `b8afa45f8`

- multi_bits.rs L121 (`crates/lucene-search/src/multi_bits.rs#L121`) · M78505, M78506

<a id="omlt-omlt-indexed-fields"></a>
## Omlt indexed fields

Filter leaf field descriptors by index options, gather owned names, sort and remove adjacent duplicates. The resulting list is ordered and unique.

Workspace follows all indexed leaf-field occurrences before deduplication. Java returns a collection with unspecified order.

**Compared paths** · FieldInfos.java:241–249 and multi_terms.rs:36–53

**Commits** · `2066cf8ba`

- multi_terms.rs L36 (`crates/lucene-search/src/multi_terms.rs#L36`) · M78689

<a id="omlt-omlt-composite-open"></a>
## Omlt composite open

Return the underlying terms directly for a one-leaf reader. For multiple leaves retain available terms with base IDs, returning none if absent throughout. Intersect frequency, offset and position availability. Payloads require all positions and any payload source.

O(L) visits and storage for contributing leaves. Valid composite construction assumes at least one contributor.

**Compared paths** · MultiTerms.java:45–94 and multi_terms.rs:67–106

**Commits** · `2066cf8ba`

- multi_terms.rs L67 (`crates/lucene-search/src/multi_terms.rs#L67`) · M78690, M78691

<a id="omlt-omlt-composite-cursors"></a>
## Omlt composite cursors

Open ordinary or DFA-intersecting enumerators per leaf with the same start term. Create unpositioned subentries with base IDs and empty merge state. Propagate opening failures.

Initialization stores O(L) cursors. Java reset primes its queue here. Later Rust traversal is outside these declarations.

**Compared paths** · MultiTerms.java:138–152,181–196, MultiTermsEnum.java:87–112 and multi_terms.rs:108–148

**Commits** · `2066cf8ba`, `d9bd921b1`

- multi_terms.rs L108 (`crates/lucene-search/src/multi_terms.rs#L108`) · M78692, M78693, M78694

<a id="omlt-omlt-composite-statistics"></a>
## Omlt composite statistics

Report unknown union size with negative one. Sum total term frequencies and document frequencies independently across all contributors using saturating addition.

No union traversal for these statistics. O(L) calls plus the cost of each underlying statistic. Assumes supported leaf totals.

**Compared paths** · MultiTerms.java:198–223 and multi_terms.rs:154–168

**Commits** · `2066cf8ba`

- multi_terms.rs L154 (`crates/lucene-search/src/multi_terms.rs#L154`) · M78695, M78696, M78697

