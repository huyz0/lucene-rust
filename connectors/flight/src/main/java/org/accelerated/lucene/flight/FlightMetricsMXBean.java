/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.accelerated.lucene.flight;

/** Aggregate process metrics. Never include SQL, identities, tickets or keys. */
public interface FlightMetricsMXBean {
    int getActiveLeases();
    int getPreparedHandles();
    long getAllocatedBytes();
    long getAdmissions();
    long getRejected();
    long getCancelled();
    long getCompleted();
    long getBatches();
    long getRows();
}
