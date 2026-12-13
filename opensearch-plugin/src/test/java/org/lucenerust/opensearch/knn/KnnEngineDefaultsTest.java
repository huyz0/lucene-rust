/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.knn;

import static org.junit.Assert.assertEquals;

import java.util.Map;
import org.junit.Test;
import org.lucenerust.opensearch.engine.VectorsFormatSpec;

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
        KnnFieldConfig c = KnnFieldConfig.resolve("f", 8, "float", null, null, Map.of("name", "hnsw", "engine", "lucene"), null, null, null);
        assertEquals(KnnFieldConfig.LUCENE, c.engine());
        assertEquals(SpaceType.L2, c.spaceType());
        assertEquals(16, c.m());
        assertEquals(100, c.efConstruction());
    }

    private static KnnFieldConfig faiss(String method) {
        return KnnFieldConfig.resolve("f", 8, "float", null, null, Map.of("name", method, "engine", "faiss"), null, null, null);
    }

    @Test
    public void noEngineIsFaissLikeStock() {
        KnnFieldConfig c = resolve("float", Map.of("name", "hnsw"), null, null, true);
        assertEquals(KnnFieldConfig.FAISS, c.engine());
        assertEquals(16, c.m());
        assertEquals(KnnFieldConfig.FAISS, resolve("float", null, null, null, true).engine());
    }

    @Test
    public void noEngineWithIvfIsFaissIvf() {
        KnnFieldConfig c = resolve("float", Map.of("name", "ivf"), null, null, true);
        assertEquals(KnnFieldConfig.FAISS, c.engine());
        assertEquals(4, c.clusterSize());
    }

    @Test
    public void noEngineKeepsLuceneWhereFaissCannotServe() {
        assertEquals(KnnFieldConfig.LUCENE, resolve("float", null, null, null, false).engine());
        assertEquals(KnnFieldConfig.LUCENE, resolve("byte", null, null, null, true).engine());
        assertEquals(KnnFieldConfig.LUCENE, resolve("half_float", null, null, null, true).engine());
        assertEquals(KnnFieldConfig.LUCENE, resolve("float", null, "on_disk", null, true).engine());
        assertEquals(KnnFieldConfig.LUCENE, resolve("float", null, null, "4x", true).engine());
    }

    @Test
    public void namedLuceneStaysLucene() {
        assertEquals(KnnFieldConfig.LUCENE, resolve("float", Map.of("name", "hnsw", "engine", "lucene"), null, null, true).engine());
    }

    private static KnnFieldConfig resolve(String dataType, Map<String, Object> method, String mode, String level, boolean accelerated) {
        return KnnFieldConfig.resolve("f", 8, dataType, null, null, method, mode, level, null, accelerated);
    }

    @Test
    public void ivfAutoModeSurvivesFormatRoundTrip() {
        Map<String, Object> method = Map.of("name", "ivf", "engine", "extended", "parameters", Map.of("quantizer", "auto"));
        VectorsFormatSpec memory = resolve("float", method, "in_memory", null, true).format();
        assertEquals(memory, resolve("float", method, null, null, true).format());
        assertEquals(12, memory.beamWidth());
        VectorsFormatSpec disk = resolve("float", method, "on_disk", null, true).format();
        assertEquals(18, disk.beamWidth());
        assertEquals(disk, VectorsFormatSpec.of(disk.attribute()));
        assertEquals(VectorsFormatSpec.DEFAULT, VectorsFormatSpec.of("hnsw_disk:18:16:100"));
        assertEquals(VectorsFormatSpec.DEFAULT, VectorsFormatSpec.of("hnsw_rq:18:16:100"));
    }

    @Test
    public void nlistLimitIsStocks() {
        assertEquals(20_000, faissIvf(20_000).clusterSize());
        try {
            faissIvf(20_001);
            org.junit.Assert.fail("nlist above stock's limit");
        } catch (org.opensearch.index.mapper.MapperParsingException e) {
            assertEquals("[nlist] must be in (0, 20000]; got 20001", e.getMessage().replaceFirst("^.*?\\[nlist\\]", "[nlist]"));
        }
    }

    private static KnnFieldConfig faissIvf(int nlist) {
        return KnnFieldConfig.resolve(
            "f", 8, "float", null, null,
            Map.of("name", "ivf", "engine", "faiss", "parameters", Map.of("nlist", nlist)),
            null, null, null
        );
    }
}
