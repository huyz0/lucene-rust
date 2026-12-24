/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.util.Arrays;
import java.util.Comparator;
import java.util.Random;
import java.util.stream.IntStream;

import org.junit.Test;

import static org.junit.Assert.assertArrayEquals;

public class NativeSpatialBucketsTest {
    @Test
    public void keepsTheCellsTheBucketQueueKeeps() {
        Random random = new Random(42);
        for (int round = 0; round < 500; round++) {
            int total = random.nextInt(200);
            long[] keys = new long[total];
            long[] docs = new long[total];
            for (int i = 0; i < total; i++) {
                keys[i] = random.nextBoolean() ? random.nextLong() : random.nextInt(20) - 10;
                docs[i] = 1 + random.nextInt(round % 2 == 0 ? 5 : 1000);
            }
            int limit = random.nextInt(total + 20);
            // The whole list sorted by count, then signed hash, both descending: its head is what the shard keeps.
            int[] expected = IntStream.range(0, total).boxed()
                .sorted(Comparator.<Integer>comparingLong(i -> docs[i]).thenComparingLong(i -> keys[i]).reversed())
                .limit(limit)
                .mapToInt(Integer::intValue)
                .toArray();
            int[] kept = NativeSpatialBuckets.top(keys, docs, limit);
            assertArrayEquals(cells(expected, keys, docs), cells(kept, keys, docs));
        }
    }

    /** The kept cells as (count, hash) pairs in one order, since ties on both may keep either duplicate. */
    private static long[][] cells(int[] kept, long[] keys, long[] docs) {
        long[][] out = new long[kept.length][];
        for (int i = 0; i < kept.length; i++) {
            out[i] = new long[] { docs[kept[i]], keys[kept[i]] };
        }
        Arrays.sort(out, Comparator.<long[]>comparingLong(c -> c[0]).thenComparingLong(c -> c[1]));
        return out;
    }
}
