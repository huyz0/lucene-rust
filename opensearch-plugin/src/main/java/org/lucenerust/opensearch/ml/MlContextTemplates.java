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
import org.opensearch.action.delete.DeleteRequest;
import org.opensearch.action.delete.DeleteResponse;
import org.opensearch.action.index.IndexRequest;
import org.opensearch.action.index.IndexResponse;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.action.support.ActionFilters;
import org.opensearch.action.support.WriteRequest;
import org.opensearch.common.inject.Inject;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.rest.RestStatus;
import org.opensearch.core.xcontent.ToXContent;
import org.opensearch.index.IndexNotFoundException;
import org.opensearch.index.engine.VersionConflictEngineException;
import org.opensearch.plugins.ActionPlugin.ActionHandler;
import org.opensearch.rest.RestHandler;
import org.opensearch.rest.RestHandler.Route;
import org.opensearch.search.builder.SearchSourceBuilder;
import org.opensearch.transport.TransportService;

import org.lucenerust.opensearch.ml.MlActions.Request;
import org.lucenerust.opensearch.ml.MlActions.Response;
import org.lucenerust.opensearch.ml.MlRestHandlers.Handler;

import static org.opensearch.rest.RestRequest.Method.*;

/** Named context manager configurations, stored in the stock index for rolling replacement. */
public abstract class MlContextTemplates extends MlActions.Base {
    static final String INDEX = ".plugins-ml-context-management-templates";
    private static final String PATH = MlRestHandlers.BASE + "/context_management";
    private static final String ONE = PATH + "/{template_name}";
    private static final String PREFIX = MlActions.ML + "context_management/";
    private static final MlActions.Type CREATE_ACTION = new MlActions.Type(PREFIX + "create");
    private static final MlActions.Type GET_ACTION = new MlActions.Type(PREFIX + "get");
    private static final MlActions.Type LISTALL_ACTION = new MlActions.Type(PREFIX + "list");
    private static final MlActions.Type UPDATE_ACTION = new MlActions.Type(PREFIX + "update");
    private static final MlActions.Type DELETE_ACTION = new MlActions.Type(PREFIX + "delete");

    static List<RestHandler> routes() {
        return List.of(
            new Handler("ml_create_context_management_template_action", CREATE_ACTION, Set.of("template_name"), List.of(new Route(POST, ONE))),
            new Handler("ml_list_context_management_templates_action", LISTALL_ACTION, Set.of("from", "size"), List.of(new Route(GET, PATH))),
            new Handler("ml_get_context_management_template_action", GET_ACTION, Set.of("template_name"), List.of(new Route(GET, ONE))),
            new Handler("ml_update_context_management_template_action", UPDATE_ACTION, Set.of("template_name"), List.of(new Route(PUT, ONE))),
            new Handler("ml_delete_context_management_template_action", DELETE_ACTION, Set.of("template_name"), List.of(new Route(DELETE, ONE)))
        );
    }

    static List<ActionHandler<?, ?>> handlers() {
        return List.of(
            new ActionHandler<>(CREATE_ACTION, Create.class),
            new ActionHandler<>(GET_ACTION, Get.class),
            new ActionHandler<>(LISTALL_ACTION, ListAll.class),
            new ActionHandler<>(UPDATE_ACTION, Update.class),
            new ActionHandler<>(DELETE_ACTION, Delete.class)
        );
    }

    private final MlActions.Type action;

    private MlContextTemplates(MlActions.Type action, TransportService t, ActionFilters f) {
        super(action, t, f);
        this.action = action;
    }

    public static final class Create extends MlContextTemplates {
        @Inject
        public Create(TransportService t, ActionFilters f) {
            super(CREATE_ACTION, t, f);
        }
    }

    public static final class Get extends MlContextTemplates {
        @Inject
        public Get(TransportService t, ActionFilters f) {
            super(GET_ACTION, t, f);
        }
    }

    public static final class ListAll extends MlContextTemplates {
        @Inject
        public ListAll(TransportService t, ActionFilters f) {
            super(LISTALL_ACTION, t, f);
        }
    }

    public static final class Update extends MlContextTemplates {
        @Inject
        public Update(TransportService t, ActionFilters f) {
            super(UPDATE_ACTION, t, f);
        }
    }

    public static final class Delete extends MlContextTemplates {
        @Inject
        public Delete(TransportService t, ActionFilters f) {
            super(DELETE_ACTION, t, f);
        }
    }

    @Override
    void run(MlCommons ml, Request r, ActionListener<Response> l) {
        if (!ml.setting(MlSettings.ML_COMMONS_AGENT_FRAMEWORK_ENABLED)) throw new IllegalStateException("Agent framework is disabled");
        if (action == LISTALL_ACTION) {
            int from = Integer.parseInt(r.params.getOrDefault("from", "0"));
            int size = Integer.parseInt(r.params.getOrDefault("size", "10"));
            if (from < 0) throw new IllegalArgumentException("Parameter 'from' must be non-negative");
            if (size < 1 || size > 1000) throw new IllegalArgumentException("Parameter 'size' must be between 1 and 1000");
            ml.searchDocs(new SearchRequest(INDEX).source(new SearchSourceBuilder().from(from).size(size)), ActionListener.wrap(result -> {
                var templates = new ArrayList<Map<String, Object>>();
                for (var hit : result.getHits()) templates.add(hit.getSourceAsMap());
                l.onResponse(Response.of(Map.of("templates", templates, "total", templates.size())));
            }, l::onFailure));
            return;
        }
        String name = r.param("template_name");
        if (name == null || name.isBlank()) throw new IllegalArgumentException("Template name is required");
        if (action == DELETE_ACTION) {
            DeleteRequest delete = new DeleteRequest(INDEX, name).setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
            MlIndices.system(ml.client(), next -> ml.client().delete(delete, next), ActionListener.<DeleteResponse>wrap(result -> {
                if (result.getResult() == org.opensearch.action.DocWriteResponse.Result.NOT_FOUND) throw missing(name, true);
                l.onResponse(Response.of(Map.of("context_management_name", name, "status", "deleted")));
            }, e -> l.onFailure(e instanceof IndexNotFoundException ? missing(name, true) : e)));
            return;
        }
        if (action == GET_ACTION) {
            get(ml, name, ActionListener.wrap(doc -> l.onResponse(Response.of(doc)), l::onFailure));
            return;
        }
        var fields = parse(name, r.json(), action == CREATE_ACTION);
        if (action == UPDATE_ACTION) {
            ml.updateDoc(INDEX, name, fields, ActionListener.wrap(result -> l.onResponse(Response.of((ToXContent) result)),
                e -> l.onFailure(e instanceof IndexNotFoundException || e instanceof org.opensearch.index.engine.DocumentMissingException
                    ? missing(name, false) : e)));
            return;
        }
        fields.putIfAbsent("created_time", fields.get("last_modified"));
        var user = MlResourceAccess.caller(ml.client());
        if (user != null) fields.putIfAbsent("created_by", user.getName());
        var request = new IndexRequest(INDEX).id(name).opType(DocWriteRequest.OpType.CREATE).source(fields)
            .setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
        ml.indices().ensure(INDEX, ActionListener.wrap(v -> MlIndices.system(ml.client(), next -> ml.client().index(request, next),
            ActionListener.<IndexResponse>wrap(result -> l.onResponse(Response.of(Map.of("context_management_name", name, "status", "created"))),
                e -> l.onFailure(e instanceof VersionConflictEngineException
                    ? new IllegalArgumentException("A context management with name '" + name + "' already exists") : e))), l::onFailure));
    }

    private static OpenSearchStatusException missing(String name, boolean delete) {
        return new OpenSearchStatusException((delete ? "Context management template not found: " : "Context management not found: ") + name,
            RestStatus.NOT_FOUND);
    }

    static void get(MlCommons ml, String name, ActionListener<Map<String, Object>> l) {
        ml.getDoc(INDEX, name, ActionListener.wrap(doc -> {
            if (!doc.isExists()) throw missing(name, false);
            l.onResponse(doc.getSourceAsMap());
        }, e -> l.onFailure(e instanceof IndexNotFoundException ? missing(name, false) : e)));
    }

    private static Map<String, Object> parse(String name, Map<String, Object> input, boolean create) {
        if (create && (!(input.get("hooks") instanceof Map<?, ?> hooks) || hooks.isEmpty())) {
            throw org.opensearch.action.ValidateActions.addValidationError("Template must define at least one hook", null);
        }
        if (!name.matches("[a-z0-9_-]{1,49}")) {
            throw new IllegalArgumentException("Invalid context management name: must contain only lowercase letters, numbers, hyphens, "
                + "and underscores, and must be between 1 and 49 characters");
        }
        Map<String, Object> doc = new LinkedHashMap<>();
        doc.put("name", name);
        for (String field : List.of("created_time", "created_by", "description")) {
            if (input.get(field) != null) doc.put(field, input.get(field));
        }
        doc.put("last_modified", MlCommons.now());
        if (input.containsKey("hooks")) doc.put("hooks", hooks(input.get("hooks")));
        return doc;
    }

    static Map<String, Object> hooks(Object value) {
        if (!(value instanceof Map<?, ?> map) || map.isEmpty()) throw invalid();
        Map<String, Object> hooks = new LinkedHashMap<>();
        map.forEach((name, entries) -> {
            if (!(entries instanceof List<?> list)) throw invalid();
            List<Object> configs = new ArrayList<>();
            for (Object entry : list) {
                if (!(entry instanceof Map<?, ?> config) || !(config.get("type") instanceof String type) || type.isBlank()) throw invalid();
                Map<String, Object> manager = new LinkedHashMap<>();
                manager.put("type", type);
                for (String key : List.of("activation", "config")) {
                    if (config.get(key) instanceof Map<?, ?> m && !m.isEmpty()) manager.put(key, m);
                    else if (config.get(key) != null && !(config.get(key) instanceof Map)) throw invalid();
                }
                configs.add(manager);
            }
            hooks.put(name.toString(), configs);
        });
        return hooks;
    }

    private static IllegalArgumentException invalid() {
        return new IllegalArgumentException("Invalid context management configuration");
    }
}
