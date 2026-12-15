/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.io.IOException;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import org.opensearch.core.common.io.stream.StreamInput;
import org.opensearch.core.common.io.stream.StreamOutput;

/** Ordered optional fields of MLAlgoParams. The two regression layouts differ even for common fields. */
final class MlTrainingParameters {
    private MlTrainingParameters() {}

    private enum Kind { INT, DOUBLE, BOOLEAN, LONG, STRING, ENUM }

    private record Field(String key, Kind kind, List<String> choices) {
        Field(String key, Kind kind) {
            this(key, kind, List.of());
        }

        Field(String key, String... choices) {
            this(key, Kind.ENUM, List.of(choices));
        }

        Object read(StreamInput in) throws IOException {
            return switch (kind) {
                case INT -> in.readOptionalInt();
                case DOUBLE -> in.readOptionalDouble();
                case LONG -> in.readOptionalLong();
                case BOOLEAN -> in.readOptionalBoolean();
                case STRING -> in.readOptionalString();
                case ENUM -> in.readBoolean() ? MlStockWire.name(choices, in, key) : null;
            };
        }

        void write(StreamOutput out, Object value) throws IOException {
            String text = value == null ? null : value.toString();
            switch (kind) {
                case INT -> out.writeOptionalInt(text == null ? null : Integer.valueOf(text));
                case DOUBLE -> out.writeOptionalDouble(text == null ? null : Double.valueOf(text));
                case LONG -> out.writeOptionalLong(text == null ? null : Long.valueOf(text));
                case BOOLEAN -> out.writeOptionalBoolean(text == null ? null : Boolean.valueOf(text));
                case STRING -> out.writeOptionalString(text);
                case ENUM -> {
                    out.writeBoolean(text != null);
                    if (text != null) {
                        int i = 0;
                        while (i < choices.size() && !choices.get(i).equalsIgnoreCase(text)) i++;
                        if (i == choices.size()) throw new IllegalArgumentException("Invalid " + key + ": " + text);
                        out.writeVInt(i);
                    }
                }
            }
        }
    }

    private static Field integer(String key) { return new Field(key, Kind.INT); }
    private static Field decimal(String key) { return new Field(key, Kind.DOUBLE); }
    private static Field text(String key) { return new Field(key, Kind.STRING); }

    private static final Field OPTIMISER = new Field("optimiser", "SIMPLE_SGD", "LINEAR_DECAY_SGD", "SQRT_DECAY_SGD",
        "ADA_GRAD", "ADA_DELTA", "ADAM", "RMS_PROP");
    private static final Field MOMENTUM = new Field("momentum_type", "STANDARD", "NESTEROV");

    private static final Map<String, List<Field>> LAYOUTS = Map.of(
        "KMEANS", List.of(integer("centroids"), integer("iterations"), new Field("distance_type", "EUCLIDEAN", "COSINE", "L1")),
        "RCF_SUMMARIZE", List.of(integer("max_k"), integer("initial_k"), new Field("phase1_reassign", Kind.BOOLEAN),
            new Field("parallel", Kind.BOOLEAN), new Field("distance_type", "L1", "L2", "LInfinity")),
        "AD_LIBSVM", List.of(new Field("kernel", "LINEAR", "POLY", "RBF", "SIGMOID"), decimal("gamma"), decimal("nu"),
            decimal("cost"), decimal("coeff"), decimal("epsilon"), integer("degree")),
        "FIT_RCF", List.of(integer("number_of_trees"), integer("shingle_size"), integer("sample_size"), integer("output_after"),
            decimal("time_decay"), decimal("anomaly_rate"), text("time_field"), text("date_format"), text("time_zone")),
        "BATCH_RCF", List.of(integer("number_of_trees"), integer("shingle_size"), integer("sample_size"), integer("output_after"),
            integer("training_data_size"), decimal("anomaly_score_threshold")),
        "LINEAR_REGRESSION", List.of(new Field("objective", "SQUARED_LOSS", "ABSOLUTE_LOSS", "HUBER"), OPTIMISER,
            decimal("learning_rate"), MOMENTUM, decimal("momentum_factor"), decimal("epsilon"), decimal("beta1"), decimal("beta2"),
            decimal("decay_rate"), integer("epochs"), integer("batch_size"), integer("logging_interval"), new Field("seed", Kind.LONG), text("target")),
        "LOGISTIC_REGRESSION", List.of(new Field("objective", "HINGE", "LOGMULTICLASS"), OPTIMISER, MOMENTUM,
            decimal("learning_rate"), decimal("epsilon"), decimal("momentum_factor"), decimal("beta1"), decimal("beta2"),
            decimal("decay_rate"), integer("epochs"), integer("batch_size"), integer("logging_interval"), new Field("seed", Kind.LONG), text("target"))
    );

    static Map<String, Object> read(StreamInput in, String function) throws IOException {
        Map<String, Object> params = new LinkedHashMap<>();
        for (Field field : LAYOUTS.get(function)) {
            Object value = field.read(in);
            if (value != null) params.put(field.key(), value);
        }
        return params;
    }

    static void write(StreamOutput out, String function, Map<?, ?> params) throws IOException {
        for (Field field : LAYOUTS.get(function)) field.write(out, params.get(field.key()));
    }
}
