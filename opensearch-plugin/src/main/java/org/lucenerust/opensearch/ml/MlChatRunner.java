/*
 * Licensed to the Apache Software Foundation (ASF) under one or more
 * contributor license agreements.  See the NOTICE file distributed with
 * this work for additional information regarding copyright ownership.
 * The ASF licenses this file to You under the Apache License, Version 2.0
 * (the "License"); you may not use this file except in compliance with
 * the License.  You may obtain a copy of the License at
 *
 *     http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */
package org.lucenerust.opensearch.ml;

import org.opensearch.core.action.ActionListener;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * The {@code conversational} agent of ml-commons ({@code MLChatAgentRunner}): the model is asked, it names a tool, the
 * tool runs, its answer goes back to the model, until the model answers in words or {@code max_iteration} calls
 * have been made. The turns and every step are written to the conversation memory.
 *
 * <p>Supports prompt-based ReAct and OpenAI, Bedrock Claude, DeepSeek R1 and Gemini tool calls.
 */
final class MlChatRunner {
    /** Stock's default for {@code max_iteration}. */
    private static final int DEFAULT_MAX_ITERATIONS = 10;
    private static final int DEFAULT_HISTORY = 10;
    private static final String SUMMARY_PROMPT = "You are a concise and reliable Summary Agent.\nYour job is to read the user's message and return a clear, accurate, and compact summary of the content.\n\n"
        + "Instructions:\n\n1. Produce a single coherent summary capturing the essential meaning of the input message.\n2. Do not omit important context or alter the original intent.\n"
        + "3. Do not add new information or assumptions.\n4. Use neutral tone and simple phrasing.\n5. If the message contains multiple points, combine them into a unified summary.\n"
        + "6. If the message is unclear or incomplete, summarize only what is present.\n7. Output only the summary text, with no explanations, no preambles, and no questions.\n\n"
        + "Your only task is to summarize the message.";
    private static final String NO_ESCAPE = "_chat_history,_tools,_interactions,tool_configs";
    private static final String OPENAI = "openai/v1/chat/completions";
    private static final String BEDROCK = "bedrock/converse/claude";
    private static final String GEMINI = "gemini/v1beta/generatecontent";

    /** The error ml-commons' JSON path reader raises for a model answer without the expected field. */
    static final class PathNotFoundException extends RuntimeException {
        PathNotFoundException(String message) {
            super(message);
        }
    }

    private final MlCommons ml;
    private final MlAgentRunner tools;

    MlChatRunner(MlCommons ml, MlAgentRunner tools) {
        this.ml = ml;
        this.tools = tools;
    }

    /** One agent run: its parameters, tools, and where its steps are written. */
    static final class Run {
        Map<String, String> params;
        Map<String, Map<String, Object>> specs = new HashMap<>();
        final Map<String, MlMcp.Tool> mcp = new HashMap<>();
        String modelId;
        String memoryId;
        String parent;
        MlAgentUsage usage;
        boolean reportUsage;
        boolean verbose;
        final List<String> steps = new ArrayList<>();
        int trace;
        int max;
        String question;
        String lastThought;
        final List<String> interactions = new ArrayList<>();
        Map<?, ?> hooks = Map.of();
        List<String> chain;
        MlV2Runner structured;
        MlAgenticTurns turns;
        boolean memory;
        boolean agui;
        String style;
        String provider;
        final StringBuilder scratch = new StringBuilder();
    }

    /** What the model answered: words, or a tool to run. */
    record Reply(String text, String id, String name, String arguments, Object message) {}

    void run(Map<String, Object> agent, Map<String, Object> request, List<String> chain, ActionListener<Map<String, Object>> listener) {
        run(agent, request, chain, null, listener);
    }

    @SuppressWarnings("unchecked")
    void run(Map<String, Object> agent, Map<String, Object> request, List<String> chain, MlAgentUsage parentUsage,
             ActionListener<Map<String, Object>> listener) {
        Run run = new Run();
        run.agui = "ag_ui".equals(agent.get("type"));
        run.chain = chain;
        run.params = new LinkedHashMap<>();
        if (agent.get("parameters") instanceof Map<?, ?> p) {
            p.forEach((k, v) -> run.params.put(String.valueOf(k), MlAgentRunner.text(v)));
        }
        Map<String, Object> llm = agent.get("llm") instanceof Map<?, ?> m ? (Map<String, Object>) m : Map.of();
        if (llm.get("parameters") instanceof Map<?, ?> p) {
            p.forEach((k, v) -> run.params.put(String.valueOf(k), MlAgentRunner.text(v)));
        }
        run.modelId = llm.get("model_id") == null ? null : String.valueOf(llm.get("model_id"));
        if (request.get("parameters") instanceof Map<?, ?> p) {
            p.forEach((k, v) -> run.params.put(String.valueOf(k), MlAgentRunner.text(v)));
        }
        String iface = run.params.get("_llm_interface");
        run.style = style(iface);
        if (run.style == null) throw new IllegalArgumentException("Invalid _llm_interface");
        run.question = run.params.get("question");
        boolean v2 = "conversational_v2".equalsIgnoreCase(String.valueOf(agent.get("type")));
        if (!v2) {
            run.reportUsage = parentUsage == null && MlAgentUsage.requested(run.params);
            run.usage = run.reportUsage ? new MlAgentUsage() : parentUsage;
            run.verbose = Boolean.parseBoolean(run.params.get("verbose"));
        }
        if (v2 && iface == null) {
            throw new IllegalStateException("V2 agents require function calling. LLM interface not configured. "
                + "Ensure _llm_interface parameter is set in agent configuration.");
        }
        if (v2 && "react".equals(run.style)) {
            throw new IllegalStateException("No function calling implementation found for interface: " + iface);
        }
        if (!v2 && run.question == null) {
            throw new NullPointerException();
        }
        if (v2) {
            try {
                run.max = Integer.parseInt(run.params.getOrDefault("max_iteration", "5"));
            } catch (NumberFormatException ignored) {
                run.max = 5;
            }
        } else {
            run.max = Integer.parseInt(run.params.getOrDefault("max_iteration", String.valueOf(DEFAULT_MAX_ITERATIONS)));
        }
        List<Map<String, Object>> list = agent.get("tools") instanceof List<?> l ? (List<Map<String, Object>>) l : List.of();
        MlMcp.Tools mcp = agent.get(MlAgentRunner.MCP) instanceof MlMcp.Tools t ? t : new MlMcp.Tools();
        for (Map<String, Object> spec : list) {
            String type = String.valueOf(spec.get("type"));
            String name = spec.get("name") == null ? type : String.valueOf(spec.get("name"));
            run.specs.put(name, spec);
        }
        for (MlMcp.Tool t : mcp.all()) {
            Map<String, Object> spec = new LinkedHashMap<>();
            spec.put("type", t.type());
            spec.put("name", t.name());
            spec.put("description", t.description());
            spec.put("attributes", Map.of("input_schema", t.schema()));
            run.specs.put(t.name(), spec);
            run.mcp.put(t.name(), t);
        }
        // MLChatAgentRunner builds a fresh unified map from the backend tools.
        // Its iteration order determines tool descriptions and the model's function list.
        run.specs = new HashMap<>(run.specs);
        run.provider = run.style;
        if (v2) {
            if (agent.get("model") instanceof Map<?, ?> model && model.get("model_provider") instanceof String provider) {
                String wire = style("bedrock/converse".equalsIgnoreCase(provider) ? BEDROCK : provider);
                if (wire != null) run.provider = wire;
            }
            new MlV2Runner(ml, tools, run, run.specs.isEmpty() ? "" : toolConfigs(run, run.provider), listener).start(agent, request, null);
            return;
        }
        MlContextHooks.load(ml, agent, run, ActionListener.wrap(v -> start(run, agent, request, listener), listener::onFailure));
    }

    private void start(Run run, Map<String, Object> agent, Map<String, Object> request, ActionListener<Map<String, Object>> listener) {
        run.memory = agent.get("memory") instanceof Map<?, ?>;
        String given = run.params.get("memory_id");
        if (run.memory == false) {
            begin(run, "", listener);
            return;
        }
        Map<?, ?> memory = (Map<?, ?>) agent.get("memory");
        if ("agentic_memory".equals(memory.get("type")) || "remote_agentic_memory".equals(memory.get("type"))
            || MlRemoteMemory.endpoint(MlRemoteMemory.configuration(run.params.get("memory_configuration"))) != null) {
            if (agent.get("model") == null && !run.agui) {
                MlAgenticTurns.open(ml, run, memory, ActionListener.wrap(turns -> {
                    run.turns = turns;
                    ActionListener<Map<String, Object>> done = ActionListener.runAfter(listener, turns::close);
                    try {
                        conversation(run, given, done);
                    } catch (Exception error) {
                        done.onFailure(error);
                    }
                }, listener::onFailure));
                return;
            }
            run.structured = new MlV2Runner(ml, tools, run, "", listener);
            run.structured.start(agent, request, ready -> iterate(run, 1, ready));
            return;
        }
        conversation(run, given, listener);
    }

    private void conversation(Run run, String given, ActionListener<Map<String, Object>> listener) {
        if (given == null && run.turns == null) {
            ml.memory().create(Map.of("name", run.question), ActionListener.wrap(id -> {
                run.memoryId = id;
                begin(run, "", listener);
            }, listener::onFailure));
        } else {
            run.memoryId = given;
            int limit = Integer.parseInt(run.params.getOrDefault("message_history_limit", String.valueOf(DEFAULT_HISTORY)));
            ActionListener<List<Map<String, Object>>> loaded = ActionListener.wrap(history ->
                MlContextHooks.history(ml, run, history, false, 0, ActionListener.wrap(window -> {
                    StringBuilder out = new StringBuilder();
                    for (Map<String, Object> turn : window) {
                        if (turn.get("input") != null && turn.get("response") != null) {
                            String q = MlAgentRunner.escape(String.valueOf(turn.get("input")));
                            String a = MlAgentRunner.escape(String.valueOf(turn.get("response")));
                            switch (run.style) {
                                case "react" -> {
                                    if (out.isEmpty()) out.append(run.params.getOrDefault("prompt.chat_history_prefix", MlReact.CHAT_HISTORY_PREFIX));
                                    out.append("Human:").append(turn.get("input")).append("\nAssistant:").append(turn.get("response")).append("\n");
                                }
                                case "bedrock", "deepseek" -> out.append("{\"role\":\"user\",\"content\":[{\"text\":\"").append(q).append("\"}]}, {\"role\":\"assistant\",\"content\":[{\"text\":\"").append(a).append("\"}]}, ");
                                case "gemini" -> out.append("{\"role\":\"user\",\"parts\":[{\"text\":\"").append(q).append("\"}]}, {\"role\":\"model\",\"parts\":[{\"text\":\"").append(a).append("\"}]}, ");
                                default -> out.append("{\"role\":\"user\",\"content\":\"").append(q).append("\"}, {\"role\":\"assistant\",\"content\":\"").append(a).append("\"}, ");
                            }
                        }
                    }
                    begin(run, out.toString(), listener);
                }, listener::onFailure)), listener::onFailure);
            if (run.turns != null) run.turns.history(given, limit, loaded);
            else ml.memory().recent(given, limit, loaded);
        }
    }

    private void addMessage(Run run, Map<String, Object> body, ActionListener<String> listener) {
        if (run.turns != null) run.turns.add(body, listener);
        else ml.memory().addMessage(run.memoryId, body, listener);
    }

    private void begin(Run run, String history, ActionListener<Map<String, Object>> listener) {
        run.params.put("react".equals(run.style) ? "chat_history" : "_chat_history", history);
        if (run.memory == false || run.agui) {
            iterate(run, 1, listener);
            return;
        }
        Map<String, Object> parent = new LinkedHashMap<>();
        parent.put("input", run.question);
        parent.put("additional_info", Map.of());
        addMessage(run, parent, ActionListener.wrap(id -> {
            run.parent = id;
            iterate(run, 1, listener);
        }, listener::onFailure));
    }

    /** {@code Current date and time: <now in UTC>}, formatted with {@code format} or ISO seconds when it is blank or not a pattern. */
    static String currentDateTime(String format) {
        java.time.format.DateTimeFormatter formatter;
        try {
            formatter = format == null || format.isBlank() ? null : java.time.format.DateTimeFormatter.ofPattern(format).withZone(java.time.ZoneOffset.UTC);
        } catch (IllegalArgumentException e) {
            formatter = null;
        }
        if (formatter == null) {
            formatter = java.time.format.DateTimeFormatter.ofPattern("yyyy-MM-dd'T'HH:mm:ss'Z'").withZone(java.time.ZoneOffset.UTC);
        }
        return "Current date and time: " + formatter.format(java.time.Instant.now());
    }

    @SuppressWarnings("unchecked")
    private void iterate(Run run, int round, ActionListener<Map<String, Object>> listener) {
        call(run, run.params, ActionListener.wrap(data -> handle(run, data, round, listener), listener::onFailure));
    }

    /** One call of the model with the steps so far; its answer as the connector's response map. */
    @SuppressWarnings("unchecked")
    private void call(Run run, Map<String, String> base, ActionListener<Map<String, Object>> listener) {
        MlContextHooks.interactions(ml, run, 0, ActionListener.wrap(interactions -> predict(run, base, interactions, listener), listener::onFailure));
    }

    @SuppressWarnings("unchecked")
    private void predict(Run run, Map<String, String> base, String interactions, ActionListener<Map<String, Object>> listener) {
        Map<String, Object> call = new LinkedHashMap<>(base);
        boolean inject = Boolean.parseBoolean(String.valueOf(call.getOrDefault("inject_datetime", "false")));
        String datetime = inject ? currentDateTime(call.get("datetime_format") == null ? null : String.valueOf(call.get("datetime_format"))) : null;
        if (inject && call.containsKey("system_prompt")) {
            call.put("system_prompt", call.get("system_prompt") + "\n\n" + datetime);
        }
        call.putIfAbsent("system_prompt", inject ? "You are a helpful assistant.\n\n" + datetime : "You are a helpful assistant.");
        call.putIfAbsent("no_escape_params", "deepseek".equals(run.style) ? "_chat_history,_interactions" : NO_ESCAPE);
        call.put("_interactions", interactions);
        if ("react".equals(run.style)) {
            if (base == run.params) MlReact.prepare(run, call, datetime);
        }
        else call.put("deepseek".equals(run.style) ? "_tools" : "tool_configs", toolConfigs(run, run.style));
        MlActions.predictAsCaller(ml, null, run.modelId, Map.of("parameters", call), ActionListener.wrap(answer -> {
            Map<String, Object> first = (Map<String, Object>) ((List<?>) ((Map<String, Object>) ((List<?>) answer.get("inference_results")).get(0)).get("output")).get(0);
            listener.onResponse((Map<String, Object>) first.get("dataAsMap"));
        }, listener::onFailure));
    }

    @SuppressWarnings("unchecked")
    private void handle(Run run, Map<String, Object> data, int round, ActionListener<Map<String, Object>> listener) {
        {
            if (run.usage != null) run.usage.record(run.modelId, run.style, data);
            Reply reply = parse(run, data);
            String raw = "react".equals(run.style) ? String.valueOf(reply.message()) : MlCommons.json(data);
            if (reply.text() != null) {
                String text = reply.text();
                if (run.agui) {
                    finish(run, text, listener);
                } else {
                    trace(run, run.question, text, "LLM", ActionListener.wrap(v -> finish(run, text, listener), listener::onFailure));
                }
                return;
            }
            String name = reply.name();
            ActionListener<Void> traced = ActionListener.wrap(v -> {
                if (run.specs.containsKey(name)) run.steps.add(raw);
                if (run.specs.containsKey(name) == false) {
                    finish(run, raw, listener);
                } else if (round >= run.max) {
                    exhausted(run, listener);
                } else {
                    runTool(run, name, reply.id(), reply.arguments(), reply.message(), round, listener);
                }
            }, listener::onFailure);
            if (run.agui && run.specs.containsKey(name) == false) {
                traced.onResponse(null);
            } else {
                trace(run, run.question, raw, "LLM", traced);
            }
        }
    }

    /** The model kept asking for tools: it is asked to summarise the steps, and that is the answer. */
    private void exhausted(Run run, ActionListener<Map<String, Object>> listener) {
        String plain = "Agent reached maximum iterations (" + run.max + ") without completing the task";
        String fallback = run.lastThought == null || run.lastThought.isEmpty() || "null".equals(run.lastThought)
            ? plain : plain + ". Last thought: " + run.lastThought;
        Map<String, String> base = new LinkedHashMap<>(run.params);
        base.put("system_prompt", SUMMARY_PROMPT);
        base.put("prompt", "Question: " + run.question + "\n\nCompleted Steps:\n" + String.join("\n", run.steps));
        ActionListener<String> done = ActionListener.wrap(
            text -> {
                if (run.agui) {
                    finish(run, text, listener);
                } else {
                    trace(run, run.question, text, "LLM", ActionListener.wrap(v -> finish(run, text, listener), listener::onFailure));
                }
            },
            listener::onFailure
        );
        call(run, base, ActionListener.wrap(data -> {
            if (run.usage != null) run.usage.record(run.modelId, run.style, data);
            done.onResponse(summary(data, base.get("llm_response_filter"), plain, fallback));
        }, e -> done.onResponse(fallback)));
    }

    static String summary(Map<String, Object> data, String filter, String prefix, String fallback) {
        Object value = data.get("response");
        if (value == null && data.containsKey("output") && filter != null) {
            value = com.jayway.jsonpath.JsonPath.read(data, filter);
        }
        return value == null || value.toString().isBlank() ? fallback
            : prefix + ". Here's a summary of the steps completed so far:\n\n" + value.toString().trim();
    }

    private void afterTool(Run run, int round, ActionListener<Map<String, Object>> listener) {
        if (round + 1 >= run.max) exhausted(run, listener);
        else iterate(run, round + 2, listener);
    }

    @SuppressWarnings("unchecked")
    private void runTool(Run run, String name, String id, String arguments, Object message, int round, ActionListener<Map<String, Object>> listener) {
        Map<String, Object> spec = run.specs.get(name);
        String type = String.valueOf(spec.get("type"));
        Map<String, String> params = new LinkedHashMap<>();
        if (spec.get("parameters") instanceof Map<?, ?> p) {
            p.forEach((k, v) -> params.put(String.valueOf(k), MlAgentRunner.text(v)));
        }
        Object parsed = null;
        try {
            parsed = MlCommons.parse(arguments.getBytes(java.nio.charset.StandardCharsets.UTF_8));
        } catch (RuntimeException e) {
            parsed = null;
        }
        if (parsed instanceof Map<?, ?> m) {
            m.forEach((k, v) -> params.put(String.valueOf(k), MlAgentRunner.text(v)));
        }
        boolean prompt = "react".equals(run.style);
        String assistant = prompt ? String.valueOf(message) : MlCommons.json(message);
        if (prompt) params.putIfAbsent("input", arguments);
        if (type.equals("IndexMappingTool") && params.containsKey("index") == false) {
            trace(run, arguments, "Failed to run the tool " + name + " due to wrong input " + arguments + ".", name, ActionListener.wrap(v -> {
                run.interactions.add(assistant);
                afterTool(run, round, listener);
            }, listener::onFailure));
            return;
        }
        ActionListener<MlAgentRunner.Answer> done = ActionListener.wrap(answer -> {
            String out = MlContextHooks.tool(run, prompt ? MlAgentRunner.output(answer) : MlAgentRunner.filterOutput(params, answer));
            if (run.structured != null) run.structured.interaction(id, name, arguments, out);
            trace(run, arguments, out, name, ActionListener.wrap(v -> {
                if (prompt) MlReact.observe(run, name, id, arguments, assistant, out);
                else {
                    run.interactions.add(assistant);
                    run.interactions.add(toolResult(run, id, name, out, false));
                }
                afterTool(run, round, listener);
            }, listener::onFailure));
        }, e -> {
            String text = "Tool " + name + " failed: " + e.getMessage();
            if (run.structured != null) run.structured.interaction(id, name, arguments, text);
            trace(run, arguments, "Failed to run the tool " + name + " with the error message " + e.getMessage() + ".", name, ActionListener.wrap(v -> {
                if (prompt) MlReact.observe(run, name, id, arguments, assistant, text);
                else {
                    run.interactions.add(assistant);
                    run.interactions.add(toolResult(run, id, name, text, true));
                }
                afterTool(run, round, listener);
            }, listener::onFailure));
        });
        try {
            if (MlMcp.isTool(type)) {
                Map<String, Object> given;
                try {
                    given = MlMcp.arguments(arguments);
                } catch (IllegalArgumentException e) {
                    done.onFailure(new IllegalArgumentException("Invalid JSON format: " + e.getMessage(), e));
                    return;
                }
                tools.callMcp(run.mcp.get(name), given, done);
            } else {
                if ("QueryPlanningTool".equals(type) && run.modelId != null) {
                    params.put("agent_llm_model_id", run.modelId);
                }
                if ("WriteToScratchPadTool".equals(type) || "ReadFromScratchPadTool".equals(type)) {
                    if (run.params.containsKey(MlAgentRunner.NOTES)) params.put(MlAgentRunner.NOTES, run.params.get(MlAgentRunner.NOTES));
                    tools.tool(type, params, run.chain, ActionListener.wrap(answer -> {
                        run.params.put(MlAgentRunner.NOTES, params.get(MlAgentRunner.NOTES));
                        done.onResponse(answer);
                    }, done::onFailure));
                } else {
                    tools.tool(type, params, run.chain, done);
                }
            }
        } catch (RuntimeException e) {
            done.onFailure(e);
        }
    }

    @SuppressWarnings("unchecked")
    static Reply parse(Run run, Map<String, Object> data) {
        if ("react".equals(run.style)) return MlReact.parse(run, data);
        if ("deepseek".equals(run.style)) return MlReact.deepseek(data);
        switch (run.style) {
            case "bedrock" -> {
                if (data == null || data.get("output") instanceof Map<?, ?> == false) {
                    throw new PathNotFoundException("Missing property in path $['output']");
                }
                Map<String, Object> message = (Map<String, Object>) ((Map<String, Object>) data.get("output")).get("message");
                List<Object> content = (List<Object>) message.get("content");
                if ("tool_use".equals(data.get("stopReason"))) {
                    for (Object part : content) {
                        if (part instanceof Map<?, ?> m && m.get("toolUse") instanceof Map<?, ?> use) {
                            return new Reply(null, String.valueOf(use.get("toolUseId")), String.valueOf(use.get("name")), MlCommons.json(use.get("input")), firstCall(message, "content", "toolUse"));
                        }
                    }
                }
                return new Reply(answerText(((Map<String, Object>) content.get(0)).get("text")), null, null, null, message);
            }
            case "gemini" -> {
                if (data == null || data.get("candidates") instanceof List<?> == false) {
                    throw new PathNotFoundException("Missing property in path $['candidates']");
                }
                Map<String, Object> content = (Map<String, Object>) ((Map<String, Object>) ((List<?>) data.get("candidates")).get(0)).get("content");
                List<Object> parts = (List<Object>) content.get("parts");
                Map<String, Object> first = (Map<String, Object>) parts.get(0);
                if (first.get("text") != null) {
                    return new Reply(first.get("text").toString(), null, null, null, content);
                }
                for (Object part : parts) {
                    if (part instanceof Map<?, ?> m && m.get("functionCall") instanceof Map<?, ?> call) {
                        return new Reply(null, String.valueOf(call.get("name")), String.valueOf(call.get("name")), MlCommons.json(call.get("args")), firstCall(content, "parts", "functionCall"));
                    }
                }
                return new Reply(answerText(null), null, null, null, content);
            }
            default -> {
                if (data == null || data.get("choices") instanceof List<?> == false) {
                    throw new PathNotFoundException("Missing property in path $['choices']");
                }
                Map<String, Object> choice = (Map<String, Object>) ((List<?>) data.get("choices")).get(0);
                Map<String, Object> message = (Map<String, Object>) choice.get("message");
                if (message.get("tool_calls") instanceof List<?> l && l.isEmpty() == false && l.get(0) instanceof Map<?, ?> m) {
                    Map<String, Object> function = (Map<String, Object>) m.get("function");
                    return new Reply(null, String.valueOf(m.get("id")), String.valueOf(function.get("name")), String.valueOf(function.get("arguments")), message);
                }
                return new Reply(answerText(message.get("content")), null, null, null, message);
            }
        }
    }

    /** {@code message} keeping only the first tool call among the parts under {@code key}. */
    @SuppressWarnings("unchecked")
    private static Map<String, Object> firstCall(Map<String, Object> message, String key, String call) {
        List<Object> kept = new ArrayList<>();
        boolean seen = false;
        for (Object part : (List<Object>) message.get(key)) {
            boolean isCall = part instanceof Map<?, ?> m && m.get(call) != null;
            if (isCall && seen) {
                continue;
            }
            seen |= isCall;
            kept.add(part);
        }
        Map<String, Object> out = new LinkedHashMap<>(message);
        out.put(key, kept);
        return out;
    }

    /** The words in a model's answer on the given interface style; used by agents that ask for plain answers. */
    static String answer(String style, Map<String, Object> data) {
        Run run = new Run();
        run.style = style;
        run.params = Map.of();
        return parse(run, data).text();
    }

    static String style(String interfaceName) {
        return switch (interfaceName == null ? "" : interfaceName.strip().toLowerCase(java.util.Locale.ROOT)) {
            case "" -> "react";
            case OPENAI -> "openai";
            case BEDROCK -> "bedrock";
            case "bedrock/converse/deepseek_r1" -> "deepseek";
            case GEMINI -> "gemini";
            default -> null;
        };
    }

    private static String answerText(Object content) {
        if (content == null) {
            throw new NullPointerException("Cannot invoke \"Object.toString()\" because \"response\" is null");
        }
        return content.toString();
    }

    private static String toolResult(Run run, String id, String name, String text, boolean error) {
        String e = MlAgentRunner.escape(text);
        return switch (run.style) {
            case "deepseek" -> {
                String result = MlCommons.json(Map.of("tool_call_id", id, "tool_result", Map.of("text", text)));
                yield MlCommons.json(Map.of("role", "user", "content", List.of(Map.of("text", result))));
            }
            case "bedrock" -> "{\"role\":\"user\",\"content\":[{\"toolResult\":{\"content\":[{\"text\":\"" + e + "\"}]," + (error ? "" : "\"status\":null,") + "\"toolUseId\":\"" + MlAgentRunner.escape(id) + "\"}}]}";
            case "gemini" -> "{\"role\":\"user\",\"parts\":[{\"functionResponse\":{\"name\":\"" + MlAgentRunner.escape(name) + "\",\"response\":{\"text\":\"" + e + "\"}}}]}";
            default -> error
                ? "{\"role\":\"tool\",\"tool_call_id\":\"" + MlAgentRunner.escape(id) + "\",\"content\":\"" + e + "\"}"
                : "{\"tool_call_id\":\"" + MlAgentRunner.escape(id) + "\",\"content\":\"" + e + "\",\"role\":\"tool\"}";
        };
    }

    /** The {@code tool_configs} parameter: every tool as the model's function list wants it. */
    private String toolConfigs(Run run, String style) {
        List<String> entries = new ArrayList<>();
        for (Map.Entry<String, Map<String, Object>> e : run.specs.entrySet()) {
            Map<String, Object> spec = e.getValue();
            String type = String.valueOf(spec.get("type"));
            Map<String, Object> entry = null;
            for (Map<String, Object> t : MlAgents.tools()) {
                if (type.equals(t.get("name"))) {
                    entry = t;
                }
            }
            String description = MlAgentRunner.escape(spec.get("description") != null ? String.valueOf(spec.get("description")) : entry == null ? "" : String.valueOf(entry.get("description")));
            String name = MlAgentRunner.escape(e.getKey());
            Map<?, ?> attributes = spec.get("attributes") instanceof Map<?, ?> own ? own
                : entry != null && entry.get("attributes") instanceof Map<?, ?> a ? a : Map.of();
            Object given = attributes.get("input_schema");
            switch (style) {
                case "bedrock", "deepseek" -> entries.add(
                    "{\"toolSpec\":{\"name\":\"" + name + "\",\"description\":\"" + description + "\",\"inputSchema\": {\"json\": "
                        + (given == null ? "${tool.attributes.input_schema}" : given) + " } }}"
                );
                case "gemini" -> entries.add(
                    "{\"name\":\"" + name + "\",\"description\":\"" + description + "\",\"parameters\":"
                        + (given == null ? "${tool.attributes.input_schema_cleaned}" : cleaned(String.valueOf(given))) + "}"
                );
                default -> entries.add(
                    "{\"type\": \"function\", \"function\": { \"name\": \"" + name + "\", \"description\": \"" + description + "\", \"parameters\": "
                        + (given == null ? "${tool.attributes.input_schema}" : given) + ", \"strict\": " + (attributes.get("strict") instanceof Boolean b && b) + " } }"
                );
            }
        }
        return switch (style) {
            case "deepseek" -> String.join(", ", entries);
            case "bedrock" -> ", \"toolConfig\": {\"tools\": [" + String.join(", ", entries) + "]}";
            case "gemini" -> ", \"tools\": [{\"functionDeclarations\": [" + String.join(", ", entries) + "]}], \"toolConfig\": {\"functionCallingConfig\": {\"mode\": \"AUTO\"}}";
            default -> ", \"tools\": [" + String.join(", ", entries) + "], \"parallel_tool_calls\": false";
        };
    }

    /** A tool's input schema without the keys Gemini's API refuses. */
    private static String cleaned(String schema) {
        return MlCommons.json(strip(MlCommons.parse(schema.getBytes(java.nio.charset.StandardCharsets.UTF_8))));
    }

    private static Object strip(Object v) {
        if (v instanceof Map<?, ?> m) {
            Map<String, Object> out = new LinkedHashMap<>();
            m.forEach((k, x) -> {
                if ("additionalProperties".equals(k) == false) {
                    out.put(String.valueOf(k), strip(x));
                }
            });
            return out;
        }
        if (v instanceof List<?> l) {
            List<Object> out = new ArrayList<>();
            l.forEach(x -> out.add(strip(x)));
            return out;
        }
        return v;
    }

    private void trace(Run run, String input, String response, String origin, ActionListener<Void> next) {
        if (!"LLM".equals(origin)) run.steps.add(response);
        if (!run.memory || run.structured != null || Boolean.parseBoolean(run.params.get("disable_trace"))) {
            next.onResponse(null);
            return;
        }
        Map<String, Object> body = new LinkedHashMap<>();
        body.put("input", input);
        body.put("response", response);
        body.put("origin", origin);
        if (run.agui == false) {
            body.put("parent_message_id", run.parent);
            body.put("trace_number", ++run.trace);
        }
        addMessage(run, body, ActionListener.wrap(id -> next.onResponse(null), next::onFailure));
    }

    private void finish(Run run, String text, ActionListener<Map<String, Object>> listener) {
        Runnable reply = () -> {
            List<Map<String, Object>> output = new ArrayList<>();
            if (run.memory) {
                output.add(Map.of("name", "memory_id", "result", run.memoryId));
                if (!run.agui && run.structured == null) {
                    output.add(Map.of("name", "parent_interaction_id", "result", run.parent));
                }
            }
            Map<String, Object> data = new LinkedHashMap<>();
            data.put("additional_info", Map.of());
            data.put("response", text);
            Map<String, Object> response = new LinkedHashMap<>();
            response.put("name", "response");
            response.put("dataAsMap", data);
            if (run.verbose) {
                for (String step : run.steps) output.add(Map.of("name", "response", "result", step));
                output.add(Map.of("name", "response", "result", text));
            } else {
                output.add(response);
            }
            if (run.reportUsage) run.usage.respond(ml, output, listener);
            else listener.onResponse(Map.of("inference_results", List.of(Map.of("output", output))));
        };
        if (run.turns != null) {
            run.turns.finish(text, ActionListener.wrap(ignored -> reply.run(), listener::onFailure));
            return;
        }
        if (run.structured != null) {
            run.structured.complete(text, reply);
            return;
        }
        if (run.memory == false) {
            reply.run();
            return;
        }
        if (run.agui) {
            Map<String, Object> last = new LinkedHashMap<>();
            last.put("input", run.question);
            last.put("response", text);
            ml.memory().addMessage(run.memoryId, last, ActionListener.wrap(id -> reply.run(), listener::onFailure));
            return;
        }
        Map<String, Object> update = new LinkedHashMap<>();
        update.put("response", text);
        update.put("additional_info", Map.of());
        ml.memory().updateMessage(run.parent, update, ActionListener.wrap(r -> reply.run(), listener::onFailure));
    }
}
