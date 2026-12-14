/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import org.opensearch.core.action.ActionListener;

import com.jayway.jsonpath.JsonPath;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** One structured conversation. Keep the stored messages independent of the provider's wire format. */
final class MlV2Runner {
    private final MlCommons ml;
    private final MlAgentRunner tools;
    private final MlChatRunner.Run run;
    private final String configs;
    private final ActionListener<Map<String, Object>> listener;
    private final List<Map<String, Object>> messages = new ArrayList<>();
    private MlMemoryContainers.History history;
    private MlRemoteMemory remote;
    private int saved;
    private int prior;
    private int round;
    private long input;
    private long output;
    private long total;
    private boolean measured;
    private long cacheRead;
    private long cacheCreated;

    MlV2Runner(MlCommons ml, MlAgentRunner tools, MlChatRunner.Run run, String configs, ActionListener<Map<String, Object>> listener) {
        this.ml = ml;
        this.tools = tools;
        this.run = run;
        this.configs = configs;
        this.listener = ActionListener.runAfter(listener, () -> {
            if (remote != null) remote.close();
        });
    }

    void start(Map<String, Object> agent, Map<String, Object> request,
               java.util.function.Consumer<ActionListener<Map<String, Object>>> legacyStart) {
        boolean legacy = legacyStart != null;
        if (!legacy && !request.containsKey("input")) {
            throw new UnsupportedOperationException("V2 agents require executor-provided memory. Use runV2() instead.");
        }
        Map<?, ?> memory = agent.get("memory") instanceof Map<?, ?> m ? m : Map.of();
        String override = run.params.get("memory_container_id");
        String id = override == null || override.isEmpty() ? (String) memory.get("memory_container_id") : override;
        String configuration = run.params.remove("memory_configuration");
        Map<?, ?> config = MlRemoteMemory.configuration(configuration);
        boolean useRemote = "remote_agentic_memory".equals(memory.get("type")) || MlRemoteMemory.endpoint(config) != null;
        if (id == null || id.isBlank()) {
            throw new IllegalArgumentException("memory_container_id is required");
        }
        if (!legacy && agent.get("model") == null) {
            throw new IllegalStateException("V2 agents require the 'model' field to be configured. Use simplified registration with the 'model' block.");
        }
        List<Map<String, Object>> incoming = parse(legacy ? run.question : request.get("input"));
        int limit = Integer.parseInt(run.params.getOrDefault("message_history_limit", "10"));
        int window = limit > 0 ? Math.min(limit, 10000) : 10000;
        ActionListener<MlMemoryContainers.History> loaded = ActionListener.wrap(h -> {
            history = h;
            var recent = h.messages().subList(Math.max(0, h.messages().size() - window), h.messages().size());
            ActionListener<List<Map<String, Object>>> ready = ActionListener.wrap(windowed -> {
                replay(windowed);
                prior = messages.size();
                messages.addAll(incoming);
                if (legacy) {
                    run.memoryId = h.session();
                    String chat = String.join(",", messages.subList(0, prior).stream().map(this::wire).map(MlCommons::json).toList());
                    run.params.put("_chat_history", chat.isEmpty() ? "" : chat + ", ");
                    if (agent.get("model") != null) {
                        var question = wire(incoming.getFirst());
                        if ("openai".equals(run.style)) question.put("content", run.question);
                        run.params.put("body", MlCommons.json(question));
                        run.params.put("no_escape_params", "_chat_history,_tools,_interactions,tool_configs,body,top_p_field,temperature_field");
                    }
                    flush(() -> legacyStart.accept(listener));
                } else {
                    flush(this::predict);
                }
            }, listener::onFailure);
            if (legacy) MlContextHooks.history(ml, run, recent, true, 0, ready);
            else ready.onResponse(recent);
        }, listener::onFailure);
        String session = run.params.get("memory_id");
        if (useRemote) {
            MlRemoteMemory.open(ml, id, config, ActionListener.wrap(client -> {
                remote = client;
                client.history(session, legacy ? run.question : null, loaded);
            }, listener::onFailure));
        } else {
            ml.containers().history(id, session, legacy ? run.question : null, window, loaded);
        }
    }

    /** Truncation can leave a tool result at the start or an unanswered call at the end.
     * Only replay consecutive, complete tool exchanges. Keep the persisted sequence unchanged. */
    private void replay(List<Map<String, Object>> stored) {
        for (int i = 0; i < stored.size(); i++) {
            var message = stored.get(i);
            if ("tool".equals(message.get("role"))) continue;
            if (message.get("toolCalls") instanceof List<?> calls && !calls.isEmpty()) {
                int end = i + 1;
                for (Object item : calls) {
                    if (!(item instanceof Map<?, ?> call) || end == stored.size()) break;
                    var result = stored.get(end);
                    if (!"tool".equals(result.get("role")) || call.get("id") == null || !call.get("id").equals(result.get("toolCallId"))) break;
                    end++;
                }
                if (end - i - 1 == calls.size()) messages.addAll(stored.subList(i, end));
                i = end - 1;
            } else {
                messages.add(message);
            }
        }
    }

    private static Map<String, Object> text(String value) {
        return Map.of("text", value, "type", "TEXT");
    }

    private List<Map<String, Object>> parse(Object value) {
        if (value instanceof String s) {
            return List.of(Map.of("role", "user", "content", List.of(text(s))));
        }
        if (!(value instanceof List<?> list)) {
            throw new IllegalArgumentException("Invalid input format. Expected string or array.");
        }
        List<Map<String, Object>> out = new ArrayList<>();
        List<Object> parts = new ArrayList<>();
        for (Object item : list) {
            if (item instanceof Map<?, ?> m && m.get("role") instanceof String role) {
                if (!parts.isEmpty() || !(m.get("content") instanceof List<?> content)) {
                    throw new IllegalArgumentException("Invalid message content");
                }
                var message = new LinkedHashMap<String, Object>();
                message.put("role", role);
                message.put("content", content.stream().map(this::block).toList());
                if (m.containsKey("toolCalls")) {
                    if (!(m.get("toolCalls") instanceof List<?> calls)) throw new IllegalArgumentException("Expected tool calls");
                    message.put("toolCalls", calls.stream().map(MlV2Runner::inputCall).toList());
                }
                if (m.containsKey("toolCallId")) {
                    if (!(m.get("toolCallId") instanceof String id)) throw new IllegalArgumentException("Expected tool call ID");
                    message.put("toolCallId", id);
                }
                out.add(message);
            } else if (item instanceof Map<?, ?> m && m.containsKey("type") && out.isEmpty()) {
                parts.add(block(item));
            } else {
                throw new IllegalArgumentException("Invalid item format. Must have 'role' (for messages) or 'type' (for content blocks).");
            }
        }
        if (!parts.isEmpty()) {
            out.add(Map.of("role", "user", "content", parts));
        }
        if (out.isEmpty()) {
            throw new IllegalArgumentException("Input cannot be empty");
        }
        return out;
    }

    private static Map<String, Object> inputCall(Object item) {
        if (!(item instanceof Map<?, ?> call) || !(call.get("id") instanceof String id)
            || !(call.get("function") instanceof Map<?, ?> function)) {
            throw new IllegalArgumentException("ToolCall must have 'id' and 'function' fields");
        }
        if (!(function.get("name") instanceof String name) || !(function.get("arguments") instanceof String args)) {
            throw new IllegalArgumentException("ToolFunction must have 'name' and 'arguments' fields");
        }
        String type = call.get("type") instanceof String value ? value : "function";
        return Map.of("id", id, "type", type, "function", Map.of("name", name, "arguments", args));
    }

    private Map<String, Object> block(Object item) {
        if (item instanceof Map<?, ?> m && "text".equalsIgnoreCase(String.valueOf(m.get("type"))) && m.get("text") instanceof String s) {
            return text(s);
        }
        if (item instanceof Map<?, ?> m && m.get("type") instanceof String raw) {
            String kind = raw.toLowerCase(java.util.Locale.ROOT);
            String label = switch (kind) {
                case "image" -> "Image";
                case "document" -> "Document";
                case "video" -> "Video";
                default -> throw new IllegalArgumentException("Invalid content type: " + raw);
            };
            if (!(m.get("source") instanceof Map<?, ?> source)) {
                throw new IllegalArgumentException(label + " source cannot be null");
            }
            if (!(source.get("format") instanceof String format) || format.isBlank()) {
                throw new IllegalArgumentException(label + " format is required");
            }
            if (!(source.get("type") instanceof String type) || type.isBlank()) {
                throw new IllegalArgumentException(label + " source type is required");
            }
            if (!(source.get("data") instanceof String data) || data.isBlank()) {
                throw new IllegalArgumentException(label + " data is required");
            }
            if (!"URL".equalsIgnoreCase(type) && !"BASE64".equalsIgnoreCase(type)) {
                throw new IllegalArgumentException("Invalid source type. Supported types: BASE64, URL");
            }
            // Reject unsupported input before opening a session or appending it to history.
            validateMedia(kind, "URL".equalsIgnoreCase(type), data);
            return Map.of("type", kind.toUpperCase(java.util.Locale.ROOT), kind,
                Map.of("type", type.toUpperCase(java.util.Locale.ROOT), "format", format, "data", data));
        }
        throw new IllegalArgumentException("Expected a text, image, video or document content block");
    }

    void interaction(String id, String name, String arguments, String output) {
        messages.add(Map.of("role", "assistant", "toolCalls", List.of(call(id, name, arguments))));
        messages.add(Map.of("role", "tool", "toolCallId", id, "content", List.of(text(output))));
    }

    void complete(String response, Runnable next) {
        messages.add(Map.of("role", "assistant", "content", List.of(text(response))));
        flush(next);
    }

    private void flush(Runnable next) {
        int index = prior + saved;
        if (index == messages.size()) {
            next.run();
            return;
        }
        ActionListener<Void> done = ActionListener.wrap(v -> {
            saved++;
            flush(next);
        }, listener::onFailure);
        if (remote == null) ml.containers().append(history, saved, messages.get(index), done);
        else remote.append(history, saved, messages.get(index), done);
    }

    private void validateMedia(String kind, boolean url, String data) {
        if ("bedrock".equals(run.provider) && url && !data.startsWith("s3://")) {
            throw new IllegalArgumentException("URL-based content must use S3 URIs (s3://...). Other URL schemes are not supported by Bedrock Converse API");
        }
        if ("openai".equals(run.provider) && !"image".equals(kind)) {
            String label = "video".equals(kind) ? "Video" : "Document";
            throw new IllegalArgumentException(label + " content is not supported in OpenAI Chat Completions API. ");
        }
    }

    private Map<String, Object> media(String kind, Map<?, ?> source) {
        String format = (String) source.get("format");
        String data = (String) source.get("data");
        boolean url = "URL".equals(source.get("type"));
        validateMedia(kind, url, data);
        return switch (run.provider) {
            case "gemini" -> {
                // The 3.9 template always uses fileData for documents and videos.
                boolean file = url || !"image".equals(kind);
                String mime = "document".equals(kind) ? format : kind + "/" + format;
                yield Map.of(file ? "fileData" : "inlineData", Map.of("mimeType", mime, file ? "fileUri" : "data", data));
            }
            case "bedrock" -> {
                var payload = new LinkedHashMap<String, Object>();
                payload.put("format", format);
                if ("document".equals(kind)) payload.put("name", "document");
                payload.put("source", Map.of(url ? "s3Location" : "bytes", data));
                yield Map.of(kind, payload);
            }
            default -> {
                yield Map.of("type", "image_url", "image_url", Map.of("url", url ? data : "data:image/" + format + ";base64," + data));
            }
        };
    }

    private Map<String, Object> wire(Map<String, Object> message) {
        Map<String, Object> result = new LinkedHashMap<>();
        boolean gemini = "gemini".equals(run.provider);
        boolean openai = "openai".equals(run.provider);
        Object role = message.get("role");
        result.put("role", !openai && "tool".equals(role) ? "user" : gemini && "assistant".equals(role) ? "model" : role);
        List<Object> parts = new ArrayList<>();
        if (message.get("content") instanceof List<?> values) {
            for (Object item : values) {
                if (item instanceof Map<?, ?> part && part.get("type") instanceof String type
                    && ("IMAGE".equals(type) || "VIDEO".equals(type) || "DOCUMENT".equals(type))) {
                    String kind = type.toLowerCase(java.util.Locale.ROOT);
                    if (!(part.get(kind) instanceof Map<?, ?> source)) throw new IllegalArgumentException("Missing " + kind + " source");
                    parts.add(media(kind, source));
                    continue;
                }
                if (!(item instanceof Map<?, ?> block) || !(block.get("text") instanceof String value)) {
                    throw new IllegalArgumentException("Expected a text content block");
                }
                parts.add(openai ? Map.of("type", "text", "text", value) : Map.of("text", value));
            }
        }
        if (message.get("toolCalls") instanceof List<?> calls) {
            if (openai) {
                result.put("tool_calls", calls);
            } else {
                for (Object item : calls) {
                    Map<?, ?> call = (Map<?, ?>) item;
                    Map<?, ?> function = (Map<?, ?>) call.get("function");
                    Object args = MlAgentRunner.json(String.valueOf(function.get("arguments")));
                    parts.add(gemini ? Map.of("functionCall", Map.of("name", function.get("name"), "args", args))
                        : Map.of("toolUse", Map.of("toolUseId", call.get("id"), "name", function.get("name"), "input", args)));
                }
            }
        }
        if (message.get("toolCallId") instanceof String id) {
            if (openai) {
                result.put("tool_call_id", id);
            } else if (gemini) {
                parts = List.of(Map.of("functionResponse", Map.of("name", id, "response", parts.get(0))));
            } else {
                parts = List.of(Map.of("toolResult", Map.of("toolUseId", id, "content", parts)));
            }
        }
        result.put(gemini ? "parts" : "content", parts);
        return result;
    }

    private void predict() {
        round++;
        Map<String, Object> params = new LinkedHashMap<>();
        for (String key : List.of("system_prompt", "max_tokens", "temperature", "reasoning_effort")) {
            if (run.params.containsKey(key)) {
                params.put(key, run.params.get(key));
            }
        }
        if ("".equals(params.getOrDefault("system_prompt", ""))) params.put("system_prompt", "You are a helpful assistant");
        params.put("body", String.join(",", messages.stream().map(this::wire).map(MlCommons::json).toList()));
        params.put("no_escape_params", "_chat_history,_tools,_interactions,tool_configs,body,top_p_field,temperature_field");
        params.put("tool_configs", configs);
        MlActions.predictAsCaller(ml, null, run.modelId, Map.of("parameters", params), ActionListener.wrap(answer -> {
            var result = first(answer, "inference_results");
            var tensor = first(result, "output");
            if (!(tensor.get("dataAsMap") instanceof Map<?, ?> data)) {
                throw new IllegalArgumentException("Missing agent model response");
            }
            respond(data);
        }, listener::onFailure));
    }

    private static Map<?, ?> first(Map<?, ?> data, String key) {
        if (data.get(key) instanceof List<?> list && !list.isEmpty() && list.get(0) instanceof Map<?, ?> value) {
            return value;
        }
        throw new IllegalArgumentException("Missing model response field " + key);
    }

    private static long tokens(Map<?, ?> usage, String... names) {
        for (String name : names) {
            if (usage.get(name) instanceof Number value) {
                return value.longValue();
            }
        }
        return 0;
    }

    @SuppressWarnings("unchecked")
    private void respond(Map<?, ?> data) {
        Object counters = data.get("usage") != null ? data.get("usage") : data.get("usageMetadata");
        if (counters instanceof Map<?, ?> usage) {
            measured = true;
            cacheRead += tokens(usage, "cacheReadInputTokens");
            cacheCreated += tokens(usage, "cacheCreationInputTokens");
            input += tokens(usage, "prompt_tokens", "inputTokens", "promptTokenCount");
            output += tokens(usage, "completion_tokens", "outputTokens", "candidatesTokenCount");
            total += tokens(usage, "total_tokens", "totalTokens", "totalTokenCount");
        }
        // V2 builds the request with the registered provider. An interface override
        // affects response handling only. DeepSeek reads its filter from the request.
        var response = (Map<String, Object>) data;
        List<Map<String, Object>> calls;
        String value;
        if ("deepseek".equals(run.style)) {
            calls = filteredCalls(response);
            value = MlChatRunner.answer(run.provider, response);
        } else {
            var reply = MlChatRunner.parse(run, response);
            calls = reply.name() == null ? List.of() : calls(data, reply);
            value = reply.text();
        }
        if (!calls.isEmpty()) {
            var assistant = new LinkedHashMap<String, Object>();
            assistant.put("role", "assistant");
            if (value != null) assistant.put("content", List.of(text(value)));
            // DeepSeek decisions are external to the provider's original assistant message.
            if (!"deepseek".equals(run.style)) assistant.put("toolCalls", calls);
            messages.add(assistant);
            if (round >= run.max) {
                Map<String, Object> last = value == null ? Map.of("role", "assistant")
                    : Map.of("role", "assistant", "content", List.of(Map.of("text", value)));
                flush(() -> finish("max_iterations", last));
            } else {
                flush(() -> execute(calls, 0));
            }
            return;
        }
        messages.add(Map.of("role", "assistant", "content", List.of(text(value))));
        flush(() -> finish("end_turn", Map.of("role", "assistant", "content", List.of(Map.of("text", value)))));
    }

    private void finish(String reason, Map<String, Object> message) {
        Map<String, Long> usage = new LinkedHashMap<>();
        if (measured) {
            usage.put("inputTokens", input);
            usage.put("outputTokens", output);
            usage.put("totalTokens", total == 0 ? input + output : total);
            if (cacheRead > 0) usage.put("cacheReadInputTokens", cacheRead);
            if (cacheCreated > 0) usage.put("cacheCreationInputTokens", cacheCreated);
        }
        listener.onResponse(Map.of("stop_reason", reason, "message", message, "memory_id", history.session(),
            "metrics", Map.of("total_usage", usage)));
    }

    private static Map<String, Object> call(Object id, Object name, Object arguments) {
        return Map.of("id", id, "type", "function",
            "function", Map.of("name", name, "arguments", MlAgentRunner.text(arguments)));
    }

    // BedrockConverseDeepseekR1FunctionCalling.handle interprets the filtered value
    // for tool selection only. The registered provider reads the original message.
    private List<Map<String, Object>> filteredCalls(Map<String, Object> response) {
        String path = run.params.get("llm_response_filter");
        if (path == null || path.isEmpty()) throw new IllegalArgumentException("path can not be null or empty");
        Object payload = JsonPath.read(MlReact.exclude(response, run.params.get("llm_response_exclude_path")), path);
        if (payload instanceof String json) payload = MlAgentRunner.json(json);
        if (!(payload instanceof Map<?, ?>)) throw new IllegalArgumentException("Unsupported response type");
        String reason = JsonPath.read(payload, "stop_reason");
        if (!"tool_use".equals(reason)) return List.of();
        List<?> items = JsonPath.read(payload, "tool_calls");
        List<Map<String, Object>> calls = new ArrayList<>();
        for (Object tool : items) {
            calls.add(call(JsonPath.read(tool, "id"), JsonPath.read(tool, "tool_name"), JsonPath.read(tool, "input")));
        }
        return calls;
    }

    /** The chat parser selects a single call for V1. V2 must answer every call before asking the model again. */
    private List<Map<String, Object>> calls(Map<?, ?> data, MlChatRunner.Reply reply) {
        List<Map<String, Object>> calls = new ArrayList<>();
        if ("openai".equals(run.style) && reply.message() instanceof Map<?, ?> message
            && message.get("tool_calls") instanceof List<?> items) {
            for (Object item : items) {
                if (item instanceof Map<?, ?> tool && tool.get("function") instanceof Map<?, ?> function) {
                    calls.add(call(tool.get("id"), function.get("name"), function.get("arguments")));
                }
            }
        } else if ("gemini".equals(run.style) && first(data, "candidates").get("content") instanceof Map<?, ?> content
            && content.get("parts") instanceof List<?> parts) {
            for (Object part : parts) {
                if (part instanceof Map<?, ?> value && value.get("functionCall") instanceof Map<?, ?> tool) {
                    calls.add(call(tool.get("name"), tool.get("name"), tool.get("args")));
                }
            }
        } else if (data.get("output") instanceof Map<?, ?> result && result.get("message") instanceof Map<?, ?> message
            && message.get("content") instanceof List<?> parts) {
            for (Object part : parts) {
                if (part instanceof Map<?, ?> value && value.get("toolUse") instanceof Map<?, ?> tool) {
                    calls.add(call(tool.get("toolUseId"), tool.get("name"), tool.get("input")));
                }
            }
        }
        if (calls.isEmpty()) throw new IllegalArgumentException("Missing tool calls");
        return calls;
    }

    private void execute(List<Map<String, Object>> calls, int at) {
        if (at == calls.size()) {
            predict();
            return;
        }
        Map<String, Object> call = calls.get(at);
        Map<?, ?> function = (Map<?, ?>) call.get("function");
        String id = (String) call.get("id");
        String name = (String) function.get("name");
        String arguments = (String) function.get("arguments");
        var spec = run.specs.get(name);
        if (spec == null) {
            throw new IllegalArgumentException("Unknown tool " + name);
        }
        ActionListener<MlAgentRunner.Answer> done = ActionListener.wrap(answer -> {
            String output = answer.text() == null ? MlCommons.json(answer.tensors()) : answer.text();
            if ("deepseek".equals(run.style)) {
                // The override supplies a Bedrock user text block. OpenAI's parser
                // drops this result because it expects a different message schema.
                if ("bedrock".equals(run.provider)) {
                    String result = MlCommons.json(Map.of("tool_call_id", id, "tool_result", Map.of("text", output)));
                    messages.add(Map.of("role", "user", "content", List.of(text(result))));
                }
            } else {
                messages.add(Map.of("role", "tool", "toolCallId", id, "content", List.of(text(output))));
            }
            flush(() -> execute(calls, at + 1));
        }, listener::onFailure);
        if (run.mcp.containsKey(name)) {
            tools.callMcp(run.mcp.get(name), MlMcp.arguments(arguments), done);
            return;
        }
        Map<String, String> params = new LinkedHashMap<>();
        if (spec.get("parameters") instanceof Map<?, ?> p) {
            params.putAll(MlAgents.strings(p));
        }
        params.putAll(MlAgents.strings(MlMcp.arguments(arguments)));
        if ("QueryPlanningTool".equals(spec.get("type")) && run.modelId != null) {
            params.put("agent_llm_model_id", run.modelId);
        }
        tools.tool(String.valueOf(spec.get("type")), params, run.chain, done);
    }
}
