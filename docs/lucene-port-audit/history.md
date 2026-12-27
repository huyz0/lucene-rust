# Revision index

[Overview](README.md) · [All links by review](history-links.tsv)

The commit subject is reproduced for attribution and context. A file touch alone does not prove intent. For moved code, follow the earlier filename or use Git history by symbol. WT denotes uncommitted code.

<a id="rev-bd10e7071"></a>
### bd10e7071 · 2026-10-27

feat(test-framework): port the search test bases, ShardSearchingTestBase, newSearcher and the asserting checks (#7)

`bd10e707113bf4d78659efa6a45a6fd2f33dbf69`

[S01](comparisons.md#s01)

<a id="rev-d3f326980"></a>
### d3f326980 · 2026-09-30

feat(search): close index searcher: timeouts, span scoring, every clause under any similarity (m7)

`d3f3269801331211597f00c6f71bc4e801823c99`

[S02](comparisons.md#s02) [S03](findings.md#s03)

<a id="rev-378ce9539"></a>
### 378ce9539 · 2026-09-30

feat(search): indexsearcher search_sorted over the reader's segments

`378ce95394fa1ece054300db849faa9e26c6e30d`

[S03](findings.md#s03)

<a id="rev-3f59e1f06"></a>
### 3f59e1f06 · 2026-12-27

perf(search): index boolean clauses and preserve occurrence semantics

`3f59e1f062e6bc3a4464fa4b0ac64a4f8788bd66`

[S04](comparisons.md#s04) [S05](comparisons.md#s05)

<a id="rev-8d3b4de12"></a>
### 8d3b4de12 · 2026-12-23

perf(search): ask for all of a cold search's pages, cheaply (#960)

`8d3b4de12452f9da70d21f2ff0fcb0706ede1dd3`

[S06](comparisons.md#s06)

<a id="rev-d58091e01"></a>
### d58091e01 · 2026-12-27

perf(search): prune wildcard blocks and reduce work across segment expansions (#1006)

`d58091e01e3b87237742c867a3f94490fbbdb0c1`

[S07](comparisons.md#s07) [S09](comparisons.md#s09) [S40](comparisons.md#s40)

<a id="rev-f81832f19"></a>
### f81832f19 · 2026-08-28

fix(search): score multi-segment boolean queries from reader-wide statistics

`f81832f19b20622e405c78cd076fe87a2e2211a4`

[S08](findings.md#s08)

<a id="rev-0ed2584b6"></a>
### 0ed2584b6 · 2026-12-26

perf(search): bit-set counts on large segments, for multi-term clauses and in IndexSearcher.count (#986)

`0ed2584b66dc725f7bfcfe92e7967d890ee60a05`

[S08](findings.md#s08) [S29](findings.md#s29) [S30](comparisons.md#s30) [S33](comparisons.md#s33) [S34](findings.md#s34)

<a id="rev-f2aa49404"></a>
### f2aa49404 · 2026-12-25

perf(search): close threshold-path gaps to Lucene on OSB corpora (#975)

`f2aa49404b0ba0c71e8570d1ce73776b740d368c`

[S09](comparisons.md#s09)

<a id="rev-1ed26e29b"></a>
### 1ed26e29b · 2026-09-30

feat(search): run IndexOrDocValuesQuery in the scorer tree

`1ed26e29bbba73d4bbe4333e7723d0b9efdfedaf`

[S10](comparisons.md#s10)

<a id="rev-eb76a889c"></a>
### eb76a889c · 2026-08-30

fix: sweep every ported file against pinned lucene 10.5.0

`eb76a889cd6b2b78c6b0513c698a73f40e2206e2`

[C05](comparisons.md#c05) [C08](comparisons.md#c08) [CACHE01](findings.md#cache01) [IDX01](findings.md#idx01) [PST01](findings.md#pst01) [R08](comparisons.md#r08) [S10](comparisons.md#s10)

<a id="rev-a3e670e82"></a>
### a3e670e82 · 2026-09-25

feat(search): lucene's scorer tree and bulk scorers for every boolean shape

`a3e670e82b723cf83f3d65c56a9cc643ccae42b2`

[S11](comparisons.md#s11) [S12](comparisons.md#s12) [S17](comparisons.md#s17) [S21](comparisons.md#s21) [S23](comparisons.md#s23)

<a id="rev-ed0f96664"></a>
### ed0f96664 · 2026-11-05

Search sweep 2: collectors, conjunctions, MaxScore, point ranges, query cache (#88)

`ed0f9666473d76a61979fdcd3e609ebcf6e290ae`

[S13](comparisons.md#s13) [S36](findings.md#s36) [S38](findings.md#s38) [S40](comparisons.md#s40) [S41](comparisons.md#s41)

<a id="rev-4bc4af6b8"></a>
### 4bc4af6b8 · 2026-12-27

Defer phrase frequency until scoring and skip dense conjunction runs

`4bc4af6b81b5c07dd336c335a85a6b725dba45b0`

[PHR01](findings.md#phr01) [S13](comparisons.md#s13) [S26](comparisons.md#s26)

<a id="rev-9f5c469df"></a>
### 9f5c469df · 2026-12-26

perf(search): read a shared norm once per conjunction match (#994)

`9f5c469df947e6ee9ef7c2fd51cae3cfaf899e65`

[S14](comparisons.md#s14)

<a id="rev-3f34d6eed"></a>
### 3f34d6eed · 2026-09-26

perf(search): a windowed union for unscored term disjunctions; slices inline below 4K matches

`3f34d6eeddc775e85accbac87bb6bbe8e8aaaee4`

[S15](findings.md#s15)

<a id="rev-0d36feb99"></a>
### 0d36feb99 · 2026-12-24

perf(search): avoid redundant counting for balanced exact term disjunctions (#961)

`0d36feb9913409dbe428a0cb1874b6e6fed1782c`

[S17](comparisons.md#s17)

<a id="rev-7aa95ff72"></a>
### 7aa95ff72 · 2026-09-29

perf(search): every m1 query at least as fast as lucene on both corpora

`7aa95ff72a82d4c1db93703edc586ab9824089dd`

[S17](comparisons.md#s17)

<a id="rev-66e3af80c"></a>
### 66e3af80c · 2026-10-29

Search: filtered MaxScore bit-set path, cheaper disjunction/exclusion/conjunction steps (#41)

`66e3af80caff4d63ff2cf52b5d855aba23211a35`

[S18](comparisons.md#s18)

<a id="rev-1d63ce32b"></a>
### 1d63ce32b · 2026-12-27

perf(search): avoid redundant work in filtered and expanded queries (#1004)

`1d63ce32bc8af79207d457aa84233da6fbfdfa7d`

[S19](comparisons.md#s19)

<a id="rev-bc63fc6ad"></a>
### bc63fc6ad · 2026-09-28

perf(search): batch the scoring shapes Lucene runs a document at a time (read path r7)

`bc63fc6adb6779fcf2dcc58f5fdf1f60f1930365`

[S20](comparisons.md#s20)

<a id="rev-0551e5061"></a>
### 0551e5061 · 2026-11-15

perf(search): min_should_match scoring enumerates from the cheapest clauses, as WANDScorer does (#354)

`0551e5061d4b16492572ef32f4357929a635232c`

[S20](comparisons.md#s20)

<a id="rev-2a4b81b4a"></a>
### 2a4b81b4a · 2026-09-25

feat(search): prefix, wildcard and terms anywhere in the tree, sent by the plugin

`2a4b81b4a3ae3d5496049846a34d87f0c1e75f5e`

[S22](findings.md#s22) [S28](findings.md#s28)

<a id="rev-cea55bc79"></a>
### cea55bc79 · 2026-12-26

perf(search): tighten hot per-document loops (#995)

`cea55bc797443331f234fc067bf029df657099af`

[S22](findings.md#s22)

<a id="rev-2181828bc"></a>
### 2181828bc · 2026-10-22

perf(search): run reqoptsumscorer trees with concrete clause types

`2181828bc4cc182b1c61a99395c49891cfe41bd8`

[S23](comparisons.md#s23)

<a id="rev-539a5dcf3"></a>
### 539a5dcf3 · 2026-11-18

build: pin lucene 10.6.0 and match its behaviour (#506)

`539a5dcf3b7a0f80bba100bdd04a7254fd305843`

[S24](findings.md#s24)

<a id="rev-fdcbd8d08"></a>
### fdcbd8d08 · 2026-10-04

perf(search): score function queries a batch of documents at a time

`fdcbd8d0829fedbc8c88a66113e366d855d5a413`

[R07](comparisons.md#r07) [S25](findings.md#s25)

<a id="rev-24bb281ae"></a>
### 24bb281ae · 2026-11-11

perf(search): build a filtered boolean's clauses once; faster point range bitsets (#238)

`24bb281aea569dbb47b4590dd0605c68e87d4274`

[S25](findings.md#s25)

<a id="rev-2c5bdad1c"></a>
### 2c5bdad1c · 2026-09-25

perf(search): sloppy phrases reuse their matcher's buffers and prune on maxfreq

`2c5bdad1cfe6aadf4338cdddfefcef46affc08c0`

[S26](comparisons.md#s26)

<a id="rev-e35aa0fcb"></a>
### e35aa0fcb · 2026-12-27

Restore specialized two-term confirmation and checkpoint only scoring phrases

`e35aa0fcb1a85e22a7d66074a18db32ea52bcbff`

[PHR01](findings.md#phr01) [S26](comparisons.md#s26)

<a id="rev-956084f52"></a>
### 956084f52 · 2026-10-01

perf(search): stream a multi-term clause's terms into its union

`956084f52aab295c903b029720ebc571d126817c`

[S27](comparisons.md#s27)

<a id="rev-2c2c56f54"></a>
### 2c2c56f54 · 2026-12-26

fix: realign search and indexing with Lucene where a difference had no measured gain (#993)

`2c2c56f54a13d7f6e33b1c5bf0ce3fd587501b05`

[S27](comparisons.md#s27) [S29](findings.md#s29)

<a id="rev-dbb3e19d3"></a>
### dbb3e19d3 · 2026-11-04

Bulk dismax over boolean disjuncts, cached counts, 1M plugin benchmark (#84)

`dbb3e19d32edaec337a0f4fd33206edfe5aa58d2`

[S30](comparisons.md#s30) [S37](findings.md#s37)

<a id="rev-170fa36f9"></a>
### 170fa36f9 · 2026-12-17

perf(search): count two-clause booleans and masked ranges without the scorer (#827)

`170fa36f9aa37dcd2c8b2f1cef17e53a7ba8a23c`

[S31](comparisons.md#s31) [S32](findings.md#s32) [S34](findings.md#s34)

<a id="rev-2f9c6853d"></a>
### 2f9c6853d · 2026-09-25

feat(search): lucene's query cache for non-scoring clauses in the scorer tree

`2f9c6853d5928b1437673bf3687a0f0f912ec498`

[S35](comparisons.md#s35) [S36](findings.md#s36)

<a id="rev-7995cf37d"></a>
### 7995cf37d · 2026-09-30

feat(search): per-segment iscacheable for the scorer tree's query cache (m7)

`7995cf37d2b97c201521a8819ffe82df98278913`

[S35](comparisons.md#s35)

<a id="rev-951494268"></a>
### 951494268 · 2026-10-04

feat(search): port lucene-queries' function package and value-source grouping

`951494268d6c1781f1b8cb197aa42842e04a333a`

[R07](comparisons.md#r07) [S36](findings.md#s36)

<a id="rev-c3a675c0d"></a>
### c3a675c0d · 2026-12-08

perf(search): cache key hashed once, level-1 impacts folded, skip-index range windows (#704)

`c3a675c0d3ffcb3ac67280a3ab79f26533cd027d`

[S36](findings.md#s36) [S37](findings.md#s37)

<a id="rev-cc90801a9"></a>
### cc90801a9 · 2026-10-01

perf(search): pool the multi-term clause's bit set across queries

`cc90801a945360dbb3253d48d261773a18e5ebe3`

[S37](findings.md#s37)

<a id="rev-eafce08e1"></a>
### eafce08e1 · 2026-12-19

perf(search): copy cached exclusions in bulk and reuse scored prefix matches (#908)

`eafce08e1831509005f498f6db469189169b2a43`

[R03](comparisons.md#r03) [S38](findings.md#s38) [S39](comparisons.md#s39)

<a id="rev-f9296f058"></a>
### f9296f058 · 2026-12-20

perf(search): advance dense term pairs sequentially with cached exclusions (#912)

`f9296f0586b26b01dfd6fd46f55464c9b6d4b186`

[S39](comparisons.md#s39)

<a id="rev-074781688"></a>
### 074781688 · 2026-08-30

fix: close the sweep's tier-A findings and reconcile its ledger

`074781688794bdb30c273ec3c9fd163b3b45ba07`

[S41](comparisons.md#s41)

<a id="rev-3a473bd00"></a>
### 3a473bd00 · 2026-12-26

perf(search): use one pass for wide exact term queries when pruning saves little (#1000)

`3a473bd005390d12787ef7968112e7ecac1a81e9`

[S42](comparisons.md#s42)

<a id="rev-d6a4659ac"></a>
### d6a4659ac · 2026-12-27

perf(search): avoid a second pass when one term dominates an exact OR (#1001)

`d6a4659acb413f9ec871477e4050d9d92d84af69`

[S42](comparisons.md#s42)

<a id="rev-422457351"></a>
### 422457351 · 2026-12-25

perf(search): one counting pass for uncached lone phrases and synonyms (#979)

`4224573510e64b8111ff429451f7a8ad2c0c9947`

[S42](comparisons.md#s42)

<a id="rev-e33fb6064"></a>
### e33fb6064 · 2026-12-26

perf(search): score exact totals once where a count does not pay, faster point-set filters and dense conjunctions (#997)

`e33fb606459ab3327c15f4a17c4a3fea50996efb`

[S42](comparisons.md#s42)

<a id="rev-019d7d589"></a>
### 019d7d589 · 2026-12-26

perf(search): fix the remaining slow cases vs stock with work-pinning tests (#987)

`019d7d58959a306b4f7d422a6ce11d669a2b4782`

[S43](comparisons.md#s43)

<a id="rev-0c4506da7"></a>
### 0c4506da7 · 2026-10-18

feat(facet): port the facet counting layer

`0c4506da74d3c9c8b0a40b6ea89cb5e092ad076b`

[FAC01](findings.md#fac01) [S44](comparisons.md#s44)

<a id="rev-72afa2036"></a>
### 72afa2036 · 2026-10-28

feat(search): close the Asserting, BulkScorerWrapperScorer and ScorerIndexSearcher gaps (#13)

`72afa203691009b2cc20562be47716b5f6052cd3`

[S45](comparisons.md#s45)

<a id="rev-2e0a4a51e"></a>
### 2e0a4a51e · 2026-07-14

feat(index): add sort-preserving k-way segment merge

`2e0a4a51e8d299616c7507c08da884d4b5c7ea3b`

[IDX01](findings.md#idx01)

<a id="rev-3900ee231"></a>
### 3900ee231 · 2026-09-30

feat(search): doc-values skip-index range iteration and m7 dv fixture (m7)

`3900ee231e80e10fb7aceb45b637413f6837d359`

[DV01](findings.md#dv01)

<a id="rev-34ccc1c63"></a>
### 34ccc1c63 · 2026-12-07

feat(search): stage exact scoring columns with reclaimable leases (#696)

`34ccc1c6347f4f93a57eb72cca0e70a6ea9c4a1e`

[DV01](findings.md#dv01)

<a id="rev-56efe64f5"></a>
### 56efe64f5 · 2026-10-28

Codecs: Java-exact LZ4 for DV terms dict and term vectors; faster decode and byte-vector kernels (#27)

`56efe64f505f72eeaea0fe13ef72b07bf2d2d675`

[VEC01](findings.md#vec01)

<a id="rev-f56a9ecf4"></a>
### f56a9ecf4 · 2026-11-28

feat(arrow): read an index as an Arrow source (pyarrow, Polars, DuckDB, Spark) (#620)

`f56a9ecf4a04d60307758978d22ae5c3fd69afb1`

[STO01](findings.md#sto01)

<a id="rev-d061ff880"></a>
### d061ff880 · 2026-11-28

fix(arrow): a scan skips soft-deleted documents (#631)

`d061ff88051a1fcac7a68cc6612e72cc7df7d4a9`

[STO01](findings.md#sto01)

<a id="rev-9f8d58c59"></a>
### 9f8d58c59 · 2026-10-14

perf(analysis): per-thread component pools, word-at-a-time UTF-16 length

`9f8d58c59623921e5faca84adeac2b2d41ebedcd`

[ANA01](findings.md#ana01)

<a id="rev-698673886"></a>
### 698673886 · 2026-08-28

perf(search): port advanceShallow -- stop decoding blocks we then skip

`698673886a7783d81a30a752bbbda55ef73f436b`

[C01](comparisons.md#c01) [PST01](findings.md#pst01)

<a id="rev-935b3d46e"></a>
### 935b3d46e · 2026-09-26

perf(search): scoring term legs outside TOP_SCORES read no impacts

`935b3d46ee2faa3e43f1e0bd3a2714be19187121`

[PST01](findings.md#pst01)

<a id="rev-c2a6f29c5"></a>
### c2a6f29c5 · 2026-12-24

perf(codecs): decode constant posting frequencies directly (#971)

`c2a6f29c5ec4c6364205b04f05083681578b63c5`

[PST01](findings.md#pst01)

<a id="rev-17a19db63"></a>
### 17a19db63 · 2026-10-18

perf(index): buffer document-api postings hashed at inversion

`17a19db63d93342d73e3dc20b6451bc22f45b78c`

[IDX02](findings.md#idx02)

<a id="rev-616674dec"></a>
### 616674dec · 2026-11-06

Realtime search: buffers read as chunks kept across views (ABI 69) (#122)

`616674decb489153586c5b5f2331b3d85bdee940`

[IDX02](findings.md#idx02)

<a id="rev-1dbed7c72"></a>
### 1dbed7c72 · 2026-10-17

feat(suggest): port the fst and wfst completion lookups, sorters and dictionaries

`1dbed7c727d365cb40939837c2aa8abc7172ce7c`

[SUG01](findings.md#sug01) [SUG02](findings.md#sug02)

<a id="rev-843b2efd6"></a>
### 843b2efd6 · 2026-10-17

feat(search): port lucene's classification module

`843b2efd6accba4981063faeb1b60dd6df2403bb`

[CLS01](findings.md#cls01)

<a id="rev-17879c70d"></a>
### 17879c70d · 2026-10-21

perf(search): read the memory index in heap for the unified highlighter

`17879c70d64c4f3f5d32d46e5608065cb9ef5f45`

[MEM01](findings.md#mem01)

<a id="rev-b9f8ad9a0"></a>
### b9f8ad9a0 · 2026-10-21

feat(search): port the unified highlighter's phrase helper, overlay and batching

`b9f8ad9a003d5efba9b2175b61a1c267af1f6373`

[HL01](findings.md#hl01)

<a id="rev-faebd37bb"></a>
### faebd37bb · 2026-10-04

perf(search): benchmark the query-time joins against lucene and close the gaps

`faebd37bbf92fc8cc6ebfe50c399108d7a6961c7`

[JOIN01](findings.md#join01) [JOIN02](findings.md#join02)

<a id="rev-e36f1e0b8"></a>
### e36f1e0b8 · 2026-10-04

fix(search): bound the query-time join's from-side memory and refuse foreign segments

`e36f1e0b8f693d8a3aa8f6f74d0eabab23b9b277`

[JOIN01](findings.md#join01) [JOIN02](findings.md#join02)

<a id="rev-9ebce8055"></a>
### 9ebce8055 · 2026-10-14

feat(search): port lucene's SimpleQueryParser

`9ebce8055c2bf0a2e2d4721ae92fc6b4e263c211`

[QP01](findings.md#qp01)

<a id="rev-db6423472"></a>
### db6423472 · 2026-10-28

perf(search): correctness and speed pass over scoring, collectors, sorting, rescoring, kNN, parsers, highlighting (#28)

`db64234729b1cdfdd9c94da6b10ceaaecfa2b177`

[QP01](findings.md#qp01) [QP02](findings.md#qp02)

<a id="rev-1eaa1b154"></a>
### 1eaa1b154 · 2026-10-19

feat(search): port lucene-sandbox's document package and multi-range queries

`1eaa1b1546708591a793b79d4efd8de4d5745a53`

[SBX01](findings.md#sbx01) [X01](comparisons.md#x01)

<a id="rev-d415f0cae"></a>
### d415f0cae · 2026-10-28

perf: facets, grouping, join, geo, s2, spatial-extras (+ parser recursion and S2 shift fixes) (#33)

`d415f0caebb98b2104a9e6d8f3b7222747416e27`

[G03](comparisons.md#g03) [GRP01](findings.md#grp01)

<a id="rev-01ce80dd9"></a>
### 01ce80dd9 · 2026-10-04

perf(search): close most of the grouping gaps against lucene

`01ce80dd935c44b9ae68da37efd0cb335097efc5`

[GRP01](findings.md#grp01)

<a id="rev-a0861906e"></a>
### a0861906e · 2026-10-28

perf: util bitsets/automata/hashing, spatial3d, monitor, memory, spell (+3 correctness fixes) (#31)

`a0861906e0e2189b56547e207b2402d5108a8151`

[MON01](findings.md#mon01) [R04](comparisons.md#r04) [R10](comparisons.md#r10)

<a id="rev-94663b11d"></a>
### 94663b11d · 2026-09-25

feat(search): phrases anywhere in the query tree, and the plugin sends them

`94663b11dbc8c5a0767d28f16dc59a32bd71754d`

[PHR01](findings.md#phr01)

<a id="rev-a7119ad47"></a>
### a7119ad47 · 2026-12-26

perf(search): match exact phrases lazily as ExactPhraseMatcher does (#992)

`a7119ad4722520920c2f32b8478baec941c6a0e3`

[PHR01](findings.md#phr01)

<a id="rev-4e5d6dbe3"></a>
### 4e5d6dbe3 · 2026-10-29

Memory pass: flat merge postings, reused merge decode buffers, no source-file copies, phrase cursor moves, alloc-profile harness (#42)

`4e5d6dbe3c312b8e26d768c465b4d40cda3d44b2`

[PHR01](findings.md#phr01)

<a id="rev-536939dfa"></a>
### 536939dfa · 2026-08-31

fix: close the sweep's memory-shape and missing-behaviour findings

`536939dfa64b086fa4984596f22f314f15c8a0dd`

[SPN01](findings.md#spn01)

<a id="rev-f272cb854"></a>
### f272cb854 · 2026-10-01

perf(search): speed up the m7 query families against lucene

`f272cb854d9e04dc294dac14b83da3c2a36b6982`

[SPN01](findings.md#spn01)

<a id="rev-35fed5e71"></a>
### 35fed5e71 · 2026-12-15

perf(search): accelerate shard aggregations and document the 1m comparison (#806)

`35fed5e717b427eb62ced003024901d0df8cae36`

[SPN01](findings.md#spn01)

<a id="rev-0156a3d3d"></a>
### 0156a3d3d · 2026-12-27

perf(store): write a file of known length into one allocation in memory (#1002)

`0156a3d3d32ae71ad845d41525b09cfb93229b67`

[STO02](findings.md#sto02)

<a id="rev-b58186045"></a>
### b58186045 · 2026-12-27

feat(store): hand out a sized in-memory file to fill in place (#1003)

`b58186045170a220f2efe23e57cd09b42972de67`

[STO02](findings.md#sto02)

<a id="rev-ad3c1ac9f"></a>
### ad3c1ac9f · 2026-09-26

perf(search): skip out-of-range values while missing ones compete, read single-valued sorted numerics as numerics

`ad3c1ac9f3b2e0c177fc98b82f547389aeeac9b2`

[SORT01](findings.md#sort01)

<a id="rev-e06475fd6"></a>
### e06475fd6 · 2026-09-26

fix(search): review findings -- middle selectors fall back, exact jni term buffers, sampled missing-value rebuilds, process-wide column budget

`e06475fd6c9515e3e870048bb4d678c8d1028d31`

[SORT01](findings.md#sort01)

<a id="rev-e6d623afb"></a>
### e6d623afb · 2026-12-25

perf(search): term sets sorted once, fixed-width point sets, batched keyword-sort walk (#977)

`e6d623afb8ffdec320583722c5520f13008fcc79`

[C09](comparisons.md#c09) [SORT01](findings.md#sort01)

<a id="rev-688e584ff"></a>
### 688e584ff · 2026-11-04

Faster geo, facet, grouping/join and util hot paths (#89)

`688e584ff8d698be379953ae37511045b4874433`

[FAC01](findings.md#fac01)

<a id="rev-d9ebb7885"></a>
### d9ebb7885 · 2026-10-14

feat(search): port lucene's classic and multi-field query parsers

`d9ebb7885aecf1aed30c03a1cfad178336b9184c`

[QP02](findings.md#qp02)

<a id="rev-2066cf8ba"></a>
### 2066cf8ba · 2026-09-30

feat(index): reader api trait layer and the reader wrappers (m7)

`2066cf8babfd506749e954d243682c9d35de4717`

[VEC02](findings.md#vec02)

<a id="rev-774c47c43"></a>
### 774c47c43 · 2026-12-27

Align native search and vector execution with Lucene and bound wide-query work

`774c47c430831625d8af8e2d2736be91c9cd3294`

[VEC02](findings.md#vec02)

<a id="rev-457465b92"></a>
### 457465b92 · 2026-12-21

fix(index): align leaf searches and segment imports with lucene (#921)

`457465b9248b24326543056712bd6ac3ca568314`

[VEC02](findings.md#vec02)

<a id="rev-d261ab038"></a>
### d261ab038 · 2026-10-28

Route every query family through SimpleText segments (#17)

`d261ab038e1f43d6424a3fa3801eb4652b4cb341`

[TXT01](findings.md#txt01)

<a id="rev-e0f00a118"></a>
### e0f00a118 · 2026-10-28

Reader paths: zero-copy compound members and per-field dictionaries, per-thread blocktree lookup state, Fx-hashed HNSW merge sets (#36)

`e0f00a118f1c6ef4404f6b22f36211027e556376`

[C02](comparisons.md#c02)

<a id="rev-4defc30d8"></a>
### 4defc30d8 · 2026-12-23

perf(codecs): decode packed point membership into bounded bitmaps (#944)

`4defc30d8d9c95e359e635b6e76a433bc6640c08`

[C03](comparisons.md#c03)

<a id="rev-ac27a5e88"></a>
### ac27a5e88 · 2026-12-16

perf(fetch): skip stored reader setup for cached documents (#825)

`ac27a5e8811810bea31acbc94af6fad2a64266e8`

[C04](comparisons.md#c04)

<a id="rev-411701a26"></a>
### 411701a26 · 2026-11-16

Fetch phase: decompress a stored-fields chunk once for a run of nearby hits (#409)

`411701a26d854eedc37d2ae639cb76f80c6a9c95`

[C04](comparisons.md#c04)

<a id="rev-b5be9403a"></a>
### b5be9403a · 2026-10-07

perf(kuromoji): scan the lattice's arcs as cost records and drop per-token allocations

`b5be9403a7c687125a2b5873ed3426d51ea23d6d`

[A01](comparisons.md#a01)

<a id="rev-985a03e72"></a>
### 985a03e72 · 2026-10-28

perf(analysis): allocation-free token state, table lookups, two correctness fixes (#30)

`985a03e72e237c915b84198261dca3a311363d86`

[A02](comparisons.md#a02)

<a id="rev-1d917358b"></a>
### 1d917358b · 2026-10-07

feat(analysis): port nori and bring kuromoji to parity with lucene

`1d917358b34908563f24b4cbf915182dd3ef708a`

[A03](comparisons.md#a03) [A07](comparisons.md#a07)

<a id="rev-55ee830f9"></a>
### 55ee830f9 · 2026-10-08

feat(icu): port icu4j normalization tokenizer and collation

`55ee830f9e75b296f177cf9fdba23dacce8167e3`

[A04](comparisons.md#a04)

<a id="rev-735a002ee"></a>
### 735a002ee · 2026-10-07

perf(analysis): reuse morfologik lookup buffers and bound its walks

`735a002eeaaab30bc579aabbebe8636d1754884e`

[A05](comparisons.md#a05)

<a id="rev-432d118c6"></a>
### 432d118c6 · 2026-10-12

chore(wip): m12 part 3b opennlp work in progress, ungated

`432d118c6d706da3e2160cf8899dcf3cf6e854b0`

[A06](comparisons.md#a06)

<a id="rev-0a78569ff"></a>
### 0a78569ff · 2026-10-28

perf(analysis): remaining findings: OpenNLP, ICU, char filters, synonyms, morph; three correctness fixes (#34)

`0a78569ff02f7cf440b514f41872d0b11b13d9d9`

[A06](comparisons.md#a06) [A08](comparisons.md#a08) [A09](comparisons.md#a09)

<a id="rev-64aa77c7a"></a>
### 64aa77c7a · 2026-10-07

feat(analysis): port the phonetic module and its commons codec encoders

`64aa77c7a922da1b93370bde0da4311ae0fda664`

[A07](comparisons.md#a07)

<a id="rev-793568938"></a>
### 793568938 · 2026-10-07

feat(analysis): port smartcn chinese segmentation

`7935689389836e9f679ff70781f753a83a11ea30`

[A08](comparisons.md#a08)

<a id="rev-fbfc3641a"></a>
### fbfc3641a · 2026-10-07

feat(analysis): port stempel and morfologik and benchmark the m12 modules

`fbfc3641a6a26f001a98f1773ed4b149ad242cbb`

[A09](comparisons.md#a09)

<a id="rev-281bac611"></a>
### 281bac611 · 2026-10-18

feat(facet): port value, range and facetset counting

`281bac611fd8f26dc99a7419709a83d75a3a768e`

[F01](comparisons.md#f01)

<a id="rev-59f2e9b84"></a>
### 59f2e9b84 · 2026-10-05

feat(search): port lucene-queries' CommonTermsQuery

`59f2e9b84109bf7a26aacf07e64db5fba74490b8`

[Q01](comparisons.md#q01)

<a id="rev-994176abe"></a>
### 994176abe · 2026-10-02

feat(spatial3d): port lucene-spatial3d with its query, sorts and fixtures

`994176abe4cbcb022f57ae7a60e03ecdd4aac095`

[G01](comparisons.md#g01)

<a id="rev-f242113db"></a>
### f242113db · 2026-10-02

feat(search): port spatial-extras' strategies, queries, facets and value sources

`f242113dbfcf8e4369f9b54461d6d8c04aab68f7`

[G02](comparisons.md#g02)

<a id="rev-ee9ad583c"></a>
### ee9ad583c · 2026-09-30

feat(codecs): read every non-vector lucene 9.0-10.3 format (m8 t8.2/t8.3)

`ee9ad583c1f7ca0abff3b19d816264dad96b0f8a`

[B01](comparisons.md#b01)

<a id="rev-caee20625"></a>
### caee20625 · 2026-10-20

feat(codecs): port lucene-codecs' bitvectors

`caee206255893493d407d3ddf0ddb3c80b58b91d`

[V01](comparisons.md#v01)

<a id="rev-090002f14"></a>
### 090002f14 · 2026-11-07

Bitset counts use AVX-512 VPOPCNTDQ when available; micro harness allocates with mimalloc (#147)

`090002f145198e3671ba26b673d281dfc7f2d96a`

[C06](comparisons.md#c06)

<a id="rev-2e3e0ed44"></a>
### 2e3e0ed44 · 2026-09-24

feat(index): concurrent indexing and merge scheduler (m4 t4.3)

`2e3e0ed4429a0dcab62cfb0662e6c3fe26c99a27`

[C07](comparisons.md#c07)

<a id="rev-39b53be1a"></a>
### 39b53be1a · 2026-08-27

perf(search): score from a precomputed norm table, as Lucene does

`39b53be1acf219f354efd2341a47fe97bd8a9e5e`

[C08](comparisons.md#c08)

<a id="rev-4cc060492"></a>
### 4cc060492 · 2026-09-26

perf(search): cut the native path's fixed per-request cost

`4cc0604926b2b629393e03cd333d482c67170731`

[C08](comparisons.md#c08)

<a id="rev-e732cd178"></a>
### e732cd178 · 2026-09-30

feat(search): every lucene similarity, and a per-class port inventory gate (m7 t7.1, t7.3)

`e732cd178007a9841d8244218d47961b91ca88a2`

[C08](comparisons.md#c08)

<a id="rev-b633db614"></a>
### b633db614 · 2026-10-17

feat(search): port lucene-misc's high freq terms

`b633db6142e7a80ecbfef507ddbe71551bbad5e8`

[X02](comparisons.md#x02)

<a id="rev-16a888a68"></a>
### 16a888a68 · 2026-10-19

feat(search): port lucene's replicator nrt package

`16a888a683fa0d98ec3e87c0158dd2a5ef07e495`

[X03](comparisons.md#x03)

<a id="rev-9622ab516"></a>
### 9622ab516 · 2026-10-17

feat(search): port lucene's expressions module

`9622ab516ab559c4a32dc5583442c32e92f56b63`

[X04](comparisons.md#x04)

<a id="rev-eafb02994"></a>
### eafb02994 · 2026-11-07

Expressions: opt-in column-at-a-time batch backend; rescorer and sort rewrite read batches (#150)

`eafb029943b72d9409baaca72ea1a086a0b23e1e`

[X04](comparisons.md#x04)

<a id="rev-9335b7a4e"></a>
### 9335b7a4e · 2026-11-07

Expressions: batch backend by default, vectorised StrictMath ln/exp/sin/cos (#156)

`9335b7a4e9fc10864c88a8de0cf6190ae02bc80b`

[X04](comparisons.md#x04)

<a id="rev-9aa2888e8"></a>
### 9aa2888e8 · 2026-10-21

feat(tools): port the demo command lines

`9aa2888e8c209ff4c5f15231bec1c5f235f78071`

[T01](comparisons.md#t01)

<a id="rev-4fd807b77"></a>
### 4fd807b77 · 2026-10-21

feat(tools): port luke's index inspector models

`4fd807b778dc1ebde9c5a390158fe378b869b1cb`

[T02](comparisons.md#t02)

<a id="rev-e5188d731"></a>
### e5188d731 · 2026-10-22

feat(test-framework): port the mock analysis chain

`e5188d731fced48c6bfcfa851e5fa17592855017`

[T03](comparisons.md#t03)

<a id="rev-bf7f37638"></a>
### bf7f37638 · 2026-10-21

feat(tools): port benchmark's search-quality tools

`bf7f37638283a1eee6cf6d1045969c6587f13bc0`

[T04](comparisons.md#t04)

<a id="rev-3b34ab5be"></a>
### 3b34ab5be · 2026-09-27

feat(search): end index-sorted segments early natively (ABI 23)

`3b34ab5beae673fdd2693f1aa6d51c4cc2f3be93`

[C09](comparisons.md#c09)

<a id="rev-f7ed85112"></a>
### f7ed85112 · 2026-10-20

feat(codecs): port lucene-sandbox's IDVersion postings format

`f7ed85112ba131e6e84e109613bd2fbfe88f2738`

[X05](comparisons.md#x05)

<a id="rev-eda59257b"></a>
### eda59257b · 2026-09-30

feat(codecs): filtered hnsw graph search behind knnsearchstrategy's threshold (m7)

`eda59257b0f5bd849f8ff5e19eb2e10d8525a41e`

[R01](comparisons.md#r01)

<a id="rev-9f565b464"></a>
### 9f565b464 · 2026-12-09

fix: carry Lucene 10.6.1 and main bug fixes (#707)

`9f565b4644f99b72bbc729e9d0ebbfb8ae607120`

[R01](comparisons.md#r01)

<a id="rev-e54b44e37"></a>
### e54b44e37 · 2026-10-03

feat(search): port lucene-join's block-join queries and sort field

`e54b44e37578873731ee1f179a4f2d6b97ffae2b`

[R02](comparisons.md#r02)

<a id="rev-77f7a8545"></a>
### 77f7a8545 · 2026-11-12

feat(memory): charge native searches to the request breaker; node off-heap bound; query cache node budget

`77f7a85459782e803aa90973a0461faa5a84acc3`

[R03](comparisons.md#r03)

<a id="rev-67c1ee8b7"></a>
### 67c1ee8b7 · 2026-12-07

fix(search): enforce query cache budgets across segments

`67c1ee8b7ceaca3f87e63e4cbaeaadd7736caa7b`

[R03](comparisons.md#r03)

<a id="rev-c8b5a0392"></a>
### c8b5a0392 · 2026-10-16

feat(search): port lucene's monitor regexp handler and debug

`c8b5a03920266538b8c568161020bb22875edf50`

[R04](comparisons.md#r04) [R10](comparisons.md#r10)

<a id="rev-4f0de322b"></a>
### 4f0de322b · 2026-09-30

feat(search): the matches api for the scorer-tree queries, sloppy phrase lead capture (m7)

`4f0de322bc77eacee05c2539bc67e97c55aacc6e`

[R05](comparisons.md#r05)

<a id="rev-24f584a52"></a>
### 24f584a52 · 2026-11-16

Native profile output for accelerated searches (#402)

`24f584a527c3b7afd50e63498c12b7ca263005d3`

[R06](comparisons.md#r06)

<a id="rev-c49f72709"></a>
### c49f72709 · 2026-10-06

fix(search): match lucene's query strings and unscored clause explanations

`c49f727093f07495405a72600a88e8c014c79855`

[R07](comparisons.md#r07)

<a id="rev-daf328d9e"></a>
### daf328d9e · 2026-12-27

perf(search): verify facet candidates, share sorted collection and defer scale scans

`daf328d9e87789d3238203de7bbe9e1e06909001`

[R07](comparisons.md#r07)

<a id="rev-243baf4b8"></a>
### 243baf4b8 · 2026-07-14

feat(search): add basic query cache primitive

`243baf4b88f1a4d8eea67f01a4da1eef63aa4b81`

[R08](comparisons.md#r08)

<a id="rev-b8122d02d"></a>
### b8122d02d · 2026-10-21

feat(codecs): port lucene-codecs' simpletext knn vectors and codec

`b8122d02dfbad8710e8f4c96c56668d84fc54bfe`

[R09](comparisons.md#r09)

<a id="rev-1025c02cf"></a>
### 1025c02cf · 2026-10-16

feat(search): port lucene's monitor matching path

`1025c02cf96c3ff8c90781b3a1ebae5cfaa0d729`

[R10](comparisons.md#r10)

<a id="rev-e504d0b10"></a>
### e504d0b10 · 2026-10-02

feat(util): port spatial-extras' prefix trees and query package

`e504d0b105c8221b542fb150f08deb9cef45117a`

[G03](comparisons.md#g03)

<a id="rev-d76d25dc0"></a>
### d76d25dc0 · 2026-10-03

perf(search): cut per-cell and per-query allocation in the prefix-tree traversals

`d76d25dc030bcfad5825420d2c5fc4a7ae20bcd7`

[G03](comparisons.md#g03)

