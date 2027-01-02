/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.io.IOException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.Executor;
import java.util.concurrent.atomic.AtomicReferenceArray;

import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;
import org.apache.lucene.index.FilterLeafReader;
import org.apache.lucene.index.IndexReader;
import org.apache.lucene.index.LeafReader;
import org.apache.lucene.index.LeafReaderContext;
import org.apache.lucene.index.StoredFields;
import org.apache.lucene.search.FieldDoc;
import org.apache.lucene.search.ScoreDoc;
import org.apache.lucene.search.Sort;
import org.apache.lucene.search.SortField;
import org.apache.lucene.search.TopDocs;
import org.apache.lucene.search.TopFieldDocs;
import org.apache.lucene.search.TotalHits;
import org.opensearch.action.ActionRequest;
import org.opensearch.action.search.SearchAction;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.action.search.SearchResponse;
import org.opensearch.action.search.SearchType;
import org.opensearch.action.search.ShardSearchFailure;
import org.opensearch.action.support.ActionFilter;
import org.opensearch.action.support.ActionFilterChain;
import org.opensearch.cluster.ClusterState;
import org.opensearch.cluster.metadata.AliasMetadata;
import org.opensearch.cluster.metadata.IndexMetadata;
import org.opensearch.cluster.metadata.IndexNameExpressionResolver;
import org.opensearch.cluster.node.DiscoveryNode;
import org.opensearch.cluster.routing.GroupShardsIterator;
import org.opensearch.cluster.routing.ShardIterator;
import org.opensearch.cluster.routing.ShardRouting;
import org.opensearch.cluster.service.ClusterService;
import org.opensearch.common.document.DocumentField;
import org.opensearch.common.inject.Inject;
import org.opensearch.common.xcontent.XContentHelper;
import org.opensearch.common.xcontent.json.JsonXContent;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.action.ActionResponse;
import org.opensearch.core.common.bytes.BytesArray;
import org.opensearch.core.common.bytes.BytesReference;
import org.opensearch.core.common.io.stream.StreamInput;
import org.opensearch.core.common.io.stream.StreamOutput;
import org.opensearch.core.index.shard.ShardId;
import org.opensearch.core.xcontent.MediaTypeRegistry;
import org.opensearch.core.xcontent.ToXContent;
import org.opensearch.core.xcontent.XContentBuilder;
import org.opensearch.index.IndexService;
import org.opensearch.index.engine.Engine;
import org.opensearch.index.mapper.Uid;
import org.opensearch.index.shard.IndexShard;
import org.opensearch.index.shard.IndexShardState;
import org.opensearch.indices.IndicesService;
import org.opensearch.search.DocValueFormat;
import org.opensearch.search.SearchHit;
import org.opensearch.search.SearchHits;
import org.opensearch.search.SearchShardTarget;
import org.opensearch.search.SearchSortValues;
import org.opensearch.search.builder.SearchSourceBuilder;
import org.opensearch.search.fetch.subphase.FetchSourceContext;
import org.opensearch.search.internal.InternalSearchResponse;
import org.opensearch.tasks.CancellableTask;
import org.opensearch.tasks.Task;
import org.opensearch.core.tasks.TaskCancelledException;
import org.opensearch.threadpool.ThreadPool;
import org.opensearch.transport.TransportChannel;
import org.opensearch.transport.TransportException;
import org.opensearch.transport.TransportRequest;
import org.opensearch.transport.TransportRequestOptions;
import org.opensearch.core.transport.TransportResponse;
import org.opensearch.transport.TransportResponseHandler;
import org.opensearch.transport.TransportService;

/**
 * The direct search at the search action: a plain search on an accelerated index answered after every action filter
 * before it -- the security plugin's authentication, index-privilege check and audit log among them -- has let it
 * through, and inside the search action's task, so it can be cancelled and listed. The shards are searched natively
 * where they live: local shards in this node's search pool, other nodes' shards with one transport hop each that
 * returns their top {@code from + size} hits already fetched. The coordinating node merges hits, totals and the max
 * score as the search action's reduce does (score or sort order, then shard index, then document).
 *
 * <p>A shard whose reader is filtered by the security plugin (document- or field-level security, field masking,
 * compliance read history) or by any other wrapper it does not know declines, and the whole request goes on to
 * the search action untouched.
 */
final class DirectShardSearch implements ActionFilter {
    private static final Logger logger = LogManager.getLogger(DirectShardSearch.class);

    /** The shard-level request; a name in the search action's family, like the search action's own phases. */
    static final String SHARD_ACTION = "indices:data/read/search[accelerated/direct]";
    private static final String SECURITY_LEAF = "org.opensearch.security.configuration.DlsFlsFilterLeafReader";
    private static final String SECURITY_DIRECTORY = SECURITY_LEAF + "$DlsFlsDirectoryReader";

    private static volatile DirectShardSearch instance;
    private static volatile IndicesService indices;
    private static volatile TransportService transport;

    private final DirectSearch direct;
    private final SearchStats stats;
    private final java.util.function.Supplier<ClusterService> cluster;
    private final java.util.function.Supplier<IndexNameExpressionResolver> resolver;
    /**
     * Whether the security plugin is installed. Its reader for a user with document-level security reads the action
     * from the thread context, where only a transport request puts it; a local shard is opened with the search
     * action's name there, as a shard request from this node would carry.
     */
    private final boolean security;
    private volatile Executor executor;

    DirectShardSearch(DirectSearch direct, SearchStats stats, java.util.function.Supplier<ClusterService> cluster,
                      java.util.function.Supplier<IndexNameExpressionResolver> resolver, boolean security) {
        this.direct = direct;
        this.security = security;
        this.stats = stats;
        this.cluster = cluster;
        this.resolver = resolver;
        instance = this;
    }

    void executor(Executor executor) {
        this.executor = executor;
    }

    /** Hands the node's indices and transport services to this class and registers the shard-level handler. */
    public static final class Holder {
        @Inject
        public Holder(IndicesService indicesService, TransportService transportService) {
            indices = indicesService;
            transport = transportService;
            transportService.registerRequestHandler(SHARD_ACTION, ThreadPool.Names.SEARCH, ShardRequest::new, DirectShardSearch::onShardRequest);
        }
    }

    @Override
    public int order() {
        // Last: after the security plugin (Integer.MIN_VALUE) and the plugin's own request rewrites.
        return Integer.MAX_VALUE;
    }

    @Override
    public <Request extends ActionRequest, Response extends ActionResponse> void apply(
        Task task, String action, Request request, org.opensearch.action.support.ActionRequestMetadata<Request, Response> metadata,
        ActionListener<Response> listener, ActionFilterChain<Request, Response> chain
    ) {
        Plan plan = null;
        if (SearchAction.NAME.equals(action) && request instanceof SearchRequest search && executor != null && indices != null) {
            try {
                plan = plan(search);
            } catch (Exception | LinkageError e) {
                stats.directFallback(DirectFallback.PLANNING_FAILURE);
                logger.debug("accelerated-search: direct search left to the search action", e);
            }
        }
        if (plan == null) {
            chain.proceed(task, action, request, listener);
            return;
        }
        @SuppressWarnings("unchecked")
        ActionListener<SearchResponse> answer = (ActionListener<SearchResponse>) (ActionListener<?>) listener;
        Runnable leave = () -> chain.proceed(task, action, request, listener);
        Plan p = plan;
        try {
            executor.execute(() -> run(p, task, answer, leave));
        } catch (java.util.concurrent.RejectedExecutionException e) {
            stats.directFallback(DirectFallback.EXECUTOR_REJECTED);
            leave.run();
        }
    }

    /** What to search: the one index's shards, the copy of each, and the request's paging. */
    private record Plan(String index, SearchSourceBuilder source, ShardRouting[] copies, DirectWindow window, long start) {}

    private Plan decline(DirectFallback reason) {
        stats.directFallback(reason);
        return null;
    }

    private Plan plan(SearchRequest search) {
        long start = System.nanoTime();
        ClusterService clusterService = cluster.get();
        ClusterState state = clusterService.state();
        // A concrete stock index cannot use the direct action. Avoid rebuilding the
        // search source and resolving the same name again before ordinary dispatch.
        if (search.indices().length == 1) {
            IndexMetadata index = state.metadata().index(search.indices()[0]);
            if (index != null && org.lucenerust.opensearch.engine.AcceleratedEngineSupport.openSearchEngine(index.getSettings())) {
                return decline(DirectFallback.INDEX);
            }
        }
        SearchSourceBuilder source = search.source();
        if (source == null || search.scroll() != null || search.searchType() != SearchType.QUERY_THEN_FETCH
            || search.pointInTimeBuilder() != null || search.pipeline() != null && search.pipeline().equals("_none") == false
            || source.aggregations() != null || source.docValueFields() != null || source.storedFields() != null
            || DirectSearch.plain(source) == false || DirectSearch.fieldSorts(source) == false || onlyPlainParts(source) == false
            || search.getCancelAfterTimeInterval() != null || DirectGuard.clusterTimeouts(clusterService.getClusterSettings())) {
            return decline(DirectFallback.REQUEST);
        }
        String preference = search.preference();
        if (preference != null && preference.startsWith("_") && preference.equals("_local") == false
            && preference.equals("_primary") == false && preference.equals("_primary_first") == false) {
            return decline(DirectFallback.PREFERENCE);
        }
        for (String expression : search.indices()) {
            if (expression.indexOf(':') >= 0) {
                return decline(DirectFallback.ROUTING);
            }
        }
        String[] concrete = resolver.get().concreteIndexNames(state, search);
        if (concrete.length != 1) {
            return decline(DirectFallback.INDEX);
        }
        IndexMetadata meta = state.metadata().index(concrete[0]);
        if (meta == null || eligible(meta.getSettings()) == false || state.blocks().indexBlocked(org.opensearch.cluster.block.ClusterBlockLevel.READ, concrete[0])) {
            return decline(DirectFallback.INDEX);
        }
        for (AliasMetadata alias : meta.getAliases().values()) {
            if (alias.filteringRequired()) {
                return decline(DirectFallback.ALIAS);
            }
        }
        String pipeline = meta.getSettings().get("index.search.default_pipeline");
        if (pipeline != null && pipeline.equals("_none") == false) {
            return decline(DirectFallback.PIPELINE);
        }
        DirectSearch.KnnSource knn = DirectSearch.knnSource(meta, source.query(), source.fetchSource(), source.storedFields(), DirectSearch.defaultExcludes(clusterService));
        if (knn == null) {
            return decline(DirectFallback.REQUEST);
        }
        if (knn.fetch() != source.fetchSource()) {
            // The search pipeline's k-NN excludes, on a copy: a search left to the search action is the caller's own.
            source = source.shallowCopy().fetchSource(knn.fetch());
        }
        DirectWindow window = DirectWindow.plan(source, meta.getSettings().getAsInt("index.max_result_window", 10_000));
        if (window == null) {
            return decline(DirectFallback.WINDOW);
        }
        Map<String, java.util.Set<String>> routing = resolver.get().resolveSearchRouting(state, search.routing(), search.indices());
        GroupShardsIterator<ShardIterator> groups = clusterService.operationRouting().searchShards(state, concrete, routing, preference);
        String local = state.nodes().getLocalNodeId();
        ShardRouting[] copies = new ShardRouting[groups.size()];
        int i = 0;
        for (ShardIterator group : groups) {
            ShardRouting chosen = null;
            for (ShardRouting copy : group) {
                if (copy.active() == false) {
                    continue;
                }
                if (chosen == null || preference == null && local.equals(copy.currentNodeId()) && local.equals(chosen.currentNodeId()) == false) {
                    chosen = copy;
                }
            }
            DiscoveryNode node = chosen == null ? null : state.nodes().get(chosen.currentNodeId());
            if (node == null || node.getAttributes().containsKey(org.lucenerust.opensearch.join.JoinRequestFilter.NODE_ATTRIBUTE) == false) {
                // A stock node in a mixed cluster has no shard-level handler: the search action searches it.
                return decline(DirectFallback.ROUTING);
            }
            copies[i++] = chosen;
        }
        return new Plan(concrete[0], source, copies, window, start);
    }

    /**
     * Whether the body holds nothing but the parts this path answers: a copy of just those parts equals it. The REST
     * shortcut checks the body's top-level names instead; here the body is already parsed.
     */
    static boolean onlyPlainParts(SearchSourceBuilder source) {
        SearchSourceBuilder plain = new SearchSourceBuilder();
        if (source.query() != null) {
            plain.query(source.query());
        }
        if (source.size() >= 0) {
            plain.size(source.size());
        }
        if (source.from() >= 0) {
            plain.from(source.from());
        }
        if (source.trackTotalHitsUpTo() != null) {
            plain.trackTotalHitsUpTo(source.trackTotalHitsUpTo());
        }
        if (source.sorts() != null) {
            source.sorts().forEach(plain::sort);
        }
        if (source.fetchSource() != null) {
            plain.fetchSource(source.fetchSource());
        }
        if (source.searchAfter() != null) {
            plain.searchAfter(source.searchAfter());
        }
        if (source.minScore() != null) {
            plain.minScore(source.minScore());
        }
        return plain.equals(source);
    }

    /** Stock k-NN beside this plugin: its own codec and search processors serve {@code index.knn} indices. */
    private static final boolean STOCK_KNN = AcceleratedSearchPlugin.stockKnnInstalled();

    private static boolean eligible(org.opensearch.common.settings.Settings settings) {
        return org.lucenerust.opensearch.engine.AcceleratedEngineSupport.servedByRust(settings)
            && org.lucenerust.opensearch.engine.AcceleratedEngineSupport.REALTIME_SEARCH.get(settings) == false
            && settings.getAsBoolean("index.derived_source.enabled", false) == false
            && (org.lucenerust.opensearch.knn.KnnSettings.KNN_INDEX.get(settings) == false || STOCK_KNN == false);
    }

    /** One shard's answer: its top hits, its total and whether that total is a lower bound. */
    private static final class ShardHits {
        final int shardIndex;
        final ShardId shardId;
        final String node;
        long total;
        boolean lowerBound;
        float maxScore = Float.NaN;
        ScoreDoc[] top = new ScoreDoc[0];
        /** Local: the open searcher whose documents the hits are; remote: the hits as fetched there. */
        Engine.Searcher searcher;
        /** Local: the shard, whose search statistics count the fetch. */
        IndexShard shard;
        SearchHit[] fetched;
        /** The shard's sort (for merging) and, for a local shard, the formats its sort values are shown in. */
        Sort sort;
        DocValueFormat[] formats;
        /** The shard's range of the primary sort field, which orders shards as the search action's can-match phase does. */
        org.opensearch.search.sort.MinAndMax<?> minMax;

        ShardHits(int shardIndex, ShardId shardId, String node) {
            this.shardIndex = shardIndex;
            this.shardId = shardId;
            this.node = node;
        }
    }

    private void run(Plan plan, Task task, ActionListener<SearchResponse> listener, Runnable leave) {
        if (task instanceof CancellableTask cancellable && cancellable.isCancelled()) {
            listener.onFailure(new TaskCancelledException("cancelled"));
            return;
        }
        ShardRouting[] copies = plan.copies();
        AtomicReferenceArray<ShardHits> results = new AtomicReferenceArray<>(copies.length);
        DirectCompletion completion = new DirectCompletion(
            (reason, stop) -> finish(plan, task, results, reason, stop, listener, leave)
        );
        completion.coordinate(() -> {
            dispatch(plan, task, results, completion);
            return true;
        });
    }

    private void dispatch(Plan plan, Task task, AtomicReferenceArray<ShardHits> results, DirectCompletion completion) {
        ShardRouting[] copies = plan.copies();
        String local = cluster.get().state().nodes().getLocalNodeId();
        Map<String, List<Integer>> byNode = new HashMap<>();
        List<Map.Entry<String, List<Integer>>> remote = new ArrayList<>();
        List<Integer> locals = new ArrayList<>();
        for (int i = 0; i < copies.length; i++) {
            if (local.equals(copies[i].currentNodeId()) == false) {
                byNode.computeIfAbsent(copies[i].currentNodeId(), n -> new ArrayList<>()).add(i);
            } else {
                locals.add(i);
            }
        }
        remote.addAll(byNode.entrySet());
        for (Map.Entry<String, List<Integer>> e : remote) {
            completion.submit(slot -> send(plan, task, results, local, e, slot));
        }
        // The first local shard runs inline after the rest have been submitted.
        for (int k = locals.size() - 1; k >= 0; k--) {
            int i = locals.get(k);
            boolean inline = k == 0;
            completion.submit(slot -> {
                Runnable search = () -> slot.complete(() -> searchInto(plan, task, i, local, results, completion));
                if (inline) {
                    search.run();
                } else {
                    executor.execute(search);
                }
            });
        }
    }

    private void send(Plan plan, Task task, AtomicReferenceArray<ShardHits> results, String local,
                      Map.Entry<String, List<Integer>> e, DirectCompletion.Slot slot) {
        ShardRouting[] copies = plan.copies();
        DiscoveryNode node = cluster.get().state().nodes().get(e.getKey());
        int[] positions = e.getValue().stream().mapToInt(Integer::intValue).toArray();
        int[] shardIds = new int[positions.length];
        for (int k = 0; k < positions.length; k++) {
            shardIds[k] = copies[positions[k]].shardId().id();
        }
        ShardRequest request = new ShardRequest(plan.index(), shardIds, plan.source(), plan.window().room(), plan.window().countLimit());
        if (task != null) {
            request.setParentTask(local, task.getId());
        }
        transport.sendRequest(node, SHARD_ACTION, request, TransportRequestOptions.EMPTY, new TransportResponseHandler<ShardResponse>() {
            @Override
            public ShardResponse read(StreamInput in) throws IOException {
                return new ShardResponse(in);
            }

            @Override
            public void handleResponse(ShardResponse response) {
                slot.complete(() -> {
                    if (response.declined) {
                        return false;
                    }
                    for (int k = 0; k < positions.length; k++) {
                        ShardHits s = new ShardHits(positions[k], copies[positions[k]].shardId(), e.getKey());
                        s.total = response.totals[k];
                        s.lowerBound = response.lowerBounds[k];
                        s.maxScore = response.maxScores[k];
                        s.fetched = response.hits[k];
                        s.sort = response.sort;
                        s.minMax = response.minMaxes[k];
                        s.top = toScoreDocs(response.hits[k], response.docs[k], positions[k]);
                        results.set(positions[k], s);
                    }
                    return true;
                });
            }

            @Override
            public void handleException(TransportException exp) {
                slot.fail(exp);
            }

            @Override
            public String executor() {
                return ThreadPool.Names.SAME;
            }
        });
    }

    @SuppressWarnings("try")
    private boolean searchInto(Plan plan, Task task, int i, String local, AtomicReferenceArray<ShardHits> results,
                               DirectCompletion completion) throws Exception {
        if (completion.declined()) {
            return false;
        }
        try (NativeMemory.Scope scope = DirectGuard.scope(task)) {
            ShardHits hits = searchLocal(plan.copies()[i].shardId(), i, plan.source(), plan.window().room(), plan.window().countLimit(), local);
            // Publish ownership before scope.close(), which can itself throw.
            results.set(i, hits);
            return hits != null;
        }
    }

    /** The index settings of the shards searched on this node, or empty when none was. */
    private static org.opensearch.common.settings.Settings localSettings(AtomicReferenceArray<ShardHits> results) {
        for (int i = 0; i < results.length(); i++) {
            ShardHits s = results.get(i);
            if (s != null && s.shard != null) {
                return s.shard.indexSettings().getSettings();
            }
        }
        return org.opensearch.common.settings.Settings.EMPTY;
    }

    private static ScoreDoc[] toScoreDocs(SearchHit[] hits, int[] docs, int shardIndex) {
        ScoreDoc[] out = new ScoreDoc[hits.length];
        for (int i = 0; i < hits.length; i++) {
            Object[] raw = hits[i].getRawSortValues();
            out[i] = raw != null && raw.length > 0 ? new FieldDoc(docs[i], hits[i].getScore(), raw, shardIndex) : new ScoreDoc(docs[i], hits[i].getScore(), shardIndex);
        }
        return out;
    }

    /** Searches a shard of this node; null when it declines (not answered natively, or a filtered reader). */
    private ShardHits searchLocal(ShardId shardId, int shardIndex, SearchSourceBuilder source, int room, long countLimit, String node) throws Exception {
        IndexService service = indices.indexService(shardId.getIndex());
        IndexShard shard = service == null ? null : service.getShardOrNull(shardId.id());
        if (shard == null || shard.state() != IndexShardState.STARTED || service.mapperService().hasNested()
            || SearchFlags.of(service.getIndexSettings()).enabled() == false || DirectSearch.open(service) == false
            || service.getIndexSettings().getValue(AcceleratedSearchPlugin.FETCH_ENABLED) == false) {
            return null;
        }
        Engine.Searcher searcher = acquire(shard);
        boolean keep = false;
        try {
            Access access = access(searcher.getIndexReader(), service.index().getName());
            if (access == null) {
                return null;
            }
            long queryStart = System.nanoTime();
            DirectResponse.Hits hits = direct.search(service, shardId.id(), true, searcher.getIndexReader(), source, access.documents(), room, countLimit, ToXContent.EMPTY_PARAMS);
            if (hits == null) {
                return null;
            }
            // Counted per shard, as the search action's query phase counts native shard searches.
            stats.nativeQuery();
            ShardSearchCounts.query(shard, System.nanoTime() - queryStart);
            ShardHits s = new ShardHits(shardIndex, shardId, node);
            s.shard = shard;
            long[] counts = hits.counts();
            int found = (int) counts[0];
            s.total = counts[1];
            s.lowerBound = counts[2] == 1;
            ScoreDoc[] top = new ScoreDoc[found];
            for (int i = 0; i < found; i++) {
                float score = hits.scores() == null ? Float.NaN : hits.scores()[i];
                if (hits.fieldDocs() != null) {
                    FieldDoc fd = hits.fieldDocs()[i];
                    top[i] = new FieldDoc(fd.doc, score, fd.fields, shardIndex);
                } else {
                    top[i] = new ScoreDoc(hits.docs()[i], score, shardIndex);
                }
            }
            s.top = top;
            s.maxScore = found == 0 ? Float.NaN : hits.fieldDocs() == null ? top[0].score
                : scoreLeads(hits.sorted()) && hits.maxScore() != null && hits.maxScore().equals("null") == false ? Float.parseFloat(hits.maxScore()) : Float.NaN;
            s.searcher = searcher;
            org.opensearch.search.sort.FieldSortBuilder primary = org.opensearch.search.sort.FieldSortBuilder.getPrimaryFieldSortOrNull(source);
            if (primary != null) {
                s.minMax = org.opensearch.search.sort.FieldSortBuilder.getMinMaxOrNull(
                    service.newQueryShardContext(shardId.id(), new org.apache.lucene.search.IndexSearcher(searcher.getIndexReader()), System::currentTimeMillis, null),
                    primary
                );
            }
            if (hits.sorted() != null) {
                s.formats = hits.sorted().formats;
                s.sort = hits.sorted().sort;
            }
            keep = true;
            return s;
        } finally {
            if (keep == false) {
                DirectCompletion.release(searcher);
            }
        }
    }

    private static final String SECURITY_ACTION = "_opendistro_security_action_name";

    private Engine.Searcher acquire(IndexShard shard) {
        org.opensearch.common.util.concurrent.ThreadContext context = transport.getThreadPool().getThreadContext();
        if (security == false || context.getTransient(SECURITY_ACTION) != null) {
            return shard.acquireSearcher("direct_search");
        }
        org.opensearch.common.util.concurrent.ThreadContext.StoredContext restore = context.newStoredContext(true);
        try {
            context.putTransient(SECURITY_ACTION, SearchAction.NAME);
            return shard.acquireSearcher("direct_search");
        } finally {
            restore.restore();
        }
    }

    /** Whether a sort's first key is the score, descending: the only sorted search that reports a max score, as the query phase does. */
    private static boolean scoreLeads(org.opensearch.search.sort.SortAndFormats sorted) {
        SortField first = sorted == null ? null : sorted.sort.getSort()[0];
        return first != null && first.getType() == SortField.Type.SCORE && first.getReverse() == false;
    }

    /** What a shard's reader lets this path do: search it, with the user's document-level query as a filter when there is one. */
    record Access(org.apache.lucene.search.Query documents) {}

    private static final Access OPEN = new Access(null);

    /**
     * Whether this path may search the reader, and under which document filter. Every layer between it and the
     * engine's must be OpenSearch's own pass-through wrapper, this plugin's, or the security plugin's leaf with no
     * field-level or masking rule and no compliance read history. (The native reader view and the stored-field visitor
     * would honour field rules, but returning hits through that leaf's field filter measured slower than the search
     * action.) Null when the search is left to the search action.
     */
    static Access access(IndexReader reader, String index) {
        boolean secured = false;
        for (LeafReaderContext ctx : reader.leaves()) {
            LeafReader leaf = ctx.reader();
            while (leaf instanceof FilterLeafReader wrapper) {
                if (SECURITY_LEAF.equals(leaf.getClass().getName())) {
                    if (leafRestricts(wrapper, index)) {
                        return null;
                    }
                    secured = true;
                } else if (leaf.getClass().getName().startsWith("org.opensearch.security.")
                    || leaf.getClass().getName().startsWith("org.opensearch.") == false
                    && leaf.getClass().getName().startsWith("org.lucenerust.") == false) {
                    return null;
                }
                leaf = wrapper.getDelegate();
            }
        }
        return secured ? documentRule(reader) : OPEN;
    }

    /** Whether the security leaf has a field-level or masking rule, or audits read history: those go to the search action. */
    private static boolean leafRestricts(FilterLeafReader leaf, String index) {
        try {
            if (Boolean.TRUE.equals(call(field(leaf, "flsRule"), "isAllowAll")) == false
                || Boolean.TRUE.equals(call(field(leaf, "fmRule"), "isAllowAll")) == false) {
                return true;
            }
            Object compliance = call(field(leaf, "auditlog"), "getComplianceConfig");
            return compliance != null && Boolean.TRUE.equals(call(compliance, "readHistoryEnabledForIndex", index));
        } catch (ReflectiveOperationException | RuntimeException e) {
            return true;
        }
    }

    /**
     * The user's document-level query from the security plugin's directory reader. For a search action that plugin
     * does not filter the reader's live documents by it: it adds the query to the search's own as a filter in its
     * shard phases, which this path never runs, so this path adds it the same way. Null when the security leaf has no
     * such directory reader above it.
     */
    private static Access documentRule(IndexReader reader) {
        for (IndexReader r = reader; r instanceof org.apache.lucene.index.FilterDirectoryReader wrapper; r = wrapper.getDelegate()) {
            if (SECURITY_DIRECTORY.equals(r.getClass().getName())) {
                try {
                    Object query = field(r, "dlsQuery");
                    return query == null ? OPEN : new Access((org.apache.lucene.search.Query) query);
                } catch (ReflectiveOperationException | RuntimeException e) {
                    return null;
                }
            }
        }
        return null;
    }

    private static Object field(Object target, String name) throws ReflectiveOperationException {
        java.lang.reflect.Field f = target.getClass().getDeclaredField(name);
        f.setAccessible(true);
        return f.get(target);
    }

    private static Object call(Object target, String name, String... args) throws ReflectiveOperationException {
        Class<?>[] types = new Class<?>[args.length];
        java.util.Arrays.fill(types, String.class);
        for (Class<?> c = target.getClass(); c != null; c = c.getSuperclass()) {
            try {
                java.lang.reflect.Method m = c.getDeclaredMethod(name, types);
                m.setAccessible(true);
                return m.invoke(target, (Object[]) args);
            } catch (NoSuchMethodException e) {
                // declared higher up
            }
        }
        throw new NoSuchMethodException(name);
    }

    @SuppressWarnings("try")
    private void finish(Plan plan, Task task, AtomicReferenceArray<ShardHits> results, DirectFallback reason, RuntimeException stopped,
                        ActionListener<SearchResponse> listener, Runnable leave) {
        try {
            // The outcome first, then exactly one of: a response, a failure, or the search action.
            SearchResponse response = null;
            RuntimeException failure = DirectCompletion.failure(task, stopped);
            if (failure == null && reason == null) {
                try {
                    // The fetch of the local shards' hits, charged to the request breaker like the shard searches.
                    SearchResponse merged;
                    try (NativeMemory.Scope scope = DirectGuard.scope(task)) {
                        merged = merge(plan, results);
                    }
                    response = merged;
                } catch (Exception | LinkageError e) {
                    failure = DirectGuard.stopped(e);
                    if (failure == null) {
                        logger.debug("accelerated-search: direct search left to the search action", e);
                    }
                }
            }
            // Stored fields can take long enough for cancellation to arrive during merge.
            failure = DirectCompletion.failure(task, failure);
            if (failure != null) {
                listener.onFailure(failure);
            } else if (response == null) {
                stats.directFallback(reason == null ? DirectFallback.MERGE : reason);
                leave.run();
            } else {
                long took = System.nanoTime() - plan.start();
                stats.directSearch();
                stats.nativeTime(took);
                listener.onResponse(response);
            }
        } finally {
            for (int i = 0; i < results.length(); i++) {
                ShardHits s = results.get(i);
                if (s != null && s.searcher != null) {
                    DirectCompletion.release(s.searcher);
                }
            }
        }
    }

    private static SearchResponse merge(Plan plan, AtomicReferenceArray<ShardHits> results) throws IOException {
        int n = results.length();
        SearchSourceBuilder source = plan.source();
        Sort sort = null;
        TopDocs[] perShard = source.sorts() != null ? new TopFieldDocs[n] : new TopDocs[n];
        long total = 0;
        boolean lowerBound = false;
        float maxScore = Float.NaN;
        for (int i = 0; i < n; i++) {
            ShardHits s = results.get(i);
            if (s == null) {
                return null;
            }
            total += Math.max(s.total, 0);
            lowerBound |= s.lowerBound;
            if (Float.isNaN(s.maxScore) == false) {
                maxScore = Float.isNaN(maxScore) ? s.maxScore : Math.max(maxScore, s.maxScore);
            }
        }
        if (source.sorts() != null) {
            // The shard's sort, rebuilt on the coordinating node only for its order: compare raw values as Lucene merges them.
            sort = mergeSort(results);
            if (sort == null) {
                return null;
            }
            for (int i = 0; i < n; i++) {
                ShardHits s = results.get(i);
                FieldDoc[] docs = new FieldDoc[s.top.length];
                for (int k = 0; k < docs.length; k++) {
                    docs[k] = (FieldDoc) s.top[k];
                }
                perShard[i] = new TopFieldDocs(new TotalHits(Math.max(s.total, 0), TotalHits.Relation.EQUAL_TO), docs, sort.getSort());
            }
        } else {
            for (int i = 0; i < n; i++) {
                ShardHits s = results.get(i);
                perShard[i] = new TopDocs(new TotalHits(Math.max(s.total, 0), TotalHits.Relation.EQUAL_TO), s.top);
            }
        }
        int[] original = shardOrder(source, results);
        for (int i = 0; i < n; i++) {
            for (ScoreDoc d : results.get(original[i]).top) {
                d.shardIndex = i;
            }
        }
        TopDocs[] ordered = sort == null ? new TopDocs[n] : new TopFieldDocs[n];
        for (int i = 0; i < n; i++) {
            ordered[i] = perShard[original[i]];
        }
        perShard = ordered;
        TopDocs merged = sort == null ? TopDocs.merge(plan.window().from(), plan.window().size(), perShard) : TopDocs.merge(sort, plan.window().from(), plan.window().size(), (TopFieldDocs[]) perShard);
        SearchHit[] hits = page(source, results, merged, original);
        if (hits == null) {
            return null;
        }
        TotalHits totalHits = plan.window().total(total, lowerBound);
        if (plan.window().size() == 0 || hits.length == 0 && total == 0) {
            maxScore = Float.NaN;
        }
        SearchHits searchHits = new SearchHits(hits, totalHits, maxScore);
        InternalSearchResponse internal = new InternalSearchResponse(searchHits, null, null, null, false, null, 1);
        long tookMillis = (System.nanoTime() - plan.start()) / 1_000_000;
        return new SearchResponse(internal, null, n, n, 0, tookMillis, ShardSearchFailure.EMPTY_ARRAY, SearchResponse.Clusters.EMPTY);
    }

    /** The page's hits: remote ones as fetched there, local ones read from their shard's stored fields. Null when a hit cannot be shown. */
    private static SearchHit[] page(SearchSourceBuilder source, AtomicReferenceArray<ShardHits> results, TopDocs merged, int[] original) throws IOException {
        int n = results.length();
        // Hits per shard and position, so each local shard reads its stored fields with one StoredFields.
        Map<ScoreDoc, Integer> rank = new IdentityHashMap<>();
        for (int i = 0; i < n; i++) {
            ScoreDoc[] top = results.get(i).top;
            for (int k = 0; k < top.length; k++) {
                rank.put(top[k], k);
            }
        }
        SearchHit[] hits = new SearchHit[merged.scoreDocs.length];
        StoredFields[] stored = new StoredFields[n];
        long[] fetchNanos = new long[n];
        DirectResponse.HitFields visitor = null;
        FetchSourceContext fetch = source.fetchSource();
        boolean wantSource = fetch == null || fetch.fetchSource();
        boolean asStored = DirectSearch.vectorsAsStored(localSettings(results));
        try {
            for (int h = 0; h < hits.length; h++) {
                ScoreDoc d = merged.scoreDocs[h];
                int shard = original[d.shardIndex];
                ShardHits s = results.get(shard);
                SearchHit hit;
                if (s.fetched != null) {
                    hit = s.fetched[rank.get(d)];
                } else {
                    if (stored[shard] == null) {
                        stored[shard] = s.searcher.getIndexReader().storedFields();
                    }
                    if (visitor == null) {
                        visitor = new DirectResponse.HitFields(wantSource);
                    }
                    long fetchStart = System.nanoTime();
                    hit = localHit(stored[shard], visitor, d, fetch, wantSource, s.formats);
                    fetchNanos[shard] += System.nanoTime() - fetchStart;
                    if (hit == null) {
                        return null;
                    }
                }
                hit.shard(new SearchShardTarget(s.node, s.shardId, null, null));
                hits[h] = hit;
            }
            for (int i = 0; i < n; i++) {
                if (stored[i] != null) {
                    // As the fetch phase counts: on the shards that had hits on the page.
                    ShardSearchCounts.fetch(results.get(i).shard, fetchNanos[i]);
                }
            }
        } finally {
            DirectSearch.vectorsRead(asStored);
        }
        return hits;
    }

    /**
     * The shards in the order the search action numbers them: by shard, unless the primary sort is on a field and
     * every shard knows that field's range, when the can-match phase orders them by it (ties between equal sort
     * values across shards then fall to the same shard first).
     */
    private static int[] shardOrder(SearchSourceBuilder source, AtomicReferenceArray<ShardHits> results) {
        int n = results.length();
        Integer[] order = new Integer[n];
        for (int i = 0; i < n; i++) {
            order[i] = i;
        }
        org.opensearch.search.sort.FieldSortBuilder primary = org.opensearch.search.sort.FieldSortBuilder.getPrimaryFieldSortOrNull(source);
        if (primary != null && n > 1) {
            Class<?> type = null;
            boolean any = false;
            boolean same = true;
            for (int i = 0; i < n; i++) {
                org.opensearch.search.sort.MinAndMax<?> mm = results.get(i).minMax;
                if (mm != null) {
                    any = true;
                    same &= type == null || type == mm.getMin().getClass();
                    type = mm.getMin().getClass();
                }
            }
            if (any && same) {
                @SuppressWarnings({ "unchecked", "rawtypes" })
                java.util.Comparator<org.opensearch.search.sort.MinAndMax<?>> byRange = (java.util.Comparator) org.opensearch.search.sort.MinAndMax.getComparator(primary.order());
                java.util.Arrays.sort(order, java.util.Comparator.<Integer, org.opensearch.search.sort.MinAndMax<?>>comparing(i -> results.get(i).minMax, byRange)
                    .thenComparing(i -> results.get(i).shardId));
            }
        }
        int[] out = new int[n];
        for (int i = 0; i < n; i++) {
            out[i] = order[i];
        }
        return out;
    }

    /** The order the shards' sorted hits merge in, from the native sort's field types (score, then the fields as given). */
    private static Sort mergeSort(AtomicReferenceArray<ShardHits> results) {
        for (int i = 0; i < results.length(); i++) {
            ShardHits s = results.get(i);
            if (s.sort != null) {
                return s.sort;
            }
        }
        return null;
    }

    private static SearchHit localHit(StoredFields stored, DirectResponse.HitFields visitor, ScoreDoc d, FetchSourceContext fetch, boolean wantSource, DocValueFormat[] sortFormats)
        throws IOException {
        visitor.reset();
        stored.document(d.doc, visitor);
        if (visitor.idLength < 0 || wantSource && visitor.sourceLength < 0) {
            return null;
        }
        return hit(d.doc, Uid.decodeId(visitor.id, 0, visitor.idLength), visitor.routing, visitor.ignored,
            wantSource ? sourceBytes(visitor, fetch) : null, d, sortFormats);
    }

    private static SearchHit hit(int doc, String id, String routing, List<String> ignored, BytesReference source, ScoreDoc d, DocValueFormat[] sortFormats) {
        Map<String, DocumentField> meta = new HashMap<>(2);
        if (routing != null) {
            meta.put("_routing", new DocumentField("_routing", List.of(routing)));
        }
        if (ignored.isEmpty() == false) {
            meta.put("_ignored", new DocumentField("_ignored", new ArrayList<>(ignored)));
        }
        SearchHit hit = new SearchHit(doc, id, java.util.Collections.emptyMap(), meta);
        hit.score(d.score);
        if (source != null) {
            hit.sourceRef(source);
        }
        if (d instanceof FieldDoc fd && sortFormats != null) {
            hit.sortValues(new SearchSortValues(fd.fields, sortFormats));
        }
        return hit;
    }

    private static BytesReference sourceBytes(DirectResponse.HitFields visitor, FetchSourceContext fetch) throws IOException {
        if (fetch == null || fetch.includes().length == 0 && fetch.excludes().length == 0) {
            return CoreAccess.shardSource(visitor.takeSource());
        }
        byte[] bytes = visitor.source;
        int length = visitor.sourceLength;
        // What the filter is sure to drop, dropped natively first: the filter returns the same from what is left.
        byte[] kept = NativeSourceFilter.prefilter(NativeStoredFieldsReader.sourceFilter(fetch.includes(), fetch.excludes()), bytes, 0, length);
        BytesArray source = kept == null ? new BytesArray(bytes, 0, length) : new BytesArray(kept);
        Map<String, Object> map = XContentHelper.convertToMap(source, true, MediaTypeRegistry.JSON).v2();
        try (XContentBuilder builder = JsonXContent.contentBuilder()) {
            builder.map(fetch.getFilter().apply(map));
            return BytesReference.bytes(builder);
        }
    }

    // ---- shard-level transport: one request per node, one round trip, hits fetched there ----

    static final class ShardRequest extends TransportRequest {
        final String index;
        final int[] shards;
        final SearchSourceBuilder source;
        final int room;
        final long countLimit;

        ShardRequest(String index, int[] shards, SearchSourceBuilder source, int room, long countLimit) {
            this.index = index;
            this.shards = shards;
            this.source = source;
            this.room = room;
            this.countLimit = countLimit;
        }

        ShardRequest(StreamInput in) throws IOException {
            super(in);
            index = in.readString();
            shards = in.readIntArray();
            source = new SearchSourceBuilder(in);
            room = in.readVInt();
            countLimit = in.readLong();
        }

        /** Cancellable, so cancelling the search on the coordinating node stops it here too. */
        @Override
        public Task createTask(long id, String type, String action, org.opensearch.core.tasks.TaskId parentTaskId, Map<String, String> headers) {
            return new CancellableTask(id, type, action, "shards" + java.util.Arrays.toString(shards) + " of [" + index + "]", parentTaskId, headers) {
                @Override
                public boolean shouldCancelChildrenOnCancellation() {
                    return false;
                }
            };
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            super.writeTo(out);
            out.writeString(index);
            out.writeIntArray(shards);
            source.writeTo(out);
            out.writeVInt(room);
            out.writeLong(countLimit);
        }
    }

    static final class ShardResponse extends TransportResponse {
        final boolean declined;
        final long[] totals;
        final boolean[] lowerBounds;
        final float[] maxScores;
        final int[][] docs;
        final SearchHit[][] hits;
        final Sort sort;
        final org.opensearch.search.sort.MinAndMax<?>[] minMaxes;

        ShardResponse(boolean declined, long[] totals, boolean[] lowerBounds, float[] maxScores, int[][] docs, SearchHit[][] hits, Sort sort,
                      org.opensearch.search.sort.MinAndMax<?>[] minMaxes) {
            this.declined = declined;
            this.minMaxes = minMaxes;
            this.sort = sort;
            this.totals = totals;
            this.lowerBounds = lowerBounds;
            this.maxScores = maxScores;
            this.docs = docs;
            this.hits = hits;
        }

        ShardResponse(StreamInput in) throws IOException {
            declined = in.readBoolean();
            int n = in.readVInt();
            totals = new long[n];
            lowerBounds = new boolean[n];
            maxScores = new float[n];
            docs = new int[n][];
            hits = new SearchHit[n][];
            minMaxes = new org.opensearch.search.sort.MinAndMax<?>[n];
            sort = in.readBoolean() ? new Sort(in.readArray(org.opensearch.common.lucene.Lucene::readSortField, SortField[]::new)) : null;
            for (int i = 0; i < n; i++) {
                totals[i] = in.readLong();
                lowerBounds[i] = in.readBoolean();
                maxScores[i] = in.readFloat();
                docs[i] = in.readIntArray();
                minMaxes[i] = in.readOptionalWriteable(org.opensearch.search.sort.MinAndMax::new);
                hits[i] = new SearchHit[in.readVInt()];
                for (int k = 0; k < hits[i].length; k++) {
                    hits[i][k] = new SearchHit(in);
                }
            }
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            out.writeBoolean(declined);
            out.writeVInt(totals.length);
            out.writeBoolean(sort != null);
            if (sort != null) {
                out.writeArray(org.opensearch.common.lucene.Lucene::writeSortField, sort.getSort());
            }
            for (int i = 0; i < totals.length; i++) {
                out.writeLong(totals[i]);
                out.writeBoolean(lowerBounds[i]);
                out.writeFloat(maxScores[i]);
                out.writeIntArray(docs[i]);
                out.writeOptionalWriteable(minMaxes[i]);
                out.writeVInt(hits[i].length);
                for (SearchHit h : hits[i]) {
                    h.writeTo(out);
                }
            }
        }
    }

    private static final ShardResponse DECLINED = new ShardResponse(true, new long[0], new boolean[0], new float[0], new int[0][], new SearchHit[0][], null, new org.opensearch.search.sort.MinAndMax<?>[0]);

    @SuppressWarnings("try")
    private static void onShardRequest(ShardRequest request, TransportChannel channel, Task task) throws Exception {
        DirectShardSearch self = instance;
        ShardResponse response;
        try (NativeMemory.Scope scope = self == null ? null : DirectGuard.scope(task)) {
            response = self == null ? DECLINED : self.searchShards(request);
        } catch (RuntimeException e) {
            channel.sendResponse(e);
            return;
        }
        channel.sendResponse(response);
    }

    private ShardResponse searchShards(ShardRequest request) {
        int n = request.shards.length;
        List<ShardHits> opened = new ArrayList<>(n);
        try {
            IndexService service = indices.indexService(cluster.get().state().metadata().index(request.index).getIndex());
            if (service == null) {
                return DECLINED;
            }
            long[] totals = new long[n];
            boolean[] lower = new boolean[n];
            float[] max = new float[n];
            int[][] docs = new int[n][];
            SearchHit[][] hits = new SearchHit[n][];
            org.opensearch.search.sort.MinAndMax<?>[] minMaxes = new org.opensearch.search.sort.MinAndMax<?>[n];
            FetchSourceContext fetch = request.source.fetchSource();
            boolean wantSource = fetch == null || fetch.fetchSource();
            String local = cluster.get().state().nodes().getLocalNodeId();
            Sort sort = null;
            for (int i = 0; i < n; i++) {
                ShardHits s = searchLocal(new ShardId(service.index(), request.shards[i]), i, request.source, request.room, request.countLimit, local);
                if (s == null) {
                    return DECLINED;
                }
                opened.add(s);
                sort = sort != null ? sort : s.sort;
                totals[i] = s.total;
                minMaxes[i] = s.minMax;
                lower[i] = s.lowerBound;
                max[i] = s.maxScore;
                docs[i] = new int[s.top.length];
                hits[i] = new SearchHit[s.top.length];
                StoredFields stored = s.top.length == 0 ? null : s.searcher.getIndexReader().storedFields();
                DirectResponse.HitFields visitor = new DirectResponse.HitFields(wantSource);
                long fetchStart = System.nanoTime();
                boolean asStored = DirectSearch.vectorsAsStored(service.getIndexSettings().getSettings());
                try {
                    for (int k = 0; k < s.top.length; k++) {
                        docs[i][k] = s.top[k].doc;
                        hits[i][k] = localHit(stored, visitor, s.top[k], fetch, wantSource, s.formats);
                        if (hits[i][k] == null) {
                            return DECLINED;
                        }
                    }
                } finally {
                    DirectSearch.vectorsRead(asStored);
                }
                if (s.top.length > 0) {
                    ShardSearchCounts.fetch(s.shard, System.nanoTime() - fetchStart);
                }
            }
            return new ShardResponse(false, totals, lower, max, docs, hits, sort, minMaxes);
        } catch (Exception | LinkageError e) {
            RuntimeException stop = DirectGuard.stopped(e);
            if (stop != null) {
                throw stop;
            }
            logger.debug("accelerated-search: direct shard search declined", e);
            return DECLINED;
        } finally {
            for (ShardHits s : opened) {
                DirectCompletion.release(s.searcher);
            }
        }
    }
}
