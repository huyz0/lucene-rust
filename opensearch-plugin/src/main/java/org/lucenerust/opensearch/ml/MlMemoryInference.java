/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import com.jayway.jsonpath.JsonPath;
import com.jayway.jsonpath.PathNotFoundException;
import org.opensearch.OpenSearchStatusException;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.rest.RestStatus;

/** Inference on conversational memory. Keep model permission checks in the triggering caller's context. */
final class MlMemoryInference {
    private MlMemoryInference() {}

    static void summary(MlCommons ml, Map<String, Object> config, Map<String, Object> doc, ActionListener<String> listener) {
        if (!(doc.get("messages") instanceof List<?> messages) || messages.isEmpty()) {
            listener.onResponse("");
            return;
        }
        Map<String, Object> options = new LinkedHashMap<>();
        for (Object source : List.of(config, doc)) {
            if (source instanceof Map<?, ?> map && map.get("parameters") instanceof Map<?, ?> values) {
                values.forEach((k, v) -> options.put(k.toString(), v));
            }
        }
        Map<String, String> params = new LinkedHashMap<>();
        params.put("system_prompt", MlMemoryPrompts.SESSION_SUMMARY_PROMPT);
        if (options.get("session") instanceof Map<?, ?> overrides) {
            overrides.forEach((k, v) -> params.put(k.toString(), MlAgentRunner.text(v)));
        }
        params.putIfAbsent("max_summary_size", "10");
        params.put("user_prompt", "Summarize the following conversation in no more than " + params.get("max_summary_size")
            + " words:\n```json\n" + MlCommons.json(messages) + "\n```");
        String path = (String) options.getOrDefault("llm_result_path", "$.output.message.content[0].text");
        infer(ml, (String) config.get("llm_id"), params, path, listener);
    }

    static void infer(MlCommons ml, String model, Map<String, String> params, String path, ActionListener<String> listener) {
        MlActions.predictAsCaller(ml, "REMOTE", model, Map.of("parameters", params), ActionListener.wrap(reply -> {
            Map<?, ?> inference = (Map<?, ?>) ((List<?>) reply.get("inference_results")).getFirst();
            Map<?, ?> tensor = (Map<?, ?>) ((List<?>) inference.get("output")).getFirst();
            Object value;
            try {
                value = JsonPath.read(tensor.get("dataAsMap"), path);
            } catch (PathNotFoundException e) {
                String reason = e.getMessage().split("[.] ", 2)[0];
                throw new OpenSearchStatusException("LLM predict result cannot be extracted with current llm_result_path with reason: "
                    + reason + ". Please check either your llm configuration or your llm_result_path setting in memory container configuration",
                    RestStatus.BAD_REQUEST);
            }
            listener.onResponse(value == null ? "" : MlAgentRunner.text(value));
        }, listener::onFailure));
    }
}
