/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.MatchAllDocsQuery;
import org.apache.lucene.index.LeafReaderContext;
import org.apache.lucene.util.BytesRef;
import org.opensearch.index.mapper.DateFieldMapper;
import org.opensearch.index.mapper.DocCountFieldMapper;
import org.opensearch.index.mapper.KeywordFieldMapper;
import org.opensearch.search.aggregations.BucketOrder;
import org.opensearch.search.aggregations.InternalOrder;
import org.opensearch.search.aggregations.bucket.BucketUtils;
import org.opensearch.search.aggregations.bucket.terms.StringTerms;
import org.opensearch.search.aggregations.bucket.terms.TermsAggregator;
import org.opensearch.index.mapper.MappedFieldType;
import org.opensearch.index.mapper.NumberFieldMapper;
import org.opensearch.search.DocValueFormat;
import org.opensearch.search.aggregations.AggregatorFactories;
import org.opensearch.search.aggregations.AggregatorFactory;
import org.opensearch.search.aggregations.InternalAggregation;
import org.opensearch.search.aggregations.InternalAggregations;
import org.opensearch.search.aggregations.metrics.InternalAvg;
import org.opensearch.search.aggregations.metrics.InternalMax;
import org.opensearch.search.aggregations.metrics.InternalMin;
import org.opensearch.search.aggregations.metrics.InternalStats;
import org.opensearch.search.aggregations.metrics.InternalSum;
import org.opensearch.search.aggregations.metrics.InternalValueCount;
import org.opensearch.search.aggregations.support.ValuesSourceAggregatorFactory;
import org.opensearch.search.aggregations.support.ValuesSourceConfig;
import org.opensearch.search.internal.SearchContext;

import java.io.ByteArrayOutputStream;
import java.lang.reflect.Field;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * The aggregations of a search that run natively: top-level {@code min}, {@code
 * max}, {@code sum}, {@code avg}, {@code value_count} and {@code stats} on a mapped numeric or date
 * field, without {@code missing}, scripts or sub-aggregations. {@link #plan} reads OpenSearch's own
 * aggregator factories -- so the name, metadata and resolved {@link DocValueFormat} are the ones its
 * aggregators would have used -- {@link Plan#blob} is the metrics blob {@code decode_metrics} in
 * {@code crates/lucene-engine/src/reader_search.rs} reads, and {@link Plan#build} makes the shard results
 * those aggregators build ({@code InternalMin} and the rest) from the native state.
 */
public final class NativeAggregations {

    /**
     * Counts {@code aggs}' buckets into the request's {@code search.max_buckets} consumer, as
     * OpenSearch's aggregators do while they build their shard results ({@code
     * consumeBucketsAndMaybeBreak}): too many is the same {@code too_many_buckets_exception}.
     */
    public static void consumeBuckets(SearchContext ctx, InternalAggregations aggs) {
        if (aggs == null || ctx.aggregations() == null || ctx.aggregations().multiBucketConsumer() == null) {
            return;
        }
        long n = countBuckets(aggs);
        if (n > 0) {
            ctx.aggregations().multiBucketConsumer().accept((int) Math.min(Integer.MAX_VALUE, n));
        }
    }

    /**
     * The buckets {@code ctx}'s request may still make ({@code search.max_buckets} less those already
     * counted), for the native pass to stop at; -1 when nothing counts them.
     */
    public static int bucketLimit(SearchContext ctx) {
        if (ctx.aggregations() == null || ctx.aggregations().multiBucketConsumer() == null) {
            return -1;
        }
        org.opensearch.search.aggregations.MultiBucketConsumerService.MultiBucketConsumer c = ctx.aggregations().multiBucketConsumer();
        return Math.max(0, c.getLimit() - c.getCount());
    }

    /**
     * {@code search.max_aggregation_rewrite_filters} for {@code ctx}'s request: the most {@code
     * date_histogram} buckets OpenSearch's filter rewrite counts from a segment's points, 0 to count
     * nothing from them.
     */
    public static int rewriteFilters(SearchContext ctx) {
        return Math.max(0, ctx.maxAggRewriteFilters());
    }

    /**
     * For a native pass that stopped with {@link NativeBridge#TOO_MANY_BUCKETS}: counts the buckets
     * it made, which throws OpenSearch's own {@code too_many_buckets_exception}. Returns for any
     * other status.
     */
    public static void checkBuckets(SearchContext ctx, int rc) {
        if (rc != NativeBridge.TOO_MANY_BUCKETS || ctx.aggregations() == null || ctx.aggregations().multiBucketConsumer() == null) {
            return;
        }
        long made;
        try {
            made = Long.parseLong(NativeBridge.lastError().trim());
        } catch (NumberFormatException e) {
            made = Integer.MAX_VALUE;
        }
        ctx.aggregations().multiBucketConsumer().accept((int) Math.min(Integer.MAX_VALUE, made));
    }

    /** Every bucket in {@code aggs}, their sub-aggregations' too. */
    static long countBuckets(InternalAggregations aggs) {
        long n = 0;
        // Indexed, not iterated: `Aggregations.iterator()` streams the list, a pipeline of objects per level.
        java.util.List<org.opensearch.search.aggregations.Aggregation> list = aggs.asList();
        for (int i = 0; i < list.size(); i++) {
            org.opensearch.search.aggregations.Aggregation a = list.get(i);
            if (a instanceof org.opensearch.search.aggregations.InternalMultiBucketAggregation<?, ?> m) {
                java.util.List<?> buckets = m.getBuckets();
                for (int j = 0; j < buckets.size(); j++) {
                    Object b = buckets.get(j);
                    n++;
                    if (b instanceof org.opensearch.search.aggregations.InternalMultiBucketAggregation.InternalBucket ib
                        && ib.getAggregations() instanceof InternalAggregations sub) {
                        n += countBuckets(sub);
                    }
                }
            } else if (a instanceof org.opensearch.search.aggregations.bucket.InternalSingleBucketAggregation sb) {
                n += countBuckets(sb.getAggregations());
            }
        }
        return n;
    }
    static final byte LONG = 0;
    static final byte DOUBLE = 1;
    static final byte FLOAT = 2;
    /** Kinds only the aggregation tree reads: {@code half_float}, and {@code scaled_float} (its factor follows). */
    static final byte HALF_FLOAT = 3;
    static final byte SCALED = 4;
    /** Doubles per field in the native output ({@code METRIC_VALUES}). */
    static final int VALUES = 6;

    enum Kind {
        MIN,
        MAX,
        SUM,
        AVG,
        VALUE_COUNT,
        STATS,
        EXTENDED
    }

    /** Where a metric's minimum or maximum comes from ({@code aggs::Source} in Rust). */
    static final byte DOC_VALUES = 0;
    static final byte POINTS_MIN = 1;
    static final byte POINTS_MAX = 2;

    /** One aggregation; {@code source} is {@link #DOC_VALUES} or, see {@link #plan}, a points bound. */
    record Metric(
        String name,
        Kind kind,
        String field,
        byte valueKind,
        DocValueFormat format,
        Map<String, Object> metadata,
        byte source,
        int needs,
        double sigma,
        // A scaled_float's scaling factor, else 0.
        double scale
    ) {}

    /**
     * A {@code terms} aggregation on a keyword field: OpenSearch's own effective thresholds (the
     * {@code shard_size} heuristic and {@code ensureValidity} applied, as {@code
     * TermsAggregatorFactory.doCreateInternal} applies them), order, format and metadata.
     */
    record Terms(
        String name,
        String field,
        DocValueFormat format,
        Map<String, Object> metadata,
        BucketOrder order,
        TermsAggregator.BucketCountThresholds thresholds,
        boolean showTermDocCountError
    ) {
        /** Its entry in the aggregations blob: the field and the effective {@code shard_size}. */
        void write(ByteArrayOutputStream out) {
            write(out, thresholds.getShardSize());
        }

        void write(ByteArrayOutputStream out, int candidates) {
            byte[] f = field.getBytes(StandardCharsets.UTF_8);
            writeInt(out, f.length);
            out.writeBytes(f);
            writeInt(out, candidates);
        }

        /**
         * One slice's {@code StringTerms} from the native result at {@code in}: what {@code
         * StandardTermsResults.buildResult} builds -- reduce order {@code KEY_ASC}, the buckets by
         * term, no error.
         */
        StringTerms read(ByteBuffer in) {
            long other = in.getLong();
            int n = in.getInt();
            List<StringTerms.Bucket> buckets = new ArrayList<>(n);
            for (int b = 0; b < n; b++) {
                long docCount = in.getLong();
                byte[] term = new byte[in.getInt()];
                in.get(term);
                buckets.add(
                    new StringTerms.Bucket(new BytesRef(term), docCount, InternalAggregations.EMPTY, showTermDocCountError, 0, format)
                );
            }
            return new StringTerms(
                name,
                BucketOrder.key(true),
                order,
                metadata,
                format,
                thresholds.getShardSize(),
                showTermDocCountError,
                other,
                buckets,
                0,
                thresholds
            );
        }
    }

    /**
     * The native aggregations of a search, or null when some aggregation must run on Lucene:
     * {@code entries} in the request's order, each a {@link Metric} or a {@link Terms}.
     */
    public record Plan(List<Object> entries, List<Metric> metrics, List<Terms> terms) {
        Plan(List<Object> entries) {
            this(entries, split(entries, true), split(entries, false));
        }

        @SuppressWarnings("unchecked")
        private static <T> List<T> split(List<Object> entries, boolean metrics) {
            ArrayList<T> out = new ArrayList<>(entries.size());
            for (Object e : entries) {
                if (e instanceof Metric == metrics) {
                    out.add((T) e);
                }
            }
            return out;
        }

        /**
         * The aggregations blob ({@code decode_metrics} in Rust): the metrics, the {@code terms},
         * then {@code slices} as {@link NativeAggregations#slices} returns them.
         */
        byte[] blob(int[][] slices) {
            List<Metric> metrics = metrics();
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            out.write(metrics.size());
            for (Metric m : metrics) {
                out.write(m.valueKind());
                out.write(m.source());
                out.write(m.needs());
                byte[] f = m.field().getBytes(StandardCharsets.UTF_8);
                writeInt(out, f.length);
                out.writeBytes(f);
            }
            List<Terms> terms = terms();
            out.write(terms.size());
            for (Terms t : terms) {
                t.write(out);
            }
            writeSlices(out, slices);
            return out.toByteArray();
        }

        /**
         * The shard results from the native output: one set per slice (a single one when {@code
         * slices} is empty), and with slices reduced as {@code NonGlobalAggCollectorManager}
         * reduces its collectors' -- each slice's sum without its delta, each slice's terms
         * through {@code InternalTerms.reduce}. {@code terms} holds the terms results, slice by
         * slice, each slice's in entry order.
         */
        InternalAggregations build(
            int[][] slices,
            long[] counts,
            double[] values,
            byte[] terms,
            InternalAggregation.ReduceContext onShard
        ) {
            int sliceCount = Math.max(1, slices.length);
            ByteBuffer termsIn = ByteBuffer.wrap(terms).order(ByteOrder.LITTLE_ENDIAN);
            int metricCount = metrics().size();
            List<InternalAggregation> all = new ArrayList<>(entries.size() * sliceCount);
            for (int s = 0; s < sliceCount; s++) {
                int metric = 0;
                for (Object e : entries) {
                    if (e instanceof Metric m) {
                        all.add(metric(m, counts, values, s * metricCount + metric++));
                    } else {
                        all.add(((Terms) e).read(termsIn));
                    }
                }
            }
            if (slices.length == 0) {
                return InternalAggregations.from(all);
            }
            return InternalAggregations.reduce(List.of(InternalAggregations.from(all)), onShard);
        }

        /**
         * The parts of the native state {@link #metric} reads for {@code kind} ({@code NEED_*} in
         * {@code aggs.rs}): the fold computes only these.
         */
        static int needs(Kind kind) {
            return switch (kind) {
                case MIN -> 8;
                case MAX -> 16;
                case SUM -> 2;
                case AVG -> 1 | 2;
                case VALUE_COUNT -> 1;
                case STATS -> 1 | 2 | 4;
                // The count, sum, extremes and (in the min-of-mins and max-of-maxes slots) the sum of squares.
                case EXTENDED -> 1 | 2 | 4 | 32;
            };
        }

        /** A metric's result from the native counts and values of state {@code i}. */
        static InternalAggregation metric(Metric m, long[] counts, double[] values, int i) {
            long count = counts[i];
            double sum = values[i * VALUES];
            double min = values[i * VALUES + 2];
            double max = values[i * VALUES + 3];
            double minOfMins = values[i * VALUES + 4];
            double maxOfMaxes = values[i * VALUES + 5];
            return switch (m.kind()) {
                case MIN -> new InternalMin(m.name(), minOfMins, m.format(), m.metadata());
                case MAX -> new InternalMax(m.name(), maxOfMaxes, m.format(), m.metadata());
                case SUM -> new InternalSum(m.name(), sum, m.format(), m.metadata());
                case AVG -> new InternalAvg(m.name(), sum, count, m.format(), m.metadata());
                case VALUE_COUNT -> new InternalValueCount(m.name(), count, m.metadata());
                case STATS -> new InternalStats(m.name(), count, sum, min, max, m.format(), m.metadata());
                case EXTENDED -> new org.opensearch.search.aggregations.metrics.InternalExtendedStats(
                    m.name(),
                    count,
                    sum,
                    min,
                    max,
                    minOfMins,
                    m.sigma(),
                    m.format(),
                    m.metadata()
                );
            };
        }
    }

    private static final String METRICS = "org.opensearch.search.aggregations.metrics.";
    private static final Field METADATA = field(AggregatorFactory.class, "metadata");
    private static final Field SUB_FACTORIES = field(AggregatorFactory.class, "factories");
    private static final Field CONFIG = field(ValuesSourceAggregatorFactory.class, "config");

    private static Field field(Class<?> c, String name) {
        try {
            Field f = c.getDeclaredField(name);
            f.setAccessible(true);
            return f;
        } catch (ReflectiveOperationException | RuntimeException e) {
            return null;
        }
    }

    private NativeAggregations() {}

    /** The slices section ending a metrics or sort blob ({@code decode_slices} in Rust). */
    static void writeSlices(ByteArrayOutputStream out, int[][] slices) {
        writeInt(out, slices.length);
        for (int[] slice : slices) {
            writeInt(out, slice.length);
            for (int segment : slice) {
                writeInt(out, segment);
            }
        }
    }

    static void writeInt(ByteArrayOutputStream out, int v) {
        for (int i = 0; i < 4; i++) {
            out.write(v >>> (8 * i));
        }
    }

    /**
     * The segments (leaf ordinals) of each slice a concurrent segment search collects, in the order
     * its collector visits them; empty when the search is not concurrent; null when a slice holds
     * only part of a segment (intra-segment search), which the native pass cannot split.
     *
     * <p>A concurrent search gives every slice its own aggregators and reduces their results on the
     * shard, so a sum's rounding depends on the slices; the native pass reproduces them.
     */
    static int[][] slices(SearchContext ctx) {
        // A time-series shard sorted by its timestamp ascending: ContextIndexSearcher visits each
        // slice's segments last first (a search that is not concurrent is one slice of every segment).
        boolean reversed = ctx.shouldUseTimeSeriesDescSortOptimization();
        if (ctx.shouldUseConcurrentSearch() == false) {
            if (reversed == false) {
                return new int[0][];
            }
            int leaves = ctx.searcher().getIndexReader().leaves().size();
            int[] all = new int[leaves];
            for (int i = 0; i < leaves; i++) {
                all[i] = leaves - 1 - i;
            }
            return new int[][] { all };
        }
        IndexSearcher.LeafSlice[] leafSlices = ctx.searcher().getSlices();
        int[][] out = new int[leafSlices.length][];
        for (int s = 0; s < leafSlices.length; s++) {
            IndexSearcher.LeafReaderContextPartition[] parts = leafSlices[s].partitions;
            out[s] = new int[parts.length];
            for (int p = 0; p < parts.length; p++) {
                if (parts[p].minDocId != 0 || parts[p].maxDocId < parts[p].ctx.reader().maxDoc()) {
                    return null;
                }
                out[s][p] = parts[p].ctx.ord;
            }
            if (reversed) {
                for (int i = 0, j = out[s].length - 1; i < j; i++, j--) {
                    int t = out[s][i];
                    out[s][i] = out[s][j];
                    out[s][j] = t;
                }
            }
        }
        return out;
    }

    /** The native plan for {@code ctx}'s aggregations, or null when any of them is not supported. */
    @SuppressWarnings("unchecked")
    public static Plan plan(SearchContext ctx) {
        if (ctx.aggregations() == null || METADATA == null || SUB_FACTORIES == null || CONFIG == null) {
            return null;
        }
        // A star-tree index answers min/max/sum/avg from its pre-aggregated tree
        // (tryPrecomputeAggregationForLeaf), whose sums round differently.
        if (ctx.getQueryShardContext() != null && ctx.getQueryShardContext().getStarTreeQueryContext() != null) {
            return null;
        }
        // Stream search builds per-segment results (StreamStringTermsAggregator and kin).
        if (ctx.isStreamSearch()) {
            return null;
        }
        AggregatorFactories factories = ctx.aggregations().factories();
        if (factories.hasGlobalAggregator()) {
            return null;
        }
        List<Object> entries = new ArrayList<>();
        try {
            for (AggregatorFactory f : factories.getFactories()) {
                if (((AggregatorFactories) SUB_FACTORIES.get(f)).countAggregators() != 0) {
                    return null;
                }
                ValuesSourceConfig config = (ValuesSourceConfig) CONFIG.get(f);
                if (config == null || config.script() != null || config.missing() != null || config.fieldContext() == null) {
                    return null;
                }
                if (f.getClass().getName().equals(TERMS_FACTORY)) {
                    Terms t = terms(ctx, f, config);
                    if (t == null) {
                        return null;
                    }
                    entries.add(t);
                    continue;
                }
                Metric m = metric(ctx, f, config, true, false);
                if (m == null) {
                    return null;
                }
                entries.add(m);
            }
        } catch (IllegalAccessException | RuntimeException e) {
            return null;
        }
        return entries.isEmpty() ? null : new Plan(List.copyOf(entries));
    }

    /** The metric of factory {@code f} over its script's doubles, or null when it is not a native metric. */
    @SuppressWarnings("unchecked")
    static Metric scriptMetric(AggregatorFactory f, ValuesSourceConfig config) throws IllegalAccessException {
        Kind kind = kind(f);
        if (kind == null) {
            return null;
        }
        double sigma = kind == Kind.EXTENDED ? (double) declared(f, "sigma") : 0;
        return new Metric(f.name(), kind, config.fieldContext() == null ? "" : config.fieldContext().field(), DOUBLE, config.format(), (Map<String, Object>) METADATA.get(f), DOC_VALUES, Plan.needs(kind), sigma, 0);
    }

    /**
     * The metric of factory {@code f}, or null when it is not one of the native metrics on a
     * numeric or date field. {@code top}: a top-level aggregation, the only kind a {@code min} or
     * {@code max} may answer from the points.
     */
    @SuppressWarnings("unchecked")
    static Metric metric(SearchContext ctx, AggregatorFactory f, ValuesSourceConfig config, boolean top, boolean wide)
        throws IllegalAccessException {
        Kind kind = kind(f);
        if (kind == null) {
            return null;
        }
        MappedFieldType fieldType = config.fieldContext().fieldType();
        byte valueKind = wide ? valueKindWide(fieldType) : valueKind(fieldType);
        if (valueKind < 0) {
            return null;
        }
        // AggregatorBase.pointReaderIfAvailable: a top-level min or max whose query is a bare
        // MatchAllDocsQuery (a request without a query; an explicit match_all is an
        // ApproximateScoreQuery in 3.8), on a field with points, reads each segment's bound off the
        // points (tryPrecomputeAggregationForLeaf) -- faster, and over a double field with a NaN
        // document a different answer (NaN sorts last among the points).
        byte source = DOC_VALUES;
        if (top
            && (kind == Kind.MIN || kind == Kind.MAX)
            && (ctx.query() == null || ctx.query().getClass() == MatchAllDocsQuery.class)
            && valueKind <= FLOAT
            && config.getPointReaderOrNull() != null) {
            source = kind == Kind.MIN ? POINTS_MIN : POINTS_MAX;
        }
        return new Metric(
            f.name(),
            kind,
            config.fieldContext().field(),
            valueKind,
            config.format(),
            (Map<String, Object>) METADATA.get(f),
            source,
            Plan.needs(kind),
            kind == Kind.EXTENDED ? (double) declared(f, "sigma") : 0,
            scale(fieldType)
        );
    }

    private static final String TERMS_FACTORY = "org.opensearch.search.aggregations.bucket.terms.TermsAggregatorFactory";
    private static final BucketOrder DEFAULT_TERMS_ORDER = BucketOrder.compound(BucketOrder.count(false), BucketOrder.key(true));
    private static final BucketOrder COUNT_ASC_TERMS_ORDER = BucketOrder.compound(BucketOrder.count(true), BucketOrder.key(true));

    /**
     * The native plan of a {@code terms} factory, or null: a keyword field, no include/exclude, the
     * default order, {@code min_doc_count} at least 1 and {@code shard_min_doc_count} 0 (so only
     * counted terms are candidates, and all of them), and no {@code _doc_count} field in the
     * index (whose documents count as many).
     */
    static Terms terms(SearchContext ctx, AggregatorFactory f, ValuesSourceConfig config) throws IllegalAccessException {
        if (config.fieldContext().fieldType() instanceof KeywordFieldMapper.KeywordFieldType == false) {
            return null;
        }
        Terms terms = hasIncludeExclude(f) ? null : termsSpec(ctx, f, config);
        // The flat pass ranks by count and counts matches only; the rest takes the tree.
        return terms != null && DEFAULT_TERMS_ORDER.equals(terms.order()) && terms.thresholds().getMinDocCount() > 0 ? terms : null;
    }

    /**
     * The native code of a {@code terms} order (the tree's {@code terms_order}): 0 {@code _count}
     * descending, 1 ascending (each with {@code BucketOrder.compound}'s key-ascending tie-breaker),
     * 2 {@code _key} ascending, 3 descending; -1 for any other.
     */
    static int orderCode(BucketOrder order) {
        if (DEFAULT_TERMS_ORDER.equals(order)) {
            return 0;
        }
        if (COUNT_ASC_TERMS_ORDER.equals(order)) {
            return 1;
        }
        if (BucketOrder.key(true).equals(order)) {
            return 2;
        }
        return BucketOrder.key(false).equals(order) ? 3 : -1;
    }

    /** Whether a {@code terms} factory has an {@code include}/{@code exclude}. */
    static boolean hasIncludeExclude(AggregatorFactory f) throws IllegalAccessException {
        return declared(f, "includeExclude") != null;
    }

    /**
     * A {@code terms} on any field, keyword or numeric, with the parameters the native side
     * takes: an order {@link #orderCode} names, any {@code min_doc_count} (0 only where the caller
     * takes it), and no {@code _doc_count} field in the shard; or null. Its {@code include}/{@code
     * exclude} is the caller's ({@link #hasIncludeExclude}).
     */
    static Terms termsSpec(SearchContext ctx, AggregatorFactory f, ValuesSourceConfig config) throws IllegalAccessException {
        return termsSpec(ctx, f, config, null);
    }

    /** Only the keyword tree can rank a complete candidate set by its average. */
    static Terms termsSpec(SearchContext ctx, AggregatorFactory f, ValuesSourceConfig config, String avg) throws IllegalAccessException {
        BucketOrder order = (BucketOrder) declared(f, "order");
        TermsAggregator.BucketCountThresholds declaredThresholds = (TermsAggregator.BucketCountThresholds) declared(
            f,
            "bucketCountThresholds"
        );
        Boolean showError = (Boolean) declared(f, "showTermDocCountError");
        if (declaredThresholds == null || showError == null) {
            return null;
        }
        if (orderCode(order) < 0 && (avg == null
            || (BucketOrder.compound(BucketOrder.aggregation(avg, true)).equals(order) == false
                && BucketOrder.compound(BucketOrder.aggregation(avg, false)).equals(order) == false))) {
            return null;
        }
        // TermsAggregatorFactory.doCreateInternal: the shard_size heuristic (not for a key order,
        // which ranks the same on every shard), then ensureValidity.
        TermsAggregator.BucketCountThresholds thresholds = new TermsAggregator.BucketCountThresholds(declaredThresholds);
        if (thresholds.getShardSize() == -1 && InternalOrder.isKeyOrder(order) == false) {
            thresholds.setShardSize(BucketUtils.suggestShardSideQueueSize(thresholds.getRequiredSize()));
        }
        thresholds.ensureValidity();
        // min_doc_count 0 only where the caller takes it (a keyword tree node without
        // sub-aggregations).
        if (thresholds.getMinDocCount() < 0 || thresholds.getShardMinDocCount() != 0) {
            return null;
        }
        for (LeafReaderContext leaf : ctx.searcher().getIndexReader().leaves()) {
            if (leaf.reader().getFieldInfos().fieldInfo(DocCountFieldMapper.NAME) != null) {
                return null;
            }
        }
        @SuppressWarnings("unchecked")
        Map<String, Object> metadata = (Map<String, Object>) METADATA.get(f);
        return new Terms(f.name(), config.fieldContext() == null ? "" : config.fieldContext().field(), config.format(), metadata, order, thresholds, showError);
    }

    /** A private field of {@code f}'s own class, or null when it has none. */
    private static Object declared(AggregatorFactory f, String name) throws IllegalAccessException {
        Field field = Reflect.declared(f.getClass(), name);
        return field == null ? null : field.get(f);
    }

    /** The factories' classes are package-private, so they are told apart by name. */
    private static Kind kind(AggregatorFactory f) {
        return switch (f.getClass().getName()) {
            case METRICS + "MinAggregatorFactory" -> Kind.MIN;
            case METRICS + "MaxAggregatorFactory" -> Kind.MAX;
            case METRICS + "SumAggregatorFactory" -> Kind.SUM;
            case METRICS + "AvgAggregatorFactory" -> Kind.AVG;
            case METRICS + "ValueCountAggregatorFactory" -> Kind.VALUE_COUNT;
            case METRICS + "StatsAggregatorFactory" -> Kind.STATS;
            case METRICS + "ExtendedStatsAggregatorFactory" -> Kind.EXTENDED;
            default -> null;
        };
    }

    /** {@link #valueKind}, and also {@code half_float} and {@code scaled_float}: for the nodes that read those. */
    static byte valueKindWide(MappedFieldType type) {
        if (type instanceof NumberFieldMapper.NumberFieldType n && n.numberType() == NumberFieldMapper.NumberType.HALF_FLOAT) {
            return HALF_FLOAT;
        }
        return scale(type) > 0 ? SCALED : valueKind(type);
    }

    /** A {@code scaled_float}'s scaling factor (the mapper's class lives in another module), else 0. */
    static double scale(MappedFieldType type) {
        if (type.getClass().getName().endsWith("ScaledFloatFieldMapper$ScaledFloatFieldType")) {
            try {
                return (double) type.getClass().getMethod("getScalingFactor").invoke(type);
            } catch (ReflectiveOperationException | RuntimeException e) {
                return 0;
            }
        }
        return 0;
    }

    /**
     * Whether a Lucene field of the type's own name holds the values a values source reads from it.
     * A constant_keyword gives every document its constant and a flat_object path lives inside one
     * shared field, so "no doc value in the field" cannot be read from the field's existence.
     */
    static boolean hasOwnDocValues(MappedFieldType type) {
        String name = type.typeName();
        return type.hasDocValues() && name.equals("constant_keyword") == false && name.equals("flat_object") == false;
    }

    /** How the field's stored longs become the doubles its aggregators read, or -1. */
    static byte valueKind(MappedFieldType type) {
        if (type instanceof NumberFieldMapper.NumberFieldType n) {
            return switch (n.numberType()) {
                case LONG, INTEGER, SHORT, BYTE -> LONG;
                case DOUBLE -> DOUBLE;
                case FLOAT -> FLOAT;
                default -> -1;
            };
        }
        if (type instanceof DateFieldMapper.DateFieldType d && d.resolution() == DateFieldMapper.Resolution.MILLISECONDS) {
            return LONG;
        }
        return -1;
    }
}
