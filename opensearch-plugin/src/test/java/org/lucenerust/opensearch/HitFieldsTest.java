/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.util.Map;

import org.apache.lucene.index.DocValuesSkipIndexType;
import org.apache.lucene.index.DocValuesType;
import org.apache.lucene.index.FieldInfo;
import org.apache.lucene.index.IndexOptions;
import org.apache.lucene.index.StoredFieldDataInput;
import org.apache.lucene.index.VectorEncoding;
import org.apache.lucene.index.VectorSimilarityFunction;
import org.apache.lucene.store.ByteArrayDataInput;
import org.junit.Test;

import static org.junit.Assert.*;

public class HitFieldsTest {
    private static final FieldInfo SOURCE = new FieldInfo("_source", 0, false, false, false, IndexOptions.NONE,
        DocValuesType.NONE, DocValuesSkipIndexType.NONE, -1, Map.of(), 0, 0, 0, 0, VectorEncoding.FLOAT32,
        VectorSimilarityFunction.EUCLIDEAN, false, false);

    @Test
    public void unfilteredHitsKeepIndependentExactArrays() throws Exception {
        var visitor = new DirectResponse.HitFields(true);
        for (int size : new int[] { 0, 400, 4096, 8192, 16384, 65536 }) {
            visitor.reset();
            byte[] original = new byte[size];
            java.util.Arrays.fill(original, (byte) 42);
            visitor.binaryField(SOURCE, new StoredFieldDataInput(new ByteArrayDataInput(original)));
            byte[] filled = visitor.source;
            var hit = CoreAccess.shardSource(visitor.takeSource());
            assertSame(filled, hit.toBytesRef().bytes);
            assertEquals(size, hit.length());
            assertThrows(IllegalStateException.class, visitor::takeSource);
            visitor.reset();
            visitor.binaryField(SOURCE, new StoredFieldDataInput(new ByteArrayDataInput(new byte[size])));
            assertArrayEquals(original, filled);
            assertArrayEquals(new byte[size], visitor.takeSource());
        }
    }

    @Test
    public void transferIsEnabledOnlyOnCoresThatSupportIt() throws Exception {
        byte[] data = new byte[4096];
        var source = CoreAccess.shardSource(data);
        assertSame(data, source.toBytesRef().bytes);
        try {
            var owned = source.getClass().getMethod("isTransportOwned");
            assertEquals(Boolean.TRUE, owned.invoke(source));
        } catch (NoSuchMethodException stock) {
            assertNull(ShardSource.link());
        }
    }

    @Test
    public void nativeViewIsNeverDetachedAsHeap() {
        var visitor = new DirectResponse.HitFields(true);
        visitor.nativeSource = java.nio.ByteBuffer.allocateDirect(1);
        visitor.sourceLength = 1;
        assertThrows(IllegalStateException.class, visitor::takeSource);
    }

    @Test
    public void staleBytesDoNotEscape() throws Exception {
        var visitor = new DirectResponse.HitFields(true);
        visitor.binaryField(SOURCE, new StoredFieldDataInput(new ByteArrayDataInput(new byte[] { 1, 2, 3 })));
        visitor.reset();
        assertThrows(IllegalStateException.class, visitor::takeSource);
        visitor.binaryField(SOURCE, new StoredFieldDataInput(new ByteArrayDataInput(new byte[] { 4 })));
        assertArrayEquals(new byte[] { 4 }, visitor.takeSource());
    }
}
