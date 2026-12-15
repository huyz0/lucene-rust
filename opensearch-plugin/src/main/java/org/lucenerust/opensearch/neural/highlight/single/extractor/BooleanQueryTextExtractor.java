/*
 * Copyright OpenSearch Contributors
 * Adapted for accelerated-search from Neural Search 3.9.0.0.
 * SPDX-License-Identifier: Apache-2.0
 */
package org.lucenerust.opensearch.neural.highlight.single.extractor;

import org.apache.lucene.search.BooleanClause;
import org.apache.lucene.search.BooleanQuery;
import org.apache.lucene.search.Query;


/**
 * Extractor for boolean queries
 */
public class BooleanQueryTextExtractor implements QueryTextExtractor {
    private static final org.apache.logging.log4j.Logger log = org.apache.logging.log4j.LogManager.getLogger(BooleanQueryTextExtractor.class);

    private final QueryTextExtractorRegistry registry;

    public BooleanQueryTextExtractor(QueryTextExtractorRegistry registry) {
        this.registry = registry;
    }

    @Override
    public String extractQueryText(Query query, String fieldName) {
        BooleanQuery booleanQuery = toQueryType(query, BooleanQuery.class);

        StringBuilder sb = new StringBuilder();

        for (BooleanClause clause : booleanQuery.clauses()) {
            // Skip MUST_NOT clauses as they represent negative terms
            if (clause.isProhibited()) {
                continue;
            }

            try {
                String clauseText = registry.extractQueryText(clause.query(), fieldName);
                if (clauseText.isEmpty() == false) {
                    if (sb.isEmpty() == false) {
                        sb.append(" ");
                    }
                    sb.append(clauseText);
                }
            } catch (IllegalArgumentException e) {
                log.warn("Failed to extract text from clause {}: {}", clause, e.getMessage(), e);
            }
        }

        return sb.toString();
    }
}
