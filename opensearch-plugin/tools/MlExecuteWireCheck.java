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
        request(body, null);
        request(body, "blue");
    }

    private static void request(Map<String, Object> body, String tenant) throws Exception {
        String json = MlCommons.json(body);
        try (var parser = JsonXContent.jsonXContent.createParser(NamedXContentRegistry.EMPTY, DeprecationHandler.IGNORE_DEPRECATIONS, json);
             var out = new BytesStreamOutput()) {
            parser.nextToken();
            var input = new AgentMLInput(parser, FunctionName.AGENT);
            input.setAgentId("agent");
            input.setTenantId(tenant);
            new MLExecuteTaskRequest(FunctionName.AGENT, input, false).writeTo(out);
            try (var stream = out.bytes().streamInput()) {
                var decoded = new MlExecuteWire.Request(stream);
                equal("agent", decoded.agent.param("agent_id"));
                equal(tenant, decoded.agent.tenant);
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
                        var roundTrip = new MlExecuteWire.Request(back).agent;
                        equal(body, roundTrip.json());
                        equal(tenant, roundTrip.tenant);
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

    private static void training(String function, Map<String, Object> parameters) throws Exception {
        var types = List.of("SHORT", "LONG", "INTEGER", "FLOAT", "DOUBLE", "BOOLEAN", "STRING");
        var values = List.of(1, 12345678901L, 4, 1.5, 2.5, true, "label");
        var columns = types.stream().map(t -> Map.of("name", "col" + t, "column_type", t)).toList();
        var cells = java.util.stream.IntStream.range(0, types.size())
            .mapToObj(i -> Map.of("column_type", types.get(i), "value", values.get(i))).toList();
        var frame = Map.of("column_metas", columns, "rows", List.of(Map.of("values", cells)));
        var body = Map.of("parameters", parameters, "input_data", frame);
        var request = new MlActions.Request(Map.of("algorithm", function, "async", "true"), MlActions.Response.of(body).json).asTraining();
        try (var out = new BytesStreamOutput(); var echoed = new BytesStreamOutput()) {
            request.writeTo(out);
            try (var stream = out.bytes().streamInput()) {
                var stock = new org.opensearch.ml.common.transport.training.MLTrainingTaskRequest(stream);
                equal(0, stream.available());
                equal(FunctionName.valueOf(function), stock.getMlInput().getAlgorithm());
                equal(true, stock.isAsync());
                stock.writeTo(echoed);
            }
            try (var in = echoed.bytes().streamInput()) {
                var decoded = MlActions.Request.readTraining(in);
                equal(0, in.available());
                equal(true, decoded.assigned);
                equal(request.json(), decoded.json());
            }
        }
    }

    private static void localModels() throws Exception {
        training("KMEANS", Map.of("centroids", 2, "distance_type", "L1", "iterations", 11));
        training("AD_LIBSVM", Map.of("kernel", "RBF", "gamma", 1.2, "nu", 0.7, "degree", 3));
        training("RCF_SUMMARIZE", Map.of("distance_type", "L2", "parallel", false, "phase1_reassign", true, "max_k", 4));
        training("FIT_RCF", Map.of("number_of_trees", 50, "time_field", "timestamp", "time_decay", 0.01));
        training("BATCH_RCF", Map.of("training_data_size", 10, "anomaly_score_threshold", 0.7));
        for (String regression : List.of("LINEAR_REGRESSION", "LOGISTIC_REGRESSION")) {
            training(regression, Map.of("target", "label", "optimiser", "ADAM", "momentum_type", "NESTEROV",
                "epsilon", 0.001, "learning_rate", 0.02, "momentum_factor", 0.3, "seed", 7));
        }
        Map<String, Object> pair = Map.of("question", "q", "context", "a b c");
        var qa = new MlActions.Request(Map.of("model_id", "span"), MlActions.Response.of(pair).json, "QUESTION_ANSWERING", null);
        try (var out = new BytesStreamOutput(); var echoed = new BytesStreamOutput()) {
            qa.writeTo(out);
            try (var stream = out.bytes().streamInput()) {
                new org.opensearch.ml.common.transport.prediction.MLPredictionTaskRequest(stream).writeTo(echoed);
                equal(0, stream.available());
            }
            try (var stream = echoed.bytes().streamInput()) {
                equal(pair, new MlActions.Request(stream, true).json());
                equal(0, stream.available());
            }
        }
    }

    private static void batch() throws Exception {
        var queue = Map.of("bucket", "test.bucket", "region", "us-east-1");
        var body = Map.of("parameters", Map.of("TransformJobName", "job"), "dlq", queue);
        var params = Map.of("action_type", "batch_predict", "model_id", "batch");
        var request = new MlActions.Request(params, MlActions.Response.of(body).json, "REMOTE", null);
        try (var out = new BytesStreamOutput(); var echoed = new BytesStreamOutput()) {
            request.writeTo(out);
            try (var stream = out.bytes().streamInput()) {
                var stock = new org.opensearch.ml.common.transport.prediction.MLPredictionTaskRequest(stream);
                var data = (org.opensearch.ml.common.dataset.remote.RemoteInferenceInputDataSet) stock.getMlInput().getInputDataset();
                equal("BATCH_PREDICT", data.getActionType().name());
                equal(queue, data.getDlq());
                equal(0, stream.available());
                stock.writeTo(echoed);
            }
            try (var stream = echoed.bytes().streamInput()) {
                var decoded = new MlActions.Request(stream, true);
                equal("batch_predict", decoded.param("action_type"));
                equal(body, decoded.json());
                equal(0, stream.available());
            }
        }
        var job = Map.of("TransformJobArn", "local/job", "dlq", queue);
        var response = Map.of("task_id", "t", "status", "CREATED", "remote_job", job);
        try (var out = new BytesStreamOutput(); var echoed = new BytesStreamOutput()) {
            MlActions.Response.of(response).asStockPredict().writeTo(out);
            try (var stream = out.bytes().streamInput()) {
                var stock = new org.opensearch.ml.common.transport.MLTaskResponse(stream);
                var prediction = (org.opensearch.ml.common.output.MLPredictionOutput) stock.getOutput();
                equal(job, prediction.getRemoteJob());
                equal(0, stream.available());
                stock.writeTo(echoed);
            }
            try (var stream = echoed.bytes().streamInput()) {
                equal(response, MlStockWire.readResponse(stream));
                equal(0, stream.available());
            }
        }
    }

    public static void main(String[] args) throws Exception {
        localModels();
        batch();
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
