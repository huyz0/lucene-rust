/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import org.apache.lucene.search.TotalHits;
import org.opensearch.search.builder.SearchSourceBuilder;
import org.opensearch.search.internal.SearchContext;

/** The page and total requested by the client, shared by both direct routes. */
record DirectWindow(int from, int size, int trackUpTo) {
    /** Return null if the search action must validate or collect this page. */
    static DirectWindow plan(SearchSourceBuilder source, int maxWindow) {
        int size = source.size() < 0 ? 10 : source.size();
        int from = Math.max(source.from(), 0);
        // URL parameters can override a size-zero aggregation after the body shape was checked.
        if (source.aggregations() != null && size != 0
            || (long) from + size > Math.min(DirectSearch.MAX_SIZE, maxWindow)
            || source.searchAfter() != null && (source.sorts() == null || from > 0)) {
            return null;
        }
        Integer tracked = source.trackTotalHitsUpTo();
        return new DirectWindow(from, size, tracked == null ? SearchContext.DEFAULT_TRACK_TOTAL_HITS_UP_TO : tracked);
    }

    int room() {
        return from + size;
    }

    /** Native zero disables collection. A numeric zero with hits needs to distinguish no matches from some. */
    long countLimit() {
        return switch (trackUpTo) {
            case SearchContext.TRACK_TOTAL_HITS_DISABLED -> 0;
            case SearchContext.TRACK_TOTAL_HITS_ACCURATE -> Long.MAX_VALUE;
            case 0 -> size == 0 ? 0 : 1;
            default -> trackUpTo;
        };
    }

    /** OpenSearch's size-zero collector reports a lower bound at threshold zero even for an empty result. */
    TotalHits total(long found, boolean lowerBound) {
        if (trackUpTo == SearchContext.TRACK_TOTAL_HITS_DISABLED) {
            return null;
        }
        long limit = trackUpTo == SearchContext.TRACK_TOTAL_HITS_ACCURATE ? Long.MAX_VALUE : trackUpTo;
        if (limit == 0 && size == 0) {
            return new TotalHits(0, TotalHits.Relation.GREATER_THAN_OR_EQUAL_TO);
        }
        return new TotalHits(Math.min(found, limit), lowerBound || found > limit
            ? TotalHits.Relation.GREATER_THAN_OR_EQUAL_TO : TotalHits.Relation.EQUAL_TO);
    }
}
