/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

/** Per-worker FFM copy targets. Only materialized hit objects escape a search. */
final class SortedHitScratch implements AutoCloseable {
    private static final ThreadLocal<SortedHitScratch> LOCAL = ThreadLocal.withInitial(SortedHitScratch::new);
    private boolean busy;
    int[] docs = new int[0];
    long[] values = new long[0];
    final long[] counts = new long[5];
    final byte[][] terms = new byte[1][];

    static SortedHitScratch acquire(int n, int keys) {
        int slots = Math.multiplyExact(n, keys);
        SortedHitScratch s = LOCAL.get();
        // Bound retained array payload to 20 KiB. Nested calls cannot overwrite the outer hits.
        if (s.busy || n > 1024 || slots > 2048) {
            s = new SortedHitScratch();
        }
        if (s.docs.length < n) {
            s.docs = new int[n];
        }
        if (s.values.length < slots) {
            s.values = new long[slots];
        }
        s.busy = true;
        return s;
    }

    @Override
    public void close() {
        terms[0] = null;
        busy = false;
    }
}
