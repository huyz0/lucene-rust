/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import org.opensearch.action.ActionRequest;
import org.opensearch.action.ActionRequestValidationException;
import org.opensearch.action.ActionType;
import org.opensearch.action.support.ActionFilters;
import org.opensearch.action.support.HandledTransportAction;
import org.opensearch.common.inject.Inject;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.action.ActionResponse;
import org.opensearch.core.common.io.stream.StreamInput;
import org.opensearch.core.common.io.stream.StreamOutput;
import org.opensearch.tasks.Task;
import org.opensearch.transport.TransportService;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/** MLExecuteTaskAction for stock 3.9 coordinators and workers. The agent action still runs as the caller. */
public final class MlExecuteWire extends HandledTransportAction<MlExecuteWire.Request, MlExecuteWire.Result> {
    static final class Execute extends ActionType<Result> {
        static final Execute INSTANCE = new Execute();

        private Execute() {
            super(MlActions.ML + "execute", Result::new);
        }
    }

    @Inject
    public MlExecuteWire(TransportService transport, ActionFilters filters) {
        super(Execute.INSTANCE.name(), transport, filters, Request::new);
    }

    @Override
    protected void doExecute(Task task, Request request, ActionListener<Result> listener) {
        MlCommons.get().client().execute(MlActions.EXECUTE_AGENT, request.agent,
            ActionListener.wrap(response -> listener.onResponse(new Result(MlCommons.parse(response.json))), listener::onFailure));
    }

    static final class Request extends ActionRequest {
        final MlActions.Request agent;

        Request(MlActions.Request agent) {
            this.agent = agent;
        }

        Request(StreamInput in) throws IOException {
            super(in);
            in.readString(); // MLTaskRequest.requestID
            in.readBoolean(); // dispatchTask, already on the selected worker
            requireAgent(in);
            requireAgent(in); // AgentMLInput extends MLInput
            if (in.readBoolean()) throw new IOException("Unexpected agent algorithm parameters");
            Map<String, Object> body = new LinkedHashMap<>();
            if (in.readBoolean()) {
                if (in.readVInt() != MlStockWire.INPUT_TYPES.indexOf("REMOTE")) throw new IOException("Expected REMOTE agent dataset");
                if (in.readBoolean()) body.put("parameters", in.readMap(StreamInput::readString, StreamInput::readOptionalString));
                if (in.readBoolean()) in.readVInt();
                if (in.readBoolean()) in.readMap(StreamInput::readString, StreamInput::readString);
            }
            in.readInt(); // version
            if (in.readBoolean()) in.readVInt(); // caller algorithm
            String id = in.readString();
            String tenant = in.readOptionalString();
            if (tenant != null && !tenant.isEmpty()) throw new IOException("Tenant-scoped agent execution is unsupported");
            boolean async = Boolean.TRUE.equals(in.readOptionalBoolean());
            if (in.readBoolean()) {
                Object value = switch (in.readString()) {
                    case "TEXT" -> in.readString();
                    case "CONTENT_BLOCKS" -> blocks(in);
                    case "MESSAGES" -> messages(in);
                    default -> throw new IOException("Unknown agent input");
                };
                body.put("input", value);
            }
            agent = new MlActions.Request(Map.of("agent_id", id, "async", Boolean.toString(async)),
                MlCommons.json(body).getBytes(StandardCharsets.UTF_8));
            agent.assigned = true;
        }

        @Override
        public ActionRequestValidationException validate() {
            return null;
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            super.writeTo(out);
            out.writeString(org.opensearch.common.UUIDs.base64UUID());
            out.writeBoolean(false);
            out.writeVInt(MlStockWire.FUNCTIONS.indexOf("AGENT"));
            out.writeVInt(MlStockWire.FUNCTIONS.indexOf("AGENT"));
            out.writeBoolean(false); // algorithm parameters
            Map<String, Object> body = agent.json();
            Map<String, String> params = MlAgents.strings(body.get("parameters"));
            out.writeBoolean(params != null);
            if (params != null) {
                out.writeVInt(MlStockWire.INPUT_TYPES.indexOf("REMOTE"));
                out.writeBoolean(true);
                out.writeMap(params, StreamOutput::writeString, StreamOutput::writeOptionalString);
                out.writeBoolean(false); // action override
                out.writeBoolean(false); // dead-letter queue
            }
            out.writeInt(1);
            out.writeBoolean(false); // caller algorithm
            out.writeString(agent.param("agent_id"));
            out.writeOptionalString(null);
            out.writeOptionalBoolean(Boolean.parseBoolean(agent.param("async")));
            Object value = body.get("input");
            out.writeBoolean(value != null);
            if (value instanceof String text) {
                out.writeString("TEXT");
                out.writeString(text);
            } else if (value instanceof List<?> items && !items.isEmpty()) {
                if (object(items.getFirst()).containsKey("role")) {
                    out.writeString("MESSAGES");
                    out.writeInt(items.size());
                    for (Object item : items) writeMessage(out, object(item));
                } else {
                    out.writeString("CONTENT_BLOCKS");
                    writeBlocks(out, items);
                }
            } else if (value != null) {
                throw new IllegalArgumentException("Invalid agent input");
            }
        }
    }

    private static Map<?, ?> object(Object value) {
        if (value instanceof Map<?, ?> map) return map;
        throw new IllegalArgumentException("Expected an agent input object");
    }

    private static String required(Map<?, ?> map, String key) {
        if (map.get(key) instanceof String value) return value;
        throw new IllegalArgumentException("Missing agent input field " + key);
    }

    private static void writeMessage(StreamOutput out, Map<?, ?> message) throws IOException {
        out.writeString(required(message, "role"));
        if (!(message.get("content") instanceof List<?> content)) throw new IllegalArgumentException("Invalid message content");
        writeBlocks(out, content);
        if (message.get("toolCalls") instanceof List<?> calls) {
            out.writeBoolean(true);
            out.writeInt(calls.size());
            for (Object item : calls) {
                var call = object(item);
                out.writeString(required(call, "id"));
                out.writeString(call.get("type") instanceof String type ? type : "function");
                var function = object(call.get("function"));
                out.writeString(required(function, "name"));
                out.writeString(required(function, "arguments"));
            }
        } else out.writeBoolean(false);
        out.writeOptionalString((String) message.get("toolCallId"));
    }

    private static void writeBlocks(StreamOutput out, List<?> blocks) throws IOException {
        out.writeInt(blocks.size());
        for (Object item : blocks) {
            var block = object(item);
            String kind = required(block, "type").toUpperCase(Locale.ROOT);
            out.writeString(kind);
            switch (kind) {
                case "TEXT" -> out.writeString(required(block, "text"));
                case "IMAGE", "VIDEO", "DOCUMENT" -> {
                    var source = object(block.get("source"));
                    out.writeString(required(source, "type").toUpperCase(Locale.ROOT));
                    out.writeString(required(source, "format"));
                    out.writeString(required(source, "data"));
                }
                default -> throw new IllegalArgumentException("Unknown agent content type " + kind);
            }
        }
    }

    private static void requireAgent(StreamInput in) throws IOException {
        if (in.readVInt() != MlStockWire.FUNCTIONS.indexOf("AGENT")) throw new IOException("Expected AGENT task");
    }

    private static int count(StreamInput in) throws IOException {
        int n = in.readInt();
        if (n < 0) throw new IOException("Negative input count");
        return n;
    }

    private static List<Object> blocks(StreamInput in) throws IOException {
        var result = new ArrayList<>();
        for (int n = count(in); n > 0; n--) {
            String kind = in.readString().toLowerCase(Locale.ROOT);
            switch (kind) {
                case "text" -> result.add(Map.of("type", kind, "text", in.readString()));
                case "image", "video", "document" -> result.add(Map.of("type", kind, "source",
                    Map.of("type", in.readString(), "format", in.readString(), "data", in.readString())));
                default -> throw new IOException("Unknown content block");
            }
        }
        return result;
    }

    private static List<Object> messages(StreamInput in) throws IOException {
        var messages = new ArrayList<>();
        for (int n = count(in); n > 0; n--) {
            Map<String, Object> message = new LinkedHashMap<>();
            message.put("role", in.readString());
            message.put("content", blocks(in));
            if (in.readBoolean()) {
                var calls = new ArrayList<>();
                for (int i = count(in); i > 0; i--) {
                    calls.add(Map.of("id", in.readString(), "type", in.readString(),
                        "function", Map.of("name", in.readString(), "arguments", in.readString())));
                }
                message.put("toolCalls", calls);
            }
            if (in.readBoolean()) message.put("toolCallId", in.readString());
            messages.add(message);
        }
        return messages;
    }

    static final class Result extends ActionResponse {
        final Map<String, Object> answer;

        Result(StreamInput in) throws IOException {
            super(in);
            requireAgent(in);
            if (!in.readBoolean()) throw new IOException("Missing agent result");
            int type = in.readVInt();
            if (type == MlStockWire.OUTPUT_TYPES.indexOf("MODEL_TENSOR")) {
                answer = MlStockWire.readTensors(in);
                return;
            }
            answer = new LinkedHashMap<>();
            if (type == MlStockWire.OUTPUT_TYPES.indexOf("ML_TASK_OUTPUT")) {
                put("task_id", in.readOptionalString());
                put("status", in.readOptionalString());
                if (in.readBoolean()) answer.put("response", in.readMap(StreamInput::readString, StreamInput::readGenericValue));
            } else if (type == MlStockWire.OUTPUT_TYPES.indexOf("AGENT_V2")) {
                put("stop_reason", in.readOptionalString());
                String json = in.readOptionalString();
                if (json != null) {
                    var message = MlCommons.parse(json.getBytes(StandardCharsets.UTF_8));
                    Map<String, Object> result = new LinkedHashMap<>();
                    if (message.get("role") != null) result.put("role", message.get("role"));
                    if (message.get("content") instanceof List<?> blocks && !blocks.isEmpty()) {
                        result.put("content", blocks.stream().map(MlExecuteWire::object)
                            .map(block -> block.get("text") == null ? Map.of() : Map.of("text", block.get("text"))).toList());
                    }
                    answer.put("message", result);
                }
                put("memory_id", in.readOptionalString());
                if (in.readBoolean()) answer.put("metrics", in.readMap());
            } else throw new IOException("Unsupported agent result " + type);
        }

        private void put(String key, String value) {
            if (value != null) answer.put(key, value);
        }

        Result(Map<String, Object> answer) {
            this.answer = answer;
        }

        @Override
        @SuppressWarnings("unchecked")
        public void writeTo(StreamOutput out) throws IOException {
            out.writeVInt(MlStockWire.FUNCTIONS.indexOf("AGENT"));
            out.writeBoolean(true);
            if (answer.containsKey("stop_reason")) {
                out.writeVInt(MlStockWire.OUTPUT_TYPES.indexOf("AGENT_V2"));
                out.writeOptionalString((String) answer.get("stop_reason"));
                Object message = answer.get("message");
                out.writeOptionalString(message == null ? null : MlCommons.json(message));
                out.writeOptionalString((String) answer.get("memory_id"));
                Map<String, Object> metrics = (Map<String, Object>) answer.get("metrics");
                out.writeBoolean(metrics != null && !metrics.isEmpty());
                if (metrics != null && !metrics.isEmpty()) out.writeMap(metrics);
            } else if (answer.containsKey("task_id")) {
                out.writeVInt(MlStockWire.OUTPUT_TYPES.indexOf("ML_TASK_OUTPUT"));
                out.writeOptionalString((String) answer.get("task_id"));
                out.writeOptionalString((String) answer.get("status"));
                out.writeBoolean(false);
            } else {
                MlStockWire.writeResponse(out, answer);
            }
        }
    }
}
