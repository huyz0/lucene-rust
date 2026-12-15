/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.apache.arrow.flight;

import io.grpc.ServerServiceDefinition;
import java.util.List;
import java.util.concurrent.Executors;
import org.accelerated.lucene.flight.NodeSession;
import org.accelerated.lucene.flight.OpenSearchHost;
import org.accelerated.lucene.flight.QueryProducer;
import org.apache.arrow.flight.auth.ServerAuthHandler;
import org.apache.arrow.memory.RootAllocator;

/** Arrow 19 exposes its standard service binding only inside this package. */
@SuppressWarnings("deprecation")
public final class NodeBinding implements NodeSession.Service {
    private final RootAllocator memory = new RootAllocator(2L << 30);
    private final java.util.concurrent.ExecutorService workers = Executors.newVirtualThreadPerTaskExecutor();
    private final QueryProducer producer;

    public NodeBinding(List<String> tables) {
        producer = new QueryProducer(new OpenSearchHost(tables), memory);
    }

    @Override
    public ServerServiceDefinition bindService() {
        return bind(memory, producer, workers);
    }

    public static ServerServiceDefinition bind(RootAllocator memory, QueryProducer producer, java.util.concurrent.ExecutorService workers) {
        return new FlightBindingService(memory, producer, ServerAuthHandler.NO_OP, workers).bindService();
    }

    @Override
    public java.util.Map<String, Long> stats() {
        return java.util.Map.of("ActiveLeases", (long) producer.getActiveLeases(),
            "PreparedHandles", (long) producer.getPreparedHandles(), "AllocatedBytes", producer.getAllocatedBytes(),
            "Admissions", producer.getAdmissions(), "Rejected", producer.getRejected(),
            "Cancelled", producer.getCancelled(), "Completed", producer.getCompleted(),
            "Batches", producer.getBatches(), "Rows", producer.getRows());
    }

    @Override
    public void close() {
        producer.close();
        workers.close();
        memory.close();
    }
}
