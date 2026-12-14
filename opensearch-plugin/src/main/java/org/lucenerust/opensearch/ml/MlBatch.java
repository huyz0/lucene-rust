/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.HashSet;
import java.util.regex.Pattern;
import org.lucenerust.opensearch.ml.MlActions.Request;
import org.lucenerust.opensearch.ml.MlActions.Response;
import org.opensearch.OpenSearchStatusException;
import org.opensearch.action.support.ActionFilters;
import org.opensearch.common.inject.Inject;
import org.opensearch.common.settings.Setting;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.rest.RestStatus;
import org.opensearch.index.query.QueryBuilders;
import org.opensearch.transport.TransportService;

/** Remote batch jobs survive restart in the shared ML task index. */
public final class MlBatch {
    static final MlActions.Type CANCEL = new MlActions.Type(MlActions.ML + "tasks/cancel");
    static final MlActions.Type STREAM = new MlActions.Type(MlActions.ML + "predict/stream");
    private static final String TYPE = "BATCH_PREDICTION";
    private static final Set<String> SUBMITTING = new HashSet<>();

    private static synchronized Set<String> reserve(String task) {
        SUBMITTING.add(task);
        return Set.copyOf(SUBMITTING);
    }

    private static synchronized void release(String task) {
        SUBMITTING.remove(task);
    }
    private static final Set<String> ACTIVE = Set.of("CREATED", "RUNNING", "CANCELLING");
    private MlBatch() {}

    public static final class Cancel extends MlActions.Base {
        @Inject
        public Cancel(TransportService t, ActionFilters f) {
            super(CANCEL, t, f);
        }

        @Override
        void run(MlCommons ml, Request r, ActionListener<Response> listener) {
            task(ml, r.param("task_id"), true, listener);
        }
    }

    public static final class Stream extends MlActions.Base {
        @Inject
        public Stream(TransportService t, ActionFilters f) {
            super(STREAM, t, f);
        }

        @Override
        void run(MlCommons ml, Request r, ActionListener<Response> listener) {
            if (!ml.setting(MlSettings.ML_COMMONS_STREAM_ENABLED)) {
                throw new IllegalStateException("Streaming is currently disabled. To enable it, update the setting \"plugins.ml_commons.stream_enabled\" to true.");
            }
            MlStreaming.run(ml, r, listener);
        }
    }

    static Exception runningDeletion(Map<String, Object> task) {
        return TYPE.equals(task.get("task_type"))
            ? new Exception("Task cannot be deleted in running state. Try after some time.")
            : new IllegalArgumentException("Task cannot be deleted in running state. Try after sometime");
    }

    private static void enabled(MlCommons ml) {
        if (!ml.setting(MlSettings.ML_COMMONS_OFFLINE_BATCH_INFERENCE_ENABLED)) {
            throw new IllegalStateException("Offline Batch Inference is currently disabled. To enable it, update the setting \"plugins.ml_commons.offline_batch_inference_enabled\" to true.");
        }
        if (!ml.remote().enabled()) throw new IllegalArgumentException(RemoteModels.DISABLED);
    }

    static void submit(MlCommons ml, String id, Map<String, Object> body, ActionListener<Response> listener) {
        enabled(ml);
        ml.controllers.predictionModel(id, true, ActionListener.wrap(model -> {
            // Every pending job already has its final task ID. Exclude this exact
            // snapshot from the persisted count, even if a write becomes visible
            // while our asynchronous search is in flight.
            String task = org.opensearch.common.UUIDs.randomBase64UUID();
            Set<String> pending = reserve(task);
            ActionListener<Response> done = ActionListener.runAfter(listener, () -> release(task));
            try {
                admit(ml, id, body, model, task, pending, done);
            } catch (Exception e) {
                done.onFailure(e);
            }
        }, listener::onFailure));
    }

    private static void admit(MlCommons ml, String id, Map<String, Object> body, Map<String, Object> model,
                              String taskId, Set<String> pending, ActionListener<Response> done) {
        ml.count(MlIndices.TASK, QueryBuilders.boolQuery()
            .mustNot(QueryBuilders.idsQuery().addIds(pending.toArray(String[]::new)))
            .filter(QueryBuilders.termQuery("task_type", TYPE)).filter(QueryBuilders.termsQuery("state", "CREATED", "RUNNING")),
            ActionListener.wrap(count -> {
                int limit = ml.setting(MlSettings.ML_COMMONS_MAX_BATCH_INFERENCE_TASKS);
                if (count + pending.size() > limit) {
                    throw new OpenSearchStatusException("Exceeded maximum limit for BATCH_PREDICTION tasks. To increase the limit, update the plugins.ml_commons.max_batch_inference_tasks setting.", RestStatus.TOO_MANY_REQUESTS);
                }
                ActionListener<Map<String, Object>> received = ActionListener.wrap(data -> {
                    Map<String, Object> job = new LinkedHashMap<>(data);
                    job.put("dlq", body.get("dlq"));
                    long now = MlCommons.now();
                    Map<String, Object> task = Map.of("model_id", id, "task_type", TYPE, "state", "RUNNING",
                        "worker_node", List.of(ml.localNodeId()), "function_name", "REMOTE", "is_async", true,
                        "create_time", now, "last_update_time", now, "remote_job", job);
                    ml.indexDoc(MlIndices.TASK, taskId, task, ActionListener.wrap(r -> done.onResponse(Response.of(
                        Map.of("task_id", r.getId(), "status", "CREATED", "remote_job", job))), done::onFailure));
                }, done::onFailure);
                try {
                    if (Boolean.FALSE.equals(model.get("is_enabled"))) {
                        throw new OpenSearchStatusException("Model is disabled.", RestStatus.FORBIDDEN);
                    }
                    ml.local().admit(id);
                    invoke(ml, model, "batch_predict", body, received);
                } catch (Exception e) {
                    done.onFailure(e);
                }
            }, done::onFailure));
    }

    static void task(MlCommons ml, String id, boolean cancel, ActionListener<Response> listener) {
        task(ml, id, cancel, false, listener);
    }

    static void poll(MlCommons ml, String id, ActionListener<Response> listener) {
        task(ml, id, false, true, listener);
    }

    private static void task(MlCommons ml, String id, boolean cancel, boolean background, ActionListener<Response> listener) {
        String missing = cancel ? "Fail to find task" : "Failed to find task";
        ml.getDoc(MlIndices.TASK, id, ActionListener.wrap(record -> {
            if (!record.isExists()) throw new OpenSearchStatusException(missing, RestStatus.NOT_FOUND);
            Map<String, Object> task = record.getSourceAsMap();
            boolean batch = TYPE.equals(task.get("task_type"));
            if (batch) enabled(ml);
            if (!batch || !"REMOTE".equals(task.get("function_name"))) {
                if (cancel) throw new IllegalArgumentException("The task ID you provided does not have any associated batch job");
                listener.onResponse(Response.of(task));
                return;
            }
            // A scheduled scan may have raced a user refresh. Only explicit requests revisit terminal jobs.
            if (background && !ACTIVE.contains(task.get("state"))) {
                listener.onResponse(Response.of(task));
                return;
            }
            batchModel(ml, (String) task.get("model_id"), ActionListener.wrap(model -> {
                Map<String, Object> job = new LinkedHashMap<>();
                ((Map<?, ?>) task.get("remote_job")).forEach((k, v) -> job.put(k.toString(), v));
                var parameters = MlBatchProvider.parameters(job);
                var connector = MlBatchProvider.connector((Map<?, ?>) model.get("connector"), cancel);
                var target = new LinkedHashMap<>(model);
                target.put("connector", connector);
                invoke(ml, target, cancel ? "cancel_batch_predict" : "batch_predict_status", Map.of("parameters", parameters),
                    ActionListener.wrap(data -> {
                        if (cancel) {
                            listener.onResponse(Response.of(Map.of("status", "OK")));
                            return;
                        }
                        job.putAll(data);
                        String state = state(ml, connector, job, (String) task.get("state"));
                        save(ml, record, job, state, listener);
                    }, failure -> {
                        if (!background) {
                            listener.onFailure(failure);
                            return;
                        }
                        int retries = job.get("num_of_retries") instanceof Number n ? n.intValue() : 0;
                        job.put("num_of_retries", retries + 1);
                        String state = retries >= 10 ? "UNREACHABLE" : (String) task.get("state");
                        save(ml, record, job, state, ActionListener.wrap(ignored -> listener.onFailure(failure), listener::onFailure));
                    }));
            }, listener::onFailure));
        }, e -> listener.onFailure(MlCommons.missingIndex(e, missing))));
    }

    private static void save(MlCommons ml, org.opensearch.action.get.GetResponse record, Map<String, Object> job,
                             String state, ActionListener<Response> listener) {
        String id = record.getId();
        Map<String, Object> fields = Map.of("remote_job", job, "state", state, "last_update_time", MlCommons.now());
        // A stale poll must never overwrite another coordinator's update.
        var update = new org.opensearch.action.update.UpdateRequest(MlIndices.TASK, id).doc(fields)
            .setIfSeqNo(record.getSeqNo()).setIfPrimaryTerm(record.getPrimaryTerm())
            .setRefreshPolicy(org.opensearch.action.support.WriteRequest.RefreshPolicy.IMMEDIATE);
        MlIndices.system(ml.client(), l -> ml.client().update(update, l),
            ActionListener.<org.opensearch.action.update.UpdateResponse>wrap(updated -> {
                var task = new LinkedHashMap<>(record.getSourceAsMap());
                task.putAll(fields);
                listener.onResponse(Response.of(task));
            }, error -> {
                if (org.opensearch.ExceptionsHelper.status(error) == RestStatus.CONFLICT) {
                    ml.getTask(id, ActionListener.wrap(latest -> listener.onResponse(Response.of(latest)), listener::onFailure));
                } else {
                    listener.onFailure(error);
                }
            }));
    }

    private static void batchModel(MlCommons ml, String id, ActionListener<Map<String, Object>> listener) {
        ml.getModel(id, ActionListener.wrap(model -> {
            if (model.get("connector") == null && model.get("connector_id") instanceof String connector) {
                ml.remote().stored(connector, ActionListener.wrap(found -> {
                    model.put("connector", found.getSourceAsMap());
                    listener.onResponse(model);
                }, listener::onFailure));
            } else {
                listener.onResponse(model);
            }
        }, listener::onFailure));
    }

    static String state(MlCommons ml, Object connector, Map<String, Object> job, String previous) {
        if (connector instanceof Map<?, ?> c && c.get("batch_job_status") instanceof Map<?, ?> config
            && config.get("mapping") instanceof Map<?, ?> mapping) {
            Object raw = job.get(config.get("field_name"));
            return raw != null && mapping.get(raw.toString()) instanceof String mapped ? mapped : previous;
        }
        String next = previous;
        for (String field : ml.setting(MlSettings.ML_COMMONS_REMOTE_JOB_STATUS_FIELD)) {
            if (job.get(field) == null) continue;
            String status = job.get(field).toString();
            if (matches(ml, MlSettings.ML_COMMONS_REMOTE_JOB_STATUS_CANCELLING_REGEX, status)) next = "CANCELLING";
            else if (matches(ml, MlSettings.ML_COMMONS_REMOTE_JOB_STATUS_CANCELLED_REGEX, status)) next = "CANCELLED";
            else if (matches(ml, MlSettings.ML_COMMONS_REMOTE_JOB_STATUS_COMPLETED_REGEX, status)) next = "COMPLETED";
            else if (matches(ml, MlSettings.ML_COMMONS_REMOTE_JOB_STATUS_EXPIRED_REGEX, status)) next = "EXPIRED";
            else if (matches(ml, MlSettings.ML_COMMONS_REMOTE_JOB_STATUS_FAILED_REGEX, status)) next = "FAILED";
        }
        return next;
    }

    private static boolean matches(MlCommons ml, Setting<String> regex, String status) {
        return Pattern.compile(ml.setting(regex), Pattern.CASE_INSENSITIVE).matcher(status).find();
    }

    private static void invoke(MlCommons ml, Map<String, Object> model, String action,
                               Map<String, Object> body, ActionListener<Map<String, Object>> listener) {
        if (!"REMOTE".equals(model.get("algorithm"))) throw new IllegalArgumentException("Expected a remote model");
        ml.remote().open(model, ActionListener.wrap(handle -> {
            try {
                ml.remoteWork(() -> {
                    try {
                        Map<String, Object> response = ml.remote().predict(handle, "REMOTE", action, body);
                        Map<?, ?> result = (Map<?, ?>) ((List<?>) response.get("inference_results")).getFirst();
                        if ("cancel_batch_predict".equals(action) && Integer.valueOf(200).equals(result.get("status_code"))) {
                            listener.onResponse(Map.of());
                        } else if (result.get("output") instanceof List<?> outputs && !outputs.isEmpty()
                            && outputs.getFirst() instanceof Map<?, ?> tensor && tensor.get("dataAsMap") instanceof Map<?, ?> data
                            && !"cancel_batch_predict".equals(action)) {
                            Map<String, Object> job = new LinkedHashMap<>();
                            data.forEach((k, v) -> job.put(k.toString(), v));
                            listener.onResponse(job);
                        } else {
                            throw new OpenSearchStatusException("Missing batch job response", RestStatus.BAD_GATEWAY);
                        }
                    } catch (Exception e) {
                        listener.onFailure(e);
                    } finally {
                        ml.closeConnector(handle);
                    }
                });
            } catch (RuntimeException e) {
                ml.closeConnector(handle);
                throw e;
            }
        }, listener::onFailure));
    }
}
