/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.accelerated.lucene.flight;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.concurrent.atomic.AtomicInteger;
import org.apache.arrow.flight.CallStatus;
import org.apache.arrow.flight.CancelFlightInfoRequest;
import org.apache.arrow.flight.FlightClient;
import org.apache.arrow.flight.FlightInfo;
import org.apache.arrow.flight.FlightProducer.CallContext;
import org.apache.arrow.flight.FlightRuntimeException;
import org.apache.arrow.flight.FlightServer;
import org.apache.arrow.flight.FlightStatusCode;
import org.apache.arrow.flight.FlightStream;
import org.apache.arrow.flight.Location;
import org.apache.arrow.flight.sql.FlightSqlClient;
import org.apache.arrow.memory.RootAllocator;
import org.apache.arrow.vector.BigIntVector;
import org.apache.arrow.vector.VectorSchemaRoot;
import org.apache.arrow.vector.ipc.ArrowStreamWriter;

/** Real loopback RPCs with a synthetic host. No external listener or index needed. */
public final class QueryProducerTest {
    private static final String SQL = "SELECT price FROM t";

    private static final class Fixture implements SnapshotHost.Authority, SnapshotHost.Storage {
        private final java.util.List<byte[]> pages = new java.util.ArrayList<>();
        private volatile boolean revokeDuringPull;
        private final AtomicInteger leases = new AtomicInteger();
        private volatile String tenant = "test-a";
        private volatile boolean authorized = true;

        Fixture(RootAllocator memory) throws IOException {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            try (BigIntVector v = new BigIntVector("price", memory);
                 VectorSchemaRoot root = VectorSchemaRoot.of(v);
                 ArrowStreamWriter writer = new ArrowStreamWriter(root, null, out)) {
                writer.start();
                pages.add(out.toByteArray());
                out.reset();
                for (long n : new long[] {7, 10000000000L}) {
                    v.allocateNew(1);
                    v.set(0, n);
                    root.setRowCount(1);
                    writer.writeBatch();
                    pages.add(out.toByteArray());
                    out.reset();
                }
                writer.end();
            }
            pages.add(out.toByteArray());
        }

        @Override
        public QueryProducer.Identity authenticate(CallContext context) {
            return new QueryProducer.Identity(tenant, "alice");
        }

        @Override
        public java.util.List<String> candidates(QueryProducer.Identity owner) {
            return java.util.List.of("hidden", "t");
        }

        @Override
        public SnapshotHost.Grant authorize(QueryProducer.Identity owner, String sql) {
            if (!authorized || !(SQL.equals(sql) || sql.equals("SELECT * FROM \"t\" LIMIT 0"))) {
                throw CallStatus.UNAUTHORIZED.toRuntimeException();
            }
            return new SnapshotHost.Grant(owner, "table-id", "v1");
        }

        @Override
        public void revalidate(SnapshotHost.Grant grant) {
            if (!authorized || !grant.owner().tenant().equals(tenant)) throw CallStatus.UNAUTHORIZED.toRuntimeException();
        }

        @Override
        public SnapshotHost.Snapshot acquire(SnapshotHost.Grant grant, String sql) {
            leases.incrementAndGet();
            return new SnapshotHost.Snapshot() {
                private int index;

                @Override
                public byte[] pull(int maxBytes) {
                    require(maxBytes == 8 << 20);
                    if (revokeDuringPull) authorized = false;
                    return pages.get(index++);
                }

                @Override
                public void close() {
                    leases.decrementAndGet();
                }
            };
        }
    }

    private static void require(boolean value) {
        if (!value) throw new AssertionError();
    }

    @SuppressWarnings("try")
    private static void read(FlightSqlClient client, FlightInfo info) throws Exception {
        try (FlightStream stream = client.getStream(info.getEndpoints().getFirst().getTicket())) {
            for (long expected : new long[] {7, 10000000000L}) {
                require(stream.next());
                require(stream.getRoot().getRowCount() == 1);
                require(((BigIntVector) stream.getRoot().getVector("price")).get(0) == expected);
            }
            require(!stream.next());
        }
    }

    private static void rejected(FlightSqlClient client, FlightInfo info, FlightStatusCode expected) throws Exception {
        try {
            read(client, info);
            throw new AssertionError("unexpectedly read a restricted stream");
        } catch (FlightRuntimeException e) {
            if (e.status().code() != expected) throw e;
        }
    }

    @SuppressWarnings("try")
    public static void main(String[] args) throws Exception {
        try (RootAllocator memory = new RootAllocator(128L << 20)) {
            Fixture fixture = new Fixture(memory);
            SnapshotHost host = new SnapshotHost(fixture, fixture);
            fixture.revokeDuringPull = true;
            try (InputStream input = host.open(null, SQL, new QueryProducer.Budget(System.nanoTime(), () -> false))) {
                input.read();
                throw new AssertionError("published data after access changed during a pull");
            } catch (FlightRuntimeException e) {
                if (e.status().code() != FlightStatusCode.UNAUTHORIZED) throw e;
            }
            require(fixture.leases.get() == 0);
            fixture.authorized = true;
            fixture.revokeDuringPull = false;
            try (QueryProducer producer = new QueryProducer(host, memory);
                 FlightServer server = FlightServer.builder(memory, Location.forGrpcInsecure("127.0.0.1", 0), producer).build().start();
                 FlightSqlClient client = new FlightSqlClient(
                     FlightClient.builder(memory, Location.forGrpcInsecure("127.0.0.1", server.getPort())).build())) {
                require(FlightMetadata.matches("p%_e", "price"));
                require(FlightMetadata.matches("a\\_b", "a_b"));
                require(!FlightMetadata.matches("a\\_b", "a1b"));
                var tables = client.getTables(null, "def%", "%", java.util.List.of("TABLE"), true);
                try (FlightStream stream = client.getStream(tables.getEndpoints().getFirst().getTicket())) {
                    require(stream.next());
                    require(stream.getRoot().getRowCount() == 1);
                    require(stream.getRoot().getVector("table_name").getObject(0).toString().equals("t"));
                    byte[] schema = (byte[]) stream.getRoot().getVector("table_schema").getObject(0);
                    require(org.apache.arrow.vector.types.pojo.Schema.deserializeMessage(java.nio.ByteBuffer.wrap(schema)).findField("price") != null);
                    require(!stream.next());
                }
                var types = client.getXdbcTypeInfo(java.sql.Types.BIGINT);
                try (FlightStream stream = client.getStream(types.getEndpoints().getFirst().getTicket())) {
                    require(stream.next());
                    require(stream.getRoot().getRowCount() == 1);
                    require(stream.getRoot().getVector("type_name").getObject(0).toString().equals("BIGINT"));
                    require(stream.getRoot().getVector("column_size").getObject(0).equals(19));
                    require(stream.getRoot().getVector("literal_prefix").isNull(0));
                    require(!stream.next());
                }
                var capabilities = client.getSqlInfo();
                try (FlightStream stream = client.getStream(capabilities.getEndpoints().getFirst().getTicket())) {
                    require(stream.next());
                    require(stream.getRoot().getRowCount() >= 8);
                }
                int flag = org.apache.arrow.flight.sql.impl.FlightSql.SqlInfo.FLIGHT_SQL_SERVER_READ_ONLY_VALUE;
                var one = client.getSqlInfo(new int[] {flag, flag, Integer.MAX_VALUE});
                try (FlightStream stream = client.getStream(one.getEndpoints().getFirst().getTicket())) {
                    require(stream.next() && stream.getRoot().getRowCount() == 1);
                    require(Boolean.TRUE.equals(stream.getRoot().getVector(1).getObject(0)));
                    require(!stream.next());
                }
                var catalogs = client.getCatalogs();
                try (FlightStream stream = client.getStream(catalogs.getEndpoints().getFirst().getTicket())) {
                    require(stream.next());
                    require(stream.getRoot().getVector(0).getObject(0).toString().equals("opensearch"));
                }
                try (var prepared = client.prepare(SQL)) {
                    require(prepared.getResultSetSchema().findField("price") != null);
                    require(prepared.getParameterSchema().getFields().isEmpty());
                    require(fixture.leases.get() == 0);
                    read(client, prepared.execute());
                    fixture.tenant = "test-b";
                    try {
                        prepared.execute();
                        throw new AssertionError("cross-tenant execution");
                    } catch (FlightRuntimeException e) {
                        if (e.status().code() != FlightStatusCode.NOT_FOUND) throw e;
                    }
                    fixture.tenant = "test-a";
                    read(client, prepared.execute());
                }
                FlightInfo info = client.execute(SQL);
                require(fixture.leases.get() == 1);
                fixture.tenant = "test-b";
                rejected(client, info, FlightStatusCode.NOT_FOUND);
                fixture.tenant = "test-a";
                read(client, info);
                rejected(client, info, FlightStatusCode.NOT_FOUND);
                FlightInfo denied = client.execute(SQL);
                fixture.authorized = false;
                rejected(client, denied, FlightStatusCode.UNAUTHORIZED);
                fixture.authorized = true;
                FlightInfo cancelled = client.execute(SQL);
                client.cancelFlightInfo(new CancelFlightInfoRequest(cancelled));
                rejected(client, cancelled, FlightStatusCode.NOT_FOUND);
                require(fixture.leases.get() == 0);
                require(producer.getCancelled() == 1);
                require(producer.getCompleted() == 3 && producer.getBatches() == 6);
                require(producer.getRows() > 0 && producer.getPreparedHandles() == 0);
                var capacity = new java.util.ArrayList<FlightInfo>();
                for (int i = 0; i < 4; i++) capacity.add(client.execute(SQL));
                try {
                    client.execute(SQL);
                    throw new AssertionError("admitted a fifth lease");
                } catch (FlightRuntimeException e) {
                    if (e.status().code() != FlightStatusCode.RESOURCE_EXHAUSTED) throw e;
                }
                require(producer.getRejected() == 1 && producer.getActiveLeases() == 4);
                for (FlightInfo held : capacity) client.cancelFlightInfo(new CancelFlightInfoRequest(held));
                require(producer.getActiveLeases() == 0 && fixture.leases.get() == 0);
            }
            require(memory.getAllocatedMemory() == 0);
        }
        System.out.println("Flight SQL loopback passed");
    }
}
