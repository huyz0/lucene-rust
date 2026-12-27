# Lucene port investigation

[Current scan and review status](sweep/status.md) · [Scan ledger](sweep/scan-status.tsv) · [Finding decisions](sweep/claim-status.tsv) · [Pending observations](sweep/provisional.md)

This text checkpoint compares Java 10.6.1 with Rust daf328d9e and captured local changes. Paths and line numbers refer to that snapshot. The database, raw patches, tooling and full parser output stay local. Historical baseline counts below are separate from the continuing sweep.

## Lucene 10.6.1 → lucene-rust · static port audit

**Continuing review** · [Current coverage](sweep/README.md) · [Additional findings](sweep/findings.md). The counts below preserve the original sweep. Use the SQLite views `sweep_remaining` and `all_findings` for current totals.

[Prioritized queue](queue.md) · [40 findings](findings.md) · [79 other comparisons](comparisons.md) · [Coverage by module](modules.md) · [History](history.md) · [How to resume](inventory.md)

**Start with two ways to return the wrong documents.** Then check score multiplicity, timeout handling and the cost of building intermediate results. Every Java source module has a recorded review or a harness disposition. Search execution received the deepest review. This is a bounded first pass across the modules. It leaves most individual methods open.

The port preserves sophisticated Lucene algorithms in the paths examined, including block skips, intersection by cost, WAND, BKD pruning and BM25 arithmetic. Rust also adds specialized execution paths. The most consequential failures found here occur when those paths bypass a shared exclusion step or use a cache key that loses query identity. Code reading does not establish an overall speed or memory advantage.

## First fixes to investigate

| Priority | Reproducible input for later verification | Static prediction and boundary |
|---|---|---|
| [S25](findings.md#s25) · membership | Three live docs. Require A on all, prohibit B on doc 1, use a batchable always-true function filter and Complete scoring. | Java retains 0 and 2. Rust can also collect 1 because the positive scorer returns before exclusions are attached. Check top hits plus facets. A different score mode can hide this. |
| [S36](findings.md#s36) · membership | One eligible 20000-doc segment, 100 A hits. Warm a filter accepting constant 1, then change only the predicate to reject it. | After admission the eligible cache can return the same 100 hits instead of zero. Reverse order can suppress valid hits. The engine Painless source opts out. |
| [PHR01](findings.md#phr01) · scores | Index a twice at position 0 followed by b at 1, with b rarer across documents. Search for the exact phrase a b. | Java counts two occurrences. Rust can count one when b is the position lead. The document still matches. |
| [SPN01](findings.md#spn01) · scores | Unordered near with A at 2 and 3, B at 1 and 2, zero slop. | The compact pair can add a third span on a tie. The separate SpanNode pair already preserves the Java behavior in this case. |
| [S03](findings.md#s03) · availability | Set an expired search timeout, then switch to a sorted search entry. | The ordinary timeout wrapper can be bypassed. Unfinished work can occupy shared workers. |
| [SUG01](findings.md#sug01) · input | A file dictionary with regex delimiter `[,]` and row `apple,7`. | Java loads apple at weight 7. Rust can keep the entire row at weight 1. Ordinary tab-separated data avoids this example. |

Handle S25 and S36 together. Disabling cache admission for opaque function predicates can expose the uncached two-phase route in S25. Correct exclusion composition before relying on disabling the cache as a mitigation. Check both warm and cold execution. Keep the Java document set and score order as separate acceptance criteria.

## Where performance and memory can reverse at scale

The quantities below count work or component payloads from the source. They are illustrative arithmetic. No query, test or benchmark ran.

| Change one workload dimension | Effect to investigate | What could still favor Rust |
|---|---|---|
| Add a single unrelated deletion | [S32](findings.md#s32) can turn a ten-document lead into 24,415 windows on 100M docs. [S34](findings.md#s34) can also lose a cheap DocValues probe on count. | Dense intersections and unions can amortize bit operations. Keep operation-specific planning. |
| Increase vocabulary at fixed matching document count | [S29](findings.md#s29) can collect every expanded term before deciding. [S28](findings.md#s28) reserves by input size even for absent terms. | The ordinary blended scorer can stream on eligible inputs. A repair should preserve [S27](comparisons.md#s27). |
| Increase simultaneous graph searches | [VEC01](findings.md#vec01) reserves 11.92 MiB of visited bits per 100M ordinals. At 32 simultaneous walks that is about 381 MiB before touched-word logs. | Dense access can be faster when visits spread widely. Reserved bytes and resident pages differ. |
| Add fields or open new readers | [DV01](findings.md#dv01) can decode unrelated field skippers on first touch. [STO01](findings.md#sto01) can read an entire compound file on direct Arrow open. | Shared backing or repeated use may amortize setup. Reader churn and concurrent first use determine peak pressure. |
| Increase sorted merge fan-in | [IDX01](findings.md#idx01) can examine 10 billion source slots for 100M live documents and 100 sources. | Small ordinary merges may favor a simple loop. The normal merge policy does not cap every force merge. |
| Increase values per matching document | [SBX01](findings.md#sbx01) retains point occurrence IDs before deduplication. [JOIN02](findings.md#join02) checks its batch size after appending one document. | Vectors are efficient for sparse single-valued input. Stable contribution order matters for scored joins. |
| Increase distinct terms or labels | [SUG02](findings.md#sug02) uses two in-memory sorter representations. [CLS01](findings.md#cls01) stores all classes for each warmed eligible word. | Small dictionaries can avoid temporary files. Dense label distributions can favor contiguous arrays. |
| Increase worker lifetime | [ANA01](findings.md#ana01) and [S37](findings.md#s37) can retain worker-local data after a request or cross-thread close. | Reuse reduces synchronization, hashing and allocation for stable workloads. |
| Mix cold and hot tenants | [S38](findings.md#s38) can build an oversized set before rejecting it. [SORT01](findings.md#sort01) can copy full masks during competitive updates. | Shared caches and skipping can reduce repeated work. Retention budgets alone cannot bound simultaneous temporary allocations. |

## Algorithms worth preserving

- [S10](comparisons.md#s10), [S12](comparisons.md#s12), [S14](comparisons.md#s14) and [S21](comparisons.md#s21) retain cost-sensitive verification, lead-based intersection, block bounds and competitive disjunctions. The count and generic fallback routes need their own checks.
- [C01](comparisons.md#c01), [C02](comparisons.md#c02) and [C03](comparisons.md#c03) show real block skipping, trie navigation and cell pruning. [PST01](findings.md#pst01) still matters after a block has been selected.
- [C08](comparisons.md#c08) aligns the ordinary BM25 calculation. Equal arithmetic cannot compensate for different frequencies supplied by phrase and span matchers.
- [A02](comparisons.md#a02), [A08](comparisons.md#a08), [G03](comparisons.md#g03) and [C06](comparisons.md#c06) show targeted reductions in repeated scans, copying or per-word work. The benefit depends on language rules, selectivity and CPU capabilities.
- [C05](comparisons.md#c05) preserves the main tiered merge score and guard against repeated rewrites. [IDX01](findings.md#idx01) concerns the subsequent merge implementation.

## Coverage and confidence

| Scope | Files inventoried | Files with citations | Method declarations | Declarations overlapping citations | No citation overlap |
|---|---:|---:|---:|---:|---:|
| Java · 35 units | 4,105 | 130 | 43,177 | 221 | 42,956 |
| Rust · 48 crates | 2,183 | 144 | 53,013 | 330 | 52,683 |
| Total | 6,288 | 274 | 96,190 | 551 | **95,639** |

A citation in a method marks a decision or call site. It never certifies a whole method. Counts include test code in the source roots, module descriptors and extension crates. The inventory separately identifies test paths, tooling and harnesses. Whole-body parity, runtime behavior, allocator residency and measured throughput remain open.

All 45 earlier search decisions were rechecked. The current set carries 13 as findings and 32 as scoped comparisons. The [13 separate repository gap rows](prior-gaps.tsv) were also reconsidered. These sets overlap in subject and should not be added to the totals. In particular, both profilers can substitute generic bulk scoring, and ordinary scaling functions now defer extrema scans on eligible readers.

The 40 findings comprise **2 P0, 17 P1 and 21 P2**. P0 denotes a reachable wrong-document trace. P1 covers score or input semantics, deadline failures and potentially large resource costs. P2 covers more conditional costs, compatibility limits and lower-priority exposure. A deliberate tradeoff can deserve investigation without requiring a code change.

Each finding received independent sub-agent review before inclusion. Eighteen received two reviewer passes, including both P0s. Three reviewers worked from the same source and history, so shared assumptions remain possible. The [evidence table](evidence.tsv) has 752 line references. [History links](history-links.tsv) connect the comparisons to 141 distinct Rust revisions and local changes. The source records, alternative explanations, limits and follow-up cases are saved for each finding.

**Pinned state** · Java `e9bf7d4ff571ccd9271c8c7d24943418f5c2ad52` at releases/lucene/10.6.1 and Rust `daf328d9e87789d3238203de7bbe9e1e06909001` plus 25 local source changes (local inventory). No product files were changed. The earlier audit and repository ledgers are preserved.
