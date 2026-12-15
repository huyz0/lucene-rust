/*
 * Copyright OpenSearch Contributors
 * Adapted for accelerated-search from Neural Search 3.9.0.0.
 * SPDX-License-Identifier: Apache-2.0
 */
package org.lucenerust.opensearch.neural.processor.highlight;

import org.lucenerust.opensearch.neural.processor.InferenceRequest;

/**
 * Implementation of InferenceRequest for sentence highlighting inference requests.
 * This class handles the question and context parameters needed for highlighting.
 *
 * @see InferenceRequest
 */
public class SentenceHighlightingRequest extends InferenceRequest {
    /**
     * The question to be answered from the context
     */
    private final String question;

    /**
     * The context text in which to find the answer
     */
    private final String context;

    private SentenceHighlightingRequest(Builder b) {
        super(b);
        question = b.question;
        context = b.context;
    }

    public String getQuestion() { return question; }
    public String getContext() { return context; }

    public static Builder builder() { return new Builder(); }

    public static final class Builder extends InferenceRequest.InferenceRequestBuilder<SentenceHighlightingRequest, Builder> {
        private String question;
        private String context;

        public Builder question(String value) { question = value; return this; }
        public Builder context(String value) { context = value; return this; }
        protected Builder self() { return this; }
        public SentenceHighlightingRequest build() { return new SentenceHighlightingRequest(this); }
    }
}
