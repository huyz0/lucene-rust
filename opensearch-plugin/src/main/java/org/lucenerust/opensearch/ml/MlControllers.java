// SPDX-License-Identifier: Apache-2.0
package org.lucenerust.opensearch.ml;

import java.util.LinkedHashMap;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;

import org.lucenerust.opensearch.ml.MlActions.Request;
import org.lucenerust.opensearch.ml.MlActions.Response;
import org.opensearch.OpenSearchStatusException;
import org.opensearch.action.delete.DeleteRequest;
import org.opensearch.action.delete.DeleteResponse;
import org.opensearch.action.support.ActionFilters;
import org.opensearch.action.support.WriteRequest;
import org.opensearch.cluster.service.ClusterService;
import org.opensearch.common.inject.Inject;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.rest.RestStatus;
import org.opensearch.core.xcontent.ToXContent;
import org.opensearch.transport.TransportService;

/** Per-user prediction budgets stored in the same controller documents as ML Commons. */
public final class MlControllers {
    static final MlActions.Type CREATE_CONTROLLER = new MlActions.Type(MlActions.ML + "controllers/create");
    static final MlActions.Type GET_CONTROLLER = new MlActions.Type(MlActions.ML + "controllers/get");
    static final MlActions.Type UPDATE_CONTROLLER = new MlActions.Type(MlActions.ML + "controllers/update");
    static final MlActions.Type DELETE_CONTROLLER = new MlActions.Type(MlActions.ML + "controllers/delete");
    private static final String RULES = "user_rate_limiter";
    private final MlCommons ml;
    private record Key(String model, String user) {}
    private record Bucket(long sequence, int workers, LocalModels.RateLimit limit) {
        boolean reusable(long revision, int count) {
            return sequence > revision || (sequence == revision && workers == count);
        }
    }
    private final Map<Key, Bucket> buckets = new ConcurrentHashMap<>();

    MlControllers(MlCommons ml) {
        this.ml = ml;
    }

    private static Map<String, String> rule(Object value) {
        if (!(value instanceof Map<?, ?> fields)) throw new IllegalArgumentException("Expected user rate limiter");
        var parts = new LinkedHashMap<String, String>();
        if (fields.containsKey("limit")) {
            String limit = String.valueOf(fields.get("limit"));
            double number = Double.parseDouble(limit);
            if (!Double.isFinite(number) || number < 0) throw new IllegalArgumentException("Expected a non-negative limit");
            parts.put("limit", limit);
        }
        if (fields.containsKey("unit")) parts.put("unit", TimeUnit.valueOf(String.valueOf(fields.get("unit"))).name());
        return parts;
    }

    static Map<String, Object> document(String id, Map<String, Object> body) {
        if (body.get(RULES) instanceof Map<?, ?> users) {
            Map<String, Object> rules = new LinkedHashMap<>();
            users.forEach((user, value) -> {
                var parts = rule(value);
                if (!parts.isEmpty()) rules.put(user.toString(), parts);
            });
            return Map.of("model_id", id, RULES, rules);
        }
        throw new IllegalArgumentException("Expected user_rate_limiter");
    }

    private void execute(String method, Request request, ActionListener<Response> listener) {
        if (!ml.setting(MlSettings.ML_COMMONS_CONTROLLER_ENABLED)) {
            throw new IllegalStateException("Model controller is disabled");
        }
        String id = request.param("model_id");
        ml.getModel(id, ActionListener.wrap(model -> {
            if (method.equals("GET")) {
                String missing = "Failed to find model controller";
                ml.getDoc(MlIndices.CONTROLLER, id, ActionListener.wrap(r -> {
                    if (!r.isExists()) {
                        throw new OpenSearchStatusException(missing, RestStatus.NOT_FOUND);
                    }
                    listener.onResponse(Response.of(r.getSourceAsMap()));
                }, e -> listener.onFailure(MlCommons.missingIndex(e, missing))));
                return;
            }
            if ("DEPLOYING".equals(model.get("model_state"))) {
                throw new OpenSearchStatusException("Model is deploying", RestStatus.CONFLICT);
            }
            switch (method) {
                case "POST" -> ml.indexDoc(MlIndices.CONTROLLER, id, document(id, request.json()), ActionListener.wrap(r ->
                    mark(id, model, true, Response.of(Map.of("model_id", id, "status", r.getResult().name())), listener), listener::onFailure));
                case "PUT" -> ml.updateDoc(MlIndices.CONTROLLER, id, document(id, request.json()), ActionListener.wrap(r -> {
                    Response result = Response.of((ToXContent) r);
                    if (r.getResult() == org.opensearch.action.DocWriteResponse.Result.UPDATED) {
                        MlControllerNodes.notifyWorkers(ml, id, model, true, result, listener);
                    } else {
                        listener.onResponse(result);
                    }
                }, listener::onFailure));
                case "DELETE" -> {
                    DeleteRequest delete = new DeleteRequest(MlIndices.CONTROLLER, id).setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
                    MlIndices.system(ml.client(), l -> ml.client().delete(delete, l), ActionListener.<DeleteResponse>wrap(r ->
                        mark(id, model, false, Response.of((ToXContent) r), listener), listener::onFailure));
                }
                default -> throw new IllegalArgumentException(method);
            }
        }, listener::onFailure));
    }

    private void mark(String id, Map<String, Object> model, boolean enabled, Response result, ActionListener<Response> listener) {
        buckets.keySet().removeIf(key -> key.model().equals(id));
        ml.updateDoc(MlIndices.MODEL, id, Map.of("is_controller_enabled", enabled), ActionListener.wrap(
            ignored -> MlControllerNodes.notifyWorkers(ml, id, model, enabled, result, listener), listener::onFailure));
    }

    void modelDeleted(String id, DeleteResponse result, ActionListener<DeleteResponse> listener) {
        buckets.keySet().removeIf(key -> key.model().equals(id));
        DeleteRequest delete = new DeleteRequest(MlIndices.CONTROLLER, id).setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
        MlIndices.system(ml.client(), l -> ml.client().delete(delete, l), ActionListener.<DeleteResponse>wrap(
            ignored -> listener.onResponse(result), e -> {
                if (org.opensearch.ExceptionsHelper.unwrapCause(e) instanceof org.opensearch.index.IndexNotFoundException) {
                    listener.onResponse(result);
                } else {
                    listener.onFailure(e);
                }
            }));
    }

    @SuppressWarnings("deprecation")
    boolean canSkip(ClusterService cluster) {
        return !cluster.state().metadata().hasIndex(MlIndices.CONTROLLER) || MlResourceAccess.username(ml.client()) == null;
    }

    /** Reuse the authorized model read. An internal retry after auto-deploy has already paid. */
    void predictionModel(String id, boolean charge, ActionListener<Map<String, Object>> listener) {
        String user = MlResourceAccess.username(ml.client());
        ml.getModel(id, ActionListener.wrap(model -> {
            if (!charge || user == null || !ml.setting(MlSettings.ML_COMMONS_CONTROLLER_ENABLED)
                || !Boolean.TRUE.equals(model.get("is_controller_enabled"))) {
                listener.onResponse(model);
                return;
            }
            ml.getDoc(MlIndices.CONTROLLER, id, ActionListener.wrap(r -> {
                if (r.isExists() && r.getSourceAsMap().get(RULES) instanceof Map<?, ?> users && users.containsKey(user)) {
                    Map<String, String> rule = rule(users.get(user));
                    // Stock stores partial updates and only builds a bucket when both fields exist.
                    if (rule.size() < 2) {
                        listener.onResponse(model);
                        return;
                    }
                    int workers = model.get("current_worker_node_count") instanceof Number n ? Math.max(1, n.intValue()) : 1;
                    double limit = Double.parseDouble(rule.get("limit")) / workers;
                    // Stock rebuilds the complete budget map when the controller changes.
                    // A delayed read of an older revision must never replenish a newer bucket.
                    Bucket bucket = buckets.compute(new Key(id, user), (key, old) ->
                        old != null && old.reusable(r.getSeqNo(), workers) ? old : new Bucket(r.getSeqNo(), workers, new LocalModels.RateLimit(
                            id, Math.max(1, limit), limit, TimeUnit.valueOf(rule.get("unit")).toNanos(1))));
                    if (!bucket.limit().take()) {
                        throw new OpenSearchStatusException(
                            "Request is throttled at user level. If you think there's an issue, please contact your cluster admin.",
                            RestStatus.TOO_MANY_REQUESTS);
                    }
                }
                listener.onResponse(model);
            }, listener::onFailure));
        }, listener::onFailure));
    }

    public static final class Create extends MlActions.Base {
        @Inject
        public Create(TransportService t, ActionFilters f) {
            super(CREATE_CONTROLLER, t, f);
        }

        @Override
        void run(MlCommons ml, Request r, ActionListener<Response> listener) {
            ml.controllers.execute("POST", r, listener);
        }
    }

    public static final class Get extends MlActions.Base {
        @Inject
        public Get(TransportService t, ActionFilters f) {
            super(GET_CONTROLLER, t, f);
        }

        @Override
        void run(MlCommons ml, Request r, ActionListener<Response> listener) {
            ml.controllers.execute("GET", r, listener);
        }
    }

    public static final class Update extends MlActions.Base {
        @Inject
        public Update(TransportService t, ActionFilters f) {
            super(UPDATE_CONTROLLER, t, f);
        }

        @Override
        void run(MlCommons ml, Request r, ActionListener<Response> listener) {
            ml.controllers.execute("PUT", r, listener);
        }
    }

    public static final class Delete extends MlActions.Base {
        @Inject
        public Delete(TransportService t, ActionFilters f) {
            super(DELETE_CONTROLLER, t, f);
        }

        @Override
        void run(MlCommons ml, Request r, ActionListener<Response> listener) {
            ml.controllers.execute("DELETE", r, listener);
        }
    }
}
