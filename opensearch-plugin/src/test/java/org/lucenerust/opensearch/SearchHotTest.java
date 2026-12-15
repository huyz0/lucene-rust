/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.concurrent.atomic.AtomicInteger;
import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.Field;
import org.apache.lucene.document.StoredField;
import org.apache.lucene.document.StringField;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.index.NoMergePolicy;
import org.apache.lucene.index.Term;
import org.apache.lucene.search.TermQuery;
import org.apache.lucene.store.FSDirectory;
import org.apache.lucene.util.IOUtils;
import org.junit.BeforeClass;
import org.junit.Test;

import static org.junit.Assert.assertArrayEquals;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;
import static org.junit.Assert.fail;

public class SearchHotTest {
    @BeforeClass
    public static void load() {
        NativeLibrary.load(Path.of("."));
    }

    @Test
    public void genericCountsAndChunkHitsRespectReaderChanges() throws Exception {
        Path path = Files.createTempDirectory("search-hot-refresh");
        try (var dir = FSDirectory.open(path)) {
            var config = new IndexWriterConfig(new StandardAnalyzer()).setMergePolicy(NoMergePolicy.INSTANCE);
            try (var writer = new IndexWriter(dir, config)) {
                for (int i = 0; i < 128; i++) {
                    var doc = new Document();
                    doc.add(new StringField("id", Integer.toString(i), Field.Store.NO));
                    doc.add(new StringField("tag", i % 2 == 0 ? "a" : "b", Field.Store.NO));
                    doc.add(new StoredField("value", i));
                    writer.addDocument(doc);
                    if (i == 63) {
                        writer.commit();
                    }
                }
                for (boolean deleted : new boolean[] {false, true}) {
                    if (deleted) {
                        writer.deleteDocuments(new Term("id", "2"));
                    }
                    writer.commit();
                    var readers = new NativeReaders();
                    var stats = new SearchStats();
                    var raw = DirectoryReader.open(dir);
                    try (var wrapped = NativeStoredFieldsReader.wrap(raw, readers, stats, () -> true)) {
                        var acquired = readers.acquire(raw);
                        assertNull(acquired.fallbackReason());
                        var searcher = new org.apache.lucene.search.IndexSearcher(raw);
                        for (String tag : new String[] {"a", "absent"}) {
                            var term = new TermQuery(new Term("tag", tag));
                            int expected = searcher.count(term);
                            byte[] query = QueryEncoder.encode(term, f -> true).blob();
                            for (long limit : new long[] {0, 62, 63, 64, Long.MAX_VALUE}) {
                                long[] counts = new long[3];
                                assertEquals(NativeBridge.OK, NativeSearch.search(acquired.handle(), query, 0, limit, null, null, counts));
                                assertArrayEquals(new long[] {0, limit == 0 ? -1 : expected, limit > 0 && expected > limit ? 1 : 0}, counts);
                            }
                        }
                        var fields = wrapped.storedFields();
                        int[] ids = {0, 1, 3, 4, 3, 64, 65, 67, 68, 0, 1, 3};
                        for (int id : ids) {
                            assertEquals(id, fields.document(id).getField("value").numericValue().intValue());
                        }
                        assertEquals(ids.length, stats.fetchCount());
                    }
                }
            }
        } finally {
            IOUtils.rm(path);
        }
    }

    @Test
    public void nestedScopesAndRepeatedClose() {
        var outer = NativeMemory.open(null, () -> false, "accelerated_search");
        try {
            try (var inner = NativeMemory.open(null, () -> false, "accelerated_fetch")) {
                assertTrue(inner.registered);
                assertTrue(outer.registered);
            }
            assertTrue(outer.registered);
            NativeMemory.open(null, () -> false, "other").close();
        } finally {
            outer.close();
        }
        outer.close();
        assertFalse(outer.registered);
    }

    @Test
    public void termSlicesAndPrefetchWindows() throws Exception {
        Path path = Files.createTempDirectory("search-hot-test");
        try (var dir = FSDirectory.open(path)) {
            var config = new IndexWriterConfig(new StandardAnalyzer()).setMergePolicy(NoMergePolicy.INSTANCE);
            try (var writer = new IndexWriter(dir, config)) {
                for (int i = 0; i < 12; i++) {
                    var doc = new Document();
                    doc.add(new StringField("tag", i % 2 == 0 ? "a" : "b", Field.Store.NO));
                    doc.add(new StoredField("value", i));
                    writer.addDocument(doc);
                    if (i == 5) {
                        writer.commit();
                    }
                }
            }
            var readers = new NativeReaders();
            var stats = new SearchStats();
            var raw = DirectoryReader.open(dir);
            try (var wrapped = NativeStoredFieldsReader.wrap(raw, readers, stats, () -> true)) {
                assertEquals(2, raw.leaves().size());
                var acquired = readers.acquire(raw);
                assertNull(acquired.fallbackReason());
                for (boolean sliced : new boolean[] {false, true}) {
                    Term term = new Term("tag", "a");
                    if (sliced) {
                        term.bytes().bytes = new byte[] {'x', 'a', 'z'};
                        term.bytes().offset = 1;
                    }
                    byte[] blob = QueryEncoder.encode(new TermQuery(term), f -> true).blob();
                    for (int n : new int[] {0, 3}) {
                        long[] counts = new long[4];
                        int[] ids = new int[n];
                        assertEquals(NativeBridge.OK, NativeHits.termHits(acquired.handle(), blob, n, term, ids, new float[n], counts));
                        assertEquals(6, counts[3]);
                        assertEquals(n, counts[0]);
                        if (n != 0) {
                            assertArrayEquals(new int[] {0, 2, 4}, ids);
                        }
                    }
                }
                for (int[] docs : new int[][] {{-1, 1, 1, 4, -1}, {-1, 3, 2, 1, -1}, {-1, 9, 0, 7, -1}}) {
                    int[] original = docs.clone();
                    NativeStoredFieldsReader.prefetch(wrapped, docs, 1, 3, () -> false);
                    assertArrayEquals(original, docs);
                    var fields = wrapped.storedFields();
                    for (int i = 1; i < 4; i++) {
                        assertEquals(docs[i], fields.document(docs[i]).getField("value").numericValue().intValue());
                    }
                }
                assertEquals(9, stats.fetchCount());
                assertEquals(0, stats.batchedFetchCount());
                var fields = wrapped.storedFields();
                AtomicInteger plans = new AtomicInteger();
                int[] lateIds = new int[3];
                NativeStoredFieldsReader.fetchStarted(false);
                try {
                    NativeDocumentBatch.defer(() -> {
                        plans.incrementAndGet();
                        NativeStoredFieldsReader.prefetch(wrapped, lateIds, 0, 3, () -> false);
                    });
                    // An inner fetch must neither consume nor forget the pending outer plan.
                    NativeStoredFieldsReader.fetchStarted(false);
                    try {
                        assertFalse(NativeStoredFieldsReader.outerFetch());
                        assertEquals(4, fields.document(4).getField("value").numericValue().intValue());
                    } finally {
                        NativeStoredFieldsReader.fetchEnded();
                    }
                    assertTrue(NativeStoredFieldsReader.outerFetch());
                    assertEquals(0, plans.get());
                    lateIds[1] = 1;
                    lateIds[2] = 2;
                    for (int id : lateIds) {
                        assertEquals(id, fields.document(id).getField("value").numericValue().intValue());
                    }
                    assertEquals(1, plans.get());
                    assertEquals(3, stats.batchedFetchCount());
                    assertEquals(13, stats.fetchCount());
                } finally {
                    NativeStoredFieldsReader.fetchEnded();
                }
                NativeStoredFieldsReader.fetchStarted(false);
                try {
                    NativeDocumentBatch.defer(() -> fail("stale plan"));
                } finally {
                    NativeStoredFieldsReader.fetchEnded();
                }
                NativeStoredFieldsReader.fetchStarted(false);
                try {
                    assertEquals(1, fields.document(1).getField("value").numericValue().intValue());
                    assertEquals(3, stats.batchedFetchCount());
                } finally {
                    NativeStoredFieldsReader.fetchEnded();
                }
                int[] many = new int[NativeStoredFieldsReader.PREFETCH_BATCH + 1];
                Arrays.fill(many, 1);
                AtomicInteger polls = new AtomicInteger();
                NativeStoredFieldsReader.prefetch(wrapped, many, 0, many.length, () -> polls.incrementAndGet() == 3);
                assertEquals(3, polls.get());
            }
        } finally {
            IOUtils.rm(path);
        }
    }
}
