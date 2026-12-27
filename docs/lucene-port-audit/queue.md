# Work queue

**Continuing review** · [Current coverage](sweep/README.md) · [Additional findings](sweep/findings.md). The counts below preserve the original sweep. Use the SQLite views `sweep_remaining` and `all_findings` for current totals.

[Overview](README.md) · [Full findings](findings.md) · [Findings TSV](findings.tsv)

Use the IDs to reference the original evidence after a fix. Priority indicates review order. A difference can be intentional.

| ID | Priority | Area | Investigate |
|---|---|---|---|
| [S25](findings.md#s25) | P0 | core | Complete scoring can lose a prohibited clause |
| [S36](findings.md#s36) | P0 | core | Distinct function filters can reuse the same result |
| [ANA01](findings.md#ana01) | P1 | core | Analyzer pools can retain remote worker components after close |
| [DV01](findings.md#dv01) | P1 | core | First disk skipper lookup initializes unrelated fields |
| [IDX01](findings.md#idx01) | P1 | core | Sorted merge rescans every input for each live output |
| [PHR01](findings.md#phr01) | P1 | core | Rare-lead exact phrase scoring changes duplicate frequency |
| [S03](findings.md#s03) | P1 | core | Configured timeout bypassed by sorted entry points |
| [S29](findings.md#s29) | P1 | core | Counting materializes expanded term lists |
| [S32](findings.md#s32) | P1 | core | Live mask defeats sparse pair counting |
| [S34](findings.md#s34) | P1 | core | Range count can discard a cheap doc-values alternative |
| [S37](findings.md#s37) | P1 | core | Uncacheable wide keys can outlive requests |
| [S38](findings.md#s38) | P1 | core | Oversized result can be built then rejected repeatedly |
| [SBX01](findings.md#sbx01) | P1 | sandbox | Point multi-range queries retain duplicates until sorting |
| [SPN01](findings.md#spn01) | P1 | queries | Unordered compact span pairs advance a different clause on a tie |
| [STO01](findings.md#sto01) | P1 | core | Direct Arrow table open can read whole index files |
| [SUG01](findings.md#sug01) | P1 | suggest | Dictionary delimiter and error timing differ |
| [SUG02](findings.md#sug02) | P1 | suggest | Completion lookup construction requires in-memory sorts |
| [VEC01](findings.md#vec01) | P1 | core | Ordinary HNSW graph walks reserve dense visited bits |
| [VEC02](findings.md#vec02) | P1 | core | An exitable vector reader can switch graph search to an ordinal scan |
| [CACHE01](findings.md#cache01) | P2 | core | Standalone term cache builds dense bits even for sparse inputs |
| [CLS01](findings.md#cls01) | P2 | classification | Cached word counts reserve space for all classes |
| [FAC01](findings.md#fac01) | P2 | facet | Sparse taxonomy counts sort all touched ordinals at finish |
| [GRP01](findings.md#grp01) | P2 | grouping | A short first pass can intern an entire group dictionary |
| [HL01](findings.md#hl01) | P2 | highlighter | Interleaved span streams can cause quadratic offset shifts |
| [IDX02](findings.md#idx02) | P2 | core | Common prefixes can defeat inversion sort keys |
| [JOIN01](findings.md#join01) | P2 | join | Unscored joins pay per ordinal even on sparse hits |
| [JOIN02](findings.md#join02) | P2 | join | Scored join batch threshold can be exceeded by one document |
| [MEM01](findings.md#mem01) | P2 | memory | A positions request copies all occurrences in the document |
| [MON01](findings.md#mon01) | P2 | monitor | Delete-only workloads leave sparse slots and old postings |
| [PST01](findings.md#pst01) | P2 | core | Full postings blocks decode requested frequencies before use |
| [QP01](findings.md#qp01) | P2 | queryparser | Simple parser intentionally limits balanced nesting |
| [QP02](findings.md#qp02) | P2 | queryparser | Classic parser clones the first subtree at each group |
| [S08](findings.md#s08) | P2 | core | Reader-wide statistics can precede no-score elimination |
| [S15](findings.md#s15) | P2 | core | Unscored bulk OR scans every cursor per window |
| [S22](findings.md#s22) | P2 | core | Generic nested OR lacks Java's outer lead-cost split |
| [S24](findings.md#s24) | P2 | core | Sparse exclusion fallback rebuilds positive children |
| [S28](findings.md#s28) | P2 | core | Term-set setup reserves for every input |
| [SORT01](findings.md#sort01) | P2 | core | Competitive missing values can cause repeated full bitmap copies |
| [STO02](findings.md#sto02) | P2 | core | Unsized in-memory files copy their body at publication |
| [TXT01](findings.md#txt01) | P2 | codecs | SimpleText search can expand every vector field on first use |

## Open details

See [module-specific questions](modules.md), [method queue](coverage.tsv) and unconfirmed inventory flags (local inventory). The latter retain upstream labels and earlier historical rationales.
