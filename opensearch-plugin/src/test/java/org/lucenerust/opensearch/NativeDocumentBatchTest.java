/*
 * SPDX-License-Identifier: Apache-2.0
 */
package org.lucenerust.opensearch;

import java.nio.file.Path;
import java.util.function.IntUnaryOperator;
import java.util.stream.IntStream;

import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.DocumentStoredFieldVisitor;
import org.apache.lucene.document.StoredField;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.store.FSDirectory;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

public class NativeDocumentBatchTest {
    @Rule public TemporaryFolder tmp = new TemporaryFolder();

    @Test
    public void lastPlannedHitUsesBatchAfterDocumentOrByteLimit() throws Exception {
        checkPlan(33, id -> 256);
        checkPlan(4, id -> 16384);
    }

    @Test
    public void singleHitDoesNotStartABatch() throws Exception {
        checkPlan(1, id -> 256);
    }

    @Test
    public void oversizedTailFallsBackBeforeCallingVisitor() throws Exception {
        checkPlan(33, id -> id == 32 ? 70000 : 256);
    }

    private void checkPlan(int count, IntUnaryOperator size) throws Exception {
        NativeLibrary.load(Path.of("."));
        try (var dir = FSDirectory.open(tmp.newFolder().toPath())) {
            try (var writer = new IndexWriter(dir, new IndexWriterConfig(new StandardAnalyzer()))) {
                for (int id = 0; id < count; id++) {
                    var doc = new Document();
                    doc.add(new StoredField("n", id));
                    doc.add(new StoredField("_source", new byte[size.applyAsInt(id)]));
                    writer.addDocument(doc);
                }
                writer.forceMerge(1);
            }
            try (var reader = DirectoryReader.open(dir)) {
                long handle = new NativeReaders().acquire(reader).handle();
                assertTrue(handle > 0);
                var leaf = reader.leaves().getFirst().reader();
                int[] ids = IntStream.range(0, count).toArray();
                NativeDocumentBatch.plan(leaf, ids, 0, count, false);
                try {
                    for (int id : ids) {
                        int bytes = size.applyAsInt(id);
                        boolean fits = count > 1 && bytes < 65536;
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
                } finally {
                    NativeDocumentBatch.clear();
                }
            }
        }
    }
}
