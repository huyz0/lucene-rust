/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import org.apache.lucene.search.TotalHits;
import org.junit.Test;
import org.opensearch.search.builder.SearchSourceBuilder;
import org.opensearch.search.internal.SearchContext;

import static org.junit.Assert.*;

public class DirectWindowTest {
    @Test
    public void pageMustFitBothLimitsWithoutOverflow() {
        SearchSourceBuilder source = new SearchSourceBuilder();
        assertEquals(new DirectWindow(0, 10, SearchContext.DEFAULT_TRACK_TOTAL_HITS_UP_TO), DirectWindow.plan(source, 100));
        assertEquals(100, DirectWindow.plan(source.from(99).size(1), 100).room());
        assertNull(DirectWindow.plan(source, 99));
        assertNull(DirectWindow.plan(source.size(2), 200));
        assertNull(DirectWindow.plan(source.from(Integer.MAX_VALUE), 200));
    }

    @Test
    public void numericZeroDiffersFromDisabledAndDependsOnPageSize() {
        SearchSourceBuilder source = new SearchSourceBuilder().trackTotalHits(false);
        DirectWindow disabled = DirectWindow.plan(source, 100);
        assertEquals(0, disabled.countLimit());
        assertNull(disabled.total(0, false));
        DirectWindow zero = DirectWindow.plan(source.trackTotalHitsUpTo(0), 100);
        assertEquals(1, zero.countLimit());
        assertEquals(new TotalHits(0, TotalHits.Relation.EQUAL_TO), zero.total(0, false));
        TotalHits bound = new TotalHits(0, TotalHits.Relation.GREATER_THAN_OR_EQUAL_TO);
        assertEquals(bound, zero.total(1, false));
        DirectWindow count = DirectWindow.plan(source.size(0), 100);
        assertEquals(0, count.countLimit());
        assertEquals(bound, count.total(0, false));
    }

    @Test
    public void totalsRetainShardBoundsAndExactLongValues() {
        DirectWindow window = new DirectWindow(0, 1, 3);
        assertEquals(new TotalHits(3, TotalHits.Relation.EQUAL_TO), window.total(3, false));
        assertEquals(new TotalHits(3, TotalHits.Relation.GREATER_THAN_OR_EQUAL_TO), window.total(3, true));
        assertEquals(window.total(3, true), window.total(5, false));
        DirectWindow exact = DirectWindow.plan(new SearchSourceBuilder().trackTotalHits(true), 100);
        assertEquals(Long.MAX_VALUE, exact.countLimit());
        assertEquals(new TotalHits(1L << 33, TotalHits.Relation.EQUAL_TO), exact.total(1L << 33, false));
    }
}
