/*
 * Copyright OpenSearch Contributors
 * Adapted for accelerated-search from Neural Search 3.9.0.0.
 * SPDX-License-Identifier: Apache-2.0
 */
package org.lucenerust.opensearch.neural.highlight.batch.config;

import java.util.Collections;
import java.util.List;


/**
 * Per-request semantic highlighting configuration produced by {@link HighlightConfigResolver}.
 * Holds the list of semantic targets (top-level fields plus inner_hits fields) and the
 * query text extracted from the request's main query.
 */
public class HighlightConfig {

    private final List<SemanticHighlightTarget> targets;

    private final String queryText;

    /** True when at least one semantic target was found. */
    public boolean hasTargets() {
        return targets != null && !targets.isEmpty();
    }

    /** Returns the targets list, or empty list when null. */
    public List<SemanticHighlightTarget> getTargetsOrEmpty() {
        return targets == null ? Collections.emptyList() : targets;
    }

    /** Empty config when the request declares no semantic highlight. */
    public static HighlightConfig empty() {
        return HighlightConfig.builder().targets(Collections.emptyList()).queryText(null).build();
    }

    private HighlightConfig(Builder b) {
        targets = b.targets;
        queryText = b.queryText;
    }

    public List<SemanticHighlightTarget> getTargets() { return targets; }
    public String getQueryText() { return queryText; }

    public static Builder builder() { return new Builder(); }

    public Builder toBuilder() {
        return builder()
            .targets(targets)
            .queryText(queryText);
    }

    public static final class Builder {
        private List<SemanticHighlightTarget> targets;
        private String queryText;

        public Builder targets(List<SemanticHighlightTarget> value) { targets = value; return this; }
        public Builder queryText(String value) { queryText = value; return this; }
        public HighlightConfig build() { return new HighlightConfig(this); }
    }
}
