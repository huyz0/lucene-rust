/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.io.IOException;
import java.nio.file.Path;
import java.util.stream.IntStream;
import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.StoredField;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.store.FSDirectory;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;

import static org.junit.Assert.assertArrayEquals;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertThrows;
import static org.junit.Assert.assertTrue;
import static org.junit.Assert.fail;

public class NativeDocumentBatchTest {
    @Rule public TemporaryFolder tmp = new TemporaryFolder();

    @Test
    public void batchesRespectLeafOrderVisitorLifetimeAndPhaseEnd() throws Exception {
        NativeLibrary.load(Path.of("."));
        try (var dir = FSDirectory.open(tmp.newFolder().toPath())) {
            try (var writer = new IndexWriter(dir, new IndexWriterConfig(new StandardAnalyzer()))) {
                for (int i = 0; i < 83; i++) {
                    var document = new Document();
                    byte[] value = new byte[i == 80 ? 70000 : 3000];
                    value[0] = (byte) i;
                    document.add(new StoredField("_source", value));
                    writer.addDocument(document);
                }
                writer.forceMerge(1);
            }
            NativeReaders readers = new NativeReaders();
            try (var raw = DirectoryReader.open(dir)) {
                long handle = readers.acquire(raw).handle();
                Object leaf = new Object();
                int[] ids = IntStream.range(0, 83).toArray();
                NativeStoredFieldsReader.fetchStarted(false);
                try {
                    NativeDocumentBatch.plan(leaf, ids, 0, ids.length);
                    ids[1] = 78;
                    assertFalse(NativeDocumentBatch.read(new Object(), handle, 0, 0, b -> fail()));
                    assertFalse(NativeDocumentBatch.read(leaf, handle, 0, 90, b -> fail()));
                    assertThrows(IOException.class, () -> NativeDocumentBatch.read(leaf, handle, 0, 0, b -> {
                        assertFalse(NativeDocumentBatch.read(leaf, handle, 0, 1, nested -> fail()));
                        throw new IOException("visitor");
                    }));
                    for (int id = 1; id < 80; ++id) {
                        verify(handle, leaf, id);
                    }
                    // An oversized first frame is left entirely to the single-hit reader.
                    assertFalse(NativeDocumentBatch.read(leaf, handle, 0, 80, b -> fail()));
                    verify(handle, leaf, 81);
                    verify(handle, leaf, 12);
                    verify(handle, leaf, 3);
                    for (int i = 0; i < 12; i++) {
                        Object other = new Object();
                        NativeDocumentBatch.plan(other, ids, 4, 2);
                        assertFalse(NativeDocumentBatch.read(other, handle, 0, 3, b -> fail()));
                        verify(handle, other, 4);
                    }
                    verify(handle, leaf, 3);
                } finally {
                    NativeStoredFieldsReader.fetchEnded();
                }
                assertFalse(NativeDocumentBatch.read(leaf, handle, 0, 4, b -> fail()));
                NativeStoredFieldsReader.fetchStarted(false);
                try (var scope = NativeMemory.open(null, () -> true, "accelerated_fetch")) {
                    int[] planned = IntStream.range(0, 32).toArray();
                    NativeDocumentBatch.plan(leaf, planned, 0, planned.length);
                    scope.pollCancellation(NativeLimits::memoryScopeCancel);
                    assertThrows(org.opensearch.core.tasks.TaskCancelledException.class,
                        () -> NativeDocumentBatch.read(leaf, handle, 0, 0, b -> fail()));
                } finally {
                    NativeStoredFieldsReader.fetchEnded();
                }
                assertFalse(NativeDocumentBatch.read(leaf, handle, 0, 1, b -> fail()));
            }
        }
    }

    private static void verify(long handle, Object leaf, int id) throws IOException {
        assertTrue(NativeDocumentBatch.read(leaf, handle, 0, id, buffer -> {
            byte[] actual = new byte[buffer.remaining()];
            buffer.get(actual);
            assertEquals(NativeBridge.OK, NativeSearch.document(handle, 0, id,
                bytes -> assertArrayEquals(bytes.toArray(java.lang.foreign.ValueLayout.JAVA_BYTE), actual)));
        }));
    }

    @Test
    public void sortedScratchIsBoundedAndClearsTerms() {
        SortedHitScratch first = SortedHitScratch.acquire(8, 2);
        try (first; SortedHitScratch nested = SortedHitScratch.acquire(8, 2)) {
            assertFalse(first.docs == nested.docs);
            first.terms[0] = new byte[8];
        }
        try (SortedHitScratch next = SortedHitScratch.acquire(2, 1)) {
            assertTrue(first == next);
            assertTrue(next.terms[0] == null);
        }
        try (SortedHitScratch large = SortedHitScratch.acquire(2049, 2)) {
            assertFalse(first == large);
        }
    }

    @Test
    public void inheritedMaskingMethodDoesNotCacheDecisions() throws Exception {
        class Rule {
            private final String masked;
            Rule(String masked) { this.masked = masked; }
            private boolean isMasked(String field) { return masked.equals(field); }
        }
        class Child extends Rule {
            Child(String field) { super(field); }
        }
        class Other extends Rule {
            Other() { super("a"); }
            private boolean isMasked(String field) { return false; }
        }
        var method = new NativeReaders.MaskingMethod("isMasked", String.class);
        assertEquals(true, method.call(new Child("a"), "a"));
        assertEquals(false, method.call(new Child("b"), "a"));
        assertEquals(false, method.call(new Other(), "a"));
        assertThrows(IllegalStateException.class, () -> method.call(new Object(), "a"));
    }
}
