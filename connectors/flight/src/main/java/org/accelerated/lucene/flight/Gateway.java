/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.accelerated.lucene.flight;

import java.io.File;
import java.io.IOException;
import java.net.URI;
import org.apache.arrow.flight.FlightServer;
import org.apache.arrow.flight.Location;
import org.apache.arrow.memory.RootAllocator;

/** TLS-only listener, isolated from the OpenSearch plugin class loader. */
public final class Gateway {
    private Gateway() {}

    static FlightServer listener(
        RootAllocator memory,
        QueryProducer producer,
        OpenSearchHost host,
        String bind,
        int port,
        File certificate,
        File key,
        File clientCa
    ) throws IOException {
        FlightServer.Builder builder = FlightServer.builder(memory, Location.forGrpcTls(bind, port), producer)
            .useTls(certificate, key)
            .maxInboundMessageSize(1 << 20)
            .setMaxHeaderListSize(32768)
            .middleware(OpenSearchHost.KEY, (info, headers, context) -> host.verify(headers));
        if (clientCa != null) builder.useMTlsClientVerification(clientCa);
        return builder.build();
    }

    @SuppressWarnings("try")
    public static void main(String[] args) throws Exception {
        if (args.length < 3 || args.length > 6) {
            throw new IllegalArgumentException("Usage: Gateway HTTPS_NODE CERT_CHAIN_PEM KEY_PEM [BIND [PORT [CLIENT_CA_PEM]]]");
        }
        String bind = args.length > 3 ? args[3] : "127.0.0.1";
        int port = args.length > 4 ? Integer.parseInt(args[4]) : 32010;
        File clientCa = args.length > 5 ? new File(args[5]) : null;
        try (RootAllocator memory = new RootAllocator(2L << 30);
             OpenSearchHost host = new OpenSearchHost(URI.create(args[0]), System.getenv().getOrDefault("FLIGHT_TABLES", ""));
             QueryProducer producer = new QueryProducer(host, memory);
             FlightServer server = listener(memory, producer, host, bind, port, new File(args[1]), new File(args[2]), clientCa).start()) {
            Thread shutdown = new Thread(() -> {
                server.shutdown();
                producer.close();
            }, "flight-shutdown");
            Runtime.getRuntime().addShutdownHook(shutdown);
            System.out.println("Flight SQL listening on " + bind + ":" + server.getPort());
            var serverBeans = java.lang.management.ManagementFactory.getPlatformMBeanServer();
            var name = new javax.management.ObjectName("org.accelerated.lucene.flight:type=FlightMetrics");
            serverBeans.registerMBean(producer, name);
            try {
                server.awaitTermination();
            } finally {
                serverBeans.unregisterMBean(name);
            }
        }
    }
}
