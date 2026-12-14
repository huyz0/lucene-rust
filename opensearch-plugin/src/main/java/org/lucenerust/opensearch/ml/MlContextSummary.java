/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.List;
import java.util.Map;
import java.util.concurrent.atomic.AtomicBoolean;

import org.opensearch.common.unit.TimeValue;
import org.opensearch.core.action.ActionListener;
import org.opensearch.threadpool.ThreadPool;

/** Best-effort summarization. On timeout or prediction failure the original messages are used. */
final class MlContextSummary {
    private MlContextSummary() {}

    static int cut(Map<?, ?> config, int count, boolean structured) {
        double ratio = 0.3;
        int preserve = 10;
        try {
            ratio = Double.parseDouble(String.valueOf(config.get("summary_ratio")));
        } catch (NumberFormatException ignored) {}
        if (!(ratio >= 0.1 && ratio <= 0.8)) ratio = 0.3;
        try {
            preserve = Integer.parseInt(String.valueOf(config.get("preserve_recent_messages")));
        } catch (NumberFormatException ignored) {}
        if (structured) preserve = Math.max(1, Math.min(preserve, count - 1));
        return Math.min(Math.max(1, (int) (count * ratio)), count - Math.max(preserve, 0));
    }

    static void predict(MlCommons ml, MlChatRunner.Run run, Map<?, ?> config, String prompt, boolean structured,
                        ActionListener<String> listener) {
        String model = config.get("summarization_model_id") instanceof String id ? id : run.modelId;
        String system = config.get("summarization_system_prompt") instanceof String custom ? custom
            : "You are a interactions summarization agent. Summarize the provided interactions concisely while preserving key information and context.";
        Map<String, Object> params = new java.util.LinkedHashMap<>();
        params.put("prompt", prompt);
        params.put("system_prompt", system);
        if (structured) params.put("body", MlCommons.json(Map.of("role", "user", "content", List.of(Map.of("text", prompt)))));
        AtomicBoolean done = new AtomicBoolean();
        var timer = ml.client().threadPool().schedule(() -> {
            if (done.compareAndSet(false, true)) listener.onResponse(null);
        }, TimeValue.timeValueSeconds(30), ThreadPool.Names.GENERIC);
        ActionListener<String> complete = ActionListener.wrap(summary -> {
            if (done.compareAndSet(false, true)) {
                timer.cancel();
                listener.onResponse(summary);
            }
        }, listener::onFailure);
        MlActions.predictAsCaller(ml, "REMOTE", model, Map.of("parameters", params), ActionListener.wrap(reply -> {
            Map<?, ?> result = (Map<?, ?>) ((List<?>) reply.get("inference_results")).getFirst();
            Map<?, ?> tensor = (Map<?, ?>) ((List<?>) result.get("output")).getFirst();
            Map<?, ?> data = (Map<?, ?>) tensor.get("dataAsMap");
            // Function calling installs its interface filter before PRE_LLM, after POST_MEMORY.
            String path = structured ? run.params.get("llm_response_filter") : switch (run.style) {
                case "gemini" -> "$.candidates[0].content.parts[0].text";
                case "bedrock", "deepseek" -> "$.output.message.content[0].text";
                default -> "$.choices[0].message.content";
            };
            Object summary = null;
            if (path != null && !path.isEmpty()) {
                try {
                    summary = com.jayway.jsonpath.JsonPath.read(data, path);
                } catch (RuntimeException ignored) {
                    // A missing response filter falls through to the unfiltered response.
                }
            }
            if (summary == null) summary = data.size() == 1 && data.get("response") instanceof String text ? text : data;
            complete.onResponse("Summarized previous interactions: " + MlAgentRunner.text(summary).trim());
        }, e -> complete.onResponse(null)));
    }
}
