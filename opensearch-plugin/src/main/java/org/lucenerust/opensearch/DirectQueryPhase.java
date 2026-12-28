/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import org.opensearch.action.OriginalIndices;
import org.opensearch.action.search.QueryPhaseResultConsumer;
import org.opensearch.action.search.SearchPhaseController;
import org.opensearch.action.search.SearchProgressListener;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.action.search.SearchResponse;
import org.opensearch.action.search.SearchShardTask;
import org.opensearch.action.search.ShardSearchFailure;
import org.opensearch.action.support.PlainActionFuture;
import org.opensearch.common.inject.Inject;
import org.opensearch.core.common.breaker.CircuitBreaker;
import org.opensearch.core.common.io.stream.NamedWriteableRegistry;
import org.opensearch.core.indices.breaker.CircuitBreakerService;
import org.opensearch.core.tasks.TaskId;
import org.opensearch.core.xcontent.XContentBuilder;
import org.opensearch.index.shard.IndexShard;
import org.opensearch.indices.IndicesService;
import org.opensearch.rest.RestChannel;
import org.opensearch.search.SearchPhaseResult;
import org.opensearch.search.SearchService;
import org.opensearch.search.internal.AliasFilter;
import org.opensearch.search.internal.InternalSearchResponse;
import org.opensearch.search.internal.ShardSearchRequest;
import org.opensearch.tasks.CancellableTask;
import org.opensearch.tasks.TaskManager;
import org.opensearch.threadpool.ThreadPool;
import org.opensearch.transport.TransportService;

/**
 * A single-shard search answered by the node's own shard search service, in process: the shard's query phase (with
 * its fetch, as the search action runs both for one shard), the coordinator's reduce and the search response, without
 * the search action's coordination, its shard request hop and its phase hand-offs. It is what a direct search does with
 * aggregations the native pass does not plan, so the shard runs exactly the search the search action would (concurrent
 * segment search, the request cache, the plugin's own query phase) and the response is the search action's.
 */
final class DirectQueryPhase {
    private static final String SHARD_ACTION = "indices:data/read/search[phase/query]";

    private static volatile SearchService search;
    private static volatile SearchPhaseController controller;
    private static volatile NamedWriteableRegistry registry;
    private static volatile CircuitBreakerService breakers;
    private static volatile TransportService transport;
    private static volatile org.opensearch.cluster.service.ClusterService cluster;

    private DirectQueryPhase() {}

    /** Hands over the node's shard search service and the coordinator's reduce. */
    public static final class Holder {
        @Inject
        public Holder(
            SearchService searchService,
            SearchPhaseController phaseController,
            NamedWriteableRegistry namedWriteableRegistry,
            IndicesService indicesService,
            TransportService transportService,
            org.opensearch.cluster.service.ClusterService clusterService
        ) {
            search = searchService;
            controller = phaseController;
            registry = namedWriteableRegistry;
            breakers = indicesService.getCircuitBreakerService();
            transport = transportService;
            cluster = clusterService;
        }
    }

    /** Whether the node has handed its services over. */
    static boolean ready() {
        return search != null && controller != null && transport != null && cluster != null;
    }

    /**
     * Runs {@code request} on {@code shard} as the shard task of {@code parent} and writes the search response to a
     * builder of {@code channel}, with the REST request's response parameters. {@code startNanos} starts its took.
     * Null when the cluster asks for per-phase took times, which only the search action measures.
     */
    @SuppressWarnings("try")
    static XContentBuilder run(SearchRequest request, IndexShard shard, CancellableTask parent, RestChannel channel, long startNanos)
        throws Exception {
        if (cluster.getClusterSettings().get(org.opensearch.action.search.TransportSearchAction.SEARCH_PHASE_TOOK_ENABLED)) {
            return null;
        }
        if (request.allowPartialSearchResults() == null) {
            request.allowPartialSearchResults(search.defaultAllowPartialSearchResults());
        }
        TaskManager tasks = transport.getTaskManager();
        ShardSearchRequest shardRequest = new ShardSearchRequest(
            new OriginalIndices(request),
            request,
            shard.shardId(),
            1,
            AliasFilter.EMPTY,
            1.0f,
            request.getOrCreateAbsoluteStartMillis(),
            null,
            org.opensearch.core.common.Strings.EMPTY_ARRAY
        );
        if (parent != null) {
            shardRequest.setParentTask(new TaskId(transport.getLocalNode().getId(), parent.getId()));
        }
        SearchShardTask task = (SearchShardTask) tasks.register("transport", SHARD_ACTION, shardRequest);
        SearchPhaseResult result;
        try (var running = tasks.taskExecutionStarted(task)) {
            PlainActionFuture<SearchPhaseResult> future = PlainActionFuture.newFuture();
            search.executeQueryPhase(shardRequest, false, task, future, ThreadPool.Names.SAME);
            result = future.actionGet();
        } finally {
            tasks.unregister(task);
        }
        result.setShardIndex(0);
        try (
            QueryPhaseResultConsumer consumer = new QueryPhaseResultConsumer(
                request,
                Runnable::run,
                breakers.getBreaker(CircuitBreaker.REQUEST),
                controller,
                SearchProgressListener.NOOP,
                registry,
                1,
                e -> {}
            )
        ) {
            consumer.consumeResult(result, () -> {});
            SearchPhaseController.ReducedQueryPhase reduced = consumer.reduce();
            var results = consumer.getAtomicArray();
            InternalSearchResponse internal = controller.merge(false, reduced, results.asList(), results::get);
            SearchResponse response = new SearchResponse(
                internal,
                null,
                1,
                1,
                0,
                (System.nanoTime() - startNanos) / 1_000_000,
                ShardSearchFailure.EMPTY_ARRAY,
                SearchResponse.Clusters.EMPTY
            );
            XContentBuilder builder = channel.newBuilder();
            response.toXContent(builder, channel.request());
            return builder;
        }
    }
}
