/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;

import org.opensearch.ml.common.connector.ConnectorAction;
import org.opensearch.ml.common.connector.ConnectorAction.ActionType;
import org.opensearch.ml.common.connector.HttpConnector;
import org.opensearch.ml.common.utils.ToolUtils;
import org.opensearch.ml.engine.algorithms.remote.ConnectorUtils;

/** Compare provider templates with the bundled ML Commons classes without sending HTTP. */
public final class MlBatchProviderCheck {
    private static void check(Object expected, Object actual) {
        if (!Objects.equals(expected, actual)) throw new AssertionError(expected + " != " + actual);
    }

    public static void main(String[] args) {
        for (String path : List.of("sagemaker/CreateTransformJob", "openai/v1/batches", "cohere/batches",
                "bedrock/model-invocation-job", "aiplatform/v1/projects/demo", "aiplatform/v1beta2/projects/demo",
                "aiplatform/v2/other", "other/jobs")) {
            String template = "https://example.invalid/${parameters.route}";
            var headers = Map.of("content-type", "application/json");
            var parameters = Map.of("route", path);
            var submit = ConnectorAction.builder().actionType(ActionType.BATCH_PREDICT).method("POST")
                .url(template).headers(headers).requestBody("{}").build();
            var stock = HttpConnector.builder().protocol("http").parameters(parameters).actions(List.of(submit)).build();
            var source = Map.of("parameters", parameters,
                "actions", List.of(Map.of("action_type", "batch_predict", "url", template, "headers", headers)));
            for (boolean cancel : List.of(false, true)) {
                ActionType type = cancel ? ActionType.CANCEL_BATCH_PREDICT : ActionType.BATCH_PREDICT_STATUS;
                ConnectorAction expected;
                try {
                    expected = ConnectorUtils.createConnectorAction(stock, type);
                } catch (IllegalArgumentException | UnsupportedOperationException error) {
                    try {
                        MlBatchProvider.connector(source, cancel);
                        throw new AssertionError("accepted " + path);
                    } catch (RuntimeException actual) {
                        check(error.getClass(), actual.getClass());
                        check(error.getMessage(), actual.getMessage());
                    }
                    continue;
                }
                var derived = MlBatchProvider.connector(source, cancel);
                var actual = (Map<?, ?>) ((List<?>) derived.get("actions")).getLast();
                check(expected.getMethod(), actual.get("method"));
                check(expected.getUrl(), actual.get("url"));
                check(expected.getHeaders(), actual.get("headers"));
                check(expected.getRequestBody(), actual.get("request_body"));
                check(type.name(), actual.get("action_type").toString().toUpperCase(java.util.Locale.ROOT));
                check(1, ((List<?>) source.get("actions")).size());
            }
        }
        for (String name : List.of("id", "projects/1/locations/west/batchPredictionJobs/2")) {
            var params = new LinkedHashMap<>(Map.of("name", name, "no_escape_params", "other"));
            var actual = MlBatchProvider.parameters(new LinkedHashMap<>(params));
            ToolUtils.markResourcePathNameNoEscape(params);
            check(params, actual);
        }
        check("job", MlBatchProvider.parameters(Map.of("TransformJobArn", "test/job")).get("TransformJobName"));
        check("override", MlBatchProvider.parameters(Map.of("TransformJobArn", "test/job", "TransformJobName", "override"))
            .get("TransformJobName"));
        System.out.println("Batch provider templates and job parameters matched stock");
    }
}
