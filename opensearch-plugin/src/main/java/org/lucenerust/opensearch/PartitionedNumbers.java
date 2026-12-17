/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.io.ByteArrayOutputStream;
import java.util.Map;
import java.util.regex.Pattern;

import org.apache.lucene.search.MatchAllDocsQuery;
import org.lucenerust.opensearch.painless.PainlessScore;
import org.opensearch.search.aggregations.support.ValuesSourceConfig;
import org.opensearch.search.internal.SearchContext;

import static org.lucenerust.opensearch.NativeAggregationTree.writeLong;
import static org.lucenerust.opensearch.NativeAggregationTree.writeString;
import static org.lucenerust.opensearch.NativeAggregations.writeInt;

/** A match-all numeric tree on a leaf split into document ranges. See agg_tree/partition.rs. */
final class PartitionedNumbers {
    private static final Pattern MULTIPLY = Pattern.compile("doc\\['([A-Za-z0-9_.]+)'\\]\\.value\\s*\\*\\s*([1-9][0-9]{0,8})");
    private PartitionedNumbers() {}

    static byte[] plan(SearchContext ctx, NativeAggregationTree.Tree tree) {
        var reader = ctx.searcher().getIndexReader();
        if (reader.leaves().size() != 1 || reader.hasDeletions() || tree.main().size() != 1
            || !tree.global().isEmpty() || !(ctx.query() instanceof MatchAllDocsQuery)
            || ctx.parsedPostFilter() != null || ctx.minimumScore() != null || NativeProfile.requested(ctx)) {
            return null;
        }
        var node = tree.main().getFirst();
        if (node.missing != null || node.script != null) {
            return null;
        }
        var slices = ctx.searcher().getSlices();
        if (slices.length < 2 || slices.length > 32) {
            return null;
        }
        var out = new ByteArrayOutputStream();
        out.write(1);
        out.write(25); // AGG_SHARD
        out.write(8);
        writeInt(out, slices.length);
        for (var slice : slices) {
            if (slice.partitions.length != 1) {
                return null;
            }
            var p = slice.partitions[0];
            writeInt(out, p.minDocId);
            writeInt(out, Math.min(p.maxDocId, reader.maxDoc()));
        }
        if (node instanceof NativeAggregationTree.HistogramNode h) {
            return histogram(h, out) ? out.toByteArray() : null;
        }
        if (node instanceof NativeAggregationTree.ScriptMetricNode m && m.metric.kind() == NativeAggregations.Kind.AVG) {
            try {
                var factory = ctx.aggregations().factories().getFactories()[0];
                var config = (ValuesSourceConfig) NativeAggregationTree.get(factory, "config");
                if (config.fieldContext() != null || config.script() == null) {
                    return null;
                }
                Object[] spec = PainlessScore.sourceAndParams(config.script());
                if (spec == null || !(spec[0] instanceof String source) || !(spec[1] instanceof Map<?, ?> params) || !params.isEmpty()) {
                    return null;
                }
                var match = MULTIPLY.matcher(source.trim());
                if (!match.matches()) {
                    return null;
                }
                var type = ctx.mapperService().fieldType(match.group(1));
                if (type == null || !NativeAggregations.hasOwnDocValues(type) || NativeAggregations.valueKind(type) != NativeAggregations.DOUBLE) {
                    return null;
                }
                out.write(0);
                writeString(out, type.name());
                out.write(NativeAggregations.DOUBLE);
                writeLong(out, Double.doubleToRawLongBits(Double.parseDouble(match.group(2))));
                return out.toByteArray();
            } catch (ReflectiveOperationException e) {
                return null;
            }
        }
        return null;
    }

    private static boolean histogram(NativeAggregationTree.HistogramNode h, ByteArrayOutputStream out) {
        if (h.subs.size() > 1 || h.hardBounds != null || Double.compare(h.offset, 0.0) != 0
            || !Double.isFinite(h.interval) || h.interval <= 0
            || (h.valueKind != NativeAggregations.LONG && h.valueKind != NativeAggregations.DOUBLE)) {
            return false;
        }
        out.write(h.subs.isEmpty() ? 1 : 2);
        writeString(out, h.field);
        out.write(h.valueKind);
        writeLong(out, Double.doubleToRawLongBits(h.interval));
        if (!h.subs.isEmpty()) {
            var sub = h.subs.getFirst();
            if (sub.getClass() != NativeAggregationTree.MetricNode.class || sub.missing != null || sub.script != null) {
                return false;
            }
            var metric = ((NativeAggregationTree.MetricNode) sub).metric;
            if (metric.kind() != NativeAggregations.Kind.STATS || metric.valueKind() != NativeAggregations.LONG
                || metric.source() != NativeAggregations.DOC_VALUES) {
                return false;
            }
            writeString(out, metric.field());
        }
        return true;
    }
}
