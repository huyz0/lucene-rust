/*
 * SPDX-License-Identifier: Apache-2.0
 */
package org.lucenerust.opensearch;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import org.apache.lucene.index.IndexReader;
import org.apache.lucene.index.LeafReaderContext;
import org.apache.lucene.search.BooleanClause;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.IndexSearcher.LeafReaderContextPartition;
import org.apache.lucene.search.IndexSearcher.LeafSlice;
import org.opensearch.cluster.service.ClusterService;
import org.opensearch.common.settings.ClusterSettings;
import org.opensearch.common.settings.Settings;
import org.opensearch.index.query.QueryBuilder;
import org.opensearch.index.query.QueryBuilderVisitor;
import org.opensearch.search.SearchService;

/**
 * A concurrent segment search's slices ({@code IndexSearcher.LeafSlice}, intra-segment partitions
 * included) in the form {@code ffi_jvm_reader_search_sliced} reads. The search action hands over
 * its searcher's own ({@link #encode(LeafSlice[])}); the direct search, which has no search
 * context, plans them as OpenSearch would ({@link #plan}).
 */
final class SearchSlices {
    private SearchSlices() {}

    /**
     * The slices OpenSearch's {@code ContextIndexSearcher} would give a plain search of
     * {@code query} over {@code reader}: concurrent segment search in mode {@code all}, or in
     * {@code auto} (the default) for a query that supports intra-segment search, the target
     * slice count ({@code DefaultSearchContext.getTargetMaxSliceCount}), and whether the request
     * may split a segment ({@code evaluateRequestShouldUseIntraSegmentSearch}: partition strategy
     * not {@code segment}, every query builder supporting intra-segment search), laid out by
     * {@code MaxTargetSliceSupplier}, or Lucene's own slicer for a target of 0. Null when that is one
     * slice of whole segments, which the sequential search answers alike. Plugins'
     * {@code ConcurrentSearchRequestDecider}s are not asked: they matter only in mode {@code auto},
     * where this slices only span queries, which no installed decider (k-NN, neural) has a view on;
     * {@code terminate_after} never reaches the direct path.
     */
    static byte[] plan(ClusterService cluster, Settings index, IndexReader reader, QueryBuilder query) {
        ClusterSettings c = cluster.getClusterSettings();
        Settings clusterLevel = cluster.state().metadata().settings();
        String mode = DirectAggs.concurrentMode(index, clusterLevel, cluster.getSettings());
        if (mode == null) {
            mode = DirectAggs.slicing(cluster.getSettings(), clusterLevel, index) ? "auto" : "none";
        }
        String strategy = index.get("index.search.concurrent_segment_search.partition_strategy", c.get(SearchService.CONCURRENT_SEGMENT_SEARCH_PARTITION_STRATEGY));
        // DefaultSearchContext.evaluateAutoMode without aggregations: concurrent when the query
        // supports intra-segment search (span_near, span_term) and the strategy may split.
        boolean concurrent = switch (mode) {
            case "all" -> true;
            case "auto" -> strategy.equals("segment") == false && query != null && query.supportsIntraSegmentSearch();
            default -> false;
        };
        if (concurrent == false) {
            return null;
        }
        int target = index.getAsInt("index.search.concurrent.max_slice_count", c.get(SearchService.CONCURRENT_SEGMENT_SEARCH_TARGET_MAX_SLICE_COUNT_SETTING));
        List<LeafReaderContext> leaves = reader.leaves();
        if (target == 1 || leaves.isEmpty()) {
            return null;
        }
        if (target == 0) {
            // IndexSearcher.slices(leaves): its default documents and segments per slice.
            return encode(IndexSearcher.slices(leaves, 250_000, 5, false));
        }
        boolean intra = strategy.equals("segment") == false && query != null && intraSegment(query);
        List<LeafReaderContextPartition> parts = new ArrayList<>();
        if (intra && strategy.equals("force")) {
            for (LeafReaderContext leaf : leaves) {
                split(parts, leaf, Math.min(target, leaf.reader().maxDoc()));
            }
        } else if (intra) {
            int min = index.getAsInt("index.search.concurrent_segment_search.partition_min_segment_size", c.get(SearchService.CONCURRENT_SEGMENT_SEARCH_PARTITION_MIN_SEGMENT_SIZE));
            long total = 0;
            for (LeafReaderContext leaf : leaves) {
                total += leaf.reader().maxDoc();
            }
            long perPartition = (total + target - 1) / target;
            for (LeafReaderContext leaf : leaves) {
                int size = leaf.reader().maxDoc();
                split(parts, leaf, size > perPartition && size >= min ? (int) Math.min((size + perPartition - 1) / perPartition, target) : 1);
            }
        } else {
            for (LeafReaderContext leaf : leaves) {
                parts.add(LeafReaderContextPartition.createForEntireSegment(leaf));
            }
        }
        return encode(distribute(parts, target));
    }

    /** {@code MaxTargetSliceSupplier.addPartitions}. */
    private static void split(List<LeafReaderContextPartition> parts, LeafReaderContext leaf, int n) {
        if (n < 2) {
            parts.add(LeafReaderContextPartition.createForEntireSegment(leaf));
            return;
        }
        int size = leaf.reader().maxDoc();
        int step = size / n;
        for (int i = 0; i < n; i++) {
            parts.add(LeafReaderContextPartition.createFromAndTo(leaf, i * step, i == n - 1 ? size : (i + 1) * step));
        }
    }

    /**
     * {@code MaxTargetSliceSupplier.distributePartitions}: largest partition first, each to the
     * least loaded slice that holds no other partition of its segment.
     */
    private static LeafSlice[] distribute(List<LeafReaderContextPartition> parts, int target) {
        int count = Math.min(target, parts.size());
        parts.sort(Comparator.comparingInt(SearchSlices::docs).reversed());
        long[] load = new long[count];
        List<List<LeafReaderContextPartition>> slices = new ArrayList<>(count);
        List<Set<Integer>> segments = new ArrayList<>(count);
        for (int i = 0; i < count; i++) {
            slices.add(new ArrayList<>());
            segments.add(new HashSet<>());
        }
        for (LeafReaderContextPartition p : parts) {
            int best = -1;
            for (int i = 0; i < count; i++) {
                if (segments.get(i).contains(p.ctx.ord) == false && (best < 0 || load[i] < load[best])) {
                    best = i;
                }
            }
            slices.get(best).add(p);
            segments.get(best).add(p.ctx.ord);
            load[best] += docs(p);
        }
        List<LeafSlice> out = new ArrayList<>(count);
        for (List<LeafReaderContextPartition> s : slices) {
            if (s.isEmpty() == false) {
                out.add(new LeafSlice(s));
            }
        }
        return out.toArray(new LeafSlice[0]);
    }

    private static int docs(LeafReaderContextPartition p) {
        return p.maxDocId == Integer.MAX_VALUE ? p.ctx.reader().maxDoc() : p.maxDocId - p.minDocId;
    }

    /** Whether every builder in {@code query} supports intra-segment search ({@code IntraSegmentSearchDecider}). */
    private static boolean intraSegment(QueryBuilder query) {
        boolean[] all = { true };
        query.visit(new QueryBuilderVisitor() {
            @Override
            public void accept(QueryBuilder qb) {
                all[0] &= qb.supportsIntraSegmentSearch();
            }

            @Override
            public QueryBuilderVisitor getChildVisitor(BooleanClause.Occur occur) {
                return this;
            }
        });
        return all[0];
    }

    /**
     * {@code slices} as {@code decode_partitions} reads them: little-endian, the slice count, then
     * per slice its partition count and per partition the leaf's ordinal and its
     * {@code [minDocId, maxDocId)}; null for one slice of whole segments.
     */
    static byte[] encode(LeafSlice[] slices) {
        boolean partitioned = false;
        int parts = 0;
        for (LeafSlice slice : slices) {
            for (LeafReaderContextPartition p : slice.partitions) {
                partitioned |= p.minDocId != 0 || p.maxDocId < p.ctx.reader().maxDoc();
                parts++;
            }
        }
        if (slices.length < 2 && partitioned == false) {
            return null;
        }
        ByteBuffer out = ByteBuffer.allocate(Integer.BYTES * (1 + slices.length + 3 * parts)).order(ByteOrder.LITTLE_ENDIAN);
        out.putInt(slices.length);
        for (LeafSlice slice : slices) {
            out.putInt(slice.partitions.length);
            for (LeafReaderContextPartition p : slice.partitions) {
                out.putInt(p.ctx.ord).putInt(p.minDocId).putInt(p.maxDocId);
            }
        }
        return out.array();
    }
}
