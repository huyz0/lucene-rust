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

    private MlBatchProvider() {}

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
