/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

import org.opensearch.OpenSearchStatusException;
import org.opensearch.action.DocWriteRequest;
import org.opensearch.action.admin.cluster.storedscripts.GetStoredScriptRequest;
import org.opensearch.action.admin.indices.get.GetIndexRequest;
import org.opensearch.action.delete.DeleteRequest;
import org.opensearch.action.delete.DeleteResponse;
import org.opensearch.action.get.GetResponse;
import org.opensearch.action.index.IndexRequest;
import org.opensearch.action.index.IndexResponse;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.action.support.ActionFilters;
import org.opensearch.action.support.IndicesOptions;
import org.opensearch.action.support.WriteRequest;
import org.opensearch.action.update.UpdateRequest;
import org.opensearch.action.update.UpdateResponse;
import org.opensearch.common.inject.Inject;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.rest.RestStatus;
import org.opensearch.core.xcontent.NamedXContentRegistry;
import org.opensearch.core.xcontent.ToXContent;
import org.opensearch.index.IndexNotFoundException;
import org.opensearch.index.engine.VersionConflictEngineException;
import org.opensearch.plugins.ActionPlugin.ActionHandler;
import org.opensearch.rest.RestHandler;
import org.opensearch.rest.RestHandler.Route;
import org.opensearch.script.ScriptService;
import org.opensearch.search.builder.SearchSourceBuilder;
import org.opensearch.transport.TransportService;

import org.lucenerust.opensearch.ml.MlActions.Request;
import org.lucenerust.opensearch.ml.MlActions.Response;
import org.lucenerust.opensearch.ml.MlRestHandlers.Handler;

import static org.opensearch.rest.RestRequest.Method.*;

/** Schemas for existing stored Mustache searches. Script and index reads run as the original caller. */
public abstract class MlSearchTemplates extends MlActions.Base {
    static final String INDEX = ".plugins-ml-agentic-search-templates";
    private static final String PATH = MlRestHandlers.BASE + "/agentic_search_templates";
    private static final String ONE = PATH + "/{template_id}";
    private static final String PREFIX = MlActions.ML + "agentic_search_templates/";
    private static final MlActions.Type REGISTER_ACTION = new MlActions.Type(PREFIX + "register");
    private static final MlActions.Type GET_ACTION = new MlActions.Type(PREFIX + "get");
    private static final MlActions.Type LISTALL_ACTION = new MlActions.Type(PREFIX + "list");
    private static final MlActions.Type UPDATE_ACTION = new MlActions.Type(PREFIX + "update");
    private static final MlActions.Type DELETE_ACTION = new MlActions.Type(PREFIX + "delete");

    static List<RestHandler> routes() {
        return List.of(
            new Handler("ml_register_agentic_search_template_action", REGISTER_ACTION, Set.of(), List.of(new Route(POST, PATH))),
            new Handler("ml_list_agentic_search_templates_action", LISTALL_ACTION, Set.of("from", "size"), List.of(new Route(GET, PATH))),
            new Handler("ml_get_agentic_search_template_action", GET_ACTION, Set.of("template_id"), List.of(new Route(GET, ONE))),
            new Handler("ml_update_agentic_search_template_action", UPDATE_ACTION, Set.of("template_id"), List.of(new Route(PUT, ONE))),
            new Handler("ml_delete_agentic_search_template_action", DELETE_ACTION, Set.of("template_id"), List.of(new Route(DELETE, ONE)))
        );
    }

    static List<ActionHandler<?, ?>> handlers() {
        return List.of(
            new ActionHandler<>(REGISTER_ACTION, Register.class),
            new ActionHandler<>(GET_ACTION, Get.class),
            new ActionHandler<>(LISTALL_ACTION, ListAll.class),
            new ActionHandler<>(UPDATE_ACTION, Update.class),
            new ActionHandler<>(DELETE_ACTION, Delete.class)
        );
    }

    private final MlActions.Type action;
    private final MlTemplateSchema schema;

    private MlSearchTemplates(MlActions.Type action, TransportService t, ActionFilters f, MlTemplateSchema schema) {
        super(action, t, f);
        this.action = action;
        this.schema = schema;
    }

    public static final class Register extends MlSearchTemplates {
        @Inject
        public Register(TransportService t, ActionFilters f, NamedXContentRegistry x, ScriptService scripts) {
            super(REGISTER_ACTION, t, f, new MlTemplateSchema(x, scripts));
        }
    }

    public static final class Get extends MlSearchTemplates {
        @Inject
        public Get(TransportService t, ActionFilters f) {
            super(GET_ACTION, t, f, null);
        }
    }

    public static final class ListAll extends MlSearchTemplates {
        @Inject
        public ListAll(TransportService t, ActionFilters f) {
            super(LISTALL_ACTION, t, f, null);
        }
    }

    public static final class Update extends MlSearchTemplates {
        @Inject
        public Update(TransportService t, ActionFilters f, NamedXContentRegistry x, ScriptService scripts) {
            super(UPDATE_ACTION, t, f, new MlTemplateSchema(x, scripts));
        }
    }

    public static final class Delete extends MlSearchTemplates {
        @Inject
        public Delete(TransportService t, ActionFilters f) {
            super(DELETE_ACTION, t, f, null);
        }
    }

    @Override
    void run(MlCommons ml, Request r, ActionListener<Response> l) {
        if (!ml.setting(MlSettings.ML_COMMONS_AGENT_FRAMEWORK_ENABLED)) throw new IllegalStateException("Agent framework is disabled");
        if (!ml.setting(MlSettings.ML_COMMONS_AGENTIC_SEARCH_TEMPLATE_ENABLED)) {
            throw new IllegalStateException(MlSettings.ML_COMMONS_AGENTIC_SEARCH_TEMPLATE_DISABLED_MESSAGE);
        }
        if (action == REGISTER_ACTION) {
            if (r.body.length == 0) throw new IllegalArgumentException("Request body is required");
            register(ml, r.json(), l);
            return;
        }
        if (action == LISTALL_ACTION) {
            int from = Integer.parseInt(r.params.getOrDefault("from", "0"));
            int size = Integer.parseInt(r.params.getOrDefault("size", "10"));
            if (from < 0) throw new IllegalArgumentException("Parameter 'from' must be non-negative");
            if (size < 1 || size > 1000) throw new IllegalArgumentException("Parameter 'size' must be between 1 and 1000");
            ml.searchDocs(new SearchRequest(INDEX).source(new SearchSourceBuilder().from(from).size(size)), ActionListener.wrap(result -> {
                var templates = new ArrayList<Map<String, Object>>();
                var hits = result.getHits();
                for (var hit : hits) templates.add(hit.getSourceAsMap());
                long total = hits.getTotalHits() == null ? templates.size() : hits.getTotalHits().value();
                l.onResponse(Response.of(Map.of("templates", templates, "total", total)));
            }, l::onFailure));
            return;
        }
        String id = r.param("template_id");
        if (id == null || id.isBlank()) throw new IllegalArgumentException("Template id is required");
        if (action == DELETE_ACTION) {
            DeleteRequest delete = new DeleteRequest(INDEX, id).setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
            MlIndices.system(ml.client(), next -> ml.client().delete(delete, next), ActionListener.<DeleteResponse>wrap(result -> {
                if (result.getResult() == org.opensearch.action.DocWriteResponse.Result.NOT_FOUND) throw missing(id);
                l.onResponse(Response.of(Map.of("template_id", id, "status", "deleted")));
            }, e -> failure(id, e, l)));
            return;
        }
        if (action == UPDATE_ACTION && r.body.length == 0) throw new IllegalArgumentException("Update body is required");
        ml.getDoc(INDEX, id, ActionListener.wrap(doc -> {
            if (!doc.isExists()) throw missing(id);
            if (action == GET_ACTION) l.onResponse(Response.of(doc.getSourceAsMap()));
            else update(ml, doc, r.json(), l);
        }, e -> failure(id, e, l)));
    }

    private static OpenSearchStatusException missing(String id) {
        return new OpenSearchStatusException("Agentic search template not found: " + id, RestStatus.NOT_FOUND);
    }

    private static void failure(String id, Exception e, ActionListener<Response> l) {
        l.onFailure(e instanceof IndexNotFoundException || e instanceof org.opensearch.index.engine.DocumentMissingException ? missing(id) : e);
    }

    private static void script(MlCommons ml, String id, ActionListener<String> l) {
        ml.client().admin().cluster().getStoredScript(new GetStoredScriptRequest(id), ActionListener.wrap(result -> {
            if (result.getSource() == null || result.getSource().getSource() == null) {
                throw new OpenSearchStatusException("No stored search template found at _scripts/" + id, RestStatus.BAD_REQUEST);
            }
            l.onResponse(result.getSource().getSource());
        }, l::onFailure));
    }

    @SuppressWarnings("unchecked")
    private void register(MlCommons ml, Map<String, Object> input, ActionListener<Response> l) {
        if (!(input.get("template_id") instanceof String id) || id.isBlank()) throw new IllegalArgumentException("'template_id' is required");
        if (!(input.get("index") instanceof String index) || index.isBlank()) throw new IllegalArgumentException("'index' is required");
        var provided = (Map<String, Object>) input.get("param_schema");
        if (provided != null && provided.isEmpty()) throw new IllegalArgumentException("'param_schema' cannot be empty");
        var user = MlResourceAccess.caller(ml.client());
        script(ml, id, ActionListener.wrap(body -> {
            var request = new GetIndexRequest().indices(index).indicesOptions(IndicesOptions.strictExpand()).local(false);
            ml.client().admin().indices().getIndex(request, ActionListener.wrap(response -> {
                Map<String, Object> params;
                Object description = input.get("description");
                if (provided != null) {
                    MlTemplateSchema.validateParamSchema(provided);
                    schema.rejectUnknownParams(provided, body);
                    params = provided;
                } else {
                    params = schema.deriveSchema(body, MlTemplateSchema.extractFieldNames(response));
                    String derived = schema.enrichStructurally(body, params);
                    if (description == null) description = derived;
                }
                schema.preflightValidate(body, params);
                long now = MlCommons.now();
                Map<String, Object> doc = new LinkedHashMap<>();
                doc.put("template_id", id);
                doc.put("index_binding", index);
                if (description != null) doc.put("description", description);
                doc.put("param_schema", params);
                doc.put("created_time", now);
                doc.put("last_updated_time", now);
                if (user != null) doc.put("created_by", user.getName());
                store(ml, id, doc, l);
            }, e -> l.onFailure(e instanceof IndexNotFoundException
                ? new OpenSearchStatusException("Index does not exist: " + index, RestStatus.BAD_REQUEST) : e)));
        }, l::onFailure));
    }

    private static void store(MlCommons ml, String id, Map<String, Object> doc, ActionListener<Response> l) {
        var request = new IndexRequest(INDEX).id(id).opType(DocWriteRequest.OpType.CREATE).source(doc)
            .setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
        ml.indices().ensure(INDEX, ActionListener.wrap(v -> MlIndices.system(ml.client(), next -> ml.client().index(request, next),
            ActionListener.<IndexResponse>wrap(result -> l.onResponse(Response.of(Map.of("template_id", id, "status", "created"))),
                e -> l.onFailure(e instanceof VersionConflictEngineException
                    ? new OpenSearchStatusException("Agentic search template already exists: " + id, RestStatus.CONFLICT) : e))), l::onFailure));
    }

    @SuppressWarnings("unchecked")
    private void update(MlCommons ml, GetResponse doc, Map<String, Object> input, ActionListener<Response> l) {
        String id = doc.getId();
        Map<String, Object> fields = new LinkedHashMap<>();
        fields.put("template_id", id);
        if (input.get("description") != null) fields.put("description", input.get("description"));
        if (!(input.get("param_schema") instanceof Map<?, ?> patch)) {
            write(ml, doc, fields, l);
            return;
        }
        var merged = MlTemplateSchema.mergeParamSchema((Map<String, Object>) doc.getSourceAsMap().get("param_schema"),
            (Map<String, Object>) patch);
        script(ml, id, ActionListener.wrap(body -> {
            MlTemplateSchema.validateParamSchema(merged);
            schema.preflightValidate(body, merged);
            fields.put("param_schema", patch);
            write(ml, doc, fields, l);
        }, l::onFailure));
    }

    private static void write(MlCommons ml, GetResponse doc, Map<String, Object> fields, ActionListener<Response> l) {
        fields.put("last_updated_time", MlCommons.now());
        var request = new UpdateRequest(INDEX, doc.getId()).doc(fields).setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
        if (fields.containsKey("param_schema")) request.setIfSeqNo(doc.getSeqNo()).setIfPrimaryTerm(doc.getPrimaryTerm());
        MlIndices.system(ml.client(), next -> ml.client().update(request, next), ActionListener.<UpdateResponse>wrap(
            result -> l.onResponse(Response.of((ToXContent) result)), e -> failure(doc.getId(), e, l)));
    }
}
