# Compatibility closeout

Baseline `f9296f058`. Compare with Lucene 10.6.1 and the accelerated
plugin with stock OpenSearch 3.9.0. Keep the baseline fixed through review.

| Order | Task | Acceptance evidence |
|---|---|---|
| P0.1 | Open sparse doc-values overlays | Java numeric, binary and sorted numeric values agree after repeated updates, including missing values and compound files. Reject malformed metadata. Verify Rust update, merge and reopen in Java. |
| P0.2 | Late mapping changes | Compare creation, mapping update, single write, bulk, refresh, search and restart with stock for term vectors, completion and supported vector mappings. Preserve existing documents. |
| P1.1 | Ranking and engine lifecycle | Compare scores, hit order, deletion statistics and recovery after updates, refresh, flush, merge and restart. Separate differences in segment layout from scoring defects. |
| P1.2 | Deletes | Differential tests for point, doc-values, phrase and wildcard predicates, including documents added after a delete. |
| P1.3 | Query syntax | Test fractional fuzziness, escapes, ranges, leading wildcards and per-field analyzers against Java, including syntax errors. |
| P2.1 | Remaining reader and search behavior | Check reader retries, metadata, vector reads, cache invalidation, matches, highlighting and analysis against pinned fixtures. |
| P2.2 | Class inventory | Resolve both deferred classes and both partial managers. Require jar membership and milestone closure for all 32 modules. Exercise the gate with a failing deferred row. |
| P2.3 | Plugin coverage | Revisit four sort skips, verify fallback results and inspect the global-ordinals stats exception against stock. |
| Final | Baseline reconciliation | Account for the 65 partial rows and documented fallbacks at the baseline. Record the test or intentional limit for each. Run the interop and stock comparison suites once on the integrated revision. |

For each change run focused tests and selected gates, open a PR, review
the diff and checks, repair findings, then squash-merge after checks pass.
Record the revision and results. A passing fallback requires equivalent
results and errors. A skipped check is never a pass. Retry an unchanged
failure at most twice, record the blocker and continue independent work.
No version upgrades, indefinite fuzz campaigns or new feature milestones.
