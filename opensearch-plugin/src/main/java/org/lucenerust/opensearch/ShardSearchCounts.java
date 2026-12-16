/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.lang.reflect.Field;

import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;
import org.opensearch.common.metrics.MeanMetric;
import org.opensearch.index.shard.IndexShard;

/**
 * Counts a direct search in the shard's search statistics ({@code query_total}, {@code query_time_in_millis},
 * {@code fetch_total}, {@code fetch_time_in_millis}) as the query and fetch phases would. The phases count through a
 * search context the direct path never builds, so this adds to the shard's totals directly. When OpenSearch's
 * statistics holder has moved, nothing is counted.
 */
final class ShardSearchCounts {
    private static final Logger logger = LogManager.getLogger(ShardSearchCounts.class);
    private static final Field SEARCH_STATS;
    private static final Field TOTAL;
    private static final Field QUERY;
    private static final Field FETCH;

    static {
        Field stats = null, total = null, query = null, fetch = null;
        try {
            stats = IndexShard.class.getDeclaredField("searchStats");
            stats.setAccessible(true);
            total = stats.getType().getDeclaredField("totalStats");
            total.setAccessible(true);
            query = total.getType().getDeclaredField("queryMetric");
            query.setAccessible(true);
            fetch = total.getType().getDeclaredField("fetchMetric");
            fetch.setAccessible(true);
        } catch (ReflectiveOperationException | RuntimeException e) {
            logger.debug("accelerated-search: direct searches are not counted in the shard search statistics", e);
            stats = null;
        }
        SEARCH_STATS = stats;
        TOTAL = total;
        QUERY = query;
        FETCH = fetch;
    }

    private ShardSearchCounts() {}

    static void query(IndexShard shard, long nanos) {
        add(shard, QUERY, nanos);
    }

    static void fetch(IndexShard shard, long nanos) {
        add(shard, FETCH, nanos);
    }

    private static void add(IndexShard shard, Field metric, long nanos) {
        if (SEARCH_STATS == null || shard == null) {
            return;
        }
        try {
            ((MeanMetric) metric.get(TOTAL.get(SEARCH_STATS.get(shard)))).inc(nanos);
        } catch (ReflectiveOperationException | RuntimeException e) {
            logger.debug("accelerated-search: direct search not counted in the shard search statistics", e);
        }
    }
}
