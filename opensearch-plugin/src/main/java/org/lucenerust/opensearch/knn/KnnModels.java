/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.knn;

import org.lucenerust.opensearch.knn.rest.KnnModelHandlers;
import org.lucenerust.opensearch.knn.rest.ModelMetadataAction;
import org.opensearch.action.get.GetRequest;
import org.opensearch.action.get.GetResponse;
import org.opensearch.common.util.concurrent.ThreadContext;
import org.opensearch.cluster.service.ClusterService;
import org.opensearch.index.mapper.MapperParsingException;
import org.opensearch.transport.client.Client;

import java.util.HashMap;
import java.util.Map;
import java.util.regex.Pattern;

/** Resolve the mapping from cluster metadata. Fetch the binary only on the first write. */
public final class KnnModels {
    private volatile Map<String, String> catalogue = Map.of();
    private volatile Client client;

    public void initialize(Client client, ClusterService cluster) {
        this.client = client;
        cluster.addHighPriorityApplier(event -> load(event.state()));
        // OpenSearch creates plugin components before installing the initial state.
        var initial = cluster.state();
        if (initial != null) {
            load(initial);
        }
    }

    // Mappers can be built during recovery, before ClusterService.state() exposes
    // the incoming cluster state. Capture only the small stock metadata catalogue.
    private void load(org.opensearch.cluster.ClusterState state) {
        var index = state.metadata().index(KnnModelHandlers.MODEL_INDEX);
        Map<String, String> entries = index == null ? null : index.getCustomData(ModelMetadataAction.KEY);
        catalogue = entries == null ? Map.of() : entries;
    }

    record Binding(String id, String timestamp, KnnFieldConfig config, int probes, int efSearch) {}

    Binding resolve(String id) {
        return parse(id, catalogue.get(id));
    }

    static Binding parse(String id, String metadata) {
        String[] parts = metadata == null ? new String[0] : metadata.split(",", -1);
        if (parts.length < 9 || !"created".equals(parts[3])) {
            throw new MapperParsingException("Model ID '" + id + "' is not created.");
        }
        if (!"faiss".equals(parts[0]) || (parts.length > 9 && !"float".equalsIgnoreCase(parts[9]))) {
            throw new MapperParsingException("Expected a float Faiss model");
        }
        String definition = parts[8];
        boolean ivf = definition.startsWith("{name=ivf;");
        if (!ivf && !definition.startsWith("{name=hnsw;")) {
            throw new MapperParsingException("Unsupported Faiss model method");
        }
        String outer = definition.replaceAll("encoder=\\{[^}]*};?", "");
        Map<String, Object> params = new HashMap<>();
        if (ivf) {
            params.put("nlist", number(outer, "nlist", KnnFieldConfig.DEFAULT_NLIST));
        } else {
            params.put("m", number(outer, "m", KnnFieldConfig.DEFAULT_M));
            params.put("ef_construction", number(outer, "ef_construction", KnnFieldConfig.DEFAULT_EF_CONSTRUCTION));
        }
        int pq = definition.indexOf("encoder={name=pq;");
        if (pq >= 0) {
            String encoder = definition.substring(pq, definition.indexOf('}', pq));
            params.put("encoder", Map.of("name", "pq", "parameters", Map.of(
                "m", number(encoder, "m", 1), "code_size", number(encoder, "code_size", 8))));
        } else if (!ivf || definition.contains("encoder=") && !definition.contains("encoder={name=flat;")) {
            throw new MapperParsingException("Unsupported Faiss model encoder");
        }
        return new Binding(id, parts[4], config(Integer.parseInt(parts[2]), parts[1], ivf ? "ivf" : "hnsw", params),
            ivf ? number(outer, "nprobes", 1) : 0, ivf ? 0 : number(outer, "ef_search", 100));
    }

    private static int number(String context, String name, int fallback) {
        var matcher = Pattern.compile("(?:\\[|;)" + name + "=(\\d+);").matcher(context);
        return matcher.find() ? Integer.parseInt(matcher.group(1)) : fallback;
    }

    public static KnnFieldConfig config(int dimension, String space, String method, Map<String, Object> params) {
        return KnnFieldConfig.resolve("model", dimension, "float", space, "faiss",
            Map.of("name", method, "parameters", params), null, null, null);
    }

    @SuppressWarnings("try") // the stash restores the caller when closed
    String template(Binding binding) {
        GetResponse response;
        // k-NN's system index: read as the system, whoever is indexing (ModelDao.get).
        try (ThreadContext.StoredContext ignored = client.threadPool().getThreadContext().stashContext()) {
            response = client.get(new GetRequest(KnnModelHandlers.MODEL_INDEX, binding.id())).actionGet("30s");
        }
        Map<String, Object> doc = response.getSourceAsMap();
        if (doc == null || !"created".equals(doc.get("state")) || !binding.timestamp().equals(doc.get("timestamp"))
            || !(doc.get("model_blob") instanceof String blob) || blob.isBlank()) {
            throw new IllegalStateException("Faiss model [" + binding.id() + "] is unavailable or changed");
        }
        return blob;
    }
}
