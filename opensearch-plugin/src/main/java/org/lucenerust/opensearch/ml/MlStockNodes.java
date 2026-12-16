package org.lucenerust.opensearch.ml;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.opensearch.action.ActionListenerResponseHandler;
import org.opensearch.cluster.node.DiscoveryNode;
import org.opensearch.cluster.node.DiscoveryNodes;
import org.opensearch.core.action.ActionListener;
import org.opensearch.transport.TransportRequestOptions;
import org.opensearch.transport.TransportService;
import org.lucenerust.opensearch.join.JoinRequestFilter;

/**
 * The nodes of a cluster that do not run this plugin (stock ml-commons nodes): a prediction for a model one of
 * them holds goes out over stock's own prediction action and stream layout.
 */
final class MlStockNodes {
    private volatile TransportService transport;
    private volatile Report report;

    private record Report(long received, Map<String, String> instances, Map<String, List<String>> routing) {
        boolean live(DiscoveryNodes nodes, String id) {
            return nodes.nodeExists(id) && nodes.get(id).getEphemeralId().equals(instances.get(id));
        }
    }

    void publish(DiscoveryNodes nodes, Map<String, List<String>> routing) {
        Map<String, String> instances = new java.util.HashMap<>();
        for (DiscoveryNode node : nodes) {
            instances.put(node.getId(), node.getEphemeralId());
        }
        report = new Report(MlCommons.now(), instances, routing);
    }

    List<String> predictionWorkers(DiscoveryNodes nodes, String id, Map<String, Object> model) {
        Report snapshot = report;
        List<String> planned = workers(nodes, model);
        if (snapshot == null || model.get("last_deployed_time") instanceof Number time && time.longValue() >= snapshot.received()) {
            return planned.stream().filter(n -> !n.equals(nodes.getLocalNodeId())).toList();
        }
        boolean all = Boolean.TRUE.equals(model.get("deploy_to_all_nodes"));
        if (!"DEPLOYED".equals(model.get("model_state")) && !"PARTIALLY_DEPLOYED".equals(model.get("model_state"))) {
            return List.of();
        }
        return snapshot.routing().getOrDefault(id, List.of()).stream()
            .filter(n -> !n.equals(nodes.getLocalNodeId()) && snapshot.live(nodes, n) && (all || planned.contains(n))).toList();
    }

    void addStockProfiles(DiscoveryNodes nodes, Map<String, Map<String, Object>> deployed) {
        Report snapshot = report;
        if (snapshot == null) {
            return;
        }
        snapshot.routing().forEach((model, workers) -> {
            for (String id : workers) {
                if (snapshot.live(nodes, id) && !ours(nodes.get(id))) {
                    deployed.computeIfAbsent(id, ignored -> new java.util.LinkedHashMap<>()).put(model, Map.of("model_state", "DEPLOYED"));
                }
            }
        });
    }

    boolean canReport(MlCommons ml, String coordinator) {
        if (coordinator == null || coordinator.equals(ml.localNodeId())) return true;
        var node = ml.clusterState().nodes().get(coordinator);
        return node != null && transport.nodeConnected(node);
    }

    void use(TransportService transportService) {
        this.transport = transportService;
    }

    /** Ask a returning stock coordinator to run the stock auto-deployment task. */
    void restore(DiscoveryNode coordinator, String id, String[] nodes, ActionListener<RestoreResponse> listener) {
        transport.sendRequest(coordinator, MlActions.DEPLOY_MODEL.name(), new RestoreRequest(id, nodes),
            TransportRequestOptions.EMPTY, new ActionListenerResponseHandler<>(listener, RestoreResponse::new));
    }

    void register(MlCommons ml, MlActions.Request request, ActionListener<MlActions.Response> listener) {
        var body = request.json();
        MlRegistrationWire.validateId(body);
        if (body.get("connector") == null && body.get("connector_id") == null && body.get("name") != null
            && body.get("model_format") != null && routeRegistration(ml, request, body, listener)) return;
        ml.registerModel(body, Boolean.parseBoolean(request.param("deploy")), ActionListener.wrap(
            value -> listener.onResponse(new MlActions.Response(MlCommons.json(value).getBytes(StandardCharsets.UTF_8))), listener::onFailure));
    }

    private boolean routeRegistration(MlCommons ml, MlActions.Request request, Map<String, Object> body,
                              ActionListener<MlActions.Response> listener) {
        String function = String.valueOf(body.getOrDefault("function_name", "TEXT_EMBEDDING")).toUpperCase(java.util.Locale.ROOT);
        var workers = ml.eligibleNodes(function, true);
        if (workers.stream().anyMatch(n -> n.getId().equals(ml.localNodeId()))) return false;
        if ("true".equals(request.param("assigned_registration"))) {
            throw new IllegalArgumentException("Registration worker is no longer eligible");
        }
        var target = workers.get(0);
        boolean deploy = Boolean.parseBoolean(request.param("deploy"));
        if (ours(target)) {
            var params = Map.of("deploy", Boolean.toString(deploy), "assigned_registration", "true");
            transport.sendRequest(target, MlActions.REGISTER_MODEL.name(), new MlActions.Request(params, request.body),
                TransportRequestOptions.EMPTY, new ActionListenerResponseHandler<>(listener, MlActions.Response::new));
        } else {
            var stock = new MlRegistrationWire.StockRequest(body, function, deploy, MlTenant.current(ml.client()));
            transport.sendRequest(target, MlActions.REGISTER_MODEL.name(), stock, TransportRequestOptions.EMPTY,
                new ActionListenerResponseHandler<>(listener, MlRegistrationWire::stockResponse));
        }
        return true;
    }

    void coordinateDeployment(MlCommons ml, String function, String modelId, List<String> nodeIds, boolean automatic,
                              ActionListener<Map<String, Object>> listener,
                              java.util.function.BiConsumer<List<String>, Boolean> local) {
        boolean allNodes = nodeIds == null || nodeIds.isEmpty();
        if (allNodes == false && ml.setting(MlSettings.ML_COMMONS_ALLOW_CUSTOM_DEPLOYMENT_PLAN) == false) {
            throw new IllegalArgumentException("Don't allow custom deployment plan");
        }
        List<DiscoveryNode> eligible = ml.eligibleNodes(function, true);
        List<String> targets = deploymentTargets(eligible, allNodes ? null : nodeIds);
        // Stock workers report completion to a stock deploy coordinator. Keep one task
        // for the whole plan and forward the original caller after model authorization.
        for (DiscoveryNode node : eligible) {
            if (!ours(node) && targets.contains(node.getId())) {
                deploy(node, modelId, allNodes ? null : targets.toArray(String[]::new), automatic, listener);
                return;
            }
        }
        local.accept(targets, allNodes);
    }

    private void deploy(DiscoveryNode coordinator, String id, String[] nodes, boolean automatic,
                ActionListener<Map<String, Object>> listener) {
        ActionListener<RestoreResponse> result = ActionListener.wrap(response -> listener.onResponse(
            Map.of("task_id", response.taskId, "task_type", "DEPLOY_MODEL", "status", response.status)), listener::onFailure);
        transport.sendRequest(coordinator, MlActions.DEPLOY_MODEL.name(), new RestoreRequest(id, nodes, !automatic, MlTenant.current(MlCommons.get().client())),
            TransportRequestOptions.EMPTY, new ActionListenerResponseHandler<>(result, RestoreResponse::new));
    }

    static final class RestoreRequest extends org.opensearch.action.ActionRequest {
        private final String model;
        private final String[] targets;
        private final String requestId = java.util.UUID.randomUUID().toString();

        private final boolean userInitiated;
        private final String tenant;

        RestoreRequest(String model, String[] targets) {
            this(model, targets, false, null);
        }

        RestoreRequest(String model, String[] targets, boolean userInitiated, String tenant) {
            this.tenant = tenant;
            this.userInitiated = userInitiated;
            this.model = model;
            this.targets = targets;
        }

        @Override
        public org.opensearch.action.ActionRequestValidationException validate() {
            return null;
        }

        @Override
        public void writeTo(org.opensearch.core.common.io.stream.StreamOutput out) throws java.io.IOException {
            super.writeTo(out);
            out.writeString(requestId);
            out.writeBoolean(true); // dispatch task
            out.writeString(model);
            out.writeOptionalStringArray(targets);
            out.writeBoolean(false); // async
            out.writeBoolean(userInitiated);
            out.writeOptionalString(tenant);
        }
    }

    static final class RestoreResponse extends org.opensearch.core.action.ActionResponse {
        final String taskId;
        final String status;

        RestoreResponse(org.opensearch.core.common.io.stream.StreamInput in) throws java.io.IOException {
            taskId = in.readString();
            in.readVInt();
            status = in.readString();
        }

        @Override
        public void writeTo(org.opensearch.core.common.io.stream.StreamOutput out) {
            throw new UnsupportedOperationException("only a stock coordinator sends this response");
        }
    }

    /** Whether {@code node} runs this plugin, and so reads this plugin's own node-to-node actions. */
    static boolean ours(DiscoveryNode node) {
        return node.getAttributes().containsKey(JoinRequestFilter.NODE_ATTRIBUTE);
    }

    /** Remote models, agents and tools use the remote role list and ignore {@code only_run_on_ml_node}. */
    static boolean nonLocal(String function) {
        return "REMOTE".equals(function) || "AGENT".equals(function) || "TOOL".equals(function);
    }

    /** Intersect a validated deployment plan with eligible workers in cluster order. Null selects all. */
    static List<String> deploymentTargets(List<DiscoveryNode> eligible, List<String> requested) {
        List<String> targets = new ArrayList<>();
        for (DiscoveryNode node : eligible) {
            if (requested == null || requested.contains(node.getId())) {
                targets.add(node.getId());
            }
        }
        if (targets.isEmpty()) {
            throw new IllegalArgumentException("no eligible node found");
        }
        return targets;
    }

    /** Whether a plugin {@code node} may run a model: it has one of {@code roles}; {@code data} means a hot data node, as in stock's {@code DiscoveryNodeHelper}. */
    static boolean eligible(DiscoveryNode node, boolean onlyMl, java.util.List<String> roles, String excludedNames) {
        return ours(node) && eligibleRole(node, onlyMl, roles, excludedNames);
    }

    static boolean eligibleRole(DiscoveryNode node, boolean onlyMl, List<String> roles, String excludedNames) {
        if (org.opensearch.core.common.Strings.commaDelimitedListToSet(excludedNames).contains(node.getName())) return false;
        if (onlyMl) return node.getRoles().stream().anyMatch(r -> r.roleName().equals("ml"));
        boolean hotData = node.isDataNode() && "hot".equals(node.getAttributes().getOrDefault("box_type", "hot"));
        return roles.stream().anyMatch(r -> r.equals("data") ? hotData : node.getRoles().stream().anyMatch(nr -> nr.roleName().equals(r)));
    }

    /** Runs the prediction on {@code node}, answering with the JSON of the result. */
    void predict(DiscoveryNode node, String modelId, String function, String bodyJson, ActionListener<MlActions.Response> listener) {
        predict(node, modelId, function, bodyJson, false, listener);
    }

    void predict(DiscoveryNode node, String modelId, String function, String bodyJson, boolean batch, ActionListener<MlActions.Response> listener) {
        TransportService t = transport;
        if (t == null) {
            listener.onFailure(new IllegalStateException("the transport service is not available"));
            return;
        }
        var params = batch ? Map.of("model_id", modelId, "action_type", "batch_predict") : Map.of("model_id", modelId);
        MlActions.Request request = new MlActions.Request(params, bodyJson.getBytes(StandardCharsets.UTF_8), function,
            MlResourceAccess.caller(MlCommons.get().client()));
        request.tenant = MlTenant.current(MlCommons.get().client());
        t.sendRequest(
            node,
            MlActions.PREDICT.name(),
            request,
            TransportRequestOptions.EMPTY,
            new ActionListenerResponseHandler<>(listener, MlActions.PREDICT.getResponseReader())
        );
    }

    /** The nodes still in the cluster that hold {@code model} deployed, whichever kind of node they are. */
    @SuppressWarnings("unchecked")
    static List<String> workers(DiscoveryNodes nodes, Map<String, Object> model) {
        Object state = model.get("model_state");
        List<String> live = new ArrayList<>();
        if (model.get("planning_worker_nodes") instanceof List<?> planned && ("DEPLOYED".equals(state) || "PARTIALLY_DEPLOYED".equals(state))) {
            for (String id : (List<String>) planned) {
                if (nodes.nodeExists(id)) {
                    live.add(id);
                }
            }
        }
        return live;
    }
}
