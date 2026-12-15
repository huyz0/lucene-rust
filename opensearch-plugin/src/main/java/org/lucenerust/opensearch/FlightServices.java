/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import io.grpc.BindableService;
import io.grpc.Context;
import io.grpc.Contexts;
import io.grpc.Metadata;
import io.grpc.ServerCall;
import io.grpc.ServerCallHandler;
import io.grpc.ServerInterceptor;
import io.grpc.ServerInterceptors;
import io.grpc.Status;
import java.security.MessageDigest;
import java.security.Principal;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.function.Supplier;
import org.accelerated.lucene.flight.NodeSession;
import org.opensearch.ExceptionsHelper;
import org.opensearch.common.settings.Settings;
import org.opensearch.common.util.concurrent.ThreadContext;
import org.opensearch.core.action.ActionListener;
import org.opensearch.threadpool.ThreadPool;
import org.opensearch.transport.client.Client;
import org.opensearch.transport.grpc.spi.GrpcServiceFactory;

/** Bind Arrow to the node's secure transport. The Security interceptor runs before our service interceptor. */
public final class FlightServices implements GrpcServiceFactory, ServerInterceptor {
    private final AcceleratedSearchPlugin plugin;
    private Client client;
    private ThreadContext context;
    private Settings settings;

    public FlightServices(AcceleratedSearchPlugin plugin) {
        this.plugin = plugin;
    }

    @Override public String plugin() { return "accelerated-search"; }
    @Override public FlightServices initClient(Client value) { client = value; return this; }
    @Override public FlightServices initThreadPool(ThreadPool value) { context = value.getThreadContext(); return this; }
    @Override public FlightServices initSettings(Settings value) { settings = value; return this; }

    @Override
    public List<BindableService> build() {
        if (!AcceleratedArrow.ENABLED.get(settings)) return List.of();
        var service = plugin.flight.service();
        return List.of(() -> ServerInterceptors.intercept(service, this));
    }

    @Override
    public <Q, R> ServerCall.Listener<Q> interceptCall(ServerCall<Q, R> call, Metadata headers, ServerCallHandler<Q, R> next) {
        var key = Metadata.Key.of("authorization", Metadata.ASCII_STRING_MARSHALLER);
        String credential = headers.get(key);
        Object subject = context.getTransient("_opendistro_security_user");
        if (!(subject instanceof Principal user) || user.getName() == null || user.getName().isBlank()
            || call.getAttributes().get(io.grpc.Grpc.TRANSPORT_ATTR_SSL_SESSION) == null
            || credential == null || credential.length() > 16384 || !credential.matches("(?i)(Bearer|Basic) [!-~]+")
            || java.util.stream.StreamSupport.stream(headers.getAll(key).spliterator(), false).count() != 1) {
            call.close(Status.UNAUTHENTICATED, new Metadata());
            return new ServerCall.Listener<>() {};
        }
        try {
            // Bind prepared reads and tickets to the same grant and tenant without storing a bearer token as a map key.
            var digest = MessageDigest.getInstance("SHA-256");
            String tenant = headers.get(Metadata.Key.of("securitytenant", Metadata.ASCII_STRING_MARSHALLER));
            String grant = java.util.HexFormat.of().formatHex(digest.digest(credential.getBytes(java.nio.charset.StandardCharsets.US_ASCII)));
            String scope = tenant == null || tenant.isBlank() ? "default" : "tenant/" + tenant;
            var session = new Session(user.getName(), scope, grant, client, context.newRestorableContext(false));
            return Contexts.interceptCall(Context.current().withValue(NodeSession.CURRENT, session), call, headers, next);
        } catch (java.security.NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    private record Session(String principal, String scope, String grant, Client client, Supplier<ThreadContext.StoredContext> restore)
        implements NodeSession {
        @Override
        @SuppressWarnings("try")
        public CompletableFuture<Page> execute(String sql, String operation, String lease, long sequence) {
            CompletableFuture<Page> result = new CompletableFuture<>();
            try (var ignored = restore.get()) {
                var request = new AcceleratedArrow.Request(sql, AcceleratedArrow.Operation.valueOf(operation), lease, sequence);
                client.execute(AcceleratedArrow.Action.INSTANCE, request, ActionListener.wrap(response -> {
                    var page = response.page;
                    if (!result.complete(new Page(page.lease(), page.bytes())) && operation.equals("OPEN")) {
                        execute(sql, "CLOSE", page.lease(), 0);
                    }
                }, failure -> refuse(result, failure)));
            } catch (Exception failure) {
                refuse(result, failure);
            }
            return result;
        }

        private static void refuse(CompletableFuture<Page> result, Exception failure) {
            var status = switch (ExceptionsHelper.status(failure).getStatus()) {
                case 400 -> Status.INVALID_ARGUMENT;
                case 401 -> Status.UNAUTHENTICATED;
                case 403 -> Status.PERMISSION_DENIED;
                case 404 -> Status.NOT_FOUND;
                case 408 -> Status.DEADLINE_EXCEEDED;
                case 429 -> Status.RESOURCE_EXHAUSTED;
                default -> Status.UNAVAILABLE;
            };
            result.completeExceptionally(status.asRuntimeException());
        }
    }
}
