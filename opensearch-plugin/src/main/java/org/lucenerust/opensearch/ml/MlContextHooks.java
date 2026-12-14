/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

import org.opensearch.core.action.ActionListener;

/** Per-execution context managers. Never trim the persisted history when bounding a model request. */
final class MlContextHooks {
    private static final Set<String> EVENTS = Set.of("PRE_TOOL", "POST_TOOL", "PRE_LLM", "POST_LLM",
        "PRE_EXECUTION", "POST_EXECUTION", "POST_MEMORY");

    private MlContextHooks() {}

    static void parse(Map<String, Object> input, Map<String, Object> agent) {
        Object name = input.get("context_management_name");
        Object inline = input.get("context_management");
        if (name == null && inline == null) return;
        if (name != null && inline != null) throw new IllegalArgumentException("Cannot specify both context_management_name and context_management");
        if ("conversational_v2".equalsIgnoreCase(String.valueOf(agent.get("type")))) {
            throw new IllegalArgumentException("V2 agents (CONVERSATIONAL_V2) do not support context management. "
                + "Context management (context_management or context_management_name) is only supported for V1 agents. "
                + "Please remove the context management configuration from your V2 agent.");
        }
        if (name != null) {
            String id = name.toString();
            if (id.isBlank()) throw new IllegalArgumentException("Context management template name cannot be null or empty");
            if (id.length() > 256) throw new IllegalArgumentException("Context management template name cannot exceed 256 characters");
            if (!id.matches("[a-zA-Z0-9_.-]+")) {
                throw new IllegalArgumentException("Context management template name can only contain letters, numbers, underscores, hyphens, and dots");
            }
            agent.put("context_management_name", id);
            return;
        }
        if (!(inline instanceof Map<?, ?> data) || !(data.get("name") instanceof String id) || !id.matches("[a-z0-9_-]{1,49}")) {
            throw new IllegalArgumentException("Invalid context management configuration");
        }
        if (data.get("hooks") == null) throw new IllegalArgumentException("Context management configuration must define at least one hook");
        var hooks = MlContextTemplates.hooks(data.get("hooks"));
        hooks.forEach((event, configs) -> {
            if (!EVENTS.contains(event)) throw new IllegalArgumentException("Invalid hook name: " + event + ". Valid hook names are: " + EVENTS);
            if (((List<?>) configs).isEmpty()) throw new IllegalArgumentException("Hook " + event + " must have at least one context manager configuration");
        });
        Map<String, Object> config = new LinkedHashMap<>();
        for (String field : List.of("name", "description", "created_time", "last_modified", "created_by")) {
            if (data.get(field) != null) config.put(field, data.get(field));
        }
        config.put("hooks", hooks);
        agent.put("context_management", config);
    }

    static void load(MlCommons ml, Map<String, Object> agent, MlChatRunner.Run run, ActionListener<Void> ready) {
        String name = run.params.get("context_management_name");
        if (name == null || name.isBlank()) name = (String) agent.get("context_management_name");
        if (name != null && !name.isBlank()) {
            MlContextTemplates.get(ml, name, ActionListener.wrap(doc -> {
                if (doc.get("hooks") instanceof Map<?, ?> hooks) run.hooks = hooks;
                ready.onResponse(null);
            }, ready::onFailure));
        } else {
            if (agent.get("context_management") instanceof Map<?, ?> inline && inline.get("hooks") instanceof Map<?, ?> hooks) run.hooks = hooks;
            ready.onResponse(null);
        }
    }

    private static int positive(Object value, int fallback) {
        try {
            int n = value instanceof Number num ? num.intValue() : Integer.parseInt(String.valueOf(value));
            return n > 0 ? n : fallback;
        } catch (NumberFormatException e) {
            return fallback;
        }
    }

    private static long tokens(Object text) {
        return text == null ? 0 : (text.toString().length() + 3L) / 4;
    }

    private static boolean active(MlChatRunner.Run run, Map<?, ?> manager, long tokens, int count) {
        // Stock initializes each manager from config alone. The sibling activation field
        // survives storage but only config.activation participates in execution.
        if (!(manager.get("config") instanceof Map<?, ?> config)
            || !(config.get("activation") instanceof Map<?, ?> rules)) return true;
        int messages = positive(rules.get("message_count_exceed"), 0);
        int limit = positive(rules.get("tokens_exceed"), 0);
        return (messages == 0 || count > messages)
            && (limit == 0 || tokens + tokens(run.question) + tokens(run.params.get("system_prompt")) > limit);
    }

    private static List<?> managers(MlChatRunner.Run run, String event) {
        return run.hooks.get(event) instanceof List<?> managers ? managers : List.of();
    }

    static String tool(MlChatRunner.Run run, String output) {
        for (var item : managers(run, "POST_TOOL")) {
            if (!(item instanceof Map<?, ?> m) || !"ToolsOutputTruncateManager".equals(m.get("type")) || !active(run, m, 0, 0)) continue;
            int max = positive(m.get("config") instanceof Map<?, ?> cfg ? cfg.get("max_output_length") : null, 40000);
            if (output.length() > max) {
                output = output.substring(0, max) + "... [Output truncated - original length: " + output.length() + " characters]";
            }
        }
        return output;
    }

    static void history(MlCommons ml, MlChatRunner.Run run, List<Map<String, Object>> history, boolean structured,
                        int offset, ActionListener<List<Map<String, Object>>> listener) {
        var entries = managers(run, "POST_MEMORY");
        for (int i = offset; i < entries.size(); i++) {
            if (!(entries.get(i) instanceof Map<?, ?> m)) continue;
            Map<?, ?> config = m.get("config") instanceof Map<?, ?> c ? c : Map.of();
            if (!active(run, m, countHistory(history, structured), history.size())) continue;
            if ("SlidingWindowManager".equals(m.get("type"))) {
                int max = positive(config.get("max_messages"), 20);
                if (history.size() <= max) continue;
                int start = history.size() - max;
                if (structured) start = boundary(history, start);
                if (start < history.size()) history = history.subList(start, history.size());
            } else if (structured && "SummarizationManager".equals(m.get("type"))) {
                int count = MlContextSummary.cut(config, history.size(), true);
                if (count <= 0) continue;
                int end = boundary(history, count);
                if (end >= history.size()) continue;
                StringBuilder text = new StringBuilder();
                for (var message : history.subList(0, end)) {
                    if (message.get("content") instanceof List<?> blocks) {
                        for (var block : blocks) {
                            if (block instanceof Map<?, ?> b && b.get("text") != null) text.append(b.get("text")).append('\n');
                        }
                    }
                }
                if (text.isEmpty()) continue;
                int next = i + 1;
                var prior = history;
                MlContextSummary.predict(ml, run, config, "Help summarize the following:\n" + text, true, ActionListener.wrap(summary -> {
                    var result = new java.util.ArrayList<Map<String, Object>>();
                    if (summary != null) {
                        result.add(Map.of("role", "assistant", "content", List.of(Map.of("type", "text", "text", summary))));
                        result.addAll(prior.subList(end, prior.size()));
                    }
                    history(ml, run, summary == null ? prior : result, true, next, listener);
                }, listener::onFailure));
                return;
            }
        }
        listener.onResponse(history);
    }

    private static int boundary(List<Map<String, Object>> history, int start) {
        while (start < history.size()) {
            var current = history.get(start);
            var previous = history.get(start - 1);
            if ("tool".equals(current.get("role")) && current.get("toolCallId") != null
                || "assistant".equals(previous.get("role")) && previous.get("toolCalls") instanceof List<?> calls && !calls.isEmpty()) start++;
            else break;
        }
        return start;
    }

    private static long countHistory(List<Map<String, Object>> history, boolean structured) {
        long total = 0;
        for (var doc : history) {
            total += tokens(doc.get("input")) + tokens(doc.get("response"));
            if (structured && doc.get("content") instanceof List<?> content) {
                for (var block : content) if (block instanceof Map<?, ?> value) total += tokens(value.get("text"));
            }
            if (structured && doc.get("toolCalls") instanceof List<?> calls) {
                for (var call : calls) {
                    if (call instanceof Map<?, ?> c && c.get("function") instanceof Map<?, ?> fn) {
                        total += tokens(fn.get("name")) + tokens(fn.get("arguments"));
                    }
                }
            }
        }
        return total;
    }

    static void interactions(MlCommons ml, MlChatRunner.Run run, int offset, ActionListener<String> listener) {
        List<String> messages = run.interactions;
        var entries = managers(run, "PRE_LLM");
        for (int i = offset; i < entries.size() && !messages.isEmpty(); i++) {
            if (!(entries.get(i) instanceof Map<?, ?> m)) continue;
            // Stock AgentUtils.buildContextManagerContext sets toolInteractions only.
            // MessageCountExceedRule counts chatHistory, which is empty at PRE_LLM.
            if (!active(run, m, messages.stream().mapToLong(MlContextHooks::tokens).sum(), 0)) continue;
            Map<?, ?> config = m.get("config") instanceof Map<?, ?> c ? c : Map.of();
            boolean summarize = "SummarizationManager".equals(m.get("type"));
            if (!summarize && !"SlidingWindowManager".equals(m.get("type"))) continue;
            int start = summarize ? MlContextSummary.cut(config, messages.size(), false)
                : messages.size() - positive(config.get("max_messages"), 20);
            if (start <= 0) continue;
            while (start < messages.size() && result(messages.get(start))) start++;
            if (summarize) {
                int next = i + 1;
                var prefix = messages.subList(0, start);
                String prompt = "Help summarize the following" + String.join(",", prefix);
                MlContextSummary.predict(ml, run, config, prompt, false, ActionListener.wrap(summary -> {
                    if (summary != null) {
                        prefix.clear();
                        Map<String, Object> block = Map.of("text", summary);
                        messages.addFirst(MlCommons.json(switch (run.style) {
                            case "gemini" -> Map.of("role", "model", "parts", List.of(block));
                            case "bedrock", "deepseek" -> Map.of("role", "assistant", "content", List.of(block));
                            default -> Map.of("role", "assistant", "content", List.of(Map.of("type", "text", "text", summary)));
                        }));
                    }
                    interactions(ml, run, next, listener);
                }, listener::onFailure));
                return;
            }
            messages.subList(0, start).clear();
        }
        listener.onResponse(messages.isEmpty() ? "" : ", " + String.join(", ", messages));
    }

    private static boolean result(String message) {
        if (!(MlAgentRunner.json(message) instanceof Map<?, ?> row)) return false;
        if ("tool".equals(row.get("role")) && row.get("tool_call_id") != null) return true;
        if (!"user".equals(row.get("role"))) return false;
        return hasResult(row.get("content"), "toolResult") || hasResult(row.get("parts"), "functionResponse");
    }

    private static boolean hasResult(Object content, String key) {
        if (!(content instanceof List<?> blocks)) return false;
        for (Object block : blocks) if (block instanceof Map<?, ?> map && map.containsKey(key)) return true;
        return false;
    }
}
