/*
 * SPDX-License-Identifier: Apache-2.0
 */
package org.lucenerust.opensearch;

import java.nio.file.Path;
import java.util.List;
import java.util.function.IntFunction;
import java.util.function.IntUnaryOperator;
import java.util.stream.IntStream;

import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.DocumentStoredFieldVisitor;
import org.apache.lucene.document.StoredField;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.index.NoMergePolicy;
import org.apache.lucene.store.FSDirectory;
import org.apache.lucene.util.BytesRef;
import org.opensearch.common.lucene.index.SequentialStoredFieldsLeafReader;
import org.opensearch.common.xcontent.XContentHelper;
import org.opensearch.core.xcontent.MediaTypeRegistry;
import org.opensearch.core.common.bytes.BytesArray;
import org.opensearch.core.common.bytes.BytesReference;
import org.opensearch.index.fieldvisitor.FieldsVisitor;
import org.opensearch.index.mapper.Uid;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;
import static org.junit.Assert.fail;

public class NativeDocumentBatchTest {
    @Rule public TemporaryFolder tmp = new TemporaryFolder();

    @Test
    public void lastPlannedHitUsesBatchAfterDocumentOrByteLimit() throws Exception {
        checkPlan(33, id -> 256);
        checkPlan(4, id -> 16384);
    }

    @Test
    public void largeFetchPlansEveryLeafInDocumentOrder() throws Exception {
        NativeLibrary.load(Path.of("."));
        int count = NativeDocumentBatch.MAX_PLAN;
        try (var dir = FSDirectory.open(tmp.newFolder().toPath())) {
            try (var writer = new IndexWriter(dir, new IndexWriterConfig(new StandardAnalyzer()).setMergePolicy(NoMergePolicy.INSTANCE))) {
                for (int id = 0; id < count; id++) {
                    writer.addDocument(List.of(new StoredField("n", id)));
                    if (id + 1 == count / 2) {
                        writer.commit();
                    }
                }
            }
            try (var raw = DirectoryReader.open(dir)) {
                var readers = new NativeReaders();
                long handle = readers.acquire(raw).handle();
                var reader = NativeStoredFieldsReader.wrap(raw, readers, new SearchStats(), () -> true);
                int[] ids = IntStream.range(0, count).map(i -> count - i - 1).toArray();
                NativeStoredFieldsReader.fetchStarted(false, false);
                try {
                    NativeStoredFieldsReader.prefetch(reader, ids, 0, count, () -> false);
                    for (var ctx : reader.leaves()) {
                        for (int doc = 0; doc < ctx.reader().maxDoc(); doc++) {
                            var visitor = new DocumentStoredFieldVisitor();
                            assertTrue(NativeDocumentBatch.read(ctx.reader(), handle, ctx.ord, doc, false, frame -> {
                                byte[] blob = new byte[frame.remaining()];
                                frame.get(blob);
                                NativeStoredFieldsReader.replay(ctx.reader().getFieldInfos(), blob, visitor);
                            }));
                            assertEquals(ctx.docBase + doc, visitor.getDocument().getField("n").numericValue().intValue());
                        }
                    }
                    assertEquals(count - 1, ids[0]);
                } finally {
                    NativeStoredFieldsReader.fetchEnded();
                }
                assertTrue(NativeDocumentBatch.cursor(reader.leaves().getFirst().reader()) == null);
                NativeStoredFieldsReader.fetchStarted(false, false);
                try {
                    // Cancel between native hint chunks in the first leaf. Never plan the next leaf.
                    var polls = new java.util.concurrent.atomic.AtomicInteger();
                    NativeStoredFieldsReader.prefetch(reader, ids, 0, count, () -> polls.incrementAndGet() >= 4);
                    assertTrue(polls.get() >= 4);
                    assertTrue(NativeDocumentBatch.cursor(reader.leaves().getFirst().reader()) != null);
                    assertTrue(NativeDocumentBatch.cursor(reader.leaves().getLast().reader()) == null);
                } finally {
                    NativeStoredFieldsReader.fetchEnded();
                }
            }
        }
    }

    @Test
    public void singleHitDoesNotStartABatch() throws Exception {
        checkPlan(1, id -> 256);
    }

    @Test
    public void oversizedTailFallsBackBeforeCallingVisitor() throws Exception {
        checkPlan(33, id -> id == 32 ? 70000 : 256);
    }

    @Test
    public void resumeAfterOversizedDocument() throws Exception {
        checkPlan(35, id -> id == 0 || id == 17 ? 70000 : 256);
    }

    @Test
    public void consecutiveOverflowsStopProbingOnlyThisLeaf() throws Exception {
        checkPlan(6, id -> id < 2 ? 70000 : 256, true);
    }

    @Test
    public void nativeFailureDisablesBatchingUntilClear() throws Exception {
        NativeLibrary.load(Path.of("."));
        try (var dir = FSDirectory.open(tmp.newFolder().toPath())) {
            try (var writer = new IndexWriter(dir, new IndexWriterConfig(new StandardAnalyzer()))) {
                writer.addDocument(java.util.List.of(new StoredField("n", 1)));
                writer.addDocument(java.util.List.of(new StoredField("n", 2)));
            }
            try (var reader = DirectoryReader.open(dir)) {
                long handle = new NativeReaders().acquire(reader).handle();
                assertTrue(handle > 0);
                var leaf = reader.leaves().getFirst().reader();
                int[] ids = { 0, 1 };
                try {
                    NativeDocumentBatch.plan(leaf, ids, 0, 2, false);
                    assertFalse(NativeDocumentBatch.read(leaf, 0, 0, 0, false, frame -> fail("invalid handle")));
                    assertFalse(NativeDocumentBatch.read(leaf, handle, 0, 1, false, frame -> fail("unexpected retry")));
                    NativeDocumentBatch.clear();
                    NativeDocumentBatch.plan(leaf, ids, 0, 2, false);
                    assertTrue(NativeDocumentBatch.read(leaf, handle, 0, 0, false, frame -> assertTrue(frame.hasRemaining())));
                } finally {
                    NativeDocumentBatch.clear();
                }
            }
        }
    }

    @Test
    public void fetchVisitorKeepsItsSourcesAcrossBatches() throws Exception {
        NativeLibrary.load(Path.of("."));
        int count = 100;
        IntFunction<String> source = id -> "{\"n\":" + id + ",\"pad\":\"" + "x".repeat(900 + id) + "\"}";
        try (var dir = FSDirectory.open(tmp.newFolder().toPath())) {
            try (var writer = new IndexWriter(dir, new IndexWriterConfig(new StandardAnalyzer()))) {
                for (int id = 0; id < count; id++) {
                    var doc = new Document();
                    doc.add(new StoredField("_id", Uid.encodeId("doc-" + id)));
                    doc.add(new StoredField("_source", new BytesRef(source.apply(id))));
                    writer.addDocument(doc);
                }
            }
            try (var raw = DirectoryReader.open(dir)) {
                var readers = new NativeReaders();
                assertTrue(readers.acquire(raw).handle() > 0);
                var reader = NativeStoredFieldsReader.wrap(raw, readers, new SearchStats(), () -> true);
                int[] ids = IntStream.range(0, count).toArray();
                var plain = new FieldsVisitor(true);
                var subclass = new FieldsVisitor(true) {
                };
                for (FieldsVisitor visitor : List.of(plain, subclass)) {
                    BytesReference[] kept = new BytesReference[count];
                    NativeStoredFieldsReader.fetchStarted(false, false);
                    try {
                        NativeStoredFieldsReader.prefetch(reader, ids, 0, count, () -> false);
                        var fields = ((SequentialStoredFieldsLeafReader) reader.leaves().getFirst().reader()).getSequentialStoredFieldsReader();
                        for (int id : ids) {
                            visitor.reset();
                            fields.document(id, visitor);
                            assertEquals("doc-" + id, visitor.id());
                            kept[id] = visitor.source();
                        }
                    } finally {
                        NativeStoredFieldsReader.fetchEnded();
                    }
                    for (int id : ids) {
                        assertEquals(source.apply(id), kept[id].utf8ToString());
                    }
                    // OpenSearch's own visitor shares the batch's array; a subclass gets copies.
                    boolean shared = kept[0].toBytesRef().bytes == kept[1].toBytesRef().bytes;
                    assertEquals(visitor == plain, shared);
                }
            }
        }
    }

    @Test
    public void filteredSourceFiltersToWhatTheWholeSourceFiltersTo() throws Exception {
        NativeLibrary.load(Path.of("."));
        int count = 64;
        IntFunction<String> source = id -> "{\"@timestamp\":\"2026-12-16T0" + (id % 10) + "\",\"host\":\"h" + id
            + "\",\"user\":{\"name\":\"u" + id + "\",\"address\":{\"city\":\"c\",\"zip\":\"" + id + "\"}},\"tags\":[\"a\",\"b\"],"
            + "\"items\":[{\"sku\":\"s" + id + "\",\"qty\":" + id + "},{\"note\":\"n\"}],\"embedding\":[0.5,-1.25,1.0E-5,3e2],"
            + "\"message\":\"" + "w ".repeat(200 + id) + "\"}";
        String[][][] filters = {
            { { "@timestamp", "host" }, {} },
            { {}, { "embedding" } },
            { {}, { "message", "user.address" } },
            { { "user.*", "tags" }, {} },
            { { "items.sku" }, {} },
            { { "*" }, { "*.zip", "embedding" } },
            { { "us*" }, {} } };
        try (var dir = FSDirectory.open(tmp.newFolder().toPath())) {
            try (var writer = new IndexWriter(dir, new IndexWriterConfig(new StandardAnalyzer()))) {
                for (int id = 0; id < count; id++) {
                    var doc = new Document();
                    doc.add(new StoredField("_id", Uid.encodeId("doc-" + id)));
                    doc.add(new StoredField("_source", new BytesRef(source.apply(id))));
                    writer.addDocument(doc);
                }
            }
            try (var raw = DirectoryReader.open(dir)) {
                var readers = new NativeReaders();
                assertTrue(readers.acquire(raw).handle() > 0);
                var reader = NativeStoredFieldsReader.wrap(raw, readers, new SearchStats(), () -> true);
                int[] ids = IntStream.range(0, count).toArray();
                for (String[][] f : filters) {
                    var filter = org.opensearch.common.xcontent.support.XContentMapValues.filter(f[0], f[1], true);
                    var visitor = new FieldsVisitor(true);
                    var other = new FieldsVisitor(true);
                    long whole = 0;
                    long kept = 0;
                    NativeStoredFieldsReader.fetchStarted(false, false, NativeStoredFieldsReader.sourceFilter(f[0], f[1]));
                    try {
                        NativeStoredFieldsReader.prefetch(reader, ids, 0, count, () -> false);
                        var fields = ((SequentialStoredFieldsLeafReader) reader.leaves().getFirst().reader()).getSequentialStoredFieldsReader();
                        for (int id : ids) {
                            visitor.reset();
                            fields.document(id, visitor);
                            assertEquals("doc-" + id, visitor.id());
                            var original = new BytesArray(source.apply(id));
                            assertEquals(
                                filter.apply(XContentHelper.convertToMap(original, false, MediaTypeRegistry.JSON).v2()),
                                filter.apply(XContentHelper.convertToMap(visitor.source(), false, MediaTypeRegistry.JSON).v2())
                            );
                            whole += original.length();
                            kept += visitor.source().length();
                            // Another visitor of the same fetch, which may read _source for itself: whole.
                            other.reset();
                            fields.document(id, other);
                            assertEquals(source.apply(id), other.source().utf8ToString());
                        }
                    } finally {
                        NativeStoredFieldsReader.fetchEnded();
                    }
                    assertTrue(java.util.Arrays.deepToString(f) + ": " + kept + " of " + whole, kept < whole);
                }
            }
        }
    }

    /**
     * A reader kept across fetch phases (a scroll caches its sequential reader), read on another
     * thread, and with hits too large for a batch: every hit still gets its own values.
     */
    @Test
    public void leafReaderKeptAcrossFetchesAndThreadsReadsItsOwnHits() throws Exception {
        NativeLibrary.load(Path.of("."));
        int count = 80;
        IntFunction<String> source = id -> "{\"n\":" + id + ",\"pad\":\"" + "x".repeat(id == 41 ? 70000 : 300 + id) + "\"}";
        try (var dir = FSDirectory.open(tmp.newFolder().toPath())) {
            try (var writer = new IndexWriter(dir, new IndexWriterConfig(new StandardAnalyzer()))) {
                for (int id = 0; id < count; id++) {
                    var doc = new Document();
                    doc.add(new StoredField("_id", Uid.encodeId("doc-" + id)));
                    doc.add(new StoredField("_source", new BytesRef(source.apply(id))));
                    writer.addDocument(doc);
                }
            }
            try (var raw = DirectoryReader.open(dir)) {
                var readers = new NativeReaders();
                assertTrue(readers.acquire(raw).handle() > 0);
                var reader = NativeStoredFieldsReader.wrap(raw, readers, new SearchStats(), () -> true);
                var leaf = (SequentialStoredFieldsLeafReader) reader.leaves().getFirst().reader();
                var sequential = leaf.getSequentialStoredFieldsReader();
                var random = leaf.storedFields();
                int[][] pages = { IntStream.range(0, 40).toArray(), IntStream.range(30, 70).toArray(), IntStream.range(0, count).toArray() };
                for (int round = 0; round < 2; round++) {
                    for (int[] page : pages) {
                        for (boolean seq : new boolean[] { true, false }) {
                            Runnable fetch = () -> {
                                var visitor = new FieldsVisitor(true);
                                NativeStoredFieldsReader.fetchStarted(false, false);
                                try {
                                    NativeStoredFieldsReader.prefetch(reader, page, 0, page.length, () -> false);
                                    for (int id : page) {
                                        visitor.reset();
                                        if (seq) {
                                            sequential.document(id, visitor);
                                        } else {
                                            random.document(id, visitor);
                                        }
                                        assertEquals("doc-" + id, visitor.id());
                                        assertEquals(source.apply(id), visitor.source().utf8ToString());
                                    }
                                } catch (java.io.IOException e) {
                                    throw new java.io.UncheckedIOException(e);
                                } finally {
                                    NativeStoredFieldsReader.fetchEnded();
                                }
                            };
                            if (round == 0) {
                                fetch.run();
                            } else {
                                Throwable[] failed = new Throwable[1];
                                Thread t = new Thread(() -> {
                                    try {
                                        fetch.run();
                                    } catch (Throwable e) {
                                        failed[0] = e;
                                    }
                                });
                                t.start();
                                t.join();
                                if (failed[0] != null) {
                                    throw new AssertionError(failed[0]);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    private void checkPlan(int count, IntUnaryOperator size) throws Exception {
        checkPlan(count, size, false);
    }

    private void checkPlan(int count, IntUnaryOperator size, boolean consecutive) throws Exception {
        NativeLibrary.load(Path.of("."));
        try (var dir = FSDirectory.open(tmp.newFolder().toPath())) {
            try (var writer = new IndexWriter(dir, new IndexWriterConfig(new StandardAnalyzer()).setMergePolicy(NoMergePolicy.INSTANCE))) {
                for (int id = 0; id < count; id++) {
                    var doc = new Document();
                    doc.add(new StoredField("n", id));
                    doc.add(new StoredField("_source", new byte[size.applyAsInt(id)]));
                    writer.addDocument(doc);
                }
                if (consecutive) {
                    writer.commit();
                    writer.addDocument(java.util.List.of(new StoredField("n", 100)));
                    writer.addDocument(java.util.List.of(new StoredField("n", 101)));
                }
            }
            try (var reader = DirectoryReader.open(dir)) {
                long handle = new NativeReaders().acquire(reader).handle();
                assertTrue(handle > 0);
                var leaf = reader.leaves().getFirst().reader();
                int[] ids = IntStream.range(0, count).toArray();
                NativeDocumentBatch.plan(leaf, ids, 0, count, false);
                if (consecutive) {
                    NativeDocumentBatch.plan(reader.leaves().get(1).reader(), ids, 0, 2, false);
                }
                try {
                    for (int id : ids) {
                        int bytes = size.applyAsInt(id);
                        boolean fits = !consecutive && count > 1 && bytes < 65536;
                        var visitor = new DocumentStoredFieldVisitor();
                        boolean served = NativeDocumentBatch.read(leaf, handle, 0, id, false, frame -> {
                            assertTrue("unexpected callback for doc " + id, fits);
                            byte[] blob = new byte[frame.remaining()];
                            frame.get(blob);
                            NativeStoredFieldsReader.replay(leaf.getFieldInfos(), blob, visitor);
                        });
                        assertEquals("doc " + id, fits, served);
                        if (served) {
                            var actual = visitor.getDocument();
                            assertEquals(id, actual.getField("n").numericValue().intValue());
                            assertEquals(bytes, actual.getBinaryValue("_source").length);
                        }
                    }
                    if (consecutive) {
                        var other = reader.leaves().get(1).reader();
                        var visitor = new DocumentStoredFieldVisitor();
                        assertTrue(NativeDocumentBatch.read(other, handle, 1, 0, false, frame -> {
                            byte[] blob = new byte[frame.remaining()];
                            frame.get(blob);
                            NativeStoredFieldsReader.replay(other.getFieldInfos(), blob, visitor);
                        }));
                        assertEquals(100, visitor.getDocument().getField("n").numericValue().intValue());
                    }
                } finally {
                    NativeDocumentBatch.clear();
                }
            }
        }
    }
}
