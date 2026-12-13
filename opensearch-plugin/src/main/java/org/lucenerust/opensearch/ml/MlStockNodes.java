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

    void use(TransportService transportService) {
        this.transport = transportService;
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
        if (ours(node) == false || org.opensearch.core.common.Strings.commaDelimitedListToSet(excludedNames).contains(node.getName())) return false;
        if (onlyMl) return node.getRoles().stream().anyMatch(r -> r.roleName().equals("ml"));
        boolean hotData = node.isDataNode() && "hot".equals(node.getAttributes().getOrDefault("box_type", "hot"));
        return roles.stream().anyMatch(r -> r.equals("data") ? hotData : node.getRoles().stream().anyMatch(nr -> nr.roleName().equals(r)));
    }

    /** Runs the prediction on {@code node}, answering with the JSON of the result. */
    void predict(DiscoveryNode node, String modelId, String function, String bodyJson, ActionListener<MlActions.Response> listener) {
        TransportService t = transport;
        if (t == null) {
            listener.onFailure(new IllegalStateException("the transport service is not available"));
            return;
        }
        MlActions.Request request = new MlActions.Request(Map.of("model_id", modelId), bodyJson.getBytes(StandardCharsets.UTF_8), function);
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
