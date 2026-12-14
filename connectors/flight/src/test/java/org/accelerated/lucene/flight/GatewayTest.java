/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.accelerated.lucene.flight;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.ObjectMapper;
import com.sun.net.httpserver.HttpsConfigurator;
import com.sun.net.httpserver.HttpsServer;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.InetSocketAddress;
import java.net.URI;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.KeyStore;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.atomic.AtomicBoolean;
import javax.net.ssl.KeyManagerFactory;
import javax.net.ssl.SSLContext;
import javax.net.ssl.TrustManagerFactory;
import org.apache.arrow.flight.FlightCallHeaders;
import org.apache.arrow.flight.FlightClient;
import org.apache.arrow.flight.FlightInfo;
import org.apache.arrow.flight.FlightRuntimeException;
import org.apache.arrow.flight.FlightServer;
import org.apache.arrow.flight.FlightStatusCode;
import org.apache.arrow.flight.FlightStream;
import org.apache.arrow.flight.HeaderCallOption;
import org.apache.arrow.flight.Location;
import org.apache.arrow.flight.sql.FlightSqlClient;
import org.apache.arrow.memory.RootAllocator;
import org.apache.arrow.vector.BigIntVector;
import org.apache.arrow.vector.VectorSchemaRoot;
import org.apache.arrow.vector.ipc.ArrowStreamWriter;

/** Real mTLS Flight and HTTPS with a synthetic Security plugin and guarded IPC pages. */
public final class GatewayTest {
    private static final String SQL = "SELECT price FROM t";
    private static final String LEASE = "A".repeat(43);
    private static final ObjectMapper JSON = new ObjectMapper();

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

    private static SSLContext tls(Path p12) throws Exception {
        char[] password = "fixture".toCharArray();
        KeyStore store = KeyStore.getInstance("PKCS12");
        try (InputStream in = Files.newInputStream(p12)) {
            store.load(in, password);
        }
        KeyManagerFactory keys = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm());
        keys.init(store, password);
        TrustManagerFactory trust = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm());
        trust.init(store);
        SSLContext context = SSLContext.getInstance("TLS");
        context.init(keys.getKeyManagers(), trust.getTrustManagers(), null);
        return context;
    }

    @SuppressWarnings("try")
    public static void main(String[] args) throws Exception {
        Path dir = Path.of(args[0]);
        Path cert = dir.resolve("cert.pem");
        Path key = dir.resolve("key.pem");
        SSLContext context = tls(dir.resolve("fixture.p12"));
        SSLContext.setDefault(context);
        HttpsServer upstream = HttpsServer.create(new InetSocketAddress("127.0.0.1", 0), 8);
        upstream.setHttpsConfigurator(new HttpsConfigurator(context));
        upstream.setExecutor(command -> Thread.startVirtualThread(command));
        AtomicBoolean stall = new AtomicBoolean(true);
        var opening = new java.util.concurrent.atomic.AtomicReference<String>();
        var releaseOpening = new java.util.concurrent.CountDownLatch(1);
        var bodyPending = new java.util.concurrent.CountDownLatch(1);
        var releaseBody = new java.util.concurrent.CountDownLatch(1);
        try (RootAllocator memory = new RootAllocator(128L << 20)) {
            List<byte[]> pages = pages(memory);
            AtomicBoolean closed = new AtomicBoolean();
            List<String> received = new java.util.concurrent.CopyOnWriteArrayList<>();
            upstream.createContext("/", exchange -> {
                try (exchange) {
                    String credential = exchange.getRequestHeaders().getFirst("Authorization");
                    if (!"Bearer test-fixture".equals(credential) && !"Bearer different-grant".equals(credential)) {
                        exchange.sendResponseHeaders(401, -1);
                        return;
                    }
                    byte[] response;
                    if (exchange.getRequestURI().getPath().equals("/_plugins/_security/authinfo")) {
                        response = JSON.writeValueAsBytes(java.util.Map.of("user_name", "tester", "user_requested_tenant", "lab"));
                    } else {
                        require(exchange.getRequestURI().getPath().equals("/_plugins/accelerated/sql/arrow"));
                        JsonNode request = JSON.readTree(exchange.getRequestBody());
                        require(request.path("query").asText().equals(SQL));
                        String op = request.path("operation").asText();
                        received.add(op);
                        if (op.equals(opening.get())) {
                            try {
                                releaseOpening.await(15, java.util.concurrent.TimeUnit.SECONDS);
                            } catch (InterruptedException interrupted) {
                                Thread.currentThread().interrupt();
                            }
                            return;
                        }
                        if (op.equals("NEXT") || op.equals("CLOSE")) require(LEASE.equals(request.path("lease").asText()));
                        response = switch (op) {
                            case "OPEN" -> pages.getFirst();
                            case "CHECK" -> new byte[0];
                            case "NEXT" -> pages.get(request.path("sequence").asInt());
                            case "CLOSE" -> {
                                closed.set(true);
                                yield new byte[0];
                            }
                            default -> throw new AssertionError();
                        };
                        exchange.getResponseHeaders().add("X-Arrow-Lease", LEASE);
                    }
                    exchange.sendResponseHeaders(200, response.length);
                    if (response == pages.get(1) && stall.get()) {
                        bodyPending.countDown();
                        try {
                            releaseBody.await(15, java.util.concurrent.TimeUnit.SECONDS);
                        } catch (InterruptedException e) {
                            Thread.currentThread().interrupt();
                            return;
                        }
                    }
                    exchange.getResponseBody().write(response);
                }
            });
            upstream.start();
            URI node = URI.create("https://127.0.0.1:" + upstream.getAddress().getPort());
            try (OpenSearchHost host = new OpenSearchHost(node);
                 QueryProducer producer = new QueryProducer(host, memory);
                 FlightServer server = Gateway.listener(memory, producer, host, "127.0.0.1", 0, cert.toFile(), key.toFile(), cert.toFile()).start();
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
                    releaseOpening.countDown();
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
                // The node sent headers but no batch bytes. Disconnect must
                // release the slot and send CLOSE before the body is unblocked.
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
                    releaseBody.countDown();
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
                    String classes = Path.of(GatewayTest.class.getProtectionDomain().getCodeSource().getLocation().toURI()).toString();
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
        } finally {
            upstream.stop(0);
        }
        System.out.println("Flight SQL mTLS and HTTPS bridge passed");
    }
}
