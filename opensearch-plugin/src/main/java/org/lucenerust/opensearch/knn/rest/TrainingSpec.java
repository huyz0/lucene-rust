/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.knn.rest;

import org.lucenerust.opensearch.knn.KnnFieldConfig;
import org.lucenerust.opensearch.knn.KnnModels;
import org.opensearch.Version;
import org.opensearch.cluster.metadata.IndexMetadata;
import org.opensearch.common.xcontent.json.JsonXContent;
import org.opensearch.core.xcontent.XContentBuilder;

import java.io.IOException;
import java.time.Instant;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.Map;

/** The mapping and binary template share a single validated set of Faiss parameters. */
record TrainingSpec(String index, String field, int limit, int page, String description, KnnFieldConfig config,
                    int probes, int efSearch) {
    static TrainingSpec parse(Map<String, Object> body, IndexMetadata training) {
        if (body.containsKey("mode") || body.containsKey("compression_level")) {
            throw new IllegalArgumentException("For faiss training, specify an explicit ivf or hnsw method and encoder");
        }
        if (!"float".equalsIgnoreCase(String.valueOf(body.getOrDefault("data_type", "float")))
            || !"faiss".equalsIgnoreCase(String.valueOf(body.getOrDefault("engine", "faiss")))) {
            throw new IllegalArgumentException("Training requires float vectors and the faiss engine");
        }
        if (body.containsKey("spaceType") && body.containsKey("space_type")) {
            throw new IllegalArgumentException("Specify space_type only once");
        }
        Map<String, Object> method = object(body.get("method"));
        if (!"faiss".equalsIgnoreCase(String.valueOf(method.getOrDefault("engine", "faiss")))) {
            throw new IllegalArgumentException("Training requires the faiss engine");
        }
        String name = String.valueOf(method.get("name"));
        for (String key : method.keySet()) {
            if (!java.util.Set.of("name", "engine", "parameters", "space_type").contains(key)) {
                throw new IllegalArgumentException("Unknown method parameter " + key);
            }
        }
        Object topSpace = body.getOrDefault("space_type", body.get("spaceType"));
        String space = String.valueOf(method.getOrDefault("space_type", topSpace == null ? "l2" : topSpace));
        if (topSpace != null && !space.equals(topSpace)) {
            throw new IllegalArgumentException("Conflicting space_type values");
        }
        int dim = number(body.get("dimension"), "dimension", KnnFieldConfig.MAX_DIMENSION);
        String field = String.valueOf(body.get("training_field"));
        validateField(training, field, dim);
        Map<String, Object> params = new LinkedHashMap<>(object(method.getOrDefault("parameters", Map.of())));
        int probes = name.equals("ivf") && params.containsKey("nprobes") ? number(params.remove("nprobes"), "nprobes", 20000) : 1;
        int ef = name.equals("hnsw") && params.containsKey("ef_search") ? number(params.remove("ef_search"), "ef_search", 65536) : 100;
        KnnFieldConfig config = KnnModels.config(dim, space, name, params);
        if (!config.ivf() && config.product() == null) {
            throw new IllegalArgumentException("Method does not require training.");
        }
        // Stock 3.9 also checks the outer method m in its PQ training validator.
        if (!config.ivf() && params.containsKey("m") && dim % config.m() != 0) {
            throw new IllegalArgumentException("Training request ENCODER_PARAMETER_PQ_M is not divisible by vector dimensions");
        }
        String description = String.valueOf(body.getOrDefault("description", ""));
        if (description.contains(",") || description.length() > 1000) {
            throw new IllegalArgumentException("Model descriptions accept up to 1000 characters and cannot contain commas");
        }
        int limit = number(body.getOrDefault("max_training_vector_count", Integer.MAX_VALUE), "max_training_vector_count", Integer.MAX_VALUE);
        int page = number(body.getOrDefault("search_size", 10000), "search_size", 10000);
        return new TrainingSpec(training.getIndex().getName(), field, limit, page, description, config, probes, ef);
    }

    private static void validateField(IndexMetadata index, String field, int dimension) {
        Map<String, Object> node = index.mapping() == null ? Map.of() : index.mapping().sourceAsMap();
        for (String name : field.split("\\.")) {
            node = object(object(node.get("properties")).get(name));
        }
        if (!"knn_vector".equals(node.get("type")) || !String.valueOf(dimension).equals(String.valueOf(node.get("dimension")))
            || !"float".equalsIgnoreCase(String.valueOf(node.getOrDefault("data_type", "float")))) {
            throw new IllegalArgumentException("Training field [" + field + "] must be a float knn_vector of dimension " + dimension);
        }
    }

    @SuppressWarnings("unchecked")
    private static Map<String, Object> object(Object value) {
        if (value instanceof Map<?, ?> map) {
            return (Map<String, Object>) map;
        }
        throw new IllegalArgumentException("Missing or invalid training field or method");
    }

    private static int number(Object value, String name, int max) {
        if (value instanceof Number n && n.doubleValue() == n.intValue() && n.intValue() > 0 && n.intValue() <= max) {
            return n.intValue();
        }
        throw new IllegalArgumentException("Invalid [" + name + "], expected an integer between 1 and " + max);
    }

    String header() {
        var pq = config.product();
        String encoder = pq == null ? "Flat" : "PQ" + pq.groups() + "x" + pq.bits();
        String factory = config.ivf() ? "IVF" + config.clusterSize() : "HNSW" + config.m();
        String params = config.ivf() ? "nprobe=" + probes : "efSearch=" + efSearch + ",efConstruction=" + config.efConstruction();
        return factory + "," + encoder + "\n" + params + "\n" + config.spaceType().value() + "\n" + config.dimension() + "\n";
    }

    private Map<String, Object> definition() {
        Map<String, Object> params = new LinkedHashMap<>();
        if (config.ivf()) {
            params.put("nprobes", probes);
            params.put("nlist", config.clusterSize());
        } else {
            params.put("m", config.m());
            params.put("ef_construction", config.efConstruction());
            params.put("ef_search", efSearch);
        }
        var pq = config.product();
        if (pq != null) {
            params.put("encoder", Map.of("name", "pq", "parameters", Map.of("m", pq.groups(), "code_size", pq.bits())));
        }
        return Map.of("name", config.ivf() ? "ivf" : "hnsw", "parameters", params);
    }

    /** {@code AbstractFaissPQEncoder.calculateCompressionLevel}: float bits over code bits, rounded down to a level. */
    static String compressionLevel(int dimension, KnnFieldConfig.ProductEncoder pq) {
        if (pq == null) {
            return "1x";
        }
        float ratio = (float) dimension * 32 / ((float) pq.groups() * pq.bits());
        for (int level : new int[] { 2, 4, 8, 16, 32, 64 }) {
            if (ratio < level) {
                return (level / 2) + "x";
            }
        }
        return "64x";
    }

    Map<String, Object> document(String id, String node) throws IOException {
        Map<String, Object> doc = new HashMap<>();
        doc.put("model_id", id);
        doc.put("engine", "faiss");
        doc.put("space_type", config.spaceType().value());
        doc.put("dimension", config.dimension());
        doc.put("state", "training");
        doc.put("timestamp", Instant.now().toString());
        doc.put("description", description);
        doc.put("error", "");
        doc.put("training_node_assignment", node);
        doc.put("data_type", "FLOAT");
        doc.put("model_version", Version.CURRENT.toString());
        doc.put("compression_level", compressionLevel(config.dimension(), config.product()));
        try (XContentBuilder builder = JsonXContent.contentBuilder()) {
            doc.put("model_definition", builder.map(definition()).toString());
        }
        return doc;
    }

    private static String component(Map<String, Object> method) {
        StringBuilder text = new StringBuilder("{name=").append(method.get("name")).append(";parameters=[");
        object(method.get("parameters")).forEach((k, v) ->
            text.append(k).append('=').append(v instanceof Map ? component(object(v)) : v).append(';'));
        return text.append("]}").toString();
    }

    String metadata(Map<String, Object> doc) {
        return String.join(",", "faiss", config.spaceType().value(), Integer.toString(config.dimension()), doc.get("state").toString(),
            doc.get("timestamp").toString(), description, "", doc.get("training_node_assignment").toString(),
            component(definition()), "float", "", "", Version.CURRENT.toString());
    }
}
