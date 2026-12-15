/*
 * SPDX-License-Identifier: Apache-2.0
 */
package org.lucenerust.opensearch;

import java.lang.reflect.Field;

import org.apache.lucene.queries.function.FunctionScoreQuery;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.TermQuery;
import org.opensearch.common.lucene.search.function.CombineFunction;
import org.opensearch.common.lucene.search.function.FunctionScoreQuery.FilterScoreFunction;
import org.opensearch.common.lucene.search.function.FunctionScoreQuery.ScoreMode;
import org.opensearch.common.lucene.search.function.ScoreFunction;
import org.opensearch.common.lucene.search.function.WeightFactorFunction;

/** OpenSearch's boosting query uses Lucene's boostByQuery, distinct from its own function_score. */
final class BoostingEncoder {
    private BoostingEncoder() {}

    private static Object field(Object owner, String name) throws IllegalAccessException {
        Field f = owner == null ? null : Reflect.declared(owner.getClass(), name);
        return f == null ? null : f.get(owner);
    }

    /**
     * At the root there is no enclosing boost to distribute. A matching negative term multiplies
     * the positive term score once, and a filter miss leaves it unchanged. Require the exact
     * Lucene factory result before reusing the native filtered-weight scorer.
     */
    static Query translate(FunctionScoreQuery query) throws IllegalAccessException {
        if (query.getWrappedQuery() instanceof TermQuery positive) {
            Object source = field(query.getSource(), "boost");
            if (field(source, "boost") instanceof Float factor && factor > 0 && factor <= 1
                && field(field(source, "query"), "query") instanceof TermQuery negative
                && query.equals(FunctionScoreQuery.boostByQuery(positive, negative, factor))) {
                ScoreFunction weight = new FilterScoreFunction(negative, new WeightFactorFunction(factor));
                return new org.opensearch.common.lucene.search.function.FunctionScoreQuery(
                    positive, ScoreMode.MULTIPLY, new ScoreFunction[] { weight }, CombineFunction.MULTIPLY, null, Float.MAX_VALUE
                );
            }
        }
        return query;
    }
}
