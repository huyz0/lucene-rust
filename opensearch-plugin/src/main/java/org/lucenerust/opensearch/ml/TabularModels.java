/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.ObjectInputFilter;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.function.IntFunction;

import org.tribuo.Example;
import org.tribuo.Model;
import org.tribuo.MutableDataset;
import org.tribuo.Output;
import org.tribuo.OutputFactory;
import org.tribuo.Trainer;
import org.tribuo.anomaly.AnomalyFactory;
import org.tribuo.anomaly.Event;
import org.tribuo.anomaly.libsvm.LibSVMAnomalyTrainer;
import org.tribuo.anomaly.libsvm.SVMAnomalyType;
import org.tribuo.classification.Label;
import org.tribuo.classification.LabelFactory;
import org.tribuo.classification.sgd.objectives.Hinge;
import org.tribuo.classification.sgd.objectives.LogMulticlass;
import org.tribuo.clustering.ClusterID;
import org.tribuo.clustering.ClusteringFactory;
import org.tribuo.clustering.kmeans.KMeansTrainer;
import org.tribuo.common.libsvm.KernelType;
import org.tribuo.common.libsvm.SVMParameters;
import org.tribuo.datasource.ListDataSource;
import org.tribuo.impl.ArrayExample;
import org.tribuo.math.StochasticGradientOptimiser;
import org.tribuo.math.optimisers.AdaDelta;
import org.tribuo.math.optimisers.AdaGrad;
import org.tribuo.math.optimisers.Adam;
import org.tribuo.math.optimisers.RMSProp;
import org.tribuo.math.optimisers.SGD;
import org.tribuo.provenance.SimpleDataSourceProvenance;
import org.tribuo.regression.RegressionFactory;
import org.tribuo.regression.Regressor;
import org.tribuo.regression.sgd.objectives.AbsoluteLoss;
import org.tribuo.regression.sgd.objectives.Huber;
import org.tribuo.regression.sgd.objectives.SquaredLoss;

/** ML Commons' tabular models use the Tribuo 4.2.1 object format. */
@SuppressWarnings("deprecation")
record TabularModels(String algorithm, TrainingFrame frame, Map<String, Object> parameters) {
    int integer(String key, int fallback) {
        return ((Number) parameters.getOrDefault(key, fallback)).intValue();
    }

    double number(String key, double fallback) {
        return ((Number) parameters.getOrDefault(key, fallback)).doubleValue();
    }

    String option(String key, String fallback) {
        return parameters.getOrDefault(key, fallback).toString().toUpperCase(Locale.ROOT);
    }

    private <T extends Output<T>> MutableDataset<T> data(OutputFactory<T> factory, int omit, IntFunction<T> labels) {
        List<Example<T>> examples = new ArrayList<>();
        List<String> names = new ArrayList<>(List.of(frame.names()));
        if (omit >= 0) names.remove(omit);
        String[] features = names.toArray(String[]::new);
        for (int i = 0; i < frame.rows().length; i++) {
            examples.add(new ArrayExample<>(labels.apply(i), features, frame.features(i, omit)));
        }
        return new MutableDataset<>(new ListDataSource<>(examples, factory, new SimpleDataSourceProvenance(algorithm, factory)));
    }

    private StochasticGradientOptimiser optimiser(boolean linear) {
        double lr = number("learning_rate", linear ? 0.01 : 1.0);
        double epsilon = number("epsilon", linear ? 1e-6 : 0.1);
        double factor = number("momentum_factor", 0);
        var momentum = SGD.Momentum.valueOf(option("momentum_type", "STANDARD"));
        if (lr < 0 || epsilon < 0 || factor < 0) throw new IllegalArgumentException("Invalid learning parameters");
        return switch (option("optimiser", "ADA_GRAD")) {
            case "SIMPLE_SGD" -> SGD.getSimpleSGD(lr, factor, momentum);
            case "LINEAR_DECAY_SGD" -> SGD.getLinearDecaySGD(lr, factor, momentum);
            case "SQRT_DECAY_SGD" -> SGD.getSqrtDecaySGD(lr, factor, momentum);
            case "ADA_DELTA" -> new AdaDelta(factor, epsilon);
            case "ADAM" -> new Adam(lr, number("beta1", 0.9), number("beta2", 0.99), epsilon);
            case "RMS_PROP" -> new RMSProp(lr, factor, epsilon, number("decay_rate", 0.9));
            case "ADA_GRAD" -> new AdaGrad(lr, epsilon);
            default -> throw new IllegalArgumentException("Invalid optimiser");
        };
    }

    private Model<?> regression(boolean linear) {
        String target = (String) parameters.get("target");
        int column = frame.column(target);
        if (column < 0) throw new IllegalArgumentException("Missing target column");
        long seed = ((Number) parameters.getOrDefault("seed", Trainer.DEFAULT_SEED)).longValue();
        int epochs = integer("epochs", linear ? 1000 : 5);
        int interval = integer("logging_interval", linear ? -1 : 1000);
        int batch = integer("batch_size", 1);
        if (epochs < 0 || batch <= 0 || interval == 0 || interval < -1) throw new IllegalArgumentException("Invalid training parameters");
        if (linear) {
            var trainer = new org.tribuo.regression.sgd.linear.LinearSGDTrainer(switch (option("objective", "SQUARED_LOSS")) {
                case "ABSOLUTE_LOSS" -> new AbsoluteLoss();
                case "HUBER" -> new Huber();
                case "SQUARED_LOSS" -> new SquaredLoss();
                default -> throw new IllegalArgumentException("Invalid objective");
            }, optimiser(true), epochs, interval, batch, seed);
            return trainer.train(data(new RegressionFactory(), column,
                i -> new Regressor(target, ((Number) frame.rows()[i][column]).doubleValue())));
        }
        var trainer = new org.tribuo.classification.sgd.linear.LinearSGDTrainer(
            option("objective", "LOG_MULTICLASS").equals("HINGE") ? new Hinge() : new LogMulticlass(),
            optimiser(false), epochs, interval, batch, seed);
        return trainer.train(data(new LabelFactory(), column, i -> {
            if (!(frame.rows()[i][column] instanceof String label)) throw new RuntimeException("the value isn't String type");
            return new Label(label);
        }));
    }

    private Model<?> fit() {
        return switch (algorithm) {
            case "LINEAR_REGRESSION", "LOGISTIC_REGRESSION" -> regression(algorithm.equals("LINEAR_REGRESSION"));
            case "KMEANS" -> {
                int k = integer("centroids", 2);
                int iterations = integer("iterations", 10);
                if (k <= 0) throw new IllegalArgumentException("K should be positive.");
                if (iterations <= 0) throw new IllegalArgumentException("Iterations should be positive.");
                var trainer = new KMeansTrainer(k, iterations, KMeansTrainer.Distance.valueOf(option("distance_type", "EUCLIDEAN")),
                    Math.max(1, Runtime.getRuntime().availableProcessors() / 2), System.currentTimeMillis());
                yield trainer.train(data(new ClusteringFactory(), -1, i -> new ClusterID(ClusterID.UNASSIGNED)));
            }
            case "AD_LIBSVM" -> {
                var config = new SVMParameters<Event>(new SVMAnomalyType(SVMAnomalyType.SVMMode.ONE_CLASS),
                    KernelType.valueOf(option("kernel", option("kernel_type", "RBF"))));
                config.setGamma(number("gamma", 1));
                config.setNu(number("nu", 0.1));
                if (parameters.containsKey("cost")) config.setCost(number("cost", 0));
                if (parameters.containsKey("coeff")) config.setCoeff(number("coeff", 0));
                if (parameters.containsKey("epsilon")) config.setEpsilon(number("epsilon", 0));
                if (parameters.containsKey("degree")) config.setDegree(integer("degree", 0));
                yield new LibSVMAnomalyTrainer(config).train(data(new AnomalyFactory(), -1, i -> new Event(Event.EventType.EXPECTED)));
            }
            default -> throw new IllegalArgumentException("Unsupported algorithm: " + algorithm);
        };
    }

    byte[] train() throws IOException {
        if (algorithm.contains("RCF")) return new ForestModels(this).train();
        return serialize(fit());
    }

    static byte[] serialize(Object object) throws IOException {
        var bytes = new ByteArrayOutputStream();
        try (var stream = new ObjectOutputStream(bytes)) {
            stream.writeObject(object);
        }
        return bytes.toByteArray();
    }

    static Object read(byte[] bytes) throws IOException, ClassNotFoundException {
        try (var in = new ObjectInputStream(new ByteArrayInputStream(bytes))) {
            in.setObjectInputFilter(ObjectInputFilter.Config.createFilter(
                "maxdepth=128;maxrefs=2000000;maxarray=16777216;org.tribuo.**;com.oracle.labs.mlrg.olcut.**;"
                + "org.opensearch.ml.engine.algorithms.clustering.SerializableSummary;libsvm.*;java.base/java.lang.*;"
                + "java.base/java.util.*;java.base/java.time.*;java.base/java.util.concurrent.*;java.base/java.util.concurrent.atomic.*;"
                + "java.base/java.util.regex.*;java.base/java.net.URI;!*"));
            return in.readObject();
        }
    }

    @SuppressWarnings("unchecked")
    Map<String, Object> predict(byte[] bytes) throws Exception {
        if (algorithm.contains("RCF")) return new ForestModels(this).predict(bytes);
        if (bytes == null && !algorithm.equals("KMEANS")) throw new ClassCastException("Algorithm does not support train and predict");
        Model<?> model = bytes == null ? fit() : (Model<?>) read(bytes);
        List<Object[]> rows = new ArrayList<>();
        String[] columns;
        switch (algorithm) {
            case "KMEANS" -> {
                var input = data(new ClusteringFactory(), -1, i -> new ClusterID(ClusterID.UNASSIGNED));
                ((Model<ClusterID>) model).predict(input).forEach(p -> rows.add(new Object[] { p.getOutput().getID() }));
                columns = new String[] { "ClusterID" };
            }
            case "LINEAR_REGRESSION" -> {
                var input = data(new RegressionFactory(), -1, i -> new Regressor("DIM-0", Double.NaN));
                var predictions = ((Model<Regressor>) model).predict(input);
                predictions.forEach(p -> rows.add(new Object[] { p.getOutput().getValues()[0] }));
                columns = new String[] { predictions.getFirst().getOutput().getNames()[0] };
            }
            case "LOGISTIC_REGRESSION" -> {
                var factory = new LabelFactory();
                var input = data(factory, -1, i -> factory.getUnknownOutput());
                ((Model<Label>) model).predict(input).forEach(p -> rows.add(new Object[] { p.getOutput().getLabel() }));
                columns = new String[] { "result" };
            }
            case "AD_LIBSVM" -> {
                var input = data(new AnomalyFactory(), -1, i -> new Event(Event.EventType.EXPECTED));
                ((Model<Event>) model).predict(input).forEach(p -> rows.add(new Object[] { p.getOutput().getScore(), p.getOutput().getType().name() }));
                columns = new String[] { "score", "anomaly_type" };
            }
            default -> throw new IllegalArgumentException("Unsupported algorithm: " + algorithm);
        }
        return TrainingFrame.output(columns, rows);
    }
}
