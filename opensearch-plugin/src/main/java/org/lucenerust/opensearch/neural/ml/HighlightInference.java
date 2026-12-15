/*
 * Copyright OpenSearch Contributors
 * Adapted for accelerated-search from Neural Search 3.9.0.0.
 * SPDX-License-Identifier: Apache-2.0
 */
package org.lucenerust.opensearch.neural.ml;

import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.lucenerust.opensearch.neural.processor.highlight.SentenceHighlightingRequest;
import org.opensearch.core.xcontent.XContentBuilder;
import org.opensearch.common.xcontent.XContentFactory;

/** The model contract for semantic highlights. Keep one slot per document, including empty answers. */
final class HighlightInference {
    private HighlightInference() {}

    static Map<String, Object> body(List<SentenceHighlightingRequest> requests) {
        try (XContentBuilder builder = XContentFactory.jsonBuilder()) {
            builder.startArray();
            for (var request : requests) {
                builder.startObject().field("question", request.getQuestion()).field("context", request.getContext()).endObject();
            }
            builder.endArray();
            return Map.of("parameters", Map.of("inputs", builder.toString()));
        } catch (IOException e) {
            throw new IllegalStateException("Failed to create batch highlighting ML input", e);
        }
    }

    @SuppressWarnings("unchecked")
    static List<Map<String, Object>> single(List<Map<String, Object>> tensors) {
        if (!tensors.isEmpty() && tensors.getFirst().get("dataAsMap") instanceof Map<?, ?> map
            && map.get("highlights") instanceof List<?> list && !list.isEmpty()) {
            if (list.getFirst() instanceof Map) {
                return List.of((Map<String, Object>) map);
            }
            if (list.getFirst() instanceof List) {
                return List.of(Map.of("highlights", batch(tensors).getFirst()));
            }
        }
        return List.of(Map.of("highlights", List.of()));
    }

    static List<List<Map<String, Object>>> batch(List<Map<String, Object>> tensors) {
        return batch(tensors, 1);
    }

    static List<List<Map<String, Object>>> batch(List<Map<String, Object>> tensors, int expected) {
        List<List<Map<String, Object>>> results = new ArrayList<>();
        for (var tensor : tensors) {
            Object raw = tensor.get("dataAsMap") instanceof Map<?, ?> map ? map.get("highlights") : null;
            if (raw == null) {
                results.add(List.of());
            } else if (!(raw instanceof List<?> list)) {
                throw new IllegalStateException("Expected highlights to be a List, but got: " + raw.getClass().getSimpleName());
            } else {
                Object first = list.stream().filter(java.util.Objects::nonNull).findFirst().orElse(null);
                if (first instanceof List || (first == null && tensors.size() == 1 && expected > 1 && list.size() == expected)) {
                    for (Object entry : list) results.add(document(entry));
                } else if (first == null || first instanceof Map) {
                    results.add(document(list));
                } else {
                    throw new IllegalStateException("Expected highlights to be a list of lists or list of maps, but got list of: "
                        + first.getClass().getSimpleName());
                }
            }
        }
        return results;
    }

    @SuppressWarnings("unchecked")
    private static List<Map<String, Object>> document(Object entry) {
        if (entry == null) return List.of();
        if (!(entry instanceof List<?> list)) {
            throw new IllegalStateException("Expected document highlights to be a List, but got: " + entry.getClass().getSimpleName());
        }
        List<Map<String, Object>> result = new ArrayList<>();
        for (Object item : list) {
            if (item == null) continue;
            if (!(item instanceof Map<?, ?> map)) {
                throw new IllegalStateException("Expected highlight item to be a Map, but got: " + item.getClass().getSimpleName());
            }
            if (map.containsKey("start") && map.containsKey("end")) {
                result.add((Map<String, Object>) map);
            }
        }
        return result;
    }
}
