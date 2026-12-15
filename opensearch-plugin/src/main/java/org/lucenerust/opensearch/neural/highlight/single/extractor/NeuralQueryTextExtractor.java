/*
 * Copyright OpenSearch Contributors
 * Adapted for accelerated-search from Neural Search 3.9.0.0.
 * SPDX-License-Identifier: Apache-2.0
 */
package org.lucenerust.opensearch.neural.highlight.single.extractor;

import org.apache.lucene.search.Query;
import org.lucenerust.opensearch.neural.query.NeuralKNNQuery;

/**
 * Extractor for neural queries
 */
public class NeuralQueryTextExtractor implements QueryTextExtractor {

    @Override
    public String extractQueryText(Query query, String fieldName) {
        NeuralKNNQuery neuralQuery = toQueryType(query, NeuralKNNQuery.class);
        return neuralQuery.getOriginalQueryText();
    }
}
