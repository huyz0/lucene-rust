// SPDX-License-Identifier: Apache-2.0
package org.lucenerust.opensearch.ml;

import java.io.IOException;
import java.util.List;
import java.util.Map;

import org.lucenerust.opensearch.ml.MlStockNodeActions.DeployNodeResponse;
import org.lucenerust.opensearch.ml.MlStockNodeActions.DeployResponse;
import org.opensearch.action.ActionType;
import org.opensearch.action.FailedNodeException;
import org.opensearch.action.support.ActionFilters;
import org.opensearch.action.support.nodes.BaseNodesRequest;
import org.opensearch.action.support.nodes.TransportNodesAction;
import org.opensearch.cluster.service.ClusterService;
import org.opensearch.common.inject.Inject;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.common.io.stream.StreamInput;
import org.opensearch.core.common.io.stream.StreamOutput;
import org.opensearch.threadpool.ThreadPool;
import org.opensearch.transport.TransportRequest;
import org.opensearch.transport.TransportService;

/** ML Commons 3.9 controller notifications use the same status map as model deployments. */
final class MlControllerNodes {
    private MlControllerNodes() {}

    static final ActionType<DeployResponse> DEPLOY = new ActionType<>(MlActions.ML + "controllers/deploy", DeployResponse::new);
    static final ActionType<DeployResponse> UNDEPLOY = new ActionType<>(MlActions.ML + "controllers/undeploy", DeployResponse::new);

    static void notifyWorkers(MlCommons ml, String id, Map<String, Object> model, boolean enabled,
                              MlActions.Response response, ActionListener<MlActions.Response> listener) {
        var nodes = ml.clusterService.state().nodes();
        String[] targets = ml.stockNodes.predictionWorkers(nodes, id, model).stream()
            .filter(node -> !enabled || !MlStockNodes.ours(nodes.get(node))).toArray(String[]::new);
        if (targets.length == 0) {
            listener.onResponse(response);
            return;
        }
        ml.client().execute(enabled ? DEPLOY : UNDEPLOY, new Request(targets, id), ActionListener.wrap(result -> {
            if (!result.failures().isEmpty()) {
                listener.onFailure(result.failures().getFirst());
            } else {
                listener.onResponse(response);
            }
        }, listener::onFailure));
    }

    static final class Request extends BaseNodesRequest<Request> {
        final String id;

        Request(String[] nodes, String id) {
            super(nodes);
            this.id = id;
        }

        Request(StreamInput in) throws IOException {
            super(in);
            id = in.readString();
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            super.writeTo(out);
            out.writeString(id);
        }
    }

    static final class NodeRequest extends TransportRequest {
        final Request request;

        NodeRequest(Request request) {
            this.request = request;
        }

        NodeRequest(StreamInput in) throws IOException {
            super(in);
            request = new Request(in);
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            super.writeTo(out);
            request.writeTo(out);
        }
    }

    abstract static class Transport extends TransportNodesAction<Request, DeployResponse, NodeRequest, DeployNodeResponse> {
        private final boolean remove;

        Transport(ActionType<DeployResponse> action, ThreadPool pool, ClusterService cluster, TransportService transport, ActionFilters filters) {
            super(action.name(), pool, cluster, transport, filters, Request::new, NodeRequest::new, ThreadPool.Names.MANAGEMENT, DeployNodeResponse.class);
            remove = action == UNDEPLOY;
        }

        @Override
        protected DeployResponse newResponse(Request request, List<DeployNodeResponse> responses, List<FailedNodeException> failures) {
            return new DeployResponse(clusterService.getClusterName(), responses, failures);
        }

        @Override
        protected NodeRequest newNodeRequest(Request request) {
            return new NodeRequest(request);
        }

        @Override
        protected DeployNodeResponse newNodeResponse(StreamInput in) throws IOException {
            return new DeployNodeResponse(in);
        }

        @Override
        protected DeployNodeResponse nodeOperation(NodeRequest node) {
            // Even an idle worker must forget an exhausted controller before
            // an identical replacement arrives. Deploys read rules on prediction.
            if (remove) MlCommons.get().controllers.removed(node.request.id);
            return new DeployNodeResponse(clusterService.localNode(), Map.of(node.request.id, "received"));
        }
    }

    public static final class Deploy extends Transport {
        @Inject
        public Deploy(ThreadPool pool, ClusterService cluster, TransportService transport, ActionFilters filters) {
            super(DEPLOY, pool, cluster, transport, filters);
        }
    }

    public static final class Undeploy extends Transport {
        @Inject
        public Undeploy(ThreadPool pool, ClusterService cluster, TransportService transport, ActionFilters filters) {
            super(UNDEPLOY, pool, cluster, transport, filters);
        }
    }
}
