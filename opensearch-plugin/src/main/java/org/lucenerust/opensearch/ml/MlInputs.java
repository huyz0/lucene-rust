/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import org.opensearch.OpenSearchStatusException;
import org.opensearch.core.rest.RestStatus;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import org.opensearch.common.xcontent.json.JsonXContent;
import org.opensearch.core.xcontent.DeprecationHandler;
import org.opensearch.core.xcontent.NamedXContentRegistry;
import org.opensearch.core.xcontent.XContentParser;
import org.opensearch.core.xcontent.XContentParser.Token;
import java.util.Map;

/** The inputs of a predict request, parsed and refused as stock's REST layer does. */
final class MlInputs {
    private MlInputs() {}

    private static final List<String> FILTER_KEYS = List.of(
        "target_response", "target_response_positions", "return_number", "return_bytes");

    /** Parse both filter forms before routing. Stock transport carries just one result filter. */
    static Map<String, Object> filteredInput(Map<String, Object> input) {
        if (!input.containsKey("result_filter") && FILTER_KEYS.stream().noneMatch(input::containsKey)) return input;
        var fields = new LinkedHashMap<String, Object>();
        for (String key : input.keySet()) {
            if (FILTER_KEYS.contains(key) || key.equals("result_filter")) fields.put(key, input.get(key));
        }
        try (var parser = JsonXContent.jsonXContent.createParser(
            NamedXContentRegistry.EMPTY, DeprecationHandler.THROW_UNSUPPORTED_OPERATION, MlCommons.json(fields))) {
            parser.nextToken();
            var result = new LinkedHashMap<>(input);
            FILTER_KEYS.forEach(result::remove);
            result.put("result_filter", readFilter(parser, true));
            return result;
        } catch (java.io.IOException e) {
            throw new IllegalArgumentException("Invalid result filter", e);
        }
    }

    private static Map<String, Object> readFilter(XContentParser parser, boolean outer) throws java.io.IOException {
        Map<String, Object> filter = new LinkedHashMap<>();
        Map<String, Object> nested = null;
        while (parser.nextToken() != Token.END_OBJECT) {
            String key = parser.currentName();
            Token token = parser.nextToken();
            if (outer && key.equals("result_filter")) {
                if (token != Token.START_OBJECT) throw missingInput();
                nested = readFilter(parser, false);
            } else if (key.equals("return_number") || key.equals("return_bytes")) {
                filter.put(key, parser.booleanValue());
            } else if (key.equals("target_response") || key.equals("target_response_positions")) {
                if (token != Token.START_ARRAY) throw missingInput();
                List<Object> targets = new ArrayList<>();
                while (parser.nextToken() != Token.END_ARRAY) {
                    targets.add(key.equals("target_response") ? parser.text() : parser.intValue());
                }
                filter.put(key, targets);
            } else {
                parser.skipChildren();
            }
        }
        return nested == null ? filter : nested;
    }

    // Wrong container tokens leave the stock REST handler without an MLInput.
    private static NullPointerException missingInput() {
        return new NullPointerException(
            "Cannot invoke \"org.opensearch.ml.common.input.MLInput.setAlgorithm(org.opensearch.ml.common.FunctionName)\" because \"mlInput\" is null");
    }

    /** The texts of a {@code text_docs} predict input. */
    @SuppressWarnings("unchecked")
    static List<String> textDocs(Map<String, Object> body) {
        Object docs = body.get("text_docs");
        if (docs == null && body.get("parameters") instanceof Map<?, ?> p) {
            docs = ((Map<String, Object>) p).get("texts");
        }
        if (docs == null || docs instanceof List<?> l && l.isEmpty()) {
            throw new IllegalArgumentException("Empty text docs");
        }
        if (docs instanceof List<?> list) {
            List<String> texts = new ArrayList<>(list.size());
            for (Object o : list) {
                texts.add(o == null ? null : String.valueOf(o));
            }
            return texts;
        }
        throw new IllegalArgumentException("input data set should not be null");
    }

    /**
     * {@code TextSimilarityMLInput}: the query and the documents of a {@code text_similarity}
     * predict input.
     */
    @SuppressWarnings("unchecked")
    static Map.Entry<String, List<String>> similarityInput(Map<String, Object> body) {
        List<String> docs = new ArrayList<>();
        if (body.get("text_docs") instanceof List<?> list) {
            for (Object o : list) {
                docs.add(String.valueOf(o));
            }
        }
        if (docs.isEmpty()) {
            throw new IllegalArgumentException("No text documents were provided");
        }
        Object query = body.get("query_text");
        if (query == null) {
            throw new IllegalArgumentException("No query text was provided");
        }
        return Map.entry(String.valueOf(query), docs);
    }

    /**
     * {@code QuestionAnsweringInput}: the question and context of a {@code question_answering} predict
     * input. A value that is not text, a number or a boolean leaves stock's parser with no input at all; an absent
     * or empty one is refused as not provided.
     */
    static Map.Entry<String, String> questionAnsweringInput(Map<String, Object> body) {
        for (String key : List.of("question", "context")) {
            if (body.containsKey(key) && (body.get(key) instanceof String || body.get(key) instanceof Number || body.get(key) instanceof Boolean) == false) {
                throw new OpenSearchStatusException(
                    "Cannot invoke \"org.opensearch.ml.common.input.MLInput.setAlgorithm(org.opensearch.ml.common.FunctionName)\" because \"mlInput\" is null",
                    RestStatus.INTERNAL_SERVER_ERROR
                );
            }
        }
        String question = body.get("question") == null ? "" : String.valueOf(body.get("question"));
        String context = body.get("context") == null ? "" : String.valueOf(body.get("context"));
        if (question.isEmpty()) {
            throw new IllegalArgumentException("Question is not provided");
        }
        if (context.isEmpty()) {
            throw new IllegalArgumentException("Context is not provided");
        }
        return Map.entry(question, context);
    }
}
