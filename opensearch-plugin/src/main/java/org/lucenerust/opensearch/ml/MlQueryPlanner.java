/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import org.opensearch.action.admin.cluster.storedscripts.GetStoredScriptRequest;
import org.opensearch.action.admin.indices.get.GetIndexRequest;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.action.support.IndicesOptions;
import org.opensearch.core.action.ActionListener;
import org.opensearch.index.IndexNotFoundException;
import org.opensearch.search.builder.SearchSourceBuilder;

import java.io.IOException;
import java.time.Instant;
import java.time.temporal.ChronoUnit;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import static org.lucenerust.opensearch.ml.MlAgentRunner.*;
import static org.lucenerust.opensearch.ml.QueryPlanningPromptTemplate.*;

/** The stock QueryPlanningTool's optional template selection and mapping-grounded prediction. */
final class MlQueryPlanner {
    private final MlCommons ml;
    private final MlAgentRunner runner;

    MlQueryPlanner(MlCommons ml, MlAgentRunner runner) {
        this.ml = ml;
        this.runner = runner;
    }

    void run(Map<String, String> params, ActionListener<Answer> listener) {
        String model = params.getOrDefault("model_id", params.get("agent_llm_model_id"));
        if (model == null || model.isBlank()) throw new IllegalArgumentException("Model ID can't be null or empty");
        String type = params.getOrDefault("generation_type", "");
        boolean select = "user_templates".equals(type);
        if (!select && !type.isEmpty() && !"llmGenerated".equals(type)) {
            throw new IllegalArgumentException(
                "Invalid generation type: " + type + ". The current supported types are llmGenerated and user_templates."
            );
        }
        String templates = params.get("search_templates");
        if (select) validateTemplates(templates);
        Map<String, String> p = new LinkedHashMap<>(params);
        if (params.get("input") != null && json(expand(params.get("input"), params)) instanceof Map<?, ?> input) {
            input.forEach((k, v) -> p.put(String.valueOf(k), text(v)));
        }
        p.put("model_id", model);
        p.keySet().removeAll(List.of("_chat_history", "_tools", "_interactions", "tool_configs"));
        if (!p.containsKey("index_name") || !p.containsKey("question")) {
            throw new IllegalArgumentException("Validation error: missing or empty required parameters \u2014 index_name, question.");
        }
        if (!select) {
            plan(p, DEFAULT_SEARCH_TEMPLATE, listener);
            return;
        }
        var selection = new LinkedHashMap<>(p);
        selection.put("system_prompt", p.getOrDefault("template_selection_system_prompt", DEFAULT_TEMPLATE_SELECTION_SYSTEM_PROMPT));
        selection.put("user_prompt", p.getOrDefault("template_selection_user_prompt", DEFAULT_TEMPLATE_SELECTION_USER_PROMPT));
        selection.put("search_templates", gson(templates));
        runner.model(selection, ActionListener.wrap(answer -> {
            String id = answer.text();
            if (missing(id)) {
                plan(p, DEFAULT_SEARCH_TEMPLATE, listener);
                return;
            }
            ml.client().admin().cluster().getStoredScript(new GetStoredScriptRequest(id), ActionListener.wrap(script -> {
                plan(p, script.getSource() == null ? DEFAULT_SEARCH_TEMPLATE : gson(script.getSource().getSource()), listener);
            }, listener::onFailure));
        }, listener::onFailure));
    }

    private static void validateTemplates(String templates) {
        if (templates == null) throw new IllegalArgumentException("search_templates field is required when generation_type is 'user_templates'");
        if (!(json(templates) instanceof List<?> list)) throw new IllegalArgumentException("search_templates must be an array");
        for (Object entry : list) {
            for (String key : List.of("template_id", "template_description")) {
                if (!(entry instanceof Map<?, ?> m) || m.get(key) == null || m.get(key).toString().isBlank()) {
                    throw new IllegalArgumentException("search_templates field entries must have a " + key);
                }
            }
        }
    }

    private void plan(Map<String, String> p, String template, ActionListener<Answer> listener) {
        p.put("template", template);
        String fallback = p.computeIfAbsent("fallback_query", k -> DEFAULT_QUERY);
        String quoted = gson(fallback);
        p.put("system_prompt", p.getOrDefault("query_planner_system_prompt", DEFAULT_QUERY_PLANNING_SYSTEM_PROMPT)
            .replace(FALLBACK_QUERY_PROMPT_PLACEHOLDER, quoted.substring(1, quoted.length() - 1)));
        p.put("user_prompt", p.getOrDefault("query_planner_user_prompt", DEFAULT_QUERY_PLANNING_USER_PROMPT));
        p.computeIfPresent("query_fields", (key, value) -> gson(value));
        p.put("current_time", gson(Instant.now().truncatedTo(ChronoUnit.SECONDS).toString()));
        String index = p.get("index_name");
        var request = new GetIndexRequest().indices(index).indicesOptions(IndicesOptions.strictExpand()).local(false);
        ml.client().admin().indices().getIndex(request, ActionListener.wrap(response -> {
            var mappings = response.mappings();
            if (mappings.isEmpty()) {
                throw new IllegalStateException("Failed to extract index mapping: no mappings found for " + index);
            }
            p.put("index_mapping", gson(mappings.values().iterator().next().source().toString()));
            sample(index, p, listener);
        }, e -> listener.onFailure(e instanceof IndexNotFoundException
            ? new IllegalArgumentException("Index does not exist or is not available", e)
            : new IllegalStateException("Failed to extract index mapping", e))));
    }

    private void sample(String index, Map<String, String> p, ActionListener<Answer> listener) {
        var source = new SearchSourceBuilder().size(1).trackTotalHits(false).fetchSource(true).sort("_doc");
        ml.client().search(new SearchRequest(index).source(source), ActionListener.wrap(response -> {
            var hits = response.getHits().getHits();
            Map<String, Object> doc = hits.length == 0 ? null : hits[0].getSourceAsMap();
            String sample = "null";
            if (doc != null && !doc.isEmpty()) {
                Map<String, String> values = new HashMap<>();
                doc.forEach((k, v) -> {
                    String s = String.valueOf(v);
                    values.put(k, s.codePointCount(0, s.length()) > 250 ? "[truncated]" + s.substring(0, s.offsetByCodePoints(0, 250)) : s);
                });
                sample = gson(gson(values));
            }
            p.put("sample_document", sample);
            runner.model(p, ActionListener.wrap(answer -> {
                String query = answer.text();
                if (missing(query)) {
                    listener.onResponse(Answer.of(expand(p.get("fallback_query"), p)));
                    return;
                }
                int start = query.indexOf('{');
                if (start >= 0) {
                    try (var parser = org.opensearch.common.xcontent.json.JsonXContent.jsonXContent.createParser(
                        org.opensearch.core.xcontent.NamedXContentRegistry.EMPTY,
                        org.opensearch.core.xcontent.DeprecationHandler.IGNORE_DEPRECATIONS, query.substring(start))) {
                        listener.onResponse(Answer.of(MlCommons.json(parser.mapOrdered())));
                        return;
                    } catch (IOException | org.opensearch.core.xcontent.XContentParseException invalid) {
                        // extract_json falls back to match_all for a non-JSON answer.
                    }
                }
                listener.onResponse(Answer.of(DEFAULT_QUERY));
            }, listener::onFailure));
        }, e -> listener.onFailure(new IOException("Failed to get sample document", e))));
    }

    private static boolean missing(String value) {
        return value == null || value.isBlank() || "null".equals(value);
    }
}
