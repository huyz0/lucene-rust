/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertThrows;
import static org.junit.Assert.assertTrue;

import java.nio.ByteBuffer;
import java.util.Arrays;

import org.junit.Test;
import org.opensearch.core.common.bytes.BytesReference;

public class SourceTransportTest {
    @Test
    public void stockSdkDoesNotLinkOptionalClasses() {
        CoreAccess.initialize();
        assertFalse(CoreAccess.STORED);
        assertFalse(CoreAccess.DIRECT);
        assertNull(CoreAccess.lease());
    }

    @Test
    public void heapComponentsSurviveBufferGrowthAndPreserveOffsets() {
        JsonOut out = new JsonOut(1);
        byte[] a = new byte[2048];
        byte[] b = new byte[1024];
        Arrays.fill(a, (byte) 'a');
        Arrays.fill(b, (byte) 'b');
        out.append('[');
        assertFalse(out.retainSource(a, 100));
        assertTrue(out.retainSource(a, 1024));
        assertEquals('a', out.last());
        String middle = "," + " ".repeat(512);
        out.append(middle);
        assertTrue(out.retainSource(b, b.length));
        out.append(']');
        BytesReference body = out.toBytes();
        assertEquals(out.length(), body.length());
        assertEquals("[" + "a".repeat(1024) + middle + "b".repeat(1024) + "]", body.utf8ToString());
    }

    @Test
    public void rejectBuffersWithoutAnOwnershipTransfer() {
        try (SourceLease lease = new SourceLease()) {
            assertThrows(IllegalStateException.class, () -> lease.source(0, ByteBuffer.allocateDirect(8192)));
            assertNull(lease.finish(new byte[0], 0));
        }
    }
}
