/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

import org.opensearch.OpenSearchStatusException;
import org.opensearch.action.support.ActionFilters;
import org.opensearch.common.inject.Inject;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.rest.RestStatus;
import org.opensearch.index.IndexNotFoundException;
import org.opensearch.rest.RestHandler;
import org.opensearch.rest.RestRequest;
import org.opensearch.transport.TransportService;

/** The public ML config projection contains agent references and metadata only. */
public final class MlAgentConfig extends MlActions.Base {
    static final MlActions.Type GET = new MlActions.Type(MlActions.ML + "config/get");

    static RestHandler route() {
        return new MlRestHandlers.Handler("ml_get_config_action", GET, Set.of("config_id"),
            List.of(new RestHandler.Route(RestRequest.Method.GET, MlRestHandlers.BASE + "/config/{config_id}")));
    }

    @Inject
    public MlAgentConfig(TransportService transport, ActionFilters filters) {
        super(GET, transport, filters);
    }

    @Override
    void run(MlCommons ml, MlActions.Request request, ActionListener<MlActions.Response> listener) {
        String id = request.param("config_id");
        if (MlTenant.MASTER_KEY.equals(id) || id.startsWith(MlTenant.TENANT_KEY_PREFIX)) throw new IllegalArgumentException("You are not allowed to access this config doc");
        ml.getDoc(MlIndices.CONFIG, id, ActionListener.wrap(doc -> {
            if (!doc.isExists()) {
                throw new OpenSearchStatusException("Failed to find config with the provided config id: " + id, RestStatus.NOT_FOUND);
            }
            var source = doc.getSourceAsMap();
            Map<String, Object> fields = new LinkedHashMap<>();
            Object type = source.getOrDefault("config_type", source.get("type"));
            if (type instanceof String) fields.put("type", type);
            Object config = source.getOrDefault("ml_configuration", source.get("configuration"));
            if (config instanceof Map<?, ?> m) {
                fields.put("configuration", m.get("agent_id") instanceof String agent ? Map.of("agent_id", agent) : Map.of());
            }
            if (source.get("create_time") instanceof Number time) fields.put("create_time", time);
            if (source.getOrDefault("last_updated_time", source.get("last_update_time")) instanceof Number time) {
                fields.put("last_update_time", time);
            }
            if (source.get("tenant_id") instanceof String tenant) fields.put("tenant_id", tenant);
            listener.onResponse(MlActions.Response.of(fields));
        }, e -> listener.onFailure(e instanceof IndexNotFoundException
            ? new OpenSearchStatusException("Failed to get config index", RestStatus.NOT_FOUND) : e)));
    }
}
