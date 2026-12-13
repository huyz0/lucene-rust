/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import static org.lucenerust.opensearch.ml.MlCommons.missingIndex;
import static org.lucenerust.opensearch.ml.MlCommons.now;

import org.opensearch.OpenSearchStatusException;
import org.opensearch.action.delete.DeleteRequest;
import org.opensearch.action.delete.DeleteResponse;
import org.opensearch.action.get.GetResponse;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.action.search.SearchResponse;
import org.opensearch.index.query.BoolQueryBuilder;
import org.opensearch.action.support.WriteRequest;
import org.opensearch.action.update.UpdateRequest;
import org.opensearch.action.update.UpdateResponse;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.rest.RestStatus;
import org.opensearch.index.query.QueryBuilders;
import org.opensearch.search.builder.SearchSourceBuilder;
import java.util.LinkedHashMap;
import java.util.Map;

/** Model group lifecycle and optimistic version allocation. */
record ModelGroups(MlCommons ml, org.opensearch.cluster.service.ClusterService clusterService) {
    /** Recheck group membership even for already-deployed models. */
    void readModel(String id, ActionListener<GetResponse> listener) {
        readModel(id, false, listener);
    }

    void readModel(String id, boolean tabularRead, ActionListener<GetResponse> listener) {
        var access = MlResourceAccess.current(ml);
        ml.getDoc(MlIndices.MODEL, id, ActionListener.wrap(model -> {
            if (access.unrestricted() || !model.isExists()) {
                listener.onResponse(model);
                return;
            }
            Object groupId = model.getSourceAsMap().get("model_group_id");
            if (groupId == null && "TRAINED".equals(model.getSourceAsMap().get("model_state"))
                && MlTraining.ALGORITHMS.contains(String.valueOf(model.getSourceAsMap().get("algorithm")))
                && (tabularRead || model.getSourceAsMap().get("user") instanceof Map<?, ?> owner && access.user().getName().equals(owner.get("name")))) {
                listener.onResponse(model);
                return;
            }
            if (groupId == null) {
                throw new OpenSearchStatusException("Model has no model group", RestStatus.FORBIDDEN);
            }
            readGroup(groupId.toString(), ActionListener.wrap(group -> {
                access.check(group);
                listener.onResponse(model);
            }, listener::onFailure));
        }, listener::onFailure));
    }

    /** Apply the group filter before model search, including counts and aggregations. */
    void searchModels(SearchSourceBuilder source, BoolQueryBuilder query, ActionListener<SearchResponse> listener) {
        // MLSearchHandler in 3.9 uses the first 10,000 accessible groups and includes legacy models.
        var visible = new SearchSourceBuilder().fetchSource(false).size(10000);
        MlResourceAccess.current(ml).filter(visible);
        ml.searchDocs(new SearchRequest(MlIndices.MODEL_GROUP).source(visible), ActionListener.wrap(result -> {
            var hits = result.getHits();
            var ids = new java.util.ArrayList<String>();
            for (var hit : hits) {
                ids.add(hit.getId());
            }
            var allowed = QueryBuilders.boolQuery().should(QueryBuilders.boolQuery().mustNot(QueryBuilders.existsQuery("model_group_id")));
            if (!ids.isEmpty()) {
                allowed.should(QueryBuilders.termsQuery("model_group_id", ids));
            }
            query.filter(allowed);
            ml.searchDocs(new SearchRequest(MlIndices.MODEL).source(source), listener);
        }, listener::onFailure));
    }

    /** {@code POST _plugins/_ml/model_groups/_register}: {@code model_group_id} of the new group. */
    public void registerModelGroup(Map<String, Object> body, ActionListener<String> listener) {
        Object name = body.get("name");
        if (name == null || String.valueOf(name).isBlank()) {
            listener.onFailure(new IllegalArgumentException("model group name is null"));
            return;
        }
        findGroupByName(String.valueOf(name), ActionListener.wrap(existing -> {
            if (existing != null) {
                throw new IllegalArgumentException(
                    "The name you provided is already being used by a model group with ID: " + existing.getKey() + "."
                );
            }
            createGroup(String.valueOf(name), body, listener);
        }, listener::onFailure));
    }

    private void createGroup(String name, Map<String, Object> body, ActionListener<String> listener) {
        String description = (String) body.get("description");
        Map<String, Object> group = new LinkedHashMap<>();
        group.put("name", name);
        if (description != null) {
            group.put("description", description);
        }
        group.put("latest_version", 0);
        MlResourceAccess.current(ml).create(body, group);
        long t = now();
        group.put("created_time", t);
        group.put("last_updated_time", t);
        ml.indexDoc(MlIndices.MODEL_GROUP, null, group, ActionListener.wrap(r -> listener.onResponse(r.getId()), listener::onFailure));
    }

    private void findGroupByName(String name, ActionListener<Map.Entry<String, Map<String, Object>>> listener) {
        if (clusterService.state().metadata().hasIndex(MlIndices.MODEL_GROUP) == false) {
            listener.onResponse(null);
            return;
        }
        SearchRequest request = new SearchRequest(MlIndices.MODEL_GROUP).source(
            new SearchSourceBuilder().query(QueryBuilders.termQuery("name.keyword", name)).size(1)
        );
        ml.searchDocs(request, ActionListener.wrap(r -> {
            if (r.getHits().getHits().length == 0) {
                listener.onResponse(null);
            } else {
                var hit = r.getHits().getHits()[0];
                listener.onResponse(Map.entry(hit.getId(), hit.getSourceAsMap()));
            }
        }, listener::onFailure));
    }

    /** {@code GET _plugins/_ml/model_groups/<id>}. */
    public void getModelGroup(String id, ActionListener<Map<String, Object>> listener) {
        readGroup(id, ActionListener.wrap(group -> {
            MlResourceAccess.current(ml).check(group);
            listener.onResponse(group);
        }, listener::onFailure));
    }

    private void readGroup(String id, ActionListener<Map<String, Object>> listener) {
        String missing = "Failed to find model group with the provided model group id: " + id;
        ml.getDoc(MlIndices.MODEL_GROUP, id, ActionListener.wrap(r -> {
            if (r.isExists() == false) {
                throw new OpenSearchStatusException(missing, RestStatus.NOT_FOUND);
            }
            listener.onResponse(r.getSourceAsMap());
        }, e -> listener.onFailure(missingIndex(e, missing))));
    }

    /** {@code PUT _plugins/_ml/model_groups/<id>}: name and description. */
    public void updateModelGroup(String id, Map<String, Object> body, ActionListener<UpdateResponse> listener) {
        readGroup(id, ActionListener.wrap(group -> {
            Map<String, Object> fields = new LinkedHashMap<>();
            MlResourceAccess.current(ml).update(group, body, fields);
            if (body.get("name") != null) {
                fields.put("name", body.get("name"));
            }
            if (body.get("description") != null) {
                fields.put("description", body.get("description"));
            }
            fields.put("last_updated_time", now());
            ml.updateDoc(MlIndices.MODEL_GROUP, id, fields, listener);
        }, listener::onFailure));
    }

    /** {@code DELETE _plugins/_ml/model_groups/<id>}: refused while the group has models. */
    public void deleteModelGroup(String id, ActionListener<DeleteResponse> listener) {
        getModelGroup(id, ActionListener.wrap(group -> {
            SearchRequest models = new SearchRequest(MlIndices.MODEL).source(
                new SearchSourceBuilder().query(QueryBuilders.termQuery("model_group_id", id)).size(0)
            );
            ml.searchDocs(models, ActionListener.wrap(r -> {
                if (r.getHits().getTotalHits() != null && r.getHits().getTotalHits().value() > 0) {
                    throw new OpenSearchStatusException("Cannot delete the model group when it has associated model versions", RestStatus.CONFLICT);
                }
                DeleteRequest request = new DeleteRequest(MlIndices.MODEL_GROUP, id).setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
                MlIndices.system(ml.client(), l -> ml.client().delete(request, l), listener);
            }, listener::onFailure));
        }, listener::onFailure));
    }

    /** The model's group (the one named, else the one named as the model, made if new) and its next version there. */
    void groupAndVersion(Map<String, Object> body, ActionListener<Map.Entry<String, String>> listener) {
        String name = (String) body.get("name");
        Object groupId = body.get("model_group_id");
        ActionListener<String> withGroup = ActionListener.wrap(group -> {
            nextVersion(group, ActionListener.wrap(version -> listener.onResponse(Map.entry(group, version)), listener::onFailure));
        }, listener::onFailure);
        if (groupId != null) {
            withGroup.onResponse(String.valueOf(groupId));
        } else {
            findGroupByName(name, ActionListener.wrap(existing -> {
                if (existing != null) {
                    withGroup.onResponse(existing.getKey());
                } else {
                    createGroup(name, body, withGroup);
                }
            }, withGroup::onFailure));
        }
    }

    /** Takes the group's next version number, as {@code MLModelGroupManager} does. */
    private void nextVersion(String groupId, ActionListener<String> listener) {
        nextVersion(groupId, 10, listener);
    }

    /** Bumps {@code latest_version} only if the group is unchanged since read, so concurrent registers get distinct versions. */
    private void nextVersion(String groupId, int attempts, ActionListener<String> listener) {
        String missing = "Failed to find model group with the provided model group id: " + groupId;
        ml.getDoc(MlIndices.MODEL_GROUP, groupId, ActionListener.wrap(g -> {
            if (g.isExists() == false) {
                throw new OpenSearchStatusException(missing, RestStatus.NOT_FOUND);
            }
            MlResourceAccess.current(ml).check(g.getSourceAsMap());
            int version = ((Number) g.getSourceAsMap().getOrDefault("latest_version", 0)).intValue() + 1;
            UpdateRequest request = new UpdateRequest(MlIndices.MODEL_GROUP, groupId).doc(
                Map.of("latest_version", version, "last_updated_time", now())
            ).setIfSeqNo(g.getSeqNo()).setIfPrimaryTerm(g.getPrimaryTerm()).setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
            MlIndices.system(ml.client(), l -> ml.client().update(request, l), ActionListener.<UpdateResponse>wrap(
                r -> listener.onResponse(Integer.toString(version)),
                e -> {
                    if (org.opensearch.ExceptionsHelper.unwrapCause(e) instanceof org.opensearch.index.engine.VersionConflictEngineException && attempts > 1) {
                        nextVersion(groupId, attempts - 1, listener);
                    } else {
                        listener.onFailure(e);
                    }
                }
            ));
        }, e -> listener.onFailure(missingIndex(e, missing))));
    }
}
