/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import org.opensearch.core.action.ActionListener;

import java.util.LinkedHashMap;
import java.util.Map;
import java.util.function.BiConsumer;

/** Resolve the unified agent model to a regular remote model. Only the public spec goes into the agent. */
final class MlUnified {
    private static final String OPENAI = "openai/v1/chat/completions";
    private static final String GEMINI = "gemini/v1beta/generatecontent";
    private static final String BEDROCK = "bedrock/converse";
    private static final String MESSAGES = "${parameters._chat_history:-}${parameters.body}${parameters._interactions:-}]${parameters.tool_configs:-}";
    private static final String SYSTEM = "${parameters.system_prompt:-You are a helpful assistant}";
    private static final String SAMPLING = "\"temperature\":${parameters.temperature:-1.0}${parameters.top_p_field:-}";
    private static final String MAX = "${parameters.max_tokens:-4096}";

    static Map<String, Object> spec(Map<?, ?> model) {
        if (!(model.get("model_id") instanceof String id) || id.isBlank()) {
            throw new IllegalArgumentException("model_id must be provided");
        }
        if (!(model.get("model_provider") instanceof String provider) || provider.isBlank()) {
            throw new IllegalArgumentException("model_provider must be provided");
        }
        return Map.of("model_id", id, "model_provider", provider);
    }

    static void register(MlCommons ml, Map<String, Object> agent, Map<?, ?> model, ActionListener<String> listener,
                         BiConsumer<Map<String, Object>, ActionListener<String>> store) {
        String provider = model.get("model_provider").toString().toLowerCase(java.util.Locale.ROOT);
        String id = model.get("model_id").toString();
        Map<String, String> options = MlAgents.strings(model.get("model_parameters"));
        Map<String, Object> connector = connector(id, provider, model, options);
        Map<String, Object> body = Map.of("name", "Auto-generated model for " + id, "description", "Auto-generated model for agent",
            "function_name", "remote", "connector", connector);
        MlActions.call(ml.client(), MlActions.REGISTER_MODEL, Map.of(), body, ActionListener.wrap(result -> {
            String mid = (String) result.get("model_id");
            if (mid == null) {
                throw new IllegalStateException("Missing registered model id");
            }
            Map<String, String> parameters = new LinkedHashMap<>();
            if (agent.get("parameters") instanceof Map<?, ?> p) {
                parameters.putAll(MlAgents.strings(p));
            }
            parameters.put("_llm_interface", BEDROCK.equals(provider) ? "bedrock/converse/claude" : provider);
            agent.put("parameters", parameters);
            agent.put("llm", options == null ? Map.of("model_id", mid) : Map.of("model_id", mid, "parameters", options));
            ActionListener<String> saved = ActionListener.wrap(listener::onResponse, e ->
                MlActions.call(ml.client(), MlActions.DELETE_MODEL, Map.of("model_id", mid), null,
                    ActionListener.wrap(r -> listener.onFailure(e), failure -> {
                        e.addSuppressed(failure);
                        listener.onFailure(e);
                    })));
            try {
                store.accept(agent, saved);
            } catch (RuntimeException e) {
                saved.onFailure(e);
            }
        }, listener::onFailure));
    }

    private static String numeric(String value) {
        if (value == null || !value.matches("-?(?:0|[1-9][0-9]*)(?:[.][0-9]+)?(?:[Ee][+-]?[0-9]+)?") || !Double.isFinite(Double.parseDouble(value))) {
            throw new IllegalArgumentException("Invalid numeric model parameter");
        }
        return value;
    }

    private static Map<String, Object> connector(String id, String provider, Map<?, ?> model, Map<String, String> options) {
        Map<String, String> params = new LinkedHashMap<>();
        params.put("model", id);
        if (options != null) {
            params.putAll(options);
        }
        if (params.containsKey("top_p")) {
            params.put("top_p_field", ", \"" + (OPENAI.equals(provider) ? "top_p" : "topP") + "\": " + numeric(params.get("top_p")));
        }
        String name;
        String api;
        String url;
        String body;
        Map<String, String> headers;
        switch (provider) {
            case OPENAI -> {
                name = "OpenAI";
                api = "OpenAI Chat Completions";
                url = "https://api.openai.com/v1/chat/completions";
                headers = Map.of("Content-Type", "application/json", "Authorization", "Bearer ${credential.openai_api_key}");
                body = "{\"model\":\"${parameters.model}\",\"messages\":[{\"role\":\"system\",\"content\":\"" + SYSTEM + "\"},"
                    + MESSAGES + ",\"max_completion_tokens\":" + MAX + ","
                    + (params.containsKey("reasoning_effort") ? "\"reasoning_effort\":\"${parameters.reasoning_effort}\"" : SAMPLING) + "}";
            }
            case GEMINI -> {
                name = "Gemini";
                api = "Gemini generateContent";
                url = "https://generativelanguage.googleapis.com/v1beta/models/${parameters.model}:generateContent";
                headers = Map.of("Content-Type", "application/json", "x-goog-api-key", "${credential.gemini_api_key}");
                body = "{\"systemInstruction\":{\"parts\":[{\"text\":\"${parameters.system_prompt:-You are a helpful assistant.}\"}]},"
                    + "\"contents\":[" + MESSAGES + ",\"generationConfig\":{\"maxOutputTokens\":" + MAX + "," + SAMPLING + "}}";
            }
            case BEDROCK -> {
                name = "Bedrock Converse";
                api = name;
                url = "https://bedrock-runtime.${parameters.region}.amazonaws.com/model/${parameters.model}/converse";
                headers = Map.of("content-type", "application/json");
                params.putIfAbsent("region", "us-east-1");
                params.putIfAbsent("service_name", "bedrock");
                if (!params.containsKey("top_p")) {
                    params.put("temperature_field", ", \"temperature\": " + numeric(params.getOrDefault("temperature", "1.0")));
                }
                body = "{\"system\": [{\"text\": \"" + SYSTEM + "\"}], \"messages\": [" + MESSAGES
                    + ", \"inferenceConfig\": {\"maxTokens\": " + MAX + "${parameters.temperature_field:-}${parameters.top_p_field:-}} }";
            }
            default -> throw new IllegalArgumentException("Unknown model provider type. Supported types: bedrock/converse, gemini/v1beta/generatecontent, openai/v1/chat/completions");
        }
        Map<String, Object> action = Map.of("action_type", "PREDICT", "method", "POST", "url", url, "headers", headers, "request_body", body);
        return Map.of("name", "Auto-generated " + name + " connector for Agent", "version", "1",
            "description", "Auto-generated connector for " + api + " API", "protocol", BEDROCK.equals(provider) ? "aws_sigv4" : "http",
            "parameters", params, "actions", java.util.List.of(action), "client_config", Map.of(
                "max_connection", 30, "connection_timeout", 30, "read_timeout", 30, "retry_backoff_millis", 200,
                "retry_timeout_seconds", 30, "max_retry_times", 3, "retry_backoff_policy", "constant",
                "skip_ssl_verification", false, "mutual_tls_enabled", false),
            "credential", model.get("credential") instanceof Map<?, ?> creds ? creds : Map.of());
    }
}
