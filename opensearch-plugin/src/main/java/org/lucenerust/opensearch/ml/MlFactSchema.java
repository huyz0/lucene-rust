/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

import org.opensearch.core.action.ActionListener;

/** Optional constrained decoding for fact extraction only. Decisions and summaries keep their ordinary prompts. */
record MlFactSchema(Map<String, String> parameters, String resultPath) {
    static final MlFactSchema NONE = new MlFactSchema(Map.of(), null);
    private static final Pattern URL = Pattern.compile("^[^:]+://([^/?#]*)(/?[^?#]*)");

    static void lookup(MlCommons ml, String id, ActionListener<MlFactSchema> listener) {
        // Missing metadata falls back to prompt enforcement. Inference still authorizes the caller.
        ml.getDoc(MlIndices.MODEL, id, ActionListener.wrap(model -> {
            if (!model.isExists()) {
                listener.onResponse(NONE);
                return;
            }
            var source = model.getSourceAsMap();
            if (source.get("connector") instanceof Map<?, ?> inline) {
                listener.onResponse(schema(inline));
            } else if (source.get("connector_id") instanceof String connector) {
                ml.remote().stored(connector, ActionListener.wrap(
                    doc -> listener.onResponse(schema(doc.getSourceAsMap())), e -> listener.onResponse(NONE)));
            } else {
                listener.onResponse(NONE);
            }
        }, e -> listener.onResponse(NONE)));
    }

    private static MlFactSchema schema(Map<?, ?> connector) {
        if (connector.get("actions") instanceof List<?> actions) {
            for (Object item : actions) {
                if (item instanceof Map<?, ?> action && "PREDICT".equalsIgnoreCase(String.valueOf(action.get("action_type")))
                    && Boolean.TRUE.equals(action.get("supports_structured_output"))) {
                    return forUrl(String.valueOf(action.get("url")));
                }
            }
        }
        return NONE;
    }

    static MlFactSchema forUrl(String url) {
        Matcher parts = URL.matcher(url);
        if (!parts.find()) return NONE;
        String authority = parts.group(1).toLowerCase(Locale.ROOT);
        String host = authority.substring(authority.lastIndexOf('@') + 1).replaceFirst(":\\d+$", "");
        List<String> labels = Arrays.asList(host.split("\\."));
        String path = parts.group(2).toLowerCase(Locale.ROOT);
        List<String> segments = Arrays.asList(path.split("/"));
        if (labels.contains("amazonaws") && segments.contains("converse")) {
            return new MlFactSchema(Map.of("_toolConfig_json", MlMemoryPrompts.FACTS_EXTRACTION_BEDROCK_CONVERSE_TOOL_CONFIG_JSON),
                "$.output.message.content[0].toolUse.input");
        }
        if (labels.contains("googleapis")) {
            return new MlFactSchema(Map.of("_generationConfig_additions_json", MlMemoryPrompts.FACTS_EXTRACTION_GEMINI_GENERATION_CONFIG_JSON), null);
        }
        if (labels.contains("cohere") && segments.contains("v2")) {
            return new MlFactSchema(Map.of("_response_format_json", MlMemoryPrompts.FACTS_EXTRACTION_COHERE_RESPONSE_FORMAT_JSON), null);
        }
        if (labels.contains("openai") || segments.contains("openai") || labels.contains("deepseek") || path.contains("/v1/chat/completions")) {
            return new MlFactSchema(Map.of("_response_format_json", MlMemoryPrompts.FACTS_EXTRACTION_OPENAI_RESPONSE_FORMAT_JSON), null);
        }
        return NONE;
    }
}
