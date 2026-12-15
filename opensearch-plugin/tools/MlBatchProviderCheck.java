/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;

import org.opensearch.common.settings.Settings;
import org.opensearch.ml.common.settings.MLCommonsSettings;
import org.opensearch.ml.common.connector.BatchJobStatusMapping;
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

    private static void states() {
        var fields = MLCommonsSettings.ML_COMMONS_REMOTE_JOB_STATUS_FIELD.get(Settings.EMPTY);
        var patterns = Map.of(
            "CANCELLING", MLCommonsSettings.ML_COMMONS_REMOTE_JOB_STATUS_CANCELLING_REGEX.get(Settings.EMPTY),
            "CANCELLED", MLCommonsSettings.ML_COMMONS_REMOTE_JOB_STATUS_CANCELLED_REGEX.get(Settings.EMPTY),
            "COMPLETED", MLCommonsSettings.ML_COMMONS_REMOTE_JOB_STATUS_COMPLETED_REGEX.get(Settings.EMPTY),
            "EXPIRED", MLCommonsSettings.ML_COMMONS_REMOTE_JOB_STATUS_EXPIRED_REGEX.get(Settings.EMPTY),
            "FAILED", MLCommonsSettings.ML_COMMONS_REMOTE_JOB_STATUS_FAILED_REGEX.get(Settings.EMPTY));
        var job = new LinkedHashMap<String, Object>();
        job.put("id", "request-1");
        for (var step : List.of("Running", "Stopping", "Stopped", "PartiallyCompleted", "TIMEOUT", "Failed")) {
            job.put("status", step);
            String expected = switch (step) {
                case "Stopping" -> "CANCELLING";
                case "Stopped" -> "CANCELLED";
                case "PartiallyCompleted" -> "COMPLETED";
                case "TIMEOUT" -> "EXPIRED";
                default -> step.toUpperCase(java.util.Locale.ROOT);
            };
            check(expected, MlBatchProvider.defaultState(job, "RUNNING", fields, patterns));
        }
        job.put("TransformJobStatus", "Completed");
        check("COMPLETED", MlBatchProvider.defaultState(job, "RUNNING", fields, patterns));
        var table = Map.of("DONE", "COMPLETED", "ABORT", "CANCELLED");
        var stock = new BatchJobStatusMapping("state", table);
        var mapping = MlBatchProvider.mapping(Map.of("field_name", "state", "mapping", table));
        for (String phase : List.of("DONE", "ABORT", "UNKNOWN")) {
            job.put("state", phase);
            String expected = stock.getMapping().getOrDefault(job.get(stock.getFieldName()), "RUNNING");
            check(expected, MlBatchProvider.state(Map.of("batch_job_status", mapping), job, "RUNNING", () -> {
                throw new AssertionError("Connector mapping must take precedence over cluster settings");
            }));
        }
        for (String invalid : List.of("", "done", "SUCCEEDED")) {
            var bad = Map.of("DONE", invalid);
            try {
                new BatchJobStatusMapping("state", bad);
                throw new AssertionError(invalid);
            } catch (IllegalArgumentException expected) {
                try {
                    MlBatchProvider.mapping(Map.of("field_name", "state", "mapping", bad));
                    throw new AssertionError(invalid);
                } catch (IllegalArgumentException actual) {
                    check(expected.getMessage(), actual.getMessage());
                }
            }
        }
    }

    /** Sign one synthetic failure at a fixed instant with the bundled S3 SDK. */
    private static void failureSignature() {
        var builder = software.amazon.awssdk.auth.signer.params.AwsS3V4SignerParams.builder();
        builder.enablePayloadSigning(true).enableChunkedEncoding(false);
        builder.doubleUrlEncode(false).normalizePath(false)
            .awsCredentials(software.amazon.awssdk.auth.credentials.AwsSessionCredentials.create("AKIDEXAMPLE", "example-secret", "example-session"))
            .signingName("s3").signingRegion(software.amazon.awssdk.regions.Region.US_EAST_1)
            .signingClockOverride(java.time.Clock.fixed(java.time.Instant.parse("2026-11-11T02:29:22Z"), java.time.ZoneOffset.UTC));
        var request = software.amazon.awssdk.http.SdkHttpFullRequest.builder()
            .method(software.amazon.awssdk.http.SdkHttpMethod.PUT)
            .uri(java.net.URI.create("https://s3.us-east-1.amazonaws.com/test.bucket/BatchJobFailure_group//job%20%23%3F"))
            .putHeader("Content-Type", "text/plain; charset=UTF-8")
            .contentStreamProvider(() -> new java.io.ByteArrayInputStream("{status=Failed}".getBytes(java.nio.charset.StandardCharsets.UTF_8)))
            .build();
        var signed = software.amazon.awssdk.auth.signer.AwsS3V4Signer.create().sign(request, builder.build());
        check("AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20261111/us-east-1/s3/aws4_request, SignedHeaders=content-type;host;x-amz-content-sha256;x-amz-date;x-amz-security-token, Signature=26e39fecfdfae20bc377402390d1e3963a9529b92ea7c7a3cf9e114130417389", signed.firstMatchingHeader("Authorization").orElseThrow());
    }

    public static void main(String[] args) {
        failureSignature();
        states();
        String cancelAction = "cancel_batch_predict";
        check(Map.of(), MlBatchProvider.result(cancelAction, Map.of("inference_results", List.of(Map.of("status_code", 200)))));
        for (int status : List.of(202, 204)) {
            try {
                MlBatchProvider.result(cancelAction, Map.of("inference_results", List.of(Map.of("status_code", status))));
                throw new AssertionError("Accepted cancellation with " + status);
            } catch (org.opensearch.OpenSearchException error) {
                check("Couldn't cancel the transform job. Please try again", error.getMessage());
            }
        }
        try {
            MlBatchProvider.result(cancelAction, Map.of("inference_results", List.of()));
            throw new AssertionError("Accepted missing output");
        } catch (org.opensearch.ResourceNotFoundException error) {
            check("Couldn't fetch status of the transform job", error.getMessage());
        }
        var result = Map.of("output", List.of(Map.of("dataAsMap", Map.of("status", "Completed"))));
        check(Map.of("status", "Completed"), MlBatchProvider.result("batch_predict_status", Map.of("inference_results", List.of(result))));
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
