/*
 * Copyright OpenSearch Contributors
 * Adapted for accelerated-search from Neural Search 3.9.0.0.
 * SPDX-License-Identifier: Apache-2.0
 */
package org.lucenerust.opensearch.neural.highlight.single;

import org.apache.lucene.search.Query;
import org.opensearch.OpenSearchException;
import org.lucenerust.opensearch.neural.highlight.single.extractor.QueryTextExtractorRegistry;
import org.lucenerust.opensearch.neural.highlight.utils.HighlightExtractorUtils;
import org.lucenerust.opensearch.neural.highlight.utils.HighlightTagApplier;
import org.lucenerust.opensearch.neural.ml.MLCommonsClientAccessor;
import org.lucenerust.opensearch.neural.processor.highlight.SentenceHighlightingRequest;
import org.opensearch.action.support.PlainActionFuture;

import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * Engine class for semantic highlighting operations
 */
public class SemanticHighlighterEngine {
    private static final org.apache.logging.log4j.Logger log = org.apache.logging.log4j.LogManager.getLogger(SemanticHighlighterEngine.class);
    private static final String MODEL_ID_FIELD = "model_id";
    private static final String MODEL_INFERENCE_RESULT_KEY = "highlights";

    private final MLCommonsClientAccessor mlCommonsClient;

    private final QueryTextExtractorRegistry queryTextExtractorRegistry;

    public String extractOriginalQuery(Query query, String fieldName) {
        return HighlightExtractorUtils.extractOriginalQuery(query, fieldName, queryTextExtractorRegistry);
    }

    /**
     * Gets highlighted text from the ML model
     *
     * @param modelId The ID of the model to use
     * @param question The search query
     * @param context The document text
     * @param preTag The pre tag to use for highlighting
     * @param postTag The post tag to use for highlighting
     * @return Formatted text with highlighting
     */
    public String getHighlightedSentences(String modelId, String question, String context, String preTag, String postTag) {
        List<Map<String, Object>> results = fetchModelResults(modelId, question, context);
        if (results == null || results.isEmpty()) {
            log.warn("[SEMANTIC_HIGHLIGHT] SINGLE INFERENCE ENGINE - No results from model, returning null");
            return null;
        }

        return applyHighlighting(context, results.getFirst(), preTag, postTag);
    }

    /**
     * Fetches highlighting results from the ML model
     *
     * @param modelId The ID of the model to use
     * @param question The search query
     * @param context The document text
     * @return The highlighting results
     */
    public List<Map<String, Object>> fetchModelResults(String modelId, String question, String context) {
        PlainActionFuture<List<Map<String, Object>>> future = PlainActionFuture.newFuture();

        SentenceHighlightingRequest request = SentenceHighlightingRequest.builder()
            .modelId(modelId)
            .question(question)
            .context(context)
            .build();

        mlCommonsClient.inferenceSentenceHighlighting(request, future);

        try {
            return future.actionGet();
        } catch (Exception e) {
            log.error(
                "Error during sentence highlighting inference - modelId: [{}], question: [{}], context: [{}]",
                modelId,
                question,
                context,
                e
            );
            throw new OpenSearchException(
                String.format(Locale.ROOT, "Error during sentence highlighting inference from model [%s]", modelId),
                e
            );
        }
    }

    /**
     * Applies highlighting to the original context based on the ML model response
     *
     * @param context The original document text
     * @param highlightResult The highlighting result from the ML model
     * @param preTag The pre tag to use for highlighting
     * @param postTag The post tag to use for highlighting
     * @return Formatted text with highlighting
     * @throws OpenSearchException if highlight positions are invalid, unsorted, duplicated, or overlapping
     */
    @SuppressWarnings("unchecked")
    public String applyHighlighting(String context, Map<String, Object> highlightResult, String preTag, String postTag) {
        Object highlightsObj = highlightResult.get(MODEL_INFERENCE_RESULT_KEY);

        if (!(highlightsObj instanceof List<?> highlightsList)) {
            log.error(String.format(Locale.ROOT, "No valid highlights found in model inference result, highlightsObj: %s", highlightsObj));
            return null;
        }

        if (highlightsList.isEmpty()) {
            return context;
        }

        String result = HighlightTagApplier.applyTags(context, (List<Map<String, Object>>) highlightsObj, preTag, postTag);
        return result != null ? result : context;
    }

    private SemanticHighlighterEngine(Builder b) {
        mlCommonsClient = java.util.Objects.requireNonNull(b.mlCommonsClient);
        queryTextExtractorRegistry = java.util.Objects.requireNonNull(b.queryTextExtractorRegistry);
    }


    public static Builder builder() { return new Builder(); }

    public static final class Builder {
        private MLCommonsClientAccessor mlCommonsClient;
        private QueryTextExtractorRegistry queryTextExtractorRegistry;

        public Builder mlCommonsClient(MLCommonsClientAccessor value) { mlCommonsClient = value; return this; }
        public Builder queryTextExtractorRegistry(QueryTextExtractorRegistry value) { queryTextExtractorRegistry = value; return this; }
        public SemanticHighlighterEngine build() { return new SemanticHighlighterEngine(this); }
    }
}
