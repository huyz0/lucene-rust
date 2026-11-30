/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.knn;

import static org.junit.Assert.assertEquals;

import java.util.Map;
import org.junit.Test;

/**
 * The defaults of the {@code faiss} and {@code lucene} engines equal stock k-NN's (k-NN 3.9
 * {@code KNNConstants}, {@code KNNSettings}, {@code FaissHNSWMethod}, {@code FaissIVFMethod}): a mapping
 * that names no parameter behaves as stock's.
 */
public class KnnEngineDefaultsTest {
    @Test
    public void stockConstants() {
        assertEquals(16, KnnFieldConfig.DEFAULT_M);
        assertEquals(100, KnnFieldConfig.DEFAULT_EF_CONSTRUCTION);
        assertEquals(4, KnnFieldConfig.DEFAULT_NLIST);
        assertEquals(Integer.valueOf(100), KnnSettings.EF_SEARCH.getDefault(org.opensearch.common.settings.Settings.EMPTY));
    }

    @Test
    public void faissHnswWithNoParameters() {
        KnnFieldConfig c = faiss("hnsw");
        assertEquals(KnnFieldConfig.FAISS, c.engine());
        assertEquals(SpaceType.L2, c.spaceType());
        assertEquals(16, c.m());
        assertEquals(100, c.efConstruction());
    }

    @Test
    public void faissIvfWithNoParameters() {
        KnnFieldConfig c = faiss("ivf");
        assertEquals(SpaceType.L2, c.spaceType());
        assertEquals(4, c.clusterSize());
    }

    @Test
    public void luceneHnswWithNoParameters() {
        KnnFieldConfig c = KnnFieldConfig.resolve("f", 8, "float", null, null, Map.of("name", "hnsw"), null, null, null);
        assertEquals(KnnFieldConfig.LUCENE, c.engine());
        assertEquals(SpaceType.L2, c.spaceType());
        assertEquals(16, c.m());
        assertEquals(100, c.efConstruction());
    }

    private static KnnFieldConfig faiss(String method) {
        return KnnFieldConfig.resolve("f", 8, "float", null, null, Map.of("name", method, "engine", "faiss"), null, null, null);
    }
}
