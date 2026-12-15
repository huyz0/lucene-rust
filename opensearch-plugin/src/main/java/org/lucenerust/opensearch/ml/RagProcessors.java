/*
 * Copyright OpenSearch Contributors
 * SPDX-License-Identifier: Apache-2.0
 * Adapted from ML Commons 3.9.0.0's generative QA processors and PromptUtil.
 */
package org.lucenerust.opensearch.ml;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import org.opensearch.action.search.SearchRequest;
import org.opensearch.action.search.SearchResponse;
import org.opensearch.core.action.ActionListener;
import org.opensearch.ingest.ConfigurationUtils;
import org.opensearch.search.pipeline.AbstractProcessor;
import org.opensearch.search.pipeline.PipelineProcessingContext;
import org.opensearch.search.pipeline.Processor;
import org.opensearch.search.pipeline.SearchRequestProcessor;
import org.opensearch.search.pipeline.SearchResponseProcessor;

public final class RagProcessors {
    public static final String REQUEST = "question_rewrite";
    public static final String RESPONSE = "retrieval_augmented_generation";

    private RagProcessors() {}

    private static void enabled() {
        if (!MlCommons.get().setting(MlSettings.ML_COMMONS_RAG_PIPELINE_FEATURE_ENABLED)) {
            throw new MLException(MlSettings.ML_COMMONS_RAG_PIPELINE_FEATURE_ENABLED.getKey() + " is not enabled.");
        }
    }

    public static Processor.Factory<SearchRequestProcessor> request() {
        return (factories, tag, description, ignore, config, context) -> {
            enabled();
            ConfigurationUtils.readStringProperty(REQUEST, tag, config, "model_id");
            return new Rewrite(tag, description, ignore);
        };
    }

    public static Processor.Factory<SearchResponseProcessor> response() {
        return (factories, tag, description, ignore, config, context) -> {
            enabled();
            return new Generate(tag, description, ignore, config);
        };
    }

    /** The 3.9 request stage checks the feature setting and passes the request through. */
    private static final class Rewrite extends AbstractProcessor implements SearchRequestProcessor {
        Rewrite(String tag, String description, boolean ignore) {
            super(tag, description, ignore);
        }

        @Override
        public String getType() {
            return REQUEST;
        }

        @Override
        public SearchRequest processRequest(SearchRequest request) {
            enabled();
            return request;
        }
    }

    private static final class Generate extends AbstractProcessor implements SearchResponseProcessor {
        private final String modelId;
        private final String llm;
        private final String system;
        private final String instructions;
        private final List<String> fields;

        Generate(String tag, String description, boolean ignore, Map<String, Object> config) {
            super(tag, description, ignore);
            modelId = ConfigurationUtils.readStringProperty(RESPONSE, tag, config, "model_id");
            llm = ConfigurationUtils.readOptionalStringProperty(RESPONSE, tag, config, "llm_model");
            fields = ConfigurationUtils.readList(RESPONSE, tag, config, "context_field_list");
            if (fields.isEmpty()) {
                throw ConfigurationUtils.newConfigurationException(RESPONSE, tag, "context_field_list", "required property can't be empty.");
            }
            system = ConfigurationUtils.readOptionalStringProperty(RESPONSE, tag, config, "system_prompt");
            instructions = ConfigurationUtils.readOptionalStringProperty(RESPONSE, tag, config, "user_instructions");
        }

        @Override
        public String getType() {
            return RESPONSE;
        }

        @Override
        public SearchResponse processResponse(SearchRequest request, SearchResponse response) {
            throw new UnsupportedOperationException("retrieval_augmented_generation runs asynchronously");
        }

        @Override
        public void processResponseAsync(SearchRequest request, SearchResponse response, PipelineProcessingContext context,
                                         ActionListener<SearchResponse> listener) {
            enabled();
            var params = parameters(request);
            String provider = params.getLlmModel() == null ? llm : params.getLlmModel();
            if (provider == null) {
                throw new IllegalArgumentException("llm_model cannot be null.");
            }
            String memory = params.getConversationId();
            if (memory != null && memory.isBlank()) {
                throw new IllegalArgumentException("Empty conversation_id is not allowed.");
            }
            List<String> results = new ArrayList<>();
            var hits = response.getHits().getHits();
            int limit = params.getContextSize() == -1 ? hits.length : Math.min(hits.length, params.getContextSize());
            for (int i = 0; i < limit; i++) {
                for (String field : fields) {
                    Object value = hits[i].getSourceAsMap().get(field);
                    if (value == null) {
                        throw new IllegalArgumentException("Context " + field + " not found in search hit " + hits[i]);
                    }
                    results.add(value.toString());
                }
            }
            ActionListener<List<?>> run = ActionListener.wrap(history -> {
                String prompt = params.getSystemPrompt() == null ? system : params.getSystemPrompt();
                String user = params.getUserInstructions() == null ? instructions : params.getUserInstructions();
                var input = prompt(provider, params, prompt, user, results, history);
                MlActions.predictAsCaller(MlCommons.get(), "remote", modelId, Map.of("parameters", input), ActionListener.wrap(answer -> {
                    var output = output(provider, params.getLlmResponseField(), answer);
                    if (memory == null || output.answer == null) {
                        listener.onResponse(output.response(response, null));
                        return;
                    }
                    Map<String, Object> body = new LinkedHashMap<>();
                    body.put("input", params.getLlmQuestion());
                    body.put("response", output.answer);
                    body.put("origin", RESPONSE);
                    body.put("prompt_template", template(system, instructions));
                    body.put("additional_info", Map.of("metadata", MlCommons.json(results)));
                    MlActions.call(MlCommons.get().client(), MlActions.CREATE_MESSAGE, Map.of("memory_id", memory), body,
                        ActionListener.wrap(saved -> listener.onResponse(output.response(response, (String) saved.get("message_id"))),
                            listener::onFailure));
                }, listener::onFailure));
            }, listener::onFailure);
            if (memory == null) {
                run.onResponse(List.of());
            } else {
                int size = params.getInteractionSize() == -1 ? 10 : params.getInteractionSize();
                MlActions.call(MlCommons.get().client(), MlActions.LIST_MESSAGES, Map.of("memory_id", memory, "max_results", Integer.toString(size)),
                    null, ActionListener.wrap(page -> run.onResponse((List<?>) page.get("messages")), run::onFailure));
            }
        }
    }

    private static GenerativeQAParameters parameters(SearchRequest request) {
        if (request.source() != null && request.source().ext() != null) {
            for (var ext : request.source().ext()) {
                if (ext instanceof GenerativeQAParamExtBuilder qa) {
                    return qa.getParams();
                }
            }
        }
        throw new IllegalArgumentException("generative_qa_parameters not found. Please provide ext.generative_qa_parameters to proceed."
            + " For more info, refer: https://opensearch.org/docs/latest/search-plugins/conversational-search/#step-6-use-the-pipeline-for-rag");
    }

    private record Output(String answer, String error) {
        SearchResponse response(SearchResponse original, String message) {
            return GenerativeSearchResponse.append(original, answer, error, message);
        }
    }

    private static Output output(String model, String field, Map<String, Object> prediction) {
        Object data = InferenceMapping.read(prediction, "inference_results[0].output[0].dataAsMap", false);
        if (field == null) {
            field = model.startsWith("bedrock/") ? "completion" : model.startsWith("cohere/") ? "text"
                : model.startsWith("bedrock-converse/") ? "output.message.content[0].text" : "choices[0].message.content";
        }
        Object value = InferenceMapping.read(data, field, true);
        if (value instanceof String answer) {
            return new Output(answer, null);
        }
        Object error = InferenceMapping.read(data, model.startsWith("bedrock-converse/") ? "output.error.message" : "error.message", true);
        return new Output(null, error == null ? "Unknown error or response." : error.toString());
    }

    public static final String DEFAULT_SYSTEM_PROMPT =
        "Generate a concise and informative answer in less than 100 words for the given question, taking into context: "
            + "- An enumerated list of search results"
            + "- A rephrase of the question that was used to generate the search results"
            + "- The conversation history"
            + "Cite search results using [${number}] notation."
            + "Do not repeat yourself, and NEVER repeat anything in the chat history."
            + "If there are any necessary steps or procedures in your answer, enumerate them.";

    /** Stock's plain prompts use JSON-escaped message content, including slashes and non-ASCII UTF-16 units. */
    private static String escaped(Object value) {
        String quoted = MlCommons.json(String.valueOf(value));
        StringBuilder text = new StringBuilder();
        for (int i = 1; i < quoted.length() - 1; i++) {
            char c = quoted.charAt(i);
            if (c > 0x7f) {
                text.append("\\u");
                for (int shift = 12; shift >= 0; shift -= 4) text.append("0123456789ABCDEF".charAt((c >> shift) & 15));
            } else {
                if (c == '/') text.append('\\');
                text.append(c);
            }
        }
        return text.toString();
    }

    private static String template(String system, String user) {
        List<Object> messages = new ArrayList<>();
        if (system != null) messages.add(Map.of("role", "system", "content", system));
        if (user != null) messages.add(Map.of("role", "user", "content", user));
        return MlCommons.json(messages);
    }

    private static Map<String, String> prompt(String model, GenerativeQAParameters params, String system, String user,
                                               List<String> results, List<?> history) {
        boolean plain = model.startsWith("bedrock/") || model.startsWith("cohere/") || params.getLlmResponseField() != null;
        boolean converse = !plain && model.startsWith("bedrock-converse/");
        // Converse supplies system separately, so only user instructions override the default message.
        if ((converse || system == null || system.isEmpty()) && (user == null || user.isEmpty())) {
            user = DEFAULT_SYSTEM_PROMPT;
        }
        List<String> lines = new ArrayList<>();
        if (plain && system != null) lines.add(system);
        if (user != null) lines.add(user);
        for (int i = 0; i < results.size(); i++) {
            lines.add("SEARCH RESULT " + (i + 1) + ": " + results.get(i));
        }
        if (plain) {
            // PromptUtil reverses the flattened list of user and assistant messages.
            for (Object item : history.reversed()) {
                if (item instanceof Map<?, ?> turn) {
                    lines.add("assistant: " + escaped(turn.get("response")));
                    lines.add("user: " + escaped(turn.get("input")));
                }
            }
            lines.add("QUESTION: " + params.getLlmQuestion());
            return Map.of("inputs", String.join("\\n", lines) + "\\n");
        }
        List<Object> messages = new ArrayList<>();
        if (!converse && system != null) messages.add(Map.of("role", "system", "content", List.of(text(system, false))));
        List<Object> content = new ArrayList<>();
        for (String line : lines) content.add(text(line, converse));
        for (Object item : history.reversed()) {
            if (item instanceof Map<?, ?> turn) {
                content.add(text(String.valueOf(turn.get("input")), converse));
                messages.add(Map.of("role", "user", "content", content));
                messages.add(Map.of("role", "assistant", "content", List.of(text(String.valueOf(turn.get("response")), converse))));
                content = new ArrayList<>();
            }
        }
        if (params.getLlmMessages().isEmpty()) {
            content.add(text("QUESTION: " + params.getLlmQuestion() + "\n", converse));
            content.add(text("ANSWER:", converse));
        } else {
            for (MessageBlock message : params.getLlmMessages()) {
                for (var block : message.getBlockList()) {
                    content.add(content(block, converse));
                }
            }
        }
        messages.add(Map.of("role", "user", "content", content));
        Map<String, String> input = new LinkedHashMap<>();
        if (!converse) input.put("model", model);
        if (converse && system != null && !system.isEmpty()) input.put("system_prompt", system);
        input.put("messages", MlCommons.json(messages));
        return input;
    }

    private static Object text(String value, boolean converse) {
        return converse ? Map.of("text", value) : Map.of("text", value, "type", "text");
    }

    private static Object content(MessageBlock.Block block, boolean converse) {
        if (block instanceof MessageBlock.TextBlock t) return text(t.text, converse);
        if (block instanceof MessageBlock.ImageBlock image) {
            if (!converse) {
                String url = image.url == null ? "data:image/" + image.format + ";base64," + image.data : image.url;
                return Map.of("type", "image_url", "image_url", Map.of("url", url));
            }
            if (image.data != null) return Map.of("image", Map.of("format", image.format, "source", Map.of("bytes", image.data)));
        }
        if (converse && block instanceof MessageBlock.DocumentBlock doc) {
            return Map.of("document", Map.of("format", doc.format, "name", doc.name, "source", Map.of("bytes", doc.data)));
        }
        throw new IllegalArgumentException("Unsupported content block: " + block.getType());
    }
}
