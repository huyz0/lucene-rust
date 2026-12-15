/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.atomic.AtomicBoolean;

import org.apache.logging.log4j.LogManager;
import org.lucenerust.opensearch.ml.MlStockNodeActions.SyncUpAction;
import org.lucenerust.opensearch.ml.MlStockNodeActions.SyncUpRequest;
import org.lucenerust.opensearch.ml.MlStockNodeActions.SyncUpResponse;
import org.opensearch.action.search.ClearScrollRequest;
import org.opensearch.action.search.ClearScrollResponse;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.action.search.SearchResponse;
import org.opensearch.action.search.SearchScrollRequest;
import org.opensearch.cluster.node.DiscoveryNode;
import org.opensearch.index.query.QueryBuilders;
import org.opensearch.search.builder.SearchSourceBuilder;
import org.opensearch.cluster.service.ClusterService;
import org.opensearch.common.unit.TimeValue;
import org.opensearch.core.action.ActionListener;
import org.opensearch.threadpool.Scheduler;
import org.opensearch.threadpool.ThreadPool;

/** The two rounds of the stock manager's model routing job. Use actual deployments, never the desired plan. */
final class MlRoutingSync implements AutoCloseable {
    final MlExpiryJob expiry;
    private final MlCommons ml;
    private final ClusterService cluster;
    private final Scheduler.Cancellable job;
    private final Scheduler.Cancellable batchJob;
    private final AtomicBoolean polling = new AtomicBoolean();
    private final AtomicBoolean running = new AtomicBoolean();
    private long lastRun;
    private int batchOffset;
    private final Map<String, Attempt> attempts = new java.util.concurrent.ConcurrentHashMap<>();
    private record Attempt(String instance, int count, long next) {}

    MlRoutingSync(MlCommons ml, ClusterService cluster, ThreadPool pool) {
        this.ml = ml;
        expiry = new MlExpiryJob(ml, pool);
        this.cluster = cluster;
        batchJob = pool.scheduleWithFixedDelay(this::poll, TimeValue.timeValueMinutes(1), ThreadPool.Names.GENERIC);
        job = pool.scheduleWithFixedDelay(this::tick, TimeValue.timeValueSeconds(1), ThreadPool.Names.GENERIC);
    }

    @Override
    public void close() {
        expiry.close();
        batchJob.cancel();
        job.cancel();
    }

    /** Stock's scheduler may still own the job during a roll. Only take over once every node is accelerated. */
    private boolean canPoll(long term) {
        var state = cluster.state();
        return state.term() == term && state.nodes().isLocalNodeElectedClusterManager()
            && state.routingTable().index(MlIndices.TASK) != null
            && ml.setting(MlSettings.ML_COMMONS_OFFLINE_BATCH_INFERENCE_ENABLED) && ml.remote().enabled()
            && state.nodes().getNodes().values().stream().allMatch(MlStockNodes::ours);
    }

    private record Job(String id, String tenant) {}

    private void poll() {
        long term = cluster.state().term();
        if (!canPoll(term) || !polling.compareAndSet(false, true)) return;
        try {
            var query = QueryBuilders.boolQuery().filter(QueryBuilders.termQuery("task_type", "BATCH_PREDICTION"))
                .filter(QueryBuilders.termQuery("function_name", "REMOTE"))
                .filter(QueryBuilders.termsQuery("state", "RUNNING", "CANCELLING"));
            // Rotate through the task window so a page of long jobs cannot starve the next page.
            var source = new SearchSourceBuilder().query(query).sort("create_time", org.opensearch.search.sort.SortOrder.ASC)
                .from(batchOffset).size(100).trackTotalHits(true).fetchSource(new String[] { "tenant_id" }, null);
            ml.searchDocs(new SearchRequest(MlIndices.TASK).source(source), ActionListener.wrap(result -> {
                List<Job> jobs = new ArrayList<>();
                for (var hit : result.getHits()) jobs.add(new Job(hit.getId(), (String) hit.getSourceAsMap().get("tenant_id")));
                int next = batchOffset + jobs.size();
                batchOffset = !jobs.isEmpty() && next < Math.min(10000L, result.getHits().getTotalHits().value()) ? next : 0;
                pollNext(jobs, 0, term);
            }, this::pollFailed));
        } catch (Exception e) {
            pollFailed(e);
        }
    }

    private void pollFailed(Exception failure) {
        batchOffset = 0;
        polling.set(false);
        LogManager.getLogger(MlRoutingSync.class).debug("Batch task scan failed", failure);
    }

    private void pollNext(List<Job> jobs, int position, long term) {
        if (position == jobs.size() || !canPoll(term)) {
            polling.set(false);
            return;
        }
        try {
            Job job = jobs.get(position);
            // Each poll gets an isolated context. The next callback runs back in
            // the scheduler context even when a provider fails asynchronously.
            MlIndices.<MlActions.Response>system(ml.client(), listener -> {
                try {
                    MlTenant.receive(ml, job.tenant());
                    MlBatch.poll(ml, job.id(), listener);
                } catch (Exception e) {
                    listener.onFailure(e);
                }
            }, ActionListener.wrap(done -> pollNext(jobs, position + 1, term), failure -> {
                LogManager.getLogger(MlRoutingSync.class).debug("Batch task [{}] refresh failed", job.id());
                pollNext(jobs, position + 1, term);
            }));
        } catch (Exception e) {
            pollFailed(e);
        }
    }

    private void tick() {
        var state = cluster.state();
        int interval = ml.setting(MlSettings.ML_COMMONS_SYNC_UP_JOB_INTERVAL_IN_SECONDS);
        if (interval <= 0 || !state.nodes().isLocalNodeElectedClusterManager() || state.nodes().getSize() < 2
            || state.routingTable().index(MlIndices.MODEL) == null || MlCommons.now() - lastRun < interval * 1000L
            || !running.compareAndSet(false, true)) {
            return;
        }
        lastRun = MlCommons.now();
        try {
            String[] ids = state.nodes().getNodes().values().stream().map(DiscoveryNode::getId).toArray(String[]::new);
            send(new SyncUpRequest(ids, null), ActionListener.wrap(r -> publish(ids, state.term(), r), this::failed));
        } catch (Exception e) {
            failed(e);
        }
    }

    private void publish(String[] ids, long term, SyncUpResponse response) {
        var state = cluster.state();
        if (job.isCancelled() || state.term() != term || !state.nodes().isLocalNodeElectedClusterManager()
            || response.hasFailures() || response.getNodes().size() != ids.length || state.nodes().getSize() != ids.length) {
            running.set(false);
            return;
        }
        Map<String, List<String>> routing = new LinkedHashMap<>();
        for (var node : response.getNodes()) {
            String id = node.getNode().getId();
            if (!state.nodes().nodeExists(id)) {
                running.set(false);
                return;
            }
            if (node.deployed != null) {
                for (String model : node.deployed) {
                    routing.computeIfAbsent(model, ignored -> new ArrayList<>()).add(id);
                }
            }
        }
        send(new SyncUpRequest(ids, routing), ActionListener.wrap(r -> {
            if (r.hasFailures()) {
                running.set(false);
            } else {
                restoreNewWorkers(term, routing);
            }
        }, this::failed));
    }

    /** Compare persisted plans with actual deployments, including a sole worker that restarted. */
    private void restoreNewWorkers(long term, Map<String, List<String>> routing) {
        var state = cluster.state();
        var stock = state.nodes().getNodes().values().stream().filter(n -> !MlStockNodes.ours(n)).toList();
        if (stock.isEmpty() || !ml.setting(MlSettings.ML_COMMONS_MODEL_AUTO_REDEPLOY_ENABLE)
            || !(ml.setting(MlSettings.ML_COMMONS_LOCAL_MODEL_ENABLED) || ml.remote().enabled())) {
            attempts.clear();
            running.set(false);
            return;
        }
        var scan = new PlanScan(term, stock, routing, 256);
        SearchSourceBuilder source = new SearchSourceBuilder().size(scan.pageSize).sort("_doc")
            .query(QueryBuilders.boolQuery()
                .filter(QueryBuilders.termsQuery("model_state", "DEPLOYED", "PARTIALLY_DEPLOYED"))
                .mustNot(QueryBuilders.existsQuery("chunk_number")))
            .fetchSource(new String[] { "planning_worker_nodes", "deploy_to_all_nodes", "algorithm", "tenant_id" }, null);
        ml.searchDocs(new SearchRequest(MlIndices.MODEL).source(source).scroll(TimeValue.timeValueMinutes(1)), scan.listener());
    }

    /** Read a consistent set of plans without exceeding the model index's result window. */
    private final class PlanScan {
        private final long term;
        private final int pageSize;
        private final List<DiscoveryNode> stock;
        private final Map<String, List<String>> routing;
        private final java.util.Set<String> pending = new java.util.HashSet<>();
        private String scrollId;

        PlanScan(long term, List<DiscoveryNode> stock, Map<String, List<String>> routing, int pageSize) {
            this.pageSize = pageSize;
            this.term = term;
            this.stock = stock;
            this.routing = routing;
        }

        ActionListener<SearchResponse> listener() {
            return ActionListener.wrap(this::page, e -> {
                clear();
                failed(e);
            });
        }

        private void page(SearchResponse response) {
            scrollId = response.getScrollId();
            var current = cluster.state();
            if (!job.isCancelled() && current.term() == term && current.nodes().isLocalNodeElectedClusterManager()
                && response.getFailedShards() == 0 && !response.isTimedOut()) {
                for (var hit : response.getHits()) {
                    var model = hit.getSourceAsMap();
                    String id = hit.getId();
                    if (model.get("tenant_id") != null) continue;
                    String function = String.valueOf(model.get("algorithm"));
                    boolean remote = "REMOTE".equals(function);
                    if (remote ? !ml.remote().enabled() : MlStockNodes.nonLocal(function)
                        || !ml.setting(MlSettings.ML_COMMONS_LOCAL_MODEL_ENABLED)) continue;
                    boolean onlyMl = !remote && ml.setting(MlSettings.ML_COMMONS_ONLY_RUN_ON_ML_NODE);
                    var roles = ml.setting(remote ? MlSettings.ML_COMMONS_REMOTE_MODEL_ELIGIBLE_NODE_ROLES
                        : MlSettings.ML_COMMONS_LOCAL_MODEL_ELIGIBLE_NODE_ROLES);
                    String excluded = ml.setting(MlSettings.ML_COMMONS_EXCLUDE_NODE_NAMES);
                    boolean all = Boolean.TRUE.equals(model.get("deploy_to_all_nodes"));
                    List<?> plan = model.get("planning_worker_nodes") instanceof List<?> list ? list : List.of();
                    if (!all && !ml.setting(MlSettings.ML_COMMONS_ALLOW_CUSTOM_DEPLOYMENT_PLAN)) {
                        continue;
                    }
                    for (var node : stock) {
                        if (node.equals(current.nodes().get(node.getId())) && MlStockNodes.eligibleRole(node, onlyMl, roles, excluded)
                            && (all || plan.contains(node.getId()))
                            && !routing.getOrDefault(id, List.of()).contains(node.getId())) {
                            pending.add(id);
                            restore(id, node, all ? new String[0] : plan.toArray(String[]::new));
                            break;
                        }
                    }
                }
                if (scrollId != null && response.getHits().getHits().length == pageSize) {
                    var next = new SearchScrollRequest(scrollId).scroll(TimeValue.timeValueMinutes(1));
                    MlIndices.system(ml.client(), l -> ml.client().searchScroll(next, l), listener());
                    return;
                }
                attempts.keySet().retainAll(pending);
            }
            clear();
            running.set(false);
        }

        private void clear() {
            if (scrollId != null) {
                var clear = new ClearScrollRequest();
                clear.addScrollId(scrollId);
                MlIndices.system(ml.client(), l -> ml.client().clearScroll(clear, l),
                    ActionListener.<ClearScrollResponse>wrap(ignored -> {},
                        e -> LogManager.getLogger(MlRoutingSync.class).warn("Cannot release model plan scroll", e)));
            }
        }
    }

    private void restore(String id, DiscoveryNode node, String[] plan) {
        long now = MlCommons.now();
        Attempt previous = attempts.get(id);
        if (previous != null && !previous.instance().equals(node.getEphemeralId())) {
            previous = null;
        }
        int count = previous == null ? 0 : previous.count();
        if (count >= ml.setting(MlSettings.ML_COMMONS_MODEL_AUTO_REDEPLOY_LIFETIME_RETRY_TIMES)
            || previous != null && previous.next() > now) {
            return;
        }
        // Acknowledging a task is not proof of deployment. Wait for the next worker reports.
        Attempt attempt = new Attempt(node.getEphemeralId(), count + 1, now + 30000L);
        attempts.put(id, attempt);
        ml.stockNodes.restore(node, id, plan, ActionListener.wrap(ignored -> {}, e -> {
            attempts.replace(id, attempt, new Attempt(attempt.instance(), attempt.count(), now + 5000L));
            restoreFailed(id, e);
        }));
    }

    private void restoreFailed(String id, Exception e) {
        LogManager.getLogger(MlRoutingSync.class).warn("Cannot restore model [{}] on returning stock nodes", id, e);
    }

    private void send(SyncUpRequest request, ActionListener<SyncUpResponse> listener) {
        request.timeout(TimeValue.timeValueSeconds(30));
        MlIndices.system(ml.client(), l -> ml.client().execute(SyncUpAction.INSTANCE, request, l), listener);
    }

    private void failed(Exception e) {
        running.set(false);
        LogManager.getLogger(MlRoutingSync.class).warn("Cannot synchronize model routing", e);
    }
}
