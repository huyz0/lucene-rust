/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import com.amazon.randomcutforest.RandomCutForest;
import com.amazon.randomcutforest.config.ForestMode;
import com.amazon.randomcutforest.config.Precision;
import com.amazon.randomcutforest.parkservices.ThresholdedRandomCutForest;
import com.amazon.randomcutforest.parkservices.state.ThresholdedRandomCutForestMapper;
import com.amazon.randomcutforest.parkservices.state.ThresholdedRandomCutForestState;
import com.amazon.randomcutforest.state.RandomCutForestMapper;
import com.amazon.randomcutforest.state.RandomCutForestState;
import com.amazon.randomcutforest.summarization.Summarizer;
import io.protostuff.LinkedBuffer;
import io.protostuff.ProtostuffIOUtil;
import io.protostuff.runtime.RuntimeSchema;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TimeZone;
import java.util.function.BiFunction;
import org.opensearch.ml.engine.algorithms.clustering.SerializableSummary;

/** Stock RCF state schemas and sequential scoring order. */
@SuppressWarnings("deprecation")
final class ForestModels {
    private final TabularModels spec;
    private final TrainingFrame frame;
    private final int trees;
    private final int sample;
    private final int after;
    private final List<Object[]> rows = new ArrayList<>();
    private String[] columns;

    ForestModels(TabularModels spec) {
        this.spec = spec;
        frame = spec.frame();
        trees = spec.integer("number_of_trees", 30);
        sample = spec.integer("sample_size", 256);
        after = spec.integer("output_after", 32);
    }

    private static <T> byte[] save(T state, Class<T> type) {
        return ProtostuffIOUtil.toByteArray(state, RuntimeSchema.getSchema(type), LinkedBuffer.allocate(512));
    }

    private static <T> T read(byte[] bytes, Class<T> type) {
        var schema = RuntimeSchema.getSchema(type);
        T state = schema.newMessage();
        ProtostuffIOUtil.mergeFrom(bytes, state, schema);
        return state;
    }

    byte[] train() throws java.io.IOException {
        return switch (spec.algorithm()) {
            case "BATCH_RCF" -> save(batchMapper().toState(batch(null)), RandomCutForestState.class);
            case "FIT_RCF" -> save(new ThresholdedRandomCutForestMapper().toState(fit(null)), ThresholdedRandomCutForestState.class);
            case "RCF_SUMMARIZE" -> TabularModels.serialize(summary(points()));
            default -> throw new IllegalArgumentException(spec.algorithm());
        };
    }

    Map<String, Object> predict(byte[] bytes) throws Exception {
        switch (spec.algorithm()) {
            case "BATCH_RCF" -> batch(bytes);
            case "FIT_RCF" -> fit(bytes);
            case "RCF_SUMMARIZE" -> {
                float[][] points = points();
                var centers = (bytes == null ? summary(points) : (SerializableSummary) TabularModels.read(bytes)).summaryPoints;
                columns = new String[] { "ClusterID" };
                var metric = distance();
                for (float[] point : points) {
                    int best = -1;
                    double minimum = Double.MAX_VALUE;
                    for (int i = 0; i < centers.length; i++) {
                        double current = metric.apply(point, centers[i]);
                        if (current < minimum) {
                            minimum = current;
                            best = i;
                        }
                    }
                    rows.add(new Object[] { best });
                }
            }
            default -> throw new IllegalArgumentException(spec.algorithm());
        }
        return TrainingFrame.output(columns, rows);
    }

    private static RandomCutForestMapper batchMapper() {
        var mapper = new RandomCutForestMapper();
        mapper.setSaveExecutorContextEnabled(true);
        return mapper;
    }

    private RandomCutForest batch(byte[] bytes) {
        var forest = bytes == null
            ? RandomCutForest.builder().dimensions(frame.names().length).numberOfTrees(trees).sampleSize(sample)
                .outputAfter(after).parallelExecutionEnabled(false).build()
            : batchMapper().toModel(read(bytes, RandomCutForestState.class));
        int trainSize = bytes == null ? spec.integer("training_data_size", frame.rows().length) : 0;
        columns = new String[] { "score", "anomalous" };
        for (int i = 0; i < frame.rows().length; i++) {
            double[] point = frame.features(i, -1);
            double score = forest.getAnomalyScore(point);
            if (i < trainSize) forest.update(point);
            rows.add(new Object[] { score, score > spec.number("anomaly_score_threshold", 1) });
        }
        return forest;
    }

    private ThresholdedRandomCutForest fit(byte[] bytes) {
        int shingle = spec.integer("shingle_size", 8);
        var forest = bytes == null
            ? ThresholdedRandomCutForest.builder().dimensions(Math.multiplyExact(shingle, frame.names().length - 1))
                .sampleSize(sample).numberOfTrees(trees).timeDecay(spec.number("time_decay", 0.0001)).outputAfter(after)
                .initialAcceptFraction((double) after / sample).parallelExecutionEnabled(false).compact(true)
                .precision(Precision.FLOAT_32).boundingBoxCacheFraction(1).shingleSize(shingle).internalShinglingEnabled(true)
                .anomalyRate(spec.number("anomaly_rate", 0.005)).forestMode(ForestMode.STANDARD).build()
            : new ThresholdedRandomCutForestMapper().toModel(read(bytes, ThresholdedRandomCutForestState.class));
        String time = spec.parameters().getOrDefault("time_field", "timestamp").toString();
        int offset = frame.column(time);
        var format = new SimpleDateFormat(spec.parameters().getOrDefault("date_format", "yyyy-MM-dd HH:mm:ss").toString(), Locale.ROOT);
        format.setTimeZone(TimeZone.getTimeZone(spec.parameters().getOrDefault("time_zone", "UTC").toString()));
        columns = new String[] { "score", "anomaly_grade", time };
        for (int i = 0; i < frame.rows().length; i++) {
            long timestamp = -1;
            if (offset >= 0) {
                Object cell = frame.rows()[i][offset];
                try {
                    timestamp = cell instanceof Number n ? n.longValue() : format.parse(cell.toString()).getTime();
                } catch (java.text.ParseException e) {
                    throw new IllegalArgumentException("Failed to parse timestamp " + cell, e);
                }
            }
            var result = forest.process(frame.features(i, offset), timestamp);
            rows.add(new Object[] { result.getRCFScore(), result.getAnomalyGrade(), timestamp });
        }
        return forest;
    }

    private float[][] points() {
        float[][] points = new float[frame.rows().length][frame.names().length];
        for (int i = 0; i < points.length; i++) {
            double[] row = frame.features(i, -1);
            for (int j = 0; j < row.length; j++) points[i][j] = (float) row[j];
        }
        return points;
    }

    private BiFunction<float[], float[], Double> distance() {
        return switch (spec.option("distance_type", "L2")) {
            case "L1" -> Summarizer::L1distance;
            case "LINFINITY" -> Summarizer::LInfinitydistance;
            case "L2" -> Summarizer::L2distance;
            default -> throw new IllegalArgumentException("Invalid distance");
        };
    }

    private SerializableSummary summary(float[][] points) {
        int max = spec.integer("max_k", 10);
        int initial = spec.integer("initial_k", max);
        if (max <= 0 || initial <= 0) throw new IllegalArgumentException("Expected positive cluster counts");
        return new SerializableSummary(Summarizer.summarize(points, max, initial,
            !Boolean.FALSE.equals(spec.parameters().get("phase1_reassign")), distance(),
            java.util.concurrent.ThreadLocalRandom.current().nextLong(), Boolean.TRUE.equals(spec.parameters().get("parallel"))));
    }
}
