/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.knn.rest;

import org.apache.logging.log4j.LogManager;
import org.lucenerust.opensearch.NativeBridge;
import org.opensearch.ExceptionsHelper;
import org.opensearch.ResourceAlreadyExistsException;
import org.opensearch.action.admin.indices.create.CreateIndexRequest;
import org.opensearch.action.index.IndexRequest;
import org.opensearch.action.index.IndexResponse;
import org.opensearch.action.search.CreatePitAction;
import org.opensearch.action.search.CreatePitRequest;
import org.opensearch.action.search.DeletePitAction;
import org.opensearch.action.search.DeletePitRequest;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.action.support.WriteRequest;
import org.opensearch.cluster.service.ClusterService;
import org.opensearch.common.UUIDs;
import org.opensearch.common.unit.TimeValue;
import org.opensearch.core.action.ActionListener;
import org.opensearch.index.query.QueryBuilders;
import org.opensearch.search.builder.PointInTimeBuilder;
import org.opensearch.search.builder.SearchSourceBuilder;
import org.opensearch.search.sort.SortBuilders;
import org.opensearch.common.util.concurrent.ThreadContext;
import org.opensearch.transport.client.Client;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.Base64;
import java.util.List;
import java.util.Map;
import java.util.concurrent.Semaphore;

import static org.lucenerust.opensearch.knn.rest.KnnModelHandlers.MODEL_INDEX;

/** Reserve the ID before returning it, then publish a trained template or a terminal error. */
final class KnnTraining {
    private static final Semaphore SLOT = new Semaphore(1);
    private static volatile String activeTimestamp;
    private static final TimeValue KEEP_ALIVE = TimeValue.timeValueMinutes(2);
    private final Client client;
    private final ClusterService cluster;
    private final String id;
    private final TrainingSpec spec;
    private final String preference;

    KnnTraining(Client client, ClusterService cluster, String id, TrainingSpec spec, String preference) {
        this.client = client;
        this.cluster = cluster;
        this.id = id == null ? UUIDs.randomBase64UUID() : id;
        this.spec = spec;
        this.preference = preference;
    }

    void start(ActionListener<String> listener) {
        client.threadPool().generic().execute(() -> {
            if (!SLOT.tryAcquire()) {
                listener.onFailure(new IllegalStateException("A training job is already running on this node"));
                return;
            }
            try {
                system(() -> {
                    ensureIndex();
                    return null;
                });
                Map<String, Object> doc = spec.document(id, cluster.localNode().getEphemeralId());
                activeTimestamp = doc.get("timestamp").toString();
                var reserved = system(() -> client.index(request(doc).create(true)).actionGet());
                try {
                    listener.onResponse(id);
                } finally {
                    finish(doc, reserved);
                }
            } catch (Exception e) {
                listener.onFailure(e);
            } finally {
                activeTimestamp = null;
                SLOT.release();
            }
        });
    }

    /** The model index is k-NN's system index: it is read and written as the system, as {@code ModelDao} does. */
    @SuppressWarnings("try") // the stash restores the caller when closed
    private <T> T system(java.util.function.Supplier<T> call) {
        try (ThreadContext.StoredContext ignored = client.threadPool().getThreadContext().stashContext()) {
            return call.get();
        }
    }

    private void ensureIndex() {
        if (cluster.state().metadata().hasIndex(MODEL_INDEX)) {
            return;
        }
        try {
            Map<String, Object> properties = new java.util.HashMap<>();
            for (String key : List.of("model_id", "state", "engine", "space_type", "description", "error", "training_node_assignment",
                "model_definition", "model_version", "data_type", "mode", "compression_level")) {
                properties.put(key, Map.of("type", "keyword"));
            }
            properties.put("model_blob", Map.of("type", "binary"));
            properties.put("dimension", Map.of("type", "integer"));
            properties.put("timestamp", Map.of("type", "date"));
            var create = new CreateIndexRequest(MODEL_INDEX).mapping(Map.of("properties", properties))
                .settings(Map.of("index.number_of_shards", 1, "index.hidden", true));
            client.admin().indices().create(create).actionGet();
        } catch (Exception e) {
            if (!(ExceptionsHelper.unwrapCause(e) instanceof ResourceAlreadyExistsException)) {
                throw e;
            }
        }
    }

    private IndexRequest request(Map<String, Object> doc) {
        return new IndexRequest(MODEL_INDEX).id(id).source(doc).setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
    }

    private void finish(Map<String, Object> doc, IndexResponse reservation) {
        String training = spec.metadata(doc);
        try {
            publish(null, training);
            Rows rows = readRows();
            byte[] template = NativeBridge.trainKnn(rows.bytes(), rows.size());
            doc.put("model_blob", Base64.getEncoder().encodeToString(template));
            doc.put("state", "created");
            store(doc, reservation);
        } catch (Exception failure) {
            doc.remove("model_blob");
            doc.put("state", "failed");
            doc.put("error", String.valueOf(failure.getMessage()));
            try {
                store(doc, reservation);
            } catch (Exception write) {
                write.addSuppressed(failure);
                LogManager.getLogger(KnnTraining.class).error("Failed to persist model [{}]", id, write);
                return;
            }
        }
        // A lost acknowledgement must never cause a usable template to be
        // overwritten. Only this exact reservation can publish its final state.
        try {
            publish(training, spec.metadata(doc));
        } catch (Exception failure) {
            LogManager.getLogger(KnnTraining.class).error("Failed to publish model [{}]", id, failure);
        }
    }

    private void publish(String expected, String value) {
        var request = new ModelMetadataAction.Request(id, expected, value);
        system(() -> {
            try {
                return client.execute(ModelMetadataAction.TYPE, request).actionGet();
            } catch (Exception first) {
                return client.execute(ModelMetadataAction.TYPE, new ModelMetadataAction.Request(id, expected, value)).actionGet();
            }
        });
    }

    private IndexResponse store(Map<String, Object> doc, IndexResponse previous) {
        return system(() -> client.index(request(doc).setIfSeqNo(previous.getSeqNo()).setIfPrimaryTerm(previous.getPrimaryTerm()))
            .actionGet());
    }

    static String entry(ClusterService cluster, String id) {
        var index = cluster.state().metadata().index(MODEL_INDEX);
        Map<String, String> entries = index == null ? null : index.getCustomData(ModelMetadataAction.KEY);
        return entries == null ? null : entries.get(id);
    }

    static boolean matches(String entry, Map<String, Object> doc) {
        String[] parts = entry.split(",", 6);
        return parts.length >= 5 && parts[4].equals(doc.get("timestamp"));
    }

    // Stock records the ephemeral node ID. A restarted node cannot be running its old job.
    static Map<String, Object> status(ClusterService cluster, String id, Map<String, Object> doc) {
        String current = entry(cluster, id);
        if ("failed".equals(doc.get("state")) || current != null && matches(current, doc)
            && "created".equals(current.split(",", 5)[3])) {
            return doc;
        }
        Object owner = doc.get("training_node_assignment");
        if (owner == null || owner.toString().isBlank()) {
            return doc;
        }
        Map<String, Object> result = new java.util.HashMap<>(doc);
        result.remove("model_blob");
        for (var node : cluster.state().nodes()) {
            if (owner.equals(node.getEphemeralId()) && (!owner.equals(cluster.localNode().getEphemeralId())
                || java.util.Objects.equals(activeTimestamp, doc.get("timestamp")))) {
                result.put("state", "training");
                return result;
            }
        }
        result.put("state", "failed");
        result.put("error", "Training stopped before publishing the model");
        return result;
    }

    /**
     * Pages through the training vectors as the caller, in a point in time: its create, search and delete need only
     * read on the training index (a scroll's continue and clear need cluster permissions k-NN's roles do not grant),
     * and document-level and field-level rules apply to what is read.
     */
    private Rows readRows() {
        int dimension = spec.config().dimension();
        Rows out = new Rows();
        out.writeBytes(spec.header().getBytes(StandardCharsets.US_ASCII));
        int page = Math.min(Math.min(spec.page(), spec.limit()), Math.max(1, 1048576 / dimension));
        var create = new CreatePitRequest(KEEP_ALIVE, false, spec.index());
        if (preference != null) {
            create.setPreference(preference);
        }
        String pit = client.execute(CreatePitAction.INSTANCE, create).actionGet().getId();
        int count = 0;
        Object[] after = null;
        try {
            while (true) {
                var source = new SearchSourceBuilder().size(page).sort(SortBuilders.shardDocSort())
                    .query(QueryBuilders.existsQuery(spec.field())).fetchSource(new String[] { spec.field() }, null)
                    .pointInTimeBuilder(new PointInTimeBuilder(pit).setKeepAlive(KEEP_ALIVE));
                if (after != null) {
                    source.searchAfter(after);
                }
                // Named like a REST search in a point in time names them, for the security plugin to check.
                var request = new SearchRequest(spec.index()).source(source).allowPartialSearchResults(false);
                var response = client.search(request).actionGet();
                if (response.isTimedOut() || response.getFailedShards() > 0) {
                    throw new IllegalStateException("Incomplete training search");
                }
                var hits = response.getHits().getHits();
                for (var hit : hits) {
                    Object field = hit.getSourceAsMap();
                    for (String part : spec.field().split("\\.")) {
                        field = field instanceof Map<?, ?> map ? map.get(part) : null;
                    }
                    out.append(field, dimension);
                    if (++count == spec.limit()) {
                        return out;
                    }
                }
                if (hits.length < page) {
                    return out;
                }
                after = hits[hits.length - 1].getSortValues();
            }
        } finally {
            try {
                client.execute(DeletePitAction.INSTANCE, new DeletePitRequest(pit)).actionGet();
            } catch (Exception e) {
                // Keep-alive reaps it otherwise.
                LogManager.getLogger(KnnTraining.class).debug("Failed to release the training point in time of model [{}]", id, e);
            }
        }
    }

    static final class Rows extends ByteArrayOutputStream {
        byte[] bytes() {
            return buf;
        }

        void append(Object value, int dimension) {
            if (!(value instanceof List<?> row) || row.size() != dimension) {
                throw new IllegalArgumentException("Expected a vector of dimension " + dimension + " in _source");
            }
            if (count + dimension * 4 > Math.min(256L << 20, Runtime.getRuntime().maxMemory() / 8)) {
                throw new IllegalArgumentException("Training sample too large. Reduce max_training_vector_count");
            }
            for (Object item : row) {
                if (!(item instanceof Number n) || !Float.isFinite(n.floatValue())) {
                    throw new IllegalArgumentException("Expected finite training coordinates");
                }
                int bits = Float.floatToIntBits(n.floatValue());
                write(bits);
                write(bits >>> 8);
                write(bits >>> 16);
                write(bits >>> 24);
            }
        }
    }
}
