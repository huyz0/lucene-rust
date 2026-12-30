/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import org.lucenerust.opensearch.engine.AcceleratedEngineFactory;
import org.lucenerust.opensearch.engine.AcceleratedIndexerFactory;

import org.opensearch.core.rest.RestStatus;
import org.opensearch.common.xcontent.json.JsonXContent;
import org.opensearch.core.xcontent.DeprecationHandler;
import org.opensearch.core.xcontent.NamedXContentRegistry;
import org.opensearch.core.xcontent.XContentBuilder;
import org.opensearch.core.xcontent.XContentParser;
import org.opensearch.rest.BaseRestHandler;
import org.opensearch.rest.BytesRestResponse;
import org.opensearch.rest.RestRequest;
import org.opensearch.action.admin.cluster.health.ClusterHealthRequest;
import org.opensearch.core.action.ActionListener;
import org.opensearch.transport.client.node.NodeClient;

import java.util.List;
import java.util.Map;

/**
 * {@code GET /_plugins/accelerated/stats}: this node's native and fallback query counts by reason,
 * native errors, and open native readers -- the numbers that say whether the supported matrix fits
 * the traffic, and whether native readers are being released.
 */
public final class RestStatsAction extends BaseRestHandler {
    private final SearchStats stats;
    private final NativeReaders readers;
    private final String libraryPath;
    private java.util.function.Supplier<Map<String, Long>> flightStats = Map::of;

    RestStatsAction withFlightStats(java.util.function.Supplier<Map<String, Long>> source) {
        flightStats = source;
        return this;
    }

    RestStatsAction(SearchStats stats, NativeReaders readers, String libraryPath) {
        this.stats = stats;
        this.readers = readers;
        this.libraryPath = libraryPath;
    }

    @Override
    public String getName() {
        return "accelerated_stats";
    }

    @Override
    public List<Route> routes() {
        return List.of(new Route(RestRequest.Method.GET, "/_plugins/accelerated/stats"));
    }

    /** The plain counters, in the order the endpoint has always listed them. */
    private void counters(XContentBuilder b) throws java.io.IOException {
        b.field("accelerated_queries", stats.nativeCount());
        b.field("opensearch_collector_queries", stats.collectorCount());
        b.field("live_queries", stats.liveCount());
        b.field("direct_searches", stats.directCount());
        b.field("core_owned_source", CoreAccess.STORED);
        b.field("core_direct_response", CoreAccess.DIRECT);
        b.field("native_source_live", SourceLease.LIVE.get());
        b.field("native_source_peak", SourceLease.PEAK.get());
        b.field("native_source_bytes", SourceLease.SENT.get());
        b.field("native_source_wraps", SourceLease.WRAPS.get());
        b.field("native_source_fallbacks", SourceLease.FALLBACK.get());
        b.field("decoded_bytes", DirectDocs.bytes);
        b.field("decoded_hits", DirectDocs.hits);
        b.field("decoded_misses", DirectDocs.misses);
        b.field("decoded_evictions", DirectDocs.evictions);
        b.field("direct_fallbacks", stats.directFallbackCounts());
        var flight = flightStats.get();
        if (!flight.isEmpty()) b.field("flight", flight);
        b.field("sql_statements", stats.sqlCount());
        b.field("sql_time_in_nanos", stats.sqlTimeNanos());
        b.field("sql_direct_statements", stats.sqlDirectCount());
        long[] sql = NativeSql.stats();
        b.field("sql_router_statements", sql[0]);
        b.field("sql_standard_statements", sql[1]);
        b.field("accelerated_errors", stats.errorCount());
        b.field("script_errors", stats.scriptErrorCount());
        b.field("accelerated_fetches", stats.fetchCount());
        b.field("accelerated_sequential_fetches", stats.sequentialFetchCount());
        b.field("accelerated_doc_values", stats.docValuesCount());
        b.field("accelerated_highlights", stats.highlightCount());
        b.field("accelerated_sources_without_vectors", stats.sourcesWithoutVectorsCount());
    }

    @Override
    protected RestChannelConsumer prepareRequest(RestRequest request, NodeClient client) {
        // The page is not behind a transport action of its own, so the security plugin sees only the login: a
        // local health call makes the caller hold the cluster monitor permission, as for the node stats pages.
        RestChannelConsumer page = page();
        return channel -> client.admin().cluster().health(new ClusterHealthRequest().local(true), ActionListener.wrap(health -> {
            page.accept(channel);
        }, e -> {
            try {
                channel.sendResponse(new BytesRestResponse(channel, e));
            } catch (java.io.IOException io) {
                e.addSuppressed(io);
            }
        }));
    }

    /**
     * k-NN (and other natively searched) hits a request's later phases (fetch, scroll pages) took
     * from its first search, and how many searches ran.
     */
    private static void knnHits(XContentBuilder b) throws java.io.IOException {
        b.startObject("knn_hits");
        b.field("kept", org.lucenerust.opensearch.knn.KnnHitsMemo.keptCount());
        b.field("reused", org.lucenerust.opensearch.knn.KnnHitsMemo.reusedCount());
        b.field("searched", org.lucenerust.opensearch.knn.KnnHitsMemo.searchedCount());
        b.field("contexts", org.lucenerust.opensearch.knn.KnnHitsMemo.contexts());
        b.endObject();
    }

    private RestChannelConsumer page() {
        return channel -> {
            XContentBuilder b = channel.newBuilder();
            b.startObject();
            b.field("library", libraryPath);
            b.field("abi_version", NativeBridge.abiVersion());
            counters(b);
            knnHits(b);
            b.startObject("fallbacks");
            for (Map.Entry<String, Long> e : stats.fallbackCounts().entrySet()) {
                b.field(e.getKey(), e.getValue());
            }
            b.endObject();
            b.field("open_accelerated_readers", readers.openCount());
            long[] parents = NativeBridge.parentCacheStats();
            b.field("nested_parent_sets", parents[0]);
            b.field("nested_parent_set_bytes", parents[1]);
            long[] agg = new long[NativeStore.AGG_CACHE_STATS];
            if (NativeStore.aggCacheStats(agg) == NativeBridge.OK) {
                b.startObject("aggregation_segment_cache");
                b.field("hits", agg[0]);
                b.field("misses", agg[1]);
                b.field("evictions", agg[2]);
                b.field("entries", agg[3]);
                b.field("bytes", agg[4]);
                b.field("budget_bytes", agg[5]);
                b.endObject();
            }
            // searchWith's own time per path (SearchStats.nativeTime/luceneTime).
            b.startObject("query_phase_nanos");
            b.field("accelerated", stats.nativeNanos());
            b.field("accelerated_count", stats.nativeCount());
            b.field("fallback", stats.luceneNanos());
            b.field("fallback_count", stats.luceneCount());
            b.endObject();
            // Realtime views' readers built for aggregations, sorts and the like (SearchStats.liveReaderTime).
            b.startObject("live_view_reader_nanos");
            b.field("total", stats.liveReaderNanos());
            b.field("count", stats.liveReaderCount());
            b.endObject();
            // StoredFields.document's time per path (SearchStats.fetchTime).
            b.startObject("fetch_nanos");
            b.field("accelerated", stats.fetchNativeNanos());
            b.field("accelerated_count", stats.fetchCount());
            b.field("fallback", stats.fetchLuceneNanos());
            b.field("fallback_count", stats.fetchLuceneCount());
            b.endObject();
            writeEngineStats(b);
            // Text field values the accelerated writer analyzed on its own path and on the fallback.
            long[] analyzed = AcceleratedEngineFactory.analyzedValues();
            b.startObject("analyzed_values");
            b.field("accelerated", analyzed[0]);
            b.field("fallback", analyzed[1]);
            b.endObject();
            org.lucenerust.opensearch.engine.NativeIngest.stats(b);
            // Memory the library holds outside the heap, its bound, and the requests it stopped.
            long[] memory = NativeMemory.stats();
            if (memory != null) {
                long[] requests = stats.requestMemory();
                b.startObject("off_heap_memory");
                b.field("used_in_bytes", memory[0]);
                b.field("peak_in_bytes", memory[1]);
                b.field("limit_in_bytes", memory[2]);
                b.field("request_breaker_trips", memory[3]);
                b.field("limit_trips", memory[4]);
                b.field("cancelled_mid_call", memory[5]);
                b.field("request_peak_in_bytes", requests[0]);
                b.field("request_peaks_sum_in_bytes", requests[1]);
                b.field("requests", requests[2]);
                b.startObject("query_cache");
                b.field("memory_size_in_bytes", memory[6]);
                b.field("limit_in_bytes", memory[7]);
                b.field("evictions", memory[8]);
                b.endObject();
                b.field("sort_columns_in_bytes", memory[9]);
                b.field("global_ordinals_in_bytes", memory[10]).field("term_ngram_indexes_in_bytes", memory[12]);
                b.endObject();
            }
            // The page cache (page_cache and encrypted shards): its memory is native, outside
            // the heap OpenSearch measures; resident bytes are also charged to the indexing_buffers
            // breaker (PageCacheAccounting).
            long[] pages = NativeStore.storePageCacheStats();
            b.startObject("page_cache");
            b.field("budget_in_bytes", pages[0]);
            b.field("resident_in_bytes", pages[1]);
            b.field("whole_files_in_bytes", pages[2]);
            b.field("faults", pages[3]);
            b.field("refaults", pages[4]);
            b.field("evictions", pages[5]);
            b.field("read_errors", pages[6]);
            b.field("fault_time_in_nanos", pages[7]);
            b.endObject();
            // Recall-targeted k-NN tuners (index.knn.target_recall), by index/shard/field.
            String recall = NativeBridge.knnRecallStats();
            if (recall != null) {
                try (
                    XContentParser p = JsonXContent.jsonXContent.createParser(
                        NamedXContentRegistry.EMPTY,
                        DeprecationHandler.THROW_UNSUPPORTED_OPERATION,
                        recall
                    )
                ) {
                    b.field("knn_recall", p.map());
                }
            }
            b.endObject();
            channel.sendResponse(new BytesRestResponse(RestStatus.OK, b));
        };
    }

    /** Engines this node has created for accelerated-engine indices, by kind. */
    private static void writeEngineStats(XContentBuilder b) throws java.io.IOException {
        b.startObject("engines");
        b.field("accelerated", AcceleratedEngineFactory.RUST.get());
        b.field("accelerated_follower", AcceleratedEngineFactory.ACCELERATED_FOLLOWERS.get());
        b.field("standard", AcceleratedEngineFactory.JAVA.get());
        b.field("nrt_replica", AcceleratedEngineFactory.NRT_REPLICA.get());
        b.field("accelerated_indexer", AcceleratedIndexerFactory.INDEXERS.get());
        b.field("segrep_primary", AcceleratedIndexerFactory.NATIVE ? "accelerated" : "indexer_factory");
        b.endObject();
    }
}
