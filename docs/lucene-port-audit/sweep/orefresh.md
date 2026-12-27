# Refresh and lifetime managers

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="orefresh-reference_handles"></a>
## Reference handles

Acquisition takes a read guard, clones the current Arc or reports a closed manager. Release drops one owner and is_closed checks the option. Java retries incrementing a volatile current reference.

Acquired handles keep their object alive after replacement or close.

**Compared paths** · reference_manager.rs:98–121 vs ReferenceManager.java:41–51,91–116,262–265

**Commits** · `387fac0d5`

- reference_manager.rs L109 (`crates/lucene-search/src/reference_manager.rs#L109`) · M80710, M80711, M80712

<a id="orefresh-reference_publish_close"></a>
## Reference publish close

An exclusive guard protects replacement and rejects an empty current slot. Close checks state first, clears the slot and then invokes the close hook. Java synchronizes the entire close and releases the previous reference after publication.

Last-owner destruction can run user callbacks. Sequential and overlapping closes have different synchronization boundaries.

**Compared paths** · reference_manager.rs:124–132,204–212 vs ReferenceManager.java:53–58,134–142

**Commits** · `387fac0d5`

- reference_manager.rs L124 (`crates/lucene-search/src/reference_manager.rs#L124`) · M80713, M80718

<a id="orefresh-reference_listeners"></a>
## Reference listeners

Each notification phase snapshots listener Arc handles. Registration appends and removal retains pointer-distinct entries. Java uses a copy-on-write list and removes one entry.

Snapshot work and storage are linear in listener count. Duplicate registrations affect removal semantics.

**Compared paths** · reference_manager.rs:134–139,215–228 vs ReferenceManager.java:45,267–293

**Commits** · `387fac0d5`

- reference_manager.rs L134 (`crates/lucene-search/src/reference_manager.rs#L134`) · M80714, M80719, M80720

<a id="orefresh-reference_refresh_phases"></a>
## Reference refresh phases

Acquires the current object, calls before listeners, captures refresh and swap results, drops the old handle, calls after listeners with the publish flag and invokes the success hook. Checks same-object refresh via Arc identity.

The before phase precedes result capture in Rust. Java finally also covers the before callbacks.

**Compared paths** · reference_manager.rs:142–166 vs ReferenceManager.java:154–188

**Commits** · `387fac0d5`

- reference_manager.rs L142 (`crates/lucene-search/src/reference_manager.rs#L142`) · M80715

<a id="orefresh-reference_refresh_lock"></a>
## Reference refresh lock

Both entry points check open state. Try-lock reports false while busy and recovers a poisoned guard. Blocking refresh waits and holds the mutex through refresh.

Rust uses an ordinary mutex. Java uses a reentrant lock. True denotes an attempted check even with no replacement.

**Compared paths** · reference_manager.rs:173–202 vs ReferenceManager.java:206–220,234–244

**Commits** · `387fac0d5`

- reference_manager.rs L173 (`crates/lucene-search/src/reference_manager.rs#L173`) · M80716, M80717

<a id="orefresh-searcher_factory"></a>
## Searcher factory

The factory receives an owned reader and optional previous searcher, and exposes the resulting reader by reference. The default uses the reader itself. Java wraps it in IndexSearcher and compares reader identity.

The contract requires custom implementations to expose exactly the supplied reader.

**Compared paths** · reference_manager.rs:238–267 vs SearcherFactory.java:50–63 and SearcherManager.java:248–269

**Commits** · `387fac0d5`

- reference_manager.rs L242 (`crates/lucene-search/src/reference_manager.rs#L242`) · M80721, M80722, M80723, M80724

<a id="orefresh-searcher_commit_choice"></a>
## Searcher commit choice

Default supplies no specific commit and lets the refresher choose the latest. A Rust override supplies parsed segment metadata and can report errors.

The Java supplier returns an IndexCommit. This Rust interface is used on the directory refresh path.

**Compared paths** · reference_manager.rs:270–283 vs RefreshCommitSupplier.java:28–38

**Commits** · `387fac0d5`

- reference_manager.rs L274 (`crates/lucene-search/src/reference_manager.rs#L274`) · M80725

<a id="orefresh-searcher_retry"></a>
## Searcher retry

Lists the directory and retries a failing opener while generation advances, remembering the first opener error. Java compares consecutive sorted listings before selecting a commit.

Listing errors propagate separately. The Rust opener also performs its own directory listing.

**Compared paths** · reference_manager.rs:285–311 vs SegmentInfos.java:823–908

**Commits** · `5ff617e89`

- reference_manager.rs L289 (`crates/lucene-search/src/reference_manager.rs#L289`) · M80726

<a id="orefresh-searcher_commit_refresh"></a>
## Searcher commit refresh

Compares the supplied generation with the active one or runs latest-directory reopen with retry. Only a changed reader invokes the factory with the previous searcher.

The source is the directory supplied at construction. Java reader provenance influences reopen.

**Compared paths** · reference_manager.rs:321–336 vs SearcherManager.java:194–206 and StandardDirectoryReader.java:408–417

**Commits** · `387fac0d5`, `5ff617e89`

- reference_manager.rs L321 (`crates/lucene-search/src/reference_manager.rs#L321`) · M80727

<a id="orefresh-searcher_writer_refresh"></a>
## Searcher writer refresh

Requests an NRT reopen from the retained writer and delete flags, invoking the factory only for a changed snapshot. Java similarly reuses its associated writer.

The reader and writer must describe the same index. Commit selection has a different path.

**Compared paths** · reference_manager.rs:350–360 vs SearcherManager.java:194–206 and StandardDirectoryReader.java:457–475

**Commits** · `52e9f1d6a`

- reference_manager.rs L350 (`crates/lucene-search/src/reference_manager.rs#L350`) · M80728

<a id="orefresh-searcher_directory_construction"></a>
## Searcher directory construction

The convenience constructor uses the default factory and latest committed reader. From-reader construction initializes the first searcher without a predecessor and retains a directory, supplier and shared factory for refresh.

Reader origin alone does not select the Rust writer path.

**Compared paths** · reference_manager.rs:381–383,394–418 vs SearcherManager.java:141–186

**Commits** · `387fac0d5`, `5ff617e89`, `52e9f1d6a`

- reference_manager.rs L381 (`crates/lucene-search/src/reference_manager.rs#L381`) · M80729, M80731, M80732

<a id="orefresh-searcher_writer_construction"></a>
## Searcher writer construction

Opens a writer snapshot, constructs the first searcher, and retains the same writer and flags in the refresher. Defaults apply deletions without requesting separate writes.

Rust supplies the source explicitly and uses the writer path for freshness checks.

**Compared paths** · reference_manager.rs:387–389,425–446 vs SearcherManager.java:66–68,87–131

**Commits** · `52e9f1d6a`

- reference_manager.rs L387 (`crates/lucene-search/src/reference_manager.rs#L387`) · M80730, M80733

<a id="orefresh-searcher_management"></a>
## Searcher management

Exposes the generic manager by borrowed reference or cloned Arc. Acquire, release, both refresh forms and close forward unchanged to its shared state.

These methods add no independent locking or refresh logic.

**Compared paths** · reference_manager.rs:449–482 vs SearcherManager.java:53,188–216 and ReferenceManager.java:91–116,134–142,206–244,262–265

**Commits** · `387fac0d5`

- reference_manager.rs L449 (`crates/lucene-search/src/reference_manager.rs#L449`) · M80734, M80735, M80736, M80737, M80738, M80739, M80740

<a id="orefresh-searcher_freshness"></a>
## Searcher freshness

Acquires the searcher and reads generation from its reader. Currentness compares latest committed generation for a directory or queries the retained writer for NRT. Java delegates to reader version or writer state.

Directory generation, reader version and writer sequence are distinct counters.

**Compared paths** · reference_manager.rs:485–504 vs SearcherManager.java:219–242 and StandardDirectoryReader.java:530–544

**Commits** · `387fac0d5`, `52e9f1d6a`

- reference_manager.rs L485 (`crates/lucene-search/src/reference_manager.rs#L485`) · M80741, M80742

<a id="orefresh-lifetime_version"></a>
## Lifetime version

Uses the reader metadata version as the lookup key. Generic Rust searchers can supply an equivalent key through Versioned.

Assumes a shared version namespace.

**Compared paths** · reference_manager.rs:511–521 vs SearcherLifetimeManager.java:92–104 and StandardDirectoryReader.java:515–518

**Commits** · `387fac0d5`

- reference_manager.rs L514 (`crates/lucene-search/src/reference_manager.rs#L514`) · M80743, M80744

<a id="orefresh-lifetime_pruner"></a>
## Lifetime pruner

PruneByAge rejects negative thresholds and removes entries whose age strictly exceeds the threshold. Zero is accepted on both sides.

Rust custom pruners receive only age. Java additionally passes the searcher.

**Compared paths** · reference_manager.rs:530–559 vs SearcherLifetimeManager.java:197–225

**Commits** · `387fac0d5`

- reference_manager.rs L534 (`crates/lucene-search/src/reference_manager.rs#L534`) · M80745, M80746, M80747

<a id="orefresh-lifetime_state"></a>
## Lifetime state

Initializes an empty locked map and atomic open state, reads size under lock and marks closed before clearing retained handles. Java removes tracked entries before releasing them.

An open-state check is separate from map access. Java also checks for concurrent insertions at close.

**Compared paths** · reference_manager.rs:564–590,660–674 vs SearcherLifetimeManager.java:118–129,274–292

**Commits** · `387fac0d5`

- reference_manager.rs L570 (`crates/lucene-search/src/reference_manager.rs#L570`) · M80748, M80749, M80750, M80756, M80757, M80758

<a id="orefresh-lifetime_record"></a>
## Lifetime record

Keys by version and verifies pointer identity on reuse. A new mapping stores a cloned handle, timestamp and version. Java uses concurrent put-if-absent and releases a redundant tracker.

Expected constant map work per record. Repeated records of one object retain its first timestamp.

**Compared paths** · reference_manager.rs:597–620 vs SearcherLifetimeManager.java:141–165

**Commits** · `387fac0d5`

- reference_manager.rs L597 (`crates/lucene-search/src/reference_manager.rs#L597`) · M80751

<a id="orefresh-lifetime_handles"></a>
## Lifetime handles

Acquires by version after checking open state, returning an optional cloned Arc and dropping it on release. Java attempts a reader reference increment for a mapped tracker.

A pruned version is absent. Rust map access shares the pruning mutex.

**Compared paths** · reference_manager.rs:626–636 vs SearcherLifetimeManager.java:177–194

**Commits** · `387fac0d5`

- reference_manager.rs L626 (`crates/lucene-search/src/reference_manager.rs#L626`) · M80752, M80753

<a id="orefresh-lifetime_prune"></a>
## Lifetime prune

Snapshots times and versions, sorts newest first, assigns age zero to newest and otherwise uses elapsed time since the next newer record. Calls the pruner and removes selected entries. Sorting requires O(V log V) worst-case work and O(V) temporary records.

Rust holds the map mutex through callbacks. Java serializes prune while using a concurrent map.

**Compared paths** · reference_manager.rs:640–658 vs SearcherLifetimeManager.java:234–265

**Commits** · `387fac0d5`

- reference_manager.rs L640 (`crates/lucene-search/src/reference_manager.rs#L640`) · M80754, M80755

<a id="orefresh-reopen_generation_listener"></a>
## Reopen generation listener

Samples a supplied sequence at refresh start, then advances the visible sequence and wakes waiters after the attempt without inspecting the change flag. Java samples a writer sequence directly.

Generation accuracy depends on the caller-supplied function and refresh lifecycle.

**Compared paths** · reference_manager.rs:702–712 vs ControlledRealTimeReopenThread.java:79–95

**Commits** · `387fac0d5`

- reference_manager.rs L702 (`crates/lucene-search/src/reference_manager.rs#L702`) · M80759, M80760

<a id="orefresh-reopen_thread_start"></a>
## Reopen thread start

Checks maximum staleness against minimum, initializes generation counters, registers the listener and spawns the worker with shared handles. Java configures a Thread on construction.

Rust starts the worker immediately and reports thread creation errors.

**Compared paths** · reference_manager.rs:731–766 vs ControlledRealTimeReopenThread.java:59–77

**Commits** · `387fac0d5`

- reference_manager.rs L731 (`crates/lucene-search/src/reference_manager.rs#L731`) · M80761

<a id="orefresh-reopen_generation_wait"></a>
## Reopen generation wait

Raises the waiting target monotonically and signals the worker. Rechecks search generation in a loop with unlimited wait or a decreasing timeout. The getter reads generation under the same lock.

A timeout returns false. This check observes the last published generation only.

**Compared paths** · reference_manager.rs:771–807 vs ControlledRealTimeReopenThread.java:130–183,240–242

**Commits** · `387fac0d5`

- reference_manager.rs L771 (`crates/lucene-search/src/reference_manager.rs#L771`) · M80762, M80763

<a id="orefresh-reopen_thread_close"></a>
## Reopen thread close

Sets the stop flag, wakes the worker, takes and joins its handle, publishes the maximum generation and wakes waiters. Rust Drop calls close and discards the result.

Explicit close can report worker errors. Closing the worker is separate from closing its manager.

**Compared paths** · reference_manager.rs:813–836 vs ControlledRealTimeReopenThread.java:98–120

**Commits** · `387fac0d5`

- reference_manager.rs L813 (`crates/lucene-search/src/reference_manager.rs#L813`) · M80764, M80765

<a id="orefresh-reopen_thread_loop"></a>
## Reopen thread loop

Uses the previous start instant and the presence of a higher waiting generation to choose the short or long interval. Rechecks after wakeups and refreshes outside the generation guard.

Worker exits on a stop signal or propagated refresh failure. Scheduling is measured between starts.

**Compared paths** · reference_manager.rs:840–871 vs ControlledRealTimeReopenThread.java:186–237

**Commits** · `387fac0d5`

- reference_manager.rs L840 (`crates/lucene-search/src/reference_manager.rs#L840`) · M80766

<a id="orefresh-live_values_rotation"></a>
## Live values rotation

Moves current writes into the old map under a mutex and installs a fresh map. After refresh the old map is replaced regardless of the change flag. Java rotates concurrent map references.

Rust can retire old values under the same lock. Lookup during a refresh checks both generations.

**Compared paths** · reference_manager.rs:889–898 vs LiveFieldValues.java:55–73

**Commits** · `387fac0d5`

- reference_manager.rs L889 (`crates/lucene-search/src/reference_manager.rs#L889`) · M80767, M80768

<a id="orefresh-live_values_registration"></a>
## Live values registration

Creates two empty maps, registers a listener sharing those maps and stores a lookup function. Close removes that specific listener.

Explicit close stops notifications without closing the manager.

**Compared paths** · reference_manager.rs:915–927,962–964 vs LiveFieldValues.java:43–52

**Commits** · `387fac0d5`

- reference_manager.rs L915 (`crates/lucene-search/src/reference_manager.rs#L915`) · M80769, M80774

<a id="orefresh-live_values_writes"></a>
## Live values writes

Updates the current map by owned string ID. None marks a deletion in place of Java sentinel identity. Size sums both map lengths.

An ID present in both generations contributes twice. The Rust operations share a mutex.

**Compared paths** · reference_manager.rs:930–943 vs LiveFieldValues.java:79–91

**Commits** · `387fac0d5`

- reference_manager.rs L930 (`crates/lucene-search/src/reference_manager.rs#L930`) · M80770, M80771, M80772

<a id="orefresh-live_values_reads"></a>
## Live values reads

Checks current and then previous generations, cloning a stored optional value while guarded. An explicit deletion prevents fallback. Only absence in both maps acquires the searcher outside the guard.

Copy cost depends on T. Java returns the stored reference. Acquired Rust references drop on the return path.

**Compared paths** · reference_manager.rs:947–959 vs LiveFieldValues.java:94–123

**Commits** · `387fac0d5`

- reference_manager.rs L947 (`crates/lucene-search/src/reference_manager.rs#L947`) · M80773

<a id="orefresh-rescore_test_order"></a>
## Rescore test order

Constructs local shard hits and checks descending scores, ascending IDs for ties and the explicit Rust NaN placement. Separately checks Java-style numeric comparison of signed zero, NaN and equality.

Test intent only. The NaN policy for hit ordering differs from the Java comparison fallback.

**Compared paths** · rescorer/tests.rs:4–20,36–43 vs QueryRescorer.java:106–127 and ScoreDoc.java:23–52

**Commits** · `b50ad70cb`, `cf85e49ba`

- tests.rs L4 (`crates/lucene-search/src/rescorer/tests.rs#L4`) · M80775, M80776, M80778

<a id="orefresh-rescore_test_combination"></a>
## Rescore test combination

Checks average, maximum, minimum, sum and product modes including NaN and signed zero. The weighted example tests a single narrowing after double arithmetic and no contribution from a missing match.

OpenSearch combination modes are an extension of the Lucene hook. Test intent only.

**Compared paths** · rescorer/tests.rs:23–33,46–55 vs QueryRescorer.java:40–46,165–178

**Commits** · `b50ad70cb`, `28119ed99`, `cf85e49ba`

- tests.rs L23 (`crates/lucene-search/src/rescorer/tests.rs#L23`) · M80777, M80779

<a id="orefresh-rescore_test_positive_n"></a>
## Rescore test positive n

Checks rejection of a zero window and probes the synthetic score cursor at a missing ID, a matching ID and past the end.

Test intent only. MatchScores uses a supplied ordered slice.

**Compared paths** · rescorer/tests.rs:58–72 vs RescoreTopNQuery.java:49–55,94–100

**Commits** · `b50ad70cb`, `cf85e49ba`, `774c47c43`

- tests.rs L58 (`crates/lucene-search/src/rescorer/tests.rs#L58`) · M80780

<a id="orefresh-rescore_test_rewrite"></a>
## Rescore test rewrite

Tests tie pages against the full result, missing vectors and terms, score input, standalone and nested search and count, rejection before rewrite and sort binding to one searcher.

Fixture-based test intent. Coverage of the listed wrappers does not establish every entry point or source.

**Compared paths** · rescorer/tests.rs:80–218 vs RescoreTopNQuery.java:59–100, IndexSearcher.java:736–759,883–900 and DoubleValuesSource.java:557–565,687–689

**Commits** · `3953a0eba`, `cf85e49ba`, `774c47c43`, `d584d7192`

- tests.rs L80 (`crates/lucene-search/src/rescorer/tests.rs#L80`) · M80781

<a id="orefresh-rescore_test_page"></a>
## Rescore test page

Compares selected prefixes with fully sorted reference lists across sizes, zero, page limits and oversized requests. The counter records the number of hits sent to the final sort.

Test intent only. Counter does not measure partition work, input cloning or allocation capacity.

**Compared paths** · rescorer/tests.rs:221–234 vs QueryRescorer.java:106–127

**Commits** · `774c47c43`

- tests.rs L221 (`crates/lucene-search/src/rescorer/tests.rs#L221`) · M80782

<a id="orefresh-rescore_interface"></a>
## Rescore interface

Defines second-pass ranking and per-document explanation with borrowed first-pass input and searcher context. Results and errors use Rust ownership.

Document IDs are meaningful for the searcher that produced the first pass.

**Compared paths** · rescorer.rs:40–53 vs Rescorer.java:32–47

**Commits** · `b50ad70cb`

- rescorer.rs L40 (`crates/lucene-search/src/rescorer.rs#L40`) · M80783, M80784

<a id="orefresh-rescore_leaf"></a>
## Rescore leaf

Finds the largest eligible segment base, checks range and subtracts the base for a local ID. Each lookup visits the segment list. Java advances a persistent cursor through ordered hits.

Cost depends on leaf count and call multiplicity. Invalid IDs return an error.

**Compared paths** · rescorer.rs:58–66 and index_searcher.rs:331–341 vs QueryRescorer.java:55–80 and DoubleValuesSourceRescorer.java:52–72

**Commits** · `b50ad70cb`, `c0ac74bf5`

- rescorer.rs L58 (`crates/lucene-search/src/rescorer.rs#L58`) · M80785

<a id="orefresh-rescore_compare"></a>
## Rescore compare

Orders descending score then ascending document, explicitly placing NaN below numeric scores. Java falls through to the document comparison when neither floating inequality holds.

For finite scores both apply the same tie rule.

**Compared paths** · rescorer.rs:71–85 vs QueryRescorer.java:106–118 and ScoreDoc.java:56–66

**Commits** · `b50ad70cb`

- rescorer.rs L71 (`crates/lucene-search/src/rescorer.rs#L71`) · M80786

<a id="orefresh-rescore_partition"></a>
## Rescore partition

Partitions at the requested rank for a nonempty proper prefix, truncates and sorts just the retained page. Java selects and copies the prefix to a smaller array.

Rust retains the underlying allocation. Zero and oversized limits bypass selection.

**Compared paths** · rescorer.rs:92–103 vs QueryRescorer.java:120–127 and DoubleValuesSourceRescorer.java:79–85

**Commits** · `b50ad70cb`, `774c47c43`

- rescorer.rs L92 (`crates/lucene-search/src/rescorer.rs#L92`) · M80787

<a id="orefresh-rescore_weight"></a>
## Rescore weight

Stores an owned query and shared combination callback. The weighted constructor promotes both scores to double for multiply and add, then narrows once. A miss preserves the first score.

No independent score validation is added by the constructor.

**Compared paths** · rescorer.rs:118–136 vs QueryRescorer.java:35–46,165–178

**Commits** · `b50ad70cb`

- rescorer.rs L118 (`crates/lucene-search/src/rescorer.rs#L118`) · M80788, M80789

