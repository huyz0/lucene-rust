/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.List;
import java.util.Map;
import java.util.Objects;
import org.opensearch.common.io.stream.BytesStreamOutput;
import org.opensearch.common.xcontent.json.JsonXContent;
import org.opensearch.core.xcontent.DeprecationHandler;
import org.opensearch.core.xcontent.NamedXContentRegistry;
import org.opensearch.ml.common.FunctionName;
import org.opensearch.ml.common.input.execute.agent.AgentMLInput;
import org.opensearch.ml.common.transport.execute.MLExecuteTaskRequest;
import org.opensearch.ml.common.transport.execute.MLExecuteTaskResponse;

/** Use 3.9's real task writer and response reader, independently of worker selection. */
public final class MlExecuteWireCheck {
    private static void equal(Object expected, Object actual) {
        if (!Objects.equals(expected, actual)) throw new AssertionError(expected + " != " + actual);
    }

    private static void request(Map<String, Object> body) throws Exception {
        String json = MlCommons.json(body);
        try (var parser = JsonXContent.jsonXContent.createParser(NamedXContentRegistry.EMPTY, DeprecationHandler.IGNORE_DEPRECATIONS, json);
             var out = new BytesStreamOutput()) {
            parser.nextToken();
            var input = new AgentMLInput(parser, FunctionName.AGENT);
            input.setAgentId("agent");
            new MLExecuteTaskRequest(FunctionName.AGENT, input, false).writeTo(out);
            try (var stream = out.bytes().streamInput()) {
                var decoded = new MlExecuteWire.Request(stream);
                equal("agent", decoded.agent.param("agent_id"));
                equal(body, decoded.agent.json());
                equal(0, stream.available());
                try (var reverse = new BytesStreamOutput(); var echoed = new BytesStreamOutput()) {
                    decoded.writeTo(reverse);
                    try (var inputStream = reverse.bytes().streamInput()) {
                        var task = new MLExecuteTaskRequest(inputStream);
                        equal(FunctionName.AGENT, task.getFunctionName());
                        equal(0, inputStream.available());
                        task.writeTo(echoed);
                    }
                    try (var back = echoed.bytes().streamInput()) {
                        equal(body, new MlExecuteWire.Request(back).agent.json());
                        equal(0, back.available());
                    }
                }
            }
        }
    }

    private static void response(Map<String, Object> body) throws Exception {
        try (var out = new BytesStreamOutput()) {
            new MlExecuteWire.Result(body).writeTo(out);
            try (var stream = out.bytes().streamInput(); var builder = JsonXContent.contentBuilder()) {
                var stock = new MLExecuteTaskResponse(stream);
                equal(FunctionName.AGENT, stock.getFunctionName());
                try (var reverse = new BytesStreamOutput()) {
                    stock.writeTo(reverse);
                    try (var back = reverse.bytes().streamInput()) {
                        equal(body, new MlExecuteWire.Result(back).answer);
                        equal(0, back.available());
                    }
                }
                stock.toXContent(builder, org.opensearch.core.xcontent.ToXContent.EMPTY_PARAMS);
                equal(body, MlCommons.parse(org.opensearch.core.common.bytes.BytesReference.toBytes(
                    org.opensearch.core.common.bytes.BytesReference.bytes(builder))));
                equal(0, stream.available());
            }
        }
    }

    public static void main(String[] args) throws Exception {
        request(Map.of("parameters", Map.of("question", "hello")));
        request(Map.of("input", "question", "parameters", Map.of("memory_id", "session")));
        var blocks = List.of(Map.of("type", "text", "text", "hi"),
            Map.of("type", "document", "source", Map.of("type", "BASE64", "format", "pdf", "data", "YWJj")),
            Map.of("type", "video", "source", Map.of("type", "URL", "format", "mp4", "data", "s3://example/file")));
        request(Map.of("input", blocks));
        request(Map.of("input", List.of(Map.of("role", "user", "content", blocks))));
        var call = Map.of("type", "function", "id", "old", "function", Map.of("name", "ListIndexTool", "arguments", "{}"));
        request(Map.of("input", List.of(
            Map.of("role", "assistant", "content", List.of(Map.of("type", "text", "text", "inspect")), "toolCalls", List.of(call)),
            Map.of("role", "tool", "toolCallId", "old", "content", List.of(Map.of("type", "text", "text", "example"))))));
        response(Map.of("stop_reason", "end_turn", "memory_id", "session", "metrics", Map.of("total_usage", Map.of("inputTokens", 3)),
            "message", Map.of("role", "assistant", "content", List.of(Map.of("text", "ok")))));
        response(Map.of("task_id", "task", "status", "RUNNING"));
        response(Map.of("inference_results", List.of(Map.of("output", List.of(Map.of("name", "response", "result", "ok"))))));
        System.out.println("Stock agent requests and responses matched");
    }
}
