# Lucene port audit

[Scan and review status](status.md) · First-pass coverage and independent finding reviews are tracked separately.

## Independent review at the end of the sweep

[Provisional observations](provisional.md) · 206 recorded separately from confirmed findings. Starting at W0276, save observations as they arise. Continue coverage without per-finding or batch review. After all original declarations have been covered, assign independent subagents to challenge each pending observation against source and history. Record reviewer, decision and rationale, merge duplicates and promote only confirmed claims. Preserve prior confirmations.

[New findings](findings.md) · [Bounded work plan](plan.md) · [Original sweep](../README.md) · SQLite (local inventory) · [Progress by unit](progress.tsv) · [Method ledger](methods.tsv) · [Group evidence](groups.tsv)

**23,314 of 95,639 previously open declarations scanned. 72,325 remain.** This is an active review. The earlier 551 declarations with citation overlaps remain outside this queue. Neither an overlap nor a name match counts as a new review.

This checkpoint records 6824 groups and 994 additional findings. The [original 40](../findings.md) are preserved. All reviews use the same pinned sources and local changes. Examples and resource estimates come from reading source. No executable behavior was tested.

| Review batch | Java | Rust | Total |
|---|---:|---:|---:|
| [Scorer contracts, leaves, existence and sorting](base.md) | 103 | 163 | 266 |
| [Conjunction and required, optional and excluded clauses](conjunction.md) | 104 | 77 | 181 |
| [Disjunction, WAND and dismax](disjunction.md) | 134 | 125 | 259 |
| [Query and segment caches](cache.md) | 68 | 101 | 169 |
| [Bulk dispatch and Boolean windows](bulk.md) | 22 | 91 | 113 |
| [Profiling and assertions](profile.md) | 89 | 132 | 221 |
| [Term legs and MaxScore](maxscore.md) | 28 | 127 | 155 |
| [Weight construction, boosts and Boolean composition](build.md) | 58 | 37 | 95 |
| [Phrase scoring and direct phrase search](phrase.md) | 71 | 83 | 154 |
| [Function scoring and term weights](function.md) | 61 | 80 | 141 |
| [Multi-phrase and sloppy matching](positional.md) | 84 | 17 | 101 |
| [Point and sorted ranges](ranges.md) | 59 | 159 | 218 |
| [Fuzzy selection and term expansion attributes](attributes.md) | 84 | 27 | 111 |
| [Multi-term unions, substring and SimpleText](stream.md) | 0 | 45 | 45 |
| [Span and interval execution](span.md) | 0 | 114 | 114 |
| [Join execution](join.md) | 0 | 122 | 122 |
| [Extended queries, fusion, synonyms and sort prefixes](extended.md) | 0 | 145 | 145 |
| [Cache and assertion fixtures](harness.md) | 0 | 75 | 75 |
| [Execution test contracts I](execfirst.md) | 0 | 77 | 77 |
| [Execution test contracts II](execlast.md) | 0 | 104 | 104 |
| [Searcher and direct query entry points](entry.md) | 0 | 86 | 86 |
| [Bulk postings, windows and optional terms](bulkparts.md) | 0 | 79 | 79 |
| [Collectors and searcher setup](collect.md) | 0 | 190 | 190 |
| [Multi-segment preparation, ranking and merge](multientry.md) | 0 | 174 | 174 |
| [Field collapse and bounds](collapse.md) | 0 | 70 | 70 |
| [Field sort adapters and newest documents](sortadapters.md) | 0 | 77 | 77 |
| [Field comparator setup and traversal](sortcore.md) | 0 | 151 | 151 |
| [Field ranking and count shortcuts](sorttail.md) | 0 | 69 | 69 |
| [Java search foundations, nearest neighbors and estimation](jabstract.md) | 155 | 0 | 155 |
| [Java query composition and vector similarity](jboolean.md) | 82 | 0 | 82 |
| [Java collectors, combined fields and constant scoring](jcore.md) | 116 | 0 | 116 |
| [Java constant scoring and refresh generations](jconstant.md) | 19 | 0 | 19 |
| [Java disjunctions, matches and fixed scores](jnext.md) | 76 | 0 | 76 |
| [Java document values and numeric conversion](jafter.md) | 160 | 0 | 160 |
| [Query-backed rescore, explanations and field comparators](jvalues.md) | 59 | 0 | 59 |
| [Java field sorting, vectors and fuzzy queries](jlater.md) | 92 | 0 | 92 |
| [Java hit queues and searcher entry points](jsearcher.md) | 122 | 0 | 122 |
| [Java Indri scoring and vector queries](jindri.md) | 104 | 0 | 104 |
| [Java live values, fusion and scoring](jlive.md) | 147 | 0 | 147 |
| [Java collector composition, norms and multi-term policies](jmulti.md) | 81 | 0 | 81 |
| [Java phrase rewrites, named matches and patience search](jpatience.md) | 62 | 0 | 62 |
| [Java phrase weights and point sets](jpoint.md) | 48 | 0 | 48 |
| [Java query contracts, rescoring and reader management](jreference.md) | 79 | 0 | 79 |
| [Java reader management and sort selectors](jmanager.md) | 252 | 0 | 252 |
| [Java top hits and term queries](jtop.md) | 245 | 0 | 245 |
| [Java numeric, term and vector comparators](jcomparators.md) | 200 | 0 | 200 |
| [Java similarities and scoring models](jmodels.md) | 368 | 0 | 368 |
| [Rust explanation fixtures and their reference contracts](qexplain.md) | 0 | 64 | 64 |
| [Selection, binary fields and join frequency](qfield.md) | 0 | 80 | 80 |
| [Explanation dispatch, extended queries and typed values](qextended.md) | 0 | 226 | 226 |
| [Reader functions, value contexts and function queries](qfunctions.md) | 0 | 240 | 240 |
| [Value adapters, constants and field sources](qsources.md) | 0 | 240 | 240 |
| [Arithmetic, mapping and scale functions](qmath.md) | 0 | 80 | 80 |
| [Leaf match dispatch, structural keys and query fixtures](qidentity.md) | 0 | 74 | 74 |
| [Boolean rewrite fixtures and leaf constructors](qrewrite.md) | 0 | 77 | 77 |
| [Term, vector and interval construction](qterms.md) | 0 | 240 | 240 |
| [Interval iterators](qinterval.md) | 0 | 240 | 240 |
| [Interval matches and match helpers](qmatches.md) | 0 | 240 | 240 |
| [Query construction, rewrites and automatic stop words](qconstruct.md) | 0 | 74 | 74 |
| [Span position windows, containment and disjunction](qwindow.md) | 0 | 80 | 80 |
| [Span construction, rewrite and payload predicates](qnode.md) | 0 | 80 | 80 |
| [Payload scoring, span fixtures and value source contracts](qbridge.md) | 0 | 80 | 80 |
| [Query builder, cache and parser](qbuilder.md) | 0 | 240 | 240 |
| [Query visitors, similarity models and fixtures](qmodels.md) | 0 | 240 | 240 |
| [Similarity, phrase repetition and span leaves](qspan.md) | 0 | 240 | 240 |
| [Numeric and vector value sources and sorting](qnumeric.md) | 0 | 138 | 138 |
| [Long distance, document ranges and keyword queries](odistance.md) | 0 | 84 | 84 |
| [Feature scoring, geo distance, geometry and 3D conversions](ofeature.md) | 0 | 76 | 76 |
| [Geo3D shapes and geographic query factories](ogeo.md) | 0 | 80 | 80 |
| [Reader adapters and fixtures](oreader.md) | 0 | 233 | 233 |
| [Bayesian estimation, collectors and derived sources](obayes.md) | 0 | 223 | 223 |
| [Directory readers, doc values and sets](odocs.md) | 0 | 232 | 232 |
| [Geographic factories, nearest neighbors and distance traversal](onear.md) | 0 | 80 | 80 |
| [Point and indexed shape visitors](opoints.md) | 0 | 80 | 80 |
| [Shape doc values and distance sorting](oshapes.md) | 0 | 80 | 80 |
| [Sort adapters and document queries](ogeosort.md) | 0 | 80 | 80 |
| [Document point and range queries, fixtures and drill scoring mode](orange.md) | 0 | 80 | 80 |
| [Drill-sideways dispatch and scoring](odrill.md) | 0 | 80 | 80 |
| [Field norms, fuzzy expansion and ordinal maps](onorm.md) | 0 | 80 | 80 |
| [Term, numeric and global ordinal join construction](ojoin.md) | 0 | 80 | 80 |
| [Ordinal maps, priority queues and block joins](oords.md) | 0 | 80 | 80 |
| [Ordinal joins, scoped maps and parent sorting](ojlate.md) | 0 | 80 | 80 |
| [Block joins and vector collectors](oblock.md) | 0 | 80 | 80 |
| [KNN collector logic](okcollect.md) | 0 | 80 | 80 |
| [KNN search](oksearch.md) | 0 | 80 | 80 |
| [Live segments and in-memory terms](omlive.md) | 0 | 80 | 80 |
| [Memory leaf access and ingestion](omleaf.md) | 0 | 80 | 80 |
| [Memory readers and matching](omreader.md) | 0 | 80 | 80 |
| [More Like This and related search](omlt.md) | 0 | 59 | 59 |
| [Composite terms, near spans and NRT refresh](omulti.md) | 0 | 80 | 80 |
| [Ordinal maps and related search helpers](oordtail.md) | 0 | 46 | 46 |
| [Point queries and related search helpers](opointtail.md) | 0 | 66 | 66 |
| [Reader doc values and wrappers](ordv.md) | 0 | 80 | 80 |
| [Timeout checks and reader hooks](orexit.md) | 0 | 80 | 80 |
| [Leaf and directory reader filters](orfilter.md) | 0 | 80 | 80 |
| [Reader adapters](orfilter2.md) | 0 | 80 | 80 |
| [Reader contracts](ormod.md) | 0 | 80 | 80 |
| [Reader identity, routing and fields](orcontext.md) | 0 | 80 | 80 |
| [Composite iterators and parallel routing](omultiread.md) | 0 | 80 | 80 |
| [Parallel and segment readers](opara.md) | 0 | 80 | 80 |
| [Segment terms and values](oseg.md) | 0 | 80 | 80 |
| [Segment, text and skip adapters](osegtail.md) | 0 | 80 | 80 |
| [Skip cursor and codec adapters](oslow.md) | 0 | 80 | 80 |
| [Composite points and reader sorting](osort.md) | 0 | 80 | 80 |
| [Mapped columns and term vectors](osorttail.md) | 0 | 80 | 80 |
| [Reader behavior fixtures](oreadtest.md) | 0 | 80 | 80 |
| [Reader boundary cases](oreadtest2.md) | 0 | 80 | 80 |
| [Refresh and lifetime managers](orefresh.md) | 0 | 80 | 80 |
| [Rescoring and sandbox query execution](orescore.md) | 0 | 80 | 80 |
| [Automata, segment matches and SimpleText conversion](oauto.md) | 0 | 70 | 70 |
| [SimpleText writer and visibility](otrans.md) | 0 | 80 | 80 |
| [Soft deletes and sort support](osoft.md) | 0 | 80 | 80 |
| [Search fixtures](osupport.md) | 0 | 80 | 80 |
| [Boolean, pruning and positional regression coverage](pone.md) | 0 | 80 | 80 |
| [Search execution regression coverage](ptwo.md) | 0 | 64 | 64 |
| [Search fixtures, tree sets and grouped vectors](pthree.md) | 0 | 80 | 80 |
| [Vector query planning and leaf search](pfour.md) | 0 | 72 | 72 |
| [Vector selection, reentry, similarity, child grouping and weight counts](pfive.md) | 0 | 80 | 80 |
| [Count fixtures, Word2Vec and work accounting](psend.md) | 0 | 81 | 81 |
| [Join selectors and vector collectors](pjoin1.md) | 80 | 0 | 80 |
| [Join ordinals and target queries](pjoin2.md) | 80 | 0 | 80 |
| [Join construction and parent-child scoring](pjoin3.md) | 80 | 0 | 80 |
| [Parent alignment, scored joins and term sets](pjoin4.md) | 80 | 0 | 80 |
| [Function values and reader statistics](pqueries2.md) | 54 | 0 | 54 |
| [Reader functions and values adapters](pqueries3.md) | 80 | 0 | 80 |
| [Scored join collectors and block joins](pjoin5.md) | 80 | 0 | 80 |
| [Parent joins and sorting](pjoin6.md) | 70 | 0 | 70 |
| [Queries and function scoring](pqueries1.md) | 65 | 0 | 65 |
| [Constant, numeric, enum and vector fields](pqueries7.md) | 80 | 0 | 80 |
| [Function branches, joins and literal values](pqueries8.md) | 80 | 0 | 80 |
| [Value adapters, sort and document value access](pqueries4.md) | 80 | 0 | 80 |
| [Typed document values and byte vector fields](pqueries5.md) | 80 | 0 | 80 |
| [Comparison, vector constants and term statistics](pqueries6.md) | 80 | 0 | 80 |
| [Extrema, multi-source functions and numeric selectors](pqueries9.md) | 80 | 0 | 80 |
| [Interval containment and disjunction queues](pqueries13.md) | 80 | 0 | 80 |
| [Interval matches, expansion and filters](pqueries14.md) | 80 | 0 | 80 |
| [Query-backed functions, normalization and scaling](pqueries10.md) | 80 | 0 | 80 |
| [Sorted sets, frequencies and vectors](pqueries11.md) | 80 | 0 | 80 |
| [Vector functions and interval conjunctions](pqueries12.md) | 80 | 0 | 80 |
| [Ordered, overlapping and payload-filtered intervals](pqueries18.md) | 80 | 0 | 80 |
| [Repeating, term and unordered intervals](pqueries19.md) | 80 | 0 | 80 |
| [Interval query and score functions](pqueries15.md) | 80 | 0 | 80 |
| [Minimum matches and multi-term intervals](pqueries17.md) | 80 | 0 | 80 |
| [Unordered interval heap execution](pqueries20.md) | 8 | 0 | 8 |
| [Interval factories, scoring and minimum matches](pqueries16.md) | 80 | 0 | 80 |
| [MoreLikeThis](pqueries21.md) | 72 | 0 | 72 |
| [Payload functions](pqueries22.md) | 80 | 0 | 80 |
| [Payload checks and span positions](pqueries23.md) | 80 | 0 | 80 |
| [Span containment and expansion](pqueries24.md) | 80 | 0 | 80 |
| [Frequent terms and span proximity](pqueries25.md) | 80 | 0 | 80 |
| [Span disjunctions and position filters](pqueries26.md) | 53 | 0 | 53 |
| [Span weights, scoring and match inspection](pqueries27.md) | 59 | 0 | 59 |
| [Span containment and term cursors](pqueries28.md) | 30 | 0 | 30 |
| [Adaptive numeric blocks and byte automata](pcodecs1.md) | 0 | 80 | 80 |
| [Automaton construction and legacy quantized vectors](pcodecs2.md) | 0 | 80 | 80 |
| [Legacy vectors, FST and postings](pcodecs3.md) | 0 | 80 | 80 |
| [Legacy HNSW and postings](pcodecs4.md) | 0 | 80 | 80 |
| [Legacy scalar vectors and skips](pcodecs5.md) | 0 | 80 | 80 |
| [Bit vectors and BKD spill](pcodecs6.md) | 0 | 80 | 80 |
| [BKD partition and leaf encoding](pcodecs7.md) | 0 | 36 | 36 |
| [Block packed values and fixed-gap writer](pcodecs8.md) | 0 | 41 | 41 |
| [Fixed-gap navigation and BlockTerms reader](pcodecs9.md) | 0 | 80 | 80 |
| [Variable-gap index, BlockTerms writer and term walks](pcodecs10.md) | 0 | 80 | 80 |
| [BlockTree fixture review](pcodecs11.md) | 0 | 92 | 92 |
| [Wildcard routing and BlockTree frames](pcodecs12.md) | 0 | 44 | 44 |
| [BlockTree enumeration and postings access](pcodecs13.md) | 0 | 80 | 80 |
| [BlockTree query paths, opening and trie construction](pcodecs14.md) | 0 | 80 | 80 |
| [BlockTree writing and ordinal intersection](pcodecs15.md) | 0 | 80 | 80 |
| [Ordinal outputs, reader and frames](pcodecs16.md) | 0 | 80 | 80 |
| [Ordinal navigation, writing and Bloom sizing](pcodecs17.md) | 0 | 90 | 90 |
| [Bloom filter routing and realtime vector fixtures](pcodecs18.md) | 0 | 70 | 70 |
| [Realtime IVF and HNSW buffers](pcodecs19.md) | 0 | 80 | 80 |
| [Flush graphs, codec registration and completion fixtures](pcodecs20.md) | 0 | 80 | 80 |
| [Completion, compound files and compression](pcodecs21.md) | 0 | 80 | 80 |
| [Preset dictionaries and raw DEFLATE](pcodecs22.md) | 0 | 80 | 80 |
| [Packed readers, monotonic offsets and numeric writes](pcodecs23.md) | 0 | 80 | 80 |
| [Doc values framing and skip interval fixtures](pcodecs24.md) | 0 | 80 | 80 |
| [Sparse and multivalue doc values fixtures](pcodecs25.md) | 0 | 80 | 80 |
| [Term dictionaries, metadata and skippers](pcodecs26.md) | 0 | 77 | 77 |
| [Numeric and binary readers, windows and skip streams](pcodecs27.md) | 0 | 80 | 80 |
| [Doc values encoding and update fixtures](pcodecs28.md) | 0 | 80 | 80 |
| [Doc values generations and field metadata fixtures](pcodecs29.md) | 0 | 80 | 80 |
| [Field metadata and packed posting fixtures](pcodecs30.md) | 0 | 80 | 80 |
| [FOR and patched FOR blocks and FST traversal fixtures](pcodecs31.md) | 0 | 80 | 80 |
| [FST lookup and suffix sharing fixtures](pcodecs32.md) | 0 | 80 | 80 |
| [FST decoding and navigation](pcodecs33.md) | 0 | 80 | 80 |
| [FST enumeration and compiler fixtures](pcodecs34.md) | 0 | 80 | 80 |
| [FST output types and compiler configuration](pcodecs35.md) | 0 | 80 | 80 |
| [FST node construction and typed enumeration](pcodecs36.md) | 0 | 80 | 80 |
| [Typed FST traversal, completion queues and edit distance fixtures](pcodecs37.md) | 0 | 80 | 80 |
| [Fuzzy matching and HNSW search fixtures](pcodecs38.md) | 0 | 80 | 80 |
| [HNSW merge fixtures and filtered search](pcodecs39.md) | 0 | 80 | 80 |
| [HNSW graph storage, collectors and traversal](pcodecs40.md) | 0 | 80 | 80 |
| [HNSW graph construction, merge and concurrent insertion](pcodecs41.md) | 0 | 80 | 80 |
| [Published HNSW views, graph diagnostics and vector fixtures](pcodecs42.md) | 0 | 80 | 80 |
| [HNSW vector codec and IDVersion reader](pcodecs43.md) | 0 | 80 | 80 |
| [IDVersion term traversal, version bounds and fixtures](pcodecs44.md) | 0 | 80 | 80 |
| [IDVersion writer, index format and IndexedDISI read paths](pcodecs45.md) | 0 | 80 | 80 |
| [IndexedDISI seeking, live documents, lowercase packing and LZ4 decoding](pcodecs46.md) | 0 | 80 | 80 |
| [LZ4 encoding, merge lookahead and Direct postings loading](pcodecs47.md) | 0 | 80 | 80 |
| [Direct postings traversal and FST term outputs](pcodecs48.md) | 0 | 80 | 80 |
| [FST term dictionaries and memory codec adapters](pcodecs49.md) | 0 | 80 | 80 |
| [Memory fixtures, monotonic packing and norms fixtures](pcodecs50.md) | 0 | 80 | 80 |
| [Norms reading and writing, offline sorting and packed streams](pcodecs51.md) | 0 | 80 | 80 |
| [Packed streams and per-field format routing](pcodecs52.md) | 0 | 80 | 80 |
| [Postings groups and point configuration and intersection fixtures](pcodecs53.md) | 0 | 80 | 80 |
| [Point metadata, packed IDs and traversal fixtures](pcodecs54.md) | 0 | 80 | 80 |
| [Point reader and tree fixtures](pcodecs55.md) | 0 | 80 | 80 |
| [BKD traversal, estimation, range collection and leaf decoding](pcodecs56.md) | 0 | 80 | 80 |
| [Point writing, document IDs and postings batches](pcodecs57.md) | 0 | 80 | 80 |
| [Postings cursor and metadata fixtures](pcodecs58.md) | 0 | 77 | 77 |
| [Postings inputs, cursor reuse and decoder fixtures](pcodecs59.md) | 0 | 66 | 66 |
| [Postings decoding, positions and highlighting](pcodecs60.md) | 0 | 73 | 73 |
| [Postings cursors, position skips, consumers and competitive impacts](pcodecs61.md) | 0 | 80 | 80 |
| [Postings writer fixtures and dictionary checks](pcodecs62.md) | 0 | 55 | 55 |
| [Payload ordering and streaming postings writers](pcodecs63.md) | 0 | 80 | 80 |
| [Postings encoding, clustering and regexp cache fixtures](pcodecs64.md) | 0 | 80 | 80 |
| [Regular expression syntax, prefixes and compiled cache keys](pcodecs65.md) | 0 | 80 | 80 |
| [Regular expression execution and scalar vector files](pcodecs66.md) | 0 | 80 | 80 |
| [Scalar scoring, codec routing and SimpleText point readers](pcodecs67.md) | 0 | 80 | 80 |
| [SimpleText points, compound files and decimal formatting](pcodecs68.md) | 0 | 80 | 80 |
| [SimpleText doc-values reading and fixtures](pcodecs69.md) | 0 | 80 | 80 |
| [SimpleText doc-values iterators, writers and field fixtures](pcodecs70.md) | 0 | 80 | 80 |
| [SimpleText field metadata and postings dictionaries](pcodecs71.md) | 0 | 80 | 80 |
| [SimpleText postings output, vector search and live documents](pcodecs72.md) | 0 | 80 | 80 |
| [SimpleText norms, points, segment metadata, skips and stored fields](pcodecs73.md) | 0 | 80 | 80 |
| [SimpleText stored fields, term vectors and postings fixtures](pcodecs74.md) | 0 | 80 | 80 |
| [SimpleText utilities, stored-field header pooling and decoder fixtures](pcodecs75.md) | 0 | 80 | 80 |
| [Stored-field writer, merge and cursor fixtures](pcodecs76.md) | 0 | 80 | 80 |
| [Stored-field visitors, open and retrieval paths](pcodecs77.md) | 0 | 80 | 80 |
| [Stored-field wire encoding, writer lifecycle and substring indexing](pcodecs79.md) | 0 | 80 | 80 |
| [Stored-field chunk decoding, writing and merge paths](pcodecs78.md) | 0 | 80 | 80 |
| [Term-vector chunk reads, cursor reuse, writing and merging](pcodecs82.md) | 0 | 77 | 77 |
| [Substring block search, suggestions and term grams](pcodecs80.md) | 0 | 80 | 80 |
| [Term gram construction and term-vector fixtures](pcodecs81.md) | 0 | 77 | 77 |
| [Doc-values dictionary seeks, format registration and UniformSplit block reading](pcodecs84.md) | 0 | 80 | 80 |
| [Term-vector reconstruction, writer callbacks and dictionary fixtures](pcodecs83.md) | 0 | 80 | 80 |
| [UniformSplit dictionary browsing, field metadata and intersection](pcodecs85.md) | 0 | 80 | 80 |
| [UniformSplit shared-term writing, term state and fixtures](pcodecs87.md) | 0 | 80 | 80 |
| [UniformSplit readers and shared-term merging](pcodecs86.md) | 0 | 80 | 80 |
| [Adaptive doc values selection and buffered updates](pindex91.md) | 0 | 80 | 80 |
| [UniformSplit block writing and vector kernels](pcodecs88.md) | 0 | 80 | 80 |
| [Vector scoring and storage](pcodecs89.md) | 0 | 80 | 80 |

Of the new findings, **65 are P0**, **402 are P1** and **527 are P2**. P0 means a concrete path to changed document membership under the stated conditions. Some require specific APIs, data assumptions or reuse patterns. P1 includes score, input and large resource differences. P2 includes conditional costs and diagnostics. These are static source findings.


## New queue

| ID | Priority | Finding |
|---|---|---|
| [EX102](findings.md#ex102) | P0 | Current scalar-quantized similarity queries can score raw vectors and change membership |
| [EX108](findings.md#ex108) | P0 | Indexed regex rewrites can restore disabled syntax and lose a literal hit |
| [EX118](findings.md#ex118) | P0 | Sloppy phrase Matches can lose a shared occurrence at equal offsets |
| [EX144](findings.md#ex144) | P0 | Merging distinct required function ranges can admit an otherwise excluded document |
| [EX148](findings.md#ex148) | P0 | A double-value conversion round trip can turn a missing value into a hit |
| [EX155](findings.md#ex155) | P0 | Two required covering queries can merge even when their predicates disagree |
| [EX169](findings.md#ex169) | P0 | A leading empty span expansion can erase a valid ordered near hit |
| [EX173](findings.md#ex173) | P0 | Boolean rewriting can discard a required late-interaction scoring predicate |
| [EX176](findings.md#ex176) | P0 | Legacy numeric range parsing includes an explicitly excluded extreme |
| [EX185](findings.md#ex185) | P0 | Sloppy repeated phrase membership differs when two terms start together |
| [EX207](findings.md#ex207) | P0 | SimpleText exact point hits can depend on prior reader initialization |
| [EX208](findings.md#ex208) | P0 | CommonTermsQuery rounding can admit documents missing a required term |
| [EX214](findings.md#ex214) | P0 | Global ordinal lookup can return another field’s dictionary |
| [EX220](findings.md#ex220) | P0 | Changing a distance radius leaves the old search bounds active |
| [EX223](findings.md#ex223) | P0 | Replacing public point geometries changes equality while searches keep the original region |
| [EX225](findings.md#ex225) | P0 | Indexed shape queries retain their original region after visible geometry changes |
| [EX230](findings.md#ex230) | P0 | Reusing the returned geographic sort cursor can repeat the first page |
| [EX239](findings.md#ex239) | P0 | An unconfirmed drill-sideways phrase can enter main hits in both ports |
| [EX23](findings.md#ex23) | P0 | Direct phrase helpers can return the opposite documents for a gap |
| [EX253](findings.md#ex253) | P0 | Parent bitset creation chooses fuzzy expansions separately on each leaf |
| [EX263](findings.md#ex263) | P0 | Boosted document KNN can lose the nearest eligible vector |
| [EX264](findings.md#ex264) | P0 | A vector prefilter can admit an extra top-term winner per segment |
| [EX306](findings.md#ex306) | P0 | Point-set helper drops a valid hit when only the first dimension is indexed |
| [EX34](findings.md#ex34) | P0 | Doc-values regex rewriting can ignore disabled syntax and lose a hit |
| [EX356](findings.md#ex356) | P0 | Reader sorting can separate children from their parents |
| [EX376](findings.md#ex376) | P0 | A repeated leaf can reuse wildcard expansions beyond the global budget |
| [EX393](findings.md#ex393) | P0 | Retiring a mirrored commit can orphan a retained native commit |
| [EX414](findings.md#ex414) | P0 | Grouped vector helper can return more groups than requested |
| [EX415](findings.md#ex415) | P0 | Eviction loses a member of the winning group even in a full flat scan |
| [EX419](findings.md#ex419) | P0 | Raw scalar KNN rescoring can change tie order and the selected child |
| [EX41](findings.md#ex41) | P0 | Sloppy multi-phrase grouping can reject equal-offset repeated terms |
| [EX431](findings.md#ex431) | P0 | Mutable global join metadata can make count disagree with scored search |
| [EX440](findings.md#ex440) | P0 | Ambiguous term descriptions can merge distinct required statistics |
| [EX446](findings.md#ex446) | P0 | Shared Lucene behavior — ordinal range admits a neighboring key above float precision |
| [EX447](findings.md#ex447) | P0 | Shared Lucene behavior — exclusive integer extremes remain eligible |
| [EX454](findings.md#ex454) | P0 | Byte-vector functions with different operands can merge and reverse the winner |
| [EX458](findings.md#ex458) | P0 | Shared Lucene behavior — notContaining can discard the shorter interval |
| [EX459](findings.md#ex459) | P0 | Shared Lucene behavior — splitting a negative containment query can admit an excluded term |
| [EX45](findings.md#ex45) | P0 | The fuzzy expansion cap can change membership or fail by execution route |
| [EX460](findings.md#ex460) | P0 | A partial live segment can lose its sum of term frequencies during function preparation |
| [EX466](findings.md#ex466) | P0 | Shared Lucene behavior — before can match a reference at the same initial position |
| [EX467](findings.md#ex467) | P0 | Shared Lucene behavior — disjunction can discard an accepting payload predicate |
| [EX468](findings.md#ex468) | P0 | Shared Lucene behavior — gap filtering rejects adjacent repeated phrases that match inspection accepts |
| [EX475](findings.md#ex475) | P0 | Shared Lucene behavior — an exhausted interval alternative hides an adjacent phrase match |
| [EX47](findings.md#ex47) | P0 | A nested span alternative can advance a shared term past a valid hit |
| [EX491](findings.md#ex491) | P0 | Shared Lucene behavior — unordered near retains a stale maximum end |
| [EX492](findings.md#ex492) | P0 | Shared Lucene behavior — ordered near and containment can skip a shorter alternative |
| [EX503](findings.md#ex503) | P0 | Global Matches can report a span excluded by reader-wide top-term selection |
| [EX504](findings.md#ex504) | P0 | Distinct span-backed function filters can merge and admit a document |
| [EX528](findings.md#ex528) | P0 | Retired 9.0 graph can return a vector ordinal as a document |
| [EX53](findings.md#ex53) | P0 | A resolved ordinal join can reuse stale membership after a deletion |
| [EX60](findings.md#ex60) | P0 | A sort-prefix optimization can replace point membership with different doc values |
| [EX65](findings.md#ex65) | P0 | A bounded prefix filter can choose a different winning term on each leaf |
| [EX714](findings.md#ex714) | P0 | Zero-edit fuzzy search can select the replacement character instead of the exact binary term |
| [EX72](findings.md#ex72) | P0 | Sorted fuzzy search can select per-leaf winners or stop before the global winner |
| [EX73](findings.md#ex73) | P0 | A reversed single slice can strand an equal-key document between pages |
| [EX75](findings.md#ex75) | P0 | Score-only paging can skip the smallest winning float above the bottom |
| [EX80](findings.md#ex80) | P0 | An excluded multivalued document can displace a missing-group vector hit |
| [EX81](findings.md#ex81) | P0 | Collapsed scoring can ignore segment similarity and drop a matching group |
| [EX85](findings.md#ex85) | P0 | Average and median sort keys can lose the next page’s best hit |
| [EX862](findings.md#ex862) | P0 | Direct FST50 output can reopen with an empty postings dictionary |
| [EX939](findings.md#ex939) | P0 | Different regular expressions can reuse the wrong automaton and return each other's hits |
| [EX943](findings.md#ex943) | P0 | Regex matching can exhaust its work budget before reaching a successful alternative |
| [EX949](findings.md#ex949) | P0 | Case-insensitive substring matching can inherit another query's literal automaton |
| [EX97](findings.md#ex97) | P0 | Fuzzy Matches can report a document excluded by reader-wide scoring |
| [EX01](findings.md#ex01) | P1 | Late prohibitions grow a segment-sized exclusion mask |
| [EX02](findings.md#ex02) | P1 | Rejecting two-phase OR clauses cause quadratic shifts |
| [EX08](findings.md#ex08) | P1 | Two distinct keyword fields can reuse the wrong ordinal column |
| [EX09](findings.md#ex09) | P1 | Numeric sort aggregation can reuse a column decoded as another type |
| [EX100](findings.md#ex100) | P1 | An infinite similarity target can return hits instead of a validation error |
| [EX101](findings.md#ex101) | P1 | Full-precision vector rescoring requests a new float buffer for each value |
| [EX103](findings.md#ex103) | P1 | Bayesian scoring can hide a matching term and its positions |
| [EX104](findings.md#ex104) | P1 | Sorted search can reject a valid rescore query before collection |
| [EX106](findings.md#ex106) | P1 | N-gram phrases can match without exposing original terms or match offsets |
| [EX109](findings.md#ex109) | P1 | Fusion can continue after losing every positive weight |
| [EX10](findings.md#ex10) | P1 | The second numeric sort can build a column larger than the cache cap |
| [EX110](findings.md#ex110) | P1 | Opaque fusion clauses bypass nested limits and suppress term metadata |
| [EX111](findings.md#ex111) | P1 | Long sort keys can reach an index-reader function before mandatory rewrite |
| [EX112](findings.md#ex112) | P1 | Managed collector composition can turn two range callbacks into 200 million individual calls |
| [EX113](findings.md#ex113) | P1 | QueryRescorer explanation can materialize every hit to describe one document |
| [EX114](findings.md#ex114) | P1 | Nearest-neighbor float queries can accept an infinite target and return a hit |
| [EX115](findings.md#ex115) | P1 | Retiring live field values can block unrelated updates while freeing the old map |
| [EX116](findings.md#ex116) | P1 | An explanation can invert the hit status of a gapped exact phrase |
| [EX117](findings.md#ex117) | P1 | A single phrase explanation can rebuild position maps over the whole leaf |
| [EX119](findings.md#ex119) | P1 | A phrase existence probe can copy a million intervals before returning |
| [EX11](findings.md#ex11) | P1 | One sparse field value can require a full existence bitmap |
| [EX120](findings.md#ex120) | P1 | Fixed-width point queries can rebuild the same million keys per leaf |
| [EX121](findings.md#ex121) | P1 | A failing before-refresh listener can suppress cleanup for earlier listeners |
| [EX123](findings.md#ex123) | P1 | A blocking refresh requested by a refresh listener can lock the worker against itself |
| [EX124](findings.md#ex124) | P1 | A reader statistic can fail inside a top-N rescore clause |
| [EX125](findings.md#ex125) | P1 | A top-one rescore query can retain every match in a leaf |
| [EX126](findings.md#ex126) | P1 | Selecting ten vector seeds can retain ten million seed matches |
| [EX127](findings.md#ex127) | P1 | SortRescorer can report more exact hits than it reranked |
| [EX128](findings.md#ex128) | P1 | Sort reranking scans every segment for every hit |
| [EX129](findings.md#ex129) | P1 | A minimum sort can decode a million values to read the first one |
| [EX130](findings.md#ex130) | P1 | A keyword sort can inspect two billion slots for one thousand matches |
| [EX131](findings.md#ex131) | P1 | A sparse missing-first string sort can keep scanning after the winner is settled |
| [EX132](findings.md#ex132) | P1 | Final vector hit filtering can scan segment bases quadratically even without deletions |
| [EX134](findings.md#ex134) | P1 | A 1,024-term phrase can hold one MiB of duplicate norm tables |
| [EX137](findings.md#ex137) | P1 | A term match check can expand one million absent positions |
| [EX138](findings.md#ex138) | P1 | Extracting no exact terms from a large term set can copy every key |
| [EX139](findings.md#ex139) | P1 | Vector similarity value sources can reject an existing non-vector field |
| [EX140](findings.md#ex140) | P1 | Fuzzy explanations can claim a rejected hit and give the winner a constant score |
| [EX141](findings.md#ex141) | P1 | One join-frequency explanation can probe every leaf for every source ordinal |
| [EX142](findings.md#ex142) | P1 | Binary grouping can build two fresh byte buffers per hit |
| [EX143](findings.md#ex143) | P1 | A range-map target can fail before the first document is scored |
| [EX145](findings.md#ex145) | P1 | Using the current score as a multiplicative boost can fail at binding |
| [EX146](findings.md#ex146) | P1 | Sorting by a term frequency can fail even after explicit sort rewrite |
| [EX147](findings.md#ex147) | P1 | Floating function ranges accept a double sign and reject Java hexadecimal bounds |
| [EX149](findings.md#ex149) | P1 | Sorting a converted score source can fail before collection |
| [EX14](findings.md#ex14) | P1 | Exhaustive scoring can scan a dense term after a sparse filter ends |
| [EX150](findings.md#ex150) | P1 | A generic function sort can retain a full column before examining one hit |
| [EX151](findings.md#ex151) | P1 | Constant vector similarity can copy both operands on every hit |
| [EX152](findings.md#ex152) | P1 | Explaining MatchAll for document zero can allocate an entire leaf of IDs |
| [EX153](findings.md#ex153) | P1 | A borrowed custom similarity can silently become BM25 in explanations |
| [EX154](findings.md#ex154) | P1 | Blended query construction can exhaust the input before rejecting excess terms |
| [EX156](findings.md#ex156) | P1 | Nested Boolean equality can rehash a quadratic number of nodes |
| [EX157](findings.md#ex157) | P1 | Automatic stop-word setup copies even discarded terms |
| [EX158](findings.md#ex158) | P1 | Direct Boolean construction can consume and accept oversized input |
| [EX160](findings.md#ex160) | P1 | Interval graph builder expands every path before enforcing its limit |
| [EX161](findings.md#ex161) | P1 | A selective filter can still require a full dense vector ordinal scan |
| [EX162](findings.md#ex162) | P1 | Query-backed values can reach scoring with an unbound top-N rescore query |
| [EX163](findings.md#ex163) | P1 | Unused conditional value branch clones two large term sets per leaf |
| [EX164](findings.md#ex164) | P1 | Singleton interval scoring can hold two full position arrays |
| [EX165](findings.md#ex165) | P1 | Interval match inspection gathers all positions and payloads up front |
| [EX166](findings.md#ex166) | P1 | Interval term memoization can bypass payload validation |
| [EX167](findings.md#ex167) | P1 | Interval construction repeatedly compares complete child lists |
| [EX170](findings.md#ex170) | P1 | Nested payload rewrites hold one full query copy per wrapper |
| [EX174](findings.md#ex174) | P1 | Late-interaction values duplicate the query matrix per leaf |
| [EX175](findings.md#ex175) | P1 | Analyzed graph queries can return more alternatives than the builder limit |
| [EX177](findings.md#ex177) | P1 | One configured search field loses its parser boost |
| [EX178](findings.md#ex178) | P1 | Nested parser groups copy their first subtree at each depth |
| [EX179](findings.md#ex179) | P1 | Interval visitors can miss terms and bypass the rewritten clause budget |
| [EX181](findings.md#ex181) | P1 | Span term extraction keeps deep child copies alive during traversal |
| [EX182](findings.md#ex182) | P1 | StableTfl repeats phrase rarity preparation on every qualifying leaf |
| [EX183](findings.md#ex183) | P1 | Checking for default BM25 can revisit a shared similarity exponentially |
| [EX186](findings.md#ex186) | P1 | An exact phrase with gaps can run quadratic repetition detection |
| [EX187](findings.md#ex187) | P1 | Nested spans can verify an expensive child before a cheap rejection |
| [EX189](findings.md#ex189) | P1 | Distance features probe empty document IDs before pruning starts |
| [EX190](findings.md#ex190) | P1 | Long distance selection decodes values beyond the nearest possible match |
| [EX191](findings.md#ex191) | P1 | Multi-valued range scans can buffer every hit before the first collection |
| [EX192](findings.md#ex192) | P1 | Document set queries scan sparse gaps one document at a time |
| [EX194](findings.md#ex194) | P1 | Keyword set search buffers the sum of postings before removing duplicate docs |
| [EX195](findings.md#ex195) | P1 | Top-one feature sorting stores and sorts every hit |
| [EX196](findings.md#ex196) | P1 | Opening feature values can read every posting even on leaves without hits |
| [EX198](findings.md#ex198) | P1 | Geo doc-values predicates load absent IDs and entire point lists before filtering |
| [EX199](findings.md#ex199) | P1 | Required geographic points keep intersecting empty full-leaf bitmaps |
| [EX19](findings.md#ex19) | P1 | Filtered MaxScore computes function values before dropping masked candidates |
| [EX200](findings.md#ex200) | P1 | Geographic CONTAINS bypasses the construction clause budget |
| [EX202](findings.md#ex202) | P1 | Geo3D allocates a dense result even for a single indexed point |
| [EX204](findings.md#ex204) | P1 | Invalid geographic and long distance feature weights can reach collected scores |
| [EX205](findings.md#ex205) | P1 | SimpleText search can report corruption on valid fields without doc values |
| [EX206](findings.md#ex206) | P1 | First SimpleText search copies unrelated columns and expands sparse norms |
| [EX209](findings.md#ex209) | P1 | A sparse numeric update can rebuild an entire dense column on open |
| [EX210](findings.md#ex210) | P1 | Opening multiple postings groups copies their streams into owned buffers |
| [EX211](findings.md#ex211) | P1 | Buffered query deletion stages all matching IDs before cutoff filtering |
| [EX212](findings.md#ex212) | P1 | Completion dictionaries are copied at reader open before any lookup |
| [EX215](findings.md#ex215) | P1 | Reusing an identical global ordinal map can require quadratic work under a mutex |
| [EX216](findings.md#ex216) | P1 | Doc-values-only refresh reopens unchanged segment resources |
| [EX217](findings.md#ex217) | P1 | Proven dense numeric ranges still decode each value |
| [EX219](findings.md#ex219) | P1 | Standalone numeric range lookup decodes a full row before checking its first value |
| [EX21](findings.md#ex21) | P1 | Boost construction and folding can admit invalid scoring factors |
| [EX221](findings.md#ex221) | P1 | Nearest-neighbor traversal retains popped tree nodes until completion |
| [EX222](findings.md#ex222) | P1 | A sparse latitude-longitude distance search always builds a full bitmap |
| [EX224](findings.md#ex224) | P1 | Sparse point geometry intersections allocate dense results |
| [EX227](findings.md#ex227) | P1 | Sparse binary shape predicates probe every live document ID |
| [EX228](findings.md#ex228) | P1 | Shape and range queries cannot read optional compressed binary values written by Rust |
| [EX229](findings.md#ex229) | P1 | Geo3D distance sorts materialize a whole row before reducing it |
| [EX231](findings.md#ex231) | P1 | DocumentClause can discard an inner constant boost |
| [EX233](findings.md#ex233) | P1 | Repeated indexed ranges can fill a temporary vector with duplicate document IDs |
| [EX234](findings.md#ex234) | P1 | Binary range intersections probe all document IDs on sparse leaves |
| [EX236](findings.md#ex236) | P1 | A full-domain long range can lose a doc-values-only hit |
| [EX240](findings.md#ex240) | P1 | Drill-sideways dimensions bypass reader-level nested clause checks |
| [EX241](findings.md#ex241) | P1 | An already expired search timeout does not stop direct drill-sideways collection |
| [EX243](findings.md#ex243) | P1 | FuzzyLikeThis loses the synthetic total term frequency for language models |
| [EX244](findings.md#ex244) | P1 | FuzzyLikeThis collects all initial variants before narrowing its edit bound |
| [EX245](findings.md#ex245) | P1 | Direct FuzzyLikeThis rewrite can return an oversized Boolean tree |
| [EX247](findings.md#ex247) | P1 | Identity ordinal mappings retain full arrays for every leaf |
| [EX248](findings.md#ex248) | P1 | The run-skipping ordinal fallback can build the same large map twice |
| [EX249](findings.md#ex249) | P1 | Unscored global joins retain one complete bitset per slice |
| [EX24](findings.md#ex24) | P1 | Direct multi-phrase scoring can weight identical hits differently across leaves |
| [EX250](findings.md#ex250) | P1 | Scored numeric joins retain a vector for each point key |
| [EX251](findings.md#ex251) | P1 | Term joins copy distinct source keys twice before target search |
| [EX254](findings.md#ex254) | P1 | Function-based parent mask construction lacks prepared sources |
| [EX255](findings.md#ex255) | P1 | Parent filters stage matching IDs before building dense bitmaps |
| [EX256](findings.md#ex256) | P1 | Long-lived parent producers retain masks for retired segments |
| [EX257](findings.md#ex257) | P1 | A custom join combiner named sum can merge with the built-in sum |
| [EX259](findings.md#ex259) | P1 | Using a scored ordinal join as a filter copies all membership words per leaf |
| [EX25](findings.md#ex25) | P1 | A singleton phrase term can force full copies of common postings |
| [EX260](findings.md#ex260) | P1 | Parent MIN sorting buffers every value of a multi-valued child |
| [EX262](findings.md#ex262) | P1 | Adaptive vector search can reserve 381 MiB for one vector |
| [EX267](findings.md#ex267) | P1 | A rounded adaptive bound can discard the best vector in a flat scan |
| [EX271](findings.md#ex271) | P1 | The document KNN adapter also accepts infinite float targets |
| [EX273](findings.md#ex273) | P1 | Buffered request cache can retain 16 MB of absent keys on a 1 MiB allowance |
| [EX275](findings.md#ex275) | P1 | MemoryIndex matches can lose a literal regular-expression match |
| [EX276](findings.md#ex276) | P1 | An enabled but empty payload channel can make an interval query fail |
| [EX279](findings.md#ex279) | P1 | MoreLikeThis field discovery and lookup perform quadratic comparisons |
| [EX286](findings.md#ex286) | P1 | Text StringField matches can report zero-length offsets |
| [EX288](findings.md#ex288) | P1 | MemoryIndex rejects valid vector-bearing documents |
| [EX28](findings.md#ex28) | P1 | Function score explanations can report a hit rejected by the minimum |
| [EX292](findings.md#ex292) | P1 | Freezing MemoryIndex retains another full payload copy |
| [EX294](findings.md#ex294) | P1 | MemoryIndex matches can fail for an existing normed field |
| [EX296](findings.md#ex296) | P1 | MoreLikeThis can choose the wrong top term on partial live segments |
| [EX298](findings.md#ex298) | P1 | Concurrent cold searches can each build the same MemoryIndex directory |
| [EX299](findings.md#ex299) | P1 | Composite term iteration scans all leaves twice per distinct term |
| [EX29](findings.md#ex29) | P1 | A boosted function explanation can score an unconfirmed phrase approximation |
| [EX300](findings.md#ex300) | P1 | Composite postings fully decode every leaf before the first read |
| [EX302](findings.md#ex302) | P1 | Three-way unordered span ties can change scored frequency |
| [EX304](findings.md#ex304) | P1 | Refreshing against a different writer can suppress a changed reader |
| [EX309](findings.md#ex309) | P1 | Returning one point hit retains the entire hit buffer |
| [EX30](findings.md#ex30) | P1 | Boolean rewriting can merge distinct numeric function decoders |
| [EX310](findings.md#ex310) | P1 | The public point-set collector buffers duplicate hits before deduplication |
| [EX312](findings.md#ex312) | P1 | Adding timeout support can turn graph search into a full vector scan |
| [EX316](findings.md#ex316) | P1 | Remapped global ordinal views charge shared arrays repeatedly |
| [EX318](findings.md#ex318) | P1 | A timeout wrapper can decode ten million postings for one document’s offsets |
| [EX31](findings.md#ex31) | P1 | Function score wrappers can hide matching terms and positions |
| [EX322](findings.md#ex322) | P1 | Per-hit reader lookups repeatedly rebuild all leaf contexts |
| [EX323](findings.md#ex323) | P1 | Holding a cache key can prevent its own close-based eviction |
| [EX324](findings.md#ex324) | P1 | Merged field metadata silently selects the first incompatible schema |
| [EX327](findings.md#ex327) | P1 | Writer reordering duplicates both directions of the document map |
| [EX329](findings.md#ex329) | P1 | Writer merges can retain stored fields suppressed by a custom reader |
| [EX32](findings.md#ex32) | P1 | Explaining one term can collect all live posting pairs |
| [EX331](findings.md#ex331) | P1 | Maximum-term lookup can copy an entire frozen vocabulary |
| [EX332](findings.md#ex332) | P1 | Generic binary impacts eagerly load postings and discard block bounds |
| [EX337](findings.md#ex337) | P1 | Parallel stored field retrieval can do quadratic metadata work |
| [EX338](findings.md#ex338) | P1 | Sparse term-vector reads scan the full parallel field table three times |
| [EX339](findings.md#ex339) | P1 | A parallel stored-only field can be delivered under an unrelated field number |
| [EX33](findings.md#ex33) | P1 | Explaining an index-or-doc-values or synonym query can enumerate the whole leaf |
| [EX341](findings.md#ex341) | P1 | Nested parallel and composite metadata calls can triple at every level |
| [EX344](findings.md#ex344) | P1 | Parallel integrity checks double at each wrapping layer |
| [EX345](findings.md#ex345) | P1 | One sparse numeric iteration step can allocate over 418 MB outside the cache |
| [EX346](findings.md#ex346) | P1 | A one-value column can allocate 12 MB of rank data on a cold miss |
| [EX352](findings.md#ex352) | P1 | Positions-only retrieval materializes unrequested payloads twice |
| [EX354](findings.md#ex354) | P1 | Reading point sizes across a wide schema repeats three linear lookups |
| [EX357](findings.md#ex357) | P1 | Reader sort selectors can silently ignore single-valued columns |
| [EX358](findings.md#ex358) | P1 | An incompatible reader sort field is treated as absent |
| [EX359](findings.md#ex359) | P1 | An already sorted view refuses valid nearest-vector search |
| [EX35](findings.md#ex35) | P1 | Point range and set validation can reject valid selectively indexed fields |
| [EX360](findings.md#ex360) | P1 | Already ordered numeric leaves still allocate full sort staging arrays |
| [EX363](findings.md#ex363) | P1 | Repeated sorted-reader column requests rebuild the same field |
| [EX365](findings.md#ex365) | P1 | Docs-only remapped postings sort a full permutation and carry unused frequencies |
| [EX366](findings.md#ex366) | P1 | Requesting only document IDs from a term vector duplicates every payload |
| [EX370](findings.md#ex370) | P1 | A reader close callback can deadlock while checking manager state |
| [EX371](findings.md#ex371) | P1 | Managers built from an existing near-real-time reader can miss uncommitted updates |
| [EX373](findings.md#ex373) | P1 | Truncating a sort rescore can attach another document’s score |
| [EX374](findings.md#ex374) | P1 | Keyword reranking reopens and decompresses a dictionary block per hit |
| [EX375](findings.md#ex375) | P1 | Dynamic covering queries scan every clause twice per candidate |
| [EX378](findings.md#ex378) | P1 | A lifetime-manager pruner can deadlock on a normal lookup |
| [EX379](findings.md#ex379) | P1 | A faulty searcher factory can silently discard a successful refresh |
| [EX37](findings.md#ex37) | P1 | A missing-value sentinel can force a full sorted-range ID vector |
| [EX381](findings.md#ex381) | P1 | Returning one reranked hit can retain capacity for ten million |
| [EX382](findings.md#ex382) | P1 | A scored term automaton buffers the entire leaf before returning one hit |
| [EX383](findings.md#ex383) | P1 | Term automata scan the complete term list twice per document |
| [EX384](findings.md#ex384) | P1 | SimpleText writer conversion retains dense norms for every field |
| [EX385](findings.md#ex385) | P1 | SimpleText conversion stages all postings together before writing |
| [EX388](findings.md#ex388) | P1 | Sparse metric aggregation builds and scans a full leaf bitmap |
| [EX38](findings.md#ex38) | P1 | A sparse numeric range can probe every document without a skipper |
| [EX394](findings.md#ex394) | P1 | Opening the SimpleText adapter copies existing native segment bytes into memory |
| [EX395](findings.md#ex395) | P1 | Impossible optional minimum can dominate exact-count planning |
| [EX396](findings.md#ex396) | P1 | Near-dense soft-delete helpers stage every marked ID |
| [EX397](findings.md#ex397) | P1 | Matched term offsets scan every query term and duplicate text per occurrence |
| [EX398](findings.md#ex398) | P1 | Unchanged soft-delete leaves can rebuild masks on refresh |
| [EX399](findings.md#ex399) | P1 | Direct span search collects all term positions even for impossible near queries |
| [EX39](findings.md#ex39) | P1 | Point-set collection can buffer every duplicate point before deduplication |
| [EX404](findings.md#ex404) | P1 | IVF exact fallback reserves the full exploration queue even for one accepted vector |
| [EX405](findings.md#ex405) | P1 | Selective IVF fallback ignores the supplied KNN deadline |
| [EX407](findings.md#ex407) | P1 | Exact similarity tests every ordinal for a singleton filter |
| [EX408](findings.md#ex408) | P1 | Exact diversified KNN rescans the parent bitmap for every sibling |
| [EX416](findings.md#ex416) | P1 | Grouped exact fallback holds every group even for one winner |
| [EX417](findings.md#ex417) | P1 | Grouped refill stores whole-group scratch despite 64-vector scoring batches |
| [EX420](findings.md#ex420) | P1 | One sparse vector can require a full live-mask walk per query |
| [EX422](findings.md#ex422) | P1 | One Word2Vec load blocks unrelated provider lookups |
| [EX423](findings.md#ex423) | P1 | Filesystem Word2Vec loading buffers the whole ZIP before reading the model |
| [EX424](findings.md#ex424) | P1 | Each known Word2Vec token allocates a dictionary-sized visited bitmap |
| [EX429](findings.md#ex429) | P1 | Parent sorting treats an existing field without doc values as missing |
| [EX430](findings.md#ex430) | P1 | Filtered child KNN builds parent masks on leaves missing the vector field |
| [EX432](findings.md#ex432) | P1 | Resolved global join can execute an unrevised reader-dependent target |
| [EX433](findings.md#ex433) | P1 | Warm global join column reconstructs all matches before a selective conjunction |
| [EX434](findings.md#ex434) | P1 | Cloned join queries repeatedly hash complete membership or key arrays |
| [EX435](findings.md#ex435) | P1 | Reader-dependent child or parent clauses can fail inside block joins |
| [EX436](findings.md#ex436) | P1 | ParentsChildren iteration repeatedly scans the same empty parent words |
| [EX438](findings.md#ex438) | P1 | Boosted numeric join explanation disagrees with the returned score |
| [EX439](findings.md#ex439) | P1 | Custom parent-child combination survives a rewrite that restores Java’s default sum |
| [EX43](findings.md#ex43) | P1 | A wide trailing alternative slot can double exact phrase frequency |
| [EX441](findings.md#ex441) | P1 | Rejected parent hits can copy a full sort term per comparison |
| [EX443](findings.md#ex443) | P1 | Common terms rewrite duplicates retained term payloads |
| [EX448](findings.md#ex448) | P1 | One parent explanation can repeatedly materialize all child postings |
| [EX44](findings.md#ex44) | P1 | An empty secondary slot can panic a wide multi-phrase scorer |
| [EX450](findings.md#ex450) | P1 | Unscored parent joins deep-clone child term sets per leaf |
| [EX453](findings.md#ex453) | P1 | Reading a constant literal as a string copies it on every request |
| [EX456](findings.md#ex456) | P1 | Shared Lucene behavior — default function grouping loses presence and integer precision |
| [EX457](findings.md#ex457) | P1 | Generic function sorts can reach collection without automatic rewrite |
| [EX461](findings.md#ex461) | P1 | Repeated term frequency arguments copy the same key for every leaf |
| [EX463](findings.md#ex463) | P1 | Ordered interval minimization repeatedly copies an unchanged nested term |
| [EX464](findings.md#ex464) | P1 | Nested containment match inspection retains copies of the entire inner phrase |
| [EX469](findings.md#ex469) | P1 | Shared Lucene behavior — combining required intervals with different pivots makes scores order dependent |
| [EX470](findings.md#ex470) | P1 | Shared Lucene behavior — finite sigmoid inputs can yield a NaN explanation |
| [EX471](findings.md#ex471) | P1 | Public sigmoid parameters can disagree with the cached power |
| [EX473](findings.md#ex473) | P1 | Even an absent field can require three additional copies of interval phrase terms |
| [EX474](findings.md#ex474) | P1 | Zero minimum interval count can leave the scorer looping without progress |
| [EX477](findings.md#ex477) | P1 | Shared Lucene behavior — interval expansion limits differ between scoring and match inspection |
| [EX478](findings.md#ex478) | P1 | Equality of two small nested interval disjunctions can require over a billion leaf comparisons |
| [EX479](findings.md#ex479) | P1 | A compiled interval automaton can be rebuilt for every field-bearing leaf |
| [EX480](findings.md#ex480) | P1 | Adding ordered interval layers repeatedly clones the entire existing source |
| [EX481](findings.md#ex481) | P1 | Scored interval prefix expansion retains every expanded term before opening postings |
| [EX483](findings.md#ex483) | P1 | Frequent span rewrite buffers a whole leaf even for top one |
| [EX484](findings.md#ex484) | P1 | Unordered near with an explicit gap walks every skipped position |
| [EX489](findings.md#ex489) | P1 | A field mask can suppress payload scoring and reverse the top hit |
| [EX48](findings.md#ex48) | P1 | A span OR over masked fields can score every hit zero |
| [EX490](findings.md#ex490) | P1 | A null payload check can decode every occurrence on a field without payloads |
| [EX493](findings.md#ex493) | P1 | Nested payload-only scoring can return four instead of one |
| [EX494](findings.md#ex494) | P1 | Distinct payload decoders force quadratic Boolean rewrite comparisons |
| [EX496](findings.md#ex496) | P1 | Singleton payload checks can materialize a whole document before accepting position one |
| [EX49](findings.md#ex49) | P1 | Requesting one span match can clone term bytes for every position |
| [EX500](findings.md#ex500) | P1 | A leading empty span OR suppresses scoring, match reporting and clause counting |
| [EX501](findings.md#ex501) | P1 | Scored span disjunctions recreate all scoring keys twice per matching leaf |
| [EX502](findings.md#ex502) | P1 | A populated span mask field can reorder hits across unequal leaves |
| [EX506](findings.md#ex506) | P1 | Plain span match inspection copies payloads to recover offsets |
| [EX507](findings.md#ex507) | P1 | An adaptive numeric encoding can consume over 800 MB before rejection |
| [EX509](findings.md#ex509) | P1 | The wildcard DFA cache undercounts live ranges and offsets |
| [EX511](findings.md#ex511) | P1 | Eager determinization can retain hundreds of MB below the state ceiling |
| [EX516](findings.md#ex516) | P1 | Dropping a completed SimpleText point writer can remove another writer’s spill |
| [EX518](findings.md#ex518) | P1 | Each BKD spill creation lists and sorts unrelated directory entries |
| [EX519](findings.md#ex519) | P1 | Filesystem BKD spill partition reads the entire file into heap |
| [EX520](findings.md#ex520) | P1 | Recomputing BKD bounds copies a whole partition even on mapped input |
| [EX524](findings.md#ex524) | P1 | Legacy composite integrity check misses raw vector corruption |
| [EX525](findings.md#ex525) | P1 | Legacy payload filters repeatedly decode the complete posting list |
| [EX526](findings.md#ex526) | P1 | Legacy direct phrase lookup expands positions outside candidate set |
| [EX52](findings.md#ex52) | P1 | Ordinal and block join explanations lose the segment reader |
| [EX532](findings.md#ex532) | P1 | Legacy scalar leaf view can hide rows when raw vectors were dropped |
| [EX538](findings.md#ex538) | P1 | Offline BKD median recursion keeps ancestor file buffers live |
| [EX545](findings.md#ex545) | P1 | Field scratch slots can retain large decoded blocks after iteration |
| [EX546](findings.md#ex546) | P1 | Repeated wildcard walks can report false corruption on a filtered view |
| [EX547](findings.md#ex547) | P1 | Term count cap permits gigabyte wildcard side indexes with no pruning |
| [EX548](findings.md#ex548) | P1 | Tightening fuzzy edits before iteration skips the empty term |
| [EX549](findings.md#ex549) | P1 | BlockTerms writing retains field sized posting state arrays |
| [EX54](findings.md#ex54) | P1 | A scored ordinal join can reconstruct a dense score column for one accepted key |
| [EX551](findings.md#ex551) | P1 | Fixed gap reader expands both packed address tables at open |
| [EX558](findings.md#ex558) | P1 | Current BlockTree open and repeated field lookup scan field arrays |
| [EX55](findings.md#ex55) | P1 | An empty multi-phrase child can dilute a log-odds fusion score |
| [EX560](findings.md#ex560) | P1 | BlockTree trie builder retains complete prefixes until root serialization |
| [EX563](findings.md#ex563) | P1 | Lazy lookup by term rejects valid pulsed terms |
| [EX564](findings.md#ex564) | P1 | One pending term can pin an entire streaming merge window |
| [EX567](findings.md#ex567) | P1 | Valid ordinal intersection can panic crossing to a shorter floor block |
| [EX568](findings.md#ex568) | P1 | Routed Ords dictionary open rebuilds a second dictionary |
| [EX570](findings.md#ex570) | P1 | Ordinal dictionary writing shares full field validation arrays |
| [EX573](findings.md#ex573) | P1 | Fresh ordinal iterator loses restored state on first next |
| [EX575](findings.md#ex575) | P1 | Default Bloom sizing can retain 128 MiB per sparse field during writing |
| [EX578](findings.md#ex578) | P1 | Compiled dictionary walks discard the common suffix prefilter |
| [EX57](findings.md#ex57) | P1 | Combined-field execution accepts inconsistent norm settings |
| [EX582](findings.md#ex582) | P1 | Zero sized routing batches never drain pending vectors |
| [EX583](findings.md#ex583) | P1 | Sparse realtime vector fields reserve chunks missing from RAM accounting |
| [EX585](findings.md#ex585) | P1 | Nonlive flush builds graphs that the small field threshold discards |
| [EX586](findings.md#ex586) | P1 | Graph RAM accounting locks every flush graph twice per vector document |
| [EX588](findings.md#ex588) | P1 | Replacing an external codec name can change decoding of existing segments |
| [EX58](findings.md#ex58) | P1 | Synthetic unit norms can lower a valid combined-field BM25 score |
| [EX594](findings.md#ex594) | P1 | Buffered vector collector sizes its heap from unrelated segments |
| [EX596](findings.md#ex596) | P1 | Selective buffered KNN still scans every ordinal twice with a filter |
| [EX597](findings.md#ex597) | P1 | Live graph reuse duplicates adjacency storage under insertion lock |
| [EX598](findings.md#ex598) | P1 | Concurrent cold completion reads can copy the same FST repeatedly |
| [EX59](findings.md#ex59) | P1 | Boolean multi-term rewrite can expand a whole leaf before rejecting excess clauses |
| [EX601](findings.md#ex601) | P1 | Compound packing holds input copies alongside complete output |
| [EX603](findings.md#ex603) | P1 | Completion writer duplicates per occurrence payloads before building suggestions |
| [EX604](findings.md#ex604) | P1 | Completion FST serialization can retain three body copies |
| [EX611](findings.md#ex611) | P1 | Uniform numeric writer stages a full transformed column before packing |
| [EX617](findings.md#ex617) | P1 | Address compression stages every end offset and copies packed bytes |
| [EX620](findings.md#ex620) | P1 | Opening doc values can accept data from the wrong segment |
| [EX624](findings.md#ex624) | P1 | Sorted dictionary writer duplicates term references for every key |
| [EX627](findings.md#ex627) | P1 | Incomplete skip intervals can silently hide matching documents |
| [EX62](findings.md#ex62) | P1 | A small constant-score page can repeatedly scan an almost empty segment-sized bitset |
| [EX636](findings.md#ex636) | P1 | Sparse multivalue streaming expands presence to the requested end |
| [EX639](findings.md#ex639) | P1 | Oversized sorted numeric window allocates before checking offset capacity |
| [EX63](findings.md#ex63) | P1 | Direct exhaustive term scoring builds all frequency pairs before collection |
| [EX641](findings.md#ex641) | P1 | Skip index construction duplicates an entire column even for one interval |
| [EX648](findings.md#ex648) | P1 | Standalone sparse numeric scan visits absent IDs despite cursor reuse |
| [EX64](findings.md#ex64) | P1 | Exhaustive required-plus-optional batching scans every optional leg per hit |
| [EX655](findings.md#ex655) | P1 | A doc-values update can leave an indexed point and its numeric value out of sync |
| [EX657](findings.md#ex657) | P1 | The writer lacks Java’s single-value replacement for sorted numeric lists |
| [EX658](findings.md#ex658) | P1 | One sparse doc-values update stages a slot for every segment document |
| [EX659](findings.md#ex659) | P1 | A binary reset can re-copy every surviving payload during generation encoding |
| [EX666](findings.md#ex666) | P1 | Sparse sorted set writing can copy every repeated term before deduplication |
| [EX672](findings.md#ex672) | P1 | Adaptive compression can retain the losing representation’s buffer capacity |
| [EX675](findings.md#ex675) | P1 | Typed enumeration retains a full byte output per prefix level |
| [EX677](findings.md#ex677) | P1 | Typed ceiling can skip the accepted empty key after the maximum integer |
| [EX678](findings.md#ex678) | P1 | Full BYTE4 label span overflows fixed arc layout selection |
| [EX681](findings.md#ex681) | P1 | Typed descent has no stopping condition for a cyclic nonfinal arc |
| [EX683](findings.md#ex683) | P1 | Large continuous FST nodes can receive an undersized arc buffer and panic |
| [EX684](findings.md#ex684) | P1 | The FST suffix budget counts packed storage while retaining expanded arc keys |
| [EX690](findings.md#ex690) | P1 | The byte-output reader rejects a valid BYTE4 node ending at the largest label |
| [EX692](findings.md#ex692) | P1 | The standalone FST enumerator keeps identical byte outputs at every key depth |
| [EX693](findings.md#ex693) | P1 | Saving a pre-v8 BYTE2 FST changes its accepted labels in both ports |
| [EX696](findings.md#ex696) | P1 | The simplified FST and weighted suggester retain every input prefix before deduplication |
| [EX69](findings.md#ex69) | P1 | Custom slices can collect the same leaf twice |
| [EX706](findings.md#ex706) | P1 | The shortest path queue can move quadratically many entries |
| [EX707](findings.md#ex707) | P1 | Duplicate filtering rescans accumulated suggestion bytes until the separator |
| [EX713](findings.md#ex713) | P1 | A malformed byte prefix can panic during fuzzy query execution |
| [EX715](findings.md#ex715) | P1 | Zero-edit fallback can clear an entire distance row for every character of every equal-length term |
| [EX716](findings.md#ex716) | P1 | Cached fuzzy patterns without a DFA can occupy many times the cache budget |
| [EX71](findings.md#ex71) | P1 | Nested minimum-score functions can make preparation exponential |
| [EX724](findings.md#ex724) | P1 | Default direct vector search skips request cancellation |
| [EX736](findings.md#ex736) | P1 | Concurrent graph merge finishes deletion repair before starting workers |
| [EX738](findings.md#ex738) | P1 | Copying an earlier graph prefix can include links to later nodes |
| [EX74](findings.md#ex74) | P1 | Competitive group insertions can move half the retained slots per hit |
| [EX753](findings.md#ex753) | P1 | Signed jump counts disable IndexedDISI skipping near the document limit |
| [EX755](findings.md#ex755) | P1 | Lightly deleted segments retain a dense live-document mask |
| [EX761](findings.md#ex761) | P1 | A version seek can lose the current ID after sequential descent in both ports |
| [EX76](findings.md#ex76) | P1 | Merging sorted slices retains space for all local hits |
| [EX770](findings.md#ex770) | P1 | HNSW serialization stages all cumulative offsets before block encoding |
| [EX77](findings.md#ex77) | P1 | Transient values-source sorts retain their comparators for the life of the process |
| [EX786](findings.md#ex786) | P1 | Successful chained LZ4 probes bypass the retry budget in both implementations |
| [EX78](findings.md#ex78) | P1 | A one-hit newest-N search can heap-order every skip interval |
| [EX791](findings.md#ex791) | P1 | Direct low-frequency totals can turn negative in both ports |
| [EX794](findings.md#ex794) | P1 | Direct opening stages full occurrence lists during repacking |
| [EX805](findings.md#ex805) | P1 | Routed FST50 opening copies the FST and expands the complete vocabulary |
| [EX807](findings.md#ex807) | P1 | FST50 writing retains an entire field of posting state before dictionary construction |
| [EX816](findings.md#ex816) | P1 | Segment open validates norms by scanning fields repeatedly |
| [EX817](findings.md#ex817) | P1 | Norms writing checks every pair of field numbers |
| [EX818](findings.md#ex818) | P1 | Norms preparation copies all dense values even for constants |
| [EX822](findings.md#ex822) | P1 | OfflineSorter fixed-width partitions retain redundant native offsets |
| [EX824](findings.md#ex824) | P1 | Filesystem offline sort holds full inputs despite partitioning |
| [EX82](findings.md#ex82) | P1 | One grouped nearest-neighbor hit can require two full document arrays |
| [EX83](findings.md#ex83) | P1 | Dense range collection can rescan the remaining match bitmap quadratically |
| [EX848](findings.md#ex848) | P1 | CheckIndex retains every decoded point through a second tree walk |
| [EX84](findings.md#ex84) | P1 | Sparse numeric competition can allocate a full leaf bitmap for 1,024 values |
| [EX853](findings.md#ex853) | P1 | Range helpers can buffer every matching point before reducing to documents |
| [EX863](findings.md#ex863) | P1 | A named FST50 wrapper can write a dictionary that group validation refuses |
| [EX867](findings.md#ex867) | P1 | One small foreign dictionary forces whole-merge postings materialization for unrelated native fields |
| [EX86](findings.md#ex86) | P1 | Reservoir sampling first copies the entire field vocabulary |
| [EX871](findings.md#ex871) | P1 | A native point merge stages every surviving point in the current field |
| [EX872](findings.md#ex872) | P1 | Streaming point inputs still retain all three encoded files until the last field |
| [EX873](findings.md#ex873) | P1 | Point merging rebuilds the schema lookup tables once per point field |
| [EX87](findings.md#ex87) | P1 | Exact similarity clauses buffer every passing vector twice before collection |
| [EX88](findings.md#ex88) | P1 | Term extraction treats blended and combined field queries as opaque |
| [EX891](findings.md#ex891) | P1 | A single legacy highlight lookup materializes all matching documents |
| [EX892](findings.md#ex892) | P1 | Flat positions decode unused payloads and offsets into whole-term columns |
| [EX895](findings.md#ex895) | P1 | Flat positions reject a known oversized result after constructing two 16 GiB vectors |
| [EX897](findings.md#ex897) | P1 | Highlight offsets retain every payload of the target document |
| [EX89](findings.md#ex89) | P1 | Blended Boolean rewrites can bypass the nested clause limit |
| [EX902](findings.md#ex902) | P1 | Wide position skip counts preserve a target after more than two billion occurrences |
| [EX905](findings.md#ex905) | P1 | The native postings consumer holds every encoded file of a group before writing |
| [EX906](findings.md#ex906) | P1 | Position writing stages three full occurrence columns and retains block pointers even for singletons |
| [EX908](findings.md#ex908) | P1 | Wide competitive norms can shift over 33 million entries per span |
| [EX90](findings.md#ex90) | P1 | Combined-field matches lose field names, positions and offsets |
| [EX917](findings.md#ex917) | P1 | Large custom norms can overflow level-one impact lengths in both writers |
| [EX91](findings.md#ex91) | P1 | A singleton vector filter can keep two full leaf masks alive |
| [EX921](findings.md#ex921) | P1 | Streaming Zstandard term groups retain the full field and rebuild descriptors at close |
| [EX923](findings.md#ex923) | P1 | Interleaving sorted segments makes another complete payload run for a common term |
| [EX926](findings.md#ex926) | P1 | Forgy tie order can change the partition beyond renumbering |
| [EX92](findings.md#ex92) | P1 | Rescoring one document can collect the entire inner query |
| [EX934](findings.md#ex934) | P1 | Positional batches retain one full layout even for every singleton term |
| [EX935](findings.md#ex935) | P1 | One positional term can exceed the streaming spill threshold by two orders of magnitude |
| [EX93](findings.md#ex93) | P1 | Preparing a query-backed sort materializes one optional value per physical document |
| [EX944](findings.md#ex944) | P1 | Variable-width interval matching repeatedly scans leading zeros |
| [EX946](findings.md#ex946) | P1 | Substring regexp preprocessing expands nested exact repeats before automaton limits |
| [EX947](findings.md#ex947) | P1 | A fixed regexp repeat can leave a million unnecessary doc-values candidates |
| [EX94](findings.md#ex94) | P1 | Sparse doc-values prefix matching can visit every document |
| [EX951](findings.md#ex951) | P1 | Case folding expands a singleton range inside a mixed character class |
| [EX952](findings.md#ex952) | P1 | Case-insensitive regex misses Lucene's paired ST ligatures |
| [EX953](findings.md#ex953) | P1 | The first scalar-vector lookup checksums every encoded row |
| [EX954](findings.md#ex954) | P1 | Quantized vector merges retain the entire encoded group in memory |
| [EX95](findings.md#ex95) | P1 | Some incompatible doc-values fields silently behave like absent fields |
| [EX962](findings.md#ex962) | P1 | Asymmetric HNSW merges retain every query code and repeat row centering |
| [EX972](findings.md#ex972) | P1 | Finite Euclidean inputs can produce different scalar search results after overflow |
| [EX973](findings.md#ex973) | P1 | SimpleText publication can fail when a valid point field first needs to spill |
| [EX974](findings.md#ex974) | P1 | SimpleText point trees with leaf capacity one can panic during finish |
| [EX98](findings.md#ex98) | P1 | Checking one prefix match eagerly processes every expansion |
| [EX99](findings.md#ex99) | P1 | A fixed-hit query can scan the list of leaf bases quadratically |
| [EX03](findings.md#ex03) | P2 | Nested dismax reserves unused batch buffers in scalar WAND |
| [EX04](findings.md#ex04) | P2 | Nested WAND can expose much wider block bounds to MaxScore |
| [EX05](findings.md#ex05) | P2 | A selective bit filter cannot lead one required-plus-optional path |
| [EX06](findings.md#ex06) | P2 | Constant-score MaxScore children refill smaller batches |
| [EX07](findings.md#ex07) | P2 | The native dismax constructor accepts out-of-range ties |
| [EX105](findings.md#ex105) | P2 | A rare combined-field hit can initialize a 128 KiB norm table per leaf |
| [EX107](findings.md#ex107) | P2 | Two concurrent closes can report a spurious AlreadyClosed error |
| [EX122](findings.md#ex122) | P2 | Removing a repeated refresh listener can remove every registration |
| [EX12](findings.md#ex12) | P2 | An unreadable points header can become a zero existence count |
| [EX133](findings.md#ex133) | P2 | HNSW strategy accepts percentages outside the Java range |
| [EX135](findings.md#ex135) | P2 | Multi-model explanations can duplicate an entire frequency tree per child |
| [EX136](findings.md#ex136) | P2 | Synonym visitation can bypass a visitor’s SHOULD policy |
| [EX13](findings.md#ex13) | P2 | Dense intersection keeps filling windows after candidates become sparse |
| [EX159](findings.md#ex159) | P2 | Rust rejects descending multi-phrase slots accepted by exact Java matching |
| [EX15](findings.md#ex15) | P2 | Sparse zero-tie dismax repeatedly scans exhausted term heads |
| [EX168](findings.md#ex168) | P2 | Enumerating Boolean match fields repeatedly scans prior field names |
| [EX16](findings.md#ex16) | P2 | A sole surviving dismax can open its term legs three times |
| [EX171](findings.md#ex171) | P2 | Payload checking copies the expected byte list on every participating leaf |
| [EX172](findings.md#ex172) | P2 | Default double-value explanations round the supplied score before conversion |
| [EX17](findings.md#ex17) | P2 | The assertion wrapper misses a premature empty score batch |
| [EX180](findings.md#ex180) | P2 | A masked span can disclose terms to a visitor that rejected its public field |
| [EX184](findings.md#ex184) | P2 | Explaining one field clones unrelated similarity mappings |
| [EX188](findings.md#ex188) | P2 | The test-only block pruning oracle skips the landing posting |
| [EX18](findings.md#ex18) | P2 | Profiled deep query trees retain cubic path storage |
| [EX193](findings.md#ex193) | P2 | Sorted range bulk scoring bypasses range-aware collectors |
| [EX197](findings.md#ex197) | P2 | Sigmoid feature scoring expresses an invariant power inside the hit loop |
| [EX201](findings.md#ex201) | P2 | Comparing reordered geographic point lists takes quadratic work |
| [EX203](findings.md#ex203) | P2 | Boxed Geo3D queries lose concrete value equality |
| [EX20](findings.md#ex20) | P2 | Union count can overflow on unused words of the last legal window |
| [EX213](findings.md#ex213) | P2 | Host live masks can report more live documents than exist |
| [EX218](findings.md#ex218) | P2 | Retrying a failed point open can report success on partial state |
| [EX226](findings.md#ex226) | P2 | Equivalent shape queries compare unequal through DocumentQuery |
| [EX22](findings.md#ex22) | P2 | Raw nested boosts trade one temporary vector for quadratic traversal |
| [EX232](findings.md#ex232) | P2 | FieldExists trait objects compare by address even for the same field |
| [EX235](findings.md#ex235) | P2 | A deleted short binary range can fail a search before live filtering |
| [EX237](findings.md#ex237) | P2 | A numeric field query can accept incompatible binary doc values |
| [EX238](findings.md#ex238) | P2 | Document set and range queries fall back to identity equality |
| [EX242](findings.md#ex242) | P2 | Drill-sideways window scratch uses three machine-width arrays |
| [EX246](findings.md#ex246) | P2 | FuzzyLikeThis repeatedly recounts live document masks |
| [EX252](findings.md#ex252) | P2 | Equal-priority overflow changes the selected facet ordinal |
| [EX258](findings.md#ex258) | P2 | Parent producer equality can discard distinct function predicates during rewrite |
| [EX261](findings.md#ex261) | P2 | Parent sorting probes every sibling even for a sparse child filter |
| [EX265](findings.md#ex265) | P2 | A failed segment collector can leave the scorer running to completion |
| [EX266](findings.md#ex266) | P2 | The segment manager accepts inconsistent collector score modes |
| [EX268](findings.md#ex268) | P2 | Adaptive HNSW can miss a change to the expansion threshold |
| [EX269](findings.md#ex269) | P2 | Recall sampling can permanently exceed its advertised maximum fraction |
| [EX26](findings.md#ex26) | P2 | Distinct impact frequencies can make a phrase bound quadratic |
| [EX270](findings.md#ex270) | P2 | Staged flat IVF searches retain every segment shortlist at once |
| [EX272](findings.md#ex272) | P2 | Explicitly empty slices bypass nested query validation |
| [EX274](findings.md#ex274) | P2 | MemoryIndex re-sorts numeric values on each cursor request |
| [EX277](findings.md#ex277) | P2 | A MemoryIndex field frequency total requires a full vocabulary walk |
| [EX278](findings.md#ex278) | P2 | A singleton term-set match scans the whole in-memory vocabulary |
| [EX27](findings.md#ex27) | P2 | Equivalent adjacent phrase encodings can survive filter deduplication |
| [EX280](findings.md#ex280) | P2 | MoreLikeThisQuery clones the stop set on every rewrite |
| [EX281](findings.md#ex281) | P2 | MoreLikeThis stores candidate text twice and sorts before frequency rejection |
| [EX282](findings.md#ex282) | P2 | Composite field discovery copies every repeated field name before deduplication |
| [EX283](findings.md#ex283) | P2 | MoreLikeThisSearch recounts deleted-leaf masks on every rewrite |
| [EX284](findings.md#ex284) | P2 | MoreLikeThisQuery fraction equality differs on signed zero and NaN |
| [EX285](findings.md#ex285) | P2 | A zero MoreLikeThis queue limit returns an empty query where Java fails |
| [EX287](findings.md#ex287) | P2 | MemoryIndex readers expose no term vectors for indexed text |
| [EX289](findings.md#ex289) | P2 | First MemoryIndex scoring can resolve norms quadratically |
| [EX290](findings.md#ex290) | P2 | Stored field visitors repeatedly scan unrelated values |
| [EX291](findings.md#ex291) | P2 | Repeated MemoryIndex point access rebuilds sorted views |
| [EX293](findings.md#ex293) | P2 | The keyword token helper materializes every occurrence before indexing |
| [EX295](findings.md#ex295) | P2 | MemoryIndex directly matches binary terms above the Java byte limit |
| [EX297](findings.md#ex297) | P2 | MemoryIndex clones large term sets twice before scoring |
| [EX301](findings.md#ex301) | P2 | Increasing composite seeks repeatedly copy unchanged successor terms |
| [EX303](findings.md#ex303) | P2 | Wide unordered span windows shift the entire queue on cyclic positions |
| [EX305](findings.md#ex305) | P2 | Near-real-time open accepts incompatible delete flags |
| [EX307](findings.md#ex307) | P2 | Page prefetch allocates a leaf-by-term matrix before an impossible query rewrites |
| [EX308](findings.md#ex308) | P2 | Point top-N can report a lower bound below the requested hit count |
| [EX311](findings.md#ex311) | P2 | Missing doc-values fields trigger three full metadata scans |
| [EX313](findings.md#ex313) | P2 | Wrapped vector search can finish before a second timeout check |
| [EX314](findings.md#ex314) | P2 | Sorted doc-values term enumeration allocates a fresh buffer per key |
| [EX315](findings.md#ex315) | P2 | Expired sorted numeric access decodes a whole row before exiting |
| [EX317](findings.md#ex317) | P2 | The ordinal memory gauge omits retained lookup dictionaries |
| [EX319](findings.md#ex319) | P2 | Expired point readers can still return field metadata |
| [EX320](findings.md#ex320) | P2 | An expired point traversal can finish decoding the entire inside cell |
| [EX321](findings.md#ex321) | P2 | Timeout wrapping drops bulk point delivery even without expiry |
| [EX325](findings.md#ex325) | P2 | Later leaves can supply payloads that merged metadata denies |
| [EX326](findings.md#ex326) | P2 | Repeated counts rescan custom live-document masks |
| [EX328](findings.md#ex328) | P2 | A short reorder map can panic before size validation |
| [EX330](findings.md#ex330) | P2 | Filtered enumeration copies every candidate before acceptance |
| [EX333](findings.md#ex333) | P2 | Dense constant numeric batches still position once per document |
| [EX334](findings.md#ex334) | P2 | MultiReader exposes the final document count as a child base |
| [EX335](findings.md#ex335) | P2 | Opening a composite numeric, binary or norm iterator opens even untouched leaves |
| [EX336](findings.md#ex336) | P2 | Composite sorted iterator cost recomputes the sum over every leaf |
| [EX340](findings.md#ex340) | P2 | A later parallel reader’s sole vector for a shared field is hidden |
| [EX342](findings.md#ex342) | P2 | A single deletion can trigger a full composite visibility bitmap |
| [EX343](findings.md#ex343) | P2 | Adapting a noncodec leaf postpones integrity failures |
| [EX347](findings.md#ex347) | P2 | Sparse binary and norm hits can probe the same document twice |
| [EX348](findings.md#ex348) | P2 | A single-directory parallel view loses both leaf cache helpers |
| [EX349](findings.md#ex349) | P2 | SimpleText binary presence checks convert the entire value |
| [EX350](findings.md#ex350) | P2 | SimpleText postings open drains the entire term cursor |
| [EX351](findings.md#ex351) | P2 | Upper-level skip fixture cannot distinguish a level-zero walk |
| [EX353](findings.md#ex353) | P2 | Public vector reads allocate an owned row on every call |
| [EX355](findings.md#ex355) | P2 | Directory and parallel readers rescan children for every deleted count |
| [EX361](findings.md#ex361) | P2 | Minimum index-sort selection buffers every value a second time |
| [EX362](findings.md#ex362) | P2 | Sorting a reader eagerly copies the entire live mask |
| [EX364](findings.md#ex364) | P2 | Remapped sparse numeric iterators scan empty slots and repeatedly recount values |
| [EX367](findings.md#ex367) | P2 | Dense vector remapping sorts a pair for every vector |
| [EX368](findings.md#ex368) | P2 | Multi-reader rank test accepts absence or stale values |
| [EX369](findings.md#ex369) | P2 | Reader fixture requires offsets after requesting positions only |
| [EX36](findings.md#ex36) | P2 | Index-sort binary search can overflow before the unsigned midpoint shift |
| [EX372](findings.md#ex372) | P2 | Refresh copies the complete listener list twice |
| [EX377](findings.md#ex377) | P2 | Wildcard phrase scorer setup scans all prior leaf addresses |
| [EX380](findings.md#ex380) | P2 | Live field hits can deep-copy user values while holding the map lock |
| [EX386](findings.md#ex386) | P2 | SimpleText append can repeatedly scan entire field lists |
| [EX387](findings.md#ex387) | P2 | SimpleText term-vector ordering repeatedly resolves names by linear search |
| [EX389](findings.md#ex389) | P2 | Unsupported segment sorts rebuild an unchanged reader view |
| [EX390](findings.md#ex390) | P2 | Two asserting wrappers hide terms from query visitors |
| [EX391](findings.md#ex391) | P2 | Asserting wrappers can bypass required phrase wildcard preparation |
| [EX392](findings.md#ex392) | P2 | Lazy conjunction comparison exercises the same bulk scorer twice |
| [EX400](findings.md#ex400) | P2 | Direct span extents collapse coincident alternatives |
| [EX401](findings.md#ex401) | P2 | Direct span extent evaluation can demand positions for an impossible near match |
| [EX402](findings.md#ex402) | P2 | Mixed fuzzy score test can pass when the fuzzy clause contributes nothing |
| [EX403](findings.md#ex403) | P2 | Boolean pruning comparisons discard winning document IDs on a tie-heavy fixture |
| [EX406](findings.md#ex406) | P2 | IVF exact selection pushes and removes every losing candidate |
| [EX409](findings.md#ex409) | P2 | Repeated phrase score test has just one complete alignment |
| [EX40](findings.md#ex40) | P2 | Two doc-values terms can retain a field-wide ordinal mask |
| [EX410](findings.md#ex410) | P2 | Nested DisMax score tests only inspect membership |
| [EX411](findings.md#ex411) | P2 | Boolean MAXSCORE differential tests call the same dispatcher twice |
| [EX412](findings.md#ex412) | P2 | Boolean skip counter can increase without bypassing a full postings block |
| [EX413](findings.md#ex413) | P2 | Custom BM25 test cancels the length parameter it intends to check |
| [EX418](findings.md#ex418) | P2 | Grouped refill scans all prior member IDs before each insertion |
| [EX421](findings.md#ex421) | P2 | Diversified exact fixture treats an orphan child as a valid group |
| [EX425](findings.md#ex425) | P2 | DL4J model number parsing accepts a narrower grammar |
| [EX426](findings.md#ex426) | P2 | Direct Word2Vec models can compare vectors of unequal widths |
| [EX427](findings.md#ex427) | P2 | Maximum signed synonym count silently yields no synonyms |
| [EX428](findings.md#ex428) | P2 | DL4J stored entry handling assumes ordinary 32-bit ZIP lengths |
| [EX42](findings.md#ex42) | P2 | Wide sloppy phrases can shift a quadratic number of queue entries per candidate |
| [EX437](findings.md#ex437) | P2 | Scored join visitors report leaves for a rejected target field |
| [EX442](findings.md#ex442) | P2 | Rebuilding an identical parent sort key changes equality |
| [EX444](findings.md#ex444) | P2 | Unrewritten common terms disappear from term extraction |
| [EX445](findings.md#ex445) | P2 | Common terms threshold equality differs at signed zero and NaN |
| [EX449](findings.md#ex449) | P2 | Unscored parent explanation gives its child a score of one |
| [EX451](findings.md#ex451) | P2 | Non-average scored joins retain unused count slots |
| [EX452](findings.md#ex452) | P2 | Invalid parent joins can continue scoring after a detected collision |
| [EX455](findings.md#ex455) | P2 | Integer function ranges can reject Java decimal digits outside ASCII |
| [EX462](findings.md#ex462) | P2 | An empty interval phrase can panic during conjunction setup |
| [EX465](findings.md#ex465) | P2 | Short output slices silently truncate vector function values |
| [EX46](findings.md#ex46) | P2 | Fuzzy selection can repeatedly move the full winner vector across leaves |
| [EX472](findings.md#ex472) | P2 | The query returned by interval matches preserves custom scoring in Rust |
| [EX476](findings.md#ex476) | P2 | Shared Lucene behavior — missing interval end offsets can appear as zero |
| [EX482](findings.md#ex482) | P2 | Containment accepts two fieldless span disjunctions |
| [EX485](findings.md#ex485) | P2 | Shared Lucene behavior — MoreLikeThis drops the strongest term above the clause cap |
| [EX486](findings.md#ex486) | P2 | MoreLikeThis fixes candidate scoring to Classic IDF |
| [EX487](findings.md#ex487) | P2 | MoreLikeThisQuery copies unused field names for explicit text |
| [EX488](findings.md#ex488) | P2 | MoreLikeThis stored fallback copies selected strings before analyzer checks |
| [EX495](findings.md#ex495) | P2 | Shared Lucene behavior — duplicate payload-only MUST scores lose multiplicity |
| [EX497](findings.md#ex497) | P2 | Custom position-sensitive payload functions lack a Rust equivalent |
| [EX498](findings.md#ex498) | P2 | Opening a full span term repeats exact dictionary lookups |
| [EX499](findings.md#ex499) | P2 | MoreLikeThis can select a different tied term after Java hash bucket resizing |
| [EX505](findings.md#ex505) | P2 | Shared Lucene behavior — within offsets can cover the outer span |
| [EX508](findings.md#ex508) | P2 | Repeated scalar adaptive lookups replay delta prefixes |
| [EX50](findings.md#ex50) | P2 | An unnormed span explanation can report the wrong BM25 frequency factor |
| [EX510](findings.md#ex510) | P2 | Finite regular expressions still build a UTF-8 totality product |
| [EX512](findings.md#ex512) | P2 | Legacy binary quantized vector readers scan prior fields on every insertion |
| [EX513](findings.md#ex513) | P2 | Legacy binary vector helper retains every quantized query row |
| [EX514](findings.md#ex514) | P2 | Opening a legacy BlockTree dictionary performs quadratic field checks |
| [EX515](findings.md#ex515) | P2 | Retired postings expand narrow deltas before a serial prefix sum |
| [EX517](findings.md#ex517) | P2 | Abandoning a binary point writer can leave spill files behind |
| [EX51](findings.md#ex51) | P2 | Sparse compact span unions check every term twice per hit |
| [EX521](findings.md#ex521) | P2 | BKD insertion and leaf staging copy packed points into temporary vectors |
| [EX522](findings.md#ex522) | P2 | The BKD index plan retains an unpacked offset per leaf |
| [EX523](findings.md#ex523) | P2 | Mutable point insertion accepts an invalid width and shifts later values |
| [EX527](findings.md#ex527) | P2 | Legacy eager docs only reads unpack frequencies and replace buffers |
| [EX529](findings.md#ex529) | P2 | Legacy graph and scalar metadata repeat linear field searches |
| [EX530](findings.md#ex530) | P2 | Legacy HNSW verifies entire raw and graph files on open |
| [EX531](findings.md#ex531) | P2 | Level zero node enumeration materializes dense ordinals |
| [EX533](findings.md#ex533) | P2 | Legacy vector metadata accepts trailing bytes before footer |
| [EX534](findings.md#ex534) | P2 | Failed scalar ordinal reset can leave scorer target empty |
| [EX535](findings.md#ex535) | P2 | Legacy pruning exposes only two impact levels |
| [EX536](findings.md#ex536) | P2 | Legacy scalar dequantization allocates codes for each row |
| [EX537](findings.md#ex537) | P2 | Noncosine scalar query quantization copies input floats |
| [EX539](findings.md#ex539) | P2 | One dimensional BKD sorting widens every integer key |
| [EX540](findings.md#ex540) | P2 | Block packing allocates deltas and packed bytes per varying block |
| [EX541](findings.md#ex541) | P2 | Block encoder inconsistently handles invalid sizes |
| [EX542](findings.md#ex542) | P2 | Fixed gap writer retains two unpacked address arrays |
| [EX543](findings.md#ex543) | P2 | Broad DFA walks retain every visited block address |
| [EX544](findings.md#ex544) | P2 | Three handbuilt BlockTree fixtures overstate singleton runs by one |
| [EX550](findings.md#ex550) | P2 | Variable gap FST serialization copies the body four times |
| [EX552](findings.md#ex552) | P2 | BlockTerms open repeats field number scans in two directories |
| [EX553](findings.md#ex553) | P2 | Direct BlockTerms docs only request materializes both arrays |
| [EX554](findings.md#ex554) | P2 | Foreign BlockTerms adapter duplicates dictionary bytes before conversion |
| [EX555](findings.md#ex555) | P2 | Repeated ordinal seeks replay each block prefix in both ports |
| [EX556](findings.md#ex556) | P2 | Fixed gap lookahead copies the next indexed prefix |
| [EX557](findings.md#ex557) | P2 | BlockTerms allocates fresh serialization scratch on every flush |
| [EX559](findings.md#ex559) | P2 | Singleton dictionary fields duplicate maximum term bytes |
| [EX561](findings.md#ex561) | P2 | BITS child ranking counts set bits byte by byte |
| [EX562](findings.md#ex562) | P2 | DocsOnly singleton returns stored frequency despite Rust documentation |
| [EX565](findings.md#ex565) | P2 | Streaming metadata remaps term indices into fresh arrays per block |
| [EX566](findings.md#ex566) | P2 | Zstd training retains full dry run despite strided sample selection |
| [EX569](findings.md#ex569) | P2 | Direct ordinal postings materialize all docs and frequencies |
| [EX56](findings.md#ex56) | P2 | A sparse synonym window can rescan every member twice |
| [EX571](findings.md#ex571) | P2 | Ordinal field enumeration differs for supplementary characters |
| [EX572](findings.md#ex572) | P2 | Ordinal seeks populate unused arc slots with owned root outputs |
| [EX574](findings.md#ex574) | P2 | Ordinal writer retains expanded index entries until root compilation |
| [EX576](findings.md#ex576) | P2 | Ordinal and Bloom field setup repeat linear numeric lookups |
| [EX577](findings.md#ex577) | P2 | Realtime IVF recall fixture repeats training and indexed vectors |
| [EX579](findings.md#ex579) | P2 | Compiled term enumeration always owns results and decodes metadata |
| [EX580](findings.md#ex580) | P2 | Optional Bloom dictionary conversion drops negative filtering |
| [EX581](findings.md#ex581) | P2 | Selective position documentation suggests incompatible live filtering |
| [EX584](findings.md#ex584) | P2 | Concurrent vector search fixture never traverses the graph |
| [EX587](findings.md#ex587) | P2 | Flush graph comparison clones the full document map |
| [EX589](findings.md#ex589) | P2 | Repeated codec replacement leaks retired descriptors |
| [EX590](findings.md#ex590) | P2 | Rust can persist codec aliases invalid for Java services |
| [EX591](findings.md#ex591) | P2 | Direct graph insertion accepts duplicate document IDs |
| [EX592](findings.md#ex592) | P2 | Graph constructors allocate before validating dimensions |
| [EX593](findings.md#ex593) | P2 | Completion fanout fixture checks a trailer for one repeated surface |
| [EX595](findings.md#ex595) | P2 | Direct zero K buffer searches can produce a hit |
| [EX599](findings.md#ex599) | P2 | Warm completion lookup repeats linear field searches |
| [EX600](findings.md#ex600) | P2 | Completion writer counts prior hashes per field |
| [EX602](findings.md#ex602) | P2 | Compound directory validation and lookup scale quadratically across members |
| [EX605](findings.md#ex605) | P2 | Negative compound and completion table counts can decode as empty |
| [EX606](findings.md#ex606) | P2 | Compound member suffix can consume a footer byte |
| [EX607](findings.md#ex607) | P2 | Plain LZ4 prefix requests decode through the unit |
| [EX608](findings.md#ex608) | P2 | Empty compressed units can leave chained reads at stale framing |
| [EX609](findings.md#ex609) | P2 | DEFLATE clones tree lengths and preset dictionaries repeatedly |
| [EX610](findings.md#ex610) | P2 | Empty DEFLATE roundtrip fixtures skip inflation |
| [EX612](findings.md#ex612) | P2 | Sorted ordinal writes hash values despite guaranteed table tie |
| [EX613](findings.md#ex613) | P2 | Table encoding searches sorted values for every numeric entry |
| [EX614](findings.md#ex614) | P2 | Uniform numeric planning repeats extrema scans |
| [EX615](findings.md#ex615) | P2 | Packed scalar fallback can alias an invalid index to row zero |
| [EX616](findings.md#ex616) | P2 | Monotonic writer misses descending block boundaries |
| [EX618](findings.md#ex618) | P2 | Stored field floor search reads packed residuals for avoidable probes |
| [EX619](findings.md#ex619) | P2 | All zero monotonic blocks retain full header arrays |
| [EX61](findings.md#ex61) | P2 | A cold Boolean query can build parent bits before checking for sort filters |
| [EX621](findings.md#ex621) | P2 | Version zero inline skip data has no reader source |
| [EX622](findings.md#ex622) | P2 | Skip sidecar version need not match metadata at open |
| [EX623](findings.md#ex623) | P2 | Wide doc values metadata repeats linear field scans |
| [EX625](findings.md#ex625) | P2 | Sparse cursor rewind fixture generates only singleton numeric rows |
| [EX626](findings.md#ex626) | P2 | Empty dictionary seek fixture can skip both assertions |
| [EX628](findings.md#ex628) | P2 | Singleton sparse numeric fixture skips its only populated document |
| [EX629](findings.md#ex629) | P2 | Numeric window fixture never crosses the last document |
| [EX630](findings.md#ex630) | P2 | Mixed sparse corruption sweep only reads field zero payloads |
| [EX631](findings.md#ex631) | P2 | Reverse sample boundary fixtures verify forward decoding only |
| [EX632](findings.md#ex632) | P2 | Sparse numeric sampling overstates distinct positive probes |
| [EX633](findings.md#ex633) | P2 | Synthetic varying width blocks use different mask widths |
| [EX634](findings.md#ex634) | P2 | Plain delta fixture actually selects table encoding |
| [EX635](findings.md#ex635) | P2 | Synthetic multivalue cases bypass writer representation choices |
| [EX637](findings.md#ex637) | P2 | Filtered multivalue read ahead decodes rejected neighbors |
| [EX638](findings.md#ex638) | P2 | Packed multivalue fast reads fall back beyond signed 32 bit offsets |
| [EX640](findings.md#ex640) | P2 | An inconsistent address sequence across a filtered gap can panic |
| [EX642](findings.md#ex642) | P2 | Malformed prebuilt column counts can panic before skip writer returns an error |
| [EX643](findings.md#ex643) | P2 | Varying numeric run overflows for accepted shift 63 |
| [EX644](findings.md#ex644) | P2 | Numeric window crossing the field end depends on encoding |
| [EX645](findings.md#ex645) | P2 | Sequential varying block reader still probes the jump table |
| [EX646](findings.md#ex646) | P2 | Dense fixed multiplicity range checks retain per row address work |
| [EX647](findings.md#ex647) | P2 | Custom doc values format names can violate Java SPI restrictions |
| [EX649](findings.md#ex649) | P2 | Opening a wide field table compares every field with every predecessor |
| [EX650](findings.md#ex650) | P2 | Repeated codec attributes stay separately allocated for each field |
| [EX651](findings.md#ex651) | P2 | Duplicate codec keys can route the same field to different postings formats |
| [EX652](findings.md#ex652) | P2 | Field iteration and emitted metadata can differ for out-of-order field numbers |
| [EX653](findings.md#ex653) | P2 | The patched equal-value skip fixture generates a packed body |
| [EX654](findings.md#ex654) | P2 | Out of contract PFor values can produce an ambiguous release token |
| [EX656](findings.md#ex656) | P2 | Rust accepts updates to skip-indexed numeric fields that Java refuses |
| [EX660](findings.md#ex660) | P2 | Standalone soft-delete serialization keeps three update arrays during deduplication |
| [EX661](findings.md#ex661) | P2 | Standalone binary update serialization copies even overwritten payloads |
| [EX662](findings.md#ex662) | P2 | Caller-managed update chains perform a lookup per layer on misses |
| [EX663](findings.md#ex663) | P2 | Binary overlay fallback cannot return a compressed base value |
| [EX664](findings.md#ex664) | P2 | Binary overlay reset fixtures cannot distinguish a reset from an absent update |
| [EX665](findings.md#ex665) | P2 | Writing a wide doc values group repeats quadratic validation |
| [EX667](findings.md#ex667) | P2 | Dense singleton sorted sets build unused row ends and duplicate ordinal arrays |
| [EX668](findings.md#ex668) | P2 | Standalone sparse numeric helper misses dense collapse |
| [EX669](findings.md#ex669) | P2 | Unsorted rows passed directly to sorted numeric helpers can hide values in range searches |
| [EX66](findings.md#ex66) | P2 | Lone-term ranking can scan every saved state on every leaf |
| [EX670](findings.md#ex670) | P2 | Prebuilt sorted ordinals can bypass the minimum ordinal invariant |
| [EX671](findings.md#ex671) | P2 | Incremental doc values writer can finalize a rejected field |
| [EX673](findings.md#ex673) | P2 | Numeric update fixture describes a different base encoding |
| [EX674](findings.md#ex674) | P2 | Repeated suffix fixture establishes sharing at one size only |
| [EX676](findings.md#ex676) | P2 | Every typed seek copies its full probe before traversal |
| [EX679](findings.md#ex679) | P2 | Continuous and direct node writes stage a second copy of all slots |
| [EX67](findings.md#ex67) | P2 | Standalone numeric top-K collection can move billions of hit slots |
| [EX680](findings.md#ex680) | P2 | A finished compiler can acknowledge additions it will never emit |
| [EX682](findings.md#ex682) | P2 | Typed byte enumeration can truncate wide labels |
| [EX685](findings.md#ex685) | P2 | Pushing disjoint sequence outputs copies an unchanged suffix at each shared input label |
| [EX686](findings.md#ex686) | P2 | Integer and character FST skips materialize discarded sequences |
| [EX687](findings.md#ex687) | P2 | Typed integer and character lookup recopies accumulated output on empty arcs |
| [EX688](findings.md#ex688) | P2 | The incremental FST builder requires the entire serialized body in memory |
| [EX689](findings.md#ex689) | P2 | Invalid negative positive-integer FST outputs can compile into unreadable arcs |
| [EX68](findings.md#ex68) | P2 | Counting a nested Boolean with a score minimum can retain quadratic query copies |
| [EX691](findings.md#ex691) | P2 | Standalone FST lookups copy a large empty-key output on unrelated misses |
| [EX694](findings.md#ex694) | P2 | The standard byte iterator remains accessible on a wide-label cursor |
| [EX695](findings.md#ex695) | P2 | Byte-keyed FST seeks rebuild three integer buffers per hit |
| [EX697](findings.md#ex697) | P2 | The simplified FST serializer uses one recursive frame per key byte |
| [EX698](findings.md#ex698) | P2 | Shared output prefixes are repeated in the simplified FST body and builder |
| [EX699](findings.md#ex699) | P2 | Dense branches from the simplified FST builder still need a linear scan |
| [EX700](findings.md#ex700) | P2 | The compiler's shared-suffix test does not inspect sharing or output placement |
| [EX701](findings.md#ex701) | P2 | Typed FST loading excludes two versions supported by the byte reader |
| [EX702](findings.md#ex702) | P2 | Split FST metadata retains capacity for the whole body |
| [EX703](findings.md#ex703) | P2 | Typed byte lookup widens the entire probe even on immediate failure |
| [EX704](findings.md#ex704) | P2 | Typed lookup clones empty output on unrelated probes |
| [EX705](findings.md#ex705) | P2 | Ceiling lookup scans fixed children below an accepted prefix |
| [EX708](findings.md#ex708) | P2 | Queued terminal paths bypass the result predicate |
| [EX709](findings.md#ex709) | P2 | Skipping a label on enqueue does not exclude it from greedy descent |
| [EX70](findings.md#ex70) | P2 | A legacy long range can rewrite to match-all on a four-byte point field |
| [EX710](findings.md#ex710) | P2 | Partial callbacks receive different arc output representations by route |
| [EX711](findings.md#ex711) | P2 | Graph export interpolates raw output strings inside quoted labels |
| [EX712](findings.md#ex712) | P2 | Graph rank constraints narrow large FST addresses |
| [EX717](findings.md#ex717) | P2 | A cold fuzzy automaton can retain two dense copies of its transitions during intersection |
| [EX718](findings.md#ex718) | P2 | Neighbor overflow examples do not distinguish diversity pruning from pruning solely by score |
| [EX719](findings.md#ex719) | P2 | Seeded graph search fixtures can pass without discovering any new neighbor |
| [EX720](findings.md#ex720) | P2 | Merge map coverage misses a positive out-of-range destination |
| [EX721](findings.md#ex721) | P2 | A seed batch can exceed the HNSW visit limit in both ports |
| [EX722](findings.md#ex722) | P2 | Rust prevents nonterminating HNSW promotion at M=1 |
| [EX723](findings.md#ex723) | P2 | HNSW promotion copies the lower level before selecting nodes |
| [EX725](findings.md#ex725) | P2 | Rust limits the last filtered HNSW batch more tightly than Java |
| [EX726](findings.md#ex726) | P2 | A full one-hit collector stops filtered search at an accepted entry in both ports |
| [EX727](findings.md#ex727) | P2 | Serial graph merge probes every bit to find missing ordinals |
| [EX728](findings.md#ex728) | P2 | Graph insertion reserves every neighbor list twice |
| [EX729](findings.md#ex729) | P2 | Graph serialization builds dense ordinal lists and rescans slots for each upper level |
| [EX730](findings.md#ex730) | P2 | Neighbor insertion shifts the unchecked suffix twice per sorted entry |
| [EX731](findings.md#ex731) | P2 | Upper-level HNSW descent can charge a full neighbor batch beyond the visit budget |
| [EX732](findings.md#ex732) | P2 | Filtered HNSW walks also reserve dense visited bits when Java predicts sparse visits |
| [EX733](findings.md#ex733) | P2 | Sequential HNSW insertion reserves two throwaway lists per linking level |
| [EX734](findings.md#ex734) | P2 | Wider HNSW coverage counters prevent wraparound at a memory cost |
| [EX735](findings.md#ex735) | P2 | HNSW promotion comment describes an obsolete Java seed difference |
| [EX737](findings.md#ex737) | P2 | Concurrent HNSW uses a lock for each padded node slot |
| [EX739](findings.md#ex739) | P2 | Growable realtime graphs have a fixed ordinal ceiling |
| [EX740](findings.md#ex740) | P2 | Skipping an entire chunk can change ordinals during graph conversion |
| [EX741](findings.md#ex741) | P2 | A mismatched graph degree and inserter degree can overfill a neighbor list |
| [EX742](findings.md#ex742) | P2 | The multiworker connectivity fixture allows nineteen unreachable nodes |
| [EX743](findings.md#ex743) | P2 | A published graph prefix can lose edges as the graph grows |
| [EX744](findings.md#ex744) | P2 | Listing a small published prefix scans the entire current graph |
| [EX745](findings.md#ex745) | P2 | Graph diagnostics keep a hash entry for every discovered neighbor |
| [EX746](findings.md#ex746) | P2 | A saturated graph reports a different missing component representative |
| [EX747](findings.md#ex747) | P2 | A short diagnostic mask silently drops underfull nodes |
| [EX748](findings.md#ex748) | P2 | The exhaustive vector path can score a full block with ten visits available |
| [EX749](findings.md#ex749) | P2 | The vector routing fixtures cannot distinguish ignored seeds or partial ranking |
| [EX750](findings.md#ex750) | P2 | The graph file mutation fixture leaks a full index per iteration |
| [EX751](findings.md#ex751) | P2 | Mixed graph merge coverage checks the generated ordinal range rather than links |
| [EX752](findings.md#ex752) | P2 | The merged vector recall fixture misses the high end of its data |
| [EX754](findings.md#ex754) | P2 | IndexedDISI allocates a new bitmap for each dense block |
| [EX756](findings.md#ex756) | P2 | The direct live-docs writer can accept padding its reader rejects |
| [EX757](findings.md#ex757) | P2 | Lowercase suffix packing creates fresh scratch for every accepted block |
| [EX758](findings.md#ex758) | P2 | LZ4 decoders differ on failure category and consumed input |
| [EX759](findings.md#ex759) | P2 | The zero-length LZ4 fixture never checks token consumption |
| [EX760](findings.md#ex760) | P2 | Rust expands long overlapping LZ4 runs with progressively larger copies |
| [EX762](findings.md#ex762) | P2 | IDVersion successor restoration can recopy a long ID at every parent |
| [EX763](findings.md#ex763) | P2 | Growing the IDVersion arc stack repeatedly clones the root output |
| [EX764](findings.md#ex764) | P2 | IDVersion block reloads initialize bytes immediately before overwriting them |
| [EX765](findings.md#ex765) | P2 | The IDVersion terms corruption fixture can bypass its deferred integrity assertion |
| [EX766](findings.md#ex766) | P2 | Serial graph merge checks one table per preceding source for each merged vector in both ports |
| [EX767](findings.md#ex767) | P2 | Concurrent graph merge probes beyond the final reusable vector |
| [EX768](findings.md#ex768) | P2 | Graph selection revisits every vector in clean segments |
| [EX769](findings.md#ex769) | P2 | Widening deletion arithmetic preserves the intended HNSW reuse threshold on large segments |
| [EX771](findings.md#ex771) | P2 | Opening the current HNSW graph checksums the whole adjacency file |
| [EX772](findings.md#ex772) | P2 | Current HNSW vector counts scan the descriptor array for each field |
| [EX773](findings.md#ex773) | P2 | Current HNSW metadata can end early without an error |
| [EX774](findings.md#ex774) | P2 | Repeated HNSW field numbers expose different descriptors |
| [EX775](findings.md#ex775) | P2 | Current HNSW reader accepts graph descriptors inconsistent with field metadata |
| [EX776](findings.md#ex776) | P2 | Each off-heap HNSW view clones the monotonic offset headers |
| [EX777](findings.md#ex777) | P2 | Direct HNSW search allocates for extreme result counts before the exact scan |
| [EX778](findings.md#ex778) | P2 | IDVersion assumes one distinct identifier per document when reconstructing counts in both ports |
| [EX779](findings.md#ex779) | P2 | IDVersion field iteration orders supplementary characters differently |
| [EX780](findings.md#ex780) | P2 | IDVersion accepts a live ID followed by a deleted copy that Java rejects |
| [EX781](findings.md#ex781) | P2 | IDVersion retains every raw indexed prefix through root compilation |
| [EX782](findings.md#ex782) | P2 | A malformed dense count shifts later IndexedDISI cursor ordinals |
| [EX783](findings.md#ex783) | P2 | IndexedDISI bitmap OR fixture filters away its dense success case |
| [EX784](findings.md#ex784) | P2 | The IndexedDISI rank skip fixture checks only a miss after jumping |
| [EX785](findings.md#ex785) | P2 | Fast LZ4 doubles short-block hash storage |
| [EX787](findings.md#ex787) | P2 | LZ4 oversized dictionary validation depends on debug assertions |
| [EX788](findings.md#ex788) | P2 | Optional merge HC can enlarge short LZ4 units |
| [EX789](findings.md#ex789) | P2 | Optional merge HC keeps scanning after a maximum match |
| [EX790](findings.md#ex790) | P2 | Merge HC rebase fixture starts with clean tables |
| [EX792](findings.md#ex792) | P2 | Direct skip staging scales with vocabulary even for empty skip lists |
| [EX793](findings.md#ex793) | P2 | Rust avoids quadratic Direct skip copying for long common prefixes |
| [EX795](findings.md#ex795) | P2 | Direct field enumeration differs for supplementary characters |
| [EX796](findings.md#ex796) | P2 | Direct intersection rewinds through a long matching label run in both ports |
| [EX797](findings.md#ex797) | P2 | Rust avoids quadratic growth of the Direct intersection state stack |
| [EX798](findings.md#ex798) | P2 | Direct positional postings can estimate millions of documents for one hit in both ports |
| [EX799](findings.md#ex799) | P2 | Skipping an unread Direct document can walk all payload lengths in both ports |
| [EX79](findings.md#ex79) | P2 | The numeric no-pruning flag does not disable newest-N point restrictions |
| [EX800](findings.md#ex800) | P2 | Wide probes protect Rust Direct posting advances at very large document frequencies |
| [EX801](findings.md#ex801) | P2 | FST50 enumeration retains owned term metadata at every depth |
| [EX802](findings.md#ex802) | P2 | An explicit FST50 intersection seek can claim a prefix is a matching term |
| [EX803](findings.md#ex803) | P2 | FST50 orders supplementary field names differently |
| [EX804](findings.md#ex804) | P2 | FST50 open resolves each field number with a linear scan |
| [EX806](findings.md#ex806) | P2 | Direct FST50 postings materialize two arrays for a single requested document |
| [EX808](findings.md#ex808) | P2 | FST50 serialization stages each compiled body before final assembly |
| [EX809](findings.md#ex809) | P2 | Known document counts avoid a full per-field bitmap scan in direct FST50 writing |
| [EX810](findings.md#ex810) | P2 | FST50 intersection fixture can miss exchanged posting lists |
| [EX811](findings.md#ex811) | P2 | Both monotonic block writers lose a legal near-limit endpoint |
| [EX812](findings.md#ex812) | P2 | Width 64 in a monotonic block decodes differently in Java and Rust |
| [EX813](findings.md#ex813) | P2 | Packed reader error fixtures cannot isolate several validation paths |
| [EX814](findings.md#ex814) | P2 | A later norm lookup can hide a negative base offset |
| [EX815](findings.md#ex815) | P2 | NormsReader comparison covers only a single sparse list and one wider width |
| [EX819](findings.md#ex819) | P2 | Sparse norms can read past the declared value count |
| [EX820](findings.md#ex820) | P2 | Duplicate norms records resolve differently |
| [EX821](findings.md#ex821) | P2 | Raw norms writer accepts the field-list terminator as a field |
| [EX823](findings.md#ex823) | P2 | Variable sorter budget charges Java widths for Rust offsets |
| [EX825](findings.md#ex825) | P2 | Offline sort checksums each run before a separate record pass |
| [EX826](findings.md#ex826) | P2 | Sorter temporary naming rescans directories and can lose a concurrent race |
| [EX827](findings.md#ex827) | P2 | A failed partition close can leave an untracked sorter file |
| [EX828](findings.md#ex828) | P2 | Offline sorting implements the Java serial execution path only |
| [EX829](findings.md#ex829) | P2 | Rust avoids a zero-sized packed writer for unknown counts |
| [EX830](findings.md#ex830) | P2 | Finishing an exactly full packed stream repeats one complete encoding batch |
| [EX831](findings.md#ex831) | P2 | Packed iterator rejects a truncated tail before serving an intact prefix |
| [EX832](findings.md#ex832) | P2 | Direct single-block reads expect different bytes from bulk packed output |
| [EX833](findings.md#ex833) | P2 | Doc-values grouping scans prior configurations twice per new instance |
| [EX834](findings.md#ex834) | P2 | Per-field vector grouping repeats two scans for each distinct configuration |
| [EX835](findings.md#ex835) | P2 | Equal graph settings collapse distinct Java vector instances |
| [EX836](findings.md#ex836) | P2 | Custom vector wrapper registrations replace earlier name bindings |
| [EX837](findings.md#ex837) | P2 | Postings routing validation repeats filename searches for every field |
| [EX838](findings.md#ex838) | P2 | Postings dictionary addresses cannot always distinguish zero-sized instances |
| [EX839](findings.md#ex839) | P2 | Completion fixture supplies an incorrect delegate document count |
| [EX840](findings.md#ex840) | P2 | Point metadata lengths go unchecked even when both companion files are available |
| [EX841](findings.md#ex841) | P2 | Repeated point field numbers select opposite trees |
| [EX842](findings.md#ex842) | P2 | Point writer order tests no longer exercise separate presorted and general plans |
| [EX843](findings.md#ex843) | P2 | Extreme BKD size fixture cannot exercise signed 64-bit product saturation |
| [EX844](findings.md#ex844) | P2 | The three-leaf pointer fixture encodes the wrong subtree skip |
| [EX845](findings.md#ex845) | P2 | The crossing estimate fixture cannot distinguish rounding up from rounding down |
| [EX846](findings.md#ex846) | P2 | Single-byte suffix counts batch comparisons on crossing point leaves |
| [EX847](findings.md#ex847) | P2 | BKD metadata retains a duplicate maximum for constant fields |
| [EX849](findings.md#ex849) | P2 | Generic one-dimensional merge fixture discards ordering evidence |
| [EX850](findings.md#ex850) | P2 | Noncontinuous point ID fixture selects a bitset despite its BPV32 comment |
| [EX851](findings.md#ex851) | P2 | Both unordered inside-cell traversal cases use 21-bit point IDs |
| [EX852](findings.md#ex852) | P2 | Crossing unordered traversal fixture accepts repeated matching pairs |
| [EX854](findings.md#ex854) | P2 | Fully contained BKD walks skip split reconstruction in Rust |
| [EX855](findings.md#ex855) | P2 | Single-leaf visitor has a narrower contract than Java subtree traversal |
| [EX856](findings.md#ex856) | P2 | Same-shaped point nodes pass a different reader’s ownership check |
| [EX857](findings.md#ex857) | P2 | Large contained point cells lose all growth hints |
| [EX858](findings.md#ex858) | P2 | Independent point-tree expansion copies both child states |
| [EX859](findings.md#ex859) | P2 | Declining a BKD bitset callback repeats the word scan |
| [EX860](findings.md#ex860) | P2 | Zero-length BKD runs can precede valid runs in both decoders |
| [EX861](findings.md#ex861) | P2 | Rust rejects an impossible compressed BKD dimension before indexing |
| [EX864](findings.md#ex864) | P2 | Postings format grouping scans all prior groups twice for distinct instances |
| [EX865](findings.md#ex865) | P2 | Constructing non-default ordinal block formats retains a new allocation on every call |
| [EX866](findings.md#ex866) | P2 | Custom postings adapters allocate a dynamic reference for every term before delegation |
| [EX868](findings.md#ex868) | P2 | BKD byte-flip assertions can count header failures alone for index and data files |
| [EX869](findings.md#ex869) | P2 | One-dimensional pruning assertion permits every tree node to be compared |
| [EX870](findings.md#ex870) | P2 | The BKD overflow fixture describes a negative Java product for a zero-wrap input |
| [EX874](findings.md#ex874) | P2 | Raw point encoding accepts the metadata terminator as a field number |
| [EX875](findings.md#ex875) | P2 | The filtered scorer can intersect unary postings before expanding IDs |
| [EX876](findings.md#ex876) | P2 | A short unary postings prefix can expand the entire block |
| [EX877](findings.md#ex877) | P2 | Two postings cursor tests read tail frequencies from the file footer |
| [EX878](findings.md#ex878) | P2 | The level-one impact fixture advertises an end inside the span |
| [EX879](findings.md#ex879) | P2 | Two full-block decoder fixtures advertise a terminal delta of one for 256 documents |
| [EX880](findings.md#ex880) | P2 | The custom frequency comparison never observes a nonunit frequency |
| [EX881](findings.md#ex881) | P2 | The impact-overrun test reads a synthetic header at the first block body |
| [EX882](findings.md#ex882) | P2 | The absolute term metadata reset test leaves the stale pay pointer untested |
| [EX883](findings.md#ex883) | P2 | The shifted-bit reference starts every destination empty |
| [EX884](findings.md#ex884) | P2 | Eager Lucene104 documents-only reads still decode and retain block impacts |
| [EX885](findings.md#ex885) | P2 | Postings metadata lengths are unchecked on ordinary segment open |
| [EX886](findings.md#ex886) | P2 | Retired posting cursors allocate a fresh skip list even for repeated first-document probes |
| [EX887](findings.md#ex887) | P2 | Lucene90 tail decoding exposes stored frequencies through the unit-frequency DocsOnly cursor |
| [EX888](findings.md#ex888) | P2 | The 257-occurrence boundary fixture omits the tail pointer needed for a lazy read |
| [EX889](findings.md#ex889) | P2 | The postings corruption baseline stops its advance probes before the span boundary |
| [EX890](findings.md#ex890) | P2 | Single-document occurrence lookup can panic on iterator sentinels |
| [EX893](findings.md#ex893) | P2 | Rust skips unrequested inline payload bytes in a lazy phrase |
| [EX894](findings.md#ex894) | P2 | Inline occurrences require a pay input only on the single-document route |
| [EX896](findings.md#ex896) | P2 | Single-document skip cost depends on earlier occurrence counts in the same block |
| [EX898](findings.md#ex898) | P2 | Selected positions traverse unrequested pay blocks |
| [EX899](findings.md#ex899) | P2 | Nearly dense term exclusions expose longer consecutive runs in Rust |
| [EX900](findings.md#ex900) | P2 | One scalar step after a frequency advance can expand a full unary block |
| [EX901](findings.md#ex901) | P2 | The frequency flag disables word-wise window unions |
| [EX903](findings.md#ex903) | P2 | Sequential occurrence lookups can unpack the same position block 256 times |
| [EX904](findings.md#ex904) | P2 | Lazy positions can consume the following term after a nonempty malformed tail |
| [EX907](findings.md#ex907) | P2 | Payload skip records recompute a partial block sum at each level |
| [EX909](findings.md#ex909) | P2 | The raw postings writer accepts positions above Lucene's upper bound |
| [EX910](findings.md#ex910) | P2 | Duplicate field numbers can produce postings files that both readers reject |
| [EX911](findings.md#ex911) | P2 | Three postings round trips supply inflated field document counts |
| [EX912](findings.md#ex912) | P2 | The regexp fixture drops term states on its lazy automaton path |
| [EX913](findings.md#ex913) | P2 | The lowercase dictionary miss never reaches a trie node |
| [EX914](findings.md#ex914) | P2 | The one-in-five advance fixture never produces a unary block |
| [EX915](findings.md#ex915) | P2 | The irregular-gap fixture never changes packed width between blocks |
| [EX916](findings.md#ex916) | P2 | The full-block positional round trip checks only documents and frequencies |
| [EX918](findings.md#ex918) | P2 | Streaming a positional field with default options can produce a headerless position file |
| [EX919](findings.md#ex919) | P2 | A streamed batch reports the wrong field index for an internal ordering error |
| [EX920](findings.md#ex920) | P2 | Extreme term block settings can overflow the split feasibility check |
| [EX922](findings.md#ex922) | P2 | Wide postings groups repeatedly scan the full norms list |
| [EX924](findings.md#ex924) | P2 | The streaming byte comparison gives all three fields impossible document counts |
| [EX925](findings.md#ex925) | P2 | Payload round trips do not prove suppression or the combined packed layout |
| [EX927](findings.md#ex927) | P2 | Forgy tracks every sampled vector to choose even two centers |
| [EX928](findings.md#ex928) | P2 | Sandbox sampling doubles ordinal width on 64-bit targets and copies complete arrays |
| [EX929](findings.md#ex929) | P2 | Reservoir initialization skips vector reads for rejected draws in Rust |
| [EX930](findings.md#ex930) | P2 | Both sandbox reservoir initializers favor later ordinals |
| [EX931](findings.md#ex931) | P2 | Disabling sandbox labels can leave the only centroid at zero in both ports |
| [EX932](findings.md#ex932) | P2 | Sandbox labels describe the assignment before the final mean update |
| [EX933](findings.md#ex933) | P2 | The regexp cache byte test can pass while live arrays exceed its budget |
| [EX936](findings.md#ex936) | P2 | Short postings tails allocate a fresh delta vector per term |
| [EX937](findings.md#ex937) | P2 | Level-one postings buffers are rebuilt for each 8192-document span |
| [EX938](findings.md#ex938) | P2 | A failed streaming output close bypasses subsequent finish callbacks |
| [EX940](findings.md#ex940) | P2 | The regular expression query constructor accepts a match flag in the syntax flag argument |
| [EX941](findings.md#ex941) | P2 | Regular expression error positions count supplementary characters differently |
| [EX942](findings.md#ex942) | P2 | Four nonempty regular languages have no positive witness in the dead-prefix fixture |
| [EX945](findings.md#ex945) | P2 | Dead-prefix search can overlook an earlier boundary before a supplementary character |
| [EX948](findings.md#ex948) | P2 | Cold concurrent requests can retain separate DFAs for the same regexp |
| [EX950](findings.md#ex950) | P2 | Unicode decimal interval bounds accepted by Java can fail in the codec parser |
| [EX955](findings.md#ex955) | P2 | Seven-bit and unsigned scalar encoding copy already packed rows |
| [EX956](findings.md#ex956) | P2 | Cosine centroid direction depends on whether a merge recomputes it in both ports |
| [EX957](findings.md#ex957) | P2 | Scalar centroid fallback can silently ignore a malformed source suffix |
| [EX958](findings.md#ex958) | P2 | Duplicate scalar-vector field numbers select different records across readers |
| [EX959](findings.md#ex959) | P2 | A scalar metadata terminator can hide checksum-valid trailing records |
| [EX960](findings.md#ex960) | P2 | Scalar metadata can disagree with the field schema at lookup |
| [EX961](findings.md#ex961) | P2 | Scalar metadata lookup repeats a linear scan for every requested field |
| [EX963](findings.md#ex963) | P2 | Current packed scalar decoding allocates an unpacked row per request |
| [EX964](findings.md#ex964) | P2 | Seven-bit exhaustive scoring borrows each document code row |
| [EX965](findings.md#ex965) | P2 | Scalar correction lookups remain independent of earlier vector requests |
| [EX966](findings.md#ex966) | P2 | The asymmetric scorer can accept a query ordinal beyond the field population |
| [EX967](findings.md#ex967) | P2 | Sparse quantized field views copy the ordinal mapping headers |
| [EX968](findings.md#ex968) | P2 | Routed FST50 groups rescan segment postings flags for every instance |
| [EX969](findings.md#ex969) | P2 | An installed postings dictionary sees zero for a known segment size |
| [EX96](findings.md#ex96) | P2 | Rewritten sortable doubles preserve fractions in Rust where Java can truncate |
| [EX970](findings.md#ex970) | P2 | SimpleText point estimation borrows bounds at each visited node |
| [EX971](findings.md#ex971) | P2 | Fully contained SimpleText estimates reconstruct the entire leaf distribution |
| [EX975](findings.md#ex975) | P2 | Both SimpleText writers rescan the backing point heap for each leaf |
| [EX976](findings.md#ex976) | P2 | SimpleText conversion stages every point before the heap writer copies it |
| [EX977](findings.md#ex977) | P2 | A SimpleText point add after finish can succeed without storing its value |
| [EX978](findings.md#ex978) | P2 | SimpleText compound packing duplicates the full member payload |
| [EX979](findings.md#ex979) | P2 | Opening a SimpleText compound segment retains owned copies of all members |
| [EX980](findings.md#ex980) | P2 | SimpleText table parsing avoids allocating arrays for missing compound entries |
| [EX981](findings.md#ex981) | P2 | The two-leaf SimpleText walk fixture can replay one block twice |
| [EX982](findings.md#ex982) | P2 | The Unicode compound sorting fixture describes both orderings backwards |
| [EX983](findings.md#ex983) | P2 | Direct SimpleText binary presence checks skip payloads without copying them |
| [EX984](findings.md#ex984) | P2 | SimpleText sorted term probes can avoid copying entire dictionary entries |
| [EX985](findings.md#ex985) | P2 | SimpleText numeric presence through SegmentReader decodes every successful value |
| [EX986](findings.md#ex986) | P2 | Rebinding SimpleText headers temporarily duplicates every skip interval in a file |
| [EX987](findings.md#ex987) | P2 | One large SimpleText binary value makes sparse iteration scan almost a gigabyte of padding |
| [EX988](findings.md#ex988) | P2 | SimpleText sorted-set iteration repeatedly measures the longest ordinal pattern |
| [EX989](findings.md#ex989) | P2 | SimpleText sorted-set singleton metadata does not produce the Java singleton view |
| [EX990](findings.md#ex990) | P2 | The focused SimpleText skipper test never crosses between populated intervals |
| [EX991](findings.md#ex991) | P2 | The SimpleText binary corruption fixture stops before value conversion |
| [EX992](findings.md#ex992) | P2 | All five SimpleText iterator cost checks would accept zero |
| [EX993](findings.md#ex993) | P2 | Both SimpleText readers can report an ordinal outside the sorted dictionary |
| [EX994](findings.md#ex994) | P2 | Both SimpleText numeric readers silently treat an unknown presence marker as missing |

## How to continue

Use the SQL view `sweep_remaining` for the working queue and `sweep_review` to read one declaration with its comparison notes. The original `queue` preserves the pinned baseline. The `all_findings` view combines both passes. Filter by stable M key for an exact source span or group_id for related methods. The stored span digest covers the indicated source lines joined with LF without a final newline. The kind column uses a source heuristic for signatures and test groups. Inline tests can appear in regular files.

Each assigned declaration was read within a shared algorithm or contract. Limits are recorded per group. Commit subjects in [history](history.tsv) give provenance and can predate moves. Review groups are scoped observations, not claims of method equivalence. Only [findings](findings.md) are independently challenged issues. Keep the [original validation](../validation.txt) separate from [this checkpoint](validation.txt).

Use the [bounded work plan](plan.md) to continue the open search areas before subsequent units. Cross-module references do not close other declarations automatically. Preserve initial coverage and use the new tables when counting progress.
