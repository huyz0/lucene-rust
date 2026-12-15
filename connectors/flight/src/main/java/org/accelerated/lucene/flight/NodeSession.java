/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.accelerated.lucene.flight;

import io.grpc.BindableService;
import io.grpc.Context;
import java.util.concurrent.CompletableFuture;

/** The only application types shared between OpenSearch and the private Arrow runtime. */
public interface NodeSession {
    Context.Key<NodeSession> CURRENT = Context.key("accelerated-flight-session");

    record Page(String lease, byte[] data) {}

    interface Service extends BindableService, AutoCloseable {
        java.util.Map<String, Long> stats();
        @Override void close();
    }

    String principal();
    String scope();
    String grant();
    CompletableFuture<Page> execute(String sql, String operation, String lease, long sequence);
}
