# Java reader management and sort selectors

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="jmanager-rescore_topn_identity"></a>
## Rescore topn identity

Both reject a nonpositive limit and retain the inner query, values source and N. Java delegates visits to the inner query and uses source equality. Rust uses Arc pointer identity, includes that pointer in the rewrite key and renders the source description.

Separate source instances need not imply identical query identity.

**Compared paths** · RescoreTopNQuery.java:49–56,102–134, rescorer.rs:778–809,1060–1071, query_visitor.rs:509–585

**Commits** · `b50ad70cb`, `3953a0eba`

- RescoreTopNQuery.java L49 (`java/core/src/java/org/apache/lucene/search/RescoreTopNQuery.java#L49`) · M21184, M21187, M21188, M21189, M21190

<a id="jmanager-rescore_topn_rewrite"></a>
## Rescore topn rewrite

Java rewrites the values producer and inner query then iterates unfiltered scorer matches into a bounded queue. Rust prepares the inner query, collects scored matches per leaf including deletions, supplies optional score access to the original source, inserts global IDs with zero for missing values and orders survivors by ID.

N bounds the winners. The Rust intermediate list scales with matches in one leaf. Score access depends on the source.

**Compared paths** · RescoreTopNQuery.java:58–100, rescorer.rs:823–849,1108–1155,1192–1208, index_searcher.rs:1064–1104

**Commits** · `b50ad70cb`, `db6423472`, `3953a0eba`

- RescoreTopNQuery.java L58 (`java/core/src/java/org/apache/lucene/search/RescoreTopNQuery.java#L58`) · M21185, M21186

<a id="jmanager-rescore_topn_vector_sources"></a>
## Rescore topn vector sources

The full-precision factory supplies a field and target, and the late-interaction factory supplies query vectors and a similarity function. Both bind those producers to the same N-limited query form.

Construction is separate from per-document vector retrieval. Rust needs a vector-capable values context when evaluating them.

**Compared paths** · RescoreTopNQuery.java:146–151,169–178, rescorer.rs:1073–1104, values_source.rs:1342–1367,1608–1632

**Commits** · `b50ad70cb`

- RescoreTopNQuery.java L146 (`java/core/src/java/org/apache/lucene/search/RescoreTopNQuery.java#L146`) · M21191, M21192

<a id="jmanager-rescorer_trait"></a>
## Rescorer trait

Both define reranking of first-pass hits to a requested size and explanation for one global ID with its first-pass explanation. Rust passes a values context and propagates errors through Result.

These abstract declarations impose no particular heap, score combination or traversal strategy.

**Compared paths** · Rescorer.java:42–47, rescorer.rs:37–54

**Commits** · `b50ad70cb`

- Rescorer.java L42 (`java/core/src/java/org/apache/lucene/search/Rescorer.java#L42`) · M21193, M21194

<a id="jmanager-score_doc_model"></a>
## Score doc model

Java ScoreDoc and Rust ShardScoreDoc carry document ID, floating score and a shard index defaulting to minus one. Rust also uses a shorter leaf hit type. Java provides an explicit diagnostic string and Rust derives Debug.

These constructors do not sort hits or resolve ties.

**Compared paths** · ScoreDoc.java:39–54, top_docs.rs:28–55, collector.rs:379–387

**Commits** · `c03f0737b`, `eb76a889c`

- ScoreDoc.java L39 (`java/core/src/java/org/apache/lucene/search/ScoreDoc.java#L39`) · M21208, M21209, M21210

<a id="jmanager-scorer_msm_estimate"></a>
## Scorer msm estimate

Both sum the cheapest n minus minimum-should-match plus one costs. Java keeps a bounded max-heap. Rust partitions a disposable slice with select_nth_unstable_by and sums the retained prefix with saturation.

The Rust iterator entry collects all costs while a mutable-slice caller can reuse its storage. Costs are assumed nonnegative.

**Compared paths** · ScorerUtil.java:38–61, bulk_scorer.rs:1668–1699, exec/wand.rs:67–71

**Commits** · `774c47c43`

- ScorerUtil.java L38 (`java/core/src/java/org/apache/lucene/search/ScorerUtil.java#L38`) · M21224, M21225

<a id="jmanager-scorer_dispatch"></a>
## Scorer dispatch

Java leaves common impacts iterators and term scorers unwrapped and normalizes uncommon receiver classes with filters. Rust uses the generic BulkLeg interface with dedicated TermLeg and boxed scorer paths.

These choices affect dispatch overhead. They do not establish relative throughput.

**Compared paths** · ScorerUtil.java:69–87, bulk_scorer.rs:229–256,881–944, exec/bulk.rs:1647–1651

**Commits** · `7867edc49`

- ScorerUtil.java L69 (`java/core/src/java/org/apache/lucene/search/ScorerUtil.java#L69`) · M21226, M21227

<a id="jmanager-scorer_live_bits"></a>
## Scorer live bits

Java preserves null and standard fixed, dense or sparse live masks, wrapping unfamiliar Bits and forwarding get and length. Rust accepts an optional borrowed fixed live mask on the term window.

Membership work is separate from deletion-mask construction.

**Compared paths** · ScorerUtil.java:95–124, bulk_scorer.rs:1310–1331

**Commits** · `7867edc49`

- ScorerUtil.java L95 (`java/core/src/java/org/apache/lucene/search/ScorerUtil.java#L95`) · M21228, M21229, M21230, M21231

<a id="jmanager-scorer_competitive_filter"></a>
## Scorer competitive filter

Both subtract remaining score bounds, walk downward by a float ULP while the widened upper sum can still round to the threshold, and compact candidates only for a positive cutoff. Rust uses a stable compact_by_score primitive.

Compaction visits the buffered candidates. The cutoff depends on the number of scorers and floating-point boundaries.

**Compared paths** · ScorerUtil.java:135–168, bulk_scorer.rs:182–227

**Commits** · `7867edc49`, `7aa95ff72`

- ScorerUtil.java L135 (`java/core/src/java/org/apache/lucene/search/ScorerUtil.java#L135`) · M21232, M21233

<a id="jmanager-scorer_clause_accumulation"></a>
## Scorer clause accumulation

Required clauses intersect in place, adding scores and shrinking the candidate list. Optional clauses add at matching IDs without dropping candidates. Rust also probes cheap exact membership and restores the iterator at the last target after misses.

Both rely on ordered candidates. Cost is a pass over the buffer plus advances and matching score calls.

**Compared paths** · ScorerUtil.java:177–215, bulk_scorer.rs:1252–1308

**Commits** · `7aa95ff72`, `eb203eb0e`

- ScorerUtil.java L177 (`java/core/src/java/org/apache/lucene/search/ScorerUtil.java#L177`) · M21234, M21235

<a id="jmanager-scoring_rewrite_builder"></a>
## Scoring rewrite builder

Java collects distinct terms reader-wide, orders them, emits boosted SHOULD clauses with term states and optionally wraps the Boolean query in ConstantScore. Rust uses ordered term keys, summed frequencies and term queries for supported unit-boost sources.

The distinct-term cap is checked when registering terms. Source-specific boosts are outside this grouping.

**Compared paths** · ScoringRewrite.java:53–77,89–124, exec/extended.rs:2569–2657, multi_segment.rs:981–992

**Commits** · `f272cb854`

- ScoringRewrite.java L53 (`java/core/src/java/org/apache/lucene/search/ScoringRewrite.java#L53`) · M21236, M21237, M21238, M21239, M21240, M21241, M21242

<a id="jmanager-scoring_rewrite_collection"></a>
## Scoring rewrite collection

Java attaches the boost attribute to each terms enum, hashes bytes, registers additional leaf states for duplicates and checks the cap only on new terms. Rust feeds per-leaf expansions into a BTreeMap of cumulative frequencies.

Rust term insertion has logarithmic map cost. Enumerated terms in one leaf can outnumber distinct terms retained under the cap.

**Compared paths** · ScoringRewrite.java:134–165, exec/extended.rs:2405–2437,2578–2611

**Commits** · `f272cb854`

- ScoringRewrite.java L134 (`java/core/src/java/org/apache/lucene/search/ScoringRewrite.java#L134`) · M21243, M21244

<a id="jmanager-scoring_rewrite_arrays"></a>
## Scoring rewrite arrays

Java aligns boost and term-state arrays to the byte-start ordinals, oversizes when growing, preserves entries and drops array references on clear. Rust stores owned term bytes and frequency pairs in a map plus the leaf expansion vector.

Temporary byte and state storage depends on vocabulary size and term length.

**Compared paths** · ScoringRewrite.java:173–206, exec/extended.rs:2405–2419,2582–2611

**Commits** · `f272cb854`

- ScoringRewrite.java L173 (`java/core/src/java/org/apache/lucene/search/ScoringRewrite.java#L173`) · M21245, M21246, M21247, M21248

<a id="jmanager-searcher_factory"></a>
## Searcher factory

Java constructs an IndexSearcher, checks identity against the supplied reader and releases the reader on failure. Rust transfers reader ownership to the factory and its default returns that reader as the searcher. The factory exposes the reader used for later refresh.

A custom factory is contractually responsible for wrapping the supplied reader. Rust gives it the prior searcher on refresh.

**Compared paths** · SearcherFactory.java:60–63, SearcherManager.java:248–270, reference_manager.rs:233–271,316–337,397–416

**Commits** · `387fac0d5`

- SearcherFactory.java L60 (`java/core/src/java/org/apache/lucene/search/SearcherFactory.java#L60`) · M21249
- SearcherManager.java L248 (`java/core/src/java/org/apache/lucene/search/SearcherManager.java#L248`) · M21274

<a id="jmanager-searcher_lifetime_record"></a>
## Searcher lifetime record

Both key retained searchers by version, record a monotonic timestamp and check identity on an existing record. Java increments reader references and uses putIfAbsent with loser cleanup. Rust checks open status, locks a map and stores an Arc.

Recording retains one searcher per distinct unpruned version. The open check and insertion are separate operations.

**Compared paths** · SearcherLifetimeManager.java:97–165, reference_manager.rs:511–528,562–618

**Commits** · `387fac0d5`

- SearcherLifetimeManager.java L97 (`java/core/src/java/org/apache/lucene/search/SearcherLifetimeManager.java#L97`) · M21250, M21251, M21252, M21253, M21254

<a id="jmanager-searcher_lifetime_lease"></a>
## Searcher lifetime lease

Java looks up a version and tries to increment its reader reference before returning. Rust clones the retained Arc under the map lock. Release decrements the reference or drops the Arc.

An unavailable version returns no searcher. A lease can outlast removal of the recorded version.

**Compared paths** · SearcherLifetimeManager.java:177–194, reference_manager.rs:619–636

**Commits** · `387fac0d5`

- SearcherLifetimeManager.java L177 (`java/core/src/java/org/apache/lucene/search/SearcherLifetimeManager.java#L177`) · M21255, M21256

<a id="jmanager-searcher_lifetime_age"></a>
## Searcher lifetime age

Both reject negative pruning ages and compare strictly greater than the configured limit. Newest-first traversal gives the newest age zero and older searchers the elapsed time since the next newer recording. Rust passes the age to the policy while holding the map mutex.

Sorting V versions costs O(V log V). Java supplies the searcher as well as the age to a custom pruner.

**Compared paths** · SearcherLifetimeManager.java:204–265, reference_manager.rs:530–559,637–660

**Commits** · `387fac0d5`

- SearcherLifetimeManager.java L204 (`java/core/src/java/org/apache/lucene/search/SearcherLifetimeManager.java#L204`) · M21257, M21258, M21259, M21260

<a id="jmanager-searcher_lifetime_close"></a>
## Searcher lifetime close

Java marks the manager closed, snapshots and removes entries, closes them and checks for concurrent additions. Rust stores the closed flag then clears the locked map, dropping held references.

Close work scales with retained versions. Shared holders can keep readers alive.

**Compared paths** · SearcherLifetimeManager.java:274–292, reference_manager.rs:669–675

**Commits** · `387fac0d5`

- SearcherLifetimeManager.java L274 (`java/core/src/java/org/apache/lucene/search/SearcherLifetimeManager.java#L274`) · M21261

<a id="jmanager-searcher_manager_writer"></a>
## Searcher manager writer

Both writer constructors default to applying deletes and leaving write-all-deletes false. Rust opens an NRT reader with the chosen flags and stores the writer and flags for refresh. Java can install an optional commit supplier.

The Rust writer refresher uses the NRT source directly. Visibility depends on its snapshot and delete options.

**Compared paths** · SearcherManager.java:66–131, reference_manager.rs:338–368,381–386,417–444

**Commits** · `387fac0d5`, `52e9f1d6a`

- SearcherManager.java L66 (`java/core/src/java/org/apache/lucene/search/SearcherManager.java#L66`) · M21262, M21263, M21264

<a id="jmanager-searcher_manager_directory"></a>
## Searcher manager directory

Directory opening uses the latest commit. A caller-provided reader and optional commit-selection policy can instead supply the starting state. Rust retries commit opening only while the latest generation keeps advancing.

The starting reader is handed to the factory without a previous searcher. Opening and retries depend on directory changes.

**Compared paths** · SearcherManager.java:141–186, reference_manager.rs:273–311,375–416

**Commits** · `387fac0d5`

- SearcherManager.java L141 (`java/core/src/java/org/apache/lucene/search/SearcherManager.java#L141`) · M21265, M21266, M21267

<a id="jmanager-searcher_manager_reference"></a>
## Searcher manager reference

Java forwards decrement, conditional increment and current count to the reader. Rust stores the current searcher behind a read-write lock and clones or drops Arc handles for acquisition and release.

A Java reference-count inspection and a snapshot of Rust Arc ownership need not count the same transient holders.

**Compared paths** · SearcherManager.java:188–191,208–216, reference_manager.rs:99–132,448–468

**Commits** · `387fac0d5`

- SearcherManager.java L188 (`java/core/src/java/org/apache/lucene/search/SearcherManager.java#L188`) · M21268, M21270, M21271

<a id="jmanager-searcher_manager_refresh"></a>
## Searcher manager refresh

Java opens a changed reader against a supplied commit then invokes the factory with the prior reader. Rust compares requested generations or asks for changed directory or writer state. Status access holds a reference while checking generation or currency.

Directory currency and NRT writer currency use separate mechanisms. Unchanged refresh avoids replacing the current searcher.

**Compared paths** · SearcherManager.java:193–206,219–242, reference_manager.rs:315–364,484–506

**Commits** · `387fac0d5`, `52e9f1d6a`

- SearcherManager.java L193 (`java/core/src/java/org/apache/lucene/search/SearcherManager.java#L193`) · M21269, M21272, M21273

<a id="jmanager-seeded_knn_factory"></a>
## Seeded knn factory

Java wraps float or byte delegates with a non-null seed and optional prepared weight. Field, K and filter come from the delegate and identity includes seed, weight and delegate. Rust exposes separate typed functions taking a vector query and per-leaf seed IDs.

The Rust entry points accept prepared IDs without retaining a Java-style seed query wrapper.

**Compared paths** · SeededKnnVectorQuery.java:55–117,181–210, vector_query.rs:465–556,2809–2845

**Commits** · `e795e7001`

- SeededKnnVectorQuery.java L55 (`java/core/src/java/org/apache/lucene/search/SeededKnnVectorQuery.java#L55`) · M21275, M21276, M21277, M21278, M21279, M21280, M21288, M21289, M21290, M21291, M21292

<a id="jmanager-seeded_knn_weight"></a>
## Seeded knn weight

Java prepares an ordered seed query with required seed, field existence and optional filter before vector rewrite. Rust knn_seed_docs prepares global seed statistics, collects per leaf, applies live and filter masks and checks vector existence in document order.

Preparation is explicit in Rust. Both require alignment between the search and vector leaves.

**Compared paths** · SeededKnnVectorQuery.java:119–146, vector_query.rs:2864–2919, vector_query/seeds.rs:55–98

**Commits** · `e795e7001`, `f272cb854`, `774c47c43`

- SeededKnnVectorQuery.java L119 (`java/core/src/java/org/apache/lucene/search/SeededKnnVectorQuery.java#L119`) · M21281, M21282

<a id="jmanager-seeded_knn_delegate"></a>
## Seeded knn delegate

Java wraps the collector manager for approximate search and delegates exact search, vector scorer creation, merging and visitation to the wrapped query. Rust dispatches both encodings through the common multi-segment implementation with optional first-pass seeds.

Empty seed lists use ordinary entry points. Exact search does not require graph initialization.

**Compared paths** · SeededKnnVectorQuery.java:148–179,212–215, vector_query.rs:2544–2612,2634–2682,2813–2845

**Commits** · `e795e7001`

- SeededKnnVectorQuery.java L148 (`java/core/src/java/org/apache/lucene/search/SeededKnnVectorQuery.java#L148`) · M21283, M21284, M21285, M21286, M21287, M21293

<a id="jmanager-seeded_knn_mapping"></a>
## Seeded knn mapping

Java advances source document and indexed vector iterators and returns vector indices, ending when either exhausts. Rust sorts and deduplicates supplied IDs, filters invalid, deleted and excluded documents, and uses a forward ordinal cursor for float or byte vectors.

Java assumes valid seed IDs with vectors. Rust can receive raw IDs and drops absent ordinals. Sorting costs O(S log S) for S seeds.

**Compared paths** · SeededKnnVectorQuery.java:221–260, vector_query/seeds.rs:8–54

**Commits** · `774c47c43`

- SeededKnnVectorQuery.java L221 (`java/core/src/java/org/apache/lucene/search/SeededKnnVectorQuery.java#L221`) · M21294, M21295, M21296, M21297, M21298

<a id="jmanager-seeded_knn_doc_iterator"></a>
## Seeded knn doc iterator

Java subtracts docBase, sorts the top IDs, reports array length as cost and iterates from minus one to exhaustion using slow advance. Rust returns local IDs from seed selection and orders them before ordinal conversion.

Both keep per-leaf seed arrays. Global document numbers are inappropriate as direct Rust seed input.

**Compared paths** · SeededKnnVectorQuery.java:267–301, vector_query.rs:2912–2918, vector_query/seeds.rs:10–44

**Commits** · `e795e7001`, `774c47c43`

- SeededKnnVectorQuery.java L267 (`java/core/src/java/org/apache/lucene/search/SeededKnnVectorQuery.java#L267`) · M21299, M21300, M21301, M21302, M21303

<a id="jmanager-seeded_knn_collector"></a>
## Seeded knn collector

Java collects live seed hits in a top-K score collector and uses seeded strategy only for nonempty results and a usable vector iterator. Rust knn_seed_docs stores scored pairs, restricts to eligible documents, sorts by descending score then ID and truncates to K.

K bounds the Java collector and final Rust list. Rust temporary storage scales with scored seed matches before filtering. Direct supplied seeds bypass this helper.

**Compared paths** · SeededKnnVectorQuery.java:307–358, vector_query.rs:2877–2919, vector_query/seeds.rs:55–98

**Commits** · `e795e7001`, `f272cb854`

- SeededKnnVectorQuery.java L307 (`java/core/src/java/org/apache/lucene/search/SeededKnnVectorQuery.java#L307`) · M21304, M21305

<a id="jmanager-simple_collector"></a>
## Simple collector

Java invokes a reader hook and returns itself as leaf collector with an optional scorer hook. Rust SegmentCollector receives the reader and ordinal before collection and receives the local document and score together.

Reader setup occurs at segment transitions. Score use depends on collector mode.

**Compared paths** · SimpleCollector.java:29–46, leaf_collector.rs:28–52,164–191

**Commits** · `5c90b6bee`

- SimpleCollector.java L29 (`java/core/src/java/org/apache/lucene/search/SimpleCollector.java#L29`) · M21307, M21308, M21309, M21310

<a id="jmanager-simple_field_comparator"></a>
## Simple field comparator

Java runs doSetNextReader and returns the same comparator with a no-op default scorer setter. Rust separates the comparator and its per-reader leaf object and passes the score to value retrieval.

Custom implementations can keep leaf state. The hook alone specifies no comparator cost.

**Compared paths** · SimpleFieldComparator.java:31–40, top_field.rs:155–222,3738–3752

**Commits** · `5ccf4761a`

- SimpleFieldComparator.java L31 (`java/core/src/java/org/apache/lucene/search/SimpleFieldComparator.java#L31`) · M21311, M21312, M21313

<a id="jmanager-simple_scorable"></a>
## Simple scorable

Java carries mutable float score and minimum competitive score in one object. Rust passes scores with collected hits and exposes the competitive minimum through a collector accessor. Sort rescoring forwards the first-pass score.

An optional Rust competitive minimum distinguishes an unset value from an explicit threshold.

**Compared paths** · SimpleScorable.java:27–47, collector.rs:130–154,908–920, rescorer.rs:664–670

**Commits** · `eb76a889c`, `b50ad70cb`

- SimpleScorable.java L27 (`java/core/src/java/org/apache/lucene/search/SimpleScorable.java#L27`) · M21314, M21315, M21316, M21317, M21318

<a id="jmanager-skip_block_advance"></a>
## Skip block advance

Both retain inclusive value limits and reuse the current block when the iterator has started. A boundary crossing seeks to the target, skips disjoint value blocks and returns the larger of target and block minimum document.

This is an approximation. Hitting a block does not imply every document in it matches.

**Compared paths** · SkipBlockRangeIterator.java:55–88, exec/ranges.rs:130–172,190–216, top_field/skip_iter.rs:70–84

**Commits** · `3900ee231`

- SkipBlockRangeIterator.java L55 (`java/core/src/java/org/apache/lucene/search/SkipBlockRangeIterator.java#L55`) · M21319, M21320, M21321

<a id="jmanager-skip_block_classification"></a>
## Skip block classification

A contained block with a complete document span is YES. A contained block with gaps requires presence and a partial overlap requires value checks. Java reports skipper document count as cost. Rust SkipBlockRange reports the exhaustion sentinel.

Cost is a planning estimate. Classification controls which checks can be skipped.

**Compared paths** · SkipBlockRangeIterator.java:90–121, exec/ranges.rs:173–188,217–232, top_field.rs:2043–2045

**Commits** · `3900ee231`

- SkipBlockRangeIterator.java L90 (`java/core/src/java/org/apache/lucene/search/SkipBlockRangeIterator.java#L90`) · M21322, M21323, M21324, M21325

<a id="jmanager-skip_block_run"></a>
## Skip block run

Java extends a dense contained run through coarser qualifying levels, sets the clipped bit interval relative to the supplied offset and advances to its end. Rust distinguishes the approximation run from a guaranteed matched run and uses saturating exclusive ends.

Only YES proves a full run of actual matches. The number of level checks is bounded by skipper depth.

**Compared paths** · SkipBlockRangeIterator.java:123–147, exec/ranges.rs:234–254, document/dense_bulk.rs:234–263

**Commits** · `3900ee231`, `aca8c648f`

- SkipBlockRangeIterator.java L123 (`java/core/src/java/org/apache/lucene/search/SkipBlockRangeIterator.java#L123`) · M21326, M21327

<a id="jmanager-sort_keys"></a>
## Sort keys

Java defaults to relevance, requires a nonempty sequence and provides order-sensitive equality, hashing and comma-separated diagnostics. Rust passes slices of SortField, supplies score and doc constructors and checks empty sorts at collector entry points.

Key order is significant. The Java getSort accessor returns the stored array.

**Compared paths** · Sort.java:54–77,101–125, top_field.rs:293–298,665–735,1434–1446,1527–1539

**Commits** · `1ee67dcd9`, `9622ab516`

- Sort.java L54 (`java/core/src/java/org/apache/lucene/search/Sort.java#L54`) · M21364, M21365, M21366, M21368, M21369, M21370

<a id="jmanager-sort_rewrite"></a>
## Sort rewrite

Java rewrites each field, retaining the original sort on identity, and treats ordinary score fields as score-dependent. Rust clones keys, resolves custom comparator sources as required and computes whether any key needs scores.

The outer traversal is linear in keys. A custom rewrite can require reader work.

**Compared paths** · Sort.java:88–99,128–135, SortField.java:582–589, top_field.rs:367–383,428–436,1279–1296

**Commits** · `3953a0eba`, `1ee67dcd9`

- Sort.java L88 (`java/core/src/java/org/apache/lucene/search/Sort.java#L88`) · M21367, M21371
- SortField.java L582 (`java/core/src/java/org/apache/lucene/search/SortField.java#L582`) · M21396, M21397

<a id="jmanager-sort_primary"></a>
## Sort primary

Java skips absent fields and skipper-proven dense constants to identify the first effective key. It conservatively keeps a key on I/O failure. The Rust range helpers inspect the first physical key and separately gate optimization on field, blocks and value metadata.

Java identification can inspect multiple sort keys. This comparison concerns eligibility for the cited range paths only.

**Compared paths** · Sort.java:144–181, document/doc_values_queries.rs:142–166, exec/ranges.rs:632–665

**Commits** · `44f1daa17`, `f670b99cf`

- Sort.java L144 (`java/core/src/java/org/apache/lucene/search/Sort.java#L144`) · M21372

<a id="jmanager-sort_field_construct"></a>
## Sort field construct

Java binds field name, type and direction with optional missing value or comparator source. Only document and score keys may omit a field. Rust exposes named fields and typed constructors, uses an empty unused name for score and doc and stores a custom source ID or rewritten handle.

A Java constructor can validate null/type constraints dynamically. Rust stores different metadata for extensions such as nested sorting.

**Compared paths** · SortField.java:146–202,371–415, top_field.rs:120–150,665–823

**Commits** · `1ee67dcd9`, `b658a5c64`, `5ccf4761a`

- SortField.java L146 (`java/core/src/java/org/apache/lucene/search/SortField.java#L146`) · M21373, M21374, M21375, M21376, M21377, M21387, M21388, M21389, M21390, M21391

<a id="jmanager-sort_field_wire_read"></a>
## Sort field wire read

The SortField provider reads name, type tag, reverse and missing flags. String missing marker one selects first and other present markers select last. Numeric floating values undo the sortable-bit representation. Rust dispatches by provider into IndexSortKind.

Scope is persisted index-sort metadata. Search-only comparator types are not all index sorters.

**Compared paths** · SortField.java:211–250,258–265, segment_info.rs:889–964,1090–1103

**Commits** · `eb76a889c`, `074781688`

- SortField.java L211 (`java/core/src/java/org/apache/lucene/search/SortField.java#L211`) · M21378, M21379, M21381

<a id="jmanager-sort_field_wire_write"></a>
## Sort field wire write

Java delegates to serialization. Both encode field and type strings, a direction integer and an optional typed missing sentinel. STRING_FIRST and STRING_LAST use one and zero after the presence flag. Floating sentinels use sortable bits.

String marker conventions vary by provider. Numeric payload width is four or eight bytes.

**Compared paths** · SortField.java:252–255,267–307, segment_info.rs:1105–1132,1146–1193

**Commits** · `074781688`, `ac04e49f8`

- SortField.java L252 (`java/core/src/java/org/apache/lucene/search/SortField.java#L252`) · M21380, M21382

<a id="jmanager-sort_field_missing"></a>
## Sort field missing

Java distinguishes two named string sentinels and validates deprecated setter values against the selected numeric type or sentinel identity. Rust stores a comparable integer and derives the string missing comparison sign from it.

Numeric constructors initialize missing to zero. Missing placement is interpreted with the direction of the key.

**Compared paths** · SortField.java:312–367, top_field.rs:665–717,750–790,1224–1236

**Commits** · `1ee67dcd9`, `b658a5c64`

- SortField.java L312 (`java/core/src/java/org/apache/lucene/search/SortField.java#L312`) · M21383, M21384, M21385, M21386

<a id="jmanager-sort_field_identity"></a>
## Sort field identity

Java includes type, field, direction, comparator source and missing value in equality and hashing. Display adds the reversed marker and missing value. Rust derives equality over its key struct, omits the missing value in ordinary key display and renders index sort metadata separately.

Extra Rust key attributes can influence equality. Display does not stand in for a cross-language hash.

**Compared paths** · SortField.java:417–503, top_field.rs:268–290,665–692, segment_info.rs:1222–1295

**Commits** · `1ee67dcd9`, `074781688`, `9622ab516`

- SortField.java L417 (`java/core/src/java/org/apache/lucene/search/SortField.java#L417`) · M21392, M21393, M21394

<a id="jmanager-sort_field_comparator"></a>
## Sort field comparator

Java selects a comparator by sort type and allows disabling skipping via either alias for the indexed-data flag. Rust builds typed leaf keys and restricts comparator pruning by key position, type, no_pruning and available index data.

The first key can prune with strictness depending on tie-break keys. This comparison covers comparator-level skipping.

**Compared paths** · SortField.java:514–570,659–703, top_field.rs:1207–1246,3718–3788,3883–3912

**Commits** · `1ee67dcd9`, `ad8a0d572`

- SortField.java L514 (`java/core/src/java/org/apache/lucene/search/SortField.java#L514`) · M21395, M21399, M21400, M21401, M21402

<a id="jmanager-sort_field_index_sorter"></a>
## Sort field index sorter

Java has ordinary index sorters for string ordinals and four numeric types, with no sorter for score, document or ordinary custom fields. Rust metadata supplies a comparable type and missing sentinel from the stored key.

Key comparison includes the sentinel before applying reverse. Sorted numeric and set providers have separate metadata.

**Compared paths** · SortField.java:602–639, segment_info.rs:252–294,347–360,439–480

**Commits** · `074781688`, `eb76a889c`

- SortField.java L602 (`java/core/src/java/org/apache/lucene/search/SortField.java#L602`) · M21398

<a id="jmanager-sort_rescorer"></a>
## Sort rescorer

Both sort first-pass hits by ID, collect by sort keys and reassign first-pass scores by document rank. Java advances a leaf pointer and reports collector totals. Rust resolves each global ID, uses a bounded winner heap and returns the input totals.

N bounds the winner heap. Both copy input hits. Java asserts the selected and supplied hit counts are equal before score reassignment.

**Compared paths** · SortRescorer.java:33–93, rescorer.rs:58–66,416–526,632–724, index_searcher.rs:331–342

**Commits** · `b50ad70cb`, `774c47c43`

- SortRescorer.java L33 (`java/core/src/java/org/apache/lucene/search/SortRescorer.java#L33`) · M21403, M21404

<a id="jmanager-sort_rescorer_explain"></a>
## Sort rescorer explain

Both rerank one synthetic first-pass hit, preserve its explanation, then report key-specific values under a zero-valued sort explanation.

Cost depends on reading one value per configured key. This explanation describes ordering rather than a newly computed relevance score.

**Compared paths** · SortRescorer.java:95–126, rescorer.rs:726–771

**Commits** · `b50ad70cb`

- SortRescorer.java L95 (`java/core/src/java/org/apache/lucene/search/SortRescorer.java#L95`) · M21405

<a id="jmanager-numeric_selector_wrap"></a>
## Numeric selector wrap

Java validates the numeric type, unwraps singleton storage or selects an extremum, then converts floating sortable bits for a numeric view. Rust bypasses multi-value decoding for address-free entries and works in comparable encodings for sorted numeric keys.

Floating interpretation depends on whether the column stores raw or sortable bits. The comparison concerns sorted numeric encoding.

**Compared paths** · SortedNumericSelector.java:47–101, top_field.rs:504–531,1641–1658,3764–3783, segment_info.rs:455–478

**Commits** · `1ee67dcd9`, `074781688`

- SortedNumericSelector.java L47 (`java/core/src/java/org/apache/lucene/search/SortedNumericSelector.java#L47`) · M21406, M21407, M21408

<a id="jmanager-numeric_selector_min"></a>
## Numeric selector min

Java delegates document movement and cost and caches the first nextValue on successful positioning. Rust obtains a document slice through SortedNumericReader into reusable storage and selects the first entry.

The true multi-value Rust path decodes all values for the document. A singleton, missing value or cached result uses different storage.

**Compared paths** · SortedNumericSelector.java:108–152, top_field.rs:509–516,1646–1652,3774–3784, doc_values.rs:2944–2969,3039–3079

**Commits** · `1ee67dcd9`, `b10138e4a`, `bb390cf45`

- SortedNumericSelector.java L108 (`java/core/src/java/org/apache/lucene/search/SortedNumericSelector.java#L108`) · M21409, M21410, M21411, M21412, M21413, M21414, M21415

<a id="jmanager-numeric_selector_max"></a>
## Numeric selector max

Java advances the underlying document iterator and consumes docValueCount values, retaining the last. Rust selects the last element after filling its per-document buffer. Both select the largest sorted entry.

Both can decode all values. Java keeps a scalar result and Rust can reuse buffer capacity across documents.

**Compared paths** · SortedNumericSelector.java:160–211, top_field.rs:509–516,1646–1652, doc_values.rs:2944–2969,3039–3079

**Commits** · `1ee67dcd9`, `b10138e4a`, `bb390cf45`

- SortedNumericSelector.java L160 (`java/core/src/java/org/apache/lucene/search/SortedNumericSelector.java#L160`) · M21416, M21417, M21418, M21419, M21420, M21421, M21422, M21423

<a id="jmanager-sorted_numeric_field"></a>
## Sorted numeric field

Java constructs a custom sort field with non-null numeric type and selector, defaults to MIN, includes both in identity and display, and stores the missing value. Rust stores the selector on the typed numeric field with the same default.

Search-time Rust selectors include additional aggregation modes. The persisted sorted numeric provider supports the two Lucene extrema.

**Compared paths** · SortedNumericSortField.java:60–114,211–260, top_field.rs:465–499,665–717, segment_info.rs:1222–1295

**Commits** · `1ee67dcd9`, `074781688`

- SortedNumericSortField.java L60 (`java/core/src/java/org/apache/lucene/search/SortedNumericSortField.java#L60`) · M21424, M21425, M21426, M21427, M21433, M21434, M21435, M21436, M21437, M21438

<a id="jmanager-sorted_numeric_wire_read"></a>
## Sorted numeric wire read

Both parse field, numeric tag, reverse, selector ordinal and optional typed missing value. Selector zero means minimum and one means maximum. Rust reports an unknown selector outside that range.

Floating sentinels decode sortable integers. Malformed tags need not share the same language-specific error type.

**Compared paths** · SortedNumericSortField.java:123–157,166–173, segment_info.rs:893–936,966–978,996–1007

**Commits** · `074781688`, `eb76a889c`

- SortedNumericSortField.java L123 (`java/core/src/java/org/apache/lucene/search/SortedNumericSortField.java#L123`) · M21428, M21429, M21431

<a id="jmanager-sorted_numeric_wire_write"></a>
## Sorted numeric wire write

The provider writes numeric type and direction followed by selector ordinal and the numeric missing tail. Rust shares the missing-value writer with ordinary numeric sort fields.

The selector precedes the presence flag. Default absence does not write a numeric payload.

**Compared paths** · SortedNumericSortField.java:159–163,175–208, segment_info.rs:1105–1132,1192–1202

**Commits** · `074781688`, `ac04e49f8`

- SortedNumericSortField.java L159 (`java/core/src/java/org/apache/lucene/search/SortedNumericSortField.java#L159`) · M21430, M21432

<a id="jmanager-sorted_numeric_comparator"></a>
## Sorted numeric comparator

Each Java integer, float, long or double comparator obtains a selected numeric view per leaf and accepts pruning for extrema unless skipping is disabled. Rust selects the column by metadata, attaches type and selector for multi-value storage and separately checks competitive-iterator eligibility.

The Java numeric selector supports MIN and MAX. Rust extension modes and conversions can have different pruning constraints.

**Compared paths** · SortedNumericSortField.java:262–371, top_field.rs:1207–1240,1646–1652,3764–3790,3883–3912

**Commits** · `1ee67dcd9`, `ad8a0d572`

- SortedNumericSortField.java L262 (`java/core/src/java/org/apache/lucene/search/SortedNumericSortField.java#L262`) · M21439, M21440, M21441, M21442, M21443, M21444, M21445, M21446, M21447

<a id="jmanager-sorted_numeric_index_sort"></a>
## Sorted numeric index sort

Java supplies an index sorter with a reader callback selecting the requested extremum. Rust IndexSortKind stores the numeric key and selector and derives the corresponding comparison and missing sentinel.

The selection must agree with the encoding used by the index writer. This is the metadata and comparison boundary.

**Compared paths** · SortedNumericSortField.java:373–402, segment_info.rs:357–366,439–480

**Commits** · `074781688`

- SortedNumericSortField.java L373 (`java/core/src/java/org/apache/lucene/search/SortedNumericSortField.java#L373`) · M21448, M21449

<a id="jmanager-set_selector_wrap"></a>
## Set selector wrap

Java checks dictionary size against Integer.MAX_VALUE, unwraps singleton storage or chooses one of four selector wrappers. Rust opens single or multi ordinal columns and handles the selected ordinal as a signed integer for comparison.

The Java gate checks the dictionary count. A successful selected-ordinal conversion alone does not prove the same upper bound.

**Compared paths** · SortedSetSelector.java:61–89, top_field.rs:489–501,2981–3001,3561–3630

**Commits** · `b50ad70cb`, `b658a5c64`

- SortedSetSelector.java L61 (`java/core/src/java/org/apache/lucene/search/SortedSetSelector.java#L61`) · M21450

<a id="jmanager-set_selector_min"></a>
## Set selector min

Java forwards document movement, cost and run-end and caches a single nextOrd on a hit. Rust reads the true multi-value ordinal slice into a reusable buffer and picks its first ordinal.

Selecting the first element is constant work after decoding. Full slice decoding depends on the number of ordinals in that document.

**Compared paths** · SortedSetSelector.java:96–141,158–162, top_field.rs:489–501,2981–3001,3615–3629, doc_values.rs:2944–2969,3039–3079

**Commits** · `b50ad70cb`, `b658a5c64`, `bb390cf45`

- SortedSetSelector.java L96 (`java/core/src/java/org/apache/lucene/search/SortedSetSelector.java#L96`) · M21451, M21452, M21453, M21454, M21455, M21456, M21457, M21458, M21462

<a id="jmanager-set_selector_max"></a>
## Set selector max

Java delegates document traversal and runs through the ordinal count to retain the last entry. Rust chooses the last element after reading the multi-value column. Missing documents return no ordinal.

A true multi-value document can require linear decoding in its ordinal count. Java retains a scalar and Rust reuses a vector.

**Compared paths** · SortedSetSelector.java:170–215,232–240, top_field.rs:489–501,2981–3001,3615–3629

**Commits** · `b50ad70cb`, `b658a5c64`

- SortedSetSelector.java L170 (`java/core/src/java/org/apache/lucene/search/SortedSetSelector.java#L170`) · M21463, M21464, M21465, M21466, M21467, M21468, M21469, M21470, M21474

<a id="jmanager-set_selector_middle_low"></a>
## Set selector middle low

Java forwards movement, cost and run-end and consumes ordinals through index floor((count−1)/2). Rust selects that index from the decoded ordinals with checked subtraction for empty input.

Even counts pick the lower middle. Java can stop decoding at the target and the Rust column supplies the entire slice.

**Compared paths** · SortedSetSelector.java:248–293,310–319, top_field.rs:489–501,2981–3001

**Commits** · `b50ad70cb`, `b658a5c64`

- SortedSetSelector.java L248 (`java/core/src/java/org/apache/lucene/search/SortedSetSelector.java#L248`) · M21475, M21476, M21477, M21478, M21479, M21480, M21481, M21482, M21486

<a id="jmanager-set_selector_middle_high"></a>
## Set selector middle high

Java forwards document movement, cost and run-end and caches the ordinal at floor(count/2). Rust selects the same index from the decoded slice, returning no value for empty input.

Even counts pick the upper middle. Odd counts select the same ordinal as the lower-middle variant.

**Compared paths** · SortedSetSelector.java:327–372,389–398, top_field.rs:489–501,2981–3001

**Commits** · `b50ad70cb`, `b658a5c64`

- SortedSetSelector.java L327 (`java/core/src/java/org/apache/lucene/search/SortedSetSelector.java#L327`) · M21487, M21488, M21489, M21490, M21491, M21492, M21493, M21494, M21498

<a id="jmanager-set_selector_dictionary"></a>
## Set selector dictionary

All four Java wrappers forward ordinal lookup, dictionary count and term lookup to the same underlying dictionary with integer narrowing. Rust stores the dictionary alongside the ordinal column, looks up top and bottom values per reader and can resolve pending terms in ordinal order.

Selection changes the chosen ordinal, not the vocabulary. Cross-reader comparison requires value or dictionary translation.

**Compared paths** · SortedSetSelector.java:143–156,217–230,295–308,374–387, top_field.rs:3001–3072,3186–3219,3561–3630

**Commits** · `b658a5c64`, `2776af8a5`

- SortedSetSelector.java L143 (`java/core/src/java/org/apache/lucene/search/SortedSetSelector.java#L143`) · M21459, M21460, M21461, M21471, M21472, M21473, M21483, M21484, M21485, M21495, M21496, M21497

