/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import org.opensearch.action.support.ActionFilters;
import org.opensearch.common.inject.Inject;
import org.opensearch.core.action.ActionListener;
import org.opensearch.transport.TransportService;

import org.lucenerust.opensearch.ml.MlActions.Request;
import org.lucenerust.opensearch.ml.MlActions.Response;

/** Session creation and working-memory writes have separate action permissions. */
public final class MlSessionActions {
    static final MlActions.Type CREATE = new MlActions.Type(MlActions.ML + "memory_containers/sessions/create");

    static final MlActions.Type PREVIEW = new MlActions.Type(MlActions.ML + "memory_containers/retention_dry_run");

    static final MlActions.Type EXECUTE = new MlActions.Type(MlActions.ML + "memory_containers/retention/execute");

    private MlSessionActions() {}

    private enum Status { TRIGGERED, ALREADY_RUNNING, RETENTION_DISABLED, REMOTE_METADATA_STORE }

    private static final class Trigger extends org.opensearch.action.ActionRequest {
        @Override
        public org.opensearch.action.ActionRequestValidationException validate() {
            return null;
        }
    }

    public static final class Execute extends MlActions.Base {
        private final TransportService transport;

        @Inject
        public Execute(TransportService t, ActionFilters f) {
            super(EXECUTE, t, f);
            transport = t;
        }

        @Override
        void run(MlCommons ml, Request r, ActionListener<Response> l) {
            ml.containers().enabled();
            if (r.body.length != 0) throw new org.opensearch.OpenSearchStatusException(
                "_execute does not accept a request body; it always runs cluster-wide.", org.opensearch.core.rest.RestStatus.BAD_REQUEST);
            var caller = MlResourceAccess.caller(ml.client());
            if (caller != null && !caller.getRoles().contains("all_access")) {
                throw new org.opensearch.OpenSearchStatusException("Only administrators (all_access) may trigger the memory retention job on demand.",
                    org.opensearch.core.rest.RestStatus.FORBIDDEN);
            }
            var nodes = ml.clusterState().nodes();
            var stock = nodes.getNodes().values().stream().filter(n -> !MlStockNodes.ours(n)).findFirst();
            if (stock.isPresent()) {
                transport.sendRequest(stock.get(), EXECUTE.name(), new Trigger(), org.opensearch.transport.TransportRequestOptions.EMPTY,
                    new org.opensearch.action.ActionListenerResponseHandler<>(l, in -> {
                        var status = in.readEnum(Status.class);
                        boolean started = status == Status.TRIGGERED;
                        return Response.of(java.util.Map.of("acknowledged", started, "triggered", started,
                            "status", status.name().toLowerCase(java.util.Locale.ROOT), "message", in.readOptionalString()));
                    }));
            } else if (nodes.isLocalNodeElectedClusterManager()) {
                l.onResponse(Response.of(ml.routingSync.expiry.trigger()));
            } else if (nodes.getClusterManagerNode() != null && r.param("forwarded") == null) {
                transport.sendRequest(nodes.getClusterManagerNode(), EXECUTE.name(), new Request(java.util.Map.of("forwarded", "true"), r.body),
                    org.opensearch.transport.TransportRequestOptions.EMPTY, new org.opensearch.action.ActionListenerResponseHandler<>(l, Response::new));
            } else {
                throw new org.opensearch.OpenSearchStatusException("Cluster manager not available", org.opensearch.core.rest.RestStatus.SERVICE_UNAVAILABLE);
            }
        }
    }

    public static final class Preview extends MlActions.Base {
        @Inject
        public Preview(TransportService t, ActionFilters f) {
            super(PREVIEW, t, f);
        }

        @Override
        void run(MlCommons ml, Request r, ActionListener<Response> l) {
            MlExpiry.preview(ml, r.param("memory_container_id"),
                ActionListener.wrap(value -> l.onResponse(Response.of(value)), l::onFailure));
        }
    }

    public static final class Create extends MlActions.Base {
        @Inject
        public Create(TransportService t, ActionFilters f) {
            super(CREATE, t, f);
        }

        @Override
        void run(MlCommons ml, Request r, ActionListener<Response> l) {
            ml.containers().createSession(r.param("memory_container_id"), r.json(),
                ActionListener.wrap(value -> l.onResponse(Response.of(value)), l::onFailure));
        }
    }

    public static final class Add extends MlActions.Base {
        private final org.opensearch.core.xcontent.NamedXContentRegistry registry;

        @Inject
        public Add(TransportService t, ActionFilters f, org.opensearch.core.xcontent.NamedXContentRegistry registry) {
            super(MlActions.ADD_AM_MEMORY, t, f);
            this.registry = registry;
        }

        @Override
        void run(MlCommons ml, Request r, ActionListener<Response> l) throws Exception {
            ml.containers().add(registry, r.param("memory_container_id"), r.body,
                ActionListener.wrap(value -> l.onResponse(Response.of(value)), l::onFailure));
        }
    }
}
