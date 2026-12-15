/*
 * SPDX-License-Identifier: Apache-2.0
 */
package org.lucenerust.opensearch;

import java.util.List;
import java.util.function.LongPredicate;

import org.apache.lucene.index.DocValues;
import org.lucenerust.opensearch.NativeAggregationTree.MetricNode;
import org.lucenerust.opensearch.NativeAggregationTree.Node;
import org.lucenerust.opensearch.NativeAggregationTree.TermsNode;
import org.opensearch.search.aggregations.AggregatorBase;
import org.opensearch.search.aggregations.AggregatorFactory;
import org.opensearch.search.aggregations.BucketOrder;
import org.opensearch.search.aggregations.bucket.terms.StringTerms;
import org.opensearch.search.aggregations.support.ValuesSourceConfig;
import org.opensearch.search.internal.SearchContext;

/** Keyword terms planning and shard selection for the native aggregation tree. */
final class NativeKeywordTerms {
    private NativeKeywordTerms() {}

    static TermsNode node(SearchContext ctx, AggregatorFactory f, AggregatorBase agg, boolean top, List<Node> subs,
                          ValuesSourceConfig config, String field) throws Exception {
        String avg = top && config.missing() == null && subs.size() == 1 && subs.getFirst() instanceof MetricNode m
            && m.metric.kind() == NativeAggregations.Kind.AVG && m.script == null
            && m.getClass() == MetricNode.class ? m.metric.name() : null;
        NativeAggregations.Terms t = NativeAggregations.termsSpec(ctx, f, config, avg);
        // min_doc_count 0: every term an empty bucket, none of
        // which has sub-aggregations.
        if (t == null || (t.thresholds().getMinDocCount() == 0 && subs.isEmpty() == false)) {
            return null;
        }
        TermsNode node = new TermsNode(agg, subs, t);
        if (NativeAggregations.orderCode(t.order()) < 0) {
            // Sum of segment dictionary sizes bounds the union, even with deletes.
            // Limit extra metric work and never rank a count-truncated list.
            long bound = 0;
            for (var leaf : ctx.searcher().getIndexReader().leaves()) {
                bound += DocValues.getSortedSet(leaf.reader(), field).getValueCount();
                if (bound > 1024) {
                    return null;
                }
            }
            node.avgCandidates = Math.max(1, (int) bound);
        }
        if (NativeAggregations.hasIncludeExclude(f)) {
            node.accepted = acceptedOrdinals(agg);
            if (node.accepted == null) {
                return null;
            }
        }
        return node;
    }

    /**
     * A keyword {@code terms} aggregator's {@code include}/{@code exclude} as the bits of the global
     * ordinals it accepts: GlobalOrdinalsStringTermsAggregator's {@code acceptedGlobalOrdinals} (built
     * by {@code IncludeExclude.OrdinalsFilter} over its missing-replaced values) asked of each of its
     * {@code valueCount} ordinals. Null for another aggregator (an {@code execution_hint: map} one).
     */
    static long[][] acceptedOrdinals(AggregatorBase agg) throws ReflectiveOperationException {
        if (Reflect.inHierarchy(agg.getClass(), "acceptedGlobalOrdinals") == null
            || Reflect.inHierarchy(agg.getClass(), "valueCount") == null) {
            return null;
        }
        LongPredicate accepted = (LongPredicate) NativeAggregationTree.get(agg, "acceptedGlobalOrdinals");
        long count = (long) NativeAggregationTree.get(agg, "valueCount");
        if (count < 0 || (count + 63) / 64 > Integer.MAX_VALUE) {
            return null;
        }
        long[] words = new long[(int) ((count + 63) / 64)];
        for (long ord = 0; ord < count; ord++) {
            if (accepted.test(ord)) {
                words[(int) (ord >>> 6)] |= 1L << (ord & 63);
            }
        }
        return new long[][] { { count }, words };
    }

    /** Match the shard queue, then restore the key order expected by the merging reducer. */
    static long trimByAverage(List<StringTerms.Bucket> buckets, BucketOrder order, int limit) {
        if (buckets.size() <= limit) {
            return 0;
        }
        buckets.sort(order.comparator());
        List<StringTerms.Bucket> discarded = buckets.subList(limit, buckets.size());
        long other = 0;
        for (StringTerms.Bucket bucket : discarded) {
            other += bucket.getDocCount();
        }
        discarded.clear();
        buckets.sort(BucketOrder.key(true).comparator());
        return other;
    }
}
