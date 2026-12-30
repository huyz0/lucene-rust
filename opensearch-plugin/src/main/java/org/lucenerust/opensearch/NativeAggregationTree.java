/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import org.apache.lucene.index.LeafReaderContext;
import org.apache.lucene.search.MatchAllDocsQuery;
import org.apache.lucene.search.Query;
import org.apache.lucene.util.BytesRef;
import org.opensearch.common.Rounding;
import org.opensearch.common.util.BigArrays;
import org.opensearch.index.mapper.DateFieldMapper;
import org.opensearch.index.mapper.DocCountFieldMapper;
import org.opensearch.index.mapper.KeywordFieldMapper;
import org.opensearch.index.mapper.MappedFieldType;
import org.opensearch.search.DocValueFormat;
import org.opensearch.search.aggregations.Aggregator;
import org.opensearch.search.aggregations.AggregatorBase;
import org.opensearch.search.aggregations.AggregatorFactories;
import org.opensearch.search.aggregations.AggregatorFactory;
import org.opensearch.search.aggregations.BucketOrder;
import org.opensearch.search.aggregations.GlobalAggCollectorManager;
import org.opensearch.search.aggregations.InternalAggregation;
import org.opensearch.search.aggregations.InternalAggregations;
import org.opensearch.search.aggregations.MultiBucketCollector;
import org.opensearch.search.aggregations.NonGlobalAggCollectorManager;
import org.opensearch.search.aggregations.bucket.filter.InternalFilters;
import org.opensearch.search.aggregations.bucket.histogram.DoubleBounds;
import org.opensearch.search.aggregations.bucket.histogram.InternalDateHistogram;
import org.opensearch.search.aggregations.bucket.histogram.InternalHistogram;
import org.opensearch.search.aggregations.bucket.histogram.LongBounds;
import org.opensearch.search.aggregations.bucket.range.InternalRange;
import org.opensearch.search.aggregations.bucket.range.RangeAggregator;
import org.opensearch.search.aggregations.bucket.terms.DoubleTerms;
import org.opensearch.search.aggregations.bucket.terms.LongTerms;
import org.opensearch.search.aggregations.bucket.terms.StringTerms;
import org.opensearch.search.aggregations.metrics.AbstractHyperLogLogPlusPlus;
import org.opensearch.search.aggregations.support.CoreValuesSourceType;
import org.opensearch.search.aggregations.support.ValuesSource;
import org.opensearch.search.aggregations.support.ValuesSourceConfig;
import org.opensearch.search.internal.SearchContext;

import org.opensearch.core.common.io.stream.StreamInput;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.time.Instant;
import java.time.ZoneId;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.List;
import java.util.Map;
import java.util.function.Predicate;

/**
 * Aggregation trees that run natively: {@code histogram}, {@code date_histogram},
 * {@code range}/{@code date_range}, {@code filter}, {@code filters}, {@code global}, keyword
 * and numeric {@code terms}, {@code cardinality} and the metrics of {@link NativeAggregations}, nested in any
 * combination -- what {@link NativeAggregations#plan} (flat metrics and {@code terms} only) does
 * not take.
 *
 * <p>{@link #plan} walks OpenSearch's own aggregator factories beside the aggregators its
 * collector manager built from them (so every parameter is the one OpenSearch resolved: the
 * sorted ranges, the rounding, the bounds, the {@code shard_size}), {@link Tree#blob} is the tree
 * blob {@code agg_tree.rs} decodes, and {@link Tree#build} makes the shard results those
 * aggregators would build -- through their own empty results and factories wherever OpenSearch
 * exposes them.
 */
@SuppressWarnings("deprecation") // Rounding.offset(), which DateHistogramAggregator itself reads
public final class NativeAggregationTree {
    static final byte METRIC = 0;
    static final byte CARDINALITY = 1;
    static final byte TERMS = 2;
    static final byte HISTOGRAM = 3;
    static final byte DATE_HISTOGRAM = 4;
    static final byte RANGE = 5;
    static final byte FILTERS = 6;
    static final byte GLOBAL = 7;
    static final byte NUMERIC_TERMS = 8;
    /** A prefix: the next node's {@code missing} value ({@code AGG_MISSING}). */
    static final byte MISSING = 9;
    static final byte COMPOSITE = 10;
    static final byte NESTED = 15;
    static final byte REVERSE_NESTED = 16;
    /** A metric over a Painless script's values ({@link ScriptMetricNode}). */
    static final byte SCRIPT_METRIC = 18;
    /** A prefix: the next node reads a Painless script's values ({@code AGG_SCRIPT_VALUES}). */
    static final byte SCRIPT_VALUES = 19;
    static final byte WEIGHTED_AVG = 20;
    static final byte GEO_POINTS = 21;
    static final byte GEO_GRID = 22;
    static final byte GEO_DISTANCE = 23;
    /** {@code date_histogram} unit codes, in the order {@code agg_tree.rs} lists them. */
    private static final Rounding.DateTimeUnit[] UNITS = {
        Rounding.DateTimeUnit.WEEK_OF_WEEKYEAR,
        Rounding.DateTimeUnit.YEAR_OF_CENTURY,
        Rounding.DateTimeUnit.QUARTER_OF_YEAR,
        Rounding.DateTimeUnit.MONTH_OF_YEAR,
        Rounding.DateTimeUnit.DAY_OF_MONTH,
        Rounding.DateTimeUnit.HOUR_OF_DAY,
        Rounding.DateTimeUnit.MINUTES_OF_HOUR,
        Rounding.DateTimeUnit.SECOND_OF_MINUTE };
    private static final byte UNIT_INTERVAL = 8;

    private static final String AGGS = "org.opensearch.search.aggregations.";
    private static final Field METADATA = field(AggregatorFactory.class, "metadata");
    private static final Field SUB_FACTORIES = field(AggregatorFactory.class, "factories");
    private static final Field CONFIG = field(
        org.opensearch.search.aggregations.support.ValuesSourceAggregatorFactory.class,
        "config"
    );

    private NativeAggregationTree() {}

    /** One aggregation of the tree: its blob entry and how its result is built. */
    abstract static class Node {
        final AggregatorBase agg;
        final List<Node> subs;
        /** The field's {@code missing} value in its column's encoding ({@link #missing}), or null. */
        Long missing;
        /** A Painless script's spec whose values replace the field's, or null. */
        byte[] script;
        /** The script's values are longs ({@code ScriptLongValues}), not doubles. */
        boolean scriptLong;
        /** The script maps the values of a field of this kind ({@code _value}); -1: it replaces them. */
        byte scriptInput = -1;
        /** The scaling factor of a scaled_float {@link #scriptInput}. */
        double scriptScale;

        Node(AggregatorBase agg, List<Node> subs) {
            this.agg = agg;
            this.subs = subs;
        }

        abstract void write(ByteArrayOutputStream out);

        /** The node behind its {@code missing} prefix, when it has one. */
        final void emit(ByteArrayOutputStream out) {
            if (missing != null) {
                out.write(MISSING);
                writeLong(out, missing);
            }
            if (script != null) {
                out.write(SCRIPT_VALUES);
                if (scriptInput >= 0) {
                    out.write(2);
                    out.write(scriptInput);
                    if (scriptInput == NativeAggregations.SCALED) {
                        writeLong(out, Double.doubleToRawLongBits(scriptScale));
                    }
                } else {
                    out.write(scriptLong ? 1 : 0);
                }
                out.writeBytes(script);
            }
            write(out);
        }

        /** Its results for {@code n} owning buckets, read off the native result. */
        abstract List<InternalAggregation> read(ByteBuffer in, int n) throws ReflectiveOperationException;

        void writeSubs(ByteArrayOutputStream out) {
            out.write(subs.size());
            for (Node s : subs) {
                s.emit(out);
            }
        }

        /** Each sub-aggregation's results for {@code n} owning buckets, gathered per bucket. */
        List<InternalAggregations> readSubs(ByteBuffer in, int n) throws ReflectiveOperationException {
            if (subs.isEmpty()) {
                return java.util.Collections.nCopies(n, InternalAggregations.EMPTY);
            }
            List<List<InternalAggregation>> per = new ArrayList<>(n);
            for (int i = 0; i < n; i++) {
                per.add(new ArrayList<>(subs.size()));
            }
            for (Node s : subs) {
                List<InternalAggregation> r = s.read(in, n);
                for (int i = 0; i < n; i++) {
                    per.get(i).add(r.get(i));
                }
            }
            List<InternalAggregations> out = new ArrayList<>(n);
            for (List<InternalAggregation> p : per) {
                out.add(InternalAggregations.from(p));
            }
            return out;
        }

        InternalAggregations emptySubs() {
            List<InternalAggregation> out = new ArrayList<>();
            for (Aggregator a : agg.subAggregators()) {
                out.add(a.buildEmptyAggregation());
            }
            return InternalAggregations.from(out);
        }

        static int count(ByteBuffer in, int n) {
            int got = in.getInt();
            if (got != n) {
                throw new IllegalStateException("native aggregation result for " + got + " buckets, expected " + n);
            }
            return got;
        }
    }

    /** A metric over a Painless aggregation script's values: its needs, then the script. */
    static final class ScriptMetricNode extends MetricNode {
        final byte[] script;

        ScriptMetricNode(AggregatorBase agg, NativeAggregations.Metric metric, byte[] script) {
            super(agg, metric);
            this.script = script;
        }

        @Override
        void write(ByteArrayOutputStream out) {
            out.write(SCRIPT_METRIC);
            out.write(metric.needs());
            out.writeBytes(script);
        }
    }

    static class MetricNode extends Node {
        final NativeAggregations.Metric metric;

        MetricNode(AggregatorBase agg, NativeAggregations.Metric metric) {
            super(agg, List.of());
            this.metric = metric;
        }

        @Override
        void write(ByteArrayOutputStream out) {
            out.write(METRIC);
            out.write(metric.valueKind());
            if (metric.valueKind() == NativeAggregations.SCALED) {
                writeLong(out, Double.doubleToRawLongBits(metric.scale()));
            }
            out.write(metric.source());
            out.write(metric.needs());
            writeString(out, metric.field());
        }

        @Override
        List<InternalAggregation> read(ByteBuffer in, int n) {
            count(in, n);
            List<InternalAggregation> out = new ArrayList<>(n);
            long[] counts = new long[1];
            double[] values = new double[NativeAggregations.VALUES];
            for (int i = 0; i < n; i++) {
                counts[0] = in.getLong();
                for (int v = 0; v < values.length; v++) {
                    values[v] = in.getDouble();
                }
                out.add(NativeAggregations.Plan.metric(metric, counts, values, 0));
            }
            return out;
        }
    }

    static final class CardinalityNode extends Node {
        final String field;
        /** 0 keyword, else 1 + the value kind. */
        final byte kind;
        final int precision;

        CardinalityNode(AggregatorBase agg, String field, byte kind, int precision) {
            super(agg, List.of());
            this.field = field;
            this.kind = kind;
            this.precision = precision;
        }

        @Override
        void write(ByteArrayOutputStream out) {
            out.write(CARDINALITY);
            out.write(kind);
            out.write(precision);
            writeString(out, field);
        }

        /**
         * Each bucket's sketch as the native side built it -- the hashes {@code CardinalityAggregator}
         * collects into a {@code HyperLogLogPlusPlus}, written as {@code writeTo} writes it -- read back
         * with {@code readFrom}, as a shard's sketch arriving at the coordinating node is.
         */
        @Override
        List<InternalAggregation> read(ByteBuffer in, int n) throws ReflectiveOperationException {
            count(in, n);
            List<InternalAggregation> out = new ArrayList<>(n);
            for (int i = 0; i < n; i++) {
                int len = in.getInt();
                if (len == 0) {
                    // CardinalityAggregator.buildAggregation: a bucket that saw nothing.
                    out.add(agg.buildEmptyAggregation());
                    continue;
                }
                AbstractHyperLogLogPlusPlus counts;
                try {
                    StreamInput sketch = StreamInput.wrap(in.array(), in.arrayOffset() + in.position(), len);
                    counts = AbstractHyperLogLogPlusPlus.readFrom(sketch, BigArrays.NON_RECYCLING_INSTANCE);
                } catch (IOException e) {
                    throw new IllegalStateException("accelerated-search: unreadable cardinality sketch", e);
                }
                in.position(in.position() + len);
                out.add(CARDINALITY_CTOR.newInstance(agg.name(), counts, agg.metadata()));
            }
            return out;
        }
    }

    static final class TermsNode extends Node {
        final NativeAggregations.Terms terms;
        /** The {@code missing} term, or null. */
        BytesRef missingTerm;
        /** {@code include}/{@code exclude}: the ordinal count and the accepted ones' bits, or null. */
        long[][] accepted;
        int avgCandidates;

        TermsNode(AggregatorBase agg, List<Node> subs, NativeAggregations.Terms terms) {
            super(agg, subs);
            this.terms = terms;
        }

        @Override
        void write(ByteArrayOutputStream out) {
            out.write(TERMS);
            // Key order keeps all candidates until the metric results are available.
            terms.write(out, avgCandidates == 0 ? terms.thresholds().getShardSize() : avgCandidates);
            out.write(NativeAggregations.orderCode(avgCandidates == 0 ? terms.order() : BucketOrder.key(true)));
            // Flags: 1, min_doc_count 0; 2, a missing term follows; 4, the accepted ordinals.
            out.write(
                (terms.thresholds().getMinDocCount() == 0 ? 1 : 0) | (missingTerm != null ? 2 : 0) | (accepted != null ? 4 : 0)
            );
            if (missingTerm != null) {
                writeBytes(out, missingTerm);
            }
            if (accepted != null) {
                writeLong(out, accepted[0][0]);
                NativeAggregations.writeInt(out, accepted[1].length);
                for (long w : accepted[1]) {
                    writeLong(out, w);
                }
            }
            writeSubs(out);
        }

        @Override
        List<InternalAggregation> read(ByteBuffer in, int n) throws ReflectiveOperationException {
            count(in, n);
            long[] other = new long[n];
            List<List<Object[]>> per = new ArrayList<>(n);
            int total = 0;
            for (int i = 0; i < n; i++) {
                other[i] = in.getLong();
                int m = in.getInt();
                List<Object[]> list = new ArrayList<>(m);
                for (int b = 0; b < m; b++) {
                    long docs = in.getLong();
                    byte[] term = new byte[in.getInt()];
                    in.get(term);
                    list.add(new Object[] { docs, term });
                }
                per.add(list);
                total += m;
            }
            List<InternalAggregations> subAggs = readSubs(in, total);
            List<InternalAggregation> out = new ArrayList<>(n);
            int child = 0;
            for (int i = 0; i < n; i++) {
                List<StringTerms.Bucket> buckets = new ArrayList<>(per.get(i).size());
                for (Object[] b : per.get(i)) {
                    buckets.add(
                        new StringTerms.Bucket(
                            new BytesRef((byte[]) b[1]),
                            (long) b[0],
                            subAggs.get(child++),
                            terms.showTermDocCountError(),
                            0,
                            terms.format()
                        )
                    );
                }
                if (avgCandidates != 0) {
                    if (other[i] != 0) {
                        throw new IllegalStateException("incomplete average candidates");
                    }
                    other[i] = NativeKeywordTerms.trimByAverage(buckets, terms.order(), terms.thresholds().getShardSize());
                }
                out.add(
                    new StringTerms(
                        terms.name(),
                        reduceOrder(terms.order()),
                        terms.order(),
                        terms.metadata(),
                        terms.format(),
                        terms.thresholds().getShardSize(),
                        terms.showTermDocCountError(),
                        other[i],
                        buckets,
                        0,
                        terms.thresholds()
                    )
                );
            }
            return out;
        }
    }

    /**
     * A terms aggregator's {@code buildResult} reduce order: a key order itself, otherwise key
     * ascending (the order the native side lists the buckets in).
     */
    static BucketOrder reduceOrder(BucketOrder order) {
        return org.opensearch.search.aggregations.InternalOrder.isKeyOrder(order) ? order : BucketOrder.key(true);
    }

    /**
     * Numeric {@code terms}: {@code NumericTermsAggregator}'s {@code LongTerms} (whole numbers and
     * dates) or {@code DoubleTerms} (floating point), keyed as it keys them.
     */
    static final class NumericTermsNode extends Node {
        final NativeAggregations.Terms terms;
        final byte valueKind;

        NumericTermsNode(AggregatorBase agg, List<Node> subs, NativeAggregations.Terms terms, byte valueKind) {
            super(agg, subs);
            this.terms = terms;
            this.valueKind = valueKind;
        }

        @Override
        void write(ByteArrayOutputStream out) {
            out.write(NUMERIC_TERMS);
            byte[] f = terms.field().getBytes(java.nio.charset.StandardCharsets.UTF_8);
            NativeAggregations.writeInt(out, f.length);
            out.writeBytes(f);
            out.write(valueKind);
            NativeAggregations.writeInt(out, terms.thresholds().getShardSize());
            out.write(NativeAggregations.orderCode(terms.order()));
            writeSubs(out);
        }

        @Override
        List<InternalAggregation> read(ByteBuffer in, int n) throws ReflectiveOperationException {
            count(in, n);
            long[] other = new long[n];
            long[][] docs = new long[n][];
            long[][] keys = new long[n][];
            int total = 0;
            for (int i = 0; i < n; i++) {
                other[i] = in.getLong();
                int m = in.getInt();
                docs[i] = new long[m];
                keys[i] = new long[m];
                for (int b = 0; b < m; b++) {
                    docs[i][b] = in.getLong();
                    keys[i][b] = in.getLong();
                }
                total += m;
            }
            List<InternalAggregations> subAggs = readSubs(in, total);
            boolean longs = valueKind == NativeAggregations.LONG;
            boolean error = terms.showTermDocCountError();
            List<InternalAggregation> out = new ArrayList<>(n);
            int child = 0;
            for (int i = 0; i < n; i++) {
                // NumericTermsAggregator's buildResult: the reduce order (the buckets as the
                // native side lists them), no error.
                if (longs) {
                    List<LongTerms.Bucket> buckets = new ArrayList<>(keys[i].length);
                    for (int b = 0; b < keys[i].length; b++) {
                        buckets.add(new LongTerms.Bucket(keys[i][b], docs[i][b], subAggs.get(child++), error, 0, terms.format()));
                    }
                    out.add(
                        new LongTerms(
                            terms.name(),
                            reduceOrder(terms.order()),
                            terms.order(),
                            terms.metadata(),
                            terms.format(),
                            terms.thresholds().getShardSize(),
                            error,
                            other[i],
                            buckets,
                            0,
                            terms.thresholds()
                        )
                    );
                } else {
                    List<DoubleTerms.Bucket> buckets = new ArrayList<>(keys[i].length);
                    for (int b = 0; b < keys[i].length; b++) {
                        double key = org.apache.lucene.util.NumericUtils.sortableLongToDouble(keys[i][b]);
                        buckets.add(new DoubleTerms.Bucket(key, docs[i][b], subAggs.get(child++), error, 0, terms.format()));
                    }
                    out.add(
                        new DoubleTerms(
                            terms.name(),
                            reduceOrder(terms.order()),
                            terms.order(),
                            terms.metadata(),
                            terms.format(),
                            terms.thresholds().getShardSize(),
                            error,
                            other[i],
                            buckets,
                            0,
                            terms.thresholds()
                        )
                    );
                }
            }
            return out;
        }
    }

    static final class HistogramNode extends Node {
        final String field;
        final byte valueKind;
        final double interval;
        final double offset;
        final DoubleBounds hardBounds;

        final double scale;

        HistogramNode(AggregatorBase agg, List<Node> subs, String field, byte valueKind, double scale, double interval, double offset, DoubleBounds hard) {
            super(agg, subs);
            this.scale = scale;
            this.field = field;
            this.valueKind = valueKind;
            this.interval = interval;
            this.offset = offset;
            this.hardBounds = hard;
        }

        @Override
        void write(ByteArrayOutputStream out) {
            out.write(HISTOGRAM);
            writeString(out, field);
            out.write(valueKind);
            if (valueKind == NativeAggregations.SCALED) {
                writeLong(out, Double.doubleToRawLongBits(scale));
            }
            writeLong(out, Double.doubleToRawLongBits(interval));
            writeLong(out, Double.doubleToRawLongBits(offset));
            Double min = hardBounds == null ? null : hardBounds.getMin();
            Double max = hardBounds == null ? null : hardBounds.getMax();
            out.write((min != null ? 1 : 0) | (max != null ? 2 : 0));
            if (min != null) {
                writeLong(out, Double.doubleToRawLongBits(min));
            }
            if (max != null) {
                writeLong(out, Double.doubleToRawLongBits(max));
            }
            writeSubs(out);
        }

        @Override
        List<InternalAggregation> read(ByteBuffer in, int n) throws ReflectiveOperationException {
            count(in, n);
            List<double[]> keys = new ArrayList<>(n);
            List<long[]> docs = new ArrayList<>(n);
            int total = 0;
            for (int i = 0; i < n; i++) {
                int m = in.getInt();
                double[] k = new double[m];
                long[] d = new long[m];
                for (int b = 0; b < m; b++) {
                    k[b] = in.getDouble();
                    d[b] = in.getLong();
                }
                keys.add(k);
                docs.add(d);
                total += m;
            }
            List<InternalAggregations> subAggs = readSubs(in, total);
            // The aggregator's own empty result carries its order, bounds, format and empty-bucket
            // info -- the same ones its buildAggregations would use.
            InternalHistogram empty = (InternalHistogram) agg.buildEmptyAggregation();
            DocValueFormat format = (DocValueFormat) get(agg, "formatter");
            boolean keyed = (boolean) get(agg, "keyed");
            List<InternalAggregation> out = new ArrayList<>(n);
            int child = 0;
            for (int i = 0; i < n; i++) {
                List<InternalHistogram.Bucket> buckets = new ArrayList<>(keys.get(i).length);
                for (int b = 0; b < keys.get(i).length; b++) {
                    double key = keys.get(i)[b] * interval + offset;
                    buckets.add(new InternalHistogram.Bucket(key, docs.get(i)[b], keyed, format, subAggs.get(child++)));
                }
                buckets.sort(BucketOrder.key(true).comparator());
                out.add(empty.create(buckets));
            }
            return out;
        }
    }

    static final class DateHistogramNode extends Node {
        final String field;
        final DateCode rounding;
        final LongBounds hardBounds;

        DateHistogramNode(AggregatorBase agg, List<Node> subs, String field, DateCode rounding, LongBounds hard) {
            super(agg, subs);
            this.field = field;
            this.rounding = rounding;
            this.hardBounds = hard;
        }

        @Override
        void write(ByteArrayOutputStream out) {
            out.write(DATE_HISTOGRAM);
            writeString(out, field);
            writeRounding(out, rounding);
            Long min = hardBounds == null ? null : hardBounds.getMin();
            Long max = hardBounds == null ? null : hardBounds.getMax();
            out.write((min != null ? 1 : 0) | (max != null ? 2 : 0));
            if (min != null) {
                writeLong(out, min);
            }
            if (max != null) {
                writeLong(out, max);
            }
            writeSubs(out);
        }

        @Override
        List<InternalAggregation> read(ByteBuffer in, int n) throws ReflectiveOperationException {
            count(in, n);
            List<long[]> keys = new ArrayList<>(n);
            List<long[]> docs = new ArrayList<>(n);
            int total = 0;
            for (int i = 0; i < n; i++) {
                int m = in.getInt();
                long[] k = new long[m];
                long[] d = new long[m];
                for (int b = 0; b < m; b++) {
                    k[b] = in.getLong();
                    d[b] = in.getLong();
                }
                keys.add(k);
                docs.add(d);
                total += m;
            }
            List<InternalAggregations> subAggs = readSubs(in, total);
            // DateHistogramAggregator.buildAggregations: the empty-bucket info carries the
            // rounding without its offset (buildEmptyAggregation's keeps it), so it is built here.
            Rounding rounding = (Rounding) get(agg, "rounding");
            DocValueFormat format = (DocValueFormat) get(agg, "formatter");
            boolean keyed = (boolean) get(agg, "keyed");
            long minDocCount = (long) get(agg, "minDocCount");
            BucketOrder order = (BucketOrder) get(agg, "order");
            LongBounds extended = (LongBounds) get(agg, "extendedBounds");
            List<InternalAggregation> out = new ArrayList<>(n);
            int child = 0;
            for (int i = 0; i < n; i++) {
                List<InternalDateHistogram.Bucket> buckets = new ArrayList<>(keys.get(i).length);
                for (int b = 0; b < keys.get(i).length; b++) {
                    buckets.add(new InternalDateHistogram.Bucket(keys.get(i)[b], docs.get(i)[b], keyed, format, subAggs.get(child++)));
                }
                buckets.sort(BucketOrder.key(true).comparator());
                Object emptyInfo = minDocCount == 0 ? DATE_EMPTY_CTOR.newInstance(rounding.withoutOffset(), emptySubs(), extended) : null;
                out.add(
                    DATE_HISTOGRAM_CTOR.newInstance(
                        agg.name(),
                        buckets,
                        order,
                        minDocCount,
                        rounding.offset(),
                        emptyInfo,
                        format,
                        keyed,
                        agg.metadata()
                    )
                );
            }
            return out;
        }
    }

    /** {@code range}, {@code filters}, {@code filter} and {@code global}: fixed buckets per owner. */
    abstract static class FixedNode extends Node {
        final int width;

        FixedNode(AggregatorBase agg, List<Node> subs, int width) {
            super(agg, subs);
            this.width = width;
        }

        abstract InternalAggregation build(long[] docs, List<InternalAggregations> subs) throws ReflectiveOperationException;

        @Override
        List<InternalAggregation> read(ByteBuffer in, int n) throws ReflectiveOperationException {
            count(in, n);
            int w = in.getInt();
            if (w != width) {
                throw new IllegalStateException("native aggregation result of width " + w + ", expected " + width);
            }
            long[] docs = new long[n * width];
            for (int i = 0; i < docs.length; i++) {
                docs[i] = in.getLong();
            }
            List<InternalAggregations> subAggs = readSubs(in, n * width);
            List<InternalAggregation> out = new ArrayList<>(n);
            for (int i = 0; i < n; i++) {
                out.add(
                    build(Arrays.copyOfRange(docs, i * width, (i + 1) * width), subAggs.subList(i * width, (i + 1) * width))
                );
            }
            return out;
        }
    }

    static class RangeNode extends FixedNode {
        final String field;
        final byte valueKind;
        final RangeAggregator.Range[] ranges;

        RangeNode(AggregatorBase agg, List<Node> subs, String field, byte valueKind, RangeAggregator.Range[] ranges) {
            super(agg, subs, ranges.length);
            this.field = field;
            this.valueKind = valueKind;
            this.ranges = ranges;
        }

        void writeSource(ByteArrayOutputStream out) {
            out.write(RANGE);
            writeString(out, field);
            out.write(valueKind);
        }

        @Override
        void write(ByteArrayOutputStream out) {
            writeSource(out);
            NativeAggregations.writeInt(out, ranges.length);
            for (RangeAggregator.Range r : ranges) {
                writeLong(out, Double.doubleToRawLongBits(r.getFrom()));
                writeLong(out, Double.doubleToRawLongBits(r.getTo()));
            }
            writeSubs(out);
        }

        @Override
        @SuppressWarnings({ "unchecked", "rawtypes" })
        InternalAggregation build(long[] docs, List<InternalAggregations> subs) throws ReflectiveOperationException {
            // RangeAggregator.buildAggregations: its range factory, each range in its order.
            InternalRange.Factory factory = (InternalRange.Factory) get(agg, "rangeFactory");
            DocValueFormat format = (DocValueFormat) get(agg, "format");
            boolean keyed = (boolean) get(agg, "keyed");
            List buckets = new ArrayList<>(ranges.length);
            for (int i = 0; i < ranges.length; i++) {
                RangeAggregator.Range r = ranges[i];
                buckets.add(factory.createBucket(r.getKey(), r.getFrom(), r.getTo(), docs[i], subs.get(i), keyed, format));
            }
            return factory.create(agg.name(), buckets, format, keyed, agg.metadata());
        }
    }

    static class FiltersNode extends FixedNode {
        final byte[][] filters;
        final boolean other;

        FiltersNode(AggregatorBase agg, List<Node> subs, byte[][] filters, boolean other) {
            super(agg, subs, filters.length + (other ? 1 : 0));
            this.filters = filters;
            this.other = other;
        }

        @Override
        void write(ByteArrayOutputStream out) {
            out.write(FILTERS);
            NativeAggregations.writeInt(out, filters.length);
            for (byte[] f : filters) {
                NativeAggregations.writeInt(out, f.length);
                out.writeBytes(f);
            }
            out.write(other ? 1 : 0);
            writeSubs(out);
        }

        @Override
        InternalAggregation build(long[] docs, List<InternalAggregations> subs) throws ReflectiveOperationException {
            if (agg.getClass().getName().equals(AGGS + "bucket.filter.FilterAggregator")) {
                return FILTER_CTOR.newInstance(agg.name(), docs[0], subs.get(0), agg.metadata());
            }
            // FiltersAggregator.buildAggregations: a bucket per key, then the other bucket.
            String[] keys = (String[]) get(agg, "keys");
            boolean keyed = (boolean) get(agg, "keyed");
            List<InternalFilters.InternalBucket> buckets = new ArrayList<>(width);
            for (int i = 0; i < keys.length; i++) {
                buckets.add(new InternalFilters.InternalBucket(keys[i], docs[i], subs.get(i), keyed));
            }
            if (other) {
                String key = (String) get(agg, "otherBucketKey");
                buckets.add(new InternalFilters.InternalBucket(key, docs[keys.length], subs.get(keys.length), keyed));
            }
            return new InternalFilters(agg.name(), buckets, keyed, agg.metadata());
        }
    }

    /** A weight's query with an approximation unwrapped to the range it approximates (exact when it does not stop early). */
    private static Query exact(Query q) {
        return q instanceof org.opensearch.search.approximate.ApproximatePointRangeQuery a ? a.pointRangeQuery : q;
    }

    /** {@code adjacency_matrix}: {@link FiltersNode}'s buckets (keys, then pairs) built as its non-empty buckets. */
    static final class AdjacencyNode extends FixedNode {
        final byte[][] filters;
        final String[] names;

        AdjacencyNode(AggregatorBase agg, List<Node> subs, byte[][] filters, String[] names) {
            super(agg, subs, filters.length);
            this.filters = filters;
            this.names = names;
        }

        @Override
        void write(ByteArrayOutputStream out) {
            out.write(FILTERS);
            NativeAggregations.writeInt(out, filters.length);
            for (byte[] f : filters) {
                NativeAggregations.writeInt(out, f.length);
                out.writeBytes(f);
            }
            out.write(0);
            writeSubs(out);
        }

        @Override
        InternalAggregation build(long[] docs, List<InternalAggregations> subs) {
            // Empty buckets are not returned (AdjacencyMatrixAggregator.buildAggregations).
            List<org.opensearch.search.aggregations.bucket.adjacency.InternalAdjacencyMatrix.InternalBucket> buckets = new ArrayList<>();
            for (int i = 0; i < names.length; i++) {
                if (docs[i] > 0) {
                    buckets.add(
                        new org.opensearch.search.aggregations.bucket.adjacency.InternalAdjacencyMatrix.InternalBucket(
                            names[i],
                            docs[i],
                            subs.get(i)
                        )
                    );
                }
            }
            return new org.opensearch.search.aggregations.bucket.adjacency.InternalAdjacencyMatrix(agg.name(), buckets, agg.metadata());
        }
    }

    /** {@code missing}: {@link FiltersNode}'s one filter, built as an {@code InternalMissing}. */
    static final class MissingNode extends FixedNode {
        final byte[] filter;

        MissingNode(AggregatorBase agg, List<Node> subs, byte[] filter) {
            super(agg, subs, 1);
            this.filter = filter;
        }

        @Override
        void write(ByteArrayOutputStream out) {
            out.write(FILTERS);
            NativeAggregations.writeInt(out, 1);
            NativeAggregations.writeInt(out, filter.length);
            out.writeBytes(filter);
            out.write(0);
            writeSubs(out);
        }

        @Override
        InternalAggregation build(long[] docs, List<InternalAggregations> subs) throws ReflectiveOperationException {
            return MISSING_CTOR.newInstance(agg.name(), docs[0], subs.get(0), agg.metadata());
        }
    }

    /** A {@code top_hits} anywhere in {@code nodes}: it reads scores. */
    private static boolean scored(List<Node> nodes) {
        for (Node n : nodes) {
            if (n instanceof NativeTopHits.Node || scored(n.subs)) {
                return true;
            }
        }
        return false;
    }

    /** A block join's filter (a nested path's type filter, or the non-nested one), or null. */
    private static byte[] joinBlob(SearchContext ctx, Query q) throws java.io.IOException {
        return q == null ? null : QueryEncoder.encode(ctx.searcher().rewrite(q), field -> true, EncodeContext.of(ctx)).blob();
    }

    /** {@code nested} ({@code children} set) or {@code reverse_nested}: one bucket per owner. */
    static final class NestedNode extends FixedNode {
        final byte[] parents;
        final byte[] children;

        NestedNode(AggregatorBase agg, List<Node> subs, byte[] parents, byte[] children) {
            super(agg, subs, 1);
            this.parents = parents;
            this.children = children;
        }

        @Override
        void write(ByteArrayOutputStream out) {
            out.write(children == null ? REVERSE_NESTED : NESTED);
            NativeAggregations.writeInt(out, parents.length);
            out.writeBytes(parents);
            if (children != null) {
                NativeAggregations.writeInt(out, children.length);
                out.writeBytes(children);
            }
            writeSubs(out);
        }

        @Override
        InternalAggregation build(long[] docs, List<InternalAggregations> subs) throws ReflectiveOperationException {
            return (children == null ? REVERSE_NESTED_CTOR : NESTED_CTOR).newInstance(agg.name(), docs[0], subs.get(0), agg.metadata());
        }
    }

    static final class GlobalNode extends FixedNode {
        GlobalNode(AggregatorBase agg, List<Node> subs) {
            super(agg, subs, 1);
        }

        @Override
        void write(ByteArrayOutputStream out) {
            out.write(GLOBAL);
            writeSubs(out);
        }

        @Override
        InternalAggregation build(long[] docs, List<InternalAggregations> subs) throws ReflectiveOperationException {
            return GLOBAL_CTOR.newInstance(agg.name(), docs[0], subs.get(0), agg.metadata());
        }
    }

    /**
     * A request's aggregations as native trees: {@code main} over the query's matches (per slice),
     * {@code global} over every document (one pass), in the request's order within each.
     */
    public record Tree(List<Node> main, List<Node> global, byte[] globalQuery) {
        /**
         * The tree blob ({@code decode_tree} in {@code agg_tree.rs}) with {@code bucketLimit}, the buckets the request may still make ({@link
         * NativeAggregations#bucketLimit}; negative for none): past it the native pass stops before
         * building its buckets. {@code rewriteFilters} is {@code search.max_aggregation_rewrite_filters}
         * ({@link NativeAggregations#rewriteFilters}; negative to leave the native default): the most
         * {@code date_histogram} buckets counted from a segment's points, none at 0.
         */
        byte[] blob(int[][] slices, int bucketLimit, int rewriteFilters) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            out.write(main.size());
            for (Node n : main) {
                n.emit(out);
            }
            if (global.isEmpty()) {
                out.write(0);
            } else {
                out.write(1);
                NativeAggregations.writeInt(out, globalQuery.length);
                out.writeBytes(globalQuery);
                out.write(global.size());
                for (Node n : global) {
                    n.emit(out);
                }
            }
            NativeAggregations.writeSlices(out, slices);
            if (bucketLimit >= 0 || rewriteFilters >= 0) {
                NativeAggregations.writeInt(out, Math.max(-1, bucketLimit));
            }
            if (rewriteFilters >= 0) {
                NativeAggregations.writeInt(out, rewriteFilters);
            }
            return out.toByteArray();
        }

        /**
         * The shard results: each slice's main results reduced as {@code NonGlobalAggCollectorManager}
         * reduces its collectors' (not at all without slices), then the global ones after them, as
         * {@code DefaultAggregationProcessor.postProcess} appends them (each slice's reduced, as
         * {@code GlobalAggCollectorManager} reduces them, under concurrent search).
         */
        InternalAggregations build(byte[] result, int[][] slices, InternalAggregation.ReduceContext onShard)
            throws ReflectiveOperationException {
            ByteBuffer in = ByteBuffer.wrap(result).order(ByteOrder.LITTLE_ENDIAN);
            List<InternalAggregation> all = new ArrayList<>();
            if (main.isEmpty() == false) {
                List<InternalAggregation> sliced = new ArrayList<>();
                for (int s = 0; s < Math.max(1, slices.length); s++) {
                    for (Node n : main) {
                        sliced.add(n.read(in, 1).get(0));
                    }
                }
                InternalAggregations mainAggs = InternalAggregations.from(sliced);
                if (slices.length > 0) {
                    mainAggs = InternalAggregations.reduce(List.of(mainAggs), onShard);
                }
                all.addAll(mainAggs.copyResults());
            }
            if (global.isEmpty() == false) {
                // The global search runs with the same slices (ConcurrentAggregationProcessor), its
                // results reduced as GlobalAggCollectorManager reduces them.
                List<InternalAggregation> sliced = new ArrayList<>();
                for (int s = 0; s < Math.max(1, slices.length); s++) {
                    for (Node n : global) {
                        sliced.add(n.read(in, 1).get(0));
                    }
                }
                InternalAggregations globalAggs = InternalAggregations.from(sliced);
                if (slices.length > 0) {
                    globalAggs = InternalAggregations.reduce(List.of(globalAggs), onShard);
                }
                all.addAll(globalAggs.copyResults());
            }
            if (in.hasRemaining()) {
                throw new IllegalStateException("native aggregation result: " + in.remaining() + " trailing bytes");
            }
            return InternalAggregations.from(all);
        }
    }

    /** The aggregations the native planner has a node for (a shape inside one may still not be). */
    private static final java.util.Set<String> PLANNED = java.util.Set.of(
        "RareTermsAggregatorFactory", "MultiTermsAggregationFactory",
        "GeoHashGridAggregatorFactory", "GeoTileGridAggregatorFactory", "GeoDistanceRangeAggregatorFactory", "BinaryRangeAggregatorFactory",
        "WeightedAvgAggregatorFactory", "GeoBoundsAggregatorFactory", "GeoCentroidAggregatorFactory",
        "AvgAggregatorFactory", "ExtendedStatsAggregatorFactory", "MaxAggregatorFactory", "MinAggregatorFactory", "StatsAggregatorFactory", "SumAggregatorFactory",
        "ValueCountAggregatorFactory", "CompositeAggregationFactory", "FilterAggregatorFactory", "FiltersAggregatorFactory",
        "GlobalAggregatorFactory", "DateHistogramAggregatorFactory", "HistogramAggregatorFactory", "NestedAggregatorFactory",
        "ReverseNestedAggregatorFactory", "DateRangeAggregatorFactory", "RangeAggregatorFactory", "SignificantTermsAggregatorFactory",
        "SignificantTextAggregatorFactory", "MissingAggregatorFactory", "AdjacencyMatrixAggregatorFactory", "TermsAggregatorFactory", "CardinalityAggregatorFactory", "PercentileRanksAggregatorFactory",
        "PercentilesAggregatorFactory", "MedianAbsoluteDeviationAggregatorFactory", "TopHitsAggregatorFactory"
    );

    /**
     * The fallback reason for aggregations the native planner does not take: the first aggregation
     * type in the tree it has no node for ({@code aggregation_ExtendedStats}), or
     * {@code aggregation_shape} when every type is planned but a shape inside one is not.
     */
    static String unsupportedReason(SearchContext ctx) {
        try {
            String found = firstUnplanned(ctx.aggregations().factories().getFactories());
            return found == null ? "aggregation_shape" : FallbackReason.AGGREGATION_ANY.key() + found;
        } catch (ReflectiveOperationException | RuntimeException e) {
            return FallbackReason.AGGREGATION_SHAPE.key();
        }
    }

    private static String firstUnplanned(AggregatorFactory[] factories) throws IllegalAccessException {
        for (AggregatorFactory f : factories) {
            String name = f.getClass().getSimpleName();
            if (PLANNED.contains(name) == false) {
                return name.replace("AggregatorFactory", "").replace("AggregationFactory", "");
            }
            String sub = SUB_FACTORIES == null ? null : firstUnplanned(((AggregatorFactories) SUB_FACTORIES.get(f)).getFactories());
            if (sub != null) {
                return sub;
            }
        }
        return null;
    }

    /**
     * The native trees for {@code ctx}'s aggregations, or null when any of them is not supported.
     * {@code fieldOk} and the searcher are what {@link QueryEncoder} needs for the filters.
     */
    @SuppressWarnings("unchecked")
    public static Tree plan(SearchContext ctx, Predicate<String> fieldOk) {
        if (ctx.aggregations() == null || METADATA == null || SUB_FACTORIES == null || CONFIG == null || CTORS_OK == false) {
            return null;
        }
        if (ctx.getQueryShardContext() != null && ctx.getQueryShardContext().getStarTreeQueryContext() != null) {
            return null;
        }
        if (ctx.isStreamSearch()) {
            return null;
        }
        // Every bucket counts a document once: no `_doc_count` field in the index.
        for (LeafReaderContext leaf : ctx.searcher().getIndexReader().leaves()) {
            if (leaf.reader().getFieldInfos().fieldInfo(DocCountFieldMapper.NAME) != null) {
                return null;
            }
        }
        try {
            AggregatorFactories factories = ctx.aggregations().factories();
            List<AggregatorFactory> nonGlobal = new ArrayList<>();
            List<AggregatorFactory> globals = new ArrayList<>();
            for (AggregatorFactory f : factories.getFactories()) {
                (f.getClass().getName().equals(AGGS + "bucket.global.GlobalAggregatorFactory") ? globals : nonGlobal).add(f);
            }
            List<AggregatorBase> mainAggs = nonGlobal.isEmpty() ? List.of() : aggregators(ctx, NonGlobalAggCollectorManager.class);
            List<AggregatorBase> globalAggs = globals.isEmpty() ? List.of() : aggregators(ctx, GlobalAggCollectorManager.class);
            if (mainAggs == null || globalAggs == null || mainAggs.size() != nonGlobal.size() || globalAggs.size() != globals.size()) {
                return null;
            }
            List<Node> main = new ArrayList<>();
            for (int i = 0; i < nonGlobal.size(); i++) {
                Node n = node(ctx, nonGlobal.get(i), mainAggs.get(i), true, fieldOk);
                if (n == null) {
                    return null;
                }
                main.add(n);
            }
            List<Node> global = new ArrayList<>();
            for (int i = 0; i < globals.size(); i++) {
                Node n = node(ctx, globals.get(i), globalAggs.get(i), true, fieldOk);
                if (n == null) {
                    return null;
                }
                global.add(n);
            }
            byte[] globalQuery = null;
            if (global.isEmpty() == false) {
                // DefaultAggregationProcessor.postProcess searches this for the
                // global aggregations.
                QueryEncoder.Encoded enc = QueryEncoder.encode(
                    ctx.searcher().rewrite(ctx.buildFilteredQuery(new MatchAllDocsQuery())),
                    fieldOk
                );
                if (enc.blob() == null) {
                    return null;
                }
                globalQuery = enc.blob();
            }
            return new Tree(List.copyOf(main), List.copyOf(global), globalQuery);
        } catch (Exception e) {
            return null;
        }
    }

    /** The top-level aggregators the collector manager registered under {@code key} built, in order. */
    private static List<AggregatorBase> aggregators(SearchContext ctx, Class<?> key) throws java.io.IOException {
        Object manager = ctx.queryCollectorManagers().get(key);
        if (!(manager instanceof org.apache.lucene.search.CollectorManager<?, ?> m)) {
            return null;
        }
        Object c = m.newCollector();
        List<AggregatorBase> out = new ArrayList<>();
        Collection<?> parts = c instanceof MultiBucketCollector mb ? Arrays.asList(mb.getCollectors()) : List.of(c);
        for (Object p : parts) {
            if (!(p instanceof AggregatorBase a)) {
                return null;
            }
            out.add(a);
        }
        return out;
    }

    private static final String TERMS_FACTORY = AGGS + "bucket.terms.TermsAggregatorFactory";
    private static final String SIGNIFICANT_FACTORY = AGGS + "bucket.terms.SignificantTermsAggregatorFactory";

    /**
     * A numeric metric over a script alone ({@code ValuesSource.Numeric.Script}) whose Painless
     * script the native runtime runs, or null.
     */
    private static Node scriptMetric(SearchContext ctx, AggregatorFactory f, AggregatorBase agg, List<Node> subs, ValuesSourceConfig config)
        throws IllegalAccessException {
        if (subs.isEmpty() == false
            || (config.valueSourceType() != CoreValuesSourceType.NUMERIC && config.valueSourceType() != CoreValuesSourceType.DATE)
            || config.getValuesSource() instanceof ValuesSource.Numeric == false) {
            return null;
        }
        Long missing = null;
        if (config.missing() != null) {
            missing = missing(ctx, config, NativeAggregations.DOUBLE);
            if (missing == null) {
                return null;
            }
        }
        NativeAggregations.Metric m = NativeAggregations.scriptMetric(f, config);
        if (m == null) {
            return null;
        }
        ByteArrayOutputStream script = new ByteArrayOutputStream();
        if (ExtendedEncoder.painlessAggregation(EncodeContext.of(ctx), config.script(), script) != null) {
            return null;
        }
        Node n;
        if (config.fieldContext() != null) {
            // A field's values mapped through `_value`: the field's metric over the script's doubles.
            MappedFieldType type = config.fieldContext().fieldType();
            byte input = NativeAggregations.valueKindWide(type);
            if (input < 0 || ((ValuesSource.Numeric) config.getValuesSource()).isFloatingPoint() == false) {
                return null;
            }
            n = new MetricNode(agg, m);
            n.script = script.toByteArray();
            n.scriptInput = input;
            n.scriptScale = NativeAggregations.scale(type);
        } else {
            n = new ScriptMetricNode(agg, m, script.toByteArray());
        }
        n.missing = missing;
        return n;
    }

    /**
     * A bucket aggregation over a numeric script's values ({@code ValuesSource.Numeric.Script}) the
     * native runtime runs: {@code terms} (long or double keys as the script's {@code value_type}
     * says), {@code histogram}, {@code date_histogram} and the ranges. Null for another
     * aggregation, or a script that stays in Java.
     */
    private static Node scriptValuesNode(
        SearchContext ctx,
        AggregatorFactory f,
        AggregatorBase agg,
        List<Node> subs,
        ValuesSourceConfig config,
        String factory,
        String aggClass
    ) throws Exception {
        if ((config.valueSourceType() != CoreValuesSourceType.NUMERIC && config.valueSourceType() != CoreValuesSourceType.DATE)
            || config.getValuesSource() instanceof ValuesSource.Numeric == false) {
            return null;
        }
        boolean floating = ((ValuesSource.Numeric) config.getValuesSource()).isFloatingPoint();
        // A script beside a field maps the field's values through `_value`.
        boolean over = config.fieldContext() != null;
        String field = over ? config.fieldContext().field() : "";
        byte input = -1;
        double inputScale = 0;
        if (over) {
            MappedFieldType type = config.fieldContext().fieldType();
            input = NativeAggregations.valueKindWide(type);
            inputScale = NativeAggregations.scale(type);
            // The mapped values are doubles (WithScript.isFloatingPoint); a date_histogram reads longs.
            if (input < 0 || floating == false || factory.equals(AGGS + "bucket.histogram.DateHistogramAggregatorFactory")) {
                return null;
            }
        }
        Node n;
        boolean longs = false;
        switch (factory) {
            case TERMS_FACTORY: {
                if (aggClass.equals(AGGS + "bucket.terms.NumericTermsAggregator") == false || NativeAggregations.hasIncludeExclude(f)) {
                    return null;
                }
                NativeAggregations.Terms t = NativeAggregations.termsSpec(ctx, f, config);
                if (t == null || t.thresholds().getMinDocCount() == 0) {
                    return null;
                }
                longs = floating == false;
                n = new NumericTermsNode(agg, subs, t, longs ? NativeAggregations.LONG : NativeAggregations.DOUBLE);
                break;
            }
            case AGGS + "bucket.histogram.HistogramAggregatorFactory":
                if (aggClass.equals(AGGS + "bucket.histogram.NumericHistogramAggregator") == false) {
                    return null;
                }
                n = new HistogramNode(
                    agg,
                    subs,
                    field,
                    NativeAggregations.DOUBLE,
                    0,
                    (double) get(agg, "interval"),
                    (double) get(agg, "offset"),
                    (DoubleBounds) get(agg, "hardBounds")
                );
                break;
            case AGGS + "bucket.histogram.DateHistogramAggregatorFactory":
                if (aggClass.equals(AGGS + "bucket.histogram.DateHistogramAggregator") == false) {
                    return null;
                }
                longs = true;
                n = dateHistogram(agg, subs, field, (Rounding) get(agg, "rounding"), (LongBounds) get(agg, "hardBounds"));
                break;
            case AGGS + "bucket.range.RangeAggregatorFactory":
            case AGGS + "bucket.range.DateRangeAggregatorFactory":
                if (aggClass.equals(AGGS + "bucket.range.RangeAggregator") == false) {
                    return null;
                }
                n = new RangeNode(agg, subs, field, NativeAggregations.DOUBLE, (RangeAggregator.Range[]) get(agg, "ranges"));
                break;
            default:
                return null;
        }
        if (n == null) {
            return null;
        }
        if (config.missing() != null) {
            n.missing = missing(ctx, config, longs ? NativeAggregations.LONG : NativeAggregations.DOUBLE);
            if (n.missing == null) {
                return null;
            }
        }
        ByteArrayOutputStream spec = new ByteArrayOutputStream();
        if (ExtendedEncoder.painlessAggregation(EncodeContext.of(ctx), config.script(), spec) != null) {
            return null;
        }
        n.script = spec.toByteArray();
        n.scriptLong = longs;
        n.scriptInput = input;
        n.scriptScale = inputScale;
        return n;
    }

    /** One factory and the aggregator built from it, or null when either is not supported. */
    @SuppressWarnings("unchecked")
    private static Node node(SearchContext ctx, AggregatorFactory f, AggregatorBase agg, boolean top, Predicate<String> fieldOk)
        throws Exception {
        if (agg.name().equals(f.name()) == false) {
            return null;
        }
        String factory = f.getClass().getName();
        String aggClass = agg.getClass().getName();
        List<Node> subs = subs(ctx, f, agg, fieldOk);
        if (subs == null) {
            return null;
        }
        switch (factory) {
            case AGGS + "bucket.terms.RareTermsAggregatorFactory":
                return top && subs.isEmpty() ? NativeTermSets.rare(ctx, agg, (ValuesSourceConfig) CONFIG.get(f)) : null;
            case AGGS + "bucket.terms.MultiTermsAggregationFactory":
                return top && subs.isEmpty() ? NativeTermSets.multi(ctx, agg, f) : null;
            case AGGS + "bucket.range.BinaryRangeAggregatorFactory":
                return NativeSpatialBuckets.ip(ctx, agg, (ValuesSourceConfig) CONFIG.get(f), subs, fieldOk);
            case AGGS + "bucket.range.GeoDistanceRangeAggregatorFactory":
                return NativeSpatialBuckets.distance(agg, f, (ValuesSourceConfig) CONFIG.get(f), subs);
            case NativeSpatialBuckets.HASH:
            case NativeSpatialBuckets.TILE:
                return subs.isEmpty() ? NativeSpatialBuckets.grid(agg, f, (ValuesSourceConfig) CONFIG.get(f)) : null;
            case AGGS + "metrics.WeightedAvgAggregatorFactory":
                return NativeFieldMetrics.weighted(agg, f);
            case AGGS + "metrics.GeoCentroidAggregatorFactory":
            case "org.opensearch.geo.search.aggregations.metrics.GeoBoundsAggregatorFactory":
                return NativeFieldMetrics.geo(agg, (ValuesSourceConfig) CONFIG.get(f));
            case AGGS + "bucket.global.GlobalAggregatorFactory":
                return top ? new GlobalNode(agg, subs) : null;
            case AGGS + "metrics.TopHitsAggregatorFactory":
                return NativeTopHits.node(EncodeContext.of(ctx), agg);
            case AGGS + "bucket.nested.NestedAggregatorFactory": {
                // NestedAggregator itself (not the unmapped one), its parent filter the bitset
                // producer's query; nothing below reads a score (Java hands a child its parent's).
                if (aggClass.equals(AGGS + "bucket.nested.NestedAggregator") == false || NESTED_CTOR == null || scored(subs)) {
                    return null;
                }
                byte[] parents = joinBlob(ctx, (Query) get(get(agg, "parentFilter"), "query"));
                byte[] children = joinBlob(ctx, (Query) get(agg, "childFilter"));
                return parents == null || children == null ? null : new NestedNode(agg, subs, parents, children);
            }
            case AGGS + "bucket.nested.ReverseNestedAggregatorFactory": {
                if (aggClass.equals(AGGS + "bucket.nested.ReverseNestedAggregator") == false
                    || REVERSE_NESTED_CTOR == null
                    || scored(subs)) {
                    return null;
                }
                byte[] parents = joinBlob(ctx, (Query) get(agg, "parentFilter"));
                return parents == null ? null : new NestedNode(agg, subs, parents, null);
            }
            case AGGS + "bucket.composite.CompositeAggregationFactory":
                return top ? NativeComposite.node(ctx, agg, subs) : null;
            case AGGS + "bucket.terms.SignificantTextAggregatorFactory":
                return NativeSignificantTerms.textNode(ctx, f, agg, subs);
            case AGGS + "bucket.adjacency.AdjacencyMatrixAggregatorFactory": {
                // Filters over each key, then over each pair of keys (a document in both is collected into
                // the pair's bucket), the way AdjacencyMatrixAggregator collects.
                if (agg.getClass().getName().equals(AGGS + "bucket.adjacency.AdjacencyMatrixAggregator") == false) {
                    return null;
                }
                String[] keys = (String[]) declared(f, "keys");
                org.apache.lucene.search.Weight[] weights = (org.apache.lucene.search.Weight[]) declared(f, "weights");
                boolean onlyIntersecting = (boolean) declared(f, "showOnlyIntersecting");
                String separator = (String) declared(f, "separator");
                List<String> names = new ArrayList<>();
                List<byte[]> blobs = new ArrayList<>();
                if (onlyIntersecting == false) {
                    for (int i = 0; i < keys.length; i++) {
                        byte[] q = filterBlob(ctx, exact(weights[i].getQuery()), fieldOk);
                        if (q == null) {
                            return null;
                        }
                        names.add(keys[i]);
                        blobs.add(q);
                    }
                }
                for (int i = 0; i < keys.length; i++) {
                    for (int j = i + 1; j < keys.length; j++) {
                        org.apache.lucene.search.BooleanQuery.Builder both = new org.apache.lucene.search.BooleanQuery.Builder();
                        both.add(exact(weights[i].getQuery()), org.apache.lucene.search.BooleanClause.Occur.FILTER);
                        both.add(exact(weights[j].getQuery()), org.apache.lucene.search.BooleanClause.Occur.FILTER);
                        byte[] q = filterBlob(ctx, both.build(), fieldOk);
                        if (q == null) {
                            return null;
                        }
                        names.add(keys[i] + separator + keys[j]);
                        blobs.add(q);
                    }
                }
                if (blobs.isEmpty()) {
                    return null;
                }
                return new AdjacencyNode(agg, subs, blobs.toArray(new byte[0][]), names.toArray(new String[0]));
            }
            case AGGS + "bucket.missing.MissingAggregatorFactory": {
                // The documents with no doc value in the field: a one-bucket filter over "field does
                // not exist", read from the same doc values the aggregator reads.
                ValuesSourceConfig mc = (ValuesSourceConfig) CONFIG.get(f);
                if (mc == null || mc.script() != null
                    || agg.getClass().getName().equals(AGGS + "bucket.missing.MissingAggregator") == false) {
                    return null;
                }
                if (mc.missing() != null) {
                    // A `missing` value (MissingValues.replaceMissing) gives every document a value:
                    // no document is missing.
                    byte[] none = filterBlob(ctx, new org.apache.lucene.search.MatchNoDocsQuery(), fieldOk);
                    return none == null ? null : new MissingNode(agg, subs, none);
                }
                org.apache.lucene.search.BooleanQuery.Builder b = new org.apache.lucene.search.BooleanQuery.Builder();
                b.add(new MatchAllDocsQuery(), org.apache.lucene.search.BooleanClause.Occur.MUST);
                if (mc.fieldContext() != null) {
                    if (NativeAggregations.hasOwnDocValues(mc.fieldContext().fieldType()) == false) {
                        return null;
                    }
                    b.add(new org.apache.lucene.search.FieldExistsQuery(mc.fieldContext().field()), org.apache.lucene.search.BooleanClause.Occur.MUST_NOT);
                } else if (mc.hasValues()) {
                    return null;
                }
                byte[] q = filterBlob(ctx, b.build(), fieldOk);
                return q == null ? null : new MissingNode(agg, subs, q);
            }
            case AGGS + "bucket.filter.FilterAggregatorFactory": {
                byte[] q = filterBlob(ctx, (Query) declared(f, "filter"), fieldOk);
                return q == null ? null : new FiltersNode(agg, subs, new byte[][] { q }, false);
            }
            case AGGS + "bucket.filter.FiltersAggregatorFactory": {
                Query[] filters = (Query[]) declared(f, "filters");
                byte[][] blobs = new byte[filters.length][];
                for (int i = 0; i < filters.length; i++) {
                    blobs[i] = filterBlob(ctx, filters[i], fieldOk);
                    if (blobs[i] == null) {
                        return null;
                    }
                }
                if (filters.length == 0) {
                    return null;
                }
                return new FiltersNode(agg, subs, blobs, (boolean) declared(f, "otherBucket"));
            }
            default:
                break;
        }
        return mappedNode(ctx, f, agg, top, subs, factory, aggClass);
    }

    private static Node mappedNode(SearchContext ctx, AggregatorFactory f, AggregatorBase agg, boolean top, List<Node> subs,
                                   String factory, String aggClass) throws Exception {
        ValuesSourceConfig config = (ValuesSourceConfig) CONFIG.get(f);
        if (config != null && config.script() != null) {
            Node scripted = scriptValuesNode(ctx, f, agg, subs, config, factory, aggClass);
            return scripted != null ? scripted : scriptMetric(ctx, f, agg, subs, config);
        }
        if (config == null || config.fieldContext() == null) {
            return null;
        }
        MappedFieldType type = config.fieldContext().fieldType();
        String field = config.fieldContext().field();
        byte valueKind = NativeAggregations.valueKind(type);
        Long missing = null;
        if (config.missing() != null && type instanceof KeywordFieldMapper.KeywordFieldType) {
            // A keyword's missing term
            // (CoreValuesSourceType.BYTES.replaceMissing): keyword terms only.
            if (factory.equals(TERMS_FACTORY) == false && factory.equals(SIGNIFICANT_FACTORY) == false) {
                return null;
            }
            BytesRef term = config.format().parseBytesRef(config.missing().toString());
            Node n = valuesSourceNode(ctx, f, agg, top, subs, config, factory, aggClass, type, field, valueKind, false);
            if (n instanceof TermsNode t) {
                t.missingTerm = BytesRef.deepCopyOf(term);
            } else if (n instanceof NativeSignificantTerms.Node s) {
                s.missingTerm = BytesRef.deepCopyOf(term);
            }
            return n;
        }
        if (config.missing() != null) {
            missing = missing(ctx, config, valueKind);
            if (missing == null) {
                return null;
            }
        }
        Node n = valuesSourceNode(ctx, f, agg, top, subs, config, factory, aggClass, type, field, valueKind, missing != null);
        if (n != null) {
            n.missing = missing;
        }
        return n;
    }

    /** {@link #node} for a values-source aggregation; {@code missing}: it has a {@code missing} value. */
    private static Node valuesSourceNode(
        SearchContext ctx,
        AggregatorFactory f,
        AggregatorBase agg,
        boolean top,
        List<Node> subs,
        ValuesSourceConfig config,
        String factory,
        String aggClass,
        MappedFieldType type,
        String field,
        byte valueKind,
        boolean missing
    ) throws Exception {
        switch (factory) {
            case TERMS_FACTORY: {
                if (type instanceof KeywordFieldMapper.KeywordFieldType) {
                    return NativeKeywordTerms.node(ctx, f, agg, top, subs, config, field);
                }
                // Numeric: integers, longs, floats, doubles and millisecond dates, collected by
                // NumericTermsAggregator (not a significant-terms or star-tree variant).
                if (valueKind < 0 || aggClass.equals(AGGS + "bucket.terms.NumericTermsAggregator") == false) {
                    return null;
                }
                if (NativeAggregations.hasIncludeExclude(f)) {
                    return null;
                }
                NativeAggregations.Terms t = NativeAggregations.termsSpec(ctx, f, config);
                return t == null || t.thresholds().getMinDocCount() == 0 ? null : new NumericTermsNode(agg, subs, t, valueKind);
            }
            case SIGNIFICANT_FACTORY:
                return NativeSignificantTerms.node(ctx, f, agg, type, field, valueKind, subs);
            case AGGS + "metrics.PercentilesAggregatorFactory":
            case AGGS + "metrics.PercentileRanksAggregatorFactory":
            case AGGS + "metrics.MedianAbsoluteDeviationAggregatorFactory":
                return NativePercentiles.node(agg, field, valueKind);
            case AGGS + "metrics.CardinalityAggregatorFactory": {
                if (missing || aggClass.equals(AGGS + "metrics.CardinalityAggregator") == false) {
                    return null;
                }
                byte kind = type instanceof KeywordFieldMapper.KeywordFieldType ? 0 : valueKind >= 0 ? (byte) (1 + valueKind) : -1;
                if (kind < 0) {
                    return null;
                }
                return new CardinalityNode(agg, field, kind, (int) get(agg, "precision"));
            }
            case AGGS + "bucket.histogram.HistogramAggregatorFactory": {
                byte histogramKind = NativeAggregations.valueKindWide(type);
                if (histogramKind < 0 || aggClass.equals(AGGS + "bucket.histogram.NumericHistogramAggregator") == false) {
                    return null;
                }
                return new HistogramNode(
                    agg,
                    subs,
                    field,
                    histogramKind,
                    NativeAggregations.scale(type),
                    (double) get(agg, "interval"),
                    (double) get(agg, "offset"),
                    (DoubleBounds) get(agg, "hardBounds")
                );
            }
            case AGGS + "bucket.histogram.DateHistogramAggregatorFactory": {
                if (!(type instanceof DateFieldMapper.DateFieldType d)
                    || d.resolution() != DateFieldMapper.Resolution.MILLISECONDS
                    || aggClass.equals(AGGS + "bucket.histogram.DateHistogramAggregator") == false) {
                    return null;
                }
                return dateHistogram(agg, subs, field, (Rounding) get(agg, "rounding"), (LongBounds) get(agg, "hardBounds"));
            }
            case AGGS + "bucket.range.RangeAggregatorFactory":
            case AGGS + "bucket.range.DateRangeAggregatorFactory": {
                if (valueKind < 0 || aggClass.equals(AGGS + "bucket.range.RangeAggregator") == false) {
                    return null;
                }
                return new RangeNode(agg, subs, field, valueKind, (RangeAggregator.Range[]) get(agg, "ranges"));
            }
            default:
                break;
        }
        // A metric: NativeAggregations' own, with the points shortcut only at the top level.
        NativeAggregations.Metric m = NativeAggregations.metric(ctx, f, config, top, true);
        return m == null || subs.isEmpty() == false ? null : new MetricNode(agg, m);
    }

    /**
     * A numeric field's {@code missing} as {@code CoreValuesSourceType.NUMERIC.replaceMissing}
     * parses it ({@code DocValueFormat.parseDouble}, dates included), in the column's encoding
     * the native side reads: a long, or a double's or float's sortable bits. Null when it is not
     * the same value to every consumer -- a fraction (or past 2^53) on a whole-number field,
     * which {@code MissingValues} turns floating point; a float field's value no float holds
     * ({@code doubleValues} reads the double itself); NaN -- or does not parse.
     */
    static Long missing(SearchContext ctx, ValuesSourceConfig config, byte valueKind) {
        if (valueKind < 0) {
            return null;
        }
        double d;
        try {
            d = config.format().parseDouble(config.missing().toString(), false, ctx.getQueryShardContext()::nowInMillis);
        } catch (RuntimeException e) {
            return null;
        }
        if (Double.isNaN(d)) {
            return null;
        }
        if (valueKind == NativeAggregations.LONG) {
            return d % 1 == 0 && Math.abs(d) <= (double) (1L << 53) ? (long) d : null;
        }
        if (valueKind == NativeAggregations.FLOAT) {
            float v = (float) d;
            return v == d ? (long) org.apache.lucene.util.NumericUtils.floatToSortableInt(v) : null;
        }
        return org.apache.lucene.util.NumericUtils.doubleToSortableLong(d);
    }

    private static List<Node> subs(SearchContext ctx, AggregatorFactory f, AggregatorBase agg, Predicate<String> fieldOk) throws Exception {
        AggregatorFactory[] subFactories = ((AggregatorFactories) SUB_FACTORIES.get(f)).getFactories();
        Aggregator[] subAggs = agg.subAggregators();
        if (subFactories.length != subAggs.length) {
            return null;
        }
        List<Node> out = new ArrayList<>(subAggs.length);
        for (int i = 0; i < subAggs.length; i++) {
            AggregatorBase sub = unwrap(subAggs[i]);
            if (sub == null) {
                return null;
            }
            Node n = node(ctx, subFactories[i], sub, false, fieldOk);
            if (n == null) {
                return null;
            }
            out.add(n);
        }
        return out;
    }

    /**
     * The aggregator itself: a deferred sub-aggregation (a {@code terms} collected breadth first)
     * sits behind the deferring collector's {@code WrappedAggregator} once collection is set up,
     * which delegates everything this reads to the aggregator it holds.
     */
    private static AggregatorBase unwrap(Aggregator a) throws ReflectiveOperationException {
        for (int depth = 0; depth < 4 && a != null; depth++) {
            if (a instanceof AggregatorBase b) {
                return b;
            }
            Object in = get(a, "in");
            a = in instanceof Aggregator next ? next : null;
        }
        return null;
    }

    /** A {@code date_histogram} whose rounding is a unit or an interval. */
    private static Node dateHistogram(AggregatorBase agg, List<Node> subs, String field, Rounding rounding, LongBounds hard)
        throws ReflectiveOperationException {
        DateCode code = roundingCode(rounding);
        return code == null ? null : new DateHistogramNode(agg, subs, field, code, hard);
    }

    record DateCode(byte unit, long interval, ZoneId zone, long offset) {}

    static DateCode roundingCode(Rounding rounding) throws ReflectiveOperationException {
        long offset = rounding.offset();
        Rounding inner = rounding.withoutOffset();
        ZoneId zone = (ZoneId) get(inner, "timeZone");
        if (zone == null) {
            return null;
        }
        String kind = inner.getClass().getSimpleName();
        if (kind.equals("TimeUnitRounding")) {
            Rounding.DateTimeUnit unit = (Rounding.DateTimeUnit) get(inner, "unit");
            byte code = (byte) Arrays.asList(UNITS).indexOf(unit);
            return code < 0 ? null : new DateCode(code, 0, zone, offset);
        }
        if (kind.equals("TimeIntervalRounding")) {
            return new DateCode(UNIT_INTERVAL, (long) get(inner, "interval"), zone, offset);
        }
        return null;
    }

    /** A rounding's blob, as {@link #roundingCode} gave it. */
    static void writeRounding(ByteArrayOutputStream out, DateCode r) {
        out.write(r.unit());
        if (r.unit() == UNIT_INTERVAL) {
            writeLong(out, r.interval());
        }
        boolean fixed = r.zone().getRules().isFixedOffset();
        writeLong(out, fixed ? r.zone().getRules().getOffset(Instant.EPOCH).getTotalSeconds() * 1000L : Long.MIN_VALUE);
        writeLong(out, r.offset());
        if (fixed == false) {
            writeString(out, r.zone().getId());
        }
    }

    /** A filter's query blob, rewritten as the filter aggregators rewrite it, or null. */
    static byte[] filterBlob(SearchContext ctx, Query q, Predicate<String> fieldOk) throws java.io.IOException {
        if (q == null) {
            return null;
        }
        return QueryEncoder.encode(ctx.searcher().rewrite(q), fieldOk, EncodeContext.of(ctx)).blob();
    }

    // ---- reflection ----

    private static Field field(Class<?> c, String name) {
        try {
            Field f = c.getDeclaredField(name);
            f.setAccessible(true);
            return f;
        } catch (ReflectiveOperationException | RuntimeException e) {
            return null;
        }
    }

    /** A field of {@code o}'s class or a superclass. */
    static Object get(Object o, String name) throws ReflectiveOperationException {
        Field f = Reflect.inHierarchy(o.getClass(), name);
        if (f == null) {
            throw new NoSuchFieldException(o.getClass().getName() + "." + name);
        }
        return f.get(o);
    }

    private static Object declared(AggregatorFactory f, String name) throws ReflectiveOperationException {
        return get(f, name);
    }

    private static <T> Constructor<T> ctor(Class<T> c, Class<?>... args) {
        try {
            Constructor<T> k = c.getDeclaredConstructor(args);
            k.setAccessible(true);
            return k;
        } catch (ReflectiveOperationException | RuntimeException e) {
            return null;
        }
    }

    private static Class<?> cls(String c) {
        try {
            return Class.forName(c);
        } catch (ReflectiveOperationException | RuntimeException e) {
            return Object.class;
        }
    }

    @SuppressWarnings("unchecked")
    private static <T> Constructor<T> ctor(String c, Class<?>... args) {
        try {
            return ctor((Class<T>) Class.forName(c), args);
        } catch (ReflectiveOperationException | RuntimeException e) {
            return null;
        }
    }

    private static final Constructor<InternalAggregation> FILTER_CTOR = ctor(
        AGGS + "bucket.filter.InternalFilter",
        String.class,
        long.class,
        InternalAggregations.class,
        Map.class
    );
    private static final Constructor<InternalAggregation> MISSING_CTOR = ctor(
        AGGS + "bucket.missing.InternalMissing",
        String.class,
        long.class,
        InternalAggregations.class,
        Map.class
    );
    private static final Constructor<InternalAggregation> GLOBAL_CTOR = ctor(
        AGGS + "bucket.global.InternalGlobal",
        String.class,
        long.class,
        InternalAggregations.class,
        Map.class
    );
    private static final Constructor<InternalAggregation> NESTED_CTOR = ctor(
        AGGS + "bucket.nested.InternalNested",
        String.class,
        long.class,
        InternalAggregations.class,
        Map.class
    );
    private static final Constructor<InternalAggregation> REVERSE_NESTED_CTOR = ctor(
        AGGS + "bucket.nested.InternalReverseNested",
        String.class,
        long.class,
        InternalAggregations.class,
        Map.class
    );
    private static final Constructor<InternalAggregation> CARDINALITY_CTOR = ctor(
        AGGS + "metrics.InternalCardinality",
        String.class,
        org.opensearch.search.aggregations.metrics.AbstractHyperLogLogPlusPlus.class,
        Map.class
    );
    private static final Constructor<InternalDateHistogram> DATE_HISTOGRAM_CTOR = ctor(
        InternalDateHistogram.class,
        String.class,
        List.class,
        BucketOrder.class,
        long.class,
        long.class,
        cls(AGGS + "bucket.histogram.InternalDateHistogram$EmptyBucketInfo"),
        DocValueFormat.class,
        boolean.class,
        Map.class
    );
    private static final Constructor<Object> DATE_EMPTY_CTOR = ctor(
        AGGS + "bucket.histogram.InternalDateHistogram$EmptyBucketInfo",
        Rounding.class,
        InternalAggregations.class,
        LongBounds.class
    );
    private static final boolean CTORS_OK = FILTER_CTOR != null
        && MISSING_CTOR != null
        && GLOBAL_CTOR != null
        && CARDINALITY_CTOR != null
        && DATE_HISTOGRAM_CTOR != null
        && DATE_EMPTY_CTOR != null;

    // ---- blob writing ----

    static void writeString(ByteArrayOutputStream out, String s) {
        byte[] b = s.getBytes(java.nio.charset.StandardCharsets.UTF_8);
        NativeAggregations.writeInt(out, b.length);
        out.writeBytes(b);
    }

    static void writeBytes(ByteArrayOutputStream out, BytesRef b) {
        NativeAggregations.writeInt(out, b.length);
        out.write(b.bytes, b.offset, b.length);
    }

    static void writeLong(ByteArrayOutputStream out, long v) {
        for (int i = 0; i < 8; i++) {
            out.write((int) (v >>> (8 * i)));
        }
    }
}
