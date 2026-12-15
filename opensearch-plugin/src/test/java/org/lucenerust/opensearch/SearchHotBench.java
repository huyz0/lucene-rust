/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import com.sun.management.ThreadMXBean;
import java.lang.management.ManagementFactory;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.concurrent.CyclicBarrier;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.Field;
import org.apache.lucene.document.StoredField;
import org.apache.lucene.document.StringField;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.index.Term;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.TermQuery;
import org.apache.lucene.store.FSDirectory;

/** Same on-disk segment for both engines. Supply a new index path once, then reuse it across JVMs. */
public final class SearchHotBench {
    private static final ThreadMXBean ALLOC = ManagementFactory.getPlatformMXBean(ThreadMXBean.class);
    private static final int DOCS = 16384;
    private static final int HITS = 100;
    private static final int ROUNDS = 7;
    private static final int[] NO_DOCS = new int[0];
    private static final float[] NO_SCORES = new float[0];

    private SearchHotBench() {}

    @FunctionalInterface
    interface Loop {
        long run(int iterations) throws Exception;
    }

    static void measure(String name, int threads, int total, int units, Loop loop) throws Exception {
        int iterations = total / threads;
        double[] ns = new double[ROUNDS];
        double[] bytes = new double[ROUNDS];
        try (var pool = Executors.newFixedThreadPool(threads)) {
            for (int round = -4; round < ROUNDS; round++) {
                long[] start = new long[1];
                var barrier = new CyclicBarrier(threads, () -> start[0] = System.nanoTime());
                var workers = new java.util.ArrayList<Future<long[]>>();
                for (int i = 0; i < threads; i++) {
                    workers.add(pool.submit(() -> {
                        barrier.await(30, TimeUnit.SECONDS);
                        long before = ALLOC.getCurrentThreadAllocatedBytes();
                        long sum = loop.run(iterations);
                        long end = System.nanoTime();
                        long used = ALLOC.getCurrentThreadAllocatedBytes() - before;
                        if (sum != (long) iterations * units) {
                            throw new AssertionError(name + " checksum " + sum);
                        }
                        return new long[] { end, used };
                    }));
                }
                long end = 0;
                long allocated = 0;
                for (var worker : workers) {
                    long[] result = worker.get();
                    end = Math.max(end, result[0]);
                    allocated += result[1];
                }
                if (round >= 0) {
                    ns[round] = (double) (end - start[0]) / total;
                    bytes[round] = (double) allocated / total;
                }
            }
        }
        Arrays.sort(ns);
        Arrays.sort(bytes);
        System.out.printf(java.util.Locale.ROOT, "%s,%d,%.1f,%.1f%n", name, threads, ns[ROUNDS / 2], bytes[ROUNDS / 2]);
    }

    public static void main(String[] args) throws Exception {
        NativeLibrary.load(Path.of(args[0]));
        if (!ALLOC.isThreadAllocatedMemorySupported() || !ALLOC.isThreadAllocatedMemoryEnabled()) {
            throw new IllegalStateException("JVM thread allocation tracking required");
        }
        try (var directory = FSDirectory.open(Path.of(args[1]))) {
            if (!DirectoryReader.indexExists(directory)) {
                try (var writer = new IndexWriter(directory, new IndexWriterConfig(new StandardAnalyzer()))) {
                    for (int i = 0; i < DOCS; i++) {
                        Document doc = new Document();
                        doc.add(new StringField("tag", (i & 1) == 0 ? "a" : "b", Field.Store.NO));
                        byte[] source = new byte[1024];
                        source[0] = (byte) i;
                        doc.add(new StoredField("_source", source));
                        writer.addDocument(doc);
                    }
                    writer.forceMerge(1);
                }
            }
            NativeReaders readers = new NativeReaders();
            SearchStats stats = new SearchStats();
            DirectoryReader raw = DirectoryReader.open(directory);
            try (DirectoryReader wrapped = NativeStoredFieldsReader.wrap(raw, readers, stats, () -> true)) {
                var acquired = readers.acquire(raw);
                if (acquired.fallbackReason() != null || raw.maxDoc() != DOCS || raw.leaves().size() != 1) {
                    throw new AssertionError(acquired);
                }
                IndexSearcher javaSearch = new IndexSearcher(raw);
                javaSearch.setQueryCache(null);
                var term = new TermQuery(new Term("tag", "a"));
                byte[] query = QueryEncoder.encode(term, f -> true).blob();
                int[] hits = new int[HITS];
                Arrays.setAll(hits, i -> i * 2);
                System.out.println("case,threads,wall_ns_per_op,jvm_bytes_per_op");
                boolean countsOnly = Boolean.getBoolean("search.countsOnly");
                int[] workers = countsOnly ? new int[] {1, 8, 32, 64} : new int[] {1, 32};
                int operations = countsOnly ? 65536 : 32768;
                for (int threads : workers) {
                    if (countsOnly || Boolean.getBoolean("search.probe")) {
                        measure("count_unscoped", threads, operations, DOCS / 2, n -> {
                            long[] counts = new long[3];
                            long sum = 0;
                            for (int i = 0; i < n; i++) {
                                int rc = NativeSearch.search(acquired.handle(), query, 0, 10000, NO_DOCS, NO_SCORES, counts);
                                if (rc != NativeBridge.OK || counts[2] != 0) {
                                    throw new AssertionError(rc);
                                }
                                sum += counts[1];
                            }
                            return sum;
                        });
                    }
                    if (!countsOnly && Boolean.getBoolean("search.probe")) {
                        for (int stride : new int[] {2, 64}) {
                            measure("document_stride" + stride, threads, 512, HITS, n -> {
                                long sum = 0;
                                for (int i = 0; i < n; i++) {
                                    for (int k = 0; k < HITS; k++) {
                                        int rc = NativeSearch.document(acquired.handle(), 0, k * stride, bytes -> {
                                            if (bytes.byteSize() != 1037) {
                                                throw new AssertionError(bytes.byteSize());
                                            }
                                        });
                                        if (rc != NativeBridge.OK) {
                                            throw new AssertionError(rc);
                                        }
                                        sum++;
                                    }
                                }
                                return sum;
                            });
                        }
                        continue;
                    }
                    measure("scope", threads, 32768, 1, n -> {
                        for (int i = 0; i < n; i++) {
                            NativeMemory.open(null, () -> false, "accelerated_search").close();
                        }
                        return n;
                    });
                    measure("java_count", threads, operations, DOCS / 2, n -> {
                        long sum = 0;
                        for (int i = 0; i < n; i++) {
                            sum += javaSearch.count(term);
                        }
                        return sum;
                    });
                    measure("native_count", threads, operations, DOCS / 2, n -> {
                        long sum = 0;
                        long[] counts = new long[3];
                        int[] docs = new int[0];
                        float[] scores = new float[0];
                        for (int i = 0; i < n; i++) {
                            var scope = NativeMemory.open(null, () -> false, "accelerated_search");
                            try {
                                int rc = NativeSearch.search(acquired.handle(), query, 0, 10000, docs, scores, counts);
                                if (rc != NativeBridge.OK || counts[2] != 0) {
                                    throw new AssertionError(rc);
                                }
                                sum += counts[1];
                            } finally {
                                scope.close();
                            }
                        }
                        return sum;
                    });
                    if (countsOnly) {
                        continue;
                    }
                    measure("native_term_df", threads, 32768, DOCS / 2, n -> {
                        long sum = 0;
                        for (int i = 0; i < n; i++) {
                            var scope = NativeMemory.open(null, () -> false, "accelerated_search");
                            try {
                                long[] counts = new long[4];
                                int rc = NativeHits.termHits(acquired.handle(), query, 0, term.getTerm(), NO_DOCS, NO_SCORES, counts);
                                if (rc != NativeBridge.OK) {
                                    throw new AssertionError(rc);
                                }
                                sum += counts[3];
                            } finally {
                                scope.close();
                            }
                        }
                        return sum;
                    });
                    measure("prefetch100", threads, 8192, 1, n -> {
                        for (int i = 0; i < n; i++) {
                            NativeStoredFieldsReader.prefetch(wrapped, hits, 0, hits.length, () -> false);
                        }
                        return n;
                    });
                    for (boolean nativeFetch : new boolean[] {false, true}) {
                        long before = stats.fetchCount();
                        measure(nativeFetch ? "native_fetch100" : "java_fetch100", threads, 512, HITS, n -> {
                            long sum = 0;
                            var fields = (nativeFetch ? wrapped : raw).storedFields();
                            for (int i = 0; i < n; i++) {
                                var scope = nativeFetch ? NativeMemory.open(null, () -> false, "accelerated_fetch") : null;
                                try {
                                    if (nativeFetch) {
                                        NativeStoredFieldsReader.prefetch(wrapped, hits, 0, HITS, () -> false);
                                    }
                                    for (int doc : hits) {
                                        var value = fields.document(doc).getBinaryValue("_source");
                                        if (value.length != 1024 || value.bytes[value.offset] != (byte) doc) {
                                            throw new AssertionError(doc);
                                        }
                                        sum++;
                                    }
                                } finally {
                                    if (scope != null) {
                                        scope.close();
                                    }
                                }
                            }
                            return sum;
                        });
                        long expected = nativeFetch ? (long) (ROUNDS + 4) * 512 * HITS : 0;
                        if (stats.fetchCount() - before != expected) {
                            throw new AssertionError("unexpected fetch fallback");
                        }
                    }
                }
            }
        }
    }
}
