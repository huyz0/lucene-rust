/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

import org.opensearch.OpenSearchStatusException;
import org.opensearch.action.admin.indices.mapping.get.GetMappingsRequest;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.action.support.ActionFilters;
import org.opensearch.common.inject.Inject;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.rest.RestStatus;
import org.opensearch.index.query.QueryBuilders;
import org.opensearch.plugins.ActionPlugin.ActionHandler;
import org.opensearch.rest.RestHandler;
import org.opensearch.rest.RestHandler.Route;
import org.opensearch.search.builder.SearchSourceBuilder;
import org.opensearch.transport.TransportService;

import org.lucenerust.opensearch.ml.MlActions.Request;
import org.lucenerust.opensearch.ml.MlActions.Response;
import org.lucenerust.opensearch.ml.MlRestHandlers.Handler;

import static org.opensearch.rest.RestRequest.Method.*;

/** Index insights are read only after a mapping lookup and search in the caller's context. */
public abstract class MlInsights extends MlActions.Base {
    static final String CONFIG = ".plugins-ml-index-insight-config";
    static final String STORAGE = ".plugins-ml-index-insight-storage";
    private static final String DEFAULT_ID = "03000200-0400-0500-0006-000700080009";
    private static final String CONFIG_PATH = MlRestHandlers.BASE + "/index_insight_config";
    private static final String INSIGHT_PATH = MlRestHandlers.BASE + "/insights/{index_name}/{insight_type}";
    private static final MlActions.Type FETCH = new MlActions.Type(MlActions.ML + "index_insight/get");
    private static final MlActions.Type READ = new MlActions.Type(MlActions.ML + "index_insight_config/get");
    private static final MlActions.Type WRITE = new MlActions.Type(MlActions.ML + "index_insight_container/create");
    private static final List<String> TASKS = List.of("STATISTICAL_DATA", "FIELD_DESCRIPTION", "LOG_RELATED_INDEX_CHECK");

    static List<RestHandler> routes() {
        return List.of(
            new Handler("ml_get_index_insight_action", FETCH, Set.of("index_name", "insight_type"), List.of(new Route(GET, INSIGHT_PATH))),
            new Handler("ml_get_index_insight_config_action", READ, Set.of(), List.of(new Route(GET, CONFIG_PATH))),
            new Handler("ml_put_index_insight_config_action", WRITE, Set.of(), List.of(new Route(PUT, CONFIG_PATH)))
        );
    }

    static List<ActionHandler<?, ?>> handlers() {
        return List.of(new ActionHandler<>(READ, Read.class), new ActionHandler<>(WRITE, Write.class), new ActionHandler<>(FETCH, Fetch.class));
    }

    private final MlActions.Type action;

    private MlInsights(MlActions.Type action, TransportService t, ActionFilters f) {
        super(action, t, f);
        this.action = action;
    }

    public static final class Read extends MlInsights {
        @Inject
        public Read(TransportService t, ActionFilters f) { super(READ, t, f); }
    }

    public static final class Write extends MlInsights {
        @Inject
        public Write(TransportService t, ActionFilters f) { super(WRITE, t, f); }
    }

    public static final class Fetch extends MlInsights {
        @Inject
        public Fetch(TransportService t, ActionFilters f) { super(FETCH, t, f); }
    }

    static void tool(MlCommons ml, Map<String, String> params, List<String> chain, ActionListener<MlAgentRunner.Answer> listener) {
        var input = new HashMap<>(params);
        if (params.get("input") != null && MlAgentRunner.json(MlAgentRunner.expand(params.get("input"), params)) instanceof Map<?, ?> map) {
            map.forEach((k, v) -> input.put(k.toString(), MlAgentRunner.text(v)));
        }
        String type = type(input.get("taskType"));
        String index = input.get("indexName");
        if (index == null || index.isBlank()) throw new IllegalArgumentException("Index name can't be null or empty");
        var request = new Request(Map.of("index_name", index, "insight_type", type), new byte[0]);
        request.insightChain = chain;
        ml.client().execute(FETCH, request, ActionListener.wrap(response -> {
            try (var builder = org.opensearch.common.xcontent.json.JsonXContent.contentBuilder()) {
                builder.prettyPrint().value(MlCommons.parse(response.json).get("index_insight"));
                listener.onResponse(MlAgentRunner.Answer.of(builder.toString()));
            }
        }, listener::onFailure));
    }

    private static String type(String value) {
        if (value == null) throw new IllegalArgumentException("ML index insight type can't be null");
        String type = value.toUpperCase(Locale.ROOT);
        if (!TASKS.contains(type) && !"ALL".equals(type)) throw new IllegalArgumentException("Wrong index insight type");
        return type;
    }

    @Override
    void run(MlCommons ml, Request r, ActionListener<Response> listener) {
        ml.agents().framework();
        String type = action == FETCH ? type(r.param("insight_type")) : null;
        if (!ml.setting(MlSettings.ML_COMMONS_INDEX_INSIGHT_FEATURE_ENABLED)) {
            throw new RuntimeException("Index insight feature is not enabled yet. To enable, please update the setting "
                + MlSettings.ML_COMMONS_INDEX_INSIGHT_FEATURE_ENABLED.getKey());
        }
        if (action == WRITE) {
            var caller = MlResourceAccess.caller(ml.client());
            if (caller != null && !caller.getRoles().contains("all_access")) {
                throw new RuntimeException("You don't have permission to put index insight config. Please contact admin user.");
            }
            Object value = r.json().get("is_enable");
            if (!(value instanceof Boolean enabled)) throw new IllegalArgumentException("is_enable is required");
            var ack = Response.of(Map.of("acknowledged", true));
            ml.indexDoc(CONFIG, DEFAULT_ID, Map.of("is_enable", enabled), ActionListener.wrap(result -> {
                if (enabled) ml.indices().ensure(STORAGE, ActionListener.wrap(v -> listener.onResponse(ack), listener::onFailure));
                else listener.onResponse(ack);
            }, listener::onFailure));
        } else if (action == READ) {
            ml.getDoc(CONFIG, DEFAULT_ID, ActionListener.wrap(doc -> {
                if (!doc.isExists()) throw new RuntimeException("Failed to get index insight config");
                listener.onResponse(Response.of(Map.of("is_enable", doc.getSourceAsMap().get("is_enable"))));
            }, e -> listener.onFailure(new OpenSearchStatusException("Failed to get data object from index " + CONFIG,
                RestStatus.INTERNAL_SERVER_ERROR, e))));
        } else {
            var work = new Work(ml, r.param("index_name"), r.insightChain);
            work.start(type, ActionListener.wrap(result -> listener.onResponse(Response.of(Map.of("index_insight", result))), listener::onFailure));
        }
    }

    private static final class Work {
        private final MlCommons ml;
        private final String index;
        private final MlInsightData data;
        private final Map<String, String> fields = new HashMap<>();

        Work(MlCommons ml, String index, List<String> chain) {
            this.ml = ml;
            this.index = index;
            this.data = new MlInsightData(index, ml, chain);
        }

        void start(String type, ActionListener<Map<String, Object>> listener) {
            ml.client().admin().indices().getMappings(new GetMappingsRequest().indices(index), ActionListener.wrap(result -> {
                if (result.getMappings().isEmpty()) throw new IllegalArgumentException("No matching indices found for: " + index);
                for (var mapping : result.getMappings().values()) {
                    Object properties = mapping.getSourceAsMap().get("properties");
                    if (properties instanceof Map<?, ?> p) {
                        @SuppressWarnings("unchecked")
                        var source = (Map<String, Object>) p;
                        MlInsightData.extractFieldNamesTypes(source, fields, "", false);
                    }
                }
                ml.client().search(new SearchRequest(index).source(new SearchSourceBuilder().size(1)), ActionListener.wrap(hit -> {
                    ml.getDoc(CONFIG, DEFAULT_ID, ActionListener.wrap(config -> {
                        if (!config.isExists() || !Boolean.TRUE.equals(config.getSourceAsMap().get("is_enable"))) {
                            throw new RuntimeException("You are not enabled to use index insight yet, please firstly enable it.");
                        }
                        if (type.equals("ALL")) all(0, "", 0, listener);
                        else execute(type, listener);
                    }, listener::onFailure));
                }, listener::onFailure));
            }, listener::onFailure));
        }

        private void all(int pos, String text, long time, ActionListener<Map<String, Object>> listener) {
            if (pos == TASKS.size()) {
                if (text.isEmpty()) listener.onFailure(new RuntimeException("All index insight tasks failed"));
                else listener.onResponse(doc("ALL", "COMPLETED", text, time));
                return;
            }
            String type = TASKS.get(pos);
            execute(type, ActionListener.wrap(row -> {
                String next = text + (text.isEmpty() ? "" : "\n\n") + type + ":\n" + row.get("content");
                all(pos + 1, next, ((Number) row.get("last_updated_time")).longValue(), listener);
            }, e -> all(pos + 1, text, time, listener)));
        }

        private Map<String, Object> doc(String type, String status, String content, long updated) {
            Map<String, Object> row = new LinkedHashMap<>();
            row.put("index_name", index);
            if (content != null) row.put("content", content);
            row.put("status", status);
            row.put("task_type", type);
            row.put("last_updated_time", updated);
            return row;
        }

        private static long age(Map<String, Object> row) {
            return System.currentTimeMillis() - ((Number) row.get("last_updated_time")).longValue();
        }

        private void execute(String type, ActionListener<Map<String, Object>> listener) {
            String id;
            try {
                id = HexFormat.of().formatHex(java.security.MessageDigest.getInstance("SHA-256")
                    .digest((index + "_" + type).getBytes(StandardCharsets.UTF_8)));
            } catch (java.security.NoSuchAlgorithmException e) {
                throw new IllegalStateException(e);
            }
            ml.getDoc(STORAGE, id, ActionListener.wrap(hit -> {
                if (!hit.isExists()) {
                    pattern(type, id, listener);
                    return;
                }
                var row = hit.getSourceAsMap();
                if ("GENERATING".equals(row.get("status")) && age(row) <= 180_000) {
                    throw new OpenSearchStatusException("Index insight is being generated, please wait...", RestStatus.TOO_MANY_REQUESTS);
                }
                if ("COMPLETED".equals(row.get("status")) && age(row) <= 86_400_000) listener.onResponse(row);
                else generate(type, id, listener);
            }, listener::onFailure));
        }

        private void pattern(String type, String id, ActionListener<Map<String, Object>> listener) {
            var query = QueryBuilders.boolQuery().filter(QueryBuilders.regexpQuery("index_name", ".*[*?,].*"))
                .filter(QueryBuilders.termQuery("task_type", type));
            ml.searchDocs(new SearchRequest(STORAGE).source(new SearchSourceBuilder().query(query).size(100)), ActionListener.wrap(response -> {
                for (var hit : response.getHits().getHits()) {
                    var row = hit.getSourceAsMap();
                    if (!org.opensearch.common.regex.Regex.simpleMatch((String) row.get("index_name"), index)) continue;
                    if ("STATISTICAL_DATA".equals(type)) {
                        data.statistics(fields, ActionListener.wrap(text -> listener.onResponse(
                            doc(type, "COMPLETED", text, System.currentTimeMillis())), listener::onFailure));
                        return;
                    }
                    if (!"COMPLETED".equals(row.get("status")) || age(row) > 86_400_000) break;
                    String content = (String) row.get("content");
                    if ("FIELD_DESCRIPTION".equals(type) && MlAgentRunner.json(content) instanceof Map<?, ?> descriptions) {
                        var copy = new LinkedHashMap<>(descriptions);
                        copy.keySet().retainAll(fields.keySet());
                        content = MlAgentRunner.gson(copy);
                    }
                    listener.onResponse(doc(type, "COMPLETED", content, ((Number) row.get("last_updated_time")).longValue()));
                    return;
                }
                generate(type, id, listener);
            }, listener::onFailure));
        }

        private void generate(String type, String id, ActionListener<Map<String, Object>> listener) {
            ActionListener<String> save = ActionListener.wrap(content -> {
                var row = doc(type, "COMPLETED", content, System.currentTimeMillis());
                ml.indexDoc(STORAGE, id, row, ActionListener.wrap(ignored -> listener.onResponse(row), listener::onFailure));
            }, error -> ml.indexDoc(STORAGE, id, doc(type, "FAILED", null, System.currentTimeMillis()),
                ActionListener.wrap(ignored -> listener.onFailure(error), listener::onFailure)));
            ml.indexDoc(STORAGE, id, doc(type, "GENERATING", null, System.currentTimeMillis()), ActionListener.wrap(ignored -> {
                switch (type) {
                    case "STATISTICAL_DATA" -> data.statistics(fields, save);
                    case "FIELD_DESCRIPTION" -> execute("STATISTICAL_DATA", ActionListener.wrap(
                        row -> data.describe((String) row.get("content"), save),
                        e -> save.onFailure(new Exception("Failed to run prerequisite: STATISTICAL_DATA", e))));
                    case "LOG_RELATED_INDEX_CHECK" -> data.logCheck(save);
                    default -> throw new IllegalArgumentException("Unsupported task type: " + type);
                }
            }, save::onFailure));
        }
    }
}
