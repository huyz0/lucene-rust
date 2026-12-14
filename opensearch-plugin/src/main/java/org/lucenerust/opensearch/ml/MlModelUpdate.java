/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import org.opensearch.OpenSearchStatusException;
import org.opensearch.action.get.GetResponse;
import org.opensearch.action.index.IndexRequest;
import org.opensearch.action.index.IndexResponse;
import org.opensearch.action.support.WriteRequest;
import org.opensearch.action.update.UpdateResponse;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.rest.RestStatus;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** Prepare model changes under the caller's permissions and refresh deployed copies after the write. */
final class MlModelUpdate {
    private final MlCommons ml;

    MlModelUpdate(MlCommons ml) {
        this.ml = ml;
    }

    @SuppressWarnings("unchecked")
    public void updateModel(String id, Map<String, Object> body, ActionListener<UpdateResponse> listener) {
        Map<String, Object> fields = new LinkedHashMap<>();
        for (String key : List.of("name", "description")) {
            if (body.get(key) != null) {
                fields.put(key, String.valueOf(body.get(key)));
            }
        }
        if (body.get("is_enabled") != null) {
            fields.put("is_enabled", body.get("is_enabled"));
        }
        if (body.get("rate_limiter") instanceof Map<?, ?> rate) {
            Object limit = rate.get("limit");
            Object unit = rate.get("unit");
            if (limit != null) {
                double v;
                try {
                    v = Double.parseDouble(String.valueOf(limit));
                } catch (NumberFormatException e) {
                    v = -1;
                }
                if (v < 0 || Double.isNaN(v)) {
                    listener.onFailure(new org.opensearch.OpenSearchParseException("Limit field must be a positive number."));
                    return;
                }
            }
            if (unit != null) {
                try {
                    java.util.concurrent.TimeUnit.valueOf(String.valueOf(unit));
                } catch (IllegalArgumentException e) {
                    listener.onFailure(new IllegalArgumentException("No enum constant java.util.concurrent.TimeUnit." + unit));
                    return;
                }
            }
            if (limit != null || unit != null) {
                Map<String, Object> merged = new LinkedHashMap<>();
                if (limit != null) {
                    merged.put("limit", String.valueOf(limit));
                }
                if (unit != null) {
                    merged.put("unit", String.valueOf(unit));
                }
                fields.put("rate_limiter", merged);
            }
        }
        if (body.get("model_config") instanceof Map<?, ?> config && config.get("model_type") == null) {
            listener.onFailure(new IllegalArgumentException("model type is null"));
            return;
        }
        apply(id, body, fields, listener);
    }

    @SuppressWarnings("unchecked")
    private void apply(String id, Map<String, Object> body, Map<String, Object> fields, ActionListener<UpdateResponse> listener) {
        ml.groups.readModel(id, ActionListener.wrap(g -> {
            if (g.isExists() == false) {
                throw new OpenSearchStatusException("Failed to find model", RestStatus.NOT_FOUND);
            }
            Map<String, Object> stored = g.getSourceAsMap();
            boolean remoteModel = "REMOTE".equals(stored.get("algorithm"));
            if (remoteModel == false && (body.get("connector_id") != null || body.get("connector") != null)) {
                throw new OpenSearchStatusException("Trying to update the connector or connector_id field on a local model.", RestStatus.BAD_REQUEST);
            }
            Runnable write = () -> {
                if (body.get("model_config") instanceof Map<?, ?> config) {
                    Map<String, Object> merged = new LinkedHashMap<>(stored.get("model_config") instanceof Map<?, ?> m ? (Map<String, Object>) m : Map.of());
                    merged.putAll(MlCommons.modelConfig((Map<String, Object>) config));
                    fields.put("model_config", merged);
                }
                fields.put("model_id", id);
                fields.put("last_updated_time", MlCommons.now());
                updateModelFields(g, fields, ActionListener.wrap(u -> {
                    Map<String, Object> doc = new LinkedHashMap<>(stored);
                    doc.putAll(fields);
                    if (fields.get("rate_limiter") instanceof Map<?, ?> given) {
                        Map<String, Object> rate = new LinkedHashMap<>(stored.get("rate_limiter") instanceof Map<?, ?> m ? (Map<String, Object>) m : Map.of());
                        rate.putAll((Map<String, Object>) given);
                        doc.put("rate_limiter", rate);
                    }
                    List<String> nodes = MlStockNodes.workers(ml.clusterState().nodes(), doc);
                    if (nodes.isEmpty()) {
                        listener.onResponse(u);
                        return;
                    }
                    MlNodes.Request request = new MlNodes.Request(MlNodes.Op.UPDATE, id, MlCommons.json(doc).getBytes(java.nio.charset.StandardCharsets.UTF_8), nodes.toArray(String[]::new));
                    ml.client().execute(MlNodes.Action.INSTANCE, request, ActionListener.wrap(r -> {
                        if (!r.failures().isEmpty() || r.getNodes().size() != nodes.size() || r.getNodes().stream().anyMatch(n -> n.error != null)) {
                            throw new OpenSearchStatusException("Failed to refresh all model workers", RestStatus.SERVICE_UNAVAILABLE);
                        }
                        listener.onResponse(u);
                    }, listener::onFailure));
                }, listener::onFailure));
            };
            Runnable prepare = () -> {
                if (body.get("connector") instanceof Map<?, ?> replacement) {
                    if (!(stored.get("connector") instanceof Map<?, ?>) || body.containsKey("connector_id")) {
                        throw new IllegalArgumentException("Expected an inline connector model");
                    }
                    if (!List.of("REGISTERED", "UNDEPLOYED", "DEPLOY_FAILED").contains(stored.get("model_state"))
                        || ml.local().isDeployed(id)) {
                        throw new OpenSearchStatusException("Undeploy the model before replacing its inline connector", RestStatus.CONFLICT);
                    }
                    ml.remote().encrypt(ml.remote().connectorDoc((Map<String, Object>) replacement, false), ActionListener.wrap(connector -> {
                        fields.put("connector", connector);
                        confirmUndeployed(id, write, listener);
                    }, listener::onFailure));
                } else {
                    write.run();
                }
            };
            if (body.get("model_group_id") != null) {
                String group = String.valueOf(body.get("model_group_id"));
                ml.groups.getModelGroup(group, ActionListener.wrap(ignored -> {
                    fields.put("model_group_id", group);
                    prepare.run();
                }, e -> listener.onFailure(e instanceof OpenSearchStatusException ex && ex.status() == RestStatus.NOT_FOUND
                    ? new OpenSearchStatusException("Failed to find the model group with the provided model group id in the update model input, MODEL_GROUP_ID: " + group, RestStatus.NOT_FOUND)
                    : e)));
            } else {
                prepare.run();
            }
        }, e -> listener.onFailure(MlCommons.missingIndex(e, "Failed to find model"))));
    }

    /** A previous undeploy may have missed a worker. Verify all live nodes before the conditional write. */
    private void confirmUndeployed(String id, Runnable write, ActionListener<UpdateResponse> listener) {
        var nodes = ml.clusterState().nodes().getNodes();
        if (!nodes.values().stream().allMatch(MlStockNodes::ours)) {
            throw new OpenSearchStatusException("Replacing a connector requires all nodes to confirm undeployment", RestStatus.CONFLICT);
        }
        var request = new MlNodes.Request(MlNodes.Op.CHECK_UNDEPLOYED, id, new byte[0], nodes.keySet().toArray(String[]::new));
        ml.client().execute(MlNodes.Action.INSTANCE, request, ActionListener.wrap(response -> {
            if (!response.failures().isEmpty() || response.getNodes().size() != nodes.size()
                || response.getNodes().stream().anyMatch(n -> n.payload == null)
                || !nodes.equals(ml.clusterState().nodes().getNodes())) {
                throw new OpenSearchStatusException("Could not confirm model undeployment on every node", RestStatus.CONFLICT);
            }
            write.run();
        }, listener::onFailure));
    }

    /** A replacement connector must not inherit the old endpoint's credentials through a recursive document merge. */
    private void updateModelFields(GetResponse current, Map<String, Object> fields, ActionListener<UpdateResponse> listener) {
        if (!fields.containsKey("connector")) {
            ml.updateDoc(MlIndices.MODEL, current.getId(), fields, listener);
            return;
        }
        Map<String, Object> source = new LinkedHashMap<>(current.getSourceAsMap());
        source.putAll(fields);
        IndexRequest request = new IndexRequest(MlIndices.MODEL).id(current.getId()).source(source)
            .setIfSeqNo(current.getSeqNo()).setIfPrimaryTerm(current.getPrimaryTerm()).setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
        MlIndices.system(ml.client(), l -> ml.client().index(request, l), ActionListener.<IndexResponse>wrap(r -> {
            UpdateResponse result = new UpdateResponse(r.getShardInfo(), r.getShardId(), r.getId(), r.getSeqNo(), r.getPrimaryTerm(),
                r.getVersion(), org.opensearch.action.DocWriteResponse.Result.UPDATED);
            result.setForcedRefresh(r.forcedRefresh());
            listener.onResponse(result);
        }, listener::onFailure));
    }
}
