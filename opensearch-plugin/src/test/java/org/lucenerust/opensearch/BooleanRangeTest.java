/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.apache.lucene.document.Field;
import org.apache.lucene.document.LongPoint;
import org.apache.lucene.document.StringField;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.index.NoMergePolicy;
import org.apache.lucene.index.Term;
import org.apache.lucene.search.BooleanClause.Occur;
import org.apache.lucene.search.BooleanQuery;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.TermQuery;
import org.apache.lucene.store.FSDirectory;
import org.apache.lucene.util.IOUtils;
import org.junit.Test;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNull;

public class BooleanRangeTest {
    @Test
    public void exactCountsAcrossPartialWindowsAndDeletes() throws Exception {
        NativeLibrary.load(Path.of("."));
        Path path = Files.createTempDirectory("boolean-range");
        try (var dir = FSDirectory.open(path)) {
            var config = new IndexWriterConfig(new StandardAnalyzer()).setMergePolicy(NoMergePolicy.INSTANCE);
            try (var writer = new IndexWriter(dir, config)) {
                for (int i = 0; i < 9221; i++) {
                    var doc = BooleanRangeBench.document(i);
                    doc.add(new StringField("id", Integer.toString(i), Field.Store.NO));
                    doc.add(new LongPoint("signed", i - 4600L));
                    doc.add(new LongPoint("multi", i % 7));
                    doc.add(new LongPoint("multi", i % 11));
                    writer.addDocument(doc);
                    if (i == 4096) {
                        writer.commit();
                    }
                }
                for (boolean deleted : new boolean[] {false, true}) {
                    if (deleted) {
                        for (int id : new int[] {0, 4095, 4096, 4098, 8192}) {
                            writer.deleteDocuments(new Term("id", Integer.toString(id)));
                        }
                    }
                    writer.commit();
                    try (var reader = DirectoryReader.open(dir)) {
                        assertEquals(2, reader.leaves().size());
                        compare(reader);
                    }
                }
            }
        } finally {
            IOUtils.rm(path);
        }
    }

    private static void compare(DirectoryReader reader) throws Exception {
        var searcher = new IndexSearcher(reader);
        searcher.setQueryCache(null);
        var acquired = new NativeReaders().acquire(reader);
        assertNull(acquired.fallbackReason());
        var queries = new ArrayList<>(BooleanRangeBench.shapes().values());
        Query a = new TermQuery(new Term("tag", "a"));
        Query x = new TermQuery(new Term("group", "x"));
        for (Occur occur : new Occur[] {Occur.MUST, Occur.FILTER}) {
            for (Query other : new Query[] {x, new TermQuery(new Term("id", "4")), new TermQuery(new Term("tag", "missing"))}) {
                queries.add(new BooleanQuery.Builder().add(a, occur).add(other, occur).build());
                queries.add(new BooleanQuery.Builder().add(a, occur).add(other, Occur.MUST_NOT).build());
            }
        }
        for (int minimum : new int[] {1, 2}) {
            queries.add(new BooleanQuery.Builder().add(a, Occur.SHOULD).add(x, Occur.SHOULD).setMinimumNumberShouldMatch(minimum).build());
        }
        for (String field : new String[] {"signed", "multi"}) {
            for (long[] bounds : new long[][] {{-513, 1027}, {-1, 0}, {3, 3}, {0, 7}, {20000, 30000}, {Long.MIN_VALUE, Long.MAX_VALUE}}) {
                Query range = LongPoint.newRangeQuery(field, bounds[0], bounds[1]);
                queries.add(range);
                queries.add(new BooleanQuery.Builder().add(range, Occur.FILTER).add(a, Occur.FILTER).build());
            }
        }
        for (Query query : queries) {
            int expected = searcher.count(query);
            byte[] blob = QueryEncoder.encode(query, f -> true).blob();
            for (long limit : new long[] {Long.MAX_VALUE, Math.max(1, expected)}) {
                long[] counts = new long[3];
                assertEquals(query.toString(), NativeBridge.OK, NativeSearch.search(acquired.handle(), blob, 0, limit, null, null, counts));
                assertEquals(query.toString(), expected, counts[1]);
                assertEquals(query.toString(), 0, counts[2]);
            }
        }
    }
}
