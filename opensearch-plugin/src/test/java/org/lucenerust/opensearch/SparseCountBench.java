/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.ValueLayout;
import java.lang.invoke.MethodHandle;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.concurrent.Executors;
import java.util.concurrent.Phaser;
import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.apache.lucene.document.Document;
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

/** Separate processes for index creation, Java, native and instrumented native measurements. */
public final class SparseCountBench {
    static final int DOCS = 1 << 20;
    static final int SEGMENTS = 16;

    private SparseCountBench() {}

    static Document document(int i) {
        var doc = new Document();
        if (i % 997 == 0) {
            doc.add(new StringField("tag", "a", Field.Store.NO));
        }
        if (i % 509 == 0 || i % (997 * 8) == 0) {
            doc.add(new StringField("group", "x", Field.Store.NO));
        }
        doc.add(new LongPoint("price", (i * 7919L) & (DOCS - 1)));
        return doc;
    }

    static Map<String, Query> shapes() {
        var cases = new LinkedHashMap<String, Query>();
        Query a = new TermQuery(new Term("tag", "a"));
        Query x = new TermQuery(new Term("group", "x"));
        cases.put("and", new BooleanQuery.Builder().add(a, Occur.MUST).add(x, Occur.FILTER).build());
        cases.put("or", new BooleanQuery.Builder().add(a, Occur.SHOULD).add(x, Occur.SHOULD).build());
        cases.put("exclude", new BooleanQuery.Builder().add(a, Occur.MUST).add(x, Occur.MUST_NOT).build());
        cases.put("range32", LongPoint.newRangeQuery("price", 532310, 532341));
        cases.put("range1024", LongPoint.newRangeQuery("price", 532310, 533333));
        Query range = LongPoint.newRangeQuery("price", 0, 4095);
        cases.put("term_range", new BooleanQuery.Builder().add(a, Occur.MUST).add(range, Occur.FILTER).build());
        return cases;
    }

    static int count(long handle, byte[] query, long[] result) {
        var scope = NativeMemory.open(null, () -> false, "accelerated_search");
        try {
            int rc = NativeSearch.search(handle, query, 0, Long.MAX_VALUE, null, null, result);
            if (rc != NativeBridge.OK || result[2] != 0) {
                throw new AssertionError(rc);
            }
            return Math.toIntExact(result[1]);
        } finally {
            scope.close();
        }
    }

    private static long read(MethodHandle probe, int key) {
        try {
            return (long) probe.invokeExact(key);
        } catch (Throwable e) {
            throw new AssertionError(e);
        }
    }

    static void allocations(int threads, long handle, String name, byte[] query, int expected) throws Exception {
        MethodHandle probe = NativeCall.bind("ffi_sparse_bench_probe",
            FunctionDescriptor.of(ValueLayout.JAVA_LONG, ValueLayout.JAVA_INT));
        var barrier = new Phaser(threads);
        try (var pool = Executors.newFixedThreadPool(threads)) {
            var futures = new java.util.ArrayList<java.util.concurrent.Future<long[]>>();
            for (int j = 0; j < threads; j++) {
                futures.add(pool.submit(() -> {
                    long[] result = new long[3];
                    long calls = 0, bytes = 0, peak = 0;
                    barrier.arriveAndAwaitAdvance();
                    for (int i = -16; i < 64; i++) {
                        read(probe, 0);
                        if (count(handle, query, result) != expected) {
                            throw new AssertionError(name);
                        }
                        if (i >= 0) {
                            calls += read(probe, 1);
                            bytes += read(probe, 2);
                            peak = Math.max(peak, read(probe, 3));
                        }
                    }
                    return new long[] {calls, bytes, peak};
                }));
            }
            long calls = 0, bytes = 0, peak = 0;
            for (var f : futures) {
                long[] counters = f.get();
                calls += counters[0];
                bytes += counters[1];
                peak = Math.max(peak, counters[2]);
            }
            System.out.printf(java.util.Locale.ROOT, "%s,%d,%.2f,%.2f,%d%n",
                name, threads, calls / (64.0 * threads), bytes / (64.0 * threads), peak);
        }
    }

    public static void main(String[] args) throws Exception {
        String mode = args[0];
        Path root = Path.of(args[1]);
        int threads = Integer.parseInt(args[2]);
        boolean build = mode.equals("build");
        boolean nativeRun = mode.equals("native") || mode.equals("alloc");
        if (nativeRun) {
            NativeLibrary.load(Path.of("."));
            if (NativeLimits.queryCacheSetBudget(0) != NativeBridge.OK) {
                throw new AssertionError("native cache budget");
            }
        } else if (!build && !mode.equals("java")) {
            throw new IllegalArgumentException(mode);
        }
        try (var dir = FSDirectory.open(root.resolve("index"))) {
            if (build && !DirectoryReader.indexExists(dir)) {
                var config = new IndexWriterConfig(new StandardAnalyzer()).setMergePolicy(NoMergePolicy.INSTANCE);
                try (var writer = new IndexWriter(dir, config)) {
                    for (int i = 0; i < DOCS; i++) {
                        writer.addDocument(document(i));
                        if ((i + 1) % (DOCS / SEGMENTS) == 0) {
                            writer.commit();
                        }
                    }
                }
            }
            try (var raw = DirectoryReader.open(dir)) {
                if (raw.numDocs() != DOCS || raw.leaves().size() != SEGMENTS) {
                    throw new AssertionError(raw);
                }
                var searcher = new IndexSearcher(raw);
                searcher.setQueryCache(null);
                long handle = nativeRun ? new NativeReaders().acquire(raw).handle() : 0;
                if (nativeRun && handle <= 0) {
                    throw new AssertionError("native reader unavailable");
                }
                for (var entry : shapes().entrySet()) {
                    String name = entry.getKey();
                    if (!build && !name.equals(System.getProperty("search.case", name))) {
                        continue;
                    }
                    Query query = entry.getValue();
                    Path oracle = root.resolve(name + ".count");
                    if (build) {
                        int hits = searcher.count(query);
                        Files.writeString(oracle, Integer.toString(hits));
                        System.out.println(name + " " + hits);
                        continue;
                    }
                    int expected = Integer.parseInt(Files.readString(oracle));
                    byte[] blob = nativeRun ? QueryEncoder.encode(query, f -> true).blob() : null;
                    if (mode.equals("alloc")) {
                        allocations(threads, handle, name, blob, expected);
                        continue;
                    }
                    int total = Integer.getInteger("search.iterations", 512);
                    if (total < threads || total % threads != 0) {
                        throw new IllegalArgumentException("iterations must be a positive multiple of workers");
                    }
                    SearchHotBench.measure(name, threads, total, expected, n -> {
                        long[] result = new long[3];
                        long sum = 0;
                        for (int i = 0; i < n; i++) {
                            int hits = nativeRun ? count(handle, blob, result) : searcher.count(query);
                            if (hits != expected) {
                                throw new AssertionError(name + " " + hits + " vs " + expected);
                            }
                            sum += hits;
                        }
                        return sum;
                    });
                }
            }
        }
    }
}
