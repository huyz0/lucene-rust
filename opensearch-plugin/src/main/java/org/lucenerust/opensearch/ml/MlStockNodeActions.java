/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;
import org.opensearch.Version;
import org.opensearch.action.ActionRequest;
import org.opensearch.action.ActionRequestValidationException;
import org.opensearch.action.ActionType;
import org.opensearch.action.FailedNodeException;
import org.opensearch.action.support.ActionFilters;
import org.opensearch.action.support.nodes.BaseNodeResponse;
import org.opensearch.action.support.nodes.BaseNodesRequest;
import org.opensearch.action.support.nodes.BaseNodesResponse;
import org.opensearch.action.support.nodes.TransportNodesAction;
import org.opensearch.cluster.ClusterName;
import org.opensearch.cluster.node.DiscoveryNode;
import org.opensearch.cluster.service.ClusterService;
import org.opensearch.common.inject.Inject;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.action.ActionResponse;
import org.opensearch.core.common.io.stream.StreamInput;
import org.opensearch.core.common.io.stream.StreamOutput;
import org.opensearch.threadpool.ThreadPool;
import org.opensearch.transport.TransportRequest;
import org.opensearch.transport.TransportRequestOptions;
import org.opensearch.transport.TransportService;
import org.opensearch.action.ActionListenerResponseHandler;

import java.io.IOException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * The node-level actions a stock ml-commons cluster manager and coordinator send to every data and ml
 * node, answered here in stock's stream layout (3.9.0) so a stock node can deploy and undeploy a model on
 * this node, and its sync-up job sees the models this node holds. A stock deploy is answered at once and
 * the model deployed after, then the coordinating node is told, as a stock worker does.
 */
final class MlStockNodeActions {
    private static final Logger LOGGER = LogManager.getLogger(MlStockNodeActions.class);
    private static final String ML = "cluster:admin/opensearch/ml/";
    private static final String INTERNAL = "cluster:admin/opensearch/mlinternal/";
    static final String DEPLOY = ML + "deploy_model_on_nodes";
    static final String UNDEPLOY = ML + "undeploy_model";
    static final String SYNC_UP = INTERNAL + "syncup";
    static final String FORWARD = INTERNAL + "forward";
    /** {@code MLForwardRequestType.DEPLOY_MODEL_DONE}. */
    private static final int DEPLOY_MODEL_DONE = 0;

    private MlStockNodeActions() {}

    static final class DeployAction extends ActionType<DeployResponse> {
        static final DeployAction INSTANCE = new DeployAction();

        private DeployAction() {
            super(DEPLOY, DeployResponse::new);
        }
    }

    static final class UndeployAction extends ActionType<UndeployResponse> {
        static final UndeployAction INSTANCE = new UndeployAction();

        private UndeployAction() {
            super(UNDEPLOY, UndeployResponse::new);
        }
    }

    static final class SyncUpAction extends ActionType<SyncUpResponse> {
        static final SyncUpAction INSTANCE = new SyncUpAction();

        private SyncUpAction() {
            super(SYNC_UP, SyncUpResponse::new);
        }
    }

    // ---- deploy ----------------------------------------------------------------------------

    /** {@code MLDeployModelNodesRequest}: the nodes, then the {@code MLDeployModelInput}. */
    static final class DeployRequest extends BaseNodesRequest<DeployRequest> {
        final String modelId;
        final String taskId;
        final String coordinatingNodeId;
        final String tenantId;

        DeployRequest(StreamInput in) throws IOException {
            super(in);
            modelId = in.readString();
            taskId = in.readString();
            in.readOptionalString();
            in.readInt();
            coordinatingNodeId = in.readString();
            in.readOptionalBoolean();
            readTaskId(in);
            tenantId = in.getVersion().onOrAfter(Version.V_2_19_0) ? in.readOptionalString() : null;
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            throw new UnsupportedOperationException("a stock node sends this request, this node only answers it");
        }
    }

    /** Reads past an {@code MLTask}: its id, model, enums, progress, workers, times, user, flags and tenant. */
    static String readTaskId(StreamInput in) throws IOException {
        String taskId = in.readOptionalString();
        in.readOptionalString();
        in.readVInt();
        in.readVInt();
        in.readVInt();
        if (in.readBoolean()) {
            in.readVInt();
        }
        in.readOptionalFloat();
        in.readOptionalString();
        in.readStringList();
        in.readInstant();
        in.readInstant();
        in.readOptionalString();
        if (in.readBoolean()) {
            in.readString();
            in.readStringList();
            in.readStringList();
            in.readStringList();
            in.readOptionalString();
            if (in.getVersion().onOrAfter(Version.V_3_2_0)) {
                in.readOptionalString();
            }
        }
        in.readBoolean();
        if (in.getVersion().onOrAfter(Version.V_2_17_0) && in.readBoolean()) {
            in.readMap(StreamInput::readString, StreamInput::readGenericValue);
        }
        if (in.getVersion().onOrAfter(Version.V_3_0_0) && in.readBoolean()) {
            in.readMap(StreamInput::readString, StreamInput::readGenericValue);
        }
        if (in.getVersion().onOrAfter(Version.V_2_19_0)) {
            in.readOptionalString();
        }
        return taskId;
    }

    static final class DeployNodeRequest extends TransportRequest {
        final DeployRequest request;

        DeployNodeRequest(StreamInput in) throws IOException {
            super(in);
            request = new DeployRequest(in);
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            throw new UnsupportedOperationException("a stock node sends this request, this node only answers it");
        }
    }

    /** {@code MLDeployModelNodeResponse}: model id to its status. */
    static final class DeployNodeResponse extends BaseNodeResponse {
        private final Map<String, String> status;

        DeployNodeResponse(DiscoveryNode node, Map<String, String> status) {
            super(node);
            this.status = status;
        }

        DeployNodeResponse(StreamInput in) throws IOException {
            super(in);
            status = in.readBoolean() ? in.readMap(StreamInput::readString, StreamInput::readString) : Map.of();
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            super.writeTo(out);
            out.writeBoolean(status.isEmpty() == false);
            if (status.isEmpty() == false) {
                out.writeMap(status, StreamOutput::writeString, StreamOutput::writeString);
            }
        }
    }

    static final class DeployResponse extends BaseNodesResponse<DeployNodeResponse> {
        DeployResponse(ClusterName clusterName, List<DeployNodeResponse> nodes, List<FailedNodeException> failures) {
            super(clusterName, nodes, failures);
        }

        DeployResponse(StreamInput in) throws IOException {
            super(in);
        }

        @Override
        protected List<DeployNodeResponse> readNodesFrom(StreamInput in) throws IOException {
            return in.readList(DeployNodeResponse::new);
        }

        @Override
        protected void writeNodesTo(StreamOutput out, List<DeployNodeResponse> nodes) throws IOException {
            out.writeList(nodes);
        }
    }

    public static final class DeployTransport extends TransportNodesAction<DeployRequest, DeployResponse, DeployNodeRequest, DeployNodeResponse> {
        @Inject
        public DeployTransport(ThreadPool threadPool, ClusterService clusterService, TransportService transportService, ActionFilters filters) {
            super(DEPLOY, threadPool, clusterService, transportService, filters, DeployRequest::new, DeployNodeRequest::new, ThreadPool.Names.MANAGEMENT, DeployNodeResponse.class);
        }

        @Override
        protected DeployResponse newResponse(DeployRequest request, List<DeployNodeResponse> responses, List<FailedNodeException> failures) {
            return new DeployResponse(clusterService.getClusterName(), responses, failures);
        }

        @Override
        protected DeployNodeRequest newNodeRequest(DeployRequest request) {
            throw new UnsupportedOperationException("a stock node coordinates a stock deploy");
        }

        @Override
        protected DeployNodeResponse newNodeResponse(StreamInput in) throws IOException {
            return new DeployNodeResponse(in);
        }

        @Override
        protected DeployNodeResponse nodeOperation(DeployNodeRequest node) {
            DeployRequest request = node.request;
            DiscoveryNode local = clusterService.localNode();
            threadPool.executor(MlCommons.DEPLOY_THREAD_POOL).execute(() -> {
                String error = null;
                try {
                    MlCommons.get().onNode(MlNodes.Op.DEPLOY, request.modelId, request.coordinatingNodeId.getBytes(java.nio.charset.StandardCharsets.UTF_8));
                } catch (Exception e) {
                    LOGGER.warn("accelerated-search ml: stock deploy of {} failed", request.modelId, e);
                    error = e.getMessage() == null ? e.toString() : e.getMessage();
                }
                done(request, local.getId(), error);
            });
            return new DeployNodeResponse(local, Map.of(request.modelId, "received"));
        }

        /** Tells the coordinating node the deploy ended, as stock's worker does. */
        private void done(DeployRequest request, String self, String error) {
            DiscoveryNode coordinator = clusterService.state().nodes().get(request.coordinatingNodeId);
            if (coordinator == null) {
                return;
            }
            var context = threadPool.getThreadContext().stashContext();
            try {
                transportService.sendRequest(
                    coordinator,
                    FORWARD,
                    new Forward(request.taskId, request.modelId, self, error, request.tenantId),
                    TransportRequestOptions.EMPTY,
                    new ActionListenerResponseHandler<>(
                        ActionListener.wrap(r -> {}, e -> LOGGER.warn("accelerated-search ml: coordinator did not take the deploy result", e)),
                        ForwardResponse::new
                    )
                );
            } finally {
                context.restore();
            }
        }
    }

    /** {@code MLForwardRequest} carrying a {@code DEPLOY_MODEL_DONE}. */
    static final class Forward extends ActionRequest {
        private final String taskId;
        private final String modelId;
        private final String workerNodeId;
        private final String error;
        private final String tenantId;

        Forward(String taskId, String modelId, String workerNodeId, String error, String tenantId) {
            this.taskId = taskId;
            this.modelId = modelId;
            this.workerNodeId = workerNodeId;
            this.error = error;
            this.tenantId = tenantId;
        }

        @Override
        public ActionRequestValidationException validate() {
            return null;
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            super.writeTo(out);
            out.writeOptionalString(taskId);
            out.writeOptionalString(modelId);
            out.writeOptionalString(workerNodeId);
            out.writeVInt(DEPLOY_MODEL_DONE);
            out.writeBoolean(false);
            out.writeBoolean(false);
            out.writeOptionalString(error);
            out.writeOptionalStringArray(null);
            out.writeBoolean(false);
            if (out.getVersion().onOrAfter(Version.V_2_19_0)) {
                out.writeOptionalString(tenantId);
            }
        }
    }

    /** {@code MLForwardResponse}: a status, and no output for a deploy result. */
    static final class ForwardResponse extends ActionResponse {
        ForwardResponse(StreamInput in) throws IOException {
            super(in);
            in.readOptionalString();
            if (in.readBoolean()) {
                throw new IOException("a deploy result is answered without model output");
            }
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            throw new UnsupportedOperationException("a stock node answers a forwarded result");
        }
    }

    // ---- undeploy --------------------------------------------------------------------------

    /** {@code MLUndeployModelNodesRequest}: the nodes, the model ids (none for all) and the tenant. */
    static final class UndeployRequest extends BaseNodesRequest<UndeployRequest> {
        final String[] modelIds;

        UndeployRequest(String[] nodes, String modelId) {
            super(nodes);
            modelIds = new String[] { modelId };
        }

        UndeployRequest(StreamInput in) throws IOException {
            super(in);
            modelIds = in.readOptionalStringArray();
            if (in.getVersion().onOrAfter(Version.V_2_19_0)) {
                in.readOptionalString();
            }
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            super.writeTo(out);
            out.writeOptionalStringArray(modelIds);
            if (out.getVersion().onOrAfter(Version.V_2_19_0)) out.writeOptionalString(null);
        }
    }

    static final class UndeployNodeRequest extends TransportRequest {
        final UndeployRequest request;

        UndeployNodeRequest(UndeployRequest request) {
            this.request = request;
        }

        UndeployNodeRequest(StreamInput in) throws IOException {
            super(in);
            request = new UndeployRequest(in);
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            super.writeTo(out);
            request.writeTo(out);
        }
    }

    /** {@code MLUndeployModelNodeResponse}: each model's status here and the nodes that held it before. */
    static final class UndeployNodeResponse extends BaseNodeResponse {
        final Map<String, String> status;
        private final Map<String, String[]> workersBefore;

        UndeployNodeResponse(DiscoveryNode node, Map<String, String> status, Map<String, String[]> workersBefore) {
            super(node);
            this.status = status;
            this.workersBefore = workersBefore;
        }

        UndeployNodeResponse(StreamInput in) throws IOException {
            super(in);
            status = in.readBoolean() ? in.readMap(StreamInput::readString, StreamInput::readString) : Map.of();
            workersBefore = in.readBoolean() ? in.readMap(StreamInput::readString, StreamInput::readOptionalStringArray) : Map.of();
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            super.writeTo(out);
            out.writeBoolean(true);
            out.writeMap(status, StreamOutput::writeString, StreamOutput::writeString);
            out.writeBoolean(true);
            out.writeMap(workersBefore, StreamOutput::writeString, StreamOutput::writeOptionalStringArray);
        }
    }

    static final class UndeployResponse extends BaseNodesResponse<UndeployNodeResponse> {
        UndeployResponse(ClusterName clusterName, List<UndeployNodeResponse> nodes, List<FailedNodeException> failures) {
            super(clusterName, nodes, failures);
        }

        UndeployResponse(StreamInput in) throws IOException {
            super(in);
        }

        @Override
        protected List<UndeployNodeResponse> readNodesFrom(StreamInput in) throws IOException {
            return in.readList(UndeployNodeResponse::new);
        }

        @Override
        protected void writeNodesTo(StreamOutput out, List<UndeployNodeResponse> nodes) throws IOException {
            out.writeList(nodes);
        }
    }

    public static final class UndeployTransport extends TransportNodesAction<UndeployRequest, UndeployResponse, UndeployNodeRequest, UndeployNodeResponse> {
        @Inject
        public UndeployTransport(ThreadPool threadPool, ClusterService clusterService, TransportService transportService, ActionFilters filters) {
            super(UNDEPLOY, threadPool, clusterService, transportService, filters, UndeployRequest::new, UndeployNodeRequest::new, MlCommons.DEPLOY_THREAD_POOL, UndeployNodeResponse.class);
        }

        @Override
        protected UndeployResponse newResponse(UndeployRequest request, List<UndeployNodeResponse> responses, List<FailedNodeException> failures) {
            return new UndeployResponse(clusterService.getClusterName(), responses, failures);
        }

        @Override
        protected UndeployNodeRequest newNodeRequest(UndeployRequest request) {
            return new UndeployNodeRequest(request);
        }

        @Override
        protected UndeployNodeResponse newNodeResponse(StreamInput in) throws IOException {
            return new UndeployNodeResponse(in);
        }

        @Override
        protected UndeployNodeResponse nodeOperation(UndeployNodeRequest node) {
            MlCommons ml = MlCommons.get();
            String self = clusterService.localNode().getId();
            String[] asked = node.request.modelIds;
            String[] ids = asked != null && asked.length > 0 ? asked : ml.local().deployedIds().toArray(String[]::new);
            Map<String, String> status = new LinkedHashMap<>();
            Map<String, String[]> before = new LinkedHashMap<>();
            for (String id : ids) {
                boolean held = ml.local().deployedIds().contains(id);
                before.put(id, held ? new String[] { self } : new String[0]);
                try {
                    String state = new String(ml.onNode(MlNodes.Op.UNDEPLOY, id, new byte[0]), java.nio.charset.StandardCharsets.UTF_8);
                    status.put(id, state);
                } catch (Exception e) {
                    status.put(id, "not_found");
                }
            }
            return new UndeployNodeResponse(clusterService.localNode(), status, before);
        }
    }

    // ---- sync up ---------------------------------------------------------------------------

    /** {@code MLSyncUpNodesRequest}: the nodes, then the {@code MLSyncUpInput}; the manager collects worker IDs and publishes the routing table. */
    static final class SyncUpRequest extends BaseNodesRequest<SyncUpRequest> {
        final boolean deployedModels;
        final Map<String, List<String>> routing;

        SyncUpRequest(String[] nodes, Map<String, List<String>> routing) {
            super(nodes);
            this.deployedModels = routing == null;
            this.routing = routing;
        }

        SyncUpRequest(StreamInput in) throws IOException {
            super(in);
            deployedModels = in.readBoolean();
            for (int i = 0; i < 2; i++) {
                if (in.readBoolean()) {
                    in.readMap(StreamInput::readString, StreamInput::readStringArray);
                }
            }
            Map<String, List<String>> table = in.readBoolean() ? in.readMap(StreamInput::readString, StreamInput::readStringList) : null;
            if (in.readBoolean()) {
                in.readMap(StreamInput::readString, s -> s.readSet(StreamInput::readString));
            }
            if (in.readBoolean()) {
                in.readMap(StreamInput::readString, StreamInput::readOptionalBoolean);
            }
            routing = in.readBoolean() ? Map.of() : table;
            in.readBoolean();
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            super.writeTo(out);
            out.writeBoolean(deployedModels);
            out.writeBoolean(false); // added workers
            out.writeBoolean(false); // removed workers
            boolean publish = routing != null && !routing.isEmpty();
            out.writeBoolean(publish);
            if (publish) {
                out.writeMap(routing, StreamOutput::writeString, StreamOutput::writeStringCollection);
            }
            out.writeBoolean(false); // running tasks
            out.writeBoolean(false); // deploy to all nodes
            out.writeBoolean(routing != null && routing.isEmpty());
            out.writeBoolean(false); // leave running tasks alone
        }
    }

    static final class SyncUpNodeRequest extends TransportRequest {
        final SyncUpRequest request;

        SyncUpNodeRequest(SyncUpRequest request) {
            this.request = request;
        }

        SyncUpNodeRequest(StreamInput in) throws IOException {
            super(in);
            request = new SyncUpRequest(in);
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            super.writeTo(out);
            request.writeTo(out);
        }
    }

    /** {@code MLSyncUpNodeResponse}: the models deployed and loading here. */
    static final class SyncUpNodeResponse extends BaseNodeResponse {
        final String[] deployed;

        final String[] deploying;

        SyncUpNodeResponse(DiscoveryNode node, String[] deployed, String[] deploying) {
            super(node);
            this.deployed = deployed;
            this.deploying = deploying;
        }

        SyncUpNodeResponse(StreamInput in) throws IOException {
            super(in);
            in.readOptionalString();
            deployed = in.readOptionalStringArray();
            deploying = in.readOptionalStringArray();
            in.readOptionalStringArray();
            in.readOptionalStringArray();
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            super.writeTo(out);
            out.writeOptionalString(null);
            out.writeOptionalStringArray(deployed);
            out.writeOptionalStringArray(deploying);
            out.writeOptionalStringArray(new String[0]);
            out.writeOptionalStringArray(new String[0]);
        }
    }

    static final class SyncUpResponse extends BaseNodesResponse<SyncUpNodeResponse> {
        SyncUpResponse(ClusterName clusterName, List<SyncUpNodeResponse> nodes, List<FailedNodeException> failures) {
            super(clusterName, nodes, failures);
        }

        SyncUpResponse(StreamInput in) throws IOException {
            super(in);
        }

        @Override
        protected List<SyncUpNodeResponse> readNodesFrom(StreamInput in) throws IOException {
            return in.readList(SyncUpNodeResponse::new);
        }

        @Override
        protected void writeNodesTo(StreamOutput out, List<SyncUpNodeResponse> nodes) throws IOException {
            out.writeList(nodes);
        }
    }

    public static final class SyncUpTransport extends TransportNodesAction<SyncUpRequest, SyncUpResponse, SyncUpNodeRequest, SyncUpNodeResponse> {
        @Inject
        public SyncUpTransport(ThreadPool threadPool, ClusterService clusterService, TransportService transportService, ActionFilters filters) {
            super(SYNC_UP, threadPool, clusterService, transportService, filters, SyncUpRequest::new, SyncUpNodeRequest::new, ThreadPool.Names.MANAGEMENT, SyncUpNodeResponse.class);
        }

        @Override
        protected SyncUpResponse newResponse(SyncUpRequest request, List<SyncUpNodeResponse> responses, List<FailedNodeException> failures) {
            return new SyncUpResponse(clusterService.getClusterName(), responses, failures);
        }

        @Override
        protected SyncUpNodeRequest newNodeRequest(SyncUpRequest request) {
            return new SyncUpNodeRequest(request);
        }

        @Override
        protected SyncUpNodeResponse newNodeResponse(StreamInput in) throws IOException {
            return new SyncUpNodeResponse(in);
        }

        @Override
        protected SyncUpNodeResponse nodeOperation(SyncUpNodeRequest node) {
            if (node.request.routing != null) {
                var ml = MlCommons.get();
                ml.stockNodes.publish(clusterService.state().nodes(), node.request.routing);
                ml.activity.expireInterrupted(ml);
            }
            if (!node.request.deployedModels) return new SyncUpNodeResponse(clusterService.localNode(), null, null);
            var local = MlCommons.get().local();
            String[] pending = local.deployingIds();
            return new SyncUpNodeResponse(clusterService.localNode(), local.deployedIds().toArray(String[]::new), pending);
        }
    }
}
