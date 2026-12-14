/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.accelerated.lucene.flight;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.ObjectMapper;
import java.io.IOException;
import java.io.InputStream;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;
import java.util.Arrays;
import java.util.Map;
import java.util.concurrent.CancellationException;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.concurrent.atomic.AtomicBoolean;
import org.apache.arrow.flight.CallHeaders;
import org.apache.arrow.flight.CallStatus;
import org.apache.arrow.flight.FlightProducer.CallContext;
import org.apache.arrow.flight.FlightRuntimeException;
import org.apache.arrow.flight.FlightServerMiddleware;

/** Delegates both identity and index authorization to one TLS-verified OpenSearch node. */
public final class OpenSearchHost implements QueryProducer.Host, AutoCloseable {
    static final FlightServerMiddleware.Key<Credentials> KEY = FlightServerMiddleware.Key.of("opensearch");
    private static final String ACTION = "/_plugins/accelerated/sql/arrow";
    private static final ObjectMapper JSON = new ObjectMapper();
    private static final int MAX_PAGE = 8 << 20;
    private final URI node;
    private final HttpClient client;

    private final java.util.List<String> tables;

    public OpenSearchHost(URI node) {
        this(node, "");
    }

    @Override
    public java.util.List<String> candidates(CallContext context) {
        credentials(context);
        return tables;
    }

    public OpenSearchHost(URI node, String candidates) {
        tables = Arrays.stream(candidates.split(",")).map(String::strip).filter(s -> !s.isEmpty()).distinct().sorted().toList();
        if (tables.size() > 128 || tables.stream().anyMatch(s -> s.length() > 255)) {
            throw new IllegalArgumentException("Flight discovery accepts at most 128 index names of up to 255 characters");
        }
        if (!"https".equals(node.getScheme()) || node.getHost() == null || node.getUserInfo() != null ||
            node.getQuery() != null || node.getFragment() != null || !node.getPath().matches("/?")) {
            throw new IllegalArgumentException("expected one HTTPS OpenSearch origin");
        }
        this.node = node;
        this.client = HttpClient.newBuilder().followRedirects(HttpClient.Redirect.NEVER)
            .connectTimeout(Duration.ofSeconds(5)).version(HttpClient.Version.HTTP_1_1).build();
    }

    static final class Credentials implements FlightServerMiddleware {
        final String authorization;
        final QueryProducer.Identity identity;

        Credentials(String authorization, QueryProducer.Identity identity) {
            this.authorization = authorization;
            this.identity = identity;
        }

        @Override public void onBeforeSendingHeaders(CallHeaders headers) {}
        @Override public void onCallCompleted(CallStatus status) {}
        @Override public void onCallErrored(Throwable error) {}
    }

    Credentials verify(CallHeaders headers) {
        String value = headers.get("authorization");
        if (value == null || value.length() > 16384 || !value.matches("(?i)(Bearer|Basic) [!-~]+")) {
            throw CallStatus.UNAUTHENTICATED.toRuntimeException();
        }
        var values = headers.getAll("authorization").iterator();
        if (!values.hasNext() || !value.equals(values.next()) || values.hasNext()) {
            throw CallStatus.UNAUTHENTICATED.toRuntimeException();
        }
        try {
            HttpRequest req = request("/_plugins/_security/authinfo", value).GET().build();
            JsonNode user = JSON.readTree(send(req, 65536).data());
            String name = user.path("user_name").asText("");
            String tenant = user.path("user_requested_tenant").asText("");
            return new Credentials(value, new QueryProducer.Identity(tenant.isBlank() ? "default" : "tenant/" + tenant, name));
        } catch (IOException e) {
            throw CallStatus.UNAVAILABLE.withDescription("Identity service unavailable").toRuntimeException();
        }
    }

    private static Credentials credentials(CallContext context) {
        Credentials c = context.getMiddleware(KEY);
        if (c == null) throw CallStatus.UNAUTHENTICATED.toRuntimeException();
        return c;
    }

    @Override
    public QueryProducer.Identity authenticate(CallContext context) {
        return credentials(context).identity;
    }

    @Override
    public void redeem(CallContext context, String sql, InputStream input, QueryProducer.Budget budget) throws IOException {
        Credentials current = credentials(context);
        if (!(input instanceof RemoteStream stream) || !stream.caller.identity.equals(current.identity)
            || !stream.caller.authorization.equals(current.authorization) || !stream.sql.equals(sql)) {
            throw CallStatus.UNAUTHORIZED.toRuntimeException();
        }
        page(current, sql, "CHECK", "", 0, stream, budget);
        // Consume no rows yet. Require one fresh, lease-bound NEXT under the current
        // policy before Flight can publish the schema already cached by GetFlightInfo.
        if (stream.offset != stream.data.length || !stream.availablePage(budget)) {
            throw new IOException("Invalid schema boundary");
        }
    }

    @Override
    public InputStream open(CallContext context, String sql, QueryProducer.Budget budget) throws IOException {
        Credentials caller = credentials(context);
        page(caller, sql, "CHECK", "", 0, null, budget);
        Page first = page(caller, sql, "OPEN", "", 0, null, budget);
        if (!first.lease().matches("[A-Za-z0-9_-]{43}") || first.data().length == 0) {
            throw new IOException("Missing Arrow lease or schema");
        }
        return new RemoteStream(caller, sql, first);
    }

    private HttpRequest.Builder request(String path, String auth) {
        return HttpRequest.newBuilder(node.resolve(path)).timeout(Duration.ofSeconds(60)).header("Authorization", auth);
    }

    private Page page(Credentials caller, String sql, String operation, String lease, long sequence,
                      RemoteStream owner, QueryProducer.Budget budget)
        throws IOException {
        byte[] body = JSON.writeValueAsBytes(Map.of("query", sql, "operation", operation, "lease", lease, "sequence", sequence));
        HttpRequest req = request(ACTION, caller.authorization)
            .timeout(budget == null ? Duration.ofSeconds(operation.equals("CLOSE") ? 5 : 60) : budget.remaining())
            .header("Content-Type", "application/json")
            .POST(HttpRequest.BodyPublishers.ofByteArray(body)).build();
        return send(req, MAX_PAGE, owner, budget);
    }

    private record Page(String lease, byte[] data) {}

    private Page send(HttpRequest req, int max) throws IOException {
        return send(req, max, null, null);
    }

    private Page send(HttpRequest req, int max, RemoteStream owner, QueryProducer.Budget budget) throws IOException {
        // Bound both the bytes and the time spent receiving a response body.
        // Returning an InputStream after the headers would leave body reads unbounded in time.
        var handler = HttpResponse.BodyHandlers.limiting(HttpResponse.BodyHandlers.ofByteArray(), max);
        var pending = client.sendAsync(req, handler);
        try {
            if (owner != null) {
                owner.inFlight = pending;
                if (owner.closed.get()) throw CallStatus.CANCELLED.toRuntimeException();
            }
            while (budget != null && !pending.isDone()) {
                long nanos = Math.min(TimeUnit.MILLISECONDS.toNanos(100), budget.remaining().toNanos());
                try {
                    pending.get(nanos, TimeUnit.NANOSECONDS);
                } catch (TimeoutException waiting) {
                    // Check the caller again while the response body is pending.
                }
            }
            var response = pending.get(req.timeout().orElseThrow().toNanos(), TimeUnit.NANOSECONDS);
            switch (response.statusCode()) {
                case 200 -> { }
                case 400 -> throw CallStatus.INVALID_ARGUMENT.withDescription("Query refused").toRuntimeException();
                case 401 -> throw CallStatus.UNAUTHENTICATED.toRuntimeException();
                case 403 -> throw CallStatus.UNAUTHORIZED.toRuntimeException();
                case 404 -> throw CallStatus.NOT_FOUND.toRuntimeException();
                case 408 -> throw CallStatus.TIMED_OUT.toRuntimeException();
                case 429 -> throw CallStatus.RESOURCE_EXHAUSTED.toRuntimeException();
                default -> throw CallStatus.UNAVAILABLE.toRuntimeException();
            }
            return new Page(response.headers().firstValue("X-Arrow-Lease").orElse(""), response.body());
        } catch (ExecutionException e) {
            if (e.getCause() instanceof java.net.http.HttpTimeoutException) throw CallStatus.TIMED_OUT.toRuntimeException();
            throw new IOException("Upstream request failed", e.getCause());
        } catch (TimeoutException e) {
            throw CallStatus.TIMED_OUT.toRuntimeException();
        } catch (CancellationException e) {
            throw CallStatus.CANCELLED.toRuntimeException();
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw CallStatus.CANCELLED.toRuntimeException();
        } finally {
            if (owner != null) owner.inFlight = null;
            if (!pending.isDone()) pending.cancel(true);
        }
    }

    private final class RemoteStream extends InputStream {
        private final Credentials caller;
        private final String sql;
        private final String lease;
        private final AtomicBoolean closed = new AtomicBoolean();
        private byte[] data;
        private int offset;
        private long sequence = 1;
        private boolean end;
        private volatile CompletableFuture<?> inFlight;

        RemoteStream(Credentials caller, String sql, Page first) {
            this.caller = caller;
            this.sql = sql;
            this.lease = first.lease();
            this.data = first.data();
        }

        @Override
        public int read() throws IOException {
            return availablePage(null) ? Byte.toUnsignedInt(data[offset++]) : -1;
        }

        @Override
        public int read(byte[] dest, int start, int length) throws IOException {
            java.util.Objects.checkFromIndexSize(start, length, dest.length);
            if (length == 0) return 0;
            if (!availablePage(null)) return -1;
            int n = Math.min(length, data.length - offset);
            System.arraycopy(data, offset, dest, start, n);
            offset += n;
            return n;
        }

        private boolean availablePage(QueryProducer.Budget budget) throws IOException {
            if (closed.get()) throw new IOException("Closed Arrow stream");
            if (offset < data.length) return true;
            if (end) return false;
            Page next = page(caller, sql, "NEXT", lease, sequence++, this, budget);
            if (closed.get() || !lease.equals(next.lease()) || next.data().length == 0) {
                throw new IOException("Incomplete Arrow stream");
            }
            data = next.data();
            offset = 0;
            // The host sends the IPC end marker as a separate, guarded fragment.
            end = data.length == 8 && Arrays.equals(data, new byte[] {-1, -1, -1, -1, 0, 0, 0, 0});
            return true;
        }

        @Override
        public void close() throws IOException {
            if (closed.compareAndSet(false, true)) {
                var pending = inFlight;
                if (pending != null) pending.cancel(true);
                try {
                    page(caller, sql, "CLOSE", lease, 0, null, null);
                } catch (FlightRuntimeException e) {
                    throw new IOException("Could not close Arrow lease", e);
                }
            }
        }
    }

    @Override public void close() {
        client.close();
    }
}
