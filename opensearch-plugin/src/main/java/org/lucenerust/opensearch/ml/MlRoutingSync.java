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
import org.opensearch.cluster.node.DiscoveryNode;
import org.opensearch.cluster.service.ClusterService;
import org.opensearch.common.unit.TimeValue;
import org.opensearch.core.action.ActionListener;
import org.opensearch.threadpool.Scheduler;
import org.opensearch.threadpool.ThreadPool;

/** The two rounds of the stock manager's model routing job. Use actual deployments, never the desired plan. */
final class MlRoutingSync implements AutoCloseable {
    private final MlCommons ml;
    private final ClusterService cluster;
    private final Scheduler.Cancellable job;
    private final AtomicBoolean running = new AtomicBoolean();
    private long lastRun;
    private final java.util.Set<String> knownStock = new java.util.HashSet<>();

    MlRoutingSync(MlCommons ml, ClusterService cluster, ThreadPool pool) {
        this.ml = ml;
        this.cluster = cluster;
        job = pool.scheduleWithFixedDelay(this::tick, TimeValue.timeValueSeconds(1), ThreadPool.Names.GENERIC);
    }

    @Override
    public void close() {
        job.cancel();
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
            if (!r.hasFailures()) {
                restoreNewWorkers(term, routing);
            }
            running.set(false);
        }, this::failed));
    }

    /** Returning stock workers do not initiate a reload themselves when this node is manager. */
    private void restoreNewWorkers(long term, Map<String, List<String>> routing) {
        var state = cluster.state();
        if (state.term() != term || !state.nodes().isLocalNodeElectedClusterManager()
            || !ml.setting(MlSettings.ML_COMMONS_MODEL_AUTO_REDEPLOY_ENABLE)) {
            return;
        }
        var stock = state.nodes().getNodes().values().stream().filter(n -> !MlStockNodes.ours(n)).toList();
        knownStock.retainAll(stock.stream().map(DiscoveryNode::getEphemeralId).toList());
        var joined = stock.stream().filter(n -> knownStock.add(n.getEphemeralId())).toList();
        if (joined.isEmpty()) {
            return;
        }
        routing.forEach((id, workers) -> {
            if (workers.stream().noneMatch(worker -> state.nodes().nodeExists(worker) && MlStockNodes.ours(state.nodes().get(worker)))) {
                return;
            }
            ml.getModel(id, ActionListener.wrap(model -> {
                if (cluster.state().term() != term || !cluster.state().nodes().isLocalNodeElectedClusterManager()
                    || MlStockNodes.nonLocal(String.valueOf(model.get("algorithm")))
                    || !List.of("DEPLOYED", "PARTIALLY_DEPLOYED").contains(String.valueOf(model.get("model_state")))) {
                    return;
                }
                boolean all = Boolean.TRUE.equals(model.get("deploy_to_all_nodes"))
                    || !ml.setting(MlSettings.ML_COMMONS_ALLOW_CUSTOM_DEPLOYMENT_PLAN);
                List<?> plan = model.get("planning_worker_nodes") instanceof List<?> list ? list : List.of();
                for (var node : joined) {
                    if (!workers.contains(node.getId()) && (all || plan.contains(node.getId()))) {
                        ml.stockNodes.restore(node, id, all ? new String[0] : plan.toArray(String[]::new),
                            ActionListener.wrap(ignored -> {}, e -> restoreFailed(id, e)));
                        break;
                    }
                }
            }, e -> restoreFailed(id, e)));
        });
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
