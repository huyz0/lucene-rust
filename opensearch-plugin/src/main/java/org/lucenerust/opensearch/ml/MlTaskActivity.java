/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import org.opensearch.core.action.ActionListener;

/** The local task profile and worker admission counters. A queued task is not a running worker. */
final class MlTaskActivity {
    static final String LIMIT = "exceed max running task limit";

    private final Map<String, Map<String, Object>> active = new ConcurrentHashMap<>();
    private final java.util.Set<String> registering = new java.util.HashSet<>();
    private int deployments;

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
        active.remove(id);
        registering.remove(id);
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
            super(LIMIT);
        }
    }
}
