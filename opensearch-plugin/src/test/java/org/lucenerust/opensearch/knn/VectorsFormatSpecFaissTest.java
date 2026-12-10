/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.knn;

import org.lucenerust.opensearch.engine.VectorsFormatSpec;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import org.junit.Test;

public class VectorsFormatSpecFaissTest {
    @Test
    public void stockLayoutAttributeRoundTrips() {
        VectorsFormatSpec hnsw = VectorsFormatSpec.faissStock(false, 16, 100);
        assertEquals("faiss_stock:hnsw:16:100", hnsw.attribute());
        assertEquals(hnsw, VectorsFormatSpec.of(hnsw.attribute()));
        VectorsFormatSpec ivf = VectorsFormatSpec.faissStock(true, 64, 7);
        assertEquals("faiss_stock:ivf:64:0", ivf.attribute());
        assertEquals(ivf, VectorsFormatSpec.of(ivf.attribute()));
        assertTrue(hnsw.isFaiss() && ivf.isFaiss());
    }

    @Test
    public void sandboxLayoutIsUnchanged() {
        VectorsFormatSpec hnsw = VectorsFormatSpec.faissHnsw(16, 100);
        assertEquals("faiss:hnsw:16:100", hnsw.attribute());
        assertEquals(hnsw, VectorsFormatSpec.of("faiss:hnsw:16:100"));
        assertTrue(hnsw.isFaiss());
    }
}
