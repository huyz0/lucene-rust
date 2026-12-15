/*
 * SPDX-License-Identifier: Apache-2.0
 */
package org.lucenerust.opensearch;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.List;

import org.junit.Test;
import org.opensearch.search.DocValueFormat;
import org.opensearch.search.aggregations.BucketOrder;
import org.opensearch.search.aggregations.bucket.terms.StringTerms;
import org.opensearch.search.aggregations.bucket.terms.TermsAggregator;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertThrows;

public class NativeKeywordTermsTest {
    private static StringTerms read(boolean ascending, int limit, long other) throws ReflectiveOperationException {
        BucketOrder order = BucketOrder.compound(BucketOrder.aggregation("p", ascending));
        var terms = new NativeAggregations.Terms("t", "category", DocValueFormat.RAW, null, order,
            new TermsAggregator.BucketCountThresholds(1, 0, 1, limit), true);
        var avg = new NativeAggregations.Metric("p", NativeAggregations.Kind.AVG, "price", NativeAggregations.DOUBLE,
            DocValueFormat.RAW, null, (byte) 0, 3, 0, 0);
        var node = new NativeAggregationTree.TermsNode(null, List.of(new NativeAggregationTree.MetricNode(null, avg)), terms);
        node.avgCandidates = 4;
        ByteBuffer in = ByteBuffer.allocate(512).order(ByteOrder.LITTLE_ENDIAN);
        in.putInt(1).putLong(other).putInt(4);
        for (int i = 0; i < 4; i++) {
            in.putLong(10 - i).putInt(1).put((byte) ('a' + i));
        }
        // a has no price, b and c tie at 3, d wins descending despite the lowest doc count.
        in.putInt(4);
        for (int value : new int[] { 0, 3, 3, 5 }) {
            in.putLong(value == 0 ? 0 : 2).putDouble(2 * value);
            for (int i = 1; i < NativeAggregations.VALUES; i++) {
                in.putDouble(0);
            }
        }
        StringTerms result = (StringTerms) node.read(in.flip(), 1).getFirst();
        assertEquals(0, in.remaining());
        return result;
    }

    @Test
    public void selectsByAverageThenReturnsInKeyOrder() throws ReflectiveOperationException {
        StringTerms desc = read(false, 2, 0);
        assertEquals(List.of("b", "d"), desc.getBuckets().stream().map(StringTerms.Bucket::getKeyAsString).toList());
        assertEquals(18, desc.getSumOfOtherDocCounts());
        StringTerms asc = read(true, 2, 0);
        assertEquals(List.of("b", "c"), asc.getBuckets().stream().map(StringTerms.Bucket::getKeyAsString).toList());
        assertEquals(17, asc.getSumOfOtherDocCounts());
        assertEquals(0, read(false, 4, 0).getSumOfOtherDocCounts());
        assertThrows(IllegalStateException.class, () -> read(false, 2, 1));
    }
}
