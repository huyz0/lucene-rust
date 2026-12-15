package org.lucenerust.opensearch;

import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.util.Arrays;
import java.util.Random;
import org.apache.lucene.search.FieldDoc;
import org.apache.lucene.search.ScoreDoc;
import org.apache.lucene.search.TopDocs;
import org.apache.lucene.search.TotalHits;
import org.opensearch.action.search.QueryPhaseResultConsumer;
import org.opensearch.action.search.SearchPhaseContext;
import org.opensearch.action.search.SearchPhaseController;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.common.lucene.search.TopDocsAndMaxScore;
import org.opensearch.search.builder.SearchSourceBuilder;
import org.opensearch.search.query.QuerySearchResult;

/** Standalone JDK 25 experiment. No index, node or native library required. */
public final class CoordinatorProbeCheck {
    private static volatile Object sink;

    private static TopDocs docs(ScoreDoc... hits) {
        return new TopDocs(new TotalHits(hits.length, TotalHits.Relation.EQUAL_TO), hits);
    }

    private static void check(boolean ok) {
        if (!ok) {
            throw new AssertionError();
        }
    }

    private static void verifyProcessor() {
        var request = new SearchRequest().source(new SearchSourceBuilder().from(1).size(2));
        var controller = new SearchPhaseController(null, source -> null);
        var context = (SearchPhaseContext) java.lang.reflect.Proxy.newProxyInstance(
            SearchPhaseContext.class.getClassLoader(), new Class<?>[] {SearchPhaseContext.class},
            (proxy, method, args) -> switch (method.getName()) {
                case "getNumShards" -> 2;
                case "getRequest" -> request;
                default -> throw new AssertionError(method);
            });
        var processor = new CoordinatorProbe(null, null, false);
        var breaker = new org.opensearch.core.common.breaker.NoopCircuitBreaker("probe");
        try (var results = new QueryPhaseResultConsumer(request, Runnable::run, breaker, controller,
                null, null, 2, error -> { throw new AssertionError(error); })) {
            processor.process(results, context); // Partial results.
            for (int i = 0; i < 2; i++) {
                var result = new QuerySearchResult();
                result.setShardIndex(i);
                result.topDocs(new TopDocsAndMaxScore(docs(new ScoreDoc(1, 2), new ScoreDoc(3, 1)), 2), null);
                results.getAtomicArray().set(i, result);
            }
            processor.process(results, context);
            for (var shard : results.getAtomicArray().asList()) {
                var hits = shard.queryResult().topDocs().topDocs.scoreDocs;
                check(hits.length == 2 && hits[0].shardIndex == -1 && hits[1].shardIndex == -1);
            }
            results.getAtomicArray().get(0).queryResult().consumeTopDocs();
            processor.process(results, context); // Already reduced.
        }
    }

    private static void verify() {
        var original = docs(new ScoreDoc(4, 2), new ScoreDoc(6, 1));
        var shards = new TopDocs[] {
            CoordinatorProbe.copy(original, 0, 2),
            CoordinatorProbe.copy(docs(), 1, 2),
            CoordinatorProbe.copy(docs(new ScoreDoc(1, 2), new ScoreDoc(3, 1)), 2, 2)
        };
        var page = TopDocs.merge(1, 2, shards);
        check(page.totalHits.value() == 4 && page.scoreDocs.length == 2);
        check(page.scoreDocs[0].shardIndex == 2 && page.scoreDocs[0].doc == 1);
        check(page.scoreDocs[1].shardIndex == 0 && page.scoreDocs[1].doc == 6);
        check(original.scoreDocs[0].shardIndex == -1 && original.scoreDocs[0] != shards[0].scoreDocs[0]);
        check(CoordinatorProbe.copy(original, 0, 1) == null);
        check(CoordinatorProbe.copy(docs(new FieldDoc(1, 2, new Object[0])), 0, 1) == null);
        check(CoordinatorProbe.copy(docs(new ScoreDoc(1, Float.NaN)), 0, 1) == null);
        check(CoordinatorProbe.copy(docs(new ScoreDoc(-1, 1)), 0, 1) == null);
    }

    // Optimistic input cost only. Fixed width shard rows imply the shard ordinal.
    private static void pack(TopDocs[] shards, MemorySegment buffer) {
        long offset = 0;
        for (var shard : shards) {
            for (var hit : shard.scoreDocs) {
                buffer.set(ValueLayout.JAVA_INT, offset, hit.doc);
                buffer.set(ValueLayout.JAVA_FLOAT, offset + 4, hit.score);
                offset += 8;
            }
        }
        sink = buffer;
    }

    private static long median(Runnable op) {
        for (int i = 0; i < 10_000; i++) {
            op.run();
        }
        long[] times = new long[21];
        for (int i = 0; i < times.length; i++) {
            long start = System.nanoTime();
            for (int j = 0; j < 1000; j++) {
                op.run();
            }
            times[i] = (System.nanoTime() - start) / 1000;
        }
        Arrays.sort(times);
        return times[times.length / 2];
    }

    public static void main(String[] args) {
        verify();
        verifyProcessor();
        System.out.println("Checks passed. Median batch ns/op");
        Random random = new Random(42);
        for (int count : new int[] {2, 8, 32, 64}) {
            for (int k : new int[] {10, 100}) {
                TopDocs[] shards = new TopDocs[count];
                for (int s = 0; s < count; s++) {
                    ScoreDoc[] hits = new ScoreDoc[k];
                    for (int i = 0; i < k; i++) {
                        hits[i] = new ScoreDoc(i, k - i + random.nextFloat(), s);
                    }
                    shards[s] = docs(hits);
                }
                try (Arena arena = Arena.ofConfined()) {
                    var buffer = arena.allocate(8L * count * k, 8);
                    long merge = median(() -> sink = TopDocs.merge(0, k, shards));
                    long pack = median(() -> pack(shards, buffer));
                    check(buffer.get(ValueLayout.JAVA_INT, buffer.byteSize() - 8) == k - 1);
                    System.out.printf("shards=%d k=%d merge=%d pack=%d%n", count, k, merge, pack);
                }
            }
        }
    }
}
