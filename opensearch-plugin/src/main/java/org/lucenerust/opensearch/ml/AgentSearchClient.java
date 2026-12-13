/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.nio.charset.StandardCharsets;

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
        boolean flow = "flow".equalsIgnoreCase(String.valueOf(agent.get("type")));
        if (flow && query.getMemoryId() != null) {
            throw new IllegalArgumentException("Flow agent does not support memory_id");
        }
        Map<String, String> params = new LinkedHashMap<>();
        params.put("question", query.getQueryText());
        params.put("verbose", "true");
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
            params.put("query_fields", MlCommons.json(query.getQueryFields()));
        }
        if (embedding != null) {
            params.put("embedding_model_id", embedding);
        }
        MlActions.call(MlCommons.get().client(), MlActions.EXECUTE_AGENT, Map.of("agent_id", id), Map.of("parameters", params),
            ActionListener.wrap(response -> listener.onResponse(result(response, flow)), listener::onFailure));
    }

    static Result result(Map<String, Object> response, boolean flow) {
        String memory = null;
        String steps = null;
        String dsl = null;
        if (response.get("inference_results") instanceof List<?> results) {
            for (Object result : results) {
                if (!(result instanceof Map<?, ?> entry && entry.get("output") instanceof List<?> tensors)) {
                    continue;
                }
                for (Object tensor : tensors) {
                    if (!(tensor instanceof Map<?, ?> item)) {
                        continue;
                    }
                    if (!flow && item.get("dataAsMap") instanceof Map<?, ?> data && data.get("response") instanceof String responseText) {
                        Map<String, Object> answer = MlCommons.parse(responseText.getBytes(StandardCharsets.UTF_8));
                        Object query = answer.get("dsl_query");
                        if (query != null) {
                            dsl = query instanceof String text ? text : MlCommons.json(query);
                        } else if (answer.containsKey("query")) {
                            dsl = responseText;
                        }
                        if (answer.get("agent_steps_summary") instanceof String summary) {
                            steps = summary;
                        }
                    }
                    if (!(item.get("result") instanceof String text) || text.isBlank()) {
                        continue;
                    }
                    if (flow) {
                        // Earlier tools may opt in to the response. The last tool produces the query.
                        dsl = text;
                        continue;
                    }
                    switch (String.valueOf(item.get("name"))) {
                        case "memory_id" -> memory = text;
                        case "agent_steps_summary" -> steps = text;
                        case "dsl_query" -> dsl = text;
                    }
                }
            }
        }
        if (dsl == null) {
            throw new IllegalArgumentException("Agent did not return a DSL query.");
        }
        return new Result(dsl, steps, memory, null);
    }
}
