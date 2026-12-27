# Module and crate coverage

**Continuing review** · [Current coverage](sweep/README.md) · [Additional findings](sweep/findings.md). The counts below preserve the original sweep. Use the SQLite views `sweep_remaining` and `all_findings` for current totals.

[Overview](README.md) · [Machine-readable table](units.tsv) · [File detail](file-coverage.tsv) · [Method queue](coverage.tsv)

An anchor can sit inside several nested methods or outside every method. The overlap column counts declarations whose line range contains a cited line. Every method still needs a whole-body and caller review for a completeness claim. A class hint or a path in a historical ledger is weaker evidence.

## Java modules

| Unit | Role | Files cited / total | Methods with overlap / total | Prior unsupported | Decisions |
|---|---|---:|---:|---:|---|
| analysis/common | Lucene source | 1 / 578 | 1 / 3181 | 7 | [A01](comparisons.md#a01) |
| analysis/icu | Lucene source | 1 / 26 | 1 / 130 | 0 | [A04](comparisons.md#a04) |
| analysis/kuromoji | Lucene source | 1 / 59 | 1 / 323 | 0 | [A02](comparisons.md#a02) |
| analysis/morfologik | Lucene source | 1 / 9 | 1 / 33 | 0 | [A05](comparisons.md#a05) |
| analysis/nori | Lucene source | 1 / 40 | 2 / 213 | 0 | [A03](comparisons.md#a03) |
| analysis/opennlp | Lucene source | 2 / 20 | 2 / 85 | 0 | [A06](comparisons.md#a06) |
| analysis/phonetic | Lucene source | 1 / 10 | 1 / 28 | 0 | [A07](comparisons.md#a07) |
| analysis/smartcn | Lucene source | 1 / 21 | 2 / 85 | 0 | [A08](comparisons.md#a08) |
| analysis/stempel | Lucene source | 2 / 21 | 2 / 98 | 0 | [A09](comparisons.md#a09) |
| backward-codecs | Lucene source | 1 / 184 | 2 / 2782 | 0 | [B01](comparisons.md#b01) |
| benchmark | harness or fixture | 2 / 128 | 2 / 690 | 0 | [T04](comparisons.md#t04) |
| benchmark-jmh | harness or fixture | 1 / 41 | 0 / 388 | 0 | [T05](comparisons.md#t05) |
| classification | Lucene source | 1 / 19 | 1 / 110 | 0 | [CLS01](findings.md#cls01) |
| codecs | Lucene source | 2 / 95 | 6 / 1400 | 0 | [R09](comparisons.md#r09) [TXT01](findings.md#txt01) [V01](comparisons.md#v01) |
| core | Lucene source | 68 / 1243 | 126 / 17274 | 0 | [ANA01](findings.md#ana01) [C01](comparisons.md#c01) [C02](comparisons.md#c02) [C03](comparisons.md#c03) [C04](comparisons.md#c04) [C05](comparisons.md#c05) [C06](comparisons.md#c06) [C07](comparisons.md#c07) [C08](comparisons.md#c08) [C09](comparisons.md#c09) [CACHE01](findings.md#cache01) [DV01](findings.md#dv01) [IDX01](findings.md#idx01) [IDX02](findings.md#idx02) [PHR01](findings.md#phr01) [PST01](findings.md#pst01) [R01](comparisons.md#r01) [R03](comparisons.md#r03) [R05](comparisons.md#r05) [R08](comparisons.md#r08) [S01](comparisons.md#s01) [S02](comparisons.md#s02) [S03](findings.md#s03) [S04](comparisons.md#s04) [S05](comparisons.md#s05) [S06](comparisons.md#s06) [S07](comparisons.md#s07) [S08](findings.md#s08) [S09](comparisons.md#s09) [S10](comparisons.md#s10) [S11](comparisons.md#s11) [S12](comparisons.md#s12) [S13](comparisons.md#s13) [S14](comparisons.md#s14) [S15](findings.md#s15) [S16](comparisons.md#s16) [S17](comparisons.md#s17) [S18](comparisons.md#s18) [S19](comparisons.md#s19) [S20](comparisons.md#s20) [S21](comparisons.md#s21) [S22](findings.md#s22) [S23](comparisons.md#s23) [S24](findings.md#s24) [S25](findings.md#s25) [S26](comparisons.md#s26) [S27](comparisons.md#s27) [S28](findings.md#s28) [S29](findings.md#s29) [S30](comparisons.md#s30) [S31](comparisons.md#s31) [S32](findings.md#s32) [S33](comparisons.md#s33) [S34](findings.md#s34) [S35](comparisons.md#s35) [S36](findings.md#s36) [S37](findings.md#s37) [S38](findings.md#s38) [S39](comparisons.md#s39) [S40](comparisons.md#s40) [S41](comparisons.md#s41) [S42](comparisons.md#s42) [S43](comparisons.md#s43) [S44](comparisons.md#s44) [S45](comparisons.md#s45) [SBX01](findings.md#sbx01) [SORT01](findings.md#sort01) [SPN01](findings.md#spn01) [STO01](findings.md#sto01) [STO02](findings.md#sto02) [VEC01](findings.md#vec01) [VEC02](findings.md#vec02) |
| core.tests | harness or fixture | 1 / 3 | 0 / 1 | 0 | [T06](comparisons.md#t06) |
| demo | tool | 1 / 20 | 1 / 141 | 0 | [T01](comparisons.md#t01) |
| expressions | Lucene source | 1 / 20 | 1 / 257 | 0 | [X04](comparisons.md#x04) |
| facet | Lucene source | 4 / 101 | 8 / 943 | 0 | [F01](comparisons.md#f01) [FAC01](findings.md#fac01) [S44](comparisons.md#s44) |
| grouping | Lucene source | 1 / 34 | 2 / 267 | 0 | [GRP01](findings.md#grp01) |
| highlighter | Lucene source | 1 / 95 | 2 / 862 | 0 | [HL01](findings.md#hl01) |
| join | Lucene source | 3 / 31 | 5 / 475 | 0 | [JOIN01](findings.md#join01) [JOIN02](findings.md#join02) [R02](comparisons.md#r02) |
| luke | tool | 1 / 163 | 1 / 1324 | 0 | [T02](comparisons.md#t02) |
| memory | Lucene source | 1 / 3 | 2 / 204 | 0 | [MEM01](findings.md#mem01) |
| misc | Lucene source | 1 / 39 | 1 / 365 | 0 | [X02](comparisons.md#x02) |
| monitor | Lucene source | 4 / 41 | 6 / 362 | 0 | [MON01](findings.md#mon01) [R04](comparisons.md#r04) [R10](comparisons.md#r10) |
| queries | Lucene source | 7 / 165 | 12 / 2074 | 0 | [Q01](comparisons.md#q01) [R07](comparisons.md#r07) [S36](findings.md#s36) [SPN01](findings.md#spn01) |
| queryparser | Lucene source | 3 / 250 | 5 / 1460 | 7 | [QP01](findings.md#qp01) [QP02](findings.md#qp02) |
| replicator | Lucene source | 1 / 13 | 1 / 96 | 0 | [X03](comparisons.md#x03) |
| sandbox | Lucene source | 5 / 131 | 8 / 1268 | 0 | [R06](comparisons.md#r06) [SBX01](findings.md#sbx01) [X01](comparisons.md#x01) [X05](comparisons.md#x05) |
| spatial-extras | Lucene source | 4 / 76 | 7 / 799 | 0 | [G02](comparisons.md#g02) [G03](comparisons.md#g03) |
| spatial-test-fixtures | harness or fixture | 1 / 2 | 1 / 43 | 0 | [T07](comparisons.md#t07) |
| spatial3d | Lucene source | 1 / 106 | 2 / 1309 | 0 | [G01](comparisons.md#g01) |
| suggest | Lucene source | 2 / 81 | 4 / 629 | 0 | [SUG01](findings.md#sug01) [SUG02](findings.md#sug02) |
| test-framework | harness or fixture | 1 / 237 | 2 / 3478 | 0 | [T03](comparisons.md#t03) |

## Rust crates

| Unit | Role | Files cited / total | Methods with overlap / total | Prior unsupported | Decisions |
|---|---|---:|---:|---:|---|
| lucene-aggs | extension or integration | 0 / 22 | 0 / 591 | 0 | — |
| lucene-analysis | Lucene source | 3 / 216 | 6 / 3968 | 0 | [A01](comparisons.md#a01) [A06](comparisons.md#a06) [ANA01](findings.md#ana01) |
| lucene-analysis-icu | Lucene source | 1 / 54 | 1 / 1101 | 0 | [A04](comparisons.md#a04) |
| lucene-analysis-kuromoji | Lucene source | 2 / 23 | 2 / 307 | 0 | [A02](comparisons.md#a02) |
| lucene-analysis-morfologik | Lucene source | 1 / 10 | 1 / 133 | 0 | [A05](comparisons.md#a05) |
| lucene-analysis-nori | Lucene source | 1 / 18 | 2 / 197 | 0 | [A03](comparisons.md#a03) |
| lucene-analysis-opennlp | Lucene source | 1 / 21 | 2 / 304 | 0 | [A06](comparisons.md#a06) |
| lucene-analysis-phonetic | Lucene source | 1 / 18 | 1 / 254 | 0 | [A07](comparisons.md#a07) |
| lucene-analysis-smartcn | Lucene source | 1 / 18 | 2 / 119 | 0 | [A08](comparisons.md#a08) |
| lucene-analysis-stempel | Lucene source | 2 / 9 | 2 / 78 | 0 | [A09](comparisons.md#a09) |
| lucene-classification | Lucene source | 1 / 7 | 2 / 126 | 0 | [CLS01](findings.md#cls01) |
| lucene-codecs | Lucene source | 14 / 231 | 27 / 7034 | 0 | [B01](comparisons.md#b01) [C01](comparisons.md#c01) [C02](comparisons.md#c02) [C03](comparisons.md#c03) [C04](comparisons.md#c04) [DV01](findings.md#dv01) [PHR01](findings.md#phr01) [PST01](findings.md#pst01) [R01](comparisons.md#r01) [R09](comparisons.md#r09) [V01](comparisons.md#v01) [VEC01](findings.md#vec01) [X05](comparisons.md#x05) |
| lucene-disk-hnsw | extension or integration | 0 / 5 | 0 / 110 | 0 | — |
| lucene-engine | extension or integration | 2 / 64 | 2 / 1244 | 0 | [C09](comparisons.md#c09) [S36](findings.md#s36) |
| lucene-expressions | Lucene source | 2 / 6 | 5 / 190 | 0 | [X04](comparisons.md#x04) |
| lucene-facet | Lucene source | 4 / 116 | 9 / 1482 | 0 | [F01](comparisons.md#f01) [FAC01](findings.md#fac01) [S25](findings.md#s25) [S44](comparisons.md#s44) |
| lucene-faiss | extension or integration | 0 / 17 | 0 / 186 | 0 | — |
| lucene-ffi | extension or integration | 2 / 61 | 3 / 929 | 0 | [R03](comparisons.md#r03) [STO01](findings.md#sto01) |
| lucene-grouping | Lucene source | 2 / 8 | 3 / 295 | 0 | [GRP01](findings.md#grp01) |
| lucene-highlighter | Lucene source | 2 / 27 | 3 / 993 | 0 | [HL01](findings.md#hl01) |
| lucene-index | Lucene source | 7 / 154 | 16 / 4734 | 0 | [C05](comparisons.md#c05) [C07](comparisons.md#c07) [IDX01](findings.md#idx01) [IDX02](findings.md#idx02) [PHR01](findings.md#phr01) |
| lucene-ivf | extension or integration | 0 / 14 | 0 / 334 | 0 | — |
| lucene-misc | Lucene source | 1 / 16 | 2 / 325 | 0 | [X02](comparisons.md#x02) |
| lucene-ml | extension or integration | 0 / 24 | 0 / 292 | 0 | — |
| lucene-monitor | Lucene source | 3 / 15 | 10 / 268 | 0 | [MON01](findings.md#mon01) [R04](comparisons.md#r04) [R10](comparisons.md#r10) |
| lucene-mvcc | extension or integration | 0 / 26 | 0 / 349 | 0 | — |
| lucene-painless | extension or integration | 0 / 87 | 0 / 1508 | 0 | — |
| lucene-pattern-text | extension or integration | 0 / 4 | 0 / 43 | 0 | — |
| lucene-queryparser | Lucene source | 3 / 35 | 6 / 845 | 0 | [QP01](findings.md#qp01) [QP02](findings.md#qp02) |
| lucene-replicator | Lucene source | 1 / 12 | 2 / 241 | 0 | [X03](comparisons.md#x03) |
| lucene-sandbox | Lucene source | 1 / 24 | 3 / 457 | 0 | [SBX01](findings.md#sbx01) [X01](comparisons.md#x01) |
| lucene-script-js | extension or integration | 0 / 2 | 0 / 96 | 0 | — |
| lucene-search | Lucene source | 68 / 281 | 190 / 10546 | 0 | [C03](comparisons.md#c03) [C04](comparisons.md#c04) [C06](comparisons.md#c06) [C08](comparisons.md#c08) [C09](comparisons.md#c09) [CACHE01](findings.md#cache01) [DV01](findings.md#dv01) [JOIN01](findings.md#join01) [JOIN02](findings.md#join02) [MEM01](findings.md#mem01) [PHR01](findings.md#phr01) [PST01](findings.md#pst01) [Q01](comparisons.md#q01) [R01](comparisons.md#r01) [R02](comparisons.md#r02) [R03](comparisons.md#r03) [R05](comparisons.md#r05) [R06](comparisons.md#r06) [R07](comparisons.md#r07) [R08](comparisons.md#r08) [S01](comparisons.md#s01) [S02](comparisons.md#s02) [S03](findings.md#s03) [S04](comparisons.md#s04) [S05](comparisons.md#s05) [S06](comparisons.md#s06) [S07](comparisons.md#s07) [S08](findings.md#s08) [S09](comparisons.md#s09) [S10](comparisons.md#s10) [S11](comparisons.md#s11) [S12](comparisons.md#s12) [S13](comparisons.md#s13) [S14](comparisons.md#s14) [S15](findings.md#s15) [S16](comparisons.md#s16) [S17](comparisons.md#s17) [S18](comparisons.md#s18) [S19](comparisons.md#s19) [S20](comparisons.md#s20) [S21](comparisons.md#s21) [S22](findings.md#s22) [S23](comparisons.md#s23) [S24](findings.md#s24) [S25](findings.md#s25) [S26](comparisons.md#s26) [S27](comparisons.md#s27) [S28](findings.md#s28) [S29](findings.md#s29) [S30](comparisons.md#s30) [S31](comparisons.md#s31) [S32](findings.md#s32) [S33](comparisons.md#s33) [S34](findings.md#s34) [S35](comparisons.md#s35) [S36](findings.md#s36) [S37](findings.md#s37) [S38](findings.md#s38) [S39](comparisons.md#s39) [S40](comparisons.md#s40) [S41](comparisons.md#s41) [S42](comparisons.md#s42) [S43](comparisons.md#s43) [S44](comparisons.md#s44) [S45](comparisons.md#s45) [SBX01](findings.md#sbx01) [SORT01](findings.md#sort01) [SPN01](findings.md#spn01) [STO01](findings.md#sto01) [TXT01](findings.md#txt01) [VEC01](findings.md#vec01) [VEC02](findings.md#vec02) |
| lucene-search-integration | harness or fixture | 0 / 1 | 0 / 0 | 0 | — |
| lucene-sparse | extension or integration | 0 / 16 | 0 / 159 | 0 | — |
| lucene-spatial-extras | Lucene source | 1 / 11 | 4 / 358 | 0 | [G02](comparisons.md#g02) |
| lucene-spatial3d | Lucene source | 1 / 47 | 2 / 1084 | 0 | [G01](comparisons.md#g01) |
| lucene-spatial4j | mixed library | 3 / 30 | 4 / 1060 | 0 | [G03](comparisons.md#g03) |
| lucene-sql | extension or integration | 1 / 19 | 0 / 362 | 0 | [STO01](findings.md#sto01) |
| lucene-store | Lucene source | 3 / 50 | 5 / 1553 | 0 | [STO01](findings.md#sto01) [STO02](findings.md#sto02) |
| lucene-store-crypto | extension or integration | 0 / 7 | 0 / 124 | 0 | — |
| lucene-suggest | Lucene source | 2 / 27 | 5 / 694 | 0 | [SUG01](findings.md#sug01) [SUG02](findings.md#sug02) |
| lucene-tensor | extension or integration | 0 / 5 | 0 / 38 | 0 | — |
| lucene-test-framework | harness or fixture | 1 / 164 | 3 / 4780 | 0 | [T03](comparisons.md#t03) |
| lucene-tools | tool | 4 / 29 | 3 / 405 | 0 | [T01](comparisons.md#t01) [T02](comparisons.md#t02) [T04](comparisons.md#t04) |
| lucene-util | Lucene source | 2 / 114 | 2 / 2286 | 0 | [C06](comparisons.md#c06) [SORT01](findings.md#sort01) [VEC01](findings.md#vec01) |
| lucene-vector-quant | extension or integration | 0 / 15 | 0 / 385 | 0 | — |
| lucene-zstd | extension or integration | 0 / 3 | 0 / 46 | 0 | — |

## Next review by Java module

These are open questions. Prior inventory flags are candidates for investigation.

| Module | Next scope |
|---|---|
| analysis/common | Synonym graphs, token position gaps, Hunspell sorting, Thai and collation declarations |
| analysis/icu | Rule data versions, surrogate boundaries, normalization and iterator cloning |
| analysis/kuromoji | User and unknown dictionary precedence, lattice pruning, N-best ties |
| analysis/morfologik | Dictionary encoding, lowercasing tables, tags and offsets |
| analysis/nori | Decompounding, unknown dictionary costs and user dictionary ties |
| analysis/opennlp | Model loading, sentence boundaries at end of stream and attribute fidelity |
| analysis/phonetic | DoubleMetaphone, alternate codes, reset and encoder failures |
| analysis/smartcn | Hash collisions, dictionary compatibility and character offsets |
| analysis/stempel | Trie reduction, malformed tables and supplementary characters |
| backward-codecs | Per-version postings tail and skip layouts, DV and vector compatibility |
| benchmark | Quality query parsing and driver behavior, byTask exclusion scope |
| benchmark-jmh | Harness inventory only, no production parity target |
| classification | Training filters, class priors, missing terms, KNN and confusion matrices |
| codecs | SimpleText postings, memory formats, vector encodings and corruption handling |
| core | IndexWriter flush and rollback, merge concurrency, scoring bounds, caching, reader reopen, IO and all format versions |
| core.tests | Module linkage only, outside production review |
| demo | Indexer defaults and paging after a lower-bound total |
| expressions | Coercion, short circuiting, NaNs, function bindings and vector fallback |
| facet | Taxonomy remap, drill-sideways, ordinal maps, range and association counts |
| grouping | Second-pass collection, block grouping, missing values and distributed merge ties |
| highlighter | WeightMatches, term vectors, offsets, passage boundaries and multi-value fields |
| join | Block-join score propagation, parent bit invariants, global ordinals and deletions |
| luke | Remaining model operations and desktop-only exclusions |
| memory | Reset and reuse, byte pool budgets, numeric points and multi-valued norms |
| misc | Index splitting, merging, term statistics, deletion and IO behavior |
| monitor | Persistence and reopen, decomposition, custom presearchers and concurrent updates |
| queries | Nested span shapes, payloads, intervals, function scoring and MoreLikeThis rewrites |
| queryparser | Flexible node coverage, escaping, wildcard limits, analyzers and precedence |
| replicator | Generation pinning, partial reads, cancellation and recovery |
| sandbox | Other experimental collectors, ranges, vector formats and profiling stages |
| spatial-extras | Dateline boundaries, recursive strategies, mixed leaf cells and distance scoring |
| spatial-test-fixtures | Fixture generation only, no production parity target |
| spatial3d | Pole, antipodal and tangent cases, numerical stability and serialization |
| suggest | Analyzing and fuzzy completion, weights, payloads, contexts and persistence |
| test-framework | Randomized test utilities, mock directories and deliberately omitted runners |

## Reconciliation of prior gap rows

| Earlier ID | Current evidence | Scope |
|---|---|---|
| hnsw.filtered-budget | [R01](comparisons.md#r01) | Partial filtered batches differ. Exact retry can hide it. |
| join.multiple | [R02](comparisons.md#r02) | Lifecycle constraint only. |
| cache.eviction | [R03](comparisons.md#r03) | Budget scope and eviction unit differ. |
| extension.monitor | [R04](comparisons.md#r04) | Debug interpretation only. |
| extension.named | [R05](comparisons.md#r05) | Separate tree wrapper and explicit helper. |
| extension.profile | [R06](comparisons.md#r06) | Timing scopes differ. Both can bypass optimized bulk. |
| function.scale | [R07](comparisons.md#r07) | Eager only with incompatible reader views. |
| cache.lifecycle | [R08](comparisons.md#r08) | Standalone cache caller obligation. |
| search.simpletext | [TXT01](findings.md#txt01) | Cold adapter cost. |
| vectors.simpletext | [R09](comparisons.md#r09) | Direct API checks only. |
| cache.materialized | [CACHE01](findings.md#cache01) | Standalone dense intermediate. |
| monitor.selection | [MON01](findings.md#mon01) [R10](comparisons.md#r10) | Generated forms supported. Slot cost survives mass deletion. |
| vectors.wrappers | [VEC02](findings.md#vec02) | Exitable reader counterexample. Transparent delegation can agree. |
