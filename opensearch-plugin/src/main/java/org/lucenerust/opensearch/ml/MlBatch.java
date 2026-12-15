/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.Comparator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.HashSet;
import org.lucenerust.opensearch.ml.MlActions.Request;
import org.lucenerust.opensearch.ml.MlActions.Response;
import org.opensearch.OpenSearchStatusException;
import org.opensearch.action.support.ActionFilters;
import org.opensearch.common.inject.Inject;
import org.opensearch.cluster.node.DiscoveryNode;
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

    static void dispatch(MlCommons ml, Request request, Map<String, Object> body, TransportService transport,
                         boolean forwarded, ActionListener<Response> listener) {
        enabled(ml);
        String id = request.param("model_id");
        if (body.get("dlq") instanceof Map<?, ?> queue && (queue.get("bucket") == null || queue.get("region") == null)) {
            // Stock maps the validation failure in the model-access callback to 403.
            throw new OpenSearchStatusException("Failed to Validate Access for ModelId " + id, RestStatus.FORBIDDEN);
        }
        ActionListener<Response> result = request.assigned
            ? ActionListener.wrap(r -> listener.onResponse(r.asStockPredict()), listener::onFailure) : listener;
        ml.getModel(id, true, ActionListener.wrap(model -> {
            var workers = ml.eligibleNodes("REMOTE", true);
            // Elect the same admission node for all models, before applying the
            // deployment plan. Only the provider call runs on the selected worker.
            var order = Comparator.comparing(DiscoveryNode::getId);
            var owner = workers.stream().filter(MlStockNodes::ours).min(order);
            if (!Boolean.TRUE.equals(model.get("deploy_to_all_nodes"))
                && model.get("planning_worker_nodes") instanceof List<?> plan && !plan.isEmpty()) {
                workers.removeIf(node -> !plan.contains(node.getId()));
            }
            String target = forwarded ? request.param("batch_worker") : null;
            if (request.assigned || forwarded && target == null) target = ml.localNodeId();
            if (target != null) {
                String selected = target;
                workers.removeIf(node -> !selected.equals(node.getId()));
            }
            var worker = workers.stream().min(order)
                .orElseThrow(() -> new IllegalArgumentException("Prediction worker is no longer eligible"));
            if (!MlStockNodes.ours(worker)) {
                ml.stockNodes.predict(worker, id, "REMOTE", MlCommons.json(body), true, result);
                return;
            }
            if (forwarded && "execute".equals(request.param("batch_phase"))) {
                if (!worker.getId().equals(ml.localNodeId())) throw new IllegalArgumentException("Batch worker changed");
                execute(ml, id, body, result);
                return;
            }
            DiscoveryNode admission = owner.orElseThrow();
            if (!admission.getId().equals(ml.localNodeId())) {
                if (forwarded && target != null && request.param("batch_phase") != null) {
                    throw new IllegalArgumentException("Batch admission node changed");
                }
                send(transport, admission, "admit", worker, id, body, result);
                return;
            }
            admit(ml, transport, worker, id, body, result);
        }, result::onFailure));
    }

    private static void send(TransportService transport, DiscoveryNode destination, String phase, DiscoveryNode worker,
                             String id, Map<String, Object> body, ActionListener<Response> listener) {
        var request = new Request(Map.of("model_id", id, "action_type", "batch_predict", "batch_phase", phase,
            "batch_worker", worker.getId()), MlCommons.json(body).getBytes(java.nio.charset.StandardCharsets.UTF_8));
        transport.sendRequest(destination, MlTraining.WORKER.name(), request, org.opensearch.transport.TransportRequestOptions.EMPTY,
            new org.opensearch.action.ActionListenerResponseHandler<>(listener, Response::new));
    }

    private static void admit(MlCommons ml, TransportService transport, DiscoveryNode worker, String id,
                              Map<String, Object> body, ActionListener<Response> listener) {
        // Keep the reservation through the immediate refresh. Exclude every
        // reserved ID from this count even if a write completes during the search.
        String taskId = org.opensearch.common.UUIDs.randomBase64UUID();
        Set<String> pending = reserve(taskId);
        ActionListener<Response> done = ActionListener.runAfter(listener, () -> release(taskId));
        try {
            // Stock admission counts all tenants, like the pending reservations.
            var query = QueryBuilders.boolQuery()
                .mustNot(QueryBuilders.idsQuery().addIds(pending.toArray(String[]::new)))
                .filter(QueryBuilders.termQuery("task_type", TYPE)).filter(QueryBuilders.termsQuery("state", "CREATED", "RUNNING"));
            MlIndices.<Long>system(ml.client(), l -> ml.count(MlIndices.TASK, query, l),
                ActionListener.wrap(count -> {
                    int limit = ml.setting(MlSettings.ML_COMMONS_MAX_BATCH_INFERENCE_TASKS);
                    if (count + pending.size() > limit) {
                        throw new OpenSearchStatusException("Exceeded maximum limit for BATCH_PREDICTION tasks. To increase the limit, update the plugins.ml_commons.max_batch_inference_tasks setting.", RestStatus.TOO_MANY_REQUESTS);
                    }
                    ActionListener<Response> received = ActionListener.wrap(reply -> {
                        Map<String, Object> job = new LinkedHashMap<>(MlCommons.parse(reply.json));
                        job.put("dlq", body.get("dlq"));
                        long now = MlCommons.now();
                        Map<String, Object> task = Map.of("model_id", id, "task_type", TYPE, "state", "RUNNING",
                            "worker_node", List.of(worker.getId()), "function_name", "REMOTE", "is_async", false,
                            "create_time", now, "last_update_time", now, "remote_job", job);
                        ml.indexDoc(MlIndices.TASK, taskId, task, ActionListener.wrap(r -> done.onResponse(Response.of(
                            Map.of("task_id", r.getId(), "status", "CREATED", "remote_job", job))), done::onFailure));
                    }, done::onFailure);
                    if (worker.getId().equals(ml.localNodeId())) {
                        execute(ml, id, body, received);
                    } else {
                        send(transport, worker, "execute", worker, id, body, received);
                    }
                }, done::onFailure));
        } catch (Exception e) {
            done.onFailure(e);
        }
    }

    private static void execute(MlCommons ml, String id, Map<String, Object> body, ActionListener<Response> listener) {
        ml.controllers.predictionModel(id, true, ActionListener.wrap(model -> {
            if (Boolean.FALSE.equals(model.get("is_enabled"))) {
                throw new OpenSearchStatusException("Model is disabled.", RestStatus.FORBIDDEN);
            }
            ml.local().admit(id);
            invoke(ml, model, "batch_predict", body, ActionListener.wrap(
                data -> listener.onResponse(Response.of(data)), listener::onFailure));
        }, listener::onFailure));
    }

    static void task(MlCommons ml, String id, boolean cancel, ActionListener<Response> listener) {
        task(ml, id, cancel, false, listener);
    }

    static void poll(MlCommons ml, String id, String tenant, ActionListener<Response> listener) {
        // Restore the scheduler's context before moving on to the next tenant,
        // including when a provider fails asynchronously.
        MlIndices.<Response>system(ml.client(), scoped -> {
            try {
                MlTenant.receive(ml, tenant);
                task(ml, id, false, true, scoped);
            } catch (Exception e) {
                scoped.onFailure(e);
            }
        }, listener);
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
            Map<String, Object> job = new LinkedHashMap<>();
            ((Map<?, ?>) task.get("remote_job")).forEach((k, v) -> job.put(k.toString(), v));
            // Count lookup and action derivation failures against the same budget as HTTP failures.
            java.util.function.BiConsumer<Map<String, Object>, Exception> failed = (model, failure) -> {
                if (!background) {
                    listener.onFailure(failure);
                    return;
                }
                int retries = job.get("num_of_retries") instanceof Number n ? n.intValue() : 0;
                job.put("num_of_retries", retries + 1);
                String state = retries >= 10 ? "UNREACHABLE" : (String) task.get("state");
                MlBatchFailure delivery = model == null ? null : MlBatchFailure.prepare(job, state, failure);
                if (delivery != null) job.remove("dlq");
                save(ml, record, job, state, delivery == null ? null : () -> delivery.deliver(ml, model),
                    ActionListener.wrap(ignored -> listener.onFailure(failure), listener::onFailure));
            };
            batchModel(ml, (String) task.get("model_id"), ActionListener.wrap(model -> {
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
                        // Only the submitted task can choose the destination.
                        data.forEach((k, v) -> { if (!"dlq".equals(k)) job.put(k, v); });
                        String state = state(ml, connector, job, (String) task.get("state"));
                        MlBatchFailure delivery = background ? MlBatchFailure.prepare(job, state, null) : null;
                        save(ml, record, job, state, delivery == null ? null : () -> delivery.deliver(ml, model), listener);
                    }, failure -> failed.accept(model, failure)));
            }, failure -> failed.accept(null, failure)));
        }, e -> listener.onFailure(MlCommons.missingIndex(e, missing))));
    }

    private static void save(MlCommons ml, org.opensearch.action.get.GetResponse record, Map<String, Object> job,
                             String state, Runnable afterCommit, ActionListener<Response> listener) {
        String id = record.getId();
        Map<String, Object> fields = Map.of("remote_job", job, "state", state, "last_update_time", MlCommons.now());
        // A stale poll must never overwrite another coordinator's update.
        var update = new org.opensearch.action.update.UpdateRequest(MlIndices.TASK, id).doc(fields)
            .setIfSeqNo(record.getSeqNo()).setIfPrimaryTerm(record.getPrimaryTerm())
            .setRefreshPolicy(org.opensearch.action.support.WriteRequest.RefreshPolicy.IMMEDIATE);
        MlIndices.system(ml.client(), l -> ml.client().update(update, l),
            ActionListener.<org.opensearch.action.update.UpdateResponse>wrap(updated -> {
                if (afterCommit != null) afterCommit.run();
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
        return MlBatchProvider.state(connector, job, previous, () -> MlBatchProvider.defaultState(
            job, previous, ml.setting(MlSettings.ML_COMMONS_REMOTE_JOB_STATUS_FIELD),
            Map.of(
                "CANCELLING", ml.setting(MlSettings.ML_COMMONS_REMOTE_JOB_STATUS_CANCELLING_REGEX),
                "CANCELLED", ml.setting(MlSettings.ML_COMMONS_REMOTE_JOB_STATUS_CANCELLED_REGEX),
                "COMPLETED", ml.setting(MlSettings.ML_COMMONS_REMOTE_JOB_STATUS_COMPLETED_REGEX),
                "EXPIRED", ml.setting(MlSettings.ML_COMMONS_REMOTE_JOB_STATUS_EXPIRED_REGEX),
                "FAILED", ml.setting(MlSettings.ML_COMMONS_REMOTE_JOB_STATUS_FAILED_REGEX))));
    }

    private static void invoke(MlCommons ml, Map<String, Object> model, String action,
                               Map<String, Object> body, ActionListener<Map<String, Object>> listener) {
        if (!"REMOTE".equals(model.get("algorithm"))) throw new IllegalArgumentException("Expected a remote model");
        ml.remote().open(model, ActionListener.wrap(handle -> {
            try {
                ml.remoteWork(() -> {
                    try {
                        Map<String, Object> response = ml.remote().predict(handle, "REMOTE", action, body);
                        listener.onResponse(MlBatchProvider.result(action, response));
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
