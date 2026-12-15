/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.accelerated.lucene.flight;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.atomic.AtomicBoolean;
import org.apache.arrow.flight.FlightCallHeaders;
import org.apache.arrow.flight.FlightClient;
import org.apache.arrow.flight.FlightInfo;
import org.apache.arrow.flight.FlightRuntimeException;
import org.apache.arrow.flight.FlightStatusCode;
import org.apache.arrow.flight.FlightStream;
import org.apache.arrow.flight.HeaderCallOption;
import org.apache.arrow.flight.Location;
import org.apache.arrow.flight.sql.FlightSqlClient;
import org.apache.arrow.memory.RootAllocator;
import org.apache.arrow.vector.BigIntVector;
import org.apache.arrow.vector.VectorSchemaRoot;
import org.apache.arrow.vector.ipc.ArrowStreamWriter;

/** Real mTLS Flight with a synthetic node session and guarded IPC pages. */
public final class NodeServiceTest {
    private static final String SQL = "SELECT price FROM t";
    private static final String LEASE = "A".repeat(43);

    private static void require(boolean ok) {
        if (!ok) throw new AssertionError();
    }

    private static List<byte[]> pages(RootAllocator memory) throws IOException {
        List<byte[]> pages = new ArrayList<>();
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (BigIntVector v = new BigIntVector("price", memory);
             VectorSchemaRoot root = VectorSchemaRoot.of(v);
             ArrowStreamWriter writer = new ArrowStreamWriter(root, null, bytes)) {
            writer.start();
            pages.add(bytes.toByteArray());
            bytes.reset();
            v.allocateNew(1);
            v.set(0, 9000000001L);
            root.setRowCount(1);
            writer.writeBatch();
            pages.add(bytes.toByteArray());
            bytes.reset();
            writer.end();
            pages.add(bytes.toByteArray());
        }
        return pages;
    }

    @SuppressWarnings("try")
    private record Server(io.grpc.Server delegate) implements AutoCloseable {
        int getPort() { return delegate.getPort(); }
        @Override public void close() throws InterruptedException {
            delegate.shutdownNow().awaitTermination(10, java.util.concurrent.TimeUnit.SECONDS);
        }
    }

    private static Server listen(RootAllocator memory, QueryProducer producer, Path cert, Path key,
                                 java.util.function.Function<String, NodeSession> sessions) throws IOException {
        var tls = io.grpc.netty.GrpcSslContexts.forServer(cert.toFile(), key.toFile()).trustManager(cert.toFile())
            .clientAuth(io.netty.handler.ssl.ClientAuth.REQUIRE).build();
        var interceptor = new io.grpc.ServerInterceptor() {
            @Override
            public <Q, R> io.grpc.ServerCall.Listener<Q> interceptCall(io.grpc.ServerCall<Q, R> call,
                    io.grpc.Metadata headers, io.grpc.ServerCallHandler<Q, R> next) {
                String credential = headers.get(io.grpc.Metadata.Key.of("authorization", io.grpc.Metadata.ASCII_STRING_MARSHALLER));
                if (credential == null) {
                    call.close(io.grpc.Status.UNAUTHENTICATED, new io.grpc.Metadata());
                    return new io.grpc.ServerCall.Listener<>() {};
                }
                var context = io.grpc.Context.current().withValue(NodeSession.CURRENT, sessions.apply(credential));
                return io.grpc.Contexts.interceptCall(context, call, headers, next);
            }
        };
        var binding = org.apache.arrow.flight.NodeBinding.bind(memory, producer, java.util.concurrent.ForkJoinPool.commonPool());
        return new Server(io.grpc.netty.NettyServerBuilder.forAddress(new java.net.InetSocketAddress("127.0.0.1", 0))
            .sslContext(tls).addService(io.grpc.ServerInterceptors.intercept(binding, interceptor)).build().start());
    }

    private static void cancelledOpen(boolean completeDuringCancellation) throws IOException {
        var response = new java.util.concurrent.CompletableFuture<NodeSession.Page>();
        var first = new NodeSession.Page(LEASE, new byte[] {1});
        var started = new AtomicBoolean();
        var closes = new java.util.concurrent.atomic.AtomicInteger();
        NodeSession session = new NodeSession() {
            @Override public String principal() { return "tester"; }
            @Override public String scope() { return "default"; }
            @Override public String grant() { return "test"; }
            @Override public java.util.concurrent.CompletableFuture<Page> execute(String sql, String op, String lease, long sequence) {
                if (op.equals("OPEN")) {
                    started.set(true);
                    return response;
                }
                if (op.equals("CLOSE")) {
                    require(LEASE.equals(lease));
                    closes.incrementAndGet();
                }
                return java.util.concurrent.CompletableFuture.completedFuture(new Page("", new byte[0]));
            }
        };
        var context = io.grpc.Context.current().withValue(NodeSession.CURRENT, session);
        var previous = context.attach();
        try {
            var budget = new QueryProducer.Budget(System.nanoTime(), () -> {
                if (!started.get()) return false;
                if (completeDuringCancellation) response.complete(first);
                return true;
            });
            new OpenSearchHost(List.of()).open(null, SQL, budget);
            throw new AssertionError("cancelled OPEN delivered a lease");
        } catch (FlightRuntimeException e) {
            require(e.status().code() == FlightStatusCode.CANCELLED);
            if (!completeDuringCancellation) response.complete(first);
            require(closes.get() == 1);
        } finally {
            context.detach(previous);
        }
    }

    @SuppressWarnings("try")
    public static void main(String[] args) throws Exception {
        cancelledOpen(true);
        cancelledOpen(false);
        Path dir = Path.of(args[0]);
        Path cert = dir.resolve("cert.pem");
        Path key = dir.resolve("key.pem");
        AtomicBoolean stall = new AtomicBoolean(true);
        var opening = new java.util.concurrent.atomic.AtomicReference<String>();
        var bodyPending = new java.util.concurrent.CountDownLatch(1);
        try (RootAllocator memory = new RootAllocator(128L << 20)) {
            List<byte[]> pages = pages(memory);
            AtomicBoolean closed = new AtomicBoolean();
            List<String> received = new java.util.concurrent.CopyOnWriteArrayList<>();
            java.util.function.Function<String, NodeSession> sessions = credential -> new NodeSession() {
                @Override public String principal() { return "tester"; }
                @Override public String scope() { return "default"; }
                @Override public String grant() { return credential; }
                @Override public java.util.concurrent.CompletableFuture<Page> execute(String sql, String op, String lease, long sequence) {
                    require(SQL.equals(sql));
                    received.add(op);
                    if (op.equals(opening.get())) return new java.util.concurrent.CompletableFuture<>();
                    if (op.equals("NEXT") || op.equals("CLOSE")) require(LEASE.equals(lease));
                    if (op.equals("NEXT") && stall.get()) {
                        bodyPending.countDown();
                        return new java.util.concurrent.CompletableFuture<>();
                    }
                    byte[] response = switch (op) {
                        case "OPEN" -> pages.getFirst();
                        case "CHECK" -> new byte[0];
                        case "NEXT" -> pages.get(Math.toIntExact(sequence));
                        case "CLOSE" -> {
                            closed.set(true);
                            yield new byte[0];
                        }
                        default -> throw new AssertionError();
                    };
                    return java.util.concurrent.CompletableFuture.completedFuture(new Page(LEASE, response));
                }
            };
            try (QueryProducer producer = new QueryProducer(new OpenSearchHost(List.of()), memory);
                 Server server = listen(memory, producer, cert, key, sessions);
                 InputStream ca = Files.newInputStream(cert);
                 InputStream chain = Files.newInputStream(cert);
                 InputStream privateKey = Files.newInputStream(key);
                 FlightSqlClient client = new FlightSqlClient(FlightClient.builder(memory, Location.forGrpcTls("127.0.0.1", server.getPort()))
                     .trustedCertificates(ca).clientCertificate(chain, privateKey).build())) {
                try {
                    client.execute(SQL);
                    throw new AssertionError("missing identity was accepted");
                } catch (FlightRuntimeException e) {
                    if (e.status().code() != FlightStatusCode.UNAUTHENTICATED) throw e;
                }
                FlightCallHeaders headers = new FlightCallHeaders();
                headers.insert("authorization", "Bearer test-fixture");
                HeaderCallOption auth = new HeaderCallOption(headers);
                try {
                    for (String step : List.of("CHECK", "OPEN")) {
                        opening.set(step);
                        try {
                            client.execute(SQL, auth, org.apache.arrow.flight.CallOptions.timeout(2, java.util.concurrent.TimeUnit.SECONDS));
                            throw new AssertionError("expected deadline during " + step);
                        } catch (FlightRuntimeException e) {
                            if (e.status().code() != FlightStatusCode.TIMED_OUT) throw e;
                        }
                        for (int i = 0; i < 100 && producer.getActiveLeases() != 0; i++) Thread.sleep(25);
                        require(producer.getActiveLeases() == 0);
                        require(received.equals(step.equals("CHECK") ? List.of("CHECK") : List.of("CHECK", "OPEN")));
                        received.clear();
                    }
                } finally {
                    opening.set(null);
                }
                FlightInfo bound = client.execute(SQL, auth);
                FlightCallHeaders changed = new FlightCallHeaders();
                changed.insert("authorization", "Bearer different-grant");
                try (FlightStream stream = client.getStream(bound.getEndpoints().getFirst().getTicket(), new HeaderCallOption(changed))) {
                    stream.getSchema();
                    throw new AssertionError("schema returned under another grant for the same principal");
                } catch (FlightRuntimeException e) {
                    if (e.status().code() != FlightStatusCode.UNAUTHORIZED) throw e;
                }
                for (int i = 0; i < 100 && !closed.get(); i++) Thread.sleep(20);
                require(received.equals(List.of("CHECK", "OPEN", "CLOSE")));
                received.clear();
                closed.set(false);
                // The node has a pending pull. Disconnect must
                // release the slot and send CLOSE while it is pending.
                FlightInfo waiting = client.execute(SQL, auth);
                try (FlightStream stream = client.getStream(waiting.getEndpoints().getFirst().getTicket(), auth)) {
                    require(bodyPending.await(5, java.util.concurrent.TimeUnit.SECONDS));
                    stream.cancel("test disconnect", null);
                    for (int i = 0; i < 100 && (!closed.get() || producer.getActiveLeases() != 0); i++) {
                        Thread.sleep(25);
                    }
                    if (!closed.get() || producer.getActiveLeases() != 0) {
                        throw new AssertionError("disconnect operations " + received + ", active leases " + producer.getActiveLeases());
                    }
                } finally {
                    stall.set(false);
                }
                require(received.equals(List.of("CHECK", "OPEN", "CHECK", "NEXT", "CLOSE")));
                received.clear();
                closed.set(false);
                FlightInfo info = client.execute(SQL, auth);
                try (FlightStream stream = client.getStream(info.getEndpoints().getFirst().getTicket(), auth)) {
                    require(stream.next());
                    require(((BigIntVector) stream.getRoot().getVector("price")).get(0) == 9000000001L);
                    require(!stream.next());
                }
                require(received.equals(List.of("CHECK", "OPEN", "CHECK", "NEXT", "NEXT", "CLOSE")));
                if (args.length == 3) {
                    received.clear();
                    closed.set(false);
                    String classes = Path.of(NodeServiceTest.class.getProtectionDomain().getCodeSource().getLocation().toURI()).toString();
                    Process child = new ProcessBuilder(
                        Path.of(System.getProperty("java.home"), "bin", "java").toString(),
                        "-Xmx256m", "-XX:ActiveProcessorCount=2", "--add-opens=java.base/java.nio=ALL-UNNAMED",
                        "--sun-misc-unsafe-memory-access=allow", "-Dio.netty.tryUnsafe=true", "--enable-native-access=ALL-UNNAMED",
                        "-cp", classes + java.io.File.pathSeparator + args[2], JdbcClientTest.class.getName(),
                        Integer.toString(server.getPort()), dir.toString()
                    ).inheritIO().start();
                    if (!child.waitFor(60, java.util.concurrent.TimeUnit.SECONDS)) {
                        child.destroyForcibly();
                        throw new AssertionError("JDBC client timed out");
                    }
                    require(child.exitValue() == 0);
                    require(closed.get());
                    require(received.contains("NEXT"));
                }
                if (args.length >= 2) {
                    received.clear();
                    closed.set(false);
                    Process child = new ProcessBuilder(args[1], "connectors/flight/check_adbc.py",
                        Integer.toString(server.getPort()), dir.toString()).inheritIO().start();
                    if (!child.waitFor(90, java.util.concurrent.TimeUnit.SECONDS)) {
                        child.destroyForcibly();
                        throw new AssertionError("ADBC client timed out");
                    }
                    require(child.exitValue() == 0);
                }
            }
            require(closed.get());
            // The ADBC driver prepares once, then executes on a fresh snapshot.
            List<String> expected = args.length >= 2
                ? List.of("CHECK", "OPEN", "CLOSE", "CHECK", "OPEN", "CHECK", "NEXT", "NEXT", "CLOSE")
                : List.of("CHECK", "OPEN", "CHECK", "NEXT", "NEXT", "CLOSE");
            if (!received.equals(expected)) throw new AssertionError(received);

        }
        System.out.println("Flight SQL mTLS node binding passed");
    }
}
