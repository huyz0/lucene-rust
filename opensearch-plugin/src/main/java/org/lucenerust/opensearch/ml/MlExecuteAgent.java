/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import org.lucenerust.opensearch.ml.MlActions.Request;
import org.lucenerust.opensearch.ml.MlActions.Response;
import org.opensearch.action.support.ActionFilters;
import org.opensearch.common.inject.Inject;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.xcontent.NamedXContentRegistry;
import org.opensearch.transport.TransportService;

/** Agent execution and worker selection for REST and nested agent requests. */
public final class MlExecuteAgent extends MlActions.Base {
    private final NamedXContentRegistry registry;
    private final TransportService transport;

    @Inject
    public MlExecuteAgent(TransportService t, ActionFilters f, NamedXContentRegistry x) {
        super(MlActions.EXECUTE_AGENT, t, f);
        this.transport = t;
        this.registry = x;
    }

    @Override
    void run(MlCommons ml, Request r, ActionListener<Response> l) {
        ml.agents().framework();
        if (r.body.length == 0) {
            throw new org.opensearch.OpenSearchParseException("request body is required");
        }
        ml.agents().registry(registry);
        ml.agents().aguiInput(r.param("agent_id"), r.json());
        // Keep nested invocations with the parent so the recursion guard is preserved.
        if (!r.assigned && r.agentChain.isEmpty()) {
            var roles = ml.setting(MlSettings.ML_COMMONS_REMOTE_MODEL_ELIGIBLE_NODE_ROLES);
            var excluded = ml.setting(MlSettings.ML_COMMONS_EXCLUDE_NODE_NAMES);
            var workers = ml.clusterState().nodes().getNodes().values().stream()
                .filter(node -> MlStockNodes.eligibleRole(node, false, roles, excluded)).toList();
            if (workers.isEmpty()) throw new IllegalArgumentException("no eligible node found");
            if (workers.stream().noneMatch(node -> node.getId().equals(ml.localNodeId()))) {
                transport.sendRequest(workers.getFirst(), MlExecuteWire.Execute.INSTANCE.name(), new MlExecuteWire.Request(r),
                    org.opensearch.transport.TransportRequestOptions.EMPTY,
                    new org.opensearch.action.ActionListenerResponseHandler<>(
                        ActionListener.<MlExecuteWire.Result>wrap(result -> l.onResponse(Response.of(result.answer)), l::onFailure),
                        MlExecuteWire.Result::new));
                return;
            }
        }
        var result = ActionListener.<java.util.Map<String, Object>>wrap(answer -> l.onResponse(Response.of(answer)), l::onFailure);
        if (Boolean.parseBoolean(r.param("async"))) {
            ml.agents().executeAsync(r.param("agent_id"), r.json(), result);
        } else {
            ml.agents().execute(r.param("agent_id"), r.json(), r.agentChain, result);
        }
    }
}
