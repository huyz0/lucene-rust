/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import org.opensearch.core.action.ActionListener;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** One execution, including any planner and executor turns. Only provider-reported counters are returned. */
final class MlAgentUsage {
    private final List<Map<String, Object>> turns = new ArrayList<>();
    private final Map<String, Map<String, Object>> totals = new LinkedHashMap<>();

    static boolean requested(Map<String, String> params) {
        return Boolean.parseBoolean(params.get("include_token_usage")) || Boolean.parseBoolean(params.get("_is_sub_agent"));
    }

    void record(String id, String style, Map<String, Object> data) {
        Map<String, Long> counters = extract(style, data);
        if (id == null || counters == null) return;
        Map<String, Object> turn = new LinkedHashMap<>(counters);
        turn.put("turn", turns.size() + 1);
        turn.put("model_id", id);
        turns.add(turn);
        Map<String, Object> total = totals.computeIfAbsent(id, key -> new LinkedHashMap<>());
        counters.put("call_count", 1L);
        counters.forEach((k, v) -> total.merge(k, v, (a, b) -> (Long) a + (Long) b));
    }

    static Map<String, Long> extract(String style, Map<?, ?> data) {
        if (style == null || "react".equals(style) || data == null) return null;
        if (!(data.get("gemini".equals(style) ? "usageMetadata" : "usage") instanceof Map<?, ?> usage)) return null;
        Map<String, Long> counters = new LinkedHashMap<>();
        switch (style) {
            case "bedrock" -> {
                copy(counters, usage, "inputTokens", "input_tokens");
                copy(counters, usage, "outputTokens", "output_tokens");
                copy(counters, usage, "totalTokens", "total_tokens");
                copy(counters, usage, "cacheReadInputTokens", "cache_read_input_tokens");
                copy(counters, usage, "cacheWriteInputTokens", "cache_creation_input_tokens");
            }
            case "gemini" -> {
                copy(counters, usage, "promptTokenCount", "input_tokens");
                copy(counters, usage, "candidatesTokenCount", "output_tokens");
                copy(counters, usage, "totalTokenCount", "total_tokens");
                copy(counters, usage, "cachedContentInputTokenCount", "cache_read_input_tokens");
                copy(counters, usage, "thoughtsTokenCount", "reasoning_tokens");
            }
            case "deepseek", "openai" -> {
                copy(counters, usage, "prompt_tokens", "input_tokens");
                copy(counters, usage, "completion_tokens", "output_tokens");
                copy(counters, usage, "total_tokens", "total_tokens");
                if ("openai".equals(style)) {
                    copy(counters, usage.get("prompt_tokens_details"), "cached_tokens", "cache_read_input_tokens");
                    copy(counters, usage.get("completion_tokens_details"), "reasoning_tokens", "reasoning_tokens");
                }
            }
            default -> { return null; }
        }
        return counters;
    }

    private static void copy(Map<String, Long> out, Object source, String from, String to) {
        if (!(source instanceof Map<?, ?> fields)) return;
        Object value = fields.get(from);
        if (value instanceof Number number) out.put(to, number.longValue());
        if (value instanceof String text) {
            try {
                out.put(to, Long.parseLong(text));
            } catch (NumberFormatException ignored) {
                // Unknown counts stay absent.
            }
        }
    }

    void respond(MlCommons ml, List<Map<String, Object>> output, ActionListener<Map<String, Object>> listener) {
        Runnable done = () -> listener.onResponse(Map.of("inference_results", List.of(Map.of("output", output))));
        if (turns.isEmpty()) {
            done.run();
            return;
        }
        resolve(ml, new ArrayList<>(totals.keySet()), 0, () -> {
            for (Map<String, Object> turn : turns) {
                Map<String, Object> model = totals.get(turn.get("model_id"));
                turn.put("model_name", model.get("model_name"));
                turn.put("model_url", model.get("model_url"));
            }
            output.add(Map.of("name", "token_usage", "dataAsMap",
                Map.of("per_turn_usage", turns, "per_model_usage", new ArrayList<>(totals.values()))));
            done.run();
        });
    }

    /** Resolve predict endpoints using caller-authorized reads, without opening or decrypting credentials. */
    private void resolve(MlCommons ml, List<String> ids, int index, Runnable done) {
        if (index == ids.size()) {
            done.run();
            return;
        }
        String id = ids.get(index);
        Map<String, Object> total = totals.get(id);
        total.put("model_id", id);
        total.put("model_name", id);
        total.put("model_url", id);
        Runnable next = () -> resolve(ml, ids, index + 1, done);
        ActionListener<Map<String, Object>> connector = ActionListener.wrap(doc -> {
            String url = RemoteModels.predictEndpoint(doc);
            if (url != null && !url.isEmpty()) total.put("model_url", url);
            next.run();
        }, e -> next.run());
        ml.getModel(id, ActionListener.wrap(model -> {
            if (model.get("name") instanceof String name) total.put("model_name", name);
            if (model.get("connector") instanceof Map<?, ?> inline) {
                String url = RemoteModels.predictEndpoint(inline);
                if (url != null && !url.isEmpty()) total.put("model_url", url);
                next.run();
            } else if (model.get("connector_id") instanceof String ref) {
                ml.getConnector(ref, connector);
            } else {
                next.run();
            }
        }, e -> next.run()));
    }
}
