/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.io.IOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.stream.IntStream;
import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.StoredField;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.FieldInfo;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.index.StoredFieldDataInput;
import org.apache.lucene.index.StoredFieldVisitor;
import org.apache.lucene.store.FSDirectory;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;
import org.opensearch.core.common.bytes.BytesReference;
import org.opensearch.index.fieldvisitor.FieldsVisitor;
import org.opensearch.index.mapper.Uid;

import static org.junit.Assert.*;

public class PluginFetchTest {
    @Rule public TemporaryFolder tmp = new TemporaryFolder();

    private static byte[] payload(int id) {
        var bytes = new byte[16384];
        Arrays.fill(bytes, (byte) id);
        return bytes;
    }

    @Test
    public void visitorMayKeepSourceBeyondBatchReuseAndFetchEnd() throws Exception {
        NativeLibrary.load(Path.of("."));
        try (var dir = FSDirectory.open(tmp.newFolder().toPath())) {
            try (var writer = new IndexWriter(dir, new IndexWriterConfig(new StandardAnalyzer()))) {
                for (int id = 0; id < 100; ++id) {
                    Document doc = new Document();
                    doc.add(new StoredField("_id", Uid.encodeId(Integer.toString(id))));
                    doc.add(new StoredField("_source", payload(id)));
                    writer.addDocument(doc);
                }
                writer.forceMerge(1);
            }
            var retained = new ArrayList<BytesReference>();
            var stats = new SearchStats();
            var readers = new NativeReaders();
            try (var raw = DirectoryReader.open(dir);
                 var wrapped = NativeStoredFieldsReader.wrap(raw, readers, stats, () -> true)) {
                assertTrue(readers.acquire(raw).handle() > 0);
                int[] plan = IntStream.range(0, 100).toArray();
                var fields = wrapped.storedFields();
                var visitor = new FieldsVisitor(true);
                NativeStoredFieldsReader.fetchStarted(false);
                try {
                    NativeStoredFieldsReader.prefetch(wrapped, plan, 0, plan.length, () -> false);
                    for (int id : plan) {
                        visitor.reset();
                        fields.document(id, visitor);
                        assertEquals(Integer.toString(id), visitor.id());
                        retained.add(visitor.source());
                    }
                    assertEquals(99, stats.batchedFetchCount());
                } finally {
                    NativeStoredFieldsReader.fetchEnded();
                }
                // Three 16 KiB values fit. The next batch should defer values,
                // but a custom visitor can still request the original bytes.
                NativeStoredFieldsReader.fetchStarted(false);
                try {
                    NativeStoredFieldsReader.prefetch(wrapped, plan, 0, plan.length, () -> false);
                    NativeDocumentBatch.deferValues();
                    for (int id : plan) {
                        var actual = new FieldsVisitor(id == 9);
                        fields.document(id, actual);
                        assertEquals(Integer.toString(id), actual.id());
                        if (id == 9) {
                            assertArrayEquals(payload(id), BytesReference.toBytes(actual.source()));
                        } else {
                            assertNull(actual.source());
                        }
                    }
                    assertEquals(199, stats.batchedFetchCount());
                    // Wrappers can implement only the streaming overload and stop early.
                    var callbacks = new ArrayList<String>();
                    fields.document(0, new FieldsVisitor(true) {
                        @Override public Status needsField(FieldInfo fi) {
                            callbacks.add(fi.name);
                            return fi.name.equals("_id") ? Status.NO : Status.YES;
                        }
                        @Override public void binaryField(FieldInfo fi, byte[] value) {
                            fail("must not bypass the streaming overload");
                        }
                        @Override public void binaryField(FieldInfo fi, StoredFieldDataInput value) throws IOException {
                            assertEquals("_source", fi.name);
                            assertEquals(16384, value.length());
                            callbacks.add("stream");
                        }
                    });
                    assertEquals(java.util.List.of("_id", "_source", "stream"), callbacks);
                    fields.document(1, new StoredFieldVisitor() {
                        @Override public Status needsField(FieldInfo fi) {
                            assertEquals("_id", fi.name);
                            return Status.STOP;
                        }
                    });
                } finally {
                    NativeStoredFieldsReader.fetchEnded();
                }
            }
            for (int id = 0; id < retained.size(); ++id) {
                assertArrayEquals(payload(id), BytesReference.toBytes(retained.get(id)));
            }
        }
    }
}
