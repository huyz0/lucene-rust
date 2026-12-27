# Bounded review plan

[Current review](README.md) · [Full partition](work.tsv) · [Unit counts](progress.tsv) · [Validation](validation.txt)

## Independent review at the end of the sweep

[Provisional observations](provisional.md) · 206 recorded separately from confirmed findings. Starting at W0276, save observations as they arise. Continue coverage without per-finding or batch review. After all original declarations have been covered, assign independent subagents to challenge each pending observation against source and history. Record reviewer, decision and rationale, merge duplicates and promote only confirmed claims. Preserve prior confirmations.

Each W identifier partitions the original open declarations once. A work item covers one source unit and at most 80 declarations or about 2,000 source lines, with a single long declaration kept intact. Counts include nested declarations. Source ranges can overlap. These limits organize reading and grant no review credit. Read related Java and Rust items together when following a call across modules.

| Area | Items | Reviewed | Open |
|---|---:|---:|---:|
| 01 Search · execution | 21 | 1,614 | 0 |
| 02 Search · entry points and collection | 14 | 1,074 | 0 |
| 03 Search · Java core | 42 | 3,328 | 0 |
| 04 Search · query semantics | 38 | 2,991 | 0 |
| 05 Search · other | 60 | 4,677 | 0 |
| 06 Search · related Java | 32 | 2,532 | 0 |
| 07 Core index, codecs, store and utilities | 382 | 7,035 | 22,342 |
| 08 Analysis | 150 | 0 | 10,605 |
| 09 Other Java modules | 253 | 63 | 19,050 |
| 10 Other Rust crates | 278 | 0 | 20,328 |

## Next open items

| Work | Unit | Open | First open source |
|---|---|---:|---|
| W0296 | crates/lucene-codecs | 52 | M57338 · vectors.rs L2308 (`crates/lucene-codecs/src/vectors.rs#L2308`) |
| W0298 | crates/lucene-index | 58 | M62901 · buffered_updates.rs L707 (`crates/lucene-index/src/buffered_updates.rs#L707`) |
| W0299 | crates/lucene-index | 55 | M62960 · tests.rs L1025 (`crates/lucene-index/src/check_index/tests.rs#L1025`) |
| W0300 | crates/lucene-index | 34 | M63015 · tests.rs L3391 (`crates/lucene-index/src/check_index/tests.rs#L3391`) |
| W0301 | crates/lucene-index | 35 | M63049 · tests.rs L5602 (`crates/lucene-index/src/check_index/tests.rs#L5602`) |
| W0302 | crates/lucene-index | 67 | M63084 · tests.rs L7995 (`crates/lucene-index/src/check_index/tests.rs#L7995`) |
| W0303 | crates/lucene-index | 30 | M63151 · check_index.rs L1971 (`crates/lucene-index/src/check_index.rs#L1971`) |
| W0304 | crates/lucene-index | 71 | M63181 · check_index.rs L4267 (`crates/lucene-index/src/check_index.rs#L4267`) |
| W0305 | crates/lucene-index | 80 | M63252 · fields_tests.rs L167 (`crates/lucene-index/src/concurrent_writer/fields_tests.rs#L167`) |
| W0306 | crates/lucene-index | 61 | M63332 · doc_values.rs L770 (`crates/lucene-index/src/concurrent_writer/live/doc_values.rs#L770`) |
| W0307 | crates/lucene-index | 80 | M63393 · tests.rs L2010 (`crates/lucene-index/src/concurrent_writer/live/tests.rs#L2010`) |
| W0308 | crates/lucene-index | 80 | M63473 · live.rs L656 (`crates/lucene-index/src/concurrent_writer/live.rs#L656`) |

## Resume from the local inventory

Use the exact membership column in the partition. First and last keys are labels, and intervening declarations can belong to another area. The SQLite assignment table maps every original key to its work item. The pending view removes already reviewed keys. For the next slice use

```sql
SELECT work_id, key, path, line, end, symbol
FROM sweep_pending_batches
WHERE work_id = (SELECT min(work_id) FROM sweep_pending_batches)
ORDER BY key;
```

Each completed declaration needs its original key and source span, a matching digest, and a comparison group with source paths, revision context, behavior and limits. Read the pinned body and any relevant callers, alternatives and Java contracts. Explain whether the code preserves the algorithm, specializes it, or has no direct counterpart. Read test files as evidence of intent only.

Keep candidates outside the published findings until an independent reviewer has checked reachability, counterexamples and limiting conditions. Record the strongest supported claim, the surrounding history, the static cost or example and a follow-up. Use the existing finding IDs across checkpoints. Validate the union of reviewed and pending keys, source spans, SQLite integrity and links after additions. The original queue and baseline validation stay fixed.

The TSV files in this directory are the portable continuation record. The groups table holds review notes and reader labels. Join methods by group_id. The findings table includes the reviewer names and challenges. Evidence links to source lines and may cite other declarations without closing them. The history table maps short revisions to full commits. The original source manifest and captured patch remain under the parent inventory.
