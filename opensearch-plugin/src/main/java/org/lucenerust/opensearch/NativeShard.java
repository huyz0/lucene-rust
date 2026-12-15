/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.io.ByteArrayOutputStream;
import java.lang.reflect.Constructor;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

import org.apache.lucene.search.TermQuery;
import org.apache.lucene.util.BytesRef;
import org.opensearch.index.mapper.DocCountFieldMapper;
import org.opensearch.index.mapper.KeywordFieldMapper;
import org.opensearch.index.mapper.MappedFieldType;
import org.opensearch.script.Script;
import org.opensearch.script.ScriptType;
import org.opensearch.search.DocValueFormat;
import org.opensearch.search.aggregations.AggregationBuilder;
import org.opensearch.search.aggregations.AggregatorFactories;
import org.opensearch.search.aggregations.AggregatorFactory;
import org.opensearch.search.aggregations.BucketOrder;
import org.opensearch.search.aggregations.InternalAggregation;
import org.opensearch.search.aggregations.InternalAggregations;
import org.opensearch.search.aggregations.bucket.histogram.AutoDateHistogramAggregationBuilder;
import org.opensearch.search.aggregations.bucket.histogram.InternalAutoDateHistogram;
import org.opensearch.search.aggregations.bucket.histogram.InternalVariableWidthHistogram;
import org.opensearch.search.aggregations.bucket.histogram.VariableWidthHistogramAggregationBuilder;
import org.opensearch.search.aggregations.bucket.sampler.DiversifiedAggregationBuilder;
import org.opensearch.search.aggregations.bucket.sampler.InternalSampler;
import org.opensearch.search.aggregations.bucket.sampler.SamplerAggregationBuilder;
import org.opensearch.search.aggregations.bucket.terms.StringTerms;
import org.opensearch.search.aggregations.bucket.terms.TermsAggregationBuilder;
import org.opensearch.search.aggregations.metrics.InternalScriptedMetric;
import org.opensearch.search.aggregations.metrics.ScriptedMetricAggregationBuilder;
import org.opensearch.search.aggregations.support.ValuesSourceConfig;
import org.opensearch.search.internal.SearchContext;

import static org.lucenerust.opensearch.NativeAggregationTree.get;
import static org.lucenerust.opensearch.NativeAggregationTree.writeString;
import static org.lucenerust.opensearch.NativeAggregations.writeInt;

/** Single-leaf collectors in agg_tree.rs and agg_tree/shard.rs. Only shard result construction runs here. */
final class NativeShard {
    private static final byte AGG_SHARD = 25;

    @FunctionalInterface
    private interface Decoder {
        InternalAggregation read(ByteBuffer in) throws ReflectiveOperationException;
    }

    private final SearchContext ctx;
    private final AggregatorFactory factory;
    private final AggregationBuilder builder;
    private final ByteArrayOutputStream out = new ByteArrayOutputStream();

    private NativeShard(SearchContext ctx, AggregatorFactory factory, AggregationBuilder builder) {
        this.ctx = ctx;
        this.factory = factory;
        this.builder = builder;
        out.write(1);
        out.write(AGG_SHARD);
    }

    static InternalAggregations run(SearchContext ctx, long handle, byte[] query) {
        var leaves = ctx.searcher().getIndexReader().leaves();
        if (leaves.size() != 1 || leaves.getFirst().reader().getFieldInfos().fieldInfo(DocCountFieldMapper.NAME) != null
            || ctx.request().source() == null || ctx.request().source().aggregations() == null) {
            return null;
        }
        var builders = ctx.request().source().aggregations().getAggregatorFactories();
        if (builders.size() != 1) {
            return null;
        }
        NativeShard plan = new NativeShard(ctx, ctx.aggregations().factories().getFactories()[0], builders.iterator().next());
        try {
            Decoder decoder = plan.plan();
            if (decoder == null) {
                return null;
            }
            byte[][] result = new byte[1][];
            int rc = NativeSearch.aggregateTree(handle, query, plan.out.toByteArray(), false, result);
            if (rc != NativeBridge.OK) {
                NativeMemory.check(rc);
                return null;
            }
            if (result[0].length == 0) {
                return null;
            }
            ByteBuffer in = ByteBuffer.wrap(result[0]).order(ByteOrder.LITTLE_ENDIAN);
            InternalAggregations aggs = InternalAggregations.from(List.of(decoder.read(in)));
            if (in.hasRemaining()) {
                throw new IllegalStateException("unexpected shard result bytes");
            }
            // A childless auto-date histogram on a single leaf already has
            // sorted, unique buckets within the selected rounding's limit.
            // Empty buckets and inner intervals belong to the final reduce.
            if (plan.builder instanceof AutoDateHistogramAggregationBuilder) {
                return aggs;
            }
            return ctx.shouldUseConcurrentSearch() ? InternalAggregations.reduce(List.of(aggs), ctx.partialOnShard()) : aggs;
        } catch (ReflectiveOperationException e) {
            return null;
        }
    }

    private Decoder plan() throws ReflectiveOperationException {
        if (!builder.getName().equals(factory.name())) {
            return null;
        }
        if (!builder.getSubAggregations().isEmpty()) {
            return bucket();
        }
        if (builder instanceof TermsAggregationBuilder t) {
            return keys(t);
        }
        if (builder instanceof ScriptedMetricAggregationBuilder m) {
            return accumulation(m);
        }
        if (builder instanceof AutoDateHistogramAggregationBuilder d) {
            return dates(d);
        }
        if (builder instanceof VariableWidthHistogramAggregationBuilder h) {
            return variable(h);
        }
        return "matrix_stats".equals(builder.getType()) ? matrix() : null;
    }

    private boolean number(MappedFieldType type) {
        if (type == null || !NativeAggregations.hasOwnDocValues(type)) {
            return false;
        }
        byte code = NativeAggregations.valueKind(type);
        if (code != NativeAggregations.DOUBLE && code != NativeAggregations.LONG) {
            return false;
        }
        writeString(out, type.name());
        out.write(code);
        return true;
    }

    private static Constructor<?> constructor(Class<?> type, Class<?>... params) throws ReflectiveOperationException {
        var ctor = type.getDeclaredConstructor(params);
        ctor.setAccessible(true);
        return ctor;
    }

    // Recognize only typed, side-effect-free field reads and an additive state update.
    private static final String FIELD = "doc\\['([A-Za-z0-9_.]+)'\\]\\.value";
    private static final Pattern KEY = Pattern.compile(FIELD + "\\s*\\+\\s*'([^'\\\\]{1,8})'\\s*\\+\\s*\\(" + FIELD
        + "\\s*%\\s*([1-9][0-9]{0,3})\\)");
    private static final Pattern INIT = Pattern.compile("state\\.([a-zA-Z_][a-zA-Z_0-9]*)\\s*=\\s*0\\.0");
    private static final Pattern ADD = Pattern.compile("state\\.([a-zA-Z_][a-zA-Z_0-9]*)\\s*\\+=\\s*" + FIELD);

    private static String inline(Script script) {
        if (script == null || script.getType() != ScriptType.INLINE || !"painless".equals(script.getLang())
            || !script.getParams().isEmpty() || (script.getOptions() != null && !script.getOptions().isEmpty())) {
            return "";
        }
        return script.getIdOrCode().trim();
    }

    private Decoder accumulation(ScriptedMetricAggregationBuilder m) throws ReflectiveOperationException {
        Matcher init = INIT.matcher(inline(m.initScript()));
        Matcher add = ADD.matcher(inline(m.mapScript()));
        if (!init.matches() || !add.matches() || !init.group(1).equals(add.group(1))
            || !inline(m.combineScript()).equals("return state." + init.group(1))
            || m.params() != null && !m.params().isEmpty() || m.reduceScript() == null) {
            return null;
        }
        MappedFieldType value = ctx.mapperService().fieldType(add.group(2));
        out.write(1);
        if (value == null || !"double".equals(value.typeName()) || !number(value)) {
            return null;
        }
        var ctor = constructor(InternalScriptedMetric.class, String.class, List.class, Script.class, Map.class);
        return in -> (InternalAggregation) ctor.newInstance(m.getName(), List.of(in.getDouble()), m.reduceScript(), get(factory, "metadata"));
    }

    private NativeAggregations.Terms terms(AggregatorFactory f) throws ReflectiveOperationException {
        var config = (ValuesSourceConfig) get(f, "config");
        var t = NativeAggregations.termsSpec(ctx, f, config);
        if (t == null || NativeAggregations.orderCode(t.order()) != 0 || t.thresholds().getMinDocCount() == 0
            || t.thresholds().getShardSize() > 65535 || NativeAggregations.hasIncludeExclude(f) || config.missing() != null) {
            return null;
        }
        return t;
    }

    private Decoder keys(TermsAggregationBuilder t) throws ReflectiveOperationException {
        Matcher key = KEY.matcher(inline(t.script()));
        if (!key.matches()) {
            return null;
        }
        var keyword = ctx.mapperService().fieldType(key.group(1));
        var integer = ctx.mapperService().fieldType(key.group(3));
        var terms = terms(factory);
        if (terms == null || !(keyword instanceof KeywordFieldMapper.KeywordFieldType) || !keyword.hasDocValues()
            || integer == null || !integer.hasDocValues() || !List.of("integer", "long", "short", "byte").contains(integer.typeName())) {
            return null;
        }
        out.write(0);
        writeString(out, keyword.name());
        writeString(out, integer.name());
        writeString(out, key.group(2));
        writeInt(out, Integer.parseInt(key.group(4)));
        writeInt(out, terms.thresholds().getShardSize());
        return in -> readTerms(in, terms);
    }

    private static StringTerms readTerms(ByteBuffer in, NativeAggregations.Terms t) {
        long other = in.getLong();
        int n = in.getInt();
        List<StringTerms.Bucket> buckets = new ArrayList<>(n);
        for (int i = 0; i < n; i++) {
            byte[] key = new byte[in.getInt()];
            in.get(key);
            buckets.add(new StringTerms.Bucket(new BytesRef(key), in.getLong(), InternalAggregations.EMPTY,
                t.showTermDocCountError(), 0, t.format()));
        }
        return new StringTerms(t.name(), BucketOrder.key(true), t.order(), t.metadata(), t.format(), t.thresholds().getShardSize(),
            t.showTermDocCountError(), other, buckets, 0, t.thresholds());
    }

    private Decoder bucket() throws ReflectiveOperationException {
        var subs = ((AggregatorFactories) get(factory, "factories")).getFactories();
        if (subs.length != 1 || !(builder.getSubAggregations().iterator().next() instanceof TermsAggregationBuilder child)
            || !child.getSubAggregations().isEmpty() || child.script() != null) {
            return null;
        }
        var config = (ValuesSourceConfig) get(subs[0], "config");
        if (!NativeFieldMetrics.plain(config) || !(config.fieldContext().fieldType() instanceof KeywordFieldMapper.KeywordFieldType)) {
            return null;
        }
        var t = terms(subs[0]);
        if (t == null) {
            return null;
        }
        Class<?> result = InternalSampler.class;
        if (builder instanceof SamplerAggregationBuilder sampler) {
            if (sampler.shardSize() < 1 || sampler.shardSize() > 65535) {
                return null;
            }
            out.write(5);
            writeInt(out, sampler.shardSize());
        } else if (builder instanceof DiversifiedAggregationBuilder d) {
            var key = (ValuesSourceConfig) get(factory, "config");
            if (d.maxDocsPerValue() != 1 || d.executionHint() != null || d.shardSize() < 1 || d.shardSize() > 65535
                || !NativeFieldMetrics.plain(key) || !(key.fieldContext().fieldType() instanceof KeywordFieldMapper.KeywordFieldType)) {
                return null;
            }
            out.write(6);
            writeInt(out, d.shardSize());
            writeString(out, key.fieldContext().field());
        } else if (builder.getType().equals("parent") || builder.getType().equals("children")) {
            boolean parent = builder.getType().equals("parent");
            var id = (ValuesSourceConfig) get(factory, "config");
            if (id.fieldContext() == null || !(get(factory, "parentFilter") instanceof TermQuery p)
                || !(get(factory, "childFilter") instanceof TermQuery ch)) {
                return null;
            }
            out.write(7);
            writeString(out, p.getTerm().field());
            writeString(out, id.fieldContext().field());
            writeString(out, (parent ? ch : p).getTerm().text());
            writeString(out, (parent ? p : ch).getTerm().text());
            result = factory.getClass().getClassLoader().loadClass("org.opensearch.join.aggregations.Internal" + (parent ? "Parent" : "Children"));
        } else {
            return null;
        }
        writeString(out, t.field());
        writeInt(out, t.thresholds().getShardSize());
        var ctor = constructor(result, String.class, long.class, InternalAggregations.class, Map.class);
        return in -> (InternalAggregation) ctor.newInstance(builder.getName(), in.getLong(),
            InternalAggregations.from(List.of(readTerms(in, t))), get(factory, "metadata"));
    }

    private Decoder matrix() throws ReflectiveOperationException {
        if (!(get(factory, "configs") instanceof Map<?, ?> configs) || configs.size() != 2) {
            return null;
        }
        // MatrixStatsAggregatorFactory uses a TreeMap. Delta multiplication is order-sensitive.
        String[] names = configs.keySet().toArray(String[]::new);
        java.util.Arrays.sort(names);
        out.write(2);
        for (String field : names) {
            if (!(configs.get(field) instanceof ValuesSourceConfig config)
                || !NativeFieldMetrics.plain(config) || !number(config.fieldContext().fieldType())) {
                return null;
            }
        }
        ClassLoader loader = factory.getClass().getClassLoader();
        String pkg = "org.opensearch.search.aggregations.matrix.stats.";
        Class<?> state = loader.loadClass(pkg + "RunningStats");
        var stats = constructor(state, String[].class);
        var ctor = constructor(loader.loadClass(pkg + "InternalMatrixStats"), String.class, long.class, state,
            loader.loadClass(pkg + "MatrixStatsResults"), Map.class, String[].class);
        return in -> {
            long n = in.getLong();
            Object running = stats.newInstance((Object) names);
            var count = state.getDeclaredField("docCount");
            count.setAccessible(true);
            count.setLong(running, n);
            long[] counts = (long[]) get(running, "countsArr");
            counts[0] = counts[1] = n;
            for (String field : List.of("fieldSumArr", "meansArr", "variancesArr", "skewnessArr", "kurtosisArr")) {
                double[] values = (double[]) get(running, field);
                values[0] = in.getDouble();
                values[1] = in.getDouble();
            }
            ((double[][]) get(running, "covariancesArr"))[0][1] = in.getDouble();
            return (InternalAggregation) ctor.newInstance(builder.getName(), n, running, null, get(factory, "metadata"), names);
        };
    }

    private record DateConstructors(Constructor<?> info, Constructor<?> histogram) {
        static final DateConstructors INSTANCE = resolve();

        private static DateConstructors resolve() {
            try {
                var type = InternalAutoDateHistogram.class;
                Class<?> info = Class.forName(type.getName() + "$BucketInfo");
                return new DateConstructors(
                    constructor(info, AutoDateHistogramAggregationBuilder.RoundingInfo[].class, int.class, InternalAggregations.class),
                    constructor(type, String.class, List.class, int.class, info, DocValueFormat.class, Map.class, long.class)
                );
            } catch (ReflectiveOperationException e) {
                return null;
            }
        }
    }

    private Decoder dates(AutoDateHistogramAggregationBuilder d) throws ReflectiveOperationException {
        var config = (ValuesSourceConfig) get(factory, "config");
        var roundings = (AutoDateHistogramAggregationBuilder.RoundingInfo[]) get(factory, "roundingInfos");
        out.write(3);
        if (d.timeZone() != null || d.getNumBuckets() > 4096 || roundings.length != 6 || !NativeFieldMetrics.plain(config)
            || !"date".equals(config.fieldContext().fieldType().typeName()) || !number(config.fieldContext().fieldType())) {
            return null;
        }
        writeInt(out, d.getNumBuckets());
        var constructors = DateConstructors.INSTANCE;
        if (constructors == null) {
            return null;
        }
        var empty = constructors.info();
        var ctor = constructors.histogram();
        return in -> {
            int level = in.get();
            int n = in.getInt();
            List<InternalAutoDateHistogram.Bucket> buckets = new ArrayList<>(n);
            for (int i = 0; i < n; i++) {
                buckets.add(new InternalAutoDateHistogram.Bucket(in.getLong(), in.getLong(), config.format(), InternalAggregations.EMPTY));
            }
            return (InternalAggregation) ctor.newInstance(d.getName(), buckets, d.getNumBuckets(),
                empty.newInstance(roundings, level, InternalAggregations.EMPTY), config.format(), get(factory, "metadata"), 1L);
        };
    }

    private Decoder variable(VariableWidthHistogramAggregationBuilder h) throws ReflectiveOperationException {
        var config = (ValuesSourceConfig) get(factory, "config");
        out.write(4);
        if (h.getShardSize() > 4096 || h.getInitialBuffer() > 100000 || !NativeFieldMetrics.plain(config)
            || !number(config.fieldContext().fieldType())) {
            return null;
        }
        writeInt(out, h.getShardSize());
        writeInt(out, h.getInitialBuffer());
        var type = InternalVariableWidthHistogram.class;
        Class<?> info = Class.forName(type.getName() + "$EmptyBucketInfo");
        var empty = constructor(info, InternalAggregations.class);
        var ctor = constructor(type, String.class, List.class, info, int.class, DocValueFormat.class, Map.class);
        return in -> {
            int n = in.getInt();
            List<InternalVariableWidthHistogram.Bucket> buckets = new ArrayList<>(n);
            for (int i = 0; i < n; i++) {
                double center = in.getDouble();
                var bounds = new InternalVariableWidthHistogram.Bucket.BucketBounds(in.getDouble(), in.getDouble());
                buckets.add(new InternalVariableWidthHistogram.Bucket(center, bounds, in.getLong(), config.format(), InternalAggregations.EMPTY));
            }
            return (InternalAggregation) ctor.newInstance(h.getName(), buckets, empty.newInstance(InternalAggregations.EMPTY),
                h.getNumBuckets(), config.format(), get(factory, "metadata"));
        };
    }
}
