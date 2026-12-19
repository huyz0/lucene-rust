/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.Supplier;
import org.opensearch.action.update.UpdateRequest;
import org.opensearch.action.update.UpdateResponse;
import org.opensearch.action.support.WriteRequest;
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
import org.opensearch.cluster.ClusterState;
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
    // Only a complete scan publishes revisions. The next worker collection then postdates these plans.
    private Map<String, Revision> observed = Map.of();

    record Revision(long managerTerm, long seqNo, long primaryTerm) {
        int confirmedWorkers(Revision prior, Map<String, Object> model, List<String> reports) {
            if (!equals(prior)) return -1;
            if (Boolean.TRUE.equals(model.get("deploy_to_all_nodes"))) return reports.size();
            if (!(model.get("planning_worker_nodes") instanceof List<?> plan)) return 0;
            int count = 0;
            for (String worker : reports) if (plan.contains(worker)) count++;
            return count;
        }
    }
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
        return localManager(state) && state.term() == term
            && state.routingTable().index(MlIndices.TASK) != null
            && ml.setting(MlSettings.ML_COMMONS_OFFLINE_BATCH_INFERENCE_ENABLED) && ml.remote().enabled()
            && state.nodes().getNodes().values().stream().allMatch(MlStockNodes::ours);
    }

    private record Job(String id, String tenant) {}

    // Scheduled jobs can run before the first cluster state has been applied.
    static boolean localManager(ClusterState state) {
        return state != null && state.nodes().isLocalNodeElectedClusterManager();
    }

    // ClusterService.state() asserts initialization when assertions are enabled.
    static ClusterState scheduledState(boolean initialized, Supplier<ClusterState> read) {
        return initialized ? read.get() : null;
    }

    private void poll() {
        var state = scheduledState(cluster.isStateInitialised(), cluster::state);
        if (!localManager(state)) return;
        long term = state.term();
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
            MlBatch.poll(ml, job.id(), job.tenant(), ActionListener.wrap(done -> pollNext(jobs, position + 1, term), failure -> {
                LogManager.getLogger(MlRoutingSync.class).debug("Batch task [{}] refresh failed", job.id());
                pollNext(jobs, position + 1, term);
            }));
        } catch (Exception e) {
            pollFailed(e);
        }
    }

    private void tick() {
        var state = scheduledState(cluster.isStateInitialised(), cluster::state);
        int interval = ml.setting(MlSettings.ML_COMMONS_SYNC_UP_JOB_INTERVAL_IN_SECONDS);
        if (interval <= 0 || !localManager(state)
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
        if (job.isCancelled() || !localManager(state) || state.term() != term
            || response.hasFailures() || response.getNodes().size() != ids.length || state.nodes().getSize() != ids.length) {
            running.set(false);
            return;
        }
        Set<String> deploying = new java.util.HashSet<>();
        Map<String, List<String>> routing = new LinkedHashMap<>();
        for (var node : response.getNodes()) {
            String id = node.getNode().getId();
            if (!state.nodes().nodeExists(id)) {
                running.set(false);
                return;
            }
            if (node.deploying != null) java.util.Collections.addAll(deploying, node.deploying);
            if (node.deployed != null) {
                for (String model : node.deployed) {
                    routing.computeIfAbsent(model, ignored -> new ArrayList<>()).add(id);
                }
            }
        }
        send(new SyncUpRequest(ids, routing), ActionListener.wrap(r -> {
            if (r.hasFailures() || r.getNodes().size() != ids.length) {
                running.set(false);
            } else {
                restoreNewWorkers(term, routing, deploying, state.nodes());
            }
        }, this::failed));
    }

    /** Compare persisted plans with actual deployments, including a sole worker that restarted. */
    private void restoreNewWorkers(long term, Map<String, List<String>> routing, Set<String> deploying,
                                   org.opensearch.cluster.node.DiscoveryNodes members) {
        var state = cluster.state();
        var stock = state.nodes().getNodes().values().stream().filter(n -> !MlStockNodes.ours(n)).toList();
        boolean restore = !stock.isEmpty() && ml.setting(MlSettings.ML_COMMONS_MODEL_AUTO_REDEPLOY_ENABLE);
        var scan = new PlanScan(term, restore ? stock : List.of(), routing, deploying, members, 256);
        var states = restore ? List.of("DEPLOYING", "DEPLOYED", "PARTIALLY_DEPLOYED") : List.of("DEPLOYING");
        SearchSourceBuilder source = new SearchSourceBuilder().size(scan.pageSize).sort("_doc").seqNoAndPrimaryTerm(true)
            .query(QueryBuilders.boolQuery().filter(QueryBuilders.termsQuery("model_state", states))
                .mustNot(QueryBuilders.existsQuery("chunk_number")))
            .fetchSource(new String[] { "planning_worker_nodes", "deploy_to_all_nodes", "algorithm", "tenant_id",
                "model_state", "last_updated_time", "planning_worker_node_count" }, null);
        ml.searchDocs(new SearchRequest(MlIndices.MODEL).source(source).scroll(TimeValue.timeValueMinutes(1)), scan.listener());
    }

    static boolean inGrace(Object stamp, long now) {
        long updated;
        if (stamp instanceof Number n) updated = n.longValue();
        else if (stamp instanceof String s) {
            try {
                updated = Long.parseLong(s);
            } catch (NumberFormatException e) {
                try {
                    updated = java.time.Instant.parse(s).toEpochMilli();
                } catch (java.time.DateTimeException | ArithmeticException invalid) {
                    return false;
                }
            }
        } else return false;
        return updated > now - 20_000L && updated < now + 20_000L;
    }

    private void reconcile(org.opensearch.search.SearchHit hit, Map<String, Object> model, int count) {
        long now = MlCommons.now();
        if (count == 0 && inGrace(model.get("last_updated_time"), now)) return;
        int planned = model.get("planning_worker_node_count") instanceof Number n ? n.intValue() : 0;
        if (count > 0 && planned <= 0) return;
        String state = count == 0 ? "DEPLOY_FAILED" : count < planned ? "PARTIALLY_DEPLOYED" : "DEPLOYED";
        var request = new UpdateRequest(hit.getIndex(), hit.getId())
            .setIfSeqNo(hit.getSeqNo()).setIfPrimaryTerm(hit.getPrimaryTerm())
            .doc(Map.of("model_state", state, "current_worker_node_count", count, "last_updated_time", now))
            .setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
        // A concurrent worker completion wins. Never retry against a newer deployment.
        MlIndices.<UpdateResponse>system(ml.client(), l -> ml.client().update(request, l),
            ActionListener.wrap(done -> {}, e -> LogManager.getLogger(MlRoutingSync.class).debug("Deployment state changed", e)));
    }

    /** Read a consistent set of plans without exceeding the model index's result window. */
    private final class PlanScan {
        private final long term;
        private final int pageSize;
        private final List<DiscoveryNode> stock;
        private final Map<String, List<String>> routing;
        private final java.util.Set<String> pending = new java.util.HashSet<>();
        private final Set<String> deploying;
        private final Map<String, Revision> revisions = new LinkedHashMap<>();
        private final org.opensearch.cluster.node.DiscoveryNodes members;
        private String scrollId;

        PlanScan(long term, List<DiscoveryNode> stock, Map<String, List<String>> routing, Set<String> deploying,
                 org.opensearch.cluster.node.DiscoveryNodes members, int pageSize) {
            this.members = members;
            this.pageSize = pageSize;
            this.term = term;
            this.stock = stock;
            this.routing = routing;
            this.deploying = deploying;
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
            if (!job.isCancelled() && localManager(current) && current.term() == term
                && current.nodes().getNodes().equals(members.getNodes())
                && response.getFailedShards() == 0 && !response.isTimedOut()) {
                for (var hit : response.getHits()) {
                    var model = hit.getSourceAsMap();
                    String id = hit.getId();
                    if ("DEPLOYING".equals(model.get("model_state"))) {
                        var revision = new Revision(term, hit.getSeqNo(), hit.getPrimaryTerm());
                        revisions.put(id, revision);
                        int count = revision.confirmedWorkers(observed.get(id), model, routing.getOrDefault(id, List.of()));
                        if (count >= 0 && !deploying.contains(id)) reconcile(hit, model, count);
                        continue;
                    }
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
                observed = revisions;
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
