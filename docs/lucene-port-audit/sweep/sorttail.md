# Field ranking and count shortcuts

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="sorttail-ordinal-comparison"></a>
## Ordinal comparison

Same-reader comparison uses ordinal subtraction. An absent boundary uses the preceding insertion position and distinguishes equality to that predecessor from equality to the key. Dense reads translate the missing sentinel first.

The quick path needs a dense column. Other readers retain per-document ordinal selection.

**Compared paths** · top_field.rs:3098–3162 and TermOrdValComparator.java:313–399

**Commits** · `766cd4aa9`, `b658a5c64`

- top_field.rs L3098 (`crates/lucene-search/src/top_field.rs#L3098`) · M82295, M82296, M82297, M82298, M82299

<a id="sorttail-pending-keys"></a>
## Pending keys

Before slots from another reader intervene Rust can hold pending ordinals and resolve surviving keys in ordinal order. Java copies the term at slot copy time. A negative lookup maps to the preceding ordinal by negation minus two.

Sorting K survivors costs up to O(K log K). Churn can save lookups and byte copies. Mixed readers need actual keys.

**Compared paths** · top_field.rs:3165–3224 and TermOrdValComparator.java:313–399

**Commits** · `ac15621cb`, `b658a5c64`

- top_field.rs L3165 (`crates/lucene-search/src/top_field.rs#L3165`) · M82300, M82301, M82302

<a id="sorttail-competitive-strings"></a>
## Competitive strings

After the threshold and a bottom, direction and the page key delimit competitive ordinals. A single key can omit ties. Rust narrows an existing union, seeks the first term for a bounded postings union or uses the skipper. Wide ranges can use documents with values.

Skipping needs a proof for missing values. Sparse missing-first columns without a top boundary can disable the shortcut. Clustering and vocabulary width affect the benefit.

**Compared paths** · top_field.rs:3229–3408,3672 and TermOrdValComparator.java:408–490

**Commits** · `15b7bc82c`, `dfdea3ca9`

- top_field.rs L3229 (`crates/lucene-search/src/top_field.rs#L3229`) · M82303, M82304, M82305

<a id="sorttail-dictionary"></a>
## Dictionary

Doc values and in-memory sorted terms provide counts, ordinal lookup and negative insertion points. Rust translates store errors and returns owned term bytes.

Binary search cost depends on common prefixes. Returning a term costs its byte length.

**Compared paths** · top_field.rs:3434–3498 and SortedDocValues.java lookupTerm, lookupOrd

**Commits** · `2776af8a5`

- top_field.rs L3434 (`crates/lucene-search/src/top_field.rs#L3434`) · M82306, M82307, M82308, M82309

<a id="sorttail-open-strings"></a>
## Open strings

Ordinary opening distinguishes absent and incompatible types and selects single or multi-valued views. The optional ID path assigns a first ordinal per document from postings, decodes the vocabulary, sorts decoded terms, reranks and stores offsets. It disables ordinary pruning on that view.

The extension needs an i32 per physical document plus decoded terms and temporary ordering. Cache hits can amortize it. Ordinary sorted doc values avoid uninversion.

**Compared paths** · top_field.rs:3504–3717 and TermOrdValComparator.java, SortedSetSelector.java

**Commits** · `2776af8a5`, `dfdea3ca9`

- top_field.rs L3504 (`crates/lucene-search/src/top_field.rs#L3504`) · M82310, M82311

<a id="sorttail-leaf-comparison"></a>
## Leaf comparison

The leaf memoizes scores by document, obtains global document keys and delegates string, byte and custom comparisons. Bottom and page comparisons stop at the first difference. Custom comparators can reject directly.

Ties expose secondary key and scoring costs. Zero comparisons still need a document-order rule.

**Compared paths** · top_field.rs:4062–4174 and MultiLeafFieldComparator.java, TopFieldCollector.java:275–278

**Commits** · `4769ffd88`, `1ee67dcd9`

- top_field.rs L4062 (`crates/lucene-search/src/top_field.rs#L4062`) · M82313, M82314, M82315, M82316, M82317, M82318

<a id="sorttail-slot-state"></a>
## Slot state

Copy visits all keys, reuses byte storage and updates custom slots. Bottom changes propagate to each comparator. Only the leading comparator receives the threshold signal and drives document, numeric or term competition.

A selective trailing key cannot independently authorize skipping.

**Compared paths** · top_field.rs:4176–4282 and MultiLeafFieldComparator.java

**Commits** · `1ee67dcd9`, `15b7bc82c`

- top_field.rs L4176 (`crates/lucene-search/src/top_field.rs#L4176`) · M82319, M82320, M82321, M82322

<a id="sorttail-quick-rejection"></a>
## Quick rejection

Full eligible collectors can reject inline from dense ordinals, numeric or custom comparisons and resolve ties with secondary keys. Rejected hits still count. Finish resolves pending strings before crossing leaves.

Early termination, minimum scores and threshold transitions restrict this shortcut. Repeated ties can require the general comparison path.

**Compared paths** · top_field.rs:4291–4409 and TopFieldCollector.java:93–129

**Commits** · `4769ffd88`, `e6d623afb`

- top_field.rs L4291 (`crates/lucene-search/src/top_field.rs#L4291`) · M82323, M82324, M82325, M82326, M82327

<a id="sorttail-batch-rejection"></a>
## Batch rejection

Run and batch methods prove a rejectable prefix. A single numeric key can reject before the paging boundary while filling. Live bits, threshold transitions and unsupported cases limit skipping. visits_all reports whether collection needs the whole stream.

Savings depend on long losing runs. A zero-length rejection hands progress back to the caller. Its look-ahead cost is separate.

**Compared paths** · top_field.rs:4416–4559 and TopFieldCollector.java:262–282

**Commits** · `bbdb8ce56`, `0d738cf40`, `e6d623afb`

- top_field.rs L4416 (`crates/lucene-search/src/top_field.rs#L4416`) · M82328, M82329, M82330, M82331

<a id="sorttail-ranking"></a>
## Ranking

Collection counts matches, checks page key and document tie, fills slots and replaces the bottom for a competitive hit. After threshold an eligible collector can terminate early or raise its score floor monotonically.

Arrival order matters for equal keys across leaves. Publishing a floor depends on how the bulk adapter interprets equality.

**Compared paths** · top_field.rs:4577–4697 and TopFieldCollector.java:93–129,262–282,380–386

**Commits** · `1ee67dcd9`

- top_field.rs L4577 (`crates/lucene-search/src/top_field.rs#L4577`) · M82333, M82334, M82335, M82336, M82337

<a id="sorttail-score-adapters"></a>
## Score adapters

The tracking collector records maxima across accepted hits even after ranking ends and publishes no pruning score. The ordinary adapter propagates errors and chooses mode from the collector. Its general adjustment preserves ties through the bulk conversion.

A score-only page after a cursor with threshold equal to page size has a separate positive-floor adjustment. EX75 traces the combined conversions.

**Compared paths** · top_field.rs:4711–4793, bulk_scorer.rs:165–169 and TopFieldCollector.java:380–386

**Commits** · `eb22c251e`, `c987bfd44`

- top_field.rs L4711 (`crates/lucene-search/src/top_field.rs#L4711`) · M82338, M82339, M82340, M82341, M82342, M82343, M82344

<a id="sorttail-entry-and-slices"></a>
## Entry and slices

Entry points route tracking, statistics overrides and minimum scores. Sliced collection validates arguments, shares global statistics and may select newest-N. Ordinary slices sort leaf indices before local ranking and merge.

A single descending slice is preserved for time-series visitation. Tracking, zero K and ordinary single-slice requests route separately.

**Compared paths** · top_field.rs:4806–4902,5003–5114 and IndexSearcher.java:1016–1044

**Commits** · `1ee67dcd9`, `336a968c9`, `f29929a35`

- top_field.rs L4806 (`crates/lucene-search/src/top_field.rs#L4806`) · M82345, M82346, M82347, M82349, M82350

<a id="sorttail-merge-order"></a>
## Merge order

Merge reconstructs score bits and applies direction and missing-value rules to numeric and string keys. Custom comparators are prepared once. Final equality falls back to document id.

A custom comparison that could not be prepared can behave as equality. Valid construction and consistent ordering across slices are preconditions.

**Compared paths** · top_field.rs:5118–5189 and TopDocs.java:127–168

**Commits** · `db6423472`

- top_field.rs L5118 (`crates/lucene-search/src/top_field.rs#L5118`) · M82351, M82352, M82353

<a id="sorttail-statistics-and-rewrite"></a>
## Statistics and rewrite

Score-dependent sorting and tracking request global scoring statistics. Other routes can use function-only preparation. Singleton MUST with minimum zero or SHOULD with minimum at most one can unwrap. Leaf context carries shared state into the segment loop.

Score statistics and globally selected expansion terms are separate obligations. EX72 covers sorted fuzzy searches.

**Compared paths** · top_field.rs:5195–5208,5255–5287 and IndexSearcher.java createWeight, BooleanQuery.java rewrite

**Commits** · `fc18e364b`, `3fc8e43d9`, `2d9a8f454`

- top_field.rs L5195 (`crates/lucene-search/src/top_field.rs#L5195`) · M82354, M82356, M82357, M82358

<a id="sorttail-count-metadata"></a>
## Count metadata

Without deletions a term count can use document frequency. Masked terms use collection. Match-all uses physical size or the mask population count.

Deletion density changes cost. Metadata alone cannot answer a masked term intersection.

**Compared paths** · weight_count.rs:66–119 and TermQuery.java count, MatchAllDocsQuery.java count

**Commits** · `074781688`

- weight_count.rs L66 (`crates/lucene-search/src/weight_count.rs#L66`) · M82771, M82772, M82773

<a id="sorttail-count-bits"></a>
## Count bits

Bit-sliced threshold comparison starts at the lowest set threshold bit, intersects at each one and unions at each zero before returning scratch storage. Rust estimates bitmap admission against 16 MiB.

Cost grows with bitmap width and vote planes. Byte-rounded admission need not equal allocated word capacity.

**Compared paths** · weight_count.rs:362–395 and BooleanWeight.java count

**Commits** · `6d59695a0`, `0ed2584b6`

- weight_count.rs L362 (`crates/lucene-search/src/weight_count.rs#L362`) · M82780, M82781

<a id="sorttail-count-union"></a>
## Count union

The union collector counts single documents and pre-counted blocks with saturating addition under CompleteNoScores. Eligibility includes prefix, wildcard, regex and term sets.

Fuzzy selection is outside this shortcut. Counting requires distinct matching documents across terms.

**Compared paths** · weight_count.rs:441–480 and TotalHitCountCollector.java, MultiTermQuery.java

**Commits** · `0ed2584b6`

- weight_count.rs L441 (`crates/lucene-search/src/weight_count.rs#L441`) · M82783, M82784, M82785, M82786

