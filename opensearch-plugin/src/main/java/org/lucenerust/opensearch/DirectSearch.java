/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.DocumentStoredFieldVisitor;
import org.apache.lucene.index.IndexReader;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.Query;
import org.apache.lucene.util.BytesRef;
import org.lucenerust.opensearch.join.JoinQueries;
import org.opensearch.common.settings.Setting;
import org.opensearch.core.rest.RestStatus;
import org.opensearch.core.xcontent.XContentParser;
import org.opensearch.index.IndexService;
import org.opensearch.index.engine.Engine;
import org.opensearch.index.mapper.Uid;
import org.opensearch.index.query.MatchAllQueryBuilder;
import org.opensearch.index.query.QueryBuilder;
import org.opensearch.index.query.QueryShardContext;
import org.opensearch.index.query.Rewriteable;
import org.opensearch.index.shard.IndexShard;
import org.opensearch.rest.BytesRestResponse;
import org.opensearch.rest.RestChannel;
import org.opensearch.rest.RestRequest;
import org.opensearch.search.builder.SearchSourceBuilder;
import org.lucenerust.opensearch.neural.stats.events.EventStatName;
import org.lucenerust.opensearch.neural.stats.events.EventStatsManager;
import org.opensearch.search.fetch.subphase.FetchSourceContext;
import org.opensearch.search.searchafter.SearchAfterBuilder;
import org.opensearch.search.sort.SortAndFormats;
import org.opensearch.search.sort.SortBuilder;

/**
 * Answers a plain search on an accelerated-engine index straight from the REST layer: the request's query is
 * parsed and built by OpenSearch's own code, encoded and run natively, and the hits' {@code _id} and
 * {@code _source} read natively and written as JSON, without the coordinating search action, the shard search
 * service, its shard-level hand-offs and the response objects. The search itself runs on the node's search pool, so a slow
 * one never holds an HTTP I/O thread, and a full search queue is rejected by the search action as usual. That machinery costs about 0.6 ms per request on
 * every engine, which is most of a cheap search's time.
 *
 * <p>It is a request-level shortcut for what the search would anyway do natively. Anything else is left to
 * OpenSearch untouched: query-string parameters that could change the answer, an alias, wildcard or list that
 * resolves to several indices or has a filtered alias, an index that is not a single-shard accelerated index, one with derived source, nested
 * fields, per-index accelerated search off, a request past the index's {@code max_result_window} or {@code max_docvalue_fields_search}, a query-string value the search action refuses, a query the native encoder refuses (or a shape slower than Lucene's),
 * and every body feature other than {@code query}, {@code size}, {@code from}, {@code track_total_hits}, {@code
 * _source}, {@code min_score}, {@code search_after} and field, score, script or geo-distance {@code sort} keys with {@code from + size} up
 * to 100 (highlight, nested sorts ...), an index with a read block or a default search pipeline. On an {@code index.knn} index it applies k-NN's
 * {@code knn_default_excludes} processor itself and leaves k-NN and neural queries, and a {@code _source} that keeps
 * vectors stored only as derived-source masks ({@link #knnSource}). A search with
 * aggregations the one native pass does not plan runs the shard's own query phase in process ({@link DirectQueryPhase}).
 *
 * <p>It is on by default ({@link #ENABLED}) and never on with the security plugin installed, which claims the node's one
 * REST wrapper; {@link DirectShardSearch} answers those searches, and multi-shard ones, inside the search action. What it does not go
 * through: the search action itself; {@link DirectGuard} gives it the search task (listed, cancellable, cancelled when
 * the client disconnects), the request circuit breaker and the cluster's search timeouts (a search under either is left
 * to the search action). The shard's query and fetch counts and the search slow log are written for it; its counts are
 * also in {@code direct_searches} of the plugin's stats.
 */
final class DirectSearch {
    private static final Logger logger = LogManager.getLogger(DirectSearch.class);

    /** Node setting: answer eligible searches directly (see the class comment for what that bypasses). */
    static final Setting<Boolean> ENABLED = Setting.boolSetting("search.accelerated.direct.enabled", true, Setting.Property.NodeScope);

    private static final java.util.Set<String> PLAIN_NAMES = java.util.Set.of(
        "query", "size", "from", "track_total_hits", "sort", "_source", "search_after", "min_score", "aggs", "aggregations", "docvalue_fields", "stored_fields"
    );
    private static final java.util.Set<String> PLAIN_PARAMS = java.util.Set.of(
        "index", "request_cache", "allow_partial_search_results", "preference", "routing", "ignore_unavailable", "allow_no_indices", "expand_wildcards",
        "ccs_minimize_roundtrips", "max_concurrent_shard_requests", "pre_filter_shard_size", "batched_reduce_size", "typed_keys",
        "rest_total_hits_as_int", "size", "from", "track_total_hits", "_source", "_source_includes", "_source_excludes",
        "_source_include", "_source_exclude"
    );
    /** The most hits a direct search collects (from + size). */
    static final int MAX_SIZE = 100;

    private final NativeReaders readers;
    private final SearchStats stats;
    private final Map<String, IndexService> services = new ConcurrentHashMap<>();
    private final Map<String, IndexShard> shards = new ConcurrentHashMap<>();

    private final java.util.function.Supplier<org.opensearch.cluster.service.ClusterService> cluster;
    private final java.util.function.Supplier<org.opensearch.cluster.metadata.IndexNameExpressionResolver> resolver;

    DirectSearch(
        NativeReaders readers,
        SearchStats stats,
        java.util.function.Supplier<org.opensearch.cluster.service.ClusterService> cluster,
        java.util.function.Supplier<org.opensearch.cluster.metadata.IndexNameExpressionResolver> resolver
    ) {
        this.readers = readers;
        this.stats = stats;
        this.cluster = cluster;
        this.resolver = resolver;
    }

    /**
     * The one index a path's index expression stands for: a concrete name, or an alias, wildcard or list that
     * resolves to exactly one index with no filtered alias on it (a filter would narrow the documents searched).
     * Null leaves the request to OpenSearch.
     */
    private String concrete(String expression, org.opensearch.action.support.IndicesOptions options) {
        if (shards.containsKey(expression)) {
            return expression;
        }
        org.opensearch.cluster.service.ClusterService clusterService = cluster.get();
        org.opensearch.cluster.metadata.IndexNameExpressionResolver names = resolver.get();
        if (expression.indexOf(':') >= 0 || clusterService == null || names == null) {
            return null;
        }
        org.opensearch.cluster.ClusterState state = clusterService.state();
        String[] concrete = names.concreteIndexNames(state, options, expression);
        org.opensearch.cluster.metadata.IndexMetadata meta = concrete.length == 1 ? state.metadata().index(concrete[0]) : null;
        if (meta == null) {
            return null;
        }
        for (org.opensearch.cluster.metadata.AliasMetadata alias : meta.getAliases().values()) {
            if (alias.filteringRequired()) {
                return null;
            }
        }
        return concrete[0];
    }

    /** Tracks the index's service, and its one shard once started, while it is eligible. */
    void track(org.opensearch.index.IndexModule indexModule) {
        indexModule.addIndexEventListener(new org.opensearch.index.shard.IndexEventListener() {
            @Override
            public void afterIndexCreated(IndexService service) {
                if (eligibleIndex(service)) {
                    services.put(service.index().getName(), service);
                }
            }

            @Override
            public void afterIndexShardStarted(IndexShard shard) {
                IndexService service = services.get(shard.shardId().getIndexName());
                if (service != null && shard.routingEntry().primary()) {
                    shards.put(shard.shardId().getIndexName(), shard);
                }
            }

            @Override
            public void beforeIndexShardClosed(org.opensearch.core.index.shard.ShardId id, IndexShard shard, org.opensearch.common.settings.Settings settings) {
                shards.remove(id.getIndexName(), shard);
            }

            @Override
            public void afterIndexRemoved(org.opensearch.core.index.Index index, org.opensearch.index.IndexSettings indexSettings, org.opensearch.indices.cluster.IndicesClusterStateService.AllocatedIndices.IndexRemovalReason reason) {
                services.remove(index.getName());
                shards.remove(index.getName());
            }
        });
    }

    static boolean eligibleIndex(IndexService service) {
        org.opensearch.index.IndexSettings settings = service.getIndexSettings();
        return org.lucenerust.opensearch.engine.AcceleratedEngineSupport.servedByRust(settings.getSettings())
            && settings.getNumberOfShards() == 1
            && settings.isDerivedSourceEnabled() == false
            && (org.lucenerust.opensearch.knn.KnnSettings.KNN_INDEX.get(settings.getSettings()) == false
                || AcceleratedSearchPlugin.stockKnnInstalled() == false)
            // A closed index's service, which a remote-store restore creates first, has no mappings.
            && service.mapperService() != null
            && service.mapperService().hasNested() == false;
    }

    /** Runs the searches on the node's search pool, so a slow one never holds an HTTP I/O thread; unset, they run in the caller. */
    private volatile java.util.concurrent.Executor executor;

    void executor(java.util.concurrent.Executor executor) {
        this.executor = executor;
    }

    /**
     * Whether it took the request; false leaves it, untouched, to OpenSearch. The checks run in the caller and the
     * search itself on the search pool, where a request it cannot answer natively is handed to {@code leave}.
     */
    boolean handle(RestRequest request, RestChannel channel, org.opensearch.common.CheckedRunnable<Exception> leave) {
        Job job;
        try {
            job = prepare(request, channel);
        } catch (Exception | LinkageError e) {
            logger.debug("accelerated-search: direct search left to OpenSearch", e);
            return false;
        }
        if (job == null) {
            return false;
        }
        // Registered before it queues, as the search action's task is: listed and cancellable while it waits.
        org.opensearch.http.HttpChannel http = request.getHttpChannel();
        org.opensearch.tasks.CancellableTask task;
        try {
            task = DirectGuard.start(job.describe(), http);
        } catch (RuntimeException e) {
            logger.debug("accelerated-search: direct search left to OpenSearch", e);
            return false;
        }
        java.util.concurrent.Executor pool = executor;
        if (pool == null) {
            try {
                return run(job, task, channel);
            } finally {
                DirectGuard.finish(task, http);
            }
        }
        try {
            pool.execute(() -> {
                boolean answered;
                try {
                    answered = run(job, task, channel);
                } finally {
                    DirectGuard.finish(task, http);
                }
                if (answered) {
                    return;
                }
                try {
                    leave.run();
                } catch (Exception e) {
                    try {
                        channel.sendResponse(new BytesRestResponse(channel, e));
                    } catch (Exception ignored) {
                        logger.debug("accelerated-search: no response sent", ignored);
                    }
                }
            });
            return true;
        } catch (java.util.concurrent.RejectedExecutionException e) {
            // A full search queue: the search action answers it with its own rejection.
            DirectGuard.finish(task, http);
            return false;
        }
    }

    /**
     * Runs the search in its task's native memory scope. A cancellation or a request breaker refusal is the
     * request's answer, sent here; any other failure leaves the request to OpenSearch (false).
     */
    @SuppressWarnings("try")
    private boolean run(Job job, org.opensearch.tasks.CancellableTask task, RestChannel channel) {
        try (org.opensearch.common.util.concurrent.ThreadContext.StoredContext running = DirectGuard.running(task);
             NativeMemory.Scope scope = DirectGuard.scope(task)) {
            return job.body().run(task);
        } catch (Exception | LinkageError e) {
            RuntimeException stopped = DirectGuard.stopped(e);
            if (stopped == null) {
                logger.debug("accelerated-search: direct search left to OpenSearch", e);
                return false;
            }
            try {
                channel.sendResponse(new BytesRestResponse(channel, stopped));
            } catch (Exception ignored) {
                logger.debug("accelerated-search: no response sent", ignored);
            }
            return true;
        }
    }

    /** A request that passed the checks, ready to search; {@code describe} is the search request its task shows. */
    private record Job(org.opensearch.action.search.SearchRequest describe, Body body) {}

    private interface Body {
        boolean run(org.opensearch.tasks.CancellableTask task) throws Exception;
    }

    private Job prepare(RestRequest request, RestChannel channel) throws Exception {
        String path = request.rawPath();
        if ((request.method() != RestRequest.Method.POST && request.method() != RestRequest.Method.GET)
            || path.endsWith("/_search") == false
            || path.length() <= "/_search".length() + 1
            || request.hasContent() == false) {
            return null;
        }
        String index = concrete(
            path.substring(1, path.length() - "/_search".length()),
            org.opensearch.action.support.IndicesOptions.fromRequest(request, org.opensearch.action.support.IndicesOptions.strictExpandOpenAndForbidClosedIgnoreThrottled())
        );
        IndexShard shard = index == null ? null : shards.get(index);
        IndexService service = services.get(index);
        if (shard == null || service == null || shard.state() != org.opensearch.index.shard.IndexShardState.STARTED || plainParams(request) == false
            || DirectGuard.clusterTimeouts(cluster.get() == null ? null : cluster.get().getClusterSettings())) {
            return null;
        }
        long start = System.nanoTime();
        SearchFlags.Flags flags = SearchFlags.of(service.getIndexSettings());
        if (flags.enabled() == false || service.mapperService().hasNested() || open(service) == false) {
            return null;
        }
        // If this attempt declines the request, the ordinary REST parser counts it.
        var events = EventStatsManager.enabled() ? new java.util.ArrayList<EventStatName>() : null;
        SearchSourceBuilder source = events == null ? plainBody(request, service)
            : EventStatsManager.captureParserEvents(events, () -> plainBody(request, service));
        if (source == null) {
            return null;
        }
        // JoinRequestFilter wraps these on the action path. Rewriting here would
        // first build a Lucene join just to discover that direct search declines it.
        if (source.query() != null && JoinQueries.isJoin(source.query())) {
            return null;
        }
        DirectResponse.Shape shape = applyParams(request, source);
        if (shape != null && source.aggregations() != null && (DirectAggs.shape(source) == false
            || DirectFields.supported(source, service.mapperService()) == false
            || DirectWindow.plan(source, service.getIndexSettings().getMaxResultWindow()) == null)) {
            return queryPhase(request, channel, index, shard, source, start, events);
        }
        if (shape == null || DirectFields.supported(source, service.mapperService()) == false) {
            return null;
        }
        KnnSource knn = knnSource(service.getMetadata(), source.query(), shape.fetch(), source.storedFields(), defaultExcludes(cluster.get()));
        if (knn == null) {
            return null;
        }
        DirectResponse.Shape output = new DirectResponse.Shape(knn.fetch(), shape.totalAsInt(), shape.ids());
        if (shape.totalAsInt() && source.trackTotalHitsUpTo() != Integer.MAX_VALUE) {
            return null;
        }
        DirectWindow window = DirectWindow.plan(source, service.getIndexSettings().getMaxResultWindow());
        if (window == null
            || source.docValueFields() != null && source.docValueFields().size() > service.getIndexSettings().getMaxDocvalueFields()) {
            return null;
        }
        return new Job(new org.opensearch.action.search.SearchRequest(index).source(source), task -> {
            try (Engine.Searcher searcher = acquireSearcher(shard)) {
                long queryStart = System.nanoTime();
                DirectResponse.Hits hits = DirectRequestCache.eligible(service, source, request, window.room())
                    ? DirectRequestCache.answer(
                        shard,
                        searcher.getDirectoryReader(),
                        DirectRequestCache.key(source, request),
                        () -> search(service, 0, false, searcher.getIndexReader(), source, null, window.room(), window.countLimit(), request)
                    )
                    : search(service, 0, false, searcher.getIndexReader(), source, null, window.room(), window.countLimit(), request);
                if (hits == null) {
                    return source.aggregations() != null && answerQueryPhase(request, index, shard, source, start, events, channel, task);
                }
                ShardSearchCounts.query(shard, System.nanoTime() - queryStart);
                long fetchStart = System.nanoTime();
                if (source.docValueFields() != null && source.docValueFields().isEmpty() == false) {
                    QueryShardContext fieldContext = service.newQueryShardContext(0, new IndexSearcher(searcher.getIndexReader()), System::currentTimeMillis, null);
                    DirectFields fields = DirectFields.of(source.docValueFields(), service.mapperService(), fieldContext);
                    if (fields == null) {
                        return false;
                    }
                    hits = hits.withFields(fields);
                }
                try (SourceLease lease = CoreAccess.lease()) {
                    var json = write(service, index, searcher.getIndexReader(), start, window, hits, output, lease);
                    if (json == null) {
                        return false;
                    }
                    if (hits.docs() != null && hits.counts()[0] > window.from()) {
                        ShardSearchCounts.fetch(shard, System.nanoTime() - fetchStart);
                    }
                    if (events != null) events.forEach(EventStatsManager::increment);
                    reply(channel, index, source, json, start, hits.counts()[1], lease);
                    return true;
                }
            }
        });
    }

    /**
     * The shard's searcher. On a realtime index it comes from a searcher supplier, as the search action's does, so it also
     * reads the writer's buffered documents; a searcher taken on its own reads what the last refresh published.
     */
    private static Engine.Searcher acquireSearcher(IndexShard shard) {
        if (org.lucenerust.opensearch.engine.AcceleratedEngineSupport.REALTIME_SEARCH.get(shard.indexSettings().getSettings()) == false) {
            return shard.acquireSearcher("direct_search");
        }
        Engine.SearcherSupplier supplier = shard.acquireSearcherSupplier();
        Engine.Searcher searcher = null;
        try {
            searcher = supplier.acquireSearcher("direct_search");
            Engine.Searcher acquired = searcher;
            return new Engine.Searcher(
                acquired.source(),
                acquired.getDirectoryReader(),
                acquired.getSimilarity(),
                acquired.getQueryCache(),
                acquired.getQueryCachingPolicy(),
                () -> org.opensearch.common.lease.Releasables.close(acquired, supplier)
            );
        } catch (RuntimeException e) {
            org.opensearch.common.lease.Releasables.closeWhileHandlingException(searcher, supplier);
            throw e;
        }
    }

    /** The response body, reading a derived-source index's vectors as stored (masked) since the request drops them. */
    private static org.opensearch.core.common.bytes.BytesReference write(IndexService service, String index,
        org.apache.lucene.index.IndexReader reader, long start, DirectWindow window, DirectResponse.Hits hits,
        DirectResponse.Shape output, SourceLease lease) throws java.io.IOException {
        boolean asStored = vectorsAsStored(service.getIndexSettings().getSettings());
        try {
            return DirectResponse.write(index, reader, start, window, hits, output, lease);
        } finally {
            vectorsRead(asStored);
        }
    }

    /**
     * The job for a search with aggregations the native pass does not plan: the shard's own query phase, in process
     * ({@link DirectQueryPhase}); null when the node has not handed its search service over.
     */
    private Job queryPhase(RestRequest request, RestChannel channel, String index, IndexShard shard, SearchSourceBuilder source, long start,
                           java.util.List<EventStatName> events) {
        if (DirectQueryPhase.ready() == false) {
            return null;
        }
        org.opensearch.action.search.SearchRequest search = searchRequest(request, shard.indexSettings().getIndexMetadata(), source, defaultExcludes(cluster.get()));
        return new Job(search, task -> answerQueryPhase(request, index, shard, source, start, events, channel, task));
    }

    private boolean answerQueryPhase(RestRequest request, String index, IndexShard shard, SearchSourceBuilder source, long start,
                                     java.util.List<EventStatName> events, RestChannel channel,
                                     org.opensearch.tasks.CancellableTask task) throws Exception {
        if (DirectQueryPhase.ready() == false) {
            return false;
        }
        org.opensearch.action.search.SearchRequest search = searchRequest(request, shard.indexSettings().getIndexMetadata(), source, defaultExcludes(cluster.get()));
        org.opensearch.core.xcontent.XContentBuilder body = DirectQueryPhase.run(search, shard, task, channel, start);
        if (body == null) {
            return false;
        }
        if (events != null) events.forEach(EventStatsManager::increment);
        stats.directSearch();
        channel.sendResponse(new BytesRestResponse(RestStatus.OK, body));
        return true;
    }

    /**
     * The search request the search action would build from the REST request: the body, the URL's _source and request
     * cache, and on an {@code index.knn} index k-NN's {@code knn_default_excludes} processor where the search pipeline runs it.
     */
    private static org.opensearch.action.search.SearchRequest searchRequest(RestRequest request, org.opensearch.cluster.metadata.IndexMetadata index,
                                                                            SearchSourceBuilder source, boolean defaultExcludes) {
        FetchSourceContext fetch = FetchSourceContext.parseFromRestRequest(request);
        if (fetch != null) {
            source.fetchSource(fetch);
        }
        if (defaultExcludes && org.lucenerust.opensearch.knn.KnnSettings.KNN_INDEX.get(index.getSettings())) {
            source.fetchSource(org.lucenerust.opensearch.knn.search.processor.KNNSourceExcludesProcessor.defaultExcludes(source.fetchSource(), source.storedFields(), index));
        }
        org.opensearch.action.search.SearchRequest search = new org.opensearch.action.search.SearchRequest(index.getIndex().getName()).source(source);
        search.requestCache(request.paramAsBoolean("request_cache", search.requestCache()));
        String partial = request.param("allow_partial_search_results");
        if (partial != null) {
            search.allowPartialSearchResults(Boolean.parseBoolean(partial));
        }
        return search;
    }

    /**
     * Starts leaving k-NN derived-source vectors as stored, masks and all, in this thread's reads of
     * the hits, as a fetch phase whose filter drops them does ({@link org.lucenerust.opensearch.knn.DerivedSource#vectorsDropped}):
     * a direct search reaches the read only when its {@code _source} shows no vector ({@link #knnSource}).
     * False, and nothing started, on an index that does not mask its vectors; true asks for {@link #vectorsRead}.
     */
    static boolean vectorsAsStored(org.opensearch.common.settings.Settings settings) {
        if (org.lucenerust.opensearch.knn.DerivedSource.forIndex(settings) == false) {
            return false;
        }
        NativeStoredFieldsReader.fetchStarted(true, false);
        return true;
    }

    /** Ends what {@link #vectorsAsStored} started, when it did. */
    static void vectorsRead(boolean started) {
        if (started) {
            NativeStoredFieldsReader.fetchEnded();
        }
    }

    /** The {@code _source} a direct search returns, which may be none ({@code null} fetch: the whole {@code _source}). */
    record KnnSource(FetchSourceContext fetch) {}

    /**
     * The {@code _source} a direct search on {@code index} returns for {@code fetch}: on an
     * {@code index.knn} index, k-NN's {@code knn_default_excludes} processor applied to it where
     * the search pipeline would run it ({@link #defaultExcludes}). Null when the search action answers instead: a k-NN, neural, nested or
     * join query (the processor also rewrites inner hits), or a {@code _source} that would show
     * vectors the stored {@code _source} holds only as masks (k-NN's derived source).
     */
    static KnnSource knnSource(org.opensearch.cluster.metadata.IndexMetadata index, org.opensearch.index.query.QueryBuilder query,
                               FetchSourceContext fetch, org.opensearch.search.fetch.StoredFieldsContext stored, boolean defaultExcludes) {
        org.opensearch.common.settings.Settings settings = index.getSettings();
        if (org.lucenerust.opensearch.knn.KnnSettings.KNN_INDEX.get(settings) == false) {
            return new KnnSource(fetch);
        }
        if (query != null && vectorOrInnerHitsQuery(query)) {
            return null;
        }
        FetchSourceContext effective = defaultExcludes
            ? org.lucenerust.opensearch.knn.search.processor.KNNSourceExcludesProcessor.defaultExcludes(fetch, stored, index)
            : fetch;
        java.util.Set<String> vectors = org.lucenerust.opensearch.knn.search.processor.KNNSourceExcludesProcessor.exposedVectorFields(index);
        return org.lucenerust.opensearch.knn.DerivedSource.storedSourceServes(settings, vectors, effective) ? new KnnSource(effective) : null;
    }

    /**
     * Whether the search pipeline runs k-NN's system-generated {@code knn_default_excludes} processor:
     * {@code cluster.search.enabled_system_generated_factories} names it (none by default).
     */
    static boolean defaultExcludes(org.opensearch.cluster.service.ClusterService clusterService) {
        if (clusterService == null) {
            return false;
        }
        java.util.List<String> enabled = clusterService.getClusterSettings().get(org.opensearch.search.pipeline.SearchPipelineService.ENABLED_SYSTEM_GENERATED_FACTORIES_SETTING);
        return enabled.contains("*") || enabled.contains(org.lucenerust.opensearch.knn.search.processor.KNNSourceExcludesProcessor.Factory.TYPE);
    }

    /** Whether {@code query} holds a k-NN or neural query (this plugin's ports), or one that can carry inner hits. */
    private static boolean vectorOrInnerHitsQuery(org.opensearch.index.query.QueryBuilder query) {
        boolean[] found = new boolean[1];
        query.visit(new org.opensearch.index.query.QueryBuilderVisitor() {
            @Override
            public void accept(org.opensearch.index.query.QueryBuilder q) {
                String type = q.getClass().getName();
                found[0] |= type.startsWith("org.lucenerust.opensearch.knn.") || type.startsWith("org.lucenerust.opensearch.neural.")
                    || q instanceof org.opensearch.index.query.NestedQueryBuilder || JoinQueries.isJoin(q);
            }

            @Override
            public org.opensearch.index.query.QueryBuilderVisitor getChildVisitor(org.apache.lucene.search.BooleanClause.Occur occur) {
                return this;
            }
        });
        return found[0];
    }

    /** Runs the query (and sort) natively over the reader; null when the native engine does not answer it. */
    DirectResponse.Hits search(IndexService service, int shardId, boolean approximateFallback, IndexReader reader, SearchSourceBuilder source, Query documents, int room, long countLimit, org.opensearch.core.xcontent.ToXContent.Params params) throws Exception {
        NativeReaders.Acquired acquired = readers.acquire(reader);
        if (acquired.handle() == 0) {
            return null;
        }
        IndexSearcher indexSearcher = new IndexSearcher(reader);
        indexSearcher.setSimilarity(service.similarityService().similarity(service.mapperService()));
        QueryShardContext context = service.newQueryShardContext(shardId, indexSearcher, System::currentTimeMillis, null);
        QueryBuilder builder = source.query() == null ? new MatchAllQueryBuilder() : source.query();
        Query built = Rewriteable.rewrite(builder, context, true).toQuery(context);
        // The documents the user may see (the security plugin's document-level query) join the query as a required,
        // scoring clause, as that plugin's shard phase adds it: its constant score adds 1 to every hit's score there too.
        Query query = indexSearcher.rewrite(documents == null ? built
            : new org.apache.lucene.search.BooleanQuery.Builder().add(built, org.apache.lucene.search.BooleanClause.Occur.MUST)
                .add(documents, org.apache.lucene.search.BooleanClause.Occur.MUST).build());
        if (approximateFallback && SearchSupport.approximable(built) && SearchFlags.of(service.getIndexSettings()).nativeApproximate() == false) {
            // The search action may answer it with OpenSearch's approximation, which the plugin leaves to it.
            return null;
        }
        if (context.copyNamedQueries().isEmpty() == false) {
            // Named queries report matched_queries per hit, which the fetch phase adds.
            return null;
        }
        // A realtime index's searcher also reads the writer's buffered documents, numbered after the reader's.
        LiveDirectoryReader live = LiveDirectoryReader.find(reader);
        if (live != null && SearchEligibility.readsReaderTerms(built, query)) {
            // Expanded or scored over the reader's terms alone: the search action gives Lucene the buffers first.
            return null;
        }
        SortAndFormats sorted = source.sorts() == null ? null : SortBuilder.buildSort(source.sorts(), context).orElse(null);
        if (sorted != null && SearchFlags.of(service.getIndexSettings()).nativeApproximate() == false
            && SortEncoder.usesReducedNumericSort(sorted.sort)) {
            return null;
        }
        SimilarityEncoder similarities = new SimilarityEncoder(indexSearcher.getSimilarity());
        EncodeContext encodeContext = new EncodeContext(reader.getContext(), service.mapperService()::fieldType, false, EncodeContext.Reader.SEARCH, false);
        QueryEncoder.Encoded encoded = QueryEncoder.encode(query, similarities, encodeContext);
        SortEncoder.Encoded sortBlob = sorted == null ? null : SortEncoder.encode(
            sorted.sort,
            source.searchAfter() == null ? null : SearchAfterBuilder.buildFieldDoc(sorted, source.searchAfter()),
            false,
            new int[0][],
            0,
            false,
            SortEncoder.indexSorted(reader, sorted.sort),
            encodeContext
        );
        if (encoded.fallbackReason() != null || encoded.fast() == false && SearchFlags.of(service.getIndexSettings()).allShapes() == false
            || sortBlob != null && sortBlob.fallbackReason() != null) {
            return null;
        }
        byte[] blob = encoded.blob();
        if (source.minScore() != null) {
            blob = QueryEncoder.withMinScore(blob, source.minScore());
        }
        blob = similarities.prefix(blob);
        long handle = acquired.handle();
        int[] docs = new int[Math.max(room, 1)];
        float[] scores = new float[Math.max(room, 1)];
        long[] counts = new long[5];
        if (live != null) {
            long[] whole = new long[1];
            DirectResponse.Hits plain = searchBuffers(live, handle, blob, source, sorted != null, room, countLimit, docs, scores, counts, whole);
            if (plain != null || whole[0] == 0) {
                return plain;
            }
            // The view owns it and closes it with the searcher.
            handle = whole[0];
        }
        DirectResponse.Hits hits;
        if (source.aggregations() != null) {
            hits = aggregated(handle, blob, service, reader, source, countLimit, params);
        } else if (sorted == null) {
            NativeMemory.queryStarted(0);
            // Under concurrent segment search, a collector per slice OpenSearch would cut.
            byte[] slices = room > 0 && source.minScore() == null && live == null
                ? SearchSlices.plan(cluster.get(), service.getIndexSettings().getSettings(), reader, source.query()) : null;
            int rc = slices == null ? NativeSearch.search(handle, blob, room, countLimit, docs, scores, counts)
                : NativeScoreOutput.searchSliced(handle, blob, slices, room, countLimit, docs, scores, counts);
            NativeMemory.check(rc);
            hits = rc == NativeBridge.OK ? new DirectResponse.Hits(docs, scores, counts, null, null) : null;
        } else {
            NativeMemory.queryStarted(0);
            hits = sortedHits(handle, blob, sorted, sortBlob.blob(), room, countLimit, docs, counts);
        }
        if (live != null && hits != null) {
            stats.liveQuery();
        }
        return hits;
    }

    /**
     * A search over the commit and {@code live}'s buffered documents: a plain scored one answered from the view's own
     * postings, as the query phase answers it; anything else gets in {@code whole[0]} a reader of the commit and the
     * buffers written as segments after it, which the caller searches. Null with {@code whole[0]} 0 leaves the request
     * to the search action.
     */
    private DirectResponse.Hits searchBuffers(LiveDirectoryReader live, long handle, byte[] blob, SearchSourceBuilder source, boolean sorted,
                                              int room, long countLimit, int[] docs, float[] scores, long[] counts, long[] whole) {
        if (source.aggregations() != null && (source.minScore() != null || source.sorts() != null)) {
            // The aggregations' pass declines these anyway (aggregated): no buffers written for nothing.
            return null;
        }
        NativeMemory.queryStarted(0);
        if (source.aggregations() == null && sorted == false && source.minScore() == null) {
            int rc = NativeLive.searchLive(handle, live.view().id(), blob, room, countLimit, docs, scores, counts);
            NativeMemory.check(rc);
            if (rc != NativeBridge.OK) {
                return null;
            }
            if (counts[3] == 1) {
                counts[3] = 0;
                stats.liveQuery();
                return new DirectResponse.Hits(docs, scores, counts, null, null);
            }
        }
        long start = System.nanoTime();
        int rc = NativeLive.liveViewReader(handle, live.view().id(), blob, null, null, whole);
        NativeMemory.check(rc);
        if (rc != NativeBridge.OK) {
            // A buffer was taken for a flush since the view opened: the search action answers.
            whole[0] = 0;
            return null;
        }
        stats.liveReaderTime(System.nanoTime() - start);
        return null;
    }

    /** The aggregations' pass over the query: no hits (size 0), the total it counted, the aggregations as written. */
    private DirectResponse.Hits aggregated(long handle, byte[] blob, IndexService service, IndexReader reader, SearchSourceBuilder source, long countLimit, org.opensearch.core.xcontent.ToXContent.Params params) throws java.io.IOException {
        if (source.minScore() != null || source.sorts() != null) {
            return null;
        }
        // A concurrent (sliced) search reports terminated_early on a size-0 count. With one slice it is
        // known without replaying the count: a total answered from index statistics (match_all) or
        // a disabled total stops the count collector at once.
        boolean sliced = DirectAggs.slicing(cluster.get().getSettings(), cluster.get().state().metadata().settings(),
            service.getIndexSettings().getSettings());
        if (sliced) {
            if (reader.leaves().size() > 1) {
                return null;
            }
            if (slicedCountKnown(source) == false) {
                return null;
            }
        }
        NativeAggregations.Plan plan = DirectAggs.plan(source, service.mapperService(), reader);
        if (plan == null) {
            return null;
        }
        NativeMemory.queryStarted(0);
        DirectAggs.Result result = DirectAggs.run(handle, blob, plan, reader, countLimit, params);
        if (result == null) {
            return null;
        }
        long[] counts = new long[] { 0, result.total(), result.lowerBound() ? 1 : 0, 0, sliced && reader.leaves().isEmpty() == false ? 1 : 0 };
        return new DirectResponse.Hits(new int[1], new float[1], counts, null, null, result.json());
    }

    /** Whether the request's query-string parameters leave the answer as the body alone gives it. */
    private static boolean plainParams(RestRequest request) {
        for (String key : request.params().keySet()) {
            if (PLAIN_PARAMS.contains(key) == false) {
                return false;
            }
        }
        // The values the search action refuses stay its to refuse.
        if (request.hasParam("batched_reduce_size") && request.paramAsInt("batched_reduce_size", 512) < 2
            || request.hasParam("max_concurrent_shard_requests") && request.paramAsInt("max_concurrent_shard_requests", 5) < 1
            || request.hasParam("pre_filter_shard_size") && request.paramAsInt("pre_filter_shard_size", 1) < 1) {
            return false;
        }
        // A successful direct response covers the sole shard. On failure the
        // search action still decides whether partial results are allowed.
        String partial = request.param("allow_partial_search_results");
        if (partial != null && "true".equals(partial) == false && "false".equals(partial) == false) {
            return false;
        }
        request.paramAsBoolean("request_cache", true);
        request.paramAsBoolean("ccs_minimize_roundtrips", true);
        String preference = request.param("preference");
        return preference == null || preference.startsWith("_") == false || preference.equals("_local")
            || preference.equals("_primary") || preference.equals("_primary_first") || preference.equals("_primaryFirst");
    }

    /** The query-string parameters that override the body (size, from, track_total_hits, _source) and the response's shape. */
    private static DirectResponse.Shape applyParams(RestRequest request, SearchSourceBuilder source) {
        if (request.hasParam("size")) {
            source.size(request.paramAsInt("size", -1));
        }
        if (request.hasParam("from")) {
            source.from(request.paramAsInt("from", 0));
        }
        String tracked = request.param("track_total_hits");
        if (tracked != null) {
            if (tracked.equals("true") || tracked.equals("false")) {
                source.trackTotalHits(tracked.equals("true"));
            } else {
                source.trackTotalHitsUpTo(Integer.parseInt(tracked));
            }
        }
        boolean totalAsInt = request.paramAsBoolean("rest_total_hits_as_int", false);
        if (totalAsInt && source.trackTotalHitsUpTo() == null) {
            source.trackTotalHits(true);
        }
        FetchSourceContext fetch = FetchSourceContext.parseFromRestRequest(request);
        // A body's own `_source` next to `stored_fields` is left to OpenSearch (plainBody), so only the URL's is explicit here.
        boolean explicit = fetch != null;
        if (fetch == null) {
            fetch = source.fetchSource();
        }
        boolean none = DirectFields.none(source);
        if (none && explicit) {
            return null;
        }
        if (source.storedFields() != null && explicit == false && DirectFields.names(source).contains("_source") == false) {
            fetch = FetchSourceContext.DO_NOT_FETCH_SOURCE;
        }
        return new DirectResponse.Shape(fetch, totalAsInt, none == false);
    }

    private void reply(RestChannel channel, String index, SearchSourceBuilder source, org.opensearch.core.common.bytes.BytesReference json, long start, long totalHits, SourceLease lease) {
        long took = System.nanoTime() - start;
        stats.nativeQuery();
        stats.directSearch();
        stats.nativeTime(took);
        slowLog(index, took, source, totalHits);
        BytesRestResponse response = new BytesRestResponse(RestStatus.OK, "application/json", json);
        var body = lease != null && json instanceof org.opensearch.common.lease.Releasable r ? r : null;
        if (body != null) lease.transfer();
        boolean sent = false;
        try {
            channel.sendResponse(response);
            sent = true;
        } catch (RuntimeException | LinkageError failure) {
            // sendResponse releases the HTTP request on entry. Retrying the action
            // here could read a released request or send a second response.
            logger.warn("accelerated-search: failed to send the direct response", failure);
            channel.request().getHttpChannel().close();
        } finally {
            if (!sent && body != null) body.close();
        }
    }

    /** The query slow log, as the index's thresholds have it: the first level (warn down to trace) whose threshold the search took. */
    private void slowLog(String index, long tookNanos, SearchSourceBuilder source, long totalHits) {
        org.opensearch.common.settings.Settings settings = services.get(index).getIndexSettings().getSettings();
        Logger slow = LogManager.getLogger("index.search.slowlog.query");
        for (org.apache.logging.log4j.Level level : new org.apache.logging.log4j.Level[] {
            org.apache.logging.log4j.Level.WARN, org.apache.logging.log4j.Level.INFO,
            org.apache.logging.log4j.Level.DEBUG, org.apache.logging.log4j.Level.TRACE }) {
            org.opensearch.common.unit.TimeValue threshold = settings.getAsTime(
                "index.search.slowlog.threshold.query." + level.name().toLowerCase(java.util.Locale.ROOT),
                org.opensearch.common.unit.TimeValue.MINUS_ONE
            );
            if (threshold.nanos() >= 0 && tookNanos >= threshold.nanos()) {
                slow.log(level, "[{}][0] took[{}], took_millis[{}], total_hits[{}], search_type[QUERY_THEN_FETCH], total_shards[1], source[{}]",
                    index, org.opensearch.common.unit.TimeValue.timeValueNanos(tookNanos), tookNanos / 1_000_000, totalHits, source);
                return;
            }
        }
    }

    /** Whether the index, as it is now, lets a search through: no read block and no default search pipeline. */
    static boolean open(IndexService service) {
        org.opensearch.common.settings.Settings settings = service.getIndexSettings().getSettings();
        String pipeline = settings.get("index.search.default_pipeline");
        return settings.getAsBoolean("index.blocks.read", false) == false && (pipeline == null || pipeline.equals("_none"));
    }

    /** The request's body when it is a plain query, else null: the cost of leaving a request is a scan of the body's top-level names. */
    private SearchSourceBuilder plainBody(RestRequest request, IndexService service) throws java.io.IOException {
        try (XContentParser names = request.contentParser()) {
            if (names.nextToken() != XContentParser.Token.START_OBJECT) {
                return null;
            }
            boolean stored = false;
            boolean sourced = false;
            while (names.nextToken() == XContentParser.Token.FIELD_NAME) {
                if (PLAIN_NAMES.contains(names.currentName()) == false) {
                    return null;
                }
                stored |= names.currentName().equals("stored_fields");
                sourced |= names.currentName().equals("_source");
                if (stored && sourced) {
                    return null;
                }
                names.nextToken();
                names.skipChildren();
            }
        }
        SearchSourceBuilder source;
        try (XContentParser parser = request.contentParser()) {
            source = SearchSourceBuilder.fromXContent(parser);
        }
        return plain(source) && fieldSorts(source) ? source : null;
    }

    /** Whether a sliced size-0 search's terminated_early follows from the request alone: a match_all total or none. */
    static boolean slicedCountKnown(SearchSourceBuilder source) {
        Integer track = source.trackTotalHitsUpTo();
        boolean disabled = track != null && track == org.opensearch.search.internal.SearchContext.TRACK_TOTAL_HITS_DISABLED;
        org.opensearch.index.query.QueryBuilder q = source.query();
        return disabled || q == null || q instanceof org.opensearch.index.query.MatchAllQueryBuilder m && m.queryName() == null;
    }

    /** Whether every sort key is one the native sort reads: a field, score, script or geo-distance key, not a nested one. */
    static boolean fieldSorts(SearchSourceBuilder source) {
        if (source.sorts() == null) {
            return true;
        }
        for (org.opensearch.search.sort.SortBuilder<?> sort : source.sorts()) {
            boolean nested = sort instanceof org.opensearch.search.sort.FieldSortBuilder f ? f.getNestedSort() != null
                : sort instanceof org.opensearch.search.sort.ScriptSortBuilder sc ? sc.getNestedSort() != null
                : sort instanceof org.opensearch.search.sort.GeoDistanceSortBuilder g ? g.getNestedSort() != null
                : sort instanceof org.opensearch.search.sort.ScoreSortBuilder == false;
            if (nested) {
                return false;
            }
        }
        return true;
    }

    /**
     * The sorted search: fills {@code docs} and {@code counts}, and returns each hit's {@code "sort":[...]} member as
     * OpenSearch writes it (null when the native engine does not answer), with the max score a leading score key gives.
     */
    private static DirectResponse.Hits sortedHits(long handle, byte[] blob, SortAndFormats sorted, byte[] sortBlob, int room, long countLimit, int[] docs, long[] counts)
        throws java.io.IOException {
        org.apache.lucene.search.SortField[] fields = sorted.sort.getSort();
        long[] values = new long[Math.max(room, 1) * fields.length];
        byte[][] terms = new byte[1][];
        int rc = NativeSearch.searchSorted(handle, blob, sortBlob, Math.max(room, 1), countLimit, docs, values, counts, terms);
        NativeMemory.check(rc);
        if (rc != NativeBridge.OK) {
            return null;
        }
        int n = room == 0 ? 0 : (int) counts[0];
        counts[0] = n;
        org.apache.lucene.search.FieldDoc[] hits = SortEncoder.hits(fields, n, docs, values, terms[0]);
        String[] out = new String[n];
        for (int i = 0; i < n; i++) {
            try (org.opensearch.core.xcontent.XContentBuilder b = org.opensearch.common.xcontent.json.JsonXContent.contentBuilder()) {
                b.startObject();
                new org.opensearch.search.SearchSortValues(hits[i].fields, sorted.formats).toXContent(b, org.opensearch.core.xcontent.ToXContent.EMPTY_PARAMS);
                b.endObject();
                String json = b.toString();
                out[i] = json.substring(1, json.length() - 1);
            }
        }
        int score = -1;
        for (int k = fields.length - 1; k >= 0; k--) {
            if (fields[k].getType() == org.apache.lucene.search.SortField.Type.SCORE) {
                score = k;
            }
        }
        float[] scores = score < 0 ? null : new float[n];
        for (int i = 0; scores != null && i < n; i++) {
            scores[i] = (float) hits[i].fields[score];
        }
        String lead = n > 0 && fields[0].getType() == org.apache.lucene.search.SortField.Type.SCORE ? Float.toString((float) hits[0].fields[0]) : "null";
        return new DirectResponse.Hits(docs, scores, counts, out, lead, null, null, hits, sorted);
    }

    /** A body of only a query, paging and a total-hits setting: nothing else changes what the search does or returns. */
    static boolean plain(SearchSourceBuilder source) {
        return source.postFilter() == null
            && source.highlighter() == null
            && source.suggest() == null
            && source.collapse() == null
            && source.profile() == false
            && (source.rescores() == null || source.rescores().isEmpty())
            && DirectFields.shape(source)
            && (source.scriptFields() == null || source.scriptFields().isEmpty())
            && source.timeout() == null
            && source.terminateAfter() == 0
            && source.slice() == null
            && Boolean.TRUE.equals(source.explain()) == false
            && Boolean.TRUE.equals(source.version()) == false
            && Boolean.TRUE.equals(source.seqNoAndPrimaryTerm()) == false
            && source.trackScores() == false
            && source.pointInTimeBuilder() == null
            && (source.ext() == null || source.ext().isEmpty())
            && (source.indexBoosts() == null || source.indexBoosts().isEmpty())
            && source.size() <= MAX_SIZE
            && (source.getDerivedFieldsObject() == null || source.getDerivedFieldsObject().isEmpty())
            && (source.stats() == null || source.stats().isEmpty())
            && (source.searchPipelineSource() == null || source.searchPipelineSource().isEmpty());
    }
}
