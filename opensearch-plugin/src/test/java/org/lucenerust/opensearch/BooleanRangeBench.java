/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.nio.file.Path;
import java.util.LinkedHashMap;
import java.util.Map;
import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.Field;
import org.apache.lucene.document.LongPoint;
import org.apache.lucene.document.StringField;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.index.Term;
import org.apache.lucene.search.BooleanClause.Occur;
import org.apache.lucene.search.BooleanQuery;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.TermQuery;
import org.apache.lucene.store.FSDirectory;

/** Exact counts on the same Java-written segment, including the native request scope. */
public final class BooleanRangeBench {
    private static final int DOCS = 16384;

    private BooleanRangeBench() {}

    static Document document(int id) {
        Document doc = new Document();
        doc.add(new StringField("tag", (id & 1) == 0 ? "a" : "b", Field.Store.NO));
        doc.add(new StringField("group", id % 3 == 0 ? "x" : "y", Field.Store.NO));
        doc.add(new LongPoint("price", (id * 7919) & (DOCS - 1)));
        return doc;
    }

    static Map<String, Query> shapes() {
        var queries = new LinkedHashMap<String, Query>();
        Query a = new TermQuery(new Term("tag", "a"));
        Query x = new TermQuery(new Term("group", "x"));
        Query range = LongPoint.newRangeQuery("price", 2077, 10318);
        queries.put("and", new BooleanQuery.Builder().add(a, Occur.MUST).add(x, Occur.FILTER).build());
        queries.put("or", new BooleanQuery.Builder().add(a, Occur.SHOULD).add(x, Occur.SHOULD).build());
        queries.put("exclude", new BooleanQuery.Builder().add(a, Occur.MUST).add(x, Occur.MUST_NOT).build());
        queries.put("range_narrow", LongPoint.newRangeQuery("price", 3250, 3281));
        queries.put("range_wide", range);
        queries.put("term_range", new BooleanQuery.Builder().add(a, Occur.MUST).add(range, Occur.FILTER).build());
        return queries;
    }

    public static void main(String[] args) throws Exception {
        NativeLibrary.load(Path.of(args[0]));
        if (NativeLimits.queryCacheSetBudget(0) != NativeBridge.OK) {
            throw new AssertionError("cannot disable the native query cache");
        }
        try (var dir = FSDirectory.open(Path.of(args[1]))) {
            if (!DirectoryReader.indexExists(dir)) {
                try (var writer = new IndexWriter(dir, new IndexWriterConfig(new StandardAnalyzer()))) {
                    for (int i = 0; i < DOCS; i++) {
                        writer.addDocument(document(i));
                    }
                    writer.forceMerge(1);
                }
            }
            try (var raw = DirectoryReader.open(dir)) {
                var acquired = new NativeReaders().acquire(raw);
                if (acquired.fallbackReason() != null || raw.numDocs() != DOCS || raw.leaves().size() != 1) {
                    throw new AssertionError(acquired);
                }
                var searcher = new IndexSearcher(raw);
                searcher.setQueryCache(null);
                System.out.println("case,threads,wall_ns_per_op,jvm_bytes_per_op");
                int total = Integer.getInteger("search.iterations", 1024);
                for (int threads : new int[] {1, 8, 32, 64}) {
                    for (var entry : shapes().entrySet()) {
                        Query query = entry.getValue();
                        int expected = searcher.count(query);
                        byte[] blob = QueryEncoder.encode(query, f -> true).blob();
                        if (expected == 0 || blob == null) {
                            throw new AssertionError(query);
                        }
                        SearchHotBench.measure("java_" + entry.getKey(), threads, total, expected, n -> {
                            long sum = 0;
                            for (int i = 0; i < n; i++) {
                                sum += searcher.count(query);
                            }
                            return sum;
                        });
                        SearchHotBench.measure("native_" + entry.getKey(), threads, total, expected, n -> {
                            long sum = 0;
                            long[] counts = new long[3];
                            for (int i = 0; i < n; i++) {
                                var scope = NativeMemory.open(null, () -> false, "accelerated_search");
                                try {
                                    int rc = NativeSearch.search(acquired.handle(), blob, 0, Long.MAX_VALUE, null, null, counts);
                                    if (rc != NativeBridge.OK || counts[2] != 0 || counts[1] != expected) {
                                        throw new AssertionError(query + " rc=" + rc + " count=" + counts[1] + " expected=" + expected);
                                    }
                                    sum += counts[1];
                                } finally {
                                    scope.close();
                                }
                            }
                            return sum;
                        });
                    }
                }
            }
        }
    }
}
