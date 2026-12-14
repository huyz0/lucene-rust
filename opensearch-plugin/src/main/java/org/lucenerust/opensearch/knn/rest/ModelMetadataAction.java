/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.knn.rest;

import org.opensearch.action.ActionRequestValidationException;
import org.opensearch.action.ActionType;
import org.opensearch.action.support.ActionFilters;
import org.opensearch.action.support.clustermanager.AcknowledgedRequest;
import org.opensearch.action.support.clustermanager.AcknowledgedResponse;
import org.opensearch.action.support.clustermanager.TransportClusterManagerNodeAction;
import org.opensearch.cluster.ClusterState;
import org.opensearch.cluster.ClusterStateUpdateTask;
import org.opensearch.cluster.block.ClusterBlockException;
import org.opensearch.cluster.metadata.IndexMetadata;
import org.opensearch.cluster.metadata.IndexNameExpressionResolver;
import org.opensearch.cluster.metadata.Metadata;
import org.opensearch.cluster.service.ClusterService;
import org.opensearch.common.inject.Inject;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.common.io.stream.StreamInput;
import org.opensearch.core.common.io.stream.StreamOutput;
import org.opensearch.threadpool.ThreadPool;
import org.opensearch.transport.TransportService;

import java.io.IOException;
import java.util.HashMap;
import java.util.Map;

/** Publish the stock model catalogue on the model index. Only the document holds the binary. */
public final class ModelMetadataAction extends TransportClusterManagerNodeAction<ModelMetadataAction.Request, AcknowledgedResponse> {
    public static final ActionType<AcknowledgedResponse> TYPE = new ActionType<>(
        "cluster:admin/accelerated/knn/model_metadata", AcknowledgedResponse::new);
    public static final String KEY = "knn-models";

    public static final class Request extends AcknowledgedRequest<Request> {
        final String id;
        final String expected;
        final String value;

        Request(String id, String expected, String value) {
            this.id = id;
            this.expected = expected;
            this.value = value;
        }

        boolean shouldApply(String actual) {
            if (value != null && value.equals(actual)) {
                return false;
            }
            if (!java.util.Objects.equals(expected, actual)) {
                throw new org.opensearch.OpenSearchStatusException("Model [{}] changed, retry the request",
                    org.opensearch.core.rest.RestStatus.CONFLICT, id);
            }
            return true;
        }

        Request(StreamInput in) throws IOException {
            super(in);
            id = in.readString();
            expected = in.readOptionalString();
            value = in.readOptionalString();
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            super.writeTo(out);
            out.writeString(id);
            out.writeOptionalString(expected);
            out.writeOptionalString(value);
        }

        @Override
        public ActionRequestValidationException validate() {
            return null;
        }
    }

    @Inject
    public ModelMetadataAction(TransportService transport, ClusterService cluster, ThreadPool pool,
                               ActionFilters filters, IndexNameExpressionResolver resolver) {
        super(TYPE.name(), transport, cluster, pool, filters, Request::new, resolver);
    }

    @Override
    protected String executor() {
        return ThreadPool.Names.SAME;
    }

    @Override
    protected AcknowledgedResponse read(StreamInput in) throws IOException {
        return new AcknowledgedResponse(in);
    }

    @Override
    protected ClusterBlockException checkBlock(Request request, ClusterState state) {
        return state.blocks().indexBlockedException(org.opensearch.cluster.block.ClusterBlockLevel.METADATA_WRITE,
            KnnModelHandlers.MODEL_INDEX);
    }

    @Override
    protected void clusterManagerOperation(Request request, ClusterState state, ActionListener<AcknowledgedResponse> listener) {
        clusterService.submitStateUpdateTask(TYPE.name(), new ClusterStateUpdateTask() {
            @Override
            public ClusterState execute(ClusterState current) {
                IndexMetadata index = current.metadata().index(KnnModelHandlers.MODEL_INDEX);
                Map<String, String> existing = index.getCustomData(KEY);
                Map<String, String> models = existing == null ? new HashMap<>() : new HashMap<>(existing);
                String actual = models.get(request.id);
                if (!request.shouldApply(actual)) {
                    return current;
                }
                if (request.value == null) {
                    for (IndexMetadata target : current.metadata()) {
                        if (target.mapping() != null && references(target.mapping().sourceAsMap(), request.id)) {
                            throw new IllegalArgumentException("Cannot delete model [" + request.id + "] in use by index ["
                                + target.getIndex().getName() + "]");
                        }
                    }
                    if (models.remove(request.id) == null) {
                        return current;
                    }
                } else {
                    models.put(request.id, request.value);
                }
                return ClusterState.builder(current).metadata(Metadata.builder(current.metadata())
                    .put(IndexMetadata.builder(index).putCustom(KEY, models))).build();
            }

            @Override
            public void onFailure(String source, Exception failure) {
                listener.onFailure(failure);
            }

            @Override
            public void clusterStateProcessed(String source, ClusterState oldState, ClusterState newState) {
                listener.onResponse(new AcknowledgedResponse(true));
            }
        });
    }

    static boolean references(Object object, String id) {
        if (object instanceof Map<?, ?> map) {
            if ("knn_vector".equals(map.get("type")) && id.equals(map.get("model_id"))) {
                return true;
            }
            return map.values().stream().anyMatch(value -> references(value, id));
        }
        return false;
    }
}
