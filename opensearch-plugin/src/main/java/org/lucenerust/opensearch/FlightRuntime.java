/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.io.IOException;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.accelerated.lucene.flight.NodeSession;

/** Share gRPC with transport-grpc, isolate Arrow protobuf 4 from the node's protobuf 3. */
final class FlightRuntime extends URLClassLoader {
    private NodeSession.Service service;
    final ArrowLeases leases;

    static FlightRuntime create(org.opensearch.common.settings.Settings settings, boolean security, Path pluginDir) {
        if (!AcceleratedArrow.ENABLED.get(settings)) return null;
        if (!security || settings.getAsBoolean("plugins.security.disabled", false)
            || settings.getAsBoolean("plugins.security.ssl_only", false)) {
            throw new IllegalArgumentException("Arrow SQL requires the Security plugin with authentication enabled");
        }
        var transports = settings.getAsList("aux.transport.types");
        if (!transports.contains("secure-transport-grpc") || transports.contains("transport-grpc")) {
            throw new IllegalArgumentException("Arrow SQL requires secure-transport-grpc without plaintext gRPC");
        }
        Path directory = pluginDir.resolve("flight");
        if (!Files.isDirectory(directory)) throw new IllegalStateException("Flight SQL requires the plugin built with -Pflight");
        try {
            return new FlightRuntime(directory, AcceleratedArrow.TABLES.get(settings));
        } catch (IOException | ReflectiveOperationException e) {
            throw new IllegalStateException("Could not initialize Flight SQL", e);
        }
    }

    void shutdown(NativeReaders readers) {
        try {
            close();
        } catch (IOException | RuntimeException e) {
            org.apache.logging.log4j.LogManager.getLogger(FlightRuntime.class).warn("Could not close Flight SQL runtime", e);
        } finally {
            leases.closeAfterDrain(readers::closeAll, java.util.concurrent.TimeUnit.SECONDS.toNanos(5));
        }
    }

    FlightRuntime(Path directory, List<String> tables) throws IOException, ReflectiveOperationException {
        super(jars(directory), ClassLoader.getPlatformClassLoader());
        try {
            service = (NodeSession.Service) loadClass("org.apache.arrow.flight.NodeBinding").getConstructor(List.class).newInstance(tables);
            leases = new ArrowLeases(java.util.concurrent.TimeUnit.SECONDS.toNanos(30), java.util.concurrent.TimeUnit.SECONDS.toNanos(60));
        } catch (ReflectiveOperationException | RuntimeException | Error e) {
            close();
            throw e;
        }
    }

    NodeSession.Service service() { return service; }

    private static URL[] jars(Path directory) throws IOException {
        try (var files = Files.list(directory)) {
            var urls = new java.util.ArrayList<URL>();
            for (Path path : files.sorted().toList()) {
                if (path.toString().endsWith(".jar")) urls.add(path.toUri().toURL());
            }
            return urls.toArray(URL[]::new);
        }
    }

    @Override
    protected Class<?> loadClass(String name, boolean resolve) throws ClassNotFoundException {
        if (name.startsWith("org.accelerated.lucene.flight.NodeSession")
            || (name.startsWith("io.grpc.") && !name.startsWith("io.grpc.protobuf."))
            || name.startsWith("com.google.common.")) {
            return FlightRuntime.class.getClassLoader().loadClass(name);
        }
        return super.loadClass(name, resolve);
    }

    @Override
    public void close() throws IOException {
        try {
            if (service != null) service.close();
        } finally {
            super.close();
        }
    }
}
