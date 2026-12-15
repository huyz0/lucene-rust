/*
 * Copyright OpenSearch Contributors
 * Adapted for accelerated-search from Neural Search 3.9.0.0.
 * SPDX-License-Identifier: Apache-2.0
 */
package org.lucenerust.opensearch.neural.highlight.batch;

import java.util.List;

import org.opensearch.action.search.SearchResponse;
import org.lucenerust.opensearch.neural.ml.FunctionName;
import org.lucenerust.opensearch.neural.processor.highlight.SentenceHighlightingRequest;
import org.opensearch.search.SearchHit;

/**
 * Inputs to one batch execution. All per-entry lists are aligned by index: entry
 * {@code i} means "send {@code requests[i]} to the model, then write the result
 * onto {@code validHits[i]} under key {@code fieldNames[i]} using
 * {@code preTags[i]}/{@code postTags[i]}, honoring {@code noMatchSizes[i]} and
 * {@code encoders[i]}."
 */
public class HighlightContext {

    private final List<SentenceHighlightingRequest> requests;

    private final List<SearchHit> validHits;

    private final List<String> fieldNames;

    private final List<String> preTags;

    private final List<String> postTags;

    private final List<Integer> noMatchSizes;

    private final List<String> encoders;

    private final SearchResponse originalResponse;

    private final long startTime;

    private final String modelId;

    private final FunctionName modelType;

    private final int maxBatchSize;

    /**
     * @return true when there are no inference rows to send to the model
     */
    public boolean isEmpty() {
        return requests == null || requests.isEmpty();
    }

    /**
     * @return number of inference rows in this context
     */
    public int size() {
        return requests != null ? requests.size() : 0;
    }

    private HighlightContext(Builder b) {
        requests = b.requests;
        validHits = b.validHits;
        fieldNames = b.fieldNames;
        preTags = b.preTags;
        postTags = b.postTags;
        noMatchSizes = b.noMatchSizes;
        encoders = b.encoders;
        originalResponse = b.originalResponse;
        startTime = b.startTime;
        modelId = b.modelId;
        modelType = b.modelType;
        maxBatchSize = b.maxBatchSize;
    }

    public List<SentenceHighlightingRequest> getRequests() { return requests; }
    public List<SearchHit> getValidHits() { return validHits; }
    public List<String> getFieldNames() { return fieldNames; }
    public List<String> getPreTags() { return preTags; }
    public List<String> getPostTags() { return postTags; }
    public List<Integer> getNoMatchSizes() { return noMatchSizes; }
    public List<String> getEncoders() { return encoders; }
    public SearchResponse getOriginalResponse() { return originalResponse; }
    public long getStartTime() { return startTime; }
    public String getModelId() { return modelId; }
    public FunctionName getModelType() { return modelType; }
    public int getMaxBatchSize() { return maxBatchSize; }

    public static Builder builder() { return new Builder(); }

    public Builder toBuilder() {
        return builder()
            .requests(requests)
            .validHits(validHits)
            .fieldNames(fieldNames)
            .preTags(preTags)
            .postTags(postTags)
            .noMatchSizes(noMatchSizes)
            .encoders(encoders)
            .originalResponse(originalResponse)
            .startTime(startTime)
            .modelId(modelId)
            .modelType(modelType)
            .maxBatchSize(maxBatchSize);
    }

    public static final class Builder {
        private List<SentenceHighlightingRequest> requests;
        private List<SearchHit> validHits;
        private List<String> fieldNames;
        private List<String> preTags;
        private List<String> postTags;
        private List<Integer> noMatchSizes;
        private List<String> encoders;
        private SearchResponse originalResponse;
        private long startTime;
        private String modelId;
        private FunctionName modelType;
        private int maxBatchSize;

        public Builder requests(List<SentenceHighlightingRequest> value) { requests = value; return this; }
        public Builder validHits(List<SearchHit> value) { validHits = value; return this; }
        public Builder fieldNames(List<String> value) { fieldNames = value; return this; }
        public Builder preTags(List<String> value) { preTags = value; return this; }
        public Builder postTags(List<String> value) { postTags = value; return this; }
        public Builder noMatchSizes(List<Integer> value) { noMatchSizes = value; return this; }
        public Builder encoders(List<String> value) { encoders = value; return this; }
        public Builder originalResponse(SearchResponse value) { originalResponse = value; return this; }
        public Builder startTime(long value) { startTime = value; return this; }
        public Builder modelId(String value) { modelId = value; return this; }
        public Builder modelType(FunctionName value) { modelType = value; return this; }
        public Builder maxBatchSize(int value) { maxBatchSize = value; return this; }
        public HighlightContext build() { return new HighlightContext(this); }
    }
}
