/*
 * Copyright OpenSearch Contributors
 * Adapted for accelerated-search from Neural Search 3.9.0.0.
 * SPDX-License-Identifier: Apache-2.0
 */
package org.lucenerust.opensearch.neural.highlight.batch.config;

import java.util.Map;


/**
 * One {@code type: semantic} field declaration discovered while walking a search
 * request's highlight DSL. For top-level targets {@link #nestedPath} and
 * {@link #innerHitsBucketName} are null; for fields declared inside an
 * {@code inner_hits} block they are captured from the enclosing
 * {@code NestedQueryBuilder} and {@code InnerHitBuilder}.
 */
public class SemanticHighlightTarget {

    private final String fieldName;

    private final String nestedPath;

    private final String innerHitsBucketName;

    private final Map<String, Object> options;

    private final String preTag;

    private final String postTag;

    /**
     * @return true when this target was discovered inside an {@code inner_hits} block
     */
    public boolean isNested() {
        return nestedPath != null;
    }

    private SemanticHighlightTarget(Builder b) {
        fieldName = b.fieldName;
        nestedPath = b.nestedPath;
        innerHitsBucketName = b.innerHitsBucketName;
        options = b.options;
        preTag = b.preTag;
        postTag = b.postTag;
    }

    public String getFieldName() { return fieldName; }
    public String getNestedPath() { return nestedPath; }
    public String getInnerHitsBucketName() { return innerHitsBucketName; }
    public Map<String, Object> getOptions() { return options; }
    public String getPreTag() { return preTag; }
    public String getPostTag() { return postTag; }

    public static Builder builder() { return new Builder(); }

    public static final class Builder {
        private String fieldName;
        private String nestedPath;
        private String innerHitsBucketName;
        private Map<String, Object> options;
        private String preTag;
        private String postTag;

        public Builder fieldName(String value) { fieldName = value; return this; }
        public Builder nestedPath(String value) { nestedPath = value; return this; }
        public Builder innerHitsBucketName(String value) { innerHitsBucketName = value; return this; }
        public Builder options(Map<String, Object> value) { options = value; return this; }
        public Builder preTag(String value) { preTag = value; return this; }
        public Builder postTag(String value) { postTag = value; return this; }
        public SemanticHighlightTarget build() { return new SemanticHighlightTarget(this); }
    }
}
