/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

import org.opensearch.OpenSearchStatusException;
import org.opensearch.action.ActionRequestValidationException;
import org.opensearch.action.ActionType;
import org.opensearch.action.support.ActionFilters;
import org.opensearch.action.support.single.shard.SingleShardRequest;
import org.opensearch.action.support.single.shard.TransportSingleShardAction;
import org.opensearch.cluster.ClusterState;
import org.opensearch.cluster.block.ClusterBlockException;
import org.opensearch.cluster.block.ClusterBlockLevel;
import org.opensearch.cluster.metadata.IndexNameExpressionResolver;
import org.opensearch.cluster.routing.Preference;
import org.opensearch.cluster.routing.ShardsIterator;
import org.opensearch.cluster.service.ClusterService;
import org.opensearch.common.inject.Inject;
import org.opensearch.common.settings.Setting;
import org.opensearch.core.action.ActionResponse;
import org.opensearch.core.common.io.stream.StreamInput;
import org.opensearch.core.common.io.stream.StreamOutput;
import org.opensearch.core.common.io.stream.Writeable;
import org.opensearch.core.index.shard.ShardId;
import org.opensearch.core.rest.RestStatus;
import org.opensearch.core.xcontent.XContentParser;
import org.opensearch.index.IndexService;
import org.opensearch.index.shard.IndexShard;
import org.opensearch.indices.IndicesService;
import org.opensearch.rest.BaseRestHandler;
import org.opensearch.rest.BytesRestResponse;
import org.opensearch.rest.RestRequest;
import org.opensearch.rest.action.RestActionListener;
import org.opensearch.threadpool.ThreadPool;
import org.opensearch.transport.TransportService;
import org.opensearch.transport.client.node.NodeClient;

/** An authenticated pull protocol between a Flight listener and a single OpenSearch node. */
public final class AcceleratedArrow {
    static final Setting<Boolean> ENABLED = Setting.boolSetting("plugins.accelerated.sql.arrow.enabled", false, Setting.Property.NodeScope);
    private static final String NAME = "accelerated_arrow";
    static final String POOL = NAME;
    private static final String PATH = AcceleratedSql.PATH + "/arrow";
    private static final int MAX_SQL = 65536;

    private AcceleratedArrow() {}

    enum Operation { OPEN, NEXT, CLOSE, CHECK }

    public static final class Action extends ActionType<Response> {
        static final Action INSTANCE = new Action();

        private Action() {
            super("indices:data/read/" + NAME, Response::new);
        }
    }

    public static final class Request extends SingleShardRequest<Request> {
        final String sql;
        final String table;
        final Operation operation;
        final String lease;
        final long sequence;

        Request(String sql, Operation operation, String lease, long sequence) {
            super(resolve(sql));
            this.sql = sql;
            this.table = index();
            this.operation = operation;
            this.lease = lease;
            this.sequence = sequence;
        }

        Request(StreamInput in) throws IOException {
            super(in);
            sql = in.readString();
            table = in.readString();
            operation = in.readEnum(Operation.class);
            lease = in.readString();
            sequence = in.readVLong();
        }

        private static String resolve(String sql) {
            if (sql.isBlank() || sql.getBytes(StandardCharsets.UTF_8).length > MAX_SQL) {
                throw new IllegalArgumentException("invalid Arrow SQL length");
            }
            try {
                return NativeSql.table(sql);
            } catch (NativeSql.Failure e) {
                throw new IllegalArgumentException("invalid read-only Arrow SQL");
            }
        }

        @Override
        public ActionRequestValidationException validate() {
            return validateNonNullIndex();
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            super.writeTo(out);
            out.writeString(sql);
            out.writeString(table);
            out.writeEnum(operation);
            out.writeString(lease);
            out.writeVLong(sequence);
        }
    }

    public static final class Response extends ActionResponse {
        final ArrowLeases.Page page;

        Response(ArrowLeases.Page page) {
            this.page = page;
        }

        Response(StreamInput in) throws IOException {
            super(in);
            page = new ArrowLeases.Page(in.readString(), in.readByteArray());
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            out.writeString(page.lease());
            out.writeByteArray(page.bytes());
        }
    }

    public static final class Transport extends TransportSingleShardAction<Request, Response> {
        private final IndicesService indices;
        private final ThreadPool pool;
        private final ArrowLeases leases;

        @Inject
        public Transport(
            ThreadPool pool,
            ClusterService cluster,
            TransportService transport,
            ActionFilters filters,
            IndexNameExpressionResolver resolver,
            IndicesService indices,
            ArrowLeases leases
        ) {
            super(Action.INSTANCE.name(), pool, cluster, transport, filters, resolver, Request::new, ThreadPool.Names.SEARCH);
            this.indices = indices;
            this.pool = pool;
            this.leases = leases;
        }

        @Override
        protected boolean resolveIndex(Request request) {
            return true;
        }

        @Override
        protected ShardsIterator shards(ClusterState state, InternalRequest request) {
            return clusterService.operationRouting().getShards(state, request.concreteIndex(), 0, Preference.ONLY_LOCAL.type());
        }

        @Override
        protected ClusterBlockException checkRequestBlock(ClusterState state, InternalRequest request) {
            return state.blocks().indexBlockedException(ClusterBlockLevel.READ, request.concreteIndex());
        }

        @Override
        protected Writeable.Reader<Response> getResponseReader() {
            return Response::new;
        }

        @Override
        protected Response shardOperation(Request request, ShardId id) throws IOException {
            var context = pool.getThreadContext();
            Object subject = context.getTransient("_opendistro_security_user");
            if (!(subject instanceof java.security.Principal user) || user.getName() == null || user.getName().isBlank()) {
                throw new OpenSearchStatusException("authenticated Arrow caller required", RestStatus.FORBIDDEN);
            }
            // Only concrete index names. A different alias must never change the
            // mapping or the authorized resource between consecutive pulls.
            if (!id.getIndexName().equals(request.table) || !request.table.equals(Request.resolve(request.sql))) {
                throw new OpenSearchStatusException("Arrow requires a concrete index", RestStatus.BAD_REQUEST);
            }
            IndexService service = indices.indexServiceSafe(id.getIndex());
            AcceleratedSql.Runner.refuse(request.table, service, clusterService.state());
            IndexShard shard = service.getShard(id.id());
            // Bind the tenant and roles carried by the Security transport as well as the effective principal.
            String identity = context.getHeader("_opendistro_security_user_header");
            String info = user.getName().length() + ":" + user.getName() + java.util.Objects.requireNonNullElse(identity, "");
            // Adaptive DLS selects an evaluation mode for the current request.
            // A filter applied to a SearchRequest cannot constrain a SQL scan.
            String mode = context.getHeader("_opendistro_security_dls_mode");
            if ((mode != null && !"LUCENE_LEVEL".equals(mode))
                || context.getHeader("_opendistro_security_dls_query_filter_applied") != null
                || context.getHeader("_opendistro_security_dls_filter_level_query") != null
                || context.getTransient("_opendistro_security_dls_filter_level_query_t") != null) {
                throw new OpenSearchStatusException("unsupported Arrow document policy", RestStatus.FORBIDDEN);
            }
            var policy = new ArrowLeases.Policy(
                context.getHeader("_opendistro_security_dls_query"),
                context.getHeader("_opendistro_security_fls_fields"),
                context.getHeader("_opendistro_security_masked_fields")
            );
            ArrowLeases.Owner owner = new ArrowLeases.Owner(info, id.getIndex().getUUID(), request.table, request.sql, policy);
            return switch (request.operation) {
                case CHECK -> new Response(new ArrowLeases.Page("", new byte[0]));
                case CLOSE -> {
                    leases.cancel(owner, request.lease);
                    yield new Response(new ArrowLeases.Page("", new byte[0]));
                }
                case NEXT -> await(leases.next(owner, request.lease, request.sequence, context.newRestorableContext(false)));
                case OPEN -> await(leases.open(owner, pool.executor(POOL), (cancelled, pulls) ->
                    AcceleratedSql.Runner.stream(shard, service, request.table, request.sql, cancelled, pulls)));
            };
        }

        private static Response await(CompletableFuture<ArrowLeases.Page> page) throws IOException {
            try {
                return new Response(page.get(60, TimeUnit.SECONDS));
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                throw new IOException("Arrow pull interrupted");
            } catch (TimeoutException e) {
                throw new OpenSearchStatusException("Arrow query timed out", RestStatus.REQUEST_TIMEOUT);
            } catch (ExecutionException e) {
                if (e.getCause() instanceof OpenSearchStatusException status) {
                    throw new OpenSearchStatusException("Arrow query failed", status.status());
                }
                throw new OpenSearchStatusException("Arrow query failed", RestStatus.INTERNAL_SERVER_ERROR);
            }
        }
    }

    public static final class Rest extends BaseRestHandler {
        @Override
        public String getName() {
            return NAME;
        }

        @Override
        public List<Route> routes() {
            return List.of(new Route(RestRequest.Method.POST, PATH));
        }

        @Override
        protected RestChannelConsumer prepareRequest(RestRequest request, NodeClient client) throws IOException {
            Map<String, Object> body;
            try (XContentParser parser = request.contentParser()) {
                body = parser.map();
            }
            if (!(body.get("query") instanceof String sql) || !(body.get("operation") instanceof String operation)) {
                throw new IllegalArgumentException("Arrow needs a query and operation");
            }
            String lease = body.get("lease") instanceof String value ? value : "";
            long sequence = body.get("sequence") instanceof Number number ? number.longValue() : 0;
            if (sequence < 0 || lease.length() > 64) throw new IllegalArgumentException("invalid Arrow cursor");
            Request execute = new Request(sql, Operation.valueOf(operation), lease, sequence);
            return channel -> client.execute(Action.INSTANCE, execute, new RestActionListener<>(channel) {
                @Override
                protected void processResponse(Response result) {
                    BytesRestResponse response = new BytesRestResponse(RestStatus.OK, "application/octet-stream", result.page.bytes());
                    response.addHeader("Cache-Control", "no-store");
                    if (!result.page.lease().isEmpty()) response.addHeader("X-Arrow-Lease", result.page.lease());
                    channel.sendResponse(response);
                }
            });
        }
    }
}
