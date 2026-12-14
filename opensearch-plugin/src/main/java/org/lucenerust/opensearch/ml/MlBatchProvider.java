/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Pattern;

/** ML Commons 3.9 ConnectorUtils batch actions, derived on an invocation-local copy. */
final class MlBatchProvider {
    private static final Pattern VERSION = Pattern.compile("/v1(beta\\d+)?/");
    private static final Pattern PARAMETER = Pattern.compile("\\$\\{parameters\\.([^{}]+)}");

    private static final java.util.Set<String> STATES = java.util.Set.of(
        "CREATED", "RUNNING", "COMPLETED", "FAILED", "CANCELLED", "COMPLETED_WITH_ERROR", "CANCELLING", "EXPIRED", "UNREACHABLE"
    );

    private MlBatchProvider() {}

    static Map<String, Object> result(String action, Map<String, Object> response) {
        if (response.get("inference_results") instanceof List<?> results && !results.isEmpty()
            && results.getFirst() instanceof Map<?, ?> result) {
            if ("cancel_batch_predict".equals(action)) {
                if (!Integer.valueOf(200).equals(result.get("status_code"))) {
                    throw new org.opensearch.OpenSearchException("Couldn't cancel the transform job. Please try again");
                }
                return Map.of();
            }
            if (result.get("output") instanceof List<?> outputs && !outputs.isEmpty()
                && outputs.getFirst() instanceof Map<?, ?> tensor && tensor.get("dataAsMap") instanceof Map<?, ?> data) {
                Map<String, Object> job = new LinkedHashMap<>();
                data.forEach((k, v) -> job.put(k.toString(), v));
                return job;
            }
        }
        if ("cancel_batch_predict".equals(action)) {
            throw new org.opensearch.ResourceNotFoundException("Couldn't fetch status of the transform job");
        }
        throw new org.opensearch.OpenSearchStatusException("Missing batch job response", org.opensearch.core.rest.RestStatus.BAD_GATEWAY);
    }

    static Map<String, Object> mapping(Object value) {
        if (!(value instanceof Map<?, ?> config) || !(config.get("field_name") instanceof String field) || field.isBlank()) {
            throw new IllegalArgumentException("batch_job_status.field_name must not be blank");
        }
        if (!(config.get("mapping") instanceof Map<?, ?> states) || states.isEmpty()) {
            throw new IllegalArgumentException("batch_job_status.mapping must not be empty");
        }
        var mapping = new LinkedHashMap<String, String>();
        states.forEach((key, state) -> {
            if (!(state instanceof String name) || !STATES.contains(name)) {
                throw new IllegalArgumentException("batch_job_status.mapping value '" + state + "' is not a valid MLTaskState");
            }
            mapping.put(key.toString(), name);
        });
        return Map.of("field_name", field, "mapping", mapping);
    }

    static String state(Object connector, Map<String, Object> job, String previous,
                        java.util.function.Supplier<String> fallback) {
        if (connector instanceof Map<?, ?> c && c.get("batch_job_status") instanceof Map<?, ?> config
            && config.get("mapping") instanceof Map<?, ?> mapping) {
            Object raw = job.get(config.get("field_name"));
            return raw != null && mapping.get(raw.toString()) instanceof String mapped ? mapped : previous;
        }
        return fallback.get();
    }

    static String defaultState(Map<String, Object> job, String previous, List<String> fields, Map<String, String> patterns) {
        String next = previous;
        for (String field : fields) {
            if (!job.containsKey(field)) continue;
            String status = String.valueOf(job.get(field));
            for (String state : List.of("CANCELLING", "CANCELLED", "COMPLETED", "EXPIRED", "FAILED")) {
                if (Pattern.compile(patterns.get(state), Pattern.CASE_INSENSITIVE).matcher(status).find()) {
                    next = state;
                    break;
                }
            }
        }
        return next;
    }

    static Map<String, String> parameters(Map<String, Object> job) {
        var params = new LinkedHashMap<String, String>();
        job.forEach((key, value) -> {
            if (value instanceof String s) params.put(key, s);
        });
        String arn = params.get("TransformJobArn");
        if (arn != null) params.putIfAbsent("TransformJobName", arn.substring(arn.lastIndexOf('/') + 1));
        if (params.getOrDefault("name", "").contains("/")) {
            String raw = params.get("no_escape_params");
            params.put("no_escape_params", raw == null || raw.isBlank() ? "name" : raw + ",name");
        }
        return params;
    }

    static Map<String, Object> connector(Map<?, ?> source, boolean cancel) {
        var copy = new LinkedHashMap<String, Object>();
        source.forEach((k, v) -> copy.put(k.toString(), v));
        var actions = new ArrayList<Object>();
        if (source.get("actions") instanceof List<?> list) actions.addAll(list);
        String type = cancel ? "cancel_batch_predict" : "batch_predict_status";
        Map<?, ?> submit = null;
        boolean present = false;
        for (Object value : actions) {
            if (!(value instanceof Map<?, ?> action)) continue;
            String key = String.valueOf(action.get("action_type"));
            if (type.equalsIgnoreCase(key)) {
                if (action.get("request_body") != null) return copy;
                present = true;
            }
            if ("batch_predict".equalsIgnoreCase(key)) submit = action;
        }
        if (submit == null) throw new IllegalArgumentException("Missing batch prediction action");
        String template = String.valueOf(submit.get("url"));
        Map<?, ?> params = source.get("parameters") instanceof Map<?, ?> p ? p : Map.of();
        String endpoint = PARAMETER.matcher(template).replaceAll(m -> {
            Object value = params.get(m.group(1));
            return java.util.regex.Matcher.quoteReplacement(value == null ? m.group() : value.toString());
        });
        var derived = derive(endpoint, cancel);
        if (submit.get("headers") != null) derived.put("headers", submit.get("headers"));
        // Stock appends the derived action but selects the first action of that type.
        if (!present) actions.add(derived);
        copy.put("actions", actions);
        return copy;
    }

    static Map<String, Object> derive(String url, boolean cancel) {
        var action = new LinkedHashMap<String, Object>();
        action.put("action_type", cancel ? "cancel_batch_predict" : "batch_predict_status");
        action.put("method", cancel ? "POST" : "GET");
        if (url.contains("sagemaker")) {
            url = url.replace("CreateTransformJob", cancel ? "StopTransformJob" : "DescribeTransformJob");
            action.put("method", "POST");
            action.put("request_body", "{ \"TransformJobName\" : \"${parameters.TransformJobName}\"}");
        } else if (url.contains("openai")) {
            url += "/${parameters.id}" + (cancel ? "/cancel" : "");
        } else if (url.contains("bedrock")) {
            url += "/${parameters.processedJobArn}" + (cancel ? "/stop" : "");
        } else if (url.contains("cohere")) {
            url += "/${parameters.id}" + (cancel ? "/cancel" : "");
        } else if (url.contains("aiplatform")) {
            var version = VERSION.matcher(url);
            if (!version.find()) {
                throw new IllegalArgumentException("Vertex AI batch_predict endpoint must contain a '/v1/' or '/v1beta<N>/' path segment to "
                    + "derive the status/cancel URL, got: " + url);
            }
            url = url.substring(0, version.end()) + "${parameters.name}" + (cancel ? ":cancel" : "");
        } else {
            throw new UnsupportedOperationException(cancel
                ? "Please configure the action type to cancel the batch job in the connector"
                : "Please configure the action type to get the batch job details in the connector");
        }
        action.put("url", url);
        return action;
    }
}
