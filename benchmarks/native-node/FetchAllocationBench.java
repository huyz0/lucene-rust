/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.nio.file.Path;
import java.util.stream.IntStream;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.store.FSDirectory;

/** Isolate native allocation traffic on SearchHotBench's Java-written index.
 * Run with the disposable distributed_probe.py build, in a fresh JVM per library.
 */
public final class FetchAllocationBench {
    private static long allocated() {
        long[] values = new long[13];
        if (NativeLimits.memoryStats(values) != NativeBridge.OK || values[12] <= 0) {
            throw new IllegalStateException("allocation probe required");
        }
        return values[12];
    }

    public static void main(String[] args) throws Exception {
        NativeLibrary.load(Path.of("."));
        try (var dir = FSDirectory.open(Path.of(args[0])); var raw = DirectoryReader.open(dir)) {
            var readers = new NativeReaders();
            long handle = readers.acquire(raw).handle();
            if (raw.leaves().size() != 1 || raw.maxDoc() < 256 || handle == 0) {
                throw new IllegalArgumentException("expected one segment with at least 256 docs");
            }
            for (int stride : new int[] {1, 7}) {
                int[] ids = IntStream.range(0, 256).map(i -> i * stride).toArray();
                if (ids[255] >= raw.maxDoc()) {
                    continue;
                }
                for (boolean batch : new boolean[] {false, true}) {
                    long total = 0;
                    int batched = 0;
                    long[] checksum = {0};
                    for (int iteration = -5; iteration < 100; ++iteration) {
                        NativeStoredFieldsReader.fetchStarted(false);
                        try {
                            long start = allocated();
                            if (batch) {
                                NativeDocumentBatch.plan(raw, ids, 0, ids.length);
                            }
                            for (int id : ids) {
                                if (batch && NativeDocumentBatch.read(raw, handle, 0, id, b -> checksum[0] += b.remaining())) {
                                    if (iteration >= 0) {
                                        batched++;
                                    }
                                } else if (NativeSearch.document(handle, 0, id, b -> checksum[0] += b.byteSize()) != NativeBridge.OK) {
                                    throw new AssertionError(id);
                                }
                            }
                            if (iteration >= 0) {
                                total += allocated() - start;
                            }
                        } finally {
                            NativeStoredFieldsReader.fetchEnded();
                        }
                    }
                    System.out.printf("stride=%d batch=%s bytes/page=%d batched=%d checksum=%d%n",
                        stride, batch, total / 100, batched, checksum[0]);
                }
            }
        }
    }
}
