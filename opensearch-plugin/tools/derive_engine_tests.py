#!/usr/bin/env python3
"""Derives AcceleratedEngineTests -- OpenSearch's own InternalEngineTests, run on AcceleratedEngine.

The engine tests are OpenSearch's specification of an engine's contracts: versioning and
optimistic concurrency, sequence numbers and checkpoints, translog recovery, history, commits.
AcceleratedEngine is InternalEngine with the writer swapped (derive_engine.py), so the same tests apply
to it, rewritten to construct it: EngineTestCase and InternalTestEngine (from the test framework's
sources) and InternalEngineTests (from the server's test sources, pinned by tag) are copied into
the plugin's package with InternalEngine replaced by AcceleratedEngine.

Tests that exercise what the Rust engine does not have -- Lucene's IndexWriter itself (a custom
IndexWriter or merge policy injected to fail, IndexWriter infoStream, merge scheduling), or index
configurations it refuses -- are marked @Ignore with the reason,
listed in SKIPPED below: that list is the unsupported matrix, and nothing else is skipped.

Usage: derive_engine_tests.py <dir holding InternalEngineTests.java> <test framework sources> <out dir>
  curl -O https://raw.githubusercontent.com/opensearch-project/OpenSearch/3.9.0/server/src/test/java/org/opensearch/index/engine/InternalEngineTests.java
  deps/gradlew -q -p deps fetch -Pcoordinates=org.opensearch.test:framework:3.9.0:sources -PoutDir=$PWD
"""

import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from derive_engine import PACKAGE, Patcher, relocate  # noqa: E402

NOTICE = """/*
 * Derived from OpenSearch 3.9.0 by opensearch-plugin/tools/derive_engine_tests.py -- do not edit;
 * change the script and re-run it. The original notice follows.
 */
"""

# Test name -> why it cannot apply to the Rust engine. Keep each reason specific.
SKIPPED: dict[str, str] = {
    "testLookupVersionWithPrunedAwayIds": "builds a Lucene IndexWriter with OpenSearch's PrunePostingsMergePolicy by hand",
    # Refused configurations.
    "testCriteriaBasedGrouping": "context-aware segments are refused (AcceleratedEngineSupport.checkSupported)",
    "testDoesNotAllowGroupingCriteriaUpdate": "context-aware segments are refused (AcceleratedEngineSupport.checkSupported)",
    "testAllowGroupingCriteriaUpdateWithTombstone": "context-aware segments are refused (AcceleratedEngineSupport.checkSupported)",
    "testNewChangesSnapshotWithDeleteAndUpdateWithDerivedSourceAndContextAwareEnabled": "context-aware segments are refused (AcceleratedEngineSupport.checkSupported)",
    "testNewChangesSnapshotWithDeleteAndUpdateWithDerivedSourceAndContextAwareEnabledWithFilterWrapper": "context-aware segments are refused (AcceleratedEngineSupport.checkSupported)",
    "testShardFailsForCompositeIndexWriterInCaseAddIndexesThrewExceptionWithAppend": "context-aware segments are refused (AcceleratedEngineSupport.checkSupported)",
    "testShardFailsForCompositeIndexWriterInCaseAddIndexesThrewExceptionWithUpdate": "context-aware segments are refused (AcceleratedEngineSupport.checkSupported)",
    "testSegmentFileSizesAccumulatesAllFilesIncludingDuplicateExtensions": "index.optimize_doc_id_lookup.fuzzy_set.enabled is refused (AcceleratedEngineSupport.checkSupported)",
    # Failure injection through Java's writer or directory.
    "testUnreferencedFileCleanUpOnSegmentMergeFailureWithCleanUpEnabledWithIndexSort": "injects mergeTerms failure in a Java MockDirectoryWrapper that the native filesystem writer never calls",
    "testHandleDocumentFailure": "injects failures through a Java IndexWriter subclass (IndexWriterFactory); the accelerated engine builds no Java IndexWriter",
    "testDeleteFailureDocAlreadyDeleted": "injects failures through a Java IndexWriter subclass (IndexWriterFactory); the accelerated engine builds no Java IndexWriter",
    "testNoOpFailure": "injects failures through a Java IndexWriter subclass (IndexWriterFactory); the accelerated engine builds no Java IndexWriter",
    "testTreatDocumentFailureAsFatalError": "injects failures through a Java IndexWriter subclass (IndexWriterFactory); the accelerated engine builds no Java IndexWriter",
    "testFailEngineOnRandomIO": "injects I/O failures through a wrapped in-memory Directory; the accelerated writer does its own file I/O on a filesystem directory",
    "testTranslogReplayWithFailure": "injects I/O failures through a wrapped in-memory Directory; the accelerated writer does its own file I/O on a filesystem directory",
    "testUnreferencedFileCleanUpOnSegmentMergeFailureWithCleanUpEnabled": "injects I/O failures through a wrapped in-memory Directory; the accelerated writer does its own file I/O on a filesystem directory",
    "testUnreferencedFileCleanUpOnSegmentMergeFailureWithCleanUpDisabled": "injects I/O failures through a wrapped in-memory Directory; the accelerated writer does its own file I/O on a filesystem directory",
    "testUnreferencedFileCleanUpFailsOnSegmentMergeFailureWhenDirectoryClosed": "injects I/O failures through a wrapped in-memory Directory; the accelerated writer does its own file I/O on a filesystem directory",
    "testIndexWriterInfoStream": "asserts on Lucene IndexWriter's infoStream log lines; the accelerated writer has no infoStream",
    "testIndexWriterIFDInfoStream": "asserts on Lucene IndexFileDeleter's infoStream log lines; the accelerated writer has no infoStream",
    "testSyncedFlushSurvivesEngineRestart": "commits a synced-flush id through the engine's Lucene IndexWriter directly",
    "testSyncedFlushVanishesOnReplay": "commits a synced-flush id through the engine's Lucene IndexWriter directly",
    # Documented behaviour differences (docs/opensearch-engine.md).
    "testTranslogReplay": "refresh is a Rust commit, so every refreshed operation is already in the last commit",
    "testNRTSegmentInfosCarriesLastCommittedUserData": "refresh is a Rust commit, so every refreshed operation is already in the last commit",
    "testMergeSegmentsOnCommit": "merges are the accelerated writer's own policy, run at commit; index.merge_on_flush is not honoured",
    "testMergeSegmentsOnCommitDefault": "merges are the accelerated writer's own policy, run at commit; index.merge_on_flush is not honoured",
    "testMergeSegmentsOnCommitIsDisabled": "merges are the accelerated writer's own policy, run at commit; index.merge_on_flush is not honoured",
    "testNotWarmUpSearcherInEngineCtor": "asserts through Engine.assertSearcherIsWarmedUp, which is package-private and cannot be overridden from a plugin",
}


def filesystem_stores(text: str) -> str:
    """The Rust writer works on files: every test store is a filesystem directory (still
    LuceneTestCase's checking wrapper), never an in-memory one."""
    text = text.replace("newMockDirectory()", "newMockFSDirectory(createTempDir())")
    return text.replace("newDirectory()", "newFSDirectory(createTempDir())")


def rename(text: str) -> str:
    text = re.sub(r"\bInternalEngineTests\b", "AcceleratedEngineTests", text)
    text = re.sub(r"\bInternalTestEngine\b", "AcceleratedTestEngine", text)
    text = re.sub(r"\bEngineTestCase\b", "AcceleratedEngineTestCase", text)
    text = re.sub(r"\bInternalEngine\b", "AcceleratedEngine", text)
    return text


def drop_create_writer_overrides(p: Patcher) -> None:
    """The anonymous engines' `createWriter` overrides: the accelerated engine has no IndexWriter."""
    pattern = re.compile(r"\n( *)@Override\n\s*IndexWriter createWriter\(Directory directory, IndexWriterConfig iwc\) throws IOException \{")
    while True:
        m = pattern.search(p.text)
        if not m:
            return
        start, i = m.start() + 1, m.end() - 1
        depth, j = 0, p.text.index("{", i)
        while True:
            c = p.text[j]
            depth += (c == "{") - (c == "}")
            if depth == 0:
                break
            j += 1
        end = p.text.index("\n", j) + 1
        p.text = p.text[:start] + p.text[end:]


def derive_test_case(src: str) -> str:
    p = Patcher(filesystem_stores(reach_package_private(rename(relocate(src)))))
    drop_create_writer_overrides(p)
    # The Rust engine writes the default codec only (AcceleratedEngineSupport.checkSupported); the
    # framework would otherwise pick Lucene's randomized test codec.
    p.regex(
        r"        String name = Codec\.getDefault\(\)\.getName\(\);\n.*?            codecName = \"default\";\n        \}\n",
        "        codecName = \"default\";\n",
    )
    # These tests read Lucene's history operation by operation; the hot tier keeps only no-ops for
    # the updates it drops, so they run with it off (verify_engine proves it against the Java engine).
    p.sub(
        "            .put(IndexSettings.INDEX_SOFT_DELETES_RETENTION_OPERATIONS_SETTING.getKey(), between(0, 1000))\n",
        "            .put(IndexSettings.INDEX_SOFT_DELETES_RETENTION_OPERATIONS_SETTING.getKey(), between(0, 1000))\n"
        "            .put(AcceleratedEngineSupport.HOT_TIER_MAX_MEMORY.getKey(), \"0b\")\n",
    )
    # The plugin loads liblucene_ffi in its constructor; the tests have no plugin.
    p.sub(
        "public abstract class AcceleratedEngineTestCase extends OpenSearchTestCase {\n",
        "public abstract class AcceleratedEngineTestCase extends OpenSearchTestCase {\n"
        "    static {\n"
        "        org.lucenerust.opensearch.NativeLibrary.load(java.nio.file.Path.of(\".\"));\n"
        "    }\n\n",
    )
    return NOTICE + p.text


def derive_test_engine(src: str) -> str:
    return NOTICE + rename(relocate(src))


# Receivers of the protected/package-private members EngineTestAccess exposes: an identifier, a
# call, or a parenthesized cast.
RECEIVER = r"(\(\([A-Za-z.]+\) [A-Za-z_]\w*\)|[A-Za-z_][\w.]*(?:\(\))?)"


def reach_package_private(text: str) -> str:
    """Rewrites what InternalEngineTests reached from inside org.opensearch.index.engine --
    on code lines only, and never a package qualifier (`org.apache.lucene.store.Directory`)."""
    lines = text.split("\n")
    for n, line in enumerate(lines):
        if not line.startswith("import "):
            lines[n] = reach_line(line)
    return "\n".join(lines)


def reach_line(text: str) -> str:
    for field in ("isClosed", "failedEngine", "engineConfig", "store", "writeLock"):
        text = re.sub(RECEIVER + r"\." + field + r"\b(?!\()(?!\.[A-Z])", rf"EngineTestAccess.{field}(\1)", text)
    text = re.sub(RECEIVER + r"\.getMaxSeqNoFromSearcher\(", r"EngineTestAccess.getMaxSeqNoFromSearcher(\1, ", text)
    text = re.sub(RECEIVER + r"\.id\(\)", r"EngineTestAccess.id(\1)", text)
    text = re.sub(RECEIVER + r"\.appliedOperations\(\)", r"EngineTestAccess.appliedOperations(\1)", text)
    text = text.replace("new PrunePostingsMergePolicy(", "EngineTestAccess.newPrunePostingsMergePolicy(")
    # The package-private four-argument Engine.Index constructor.
    text = re.sub(
        r"new Engine\.Index\((newUid\([^()]*\)), (primaryTerm\.get\(\)), (\w+), (Versions\.\w+|\d+)\)",
        r"EngineTestAccess.newIndex(\1, \2, \3, \4)",
        text,
    )
    return text


# Oracles that model when the engine commits. InternalEngine commits on flush only; the Rust
# engine also commits on every refresh that has something to show ("Refresh is a commit",
# AcceleratedIndexWriter), and such a commit is a recovery point like any other: on restart,
# trimUnsafeCommits rolls back to the newest commit whose max_seq_no is at or below the global
# checkpoint, refresh commits included. A test that lists the commits it made must list those
# too, or it expects the restart to land on an older commit than the engine's.
#
# testRebuildLocalCheckpointTrackerAndVersionMap therefore records commits where they happen:
# an internal refresh listener (every commit, flush included, is followed by an internal
# refresh) adds the operations applied so far whenever the newest commit generation moves. The
# engine's own refreshes are commits too, not only the test's engine.refresh: a replica index
# operation whose version-map lookup finds the map unsafe refreshes inside
# planIndexingAsNonPrimary ("unsafe_version_map"), before that operation is written, and
# getDocIds refreshes after the loop. So an operation joins the list once applyOperation has
# returned, and a commit written while it is in flight does not hold it. Seeds that lost a
# commit to the narrower model: B86ED099065D7184 (four deletes refreshed before any flush,
# fixed by recording the test's refreshes) and F119AF73222A4007 (an "unsafe_version_map" commit
# with max_seq_no 68 under a global checkpoint of 85, newer than every commit the test recorded).
# Merge commits need no entry: the writer writes them inside the same commit call, with the same
# operations and user data.
# Test name -> (code in its body, what replaces it).
COMMIT_MODEL: dict[str, tuple[str, str]] = {
    "testRebuildLocalCheckpointTrackerAndVersionMap": (
        """            EngineConfig config = config(defaultSettings, store, translogPath, NoMergePolicy.INSTANCE, null, null, globalCheckpoint::get);
            final List<DocIdSeqNoAndSource> docs;
            try (AcceleratedEngine engine = createEngine(config)) {
                List<Engine.Operation> flushedOperations = new ArrayList<>();
                for (Engine.Operation op : operations) {
                    flushedOperations.add(op);
                    applyOperation(engine, op);
""",
        """            // Every commit the engine writes, as it writes it (derive_engine_tests.py, COMMIT_MODEL).
            final List<Engine.Operation> flushedOperations = new ArrayList<>();
            final AtomicLong recordedGeneration = new AtomicLong(Long.MIN_VALUE);
            final AtomicBoolean recording = new AtomicBoolean();
            final ReferenceManager.RefreshListener commitRecorder = new ReferenceManager.RefreshListener() {
                @Override
                public void beforeRefresh() {}

                @Override
                public void afterRefresh(boolean didRefresh) throws IOException {
                    if (recording.get() == false) {
                        return;
                    }
                    final long generation = store.readLastCommittedSegmentsInfo().getGeneration();
                    if (recordedGeneration.getAndSet(generation) != generation) {
                        final List<Engine.Operation> committed = new ArrayList<>(flushedOperations);
                        committed.sort(Comparator.comparing(Engine.Operation::seqNo));
                        commits.add(committed);
                    }
                }
            };
            EngineConfig config = config(
                defaultSettings,
                store,
                translogPath,
                NoMergePolicy.INSTANCE,
                null,
                commitRecorder,
                null,
                globalCheckpoint::get,
                new NoneCircuitBreakerService()
            );
            final List<DocIdSeqNoAndSource> docs;
            try (AcceleratedEngine engine = createEngine(config)) {
                recordedGeneration.set(store.readLastCommittedSegmentsInfo().getGeneration());
                recording.set(true);
                for (Engine.Operation op : operations) {
                    applyOperation(engine, op);
                    flushedOperations.add(op);
""",
    ),
}


# testForceMergeWithSoftDeletesRetentionAndRecoverySource counts what its last forced merge
# leaves, and adds a segment first so that the merge has something to do. With merge-on-flush,
# on by default, the flush in between can merge that segment away: its merge runs inside the
# commit, before the deletion policy moves the retention limit, so it keeps the recovery sources
# and leaves the forced merge nothing to rewrite. InternalEngine does the same and fails its own
# test at the same rate (4 of 600 runs with a TieredMergePolicy, 0 of 500 without
# merge-on-flush), so the test runs without it. Seed: 38DEF074CF83962E.
# Test name -> (code in its body, what replaces it).
MERGE_ON_FLUSH_OFF: dict[str, tuple[str, str]] = {
    "testForceMergeWithSoftDeletesRetentionAndRecoverySource": (
        """            .put(IndexSettings.INDEX_SOFT_DELETES_RETENTION_OPERATIONS_SETTING.getKey(), retainedExtraOps);
""",
        """            .put(IndexSettings.INDEX_SOFT_DELETES_RETENTION_OPERATIONS_SETTING.getKey(), retainedExtraOps)
            // derive_engine_tests.py, MERGE_ON_FLUSH_OFF.
            .put(IndexSettings.INDEX_MERGE_ON_FLUSH_ENABLED.getKey(), false);
""",
    ),
}


def patch_method(text: str, name: str, old: str, new: str) -> str:
    """Replaces `old` with `new` once, inside test `name`'s body only."""
    start = text.index(f"    public void {name}(")
    end = text.index("\n    }\n", start)
    body = text[start:end]
    if body.count(old) != 1:
        raise SystemExit(f"{name}: expected the patched code exactly once, found {body.count(old)}")
    return text[:start] + body.replace(old, new) + text[end:]


def derive_tests(src: str) -> str:
    p = Patcher(filesystem_stores(reach_package_private(rename(relocate(src)))))
    for name, reason in SKIPPED.items():
        p.sub(f"    public void {name}(", f'    @org.junit.Ignore("{reason}")\n    public void {name}(')
    for name, (old, new) in (COMMIT_MODEL | MERGE_ON_FLUSH_OFF).items():
        p.text = patch_method(p.text, name, old, new)
    return NOTICE + p.text


def main() -> None:
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    tests, framework, out = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
    engine = framework / "org/opensearch/index/engine"
    out.mkdir(parents=True, exist_ok=True)
    (out / "AcceleratedEngineTestCase.java").write_text(derive_test_case((engine / "EngineTestCase.java").read_text()))
    (out / "AcceleratedTestEngine.java").write_text(derive_test_engine((engine / "InternalTestEngine.java").read_text()))
    (out / "AcceleratedEngineTests.java").write_text(derive_tests((tests / "InternalEngineTests.java").read_text()))
    # Server test helpers, verbatim in their own packages (test code shares one class loader).
    root = out
    for _ in PACKAGE.split("."):
        root = root.parent
    for name, package in (
        ("EngineSearcherTotalHitsMatcher", "org/opensearch/index/engine"),
        ("TestTranslog", "org/opensearch/index/translog"),
        ("SnapshotMatchers", "org/opensearch/index/translog"),
    ):
        (root / package).mkdir(parents=True, exist_ok=True)
        (root / package / f"{name}.java").write_text((tests / f"{name}.java").read_text())


if __name__ == "__main__":
    main()
