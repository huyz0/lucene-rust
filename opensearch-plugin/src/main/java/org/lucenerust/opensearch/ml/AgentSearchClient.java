/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.regex.Pattern;
import org.opensearch.common.xcontent.json.JsonXContent;
import org.opensearch.core.xcontent.DeprecationHandler;
import org.opensearch.core.xcontent.NamedXContentRegistry;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import org.lucenerust.opensearch.neural.query.AgenticSearchQueryBuilder;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.core.action.ActionListener;

/** Execute agentic search through the same caller-checked actions as the ML REST endpoints. */
public final class AgentSearchClient {
    public record Result(String dslQuery, String agentStepsSummary, String memoryId, String selectedIndex) {}

    public void getAgentDetails(String id, ActionListener<Map<String, Object>> listener) {
        MlActions.call(MlCommons.get().client(), MlActions.GET_AGENT, Map.of("agent_id", id), null, listener);
    }

    public void executeAgent(
        SearchRequest request,
        AgenticSearchQueryBuilder query,
        String id,
        Map<String, Object> agent,
        String embedding,
        ActionListener<Result> listener
    ) {
        String type = String.valueOf(agent.get("type"));
        boolean flow = "flow".equalsIgnoreCase(type);
        if (!flow && !"conversational".equalsIgnoreCase(type)) {
            listener.onFailure(new IllegalArgumentException("Unsupported agent type: " + type));
            return;
        }
        if (flow && query.getMemoryId() != null) {
            throw new IllegalArgumentException("Flow agent does not support memory_id");
        }
        Map<String, String> params = new LinkedHashMap<>();
        params.put("question", query.getQueryText());
        params.put("verbose", "true");
        if (!flow) {
            var llm = map(agent.get("llm"));
            var defaults = map(llm.get("parameters"));
            if (!defaults.containsKey("system_prompt")) params.put("system_prompt", Prompts.SYSTEM);
            if (!defaults.containsKey("user_prompt")) params.put("user_prompt", Prompts.USER);
        }
        String style = String.valueOf(map(agent.get("parameters")).get("_llm_interface"));
        if (query.getMemoryId() != null) {
            params.put("memory_id", query.getMemoryId());
        }
        String[] indices = request.indices();
        if (indices != null && indices.length > 0) {
            if (flow && indices.length > 1) {
                throw new IllegalArgumentException("Flow agent does not support multiple indices");
            }
            params.put("index_name", flow ? indices[0] : Arrays.toString(indices));
        }
        if (query.getQueryFields() != null && !query.getQueryFields().isEmpty()) {
            params.put("query_fields", MlAgentRunner.gson(query.getQueryFields()));
        }
        if (embedding != null) {
            params.put("embedding_model_id", embedding);
        }
        MlActions.call(MlCommons.get().client(), MlActions.EXECUTE_AGENT, Map.of("agent_id", id), Map.of("parameters", params),
            ActionListener.wrap(response -> listener.onResponse(result(response, flow, style)), listener::onFailure));
    }

    private static final class Prompts {
        static final Map<String, Object> VALUES = load();
        static final String SYSTEM = (String) VALUES.get("system");
        static final String USER = (String) VALUES.get("user");

        private static Map<String, Object> load() {
            try (var bytes = AgentSearchClient.class.getResourceAsStream("agentic_prompts.json")) {
                if (bytes == null) throw new IllegalStateException("Missing agentic prompts");
                return MlCommons.parse(bytes.readAllBytes());
            } catch (java.io.IOException e) {
                throw new java.io.UncheckedIOException(e);
            }
        }
    }

    // Stock normalizes the serialized DSL, including standalone decimals inside strings.
    private static final Pattern TRAILING = Pattern.compile("(?<![0-9A-Za-z.])(-?\\d+)\\.0+(?![0-9Ee.])");

    static Result result(Map<String, Object> response, boolean flow, String style) {
        var steps = new ArrayList<String>();
        String memory = null, selected = null, dsl = null;
        for (Object row : list(response.get("inference_results"))) {
            for (Object tensor : list(map(row).get("output"))) {
                var item = map(tensor);
                if (!(item.get("result") instanceof String text) || text.isBlank()) continue;
                if (flow) return new Result(normalize(text), null, null, null);
                if ("memory_id".equals(item.get("name"))) memory = text;
                if (!"response".equals(item.get("name"))) continue;
                var message = object(text);
                if (message.get("dsl_query") != null) dsl = MlAgentRunner.gson(withoutNullFields(message.get("dsl_query")));
                String index = trace(message, style, steps);
                if (index != null) selected = index;
            }
        }
        if (dsl == null) {
            throw new IllegalArgumentException(flow
                ? "Flow agent did not return valid DSL query. Please check the agent configuration and ensure it returns a query."
                : "No valid 'dsl_query' found in conversational agent response. The agent must return a JSON object with 'dsl_query' field. "
                    + "Please check the agent configuration and prompts.");
        }
        return new Result(normalize(dsl), steps.isEmpty() ? null : String.join("\n", steps), memory, selected);
    }

    // Default Gson omits null object properties but preserves nulls inside arrays.
    private static Object withoutNullFields(Object value) {
        if (value instanceof Map<?, ?> fields) {
            var clean = new LinkedHashMap<String, Object>();
            fields.forEach((key, child) -> {
                if (child != null) clean.put((String) key, withoutNullFields(child));
            });
            return clean;
        }
        if (value instanceof List<?> items) return items.stream().map(AgentSearchClient::withoutNullFields).toList();
        return value;
    }

    private static String normalize(String dsl) {
        return TRAILING.matcher(dsl).replaceAll("$1");
    }

    private static Map<?, ?> map(Object input) {
        return input instanceof Map<?, ?> fields ? fields : Map.of();
    }

    private static List<?> list(Object input) {
        return input instanceof List<?> items ? items : List.of();
    }

    private static Map<?, ?> object(String text) {
        int start = text.indexOf('{');
        if (start < 0) return Map.of();
        try (var parser = JsonXContent.jsonXContent.createParser(
            NamedXContentRegistry.EMPTY, DeprecationHandler.THROW_UNSUPPORTED_OPERATION, text.substring(start))) {
            return parser.mapOrdered();
        } catch (java.io.IOException | RuntimeException ignored) {
            // Verbose traces also contain plain text and intermediate tool answers.
            return Map.of();
        }
    }

    private static String trace(Map<?, ?> response, String style, List<String> steps) {
        if (style.contains("claude")) {
            var content = list(map(map(response.get("output")).get("message")).get("content"));
            if (content.stream().noneMatch(part -> map(part).containsKey("toolUse"))) return null;
            String selected = null;
            for (Object part : content) {
                if (map(part).get("text") instanceof String s && !s.isBlank()) steps.add(s);
                var tool = map(map(part).get("toolUse"));
                if ("QueryPlanningTool".equals(tool.get("name"))
                    && map(tool.get("input")).get("index_name") instanceof String s && !s.isBlank()) selected = s;
            }
            return selected;
        }
        var choices = list(response.get("choices"));
        if (style.contains("openai") && !choices.isEmpty()) {
            var message = map(map(choices.getFirst()).get("message"));
            if (!message.containsKey("tool_calls")) return null;
            if (message.get("content") instanceof String s && !s.isBlank()) steps.add(s);
            for (Object call : list(message.get("tool_calls"))) {
                var function = map(map(call).get("function"));
                if ("QueryPlanningTool".equals(function.get("name")) && function.get("arguments") instanceof String args
                    && map(MlAgentRunner.json(args)).get("index_name") instanceof String s && !s.isBlank()) return s;
            }
        }
        return null;
    }
}
