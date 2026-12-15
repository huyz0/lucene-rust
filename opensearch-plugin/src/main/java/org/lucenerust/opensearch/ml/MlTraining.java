/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.io.IOException;
import java.util.Base64;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.lucenerust.opensearch.ml.MlActions.Request;
import org.lucenerust.opensearch.ml.MlActions.Response;
import org.opensearch.OpenSearchStatusException;
import org.opensearch.action.support.ActionFilters;
import org.opensearch.common.inject.Inject;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.rest.RestStatus;
import org.opensearch.core.xcontent.NamedXContentRegistry;
import org.opensearch.transport.TransportService;

/** Training is a local CPU job, separate from the ONNX and Torch model deployment path. */
public final class MlTraining {
    static final MlActions.Type TRAIN = new MlActions.Type(MlActions.ML + "train");
    static final MlActions.Type TRAIN_PREDICT = new MlActions.Type(MlActions.ML + "trainAndPredict");
    static final Set<String> ALGORITHMS = Set.of("KMEANS", "LINEAR_REGRESSION", "LOGISTIC_REGRESSION",
        "AD_LIBSVM", "FIT_RCF", "BATCH_RCF", "RCF_SUMMARIZE");

    static final MlActions.Type WORKER = new MlActions.Type(MlActions.ML + "predict[worker]");

    private MlTraining() {}

    static void checkDeployment(Map<String, Object> model) {
        if ("TRAINED".equals(model.get("model_state")) && ALGORITHMS.contains(String.valueOf(model.get("algorithm")))) {
            throw new IllegalArgumentException("Trained tabular models are used directly without deployment");
        }
    }

    public static class Worker extends MlActions.Base {
        private final NamedXContentRegistry registry;
        private final TransportService transport;
        private final boolean forwarded;

        @Inject
        public Worker(TransportService t, ActionFilters f, NamedXContentRegistry registry) {
            this(WORKER, t, f, registry);
        }

        Worker(MlActions.Type type, TransportService t, ActionFilters f, NamedXContentRegistry registry) {
            super(type, t, f, in -> new Request(in, type == MlActions.PREDICT));
            this.registry = registry;
            this.transport = t;
            this.forwarded = type == WORKER;
        }

        @Override
        void run(MlCommons ml, Request request, ActionListener<Response> listener) throws IOException {
            predict(ml, request, registry, listener, transport, forwarded);
        }
    }

    abstract static class Training extends MlActions.Base {
        private final boolean combined;
        private final NamedXContentRegistry registry;
        private final TransportService transport;

        Training(MlActions.Type type, TransportService t, ActionFilters f, NamedXContentRegistry registry) {
            super(type, t, f, Request::readTraining);
            this.registry = registry;
            this.combined = type == TRAIN_PREDICT;
            this.transport = t;
        }

        @Override
        void run(MlCommons ml, Request request, ActionListener<Response> listener) throws IOException {
            String algorithm = request.param("algorithm");
            if (!ALGORITHMS.contains(algorithm)) throw new IllegalArgumentException("Unsupported algorithm: " + algorithm);
            var workers = ml.eligibleNodes(algorithm, true);
            if (!combined && ml.setting(MlSettings.ML_COMMONS_MULTI_TENANCY_ENABLED)) {
                // The stock training wire has no tenant field. Accelerated workers
                // retain the coordinating node's tenant through ThreadContext.
                MlTenant.receive(ml, MlTenant.current(ml.client()));
                workers.removeIf(node -> !MlStockNodes.ours(node));
                if (workers.isEmpty()) throw new IllegalArgumentException("No eligible tenant-aware training worker");
            }
            if (workers.stream().noneMatch(node -> node.getId().equals(ml.localNodeId()))) {
                if (request.assigned) throw new IllegalArgumentException("Training worker is no longer eligible");
                var action = combined ? TRAIN_PREDICT : TRAIN;
                transport.sendRequest(workers.getFirst(), action.name(), new Request(request.params, request.body).asTraining(),
                    org.opensearch.transport.TransportRequestOptions.EMPTY,
                    new org.opensearch.action.ActionListenerResponseHandler<>(listener, Response::stockPredict));
                return;
            }
            ml.checkLocalResources();
            Map<String, Object> body = request.json();
            TrainingFrame.load(ml, body, registry, ActionListener.wrap(frame -> {
                var model = new TabularModels(algorithm, frame, parameters(body));
                if (!combined && Boolean.parseBoolean(request.param("async"))) {
                    ml.createTask("TRAINING", algorithm, null, List.of(ml.localNodeId()), true,
                        ActionListener.wrap(id -> {
                            listener.onResponse(Response.of(Map.of("task_id", id, "status", "CREATED")).asStockPredict());
                            MlTraining.execute(ml, model, combined, ActionListener.wrap(
                                result -> ml.finishTask(id, "COMPLETED", result.containsKey("model_id")
                                    ? Map.of("model_id", result.get("model_id")) : Map.of()),
                                e -> ml.finishTask(id, "FAILED", Map.of("error", String.valueOf(e.getMessage())))));
                        }, listener::onFailure));
                } else {
                    MlTraining.execute(ml, model, combined, ActionListener.wrap(result -> listener.onResponse(Response.of(result).asStockPredict()), listener::onFailure));
                }
            }, listener::onFailure));
        }
    }

    private static void execute(MlCommons ml, TabularModels model, boolean combined,
                                ActionListener<Map<String, Object>> listener) {
        try {
            ml.client().threadPool().executor(MlCommons.GENERAL_THREAD_POOL).execute(() -> {
                try {
                    if (combined) {
                        listener.onResponse(model.predict(null));
                        return;
                    }
                    Map<String, Object> doc = new LinkedHashMap<>();
                    doc.put("algorithm", model.algorithm());
                    doc.put("name", model.algorithm());
                    doc.put("model_version", "1.0.0");
                    doc.put("model_state", "TRAINED");
                    doc.put("is_hidden", false);
                    // Stock writes ungrouped training results without a user. Existing owner fields are still checked on prediction.
                    doc.put("model_content", Base64.getEncoder().encodeToString(model.train()));
                    ml.indexDoc(MlIndices.MODEL, null, doc, ActionListener.wrap(r ->
                        listener.onResponse(Map.of("model_id", r.getId(), "status", "COMPLETED")), listener::onFailure));
                } catch (Exception e) {
                    listener.onFailure(e);
                }
            });
        } catch (Exception e) {
            listener.onFailure(e);
        }
    }

    @SuppressWarnings("unchecked")
    private static Map<String, Object> parameters(Map<String, Object> body) {
        return (Map<String, Object>) body.getOrDefault("parameters", Map.of());
    }

    static void predict(MlCommons ml, Request r, NamedXContentRegistry registry, ActionListener<Response> listener, TransportService transport, boolean forwarded) throws IOException {
        if (r.stockUser != null && !r.stockUser.getName().equals(MlResourceAccess.username(ml.client()))) {
            throw new OpenSearchStatusException("Prediction caller does not match the authenticated user", RestStatus.FORBIDDEN);
        }
        String id = r.param("model_id");
        String route = r.param("algorithm");
        Map<String, Object> body = r.json();
        boolean batch = "batch_predict".equals(r.param("action_type"));
        boolean tabular = route != null ? ALGORITHMS.contains(route) : body.containsKey("input_data") || body.containsKey("input_index");
        if (!batch && !tabular) {
            if (forwarded) throw new IllegalArgumentException("Expected batch or tabular prediction");
            ml.predict(route, id, body, ActionListener.wrap(m -> listener.onResponse(Response.of(m).asStockPredict()), listener::onFailure));
            return;
        }
        if (batch) {
            MlBatch.dispatch(ml, r, body, transport, forwarded, listener);
            return;
        }
        var workers = ml.eligibleNodes(route, true);
        if (workers.stream().noneMatch(n -> n.getId().equals(ml.localNodeId()))) {
            if (forwarded || r.assigned) throw new IllegalArgumentException("Prediction worker is no longer eligible");
            var worker = workers.stream().min(java.util.Comparator.comparing(org.opensearch.cluster.node.DiscoveryNode::getId)).orElseThrow();
            if (route != null) {
                ml.stockNodes.predict(worker, id, route, MlCommons.json(body), listener);
            } else {
                ml.getModel(id, true, ActionListener.wrap(model -> {
                    String algorithm = String.valueOf(model.get("algorithm"));
                    if (!ALGORITHMS.contains(algorithm)) throw new IllegalArgumentException("Model algorithm does not match request");
                    ml.stockNodes.predict(worker, id, algorithm, MlCommons.json(body), listener);
                }, listener::onFailure));
            }
            return;
        }
        var caller = MlResourceAccess.caller(ml.client());
        ml.groups.readModel(id, true, ActionListener.wrap(get -> {
            if (!get.isExists()) throw new OpenSearchStatusException("Failed to find model", RestStatus.NOT_FOUND);
            Map<String, Object> doc = get.getSourceAsMap();
            String algorithm = String.valueOf(doc.get("algorithm"));
            if (!ALGORITHMS.contains(algorithm) || !"TRAINED".equals(doc.get("model_state"))
                || route != null && !algorithm.equals(route)) {
                throw new IllegalArgumentException("Model algorithm does not match request");
            }
            if (caller != null && doc.get("user") instanceof Map<?, ?> owner
                && (!(owner.get("backend_roles") instanceof List<?> roles) || caller.getBackendRoles() == null
                || java.util.Collections.disjoint(roles, caller.getBackendRoles()))) {
                throw new org.opensearch.OpenSearchException("User: " + caller.getName() + " does not have permissions to run predict by model: " + id);
            }
            ml.checkLocalResources();
            TrainingFrame.load(ml, body, registry, ActionListener.wrap(frame ->
                ml.client().threadPool().executor(MlCommons.PREDICT_THREAD_POOL).execute(() -> {
                    try {
                        var model = new TabularModels(algorithm, frame, parameters(body));
                        byte[] bytes = Base64.getDecoder().decode((String) doc.get("model_content"));
                        listener.onResponse(Response.of(model.predict(bytes)).asStockPredict());
                    } catch (Exception e) {
                        listener.onFailure(e);
                    }
                }), listener::onFailure));
        }, listener::onFailure));
    }

    public static final class Train extends Training {
        @Inject
        public Train(TransportService t, ActionFilters f, NamedXContentRegistry x) {
            super(TRAIN, t, f, x);
        }
    }

    public static final class TrainPredict extends Training {
        @Inject
        public TrainPredict(TransportService t, ActionFilters f, NamedXContentRegistry x) {
            super(TRAIN_PREDICT, t, f, x);
        }
    }
}
