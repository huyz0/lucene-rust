/*
 * SPDX-License-Identifier: Apache-2.0
 */
package org.lucenerust.opensearch;

import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.AtomicReferenceArray;

import org.apache.lucene.util.BytesRef;
import org.junit.Test;

import static org.junit.Assert.assertArrayEquals;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertTrue;
import static org.junit.Assert.fail;

/** The release rules of native-backed {@code _source}: a mistake throws or leaks for a while, never crashes or mixes bytes. */
public class NativeSourceTest {

    private static NativeSource.Lease filled(byte value) {
        NativeSource.Lease lease = NativeSource.lease();
        assertNotNull(lease);
        lease.memory().fill(value);
        return lease;
    }

    @Test
    public void readAfterReleaseThrowsInsteadOfReadingTheNextBatch() {
        NativeSource.Lease first = filled((byte) 1);
        NativeSource.Bytes slice = first.slice(0, 16);
        first.drop();
        assertEquals(1, slice.toBytesRef().bytes[0]);
        NativeSource.Bytes early = first.slice(16, 16);
        slice.close();
        early.close(); // block back in the pool
        long stale = NativeSource.stale();
        try {
            slice.toBytesRef();
            fail("read after release");
        } catch (IllegalStateException expected) {}
        try {
            slice.streamInput().readByte();
            fail("read after release");
        } catch (IllegalStateException expected) {} catch (java.io.IOException e) {
            throw new AssertionError(e);
        }
        assertEquals(stale + 2, NativeSource.stale());
    }

    @Test
    public void closeTwiceAndSubSliceReleaseOnce() {
        NativeSource.Lease lease = filled((byte) 2);
        NativeSource.Bytes a = lease.slice(0, 8);
        NativeSource.Bytes b = lease.slice(8, 8);
        lease.drop();
        a.close();
        a.close();
        ((NativeSource.Bytes) a.slice(0, 4)).close();
        lease.check(); // b still holds the block
        assertEquals(2, b.toBytesRef().bytes[0]);
        b.close();
        try {
            lease.check();
            fail("block should be back in the pool");
        } catch (IllegalStateException expected) {}
    }

    @Test
    public void lostSliceIsReclaimedOnceNothingReachesIt() throws Exception {
        long leaked = NativeSource.leaked();
        lose();
        for (int i = 0; i < 50 && NativeSource.leaked() == leaked; i++) {
            System.gc();
            Thread.sleep(20);
            NativeSource.sweep();
        }
        assertTrue("sweeper took the block back", NativeSource.leaked() > leaked);
    }

    private static void lose() {
        NativeSource.Lease lease = filled((byte) 3);
        lease.slice(0, 8); // never closed
        lease.drop();
    }

    @Test
    public void unmappedBlockThrowsOnLateRead() {
        List<NativeSource.Lease> leases = new ArrayList<>();
        for (int i = 0; i < 80; i++) {
            leases.add(filled((byte) 4));
        }
        NativeSource.Bytes late = leases.get(0).slice(0, 8);
        late.close();
        for (NativeSource.Lease lease : leases) {
            lease.drop();
        }
        NativeSource.trim();
        try {
            late.toBytesRef();
            fail("read of a released and maybe unmapped block");
        } catch (IllegalStateException expected) {}
    }

    /**
     * Writers refill blocks as fast as they can while readers read slices that writers release
     * under them: every read either throws or returns exactly the bytes of its own batch.
     */
    @Test
    public void concurrentReuseNeverMixesBatches() throws Exception {
        final int slots = 8;
        AtomicReferenceArray<Object[]> shared = new AtomicReferenceArray<>(slots);
        AtomicLong good = new AtomicLong(), refused = new AtomicLong(), mixed = new AtomicLong();
        long end = System.nanoTime() + 1_500_000_000L;
        List<Thread> threads = new ArrayList<>();
        for (int w = 0; w < 2; w++) {
            final int seed = w;
            threads.add(new Thread(() -> {
                int n = seed;
                while (System.nanoTime() < end) {
                    NativeSource.Lease lease = NativeSource.lease();
                    if (lease == null) {
                        continue;
                    }
                    byte value = (byte) (n++ * 7 + 1);
                    MemorySegment m = lease.memory();
                    m.asSlice(0, 4096).fill(value);
                    NativeSource.Bytes slice = lease.slice(0, 4096);
                    lease.drop();
                    Object[] old = shared.getAndSet(n % slots, new Object[] { slice, value });
                    if (old != null) {
                        ((NativeSource.Bytes) old[0]).close();
                    }
                }
            }));
        }
        for (int r = 0; r < 2; r++) {
            threads.add(new Thread(() -> {
                byte[] buf = new byte[4096];
                int i = 0;
                while (System.nanoTime() < end) {
                    Object[] e = shared.get(i++ % slots);
                    if (e == null) {
                        continue;
                    }
                    NativeSource.Bytes slice = (NativeSource.Bytes) e[0];
                    byte want = (byte) e[1];
                    try {
                        slice.copy(0, buf, 0, buf.length);
                    } catch (IllegalStateException released) {
                        refused.incrementAndGet();
                        continue;
                    }
                    boolean same = true;
                    for (byte b : buf) {
                        same &= b == want;
                    }
                    (same ? good : mixed).incrementAndGet();
                }
            }));
        }
        threads.forEach(Thread::start);
        for (Thread t : threads) {
            t.join();
        }
        assertEquals("reads that returned another batch's bytes", 0, mixed.get());
        assertTrue(good.get() > 0);
        System.out.println("concurrent reuse: good=" + good + " refused=" + refused + " mixed=" + mixed);
    }

    @Test
    public void heapCopyMatches() {
        NativeSource.Lease lease = filled((byte) 0);
        for (int i = 0; i < 32; i++) {
            lease.memory().set(ValueLayout.JAVA_BYTE, i, (byte) i);
        }
        NativeSource.Bytes slice = lease.slice(4, 8);
        lease.drop();
        BytesRef copy = slice.toBytesRef();
        assertArrayEquals(new byte[] { 4, 5, 6, 7, 8, 9, 10, 11 }, BytesRef.deepCopyOf(copy).bytes);
        assertEquals(7, slice.get(3));
        slice.close();
    }
}
