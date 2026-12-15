/*
 * SPDX-License-Identifier: Apache-2.0
 */
package org.lucenerust.opensearch;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.PriorityQueue;

import org.apache.lucene.index.DocValues;
import org.apache.lucene.util.BytesRef;
import org.lucenerust.opensearch.NativeAggregationTree.Node;
import org.opensearch.common.collect.Tuple;
import org.opensearch.common.util.SetBackedScalingCuckooFilter;
import org.opensearch.index.mapper.KeywordFieldMapper;
import org.opensearch.search.DocValueFormat;
import org.opensearch.search.aggregations.AggregatorBase;
import org.opensearch.search.aggregations.AggregatorFactory;
import org.opensearch.search.aggregations.BucketOrder;
import org.opensearch.search.aggregations.InternalAggregation;
import org.opensearch.search.aggregations.InternalAggregations;
import org.opensearch.search.aggregations.bucket.terms.InternalMultiTerms;
import org.opensearch.search.aggregations.bucket.terms.StringRareTerms;
import org.opensearch.search.aggregations.bucket.terms.StringRareTermsAggregator;
import org.opensearch.search.aggregations.bucket.terms.TermsAggregator;
import org.opensearch.search.aggregations.support.ValuesSourceConfig;
import org.opensearch.search.internal.SearchContext;

import static org.lucenerust.opensearch.NativeAggregationTree.get;

/** Keyword aggregations which need every candidate before their shard-side selection. */
final class NativeTermSets {
    private NativeTermSets() {}

    private static boolean keyword(ValuesSourceConfig config) {
        return NativeFieldMetrics.plain(config) && config.fieldContext().fieldType() instanceof KeywordFieldMapper.KeywordFieldType;
    }

    private static long cardinality(SearchContext ctx, String field, long limit) throws IOException {
        long count = 0;
        for (var leaf : ctx.searcher().getIndexReader().leaves()) {
            count += DocValues.getSortedSet(leaf.reader(), field).getValueCount();
            if (count > limit) {
                break;
            }
        }
        return count;
    }

    static Node rare(SearchContext ctx, AggregatorBase agg, ValuesSourceConfig config) throws Exception {
        if (!(agg instanceof StringRareTermsAggregator) || !keyword(config) || get(agg, "filter") != null) {
            return null;
        }
        String field = config.fieldContext().field();
        if (cardinality(ctx, field, 4096) > 4096) {
            return null;
        }
        var ctor = StringRareTerms.class.getDeclaredConstructor(String.class, BucketOrder.class, Map.class, DocValueFormat.class,
            List.class, long.class, SetBackedScalingCuckooFilter.class);
        ctor.setAccessible(true);
        BucketOrder order = BucketOrder.compound(BucketOrder.count(true), BucketOrder.key(true));
        long max = (long) get(agg, "maxDocCount");
        return new Node(agg, List.of()) {
            @Override
            void write(ByteArrayOutputStream out) {
                out.write(NativeSignificantTerms.SIGNIFICANT_TERMS);
                out.write(2); // term bytes in first-collected order
                NativeAggregationTree.writeString(out, field);
                writeSubs(out);
            }

            @Override
            List<InternalAggregation> read(ByteBuffer in, int n) throws ReflectiveOperationException {
                count(in, 1);
                in.getLong();
                int total = in.getInt();
                // Use the aggregator's seeded, breaker-accounted filter for each search slice.
                var filter = (SetBackedScalingCuckooFilter) get(agg.buildEmptyAggregation(), "filter");
                List<StringRareTerms.Bucket> rare = new ArrayList<>();
                for (int i = 0; i < total; i++) {
                    BytesRef key = term(in);
                    long docs = in.getLong();
                    if (docs <= max) {
                        rare.add(new StringRareTerms.Bucket(key, docs, InternalAggregations.EMPTY, config.format()));
                    } else {
                        filter.add(key);
                    }
                }
                rare.sort(order.comparator());
                return List.of(ctor.newInstance(agg.name(), order, agg.metadata(), config.format(), rare, max, filter));
            }
        };
    }

    private static BytesRef term(ByteBuffer in) {
        byte[] bytes = new byte[in.getInt()];
        in.get(bytes);
        return new BytesRef(bytes);
    }

    static Node multi(SearchContext ctx, AggregatorBase agg, AggregatorFactory f) throws Exception {
        if (!(get(f, "configs") instanceof List<?> configs) || configs.size() != 2) {
            return null;
        }
        List<String> fields = new ArrayList<>();
        List<DocValueFormat> formats = new ArrayList<>();
        long product = 1;
        for (Object entry : configs) {
            if (!(entry instanceof Tuple<?, ?> pair) || pair.v2() != null
                || !(pair.v1() instanceof ValuesSourceConfig c) || !keyword(c)) {
                return null;
            }
            String field = c.fieldContext().field();
            long limit = 65535 / product;
            long count = cardinality(ctx, field, limit);
            if (count > limit) {
                return null;
            }
            product *= Math.max(1, count);
            fields.add(field);
            formats.add(c.format());
        }
        var thresholds = (TermsAggregator.BucketCountThresholds) get(agg, "bucketCountThresholds");
        BucketOrder order = (BucketOrder) get(agg, "order");
        int shard = thresholds.getShardSize();
        if (shard < 1 || thresholds.getShardMinDocCount() != 0 || thresholds.getMinDocCount() < 1
            || NativeAggregations.orderCode(order) != 0) {
            return null;
        }
        boolean error = (boolean) get(agg, "showTermDocCountError");
        Node all = NativeComposite.keywordProduct(agg, fields, (int) product, ctx.searcher().getIndexReader().leaves().size());
        return new Node(agg, List.of()) {
            @Override
            void write(ByteArrayOutputStream out) {
                all.write(out);
            }

            @Override
            List<InternalAggregation> read(ByteBuffer in, int n) {
                int total = in.getInt();
                var winners = new PriorityQueue<InternalMultiTerms.Bucket>(order.comparator().reversed());
                long other = 0;
                for (int i = 0; i < total; i++) {
                    long docs = in.getLong();
                    // Composite visits keys in ascending order. A later tie loses the
                    // default count-descending, key-ascending shard order.
                    boolean skip = winners.size() == shard && docs <= winners.element().getDocCount();
                    List<Object> keys = skip ? List.of() : new ArrayList<>(2);
                    for (int j = 0; j < 2; j++) {
                        if (in.get() != 3) {
                            throw new IllegalStateException("expected keyword composite key");
                        }
                        if (skip) {
                            int length = in.getInt();
                            if (length < 0 || length > in.remaining()) {
                                throw new IllegalStateException("invalid keyword length");
                            }
                            in.position(in.position() + length);
                        } else {
                            keys.add(term(in));
                        }
                    }
                    if (skip) {
                        other += docs;
                        continue;
                    }
                    winners.add(new InternalMultiTerms.Bucket(keys, docs, InternalAggregations.EMPTY, error, 0, formats));
                    if (winners.size() > shard) {
                        other += winners.remove().getDocCount();
                    }
                }
                List<InternalMultiTerms.Bucket> buckets = new ArrayList<>(winners);
                buckets.sort(BucketOrder.key(true).comparator());
                return List.of(new InternalMultiTerms(agg.name(), BucketOrder.key(true), order, agg.metadata(),
                    shard, error, other, 0, formats, buckets, thresholds));
            }
        };
    }
}
