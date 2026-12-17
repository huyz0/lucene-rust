/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.knn.rest;

import org.opensearch.OpenSearchStatusException;
import org.opensearch.ResourceNotFoundException;
import org.opensearch.action.ActionRequest;
import org.opensearch.action.ActionRequestValidationException;
import org.opensearch.action.ActionType;
import org.opensearch.action.delete.DeleteRequest;
import org.opensearch.action.delete.DeleteResponse;
import org.opensearch.action.get.GetRequest;
import org.opensearch.action.get.GetResponse;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.action.search.SearchResponse;
import org.opensearch.action.support.ActionFilters;
import org.opensearch.action.support.ContextPreservingActionListener;
import org.opensearch.action.support.HandledTransportAction;
import org.opensearch.action.support.WriteRequest;
import org.opensearch.cluster.service.ClusterService;
import org.opensearch.common.inject.Inject;
import org.opensearch.common.util.concurrent.ThreadContext;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.action.ActionResponse;
import org.opensearch.core.common.io.stream.StreamInput;
import org.opensearch.core.common.io.stream.StreamOutput;
import org.opensearch.core.rest.RestStatus;
import org.opensearch.indices.SystemIndexDescriptor;
import org.opensearch.plugins.ActionPlugin.ActionHandler;
import org.opensearch.tasks.Task;
import org.opensearch.transport.TransportService;
import org.opensearch.transport.client.Client;

import java.io.IOException;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;
import java.util.function.Supplier;

import static org.lucenerust.opensearch.knn.rest.KnnModelHandlers.MODEL_INDEX;

/**
 * k-NN's model transport actions under their stock names ({@code GetModelAction}, {@code DeleteModelAction},
 * {@code SearchModelAction}, {@code TrainingJobRouterAction}), so the security plugin checks the same cluster
 * permissions. As {@code ModelDao} does, the model index is read and written as the system, never as the caller;
 * training reads its training index as the caller.
 */
public final class KnnModelActions {
    public static final ActionType<ModelResponse> GET = new ActionType<>("cluster:admin/knn_get_model_action", ModelResponse::new);
    public static final ActionType<ModelResponse> DELETE = new ActionType<>("cluster:admin/knn_delete_model_action", ModelResponse::new);
    public static final ActionType<SearchResponse> SEARCH = new ActionType<>("cluster:admin/knn_search_model_action", SearchResponse::new);
    public static final ActionType<ModelResponse> TRAIN = new ActionType<>(
        "cluster:admin/knn_training_job_router_action", ModelResponse::new);

    private KnnModelActions() {}

    static void register(List<ActionHandler<? extends ActionRequest, ? extends ActionResponse>> actions) {
        actions.add(new ActionHandler<>(GET, Get.class));
        actions.add(new ActionHandler<>(DELETE, Delete.class));
        actions.add(new ActionHandler<>(SEARCH, Search.class));
        actions.add(new ActionHandler<>(TRAIN, Train.class));
    }

    /** {@code others} and, unless the stock k-NN plugin registers it, the model index: k-NN's system index. */
    public static Collection<SystemIndexDescriptor> withModelIndex(Collection<SystemIndexDescriptor> others, boolean stockKnn) {
        List<SystemIndexDescriptor> all = new ArrayList<>(others);
        if (stockKnn == false) {
            all.add(new SystemIndexDescriptor(MODEL_INDEX, "Index for storing models used for k-NN indices"));
        }
        return all;
    }

    /** Runs {@code call} with the caller's identity stashed and answers {@code listener} back in the caller's context. */
    static <T> void system(Client client, Consumer<ActionListener<T>> call, ActionListener<T> listener) {
        system(client.threadPool().getThreadContext(), call, listener);
    }

    @SuppressWarnings("try") // the stash restores the caller when closed
    static <T> void system(ThreadContext context, Consumer<ActionListener<T>> call, ActionListener<T> listener) {
        Supplier<ThreadContext.StoredContext> caller = context.newRestorableContext(false);
        try (ThreadContext.StoredContext ignored = context.stashContext()) {
            call.accept(new ContextPreservingActionListener<>(caller, listener));
        }
    }

    /** A model ID; for training also the request body and the search preference. */
    public static final class ModelRequest extends ActionRequest {
        final String id;
        final Map<String, Object> body;
        final String preference;

        ModelRequest(String id, Map<String, Object> body, String preference) {
            this.id = id;
            this.body = body;
            this.preference = preference;
        }

        ModelRequest(StreamInput in) throws IOException {
            super(in);
            id = in.readOptionalString();
            body = in.readBoolean() ? in.readMap() : null;
            preference = in.readOptionalString();
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            super.writeTo(out);
            out.writeOptionalString(id);
            out.writeBoolean(body != null);
            if (body != null) {
                out.writeMap(body);
            }
            out.writeOptionalString(preference);
        }

        @Override
        public ActionRequestValidationException validate() {
            return null;
        }
    }

    /** The model ID and, for a get, its document. */
    public static final class ModelResponse extends ActionResponse {
        final String id;
        final Map<String, Object> source;

        ModelResponse(String id, Map<String, Object> source) {
            this.id = id;
            this.source = source;
        }

        ModelResponse(StreamInput in) throws IOException {
            super(in);
            id = in.readString();
            source = in.readBoolean() ? in.readMap() : null;
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            out.writeString(id);
            out.writeBoolean(source != null);
            if (source != null) {
                out.writeMap(source);
            }
        }
    }

    /** {@code GetModelTransportAction}: the local copy of the model document, an empty source as missing. */
    public static final class Get extends HandledTransportAction<ModelRequest, ModelResponse> {
        private final Client client;

        @Inject
        public Get(TransportService transport, ActionFilters filters, Client client) {
            super(GET.name(), transport, filters, ModelRequest::new);
            this.client = client;
        }

        @Override
        protected void doExecute(Task task, ModelRequest request, ActionListener<ModelResponse> listener) {
            system(client, l -> client.get(new GetRequest(MODEL_INDEX, request.id).preference("_local"), l),
                ActionListener.wrap((GetResponse r) -> {
                    if (r.isSourceEmpty()) {
                        throw new ResourceNotFoundException(request.id);
                    }
                    listener.onResponse(new ModelResponse(request.id, r.getSourceAsMap()));
                }, listener::onFailure));
        }
    }

    /** {@code SearchModelTransportAction}: the caller's search, over the model index only. */
    public static final class Search extends HandledTransportAction<SearchRequest, SearchResponse> {
        private final Client client;

        @Inject
        public Search(TransportService transport, ActionFilters filters, Client client) {
            super(SEARCH.name(), transport, filters, SearchRequest::new);
            this.client = client;
        }

        @Override
        protected void doExecute(Task task, SearchRequest request, ActionListener<SearchResponse> listener) {
            request.indices(MODEL_INDEX);
            system(client, l -> client.search(request, l), listener);
        }
    }

    /** {@code DeleteModelTransportAction}: refused while the model trains or an index maps it. */
    public static final class Delete extends HandledTransportAction<ModelRequest, ModelResponse> {
        private final Client client;
        private final ClusterService cluster;

        @Inject
        public Delete(TransportService transport, ActionFilters filters, Client client, ClusterService cluster) {
            super(DELETE.name(), transport, filters, ModelRequest::new);
            this.client = client;
            this.cluster = cluster;
        }

        @Override
        protected void doExecute(Task task, ModelRequest request, ActionListener<ModelResponse> listener) {
            String id = request.id;
            if (cluster.state().metadata().hasIndex(MODEL_INDEX) == false) {
                listener.onFailure(new ResourceNotFoundException(
                    "Cannot delete model [" + id + "]. Model index [" + MODEL_INDEX + "] does not exist"));
                return;
            }
            system(client, done -> client.get(new GetRequest(MODEL_INDEX, id), ActionListener.wrap((GetResponse r) -> {
                if (r.isExists() == false) {
                    throw new ResourceNotFoundException("Unable to delete model [" + id + "]. Model does not exist");
                }
                if ("training".equals(KnnTraining.status(cluster, id, r.getSourceAsMap()).get("state"))) {
                    throw new OpenSearchStatusException("Cannot delete model [" + id + "]. Model is still in training", RestStatus.CONFLICT);
                }
                String previous = KnnTraining.entry(cluster, id);
                if (previous != null && !KnnTraining.matches(previous, r.getSourceAsMap())) {
                    throw new OpenSearchStatusException("Model changed, retry the request", RestStatus.CONFLICT);
                }
                DeleteRequest delete = new DeleteRequest(MODEL_INDEX, id).setIfSeqNo(r.getSeqNo()).setIfPrimaryTerm(r.getPrimaryTerm())
                    .setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
                ActionListener<DeleteResponse> deleted = ActionListener.wrap(d -> done.onResponse(new ModelResponse(id, null)), done::onFailure);
                client.execute(ModelMetadataAction.TYPE, new ModelMetadataAction.Request(id, previous, null), ActionListener.wrap(
                    ignored -> client.delete(delete, ActionListener.wrap(deleted::onResponse, failure -> {
                        if (previous == null) {
                            deleted.onFailure(failure);
                            return;
                        }
                        // Put the catalogue entry back unless the document changed meanwhile.
                        client.get(new GetRequest(MODEL_INDEX, id), ActionListener.wrap(current -> {
                            if (current.isExists() && current.getSeqNo() == r.getSeqNo() && current.getPrimaryTerm() == r.getPrimaryTerm()) {
                                client.execute(ModelMetadataAction.TYPE, new ModelMetadataAction.Request(id, null, previous),
                                    ActionListener.wrap(restored -> deleted.onFailure(failure), done::onFailure));
                            } else {
                                deleted.onFailure(failure);
                            }
                        }, done::onFailure));
                    })),
                    done::onFailure
                ));
            }, done::onFailure)), listener);
        }
    }

    /** {@code TrainingJobRouterTransportAction} and {@code TrainingModelTransportAction}: trains on this node. */
    public static final class Train extends HandledTransportAction<ModelRequest, ModelResponse> {
        private final Client client;
        private final ClusterService cluster;

        @Inject
        public Train(TransportService transport, ActionFilters filters, Client client, ClusterService cluster) {
            super(TRAIN.name(), transport, filters, ModelRequest::new);
            this.client = client;
            this.cluster = cluster;
        }

        @Override
        protected void doExecute(Task task, ModelRequest request, ActionListener<ModelResponse> listener) {
            TrainingSpec spec;
            try {
                String index = request.body.get("training_index").toString();
                spec = TrainingSpec.parse(request.body, cluster.state().metadata().index(index));
            } catch (Exception e) {
                listener.onFailure(e);
                return;
            }
            new KnnTraining(client, cluster, request.id, spec, request.preference)
                .start(ActionListener.wrap(id -> listener.onResponse(new ModelResponse(id, null)), listener::onFailure));
        }
    }
}
