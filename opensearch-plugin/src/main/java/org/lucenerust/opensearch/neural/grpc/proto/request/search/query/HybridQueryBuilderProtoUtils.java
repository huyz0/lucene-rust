/*
 * Copyright OpenSearch Contributors
 * Adapted for accelerated-search from Neural Search 3.9.0.0.
 * SPDX-License-Identifier: Apache-2.0
 */
package org.lucenerust.opensearch.neural.grpc.proto.request.search.query;

import org.opensearch.index.query.InnerHitContextBuilder;
import org.opensearch.index.query.QueryBuilder;
import org.lucenerust.opensearch.neural.query.HybridQueryBuilder;
import org.opensearch.transport.grpc.spi.QueryBuilderProtoConverterRegistry;
import org.opensearch.protobufs.HybridQuery;
import org.opensearch.protobufs.QueryContainer;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

import static org.lucenerust.opensearch.neural.common.MinClusterVersionUtil.isClusterOnOrAfterMinReqVersionForPaginationInHybridQuery;

/**
 * Utility class for converting HybridQuery Protocol Buffers to OpenSearch objects.
 * This class provides methods to transform Protocol Buffer representations of hybrid queries
 * into their corresponding OpenSearch HybridQueryBuilder implementations for search operations.
 */
final class HybridQueryBuilderProtoUtils {
    private HybridQueryBuilderProtoUtils() {}

    /**
     * Converts a Protocol Buffer HybridQuery to an OpenSearch HybridQueryBuilder.
     * This method follows the exact same pattern as {@link HybridQueryBuilder#fromXContent(org.opensearch.core.xcontent.XContentParser)}
     * to ensure parsing consistency and compatibility with the REST API side.
     *
     * @param hybridQueryProto The Protocol Buffer HybridQuery to convert
     * @param registry The registry to use for converting nested queries
     * @return A configured HybridQueryBuilder instance
     */
    static QueryBuilder fromProto(HybridQuery hybridQueryProto, QueryBuilderProtoConverterRegistry registry) {
        float boost = HybridQueryBuilder.DEFAULT_BOOST;

        Integer paginationDepth = null;
        final List<QueryBuilder> queries = new ArrayList<>();
        QueryBuilder filter = null;
        String queryName = null;

        for (QueryContainer queryContainer : hybridQueryProto.getQueriesList()) {
            if (queries.size() == HybridQueryBuilder.MAX_NUMBER_OF_SUB_QUERIES) {
                throw new IllegalArgumentException(
                    String.format(Locale.ROOT, HybridQueryBuilder.ERROR_MSG_MAX_QUERIES_EXCEEDED, HybridQueryBuilder.NAME)
                );
            }
            QueryBuilder queryBuilder = parseInnerQueryBuilder(queryContainer, registry);
            if (queryBuilder != null) {
                queries.add(queryBuilder);
            }
        }

        if (hybridQueryProto.hasFilter()) {
            filter = parseInnerQueryBuilder(hybridQueryProto.getFilter(), registry);
        }

        if (hybridQueryProto.hasBoost()) {
            boost = hybridQueryProto.getBoost();
            if (boost != HybridQueryBuilder.DEFAULT_BOOST) {
                throw new IllegalArgumentException(
                    String.format(Locale.ROOT, HybridQueryBuilder.ERROR_MSG_BOOST_NOT_SUPPORTED, HybridQueryBuilder.NAME, "boost")
                );
            }
        }

        if (hybridQueryProto.hasXName()) {
            queryName = hybridQueryProto.getXName();
        }

        if (hybridQueryProto.hasPaginationDepth()) {
            paginationDepth = hybridQueryProto.getPaginationDepth();
        }

        if (queries.isEmpty()) {
            throw new IllegalArgumentException(
                String.format(Locale.ROOT, HybridQueryBuilder.ERROR_MSG_QUERIES_REQUIRED, HybridQueryBuilder.NAME)
            );
        }

        HybridQueryBuilder compoundQueryBuilder = new HybridQueryBuilder();
        compoundQueryBuilder.queryName(queryName);
        compoundQueryBuilder.boost(boost);
        if (isClusterOnOrAfterMinReqVersionForPaginationInHybridQuery()) {
            compoundQueryBuilder.paginationDepth(paginationDepth);
        }

        boolean hasInnerHits = false;
        for (QueryBuilder query : queries) {
            if (filter == null) {
                compoundQueryBuilder.add(query);
            } else {
                compoundQueryBuilder.add(query.filter(filter));
            }

            if (hasInnerHits == false) {
                Map<String, InnerHitContextBuilder> innerHits = new HashMap<>();
                InnerHitContextBuilder.extractInnerHits(query, innerHits);
                hasInnerHits = innerHits.isEmpty() == false;
            }
        }

        boolean hasFilter = filter != null;
        boolean hasPagination = paginationDepth != null;
        HybridQueryBuilder.updateQueryStats(hasFilter, hasPagination, hasInnerHits);
        return compoundQueryBuilder;
    }

    /**
     * Parses an inner query from a Protocol Buffer QueryContainer.
     * This is the Proto equivalent of AbstractQueryBuilder.parseInnerQueryBuilder(XContentParser).
     *
     * @param queryContainer The Protocol Buffer QueryContainer to parse
     * @param registry The registry to use for converting the query
     * @return The parsed QueryBuilder
     */
    private static QueryBuilder parseInnerQueryBuilder(QueryContainer queryContainer, QueryBuilderProtoConverterRegistry registry) {
        return registry.fromProto(queryContainer);
    }
}
