/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.ArrayList;
import java.util.List;

import org.apache.lucene.index.LeafReaderContext;
import org.apache.lucene.search.CollectionTerminatedException;
import org.apache.lucene.search.Collector;
import org.apache.lucene.search.CollectorManager;
import org.apache.lucene.search.LeafCollector;
import org.apache.lucene.search.MatchAllDocsQuery;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.Scorable;
import org.apache.lucene.search.TermQuery;
import org.opensearch.core.tasks.TaskCancelledException;
import org.opensearch.search.aggregations.AggregatorFactory;
import org.opensearch.search.aggregations.NonGlobalAggCollectorManager;
import org.opensearch.search.aggregations.support.CoreValuesSourceType;
import org.opensearch.search.aggregations.support.ValuesSourceConfig;
import org.opensearch.search.internal.SearchContext;
import org.opensearch.search.query.ReduceableSearchResult;

/**
 * For collectors with shard-local state, native matching and scoring feed the
 * collector manager OpenSearch prepared. Keep one collector per original slice:
 * sampler cutoffs, join ordinals, script state and histogram reduction depend on it.
 */
final class NativeCollectorInput {
    // Standalone tree request in lucene-engine/src/agg_tree.rs.
    private static final byte AGG_MATCHES = 24;
    private static final String AGGS = "org.opensearch.search.aggregations.";
    private final SearchContext ctx;
    private final int[][] slices;
    private final List<LeafReaderContext> leaves;
    private final List<Collector> collectors = new ArrayList<>();
    private final List<ByteBuffer> matches = new ArrayList<>();
    private boolean scores;
    private org.opensearch.search.aggregations.InternalAggregations nativeResult;

    private NativeCollectorInput(SearchContext ctx, int[][] slices) {
        this.ctx = ctx;
        this.slices = slices;
        this.leaves = ctx.searcher().getIndexReader().leaves();
    }

    static NativeCollectorInput plan(SearchContext ctx, Query query) {
        if (ctx.aggregations() == null || ctx.size() != 0 || ctx.minimumScore() != null || ctx.parsedPostFilter() != null
            || ctx.terminateAfter() != SearchContext.DEFAULT_TERMINATE_AFTER || ctx.isStreamSearch() || NativeProfile.requested(ctx)
            || ctx.queryCollectorManagers().size() != 1 || !ctx.queryCollectorManagers().containsKey(NonGlobalAggCollectorManager.class)
            || !SearchFlags.of(ctx).enabled() || LiveDirectoryReader.find(ctx.searcher().getIndexReader()) != null
            || (ctx.getQueryShardContext() != null && ctx.getQueryShardContext().getStarTreeQueryContext() != null)) {
            return null;
        }
        Query root = SearchSupport.unwrapShortcut(query);
        // Cap even a fully scored result at 32 MiB plus the leaf headers.
        if (!(root instanceof MatchAllDocsQuery || root instanceof TermQuery)
            || ctx.searcher().getIndexReader().maxDoc() > (1 << 22)) {
            return null;
        }
        AggregatorFactory[] factories = ctx.aggregations().factories().getFactories();
        if (factories.length != 1 || !supported(factories[0])) {
            return null;
        }
        int[][] slices = NativeAggregations.slices(ctx);
        return slices == null ? null : new NativeCollectorInput(ctx, slices);
    }

    private static boolean supported(AggregatorFactory factory) {
        return switch (factory.getClass().getName()) {
            case AGGS + "bucket.histogram.AutoDateHistogramAggregatorFactory",
                AGGS + "bucket.histogram.VariableWidthHistogramAggregatorFactory",
                AGGS + "matrix.stats.MatrixStatsAggregatorFactory",
                AGGS + "metrics.ScriptedMetricAggregatorFactory",
                AGGS + "bucket.sampler.SamplerAggregatorFactory",
                AGGS + "bucket.sampler.DiversifiedAggregatorFactory",
                "org.opensearch.join.aggregations.ChildrenAggregatorFactory",
                "org.opensearch.join.aggregations.ParentAggregatorFactory" -> true;
            case AGGS + "bucket.terms.TermsAggregatorFactory" -> scriptedTerms(factory);
            default -> false;
        };
    }

    private static boolean scriptedTerms(AggregatorFactory factory) {
        try {
            return NativeAggregationTree.get(factory, "config") instanceof ValuesSourceConfig config
                && config.fieldContext() == null && config.script() != null && config.valueSourceType() == CoreValuesSourceType.BYTES;
        } catch (ReflectiveOperationException e) {
            return false;
        }
    }

    boolean match(long handle, byte[] blob) throws IOException {
        nativeResult = NativeShard.run(ctx, handle, blob);
        if (nativeResult != null) {
            return true;
        }
        var manager = ctx.queryCollectorManagers().get(NonGlobalAggCollectorManager.class);
        for (int i = 0; i < Math.max(1, slices.length); i++) {
            Collector collector = manager.newCollector();
            scores |= collector.scoreMode().needsScores();
            collectors.add(collector);
        }
        byte[][] result = new byte[1][];
        int rc = NativeSearch.aggregateTree(handle, blob, new byte[] { 1, AGG_MATCHES, (byte) (scores ? 1 : 0), 0 }, false, result);
        if (rc != NativeBridge.OK) {
            NativeMemory.check(rc);
            return false;
        }
        ByteBuffer in = ByteBuffer.wrap(result[0]).order(ByteOrder.LITTLE_ENDIAN);
        for (LeafReaderContext leaf : leaves) {
            int max = leaf.reader().maxDoc();
            if (in.remaining() < (scores ? 8 : 4) || in.getInt() != max) {
                return false;
            }
            int count = scores ? in.getInt() : (max + 63) / 64;
            if (count < 0 || count > max || count > in.remaining() / Long.BYTES) {
                return false;
            }
            int bytes = count * Long.BYTES;
            matches.add(in.slice(in.position(), bytes).order(ByteOrder.LITTLE_ENDIAN));
            in.position(in.position() + bytes);
        }
        return !in.hasRemaining();
    }

    @SuppressWarnings("unchecked")
    boolean collect() throws IOException {
        if (nativeResult != null) {
            NativeAggregations.consumeBuckets(ctx, nativeResult);
            ctx.queryResult().aggregations(nativeResult);
            return false;
        }
        for (int i = 0; i < collectors.size(); i++) {
            Collector collector = collectors.get(i);
            if (slices.length == 0) {
                for (var leaf : leaves) {
                    collectLeaf(collector, leaf);
                }
            } else {
                for (int ordinal : slices[i]) {
                    collectLeaf(collector, leaves.get(ordinal));
                }
            }
            // Concurrent reduction finalizes empty readers itself.
            if (leaves.isEmpty() == false || ctx.shouldUseConcurrentSearch() == false) {
                ctx.bucketCollectorProcessor().processPostCollection(collector);
            }
        }
        var manager = (CollectorManager<Collector, ReduceableSearchResult>)
            ctx.queryCollectorManagers().get(NonGlobalAggCollectorManager.class);
        manager.reduce(ctx.shouldUseConcurrentSearch() ? collectors : List.of()).reduce(ctx.queryResult());
        return true;
    }

    private static final class Score extends Scorable {
        float value;

        @Override
        public float score() {
            return value;
        }
    }

    private void collectLeaf(Collector collector, LeafReaderContext leaf) throws IOException {
        LeafCollector sink;
        try {
            sink = collector.getLeafCollector(leaf);
        } catch (CollectionTerminatedException done) {
            return;
        }
        Score score = new Score();
        sink.setScorer(score);
        ByteBuffer in = matches.get(leaf.ord);
        int base = 0;
        try {
            while (in.hasRemaining()) {
                if ((in.position() & 4095) == 0 && ctx.isCancelled()) {
                    throw new TaskCancelledException("cancelled during aggregation collection");
                }
                if (scores) {
                    int doc = in.getInt();
                    score.value = in.getFloat();
                    sink.collect(doc);
                } else {
                    for (long bits = in.getLong(); bits != 0; bits &= bits - 1) {
                        sink.collect(base + Long.numberOfTrailingZeros(bits));
                    }
                    base += Long.SIZE;
                }
            }
        } catch (CollectionTerminatedException done) {
            // No more documents wanted in this leaf.
        }
        sink.finish();
    }
}
