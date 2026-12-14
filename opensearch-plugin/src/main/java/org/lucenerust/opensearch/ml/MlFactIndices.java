/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

import org.opensearch.ResourceAlreadyExistsException;
import org.opensearch.action.admin.indices.create.CreateIndexRequest;
import org.opensearch.action.admin.indices.create.CreateIndexResponse;
import org.opensearch.action.ingest.PutPipelineRequest;
import org.opensearch.action.support.clustermanager.AcknowledgedResponse;
import org.opensearch.core.common.bytes.BytesArray;
import org.opensearch.common.settings.Settings;
import org.opensearch.common.xcontent.XContentType;
import org.opensearch.core.action.ActionListener;

/** The vector field and the default ingest pipeline belong to the shared prefix. */
final class MlFactIndices {
    private MlFactIndices() {}

    static void strategies(Map<String, Object> config) {
        if (!(config.get("strategies") instanceof List<?> entries)) return;
        List<Object> result = new ArrayList<>();
        for (Object value : entries) {
            if (!(value instanceof Map<?, ?> item) || !(item.get("namespace") instanceof List<?> ns) || ns.isEmpty()) {
                throw new IllegalArgumentException("Strategy namespace is required. Please provide a non-empty namespace array.");
            }
            String type = String.valueOf(item.get("type")).toUpperCase(Locale.ROOT);
            Map<String, Object> strategy = new LinkedHashMap<>();
            strategy.put("type", type);
            strategy.put("id", item.get("id") instanceof String id && !id.isBlank() ? id
                : type.toLowerCase(Locale.ROOT) + "_" + java.util.UUID.randomUUID().toString().substring(0, 8));
            strategy.put("namespace", ns);
            strategy.put("enabled", !Boolean.FALSE.equals(item.get("enabled")));
            if (item.get("configuration") instanceof Map<?, ?> options && !options.isEmpty()) strategy.put("configuration", options);
            result.add(strategy);
        }
        config.put("strategies", result);
    }

    static void merge(Map<String, Object> existing, Map<String, Object> given, Map<String, Object> changes) {
        List<?> strategies = existing.get("strategies") instanceof List<?> s ? s : List.of();
        for (String name : List.of("embedding_model_id", "embedding_model_type", "embedding_dimension")) {
            if (given.get(name) == null) continue;
            if (!strategies.isEmpty() && !given.get(name).equals(existing.get(name))) {
                throw new IllegalArgumentException("Cannot change embedding configuration once strategies are configured. "
                    + "The long-term memory index already exists with specific embedding mappings. Current: {embedding_model_id="
                    + existing.get("embedding_model_id") + ", embedding_model_type=" + existing.get("embedding_model_type")
                    + ", dimension=" + existing.get("embedding_dimension") + "}. Create a new memory container if you need different embedding configuration.");
            }
            changes.put(name, given.get(name));
        }
        if ("SPARSE_ENCODING".equals(changes.get("embedding_model_type"))) changes.put("embedding_dimension", null);
        if (!(given.get("strategies") instanceof List<?> updates) || updates.isEmpty()) return;
        Map<String, Map<String, Object>> merged = new LinkedHashMap<>();
        for (Object entry : strategies) {
            Map<?, ?> stored = (Map<?, ?>) entry;
            Map<String, Object> strategy = new LinkedHashMap<>();
            stored.forEach((k, v) -> strategy.put(k.toString(), v));
            merged.put((String) stored.get("id"), strategy);
        }
        for (Object entry : updates) {
            if (!(entry instanceof Map<?, ?> item)) throw new IllegalArgumentException("Strategy cannot be null");
            if (item.get("type") instanceof String type && !List.of("SEMANTIC", "USER_PREFERENCE", "SUMMARY").contains(type.toUpperCase(Locale.ROOT))) {
                throw new IllegalArgumentException("Invalid memory type: " + type + ". Must be SEMANTIC, USER_PREFERENCE, or SUMMARY");
            }
            String id = item.get("id") instanceof String s && !s.isBlank() ? s : null;
            if (id != null && !merged.containsKey(id)) {
                throw new org.opensearch.OpenSearchStatusException("Strategy with id " + id + " not found", org.opensearch.core.rest.RestStatus.NOT_FOUND);
            }
            Map<String, Object> strategy = id == null ? new LinkedHashMap<>() : merged.get(id);
            if (id != null && item.get("type") != null && !item.get("type").toString().equalsIgnoreCase((String) strategy.get("type"))) {
                throw new IllegalArgumentException("Cannot change strategy type from " + strategy.get("type") + " to " + item.get("type") + " for strategy " + id);
            }
            item.forEach((k, v) -> {
                if (v != null) strategy.put(k.toString(), v);
            });
            if (id == null) merged.put(java.util.UUID.randomUUID().toString(), strategy);
        }
        changes.put("strategies", new ArrayList<>(merged.values()));
        strategies(changes);
    }

    static void ensure(MlCommons ml, Map<String, Object> config, ActionListener<Void> listener) {
        if (!(config.get("strategies") instanceof List<?> entries) || entries.isEmpty()) {
            listener.onResponse(null);
            return;
        }
        String index = MlMemoryContainers.index(config, "long-term");
        boolean dense = "TEXT_EMBEDDING".equals(config.get("embedding_model_type"));
        // Competing first creates must never redirect the winning index to another model.
        String binding = config.get("embedding_model_type") + ":" + config.get("embedding_model_id");
        String pipeline = index + "-embedding-" + java.util.UUID.nameUUIDFromBytes(binding.getBytes(StandardCharsets.UTF_8));
        ActionListener<Void> history = ActionListener.wrap(v -> {
            if (Boolean.TRUE.equals(config.get("disable_history"))) listener.onResponse(null);
            else ml.containers().ensure(MlMemoryContainers.index(config, "history"), "am_long_term_history.json", "0-all", listener);
        }, listener::onFailure);
        if (ml.clusterState().metadata().hasIndex(index)) {
            var metadata = ml.clusterState().metadata().index(index);
            var mapping = metadata.mapping().sourceAsMap();
            if (!(mapping.get("properties") instanceof Map<?, ?> fields)
                || !(fields.get("memory_embedding") instanceof Map<?, ?> vector)
                || !(dense ? "knn_vector" : "rank_features").equals(vector.get("type"))
                || dense && !config.get("embedding_dimension").equals(vector.get("dimension"))) {
                throw new IllegalArgumentException("Embedding configuration is incompatible with the shared memory index");
            }
            var pipelines = (org.opensearch.ingest.IngestMetadata) ml.clusterState().metadata().custom(org.opensearch.ingest.IngestMetadata.TYPE);
            var stored = pipelines == null ? null : pipelines.getPipelines().get(metadata.getSettings().get("index.default_pipeline"));
            if (stored == null || !matches(stored.getConfigAsMap(), config.get("embedding_model_id"))) {
                throw new IllegalArgumentException("Embedding model is incompatible with the shared memory pipeline");
            }
            history.onResponse(null);
            return;
        }
        String processor = dense ? "text_embedding" : "sparse_encoding";
        var definition = Map.of("description", "Agentic Memory Text embedding pipeline", "processors", List.of(
            Map.of(processor, Map.of("model_id", config.get("embedding_model_id"), "field_map", Map.of("memory", "memory_embedding")))));
        var request = new PutPipelineRequest(pipeline, new BytesArray(MlCommons.json(definition)), XContentType.JSON);
        MlIndices.system(ml.client(), l -> ml.client().admin().cluster().putPipeline(request, l), ActionListener.<AcknowledgedResponse>wrap(r -> {
            if (!r.isAcknowledged()) throw new IllegalStateException("Memory pipeline was not acknowledged");
            create(ml, config, dense, index, pipeline, history);
        }, listener::onFailure));
    }

    private static boolean matches(Map<String, Object> pipeline, Object model) {
        if (pipeline.get("processors") instanceof List<?> list) {
            for (Object p : list) {
                if (p instanceof Map<?, ?> item) {
                    for (Object v : item.values()) {
                        if (v instanceof Map<?, ?> cfg && model.equals(cfg.get("model_id"))) return true;
                    }
                }
            }
        }
        return false;
    }

    @SuppressWarnings({"unchecked", "deprecation"})
    private static void create(MlCommons ml, Map<String, Object> config, boolean dense, String index, String pipeline, ActionListener<Void> then) {
        var mapping = MlCommons.parse(MlMemoryContainers.resource("am_long_term.json").getBytes(StandardCharsets.UTF_8));
        var fields = (Map<String, Object>) mapping.get("properties");
        var settings = Settings.builder().put("index.auto_expand_replicas", "0-all").put("index.default_pipeline", pipeline);
        if (dense) {
            settings.put("index.knn", true).put("index.knn.algo_param.ef_search", 100);
            fields.put("memory_embedding", Map.of("type", "knn_vector", "dimension", config.get("embedding_dimension"),
                "method", Map.of("name", "hnsw", "space_type", "cosinesimil", "engine", "lucene",
                    "parameters", Map.of("m", 16, "ef_construction", 100))));
        } else {
            fields.put("memory_embedding", Map.of("type", "rank_features"));
        }
        var request = new CreateIndexRequest(index).mapping(MlCommons.json(mapping), XContentType.JSON).settings(settings.build());
        MlIndices.system(ml.client(), l -> ml.client().admin().indices().create(request, l), ActionListener.<CreateIndexResponse>wrap(
            r -> then.onResponse(null), e -> {
                if (e instanceof ResourceAlreadyExistsException) {
                    // The losing create must validate the winner and complete its own listener on either outcome.
                    try {
                        ensure(ml, config, then);
                    } catch (RuntimeException incompatible) {
                        then.onFailure(incompatible);
                    }
                } else then.onFailure(e);
            }));
    }
}
