# Java constant scoring and refresh generations

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="jconstant-iterator-supplier"></a>
## Iterator supplier

The all-doc supplier delegates to the iterator factory. The wrapper exposes iterator cost and ignores lead cost for an existing iterator. Java stores score, mode and width. Rust doc-value routes pass cost and mode to a shared bulk policy and specialize all docs.

Other implementations can defer iterator construction. This covers the document route.

**Compared paths** · ConstantScoreScorerSupplier.java:31–64 and document/doc_values_queries.rs:230,269,607, document/dense_bulk.rs:55

**Commits** · `df6ad5a8a`, `f43920cdd`

- ConstantScoreScorerSupplier.java L31 (`java/core/src/java/org/apache/lucene/search/ConstantScoreScorerSupplier.java#L31`) · M19554, M19555, M19556, M19557, M19558, M19559

<a id="jconstant-bulk-selection"></a>
## Bulk selection

Java unwraps two-phase approximations. Dense bulk needs at least 2,048 documents and cost at least maxDoc/32. Sparse cases separate unscored confirmation from scored default collection. Rust mirrors the threshold and schedules live filtering and score checks by mode.

Equal thresholds alone do not prove equal candidate evaluation costs.

**Compared paths** · ConstantScoreScorerSupplier.java:66–107 and document/dense_bulk.rs:16–65, exec/build.rs:260

**Commits** · `df6ad5a8a`, `f43920cdd`

- ConstantScoreScorerSupplier.java L66 (`java/core/src/java/org/apache/lucene/search/ConstantScoreScorerSupplier.java#L66`) · M19560, M19561

<a id="jconstant-constant-explanation"></a>
## Constant explanation

Java retains the constant, checks scorer presence, exact advance and two-phase confirmation. Rust’s wrapper checks inner membership and substitutes its own score and description, omitting a unit exponent.

The inner resolver determines matching coverage. Explanations can require fresh work even for constant scores.

**Compared paths** · ConstantScoreWeight.java:33–63 and explain.rs:1753–1792

**Commits** · `7a12cb212`, `af844b272`, `eb76a889c`

- ConstantScoreWeight.java L33 (`java/core/src/java/org/apache/lucene/search/ConstantScoreWeight.java#L33`) · M19562, M19563, M19564

<a id="jconstant-generation-publication"></a>
## Generation publication

Both validate staleness bounds, install a listener, sample the completed generation before refresh and publish that sample after refresh regardless of didRefresh. Rust starts the worker immediately, takes a callback and guards reads and updates by mutex.

The callback must report completed operations. A mutex read differs from Java’s volatile getter under contention.

**Compared paths** · ControlledRealTimeReopenThread.java:59–94,240 and reference_manager.rs:681–774,804

**Commits** · `387fac0d5`

- ControlledRealTimeReopenThread.java L59 (`java/core/src/java/org/apache/lucene/search/ControlledRealTimeReopenThread.java#L59`) · M19565, M19566, M19567, M19572

<a id="jconstant-generation-wait"></a>
## Generation wait

Both track the largest target, signal the worker and recheck after wakeups with monotonic elapsed time. Rust uses None for unbounded waits. The worker uses minimum delay with waiters and maximum otherwise, based on refresh starts.

Refresh can outlast the requested delay. A timed-out target can still affect scheduling.

**Compared paths** · ControlledRealTimeReopenThread.java:130–237 and reference_manager.rs:774–802,841–869

**Commits** · `387fac0d5`

- ControlledRealTimeReopenThread.java L130 (`java/core/src/java/org/apache/lucene/search/ControlledRealTimeReopenThread.java#L130`) · M19569, M19570, M19571

<a id="jconstant-worker-close"></a>
## Worker close

Both set finish, wake the worker, join, release generation waiters with maximum generation and notify all. Rust unlocks before joining, takes the handle once, reports failure and closes on Drop.

Join waits on an in-flight refresh. The sentinel does not prove visibility of unrefreshed data.

**Compared paths** · ControlledRealTimeReopenThread.java:97–120 and reference_manager.rs:810–838

**Commits** · `387fac0d5`

- ControlledRealTimeReopenThread.java L97 (`java/core/src/java/org/apache/lucene/search/ControlledRealTimeReopenThread.java#L97`) · M19568

