/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.accelerated.lucene.flight;

import java.nio.file.Path;
import java.sql.DriverManager;
import java.util.Properties;

/** Launched by NodeServiceTest with only the standalone JDBC driver on the classpath. */
public final class JdbcClientTest {
    public static void main(String[] args) throws Exception {
        Path directory = Path.of(args[1]);
        Properties options = new Properties();
        options.setProperty("token", "test-fixture");
        options.setProperty("tlsRootCerts", directory.resolve("cert.pem").toString());
        options.setProperty("clientCertificate", directory.resolve("cert.pem").toString());
        options.setProperty("clientKey", directory.resolve("key.pem").toString());
        Class.forName("org.apache.arrow.driver.jdbc.ArrowFlightJdbcDriver");
        String url = "jdbc:arrow-flight-sql://127.0.0.1:" + Integer.parseInt(args[0]);
        try (var connection = DriverManager.getConnection(url, options);
             var statement = connection.prepareStatement("SELECT price FROM t");
             var rows = statement.executeQuery()) {
            if (!rows.next() || rows.getLong(1) != 9000000001L || rows.wasNull() || rows.next()) {
                throw new AssertionError("unexpected JDBC row");
            }
        }
        System.out.println("Flight SQL JDBC prepared read passed");
    }
}
