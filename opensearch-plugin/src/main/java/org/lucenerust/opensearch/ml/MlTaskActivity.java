/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import org.opensearch.action.support.PlainActionFuture;
import org.opensearch.common.unit.TimeValue;
import org.opensearch.core.action.ActionListener;

/** The local task profile and worker admission counters. A queued task is not a running worker. */
final class MlTaskActivity {
    static final String LIMIT = "exceed max running task limit";

    private final Map<String, Map<String, Object>> active = new ConcurrentHashMap<>();
    private final java.util.Set<String> registering = new java.util.HashSet<>();
    private int deployments;
    private final Map<String, Long> interrupted = new ConcurrentHashMap<>();

    /** Stock receives the dispatch acknowledgement but no worker completion after a disconnect. */
    boolean lostWorker(MlCommons ml, String taskId, List<org.opensearch.action.FailedNodeException> failures) {
        var task = active.get(taskId);
        if (task == null || "REMOTE".equals(task.get("function_name"))) return false;
        if (failures.stream().noneMatch(f -> disconnected(f.getCause()))) return false;
        long now = MlCommons.now();
        var fields = Map.<String, Object>of("state", "RUNNING", "last_update_time", now);
        ml.updateDoc(MlIndices.TASK, taskId, fields, ActionListener.wrap(updated -> {
            var running = new LinkedHashMap<>(task);
            running.putAll(fields);
            if (active.replace(taskId, task, running)) interrupted.put(taskId, now);
        }, e -> ml.failTask(taskId, e)));
        return true;
    }

    private static boolean disconnected(Throwable failure) {
        for (Throwable t = failure; t != null && t.getCause() != t; t = t.getCause()) {
            if (t instanceof org.opensearch.transport.ConnectTransportException
                || t instanceof org.opensearch.transport.NodeNotConnectedException) return true;
        }
        return false;
    }

    void expireInterrupted(MlCommons ml) {
        int seconds = ml.setting(MlSettings.ML_COMMONS_ML_TASK_TIMEOUT_IN_SECONDS);
        long cutoff = MlCommons.now() - seconds * 1000L;
        interrupted.forEach((id, started) -> {
            if (started < cutoff && interrupted.remove(id, started)) {
                ml.finishTask(id, "FAILED", Map.of("error", "timeout after " + seconds + " seconds"));
            }
        });
    }

    void create(MlCommons ml, String type, String function, String modelId, List<String> workers, boolean async,
                ActionListener<String> listener) {
        Map<String, Object> task = new LinkedHashMap<>();
        if (modelId != null) task.put("model_id", modelId);
        task.put("task_type", type);
        task.put("function_name", function);
        task.put("state", "TRAINING".equals(type) ? "RUNNING" : "CREATED");
        task.put("worker_node", workers);
        long t = MlCommons.now();
        task.put("create_time", t);
        task.put("last_update_time", t);
        task.put("is_async", async);
        ml.indexDoc(MlIndices.TASK, null, task, ActionListener.wrap(r -> {
            var profile = new LinkedHashMap<>(task);
            profile.put("task_id", r.getId());
            active.put(r.getId(), profile);
            listener.onResponse(r.getId());
        }, listener::onFailure));
    }

    void startRegistration(MlCommons ml, String taskId, Runnable job) {
        try {
            ml.client().threadPool().executor(MlCommons.REGISTER_THREAD_POOL).execute(() -> {
                try {
                    ml.checkLocalResources();
                    if (!register(taskId, ml.setting(MlSettings.ML_COMMONS_MAX_REGISTER_MODEL_TASKS_PER_NODE))) {
                        throw new MlTaskActivity.MLLimitExceededException();
                    }
                    job.run();
                } catch (Exception e) {
                    ml.failTask(taskId, e);
                }
            });
        } catch (Exception e) {
            ml.failTask(taskId, e);
        }
    }

    List<Map<String, Object>> profile() {
        return List.copyOf(active.values());
    }

    synchronized boolean register(String id, int max) {
        return registering.size() < max && registering.add(id);
    }

    synchronized void finish(String id) {
        interrupted.remove(id);
        active.remove(id);
        registering.remove(id);
    }

    /** A remote model's description and model config (a semantic field reads its embedding size there). */
    @SuppressWarnings("unchecked")
    static void copyDescription(Map<String, Object> body, Map<String, Object> model) {
        if (body.get("description") != null) {
            model.put("description", body.get("description"));
        }
        if (body.get("model_config") instanceof Map<?, ?> config) {
            model.put("model_config", MlCommons.modelConfig((Map<String, Object>) config));
        }
    }

    static void copyDeploySetting(Map<String, Object> body, Map<String, Object> model) {
        if (body.get("deploy_setting") instanceof Map<?, ?> settings && settings.get("is_auto_deploy_enabled") instanceof Boolean enabled) {
            model.put("deploy_setting", Map.of("is_auto_deploy_enabled", enabled));
        }
    }

    boolean autoDeploy(MlCommons ml, String id, Map<String, Object> model) {
        if (!"REMOTE".equals(model.get("algorithm")) || !ml.setting(MlSettings.ML_COMMONS_MODEL_AUTO_DEPLOY_ENABLE)) return false;
        if (model.get("deploy_setting") instanceof Map<?, ?> settings && Boolean.FALSE.equals(settings.get("is_auto_deploy_enabled"))) {
            String suffix = Boolean.TRUE.equals(model.get("is_hidden")) ? "" : " Model ID: " + id;
            throw new IllegalArgumentException("Auto deployment disabled for this model, please deploy model first" + suffix);
        }
        return true;
    }

    // Only the auto-deploy marker bypasses explicit admission. Remote
    // deployments send an empty payload instead of a coordinator ID.
    static boolean explicitDeployment(byte[] payload) {
        return payload.length != 1 || payload[0] != 1;
    }

    void deploy(MlCommons ml, LocalModels local, MlStats stats, String modelId, byte[] payload) {
        boolean explicit = explicitDeployment(payload);
        String coordinator = payload.length > 1 ? new String(payload, java.nio.charset.StandardCharsets.UTF_8) : null;
        String function = local.function(modelId);
        boolean counted = explicit && !local.isDeployed(modelId);
        if (counted) acquireDeployment(ml.setting(MlSettings.ML_COMMONS_MAX_DEPLOY_MODEL_TASKS_PER_NODE));
        stats.executing.incrementAndGet();
        try {
            PlainActionFuture<Void> f = PlainActionFuture.newFuture();
            local.deploy(modelId, explicit, () -> ml.stockNodes.canReport(ml, coordinator), f);
            f.actionGet(TimeValue.timeValueMinutes(10));
            stats.request(String.valueOf(local.function(modelId)), modelId, "deploy");
        } catch (RuntimeException e) {
            stats.request(String.valueOf(function == null ? "unknown" : function), modelId, "deploy");
            stats.failure(String.valueOf(function == null ? "unknown" : function), modelId, "deploy");
            throw e;
        } finally {
            stats.executing.decrementAndGet();
            if (counted) releaseDeployment();
        }
    }

    synchronized void acquireDeployment(int max) {
        if (deployments >= max) throw new MLLimitExceededException();
        deployments++;
    }

    synchronized void releaseDeployment() {
        deployments--;
    }

    static final class MLLimitExceededException extends org.opensearch.OpenSearchException {
        MLLimitExceededException() {
            this(LIMIT);
        }

        MLLimitExceededException(String message) {
            super(message);
        }
    }
}
