/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.accelerated.lucene.flight;

import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import org.apache.arrow.flight.FlightCallHeaders;
import org.apache.arrow.flight.FlightClient;
import org.apache.arrow.flight.HeaderCallOption;
import org.apache.arrow.flight.Location;
import org.apache.arrow.flight.sql.FlightSqlClient;
import org.apache.arrow.memory.RootAllocator;
import org.apache.arrow.vector.types.pojo.Schema;

/** Checks the disposable OpenSearch fixture from an independent client JVM. */
@SuppressWarnings("try")
public final class ManagedClientTest {
    public static void main(String[] args) throws Exception {
        var headers = new FlightCallHeaders();
        headers.insert("authorization", new java.io.BufferedReader(new java.io.InputStreamReader(System.in, java.nio.charset.StandardCharsets.US_ASCII)).readLine());
        var auth = new HeaderCallOption(headers);
        var location = Location.forGrpcTls("127.0.0.1", Integer.parseInt(args[0]));
        try (var memory = new RootAllocator(128L << 20);
             var ca = Files.newInputStream(Path.of(args[1]));
             var cert = Files.newInputStream(Path.of(args[1]));
             var key = Files.newInputStream(Path.of(args[2]));
             var client = new FlightSqlClient(FlightClient.builder(memory, location)
                 .trustedCertificates(ca).clientCertificate(cert, key).build())) {
            var info = client.getTables(null, null, "flight%", List.of("TABLE"), true, auth);
            List<String> names = new ArrayList<>();
            try (var stream = client.getStream(info.getEndpoints().getFirst().getTicket(), auth)) {
                while (stream.next()) {
                    var root = stream.getRoot();
                    for (int i = 0; i < root.getRowCount(); i++) {
                        names.add(root.getVector("table_name").getObject(i).toString());
                        byte[] bytes = (byte[]) root.getVector("table_schema").getObject(i);
                        var schema = Schema.deserializeMessage(ByteBuffer.wrap(bytes));
                        if (schema.findField("price") == null || schema.getFields().stream().anyMatch(field -> field.getName().equals("private_value"))) {
                            throw new AssertionError("unexpected field visibility");
                        }
                    }
                }
            }
            if (!names.equals(List.of("flight_java", "flight_native", "flight_plain"))) {
                throw new AssertionError("unexpected visible tables");
            }
            for (String table : names) {
                List<Long> prices = new ArrayList<>();
                var statement = client.prepare("SELECT price FROM " + table + " ORDER BY price", auth);
                try (var stream = client.getStream(statement.execute(auth).getEndpoints().getFirst().getTicket(), auth)) {
                    while (stream.next()) {
                        var root = stream.getRoot();
                        for (int i = 0; i < root.getRowCount(); i++) prices.add((Long) root.getVector(0).getObject(i));
                    }
                } finally {
                    statement.close(auth);
                }
                if (!prices.equals(List.of(100L, 102L))) throw new AssertionError("incorrect visible prices");
            }
        }
        System.out.println("Java Flight SQL authorized metadata and prepared reads passed");
    }
}
