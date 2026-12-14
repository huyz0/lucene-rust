/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.knn;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;
import static org.junit.Assert.fail;

import org.junit.Test;
import org.opensearch.index.mapper.MapperParsingException;

public class KnnModelsTest {
    private static String metadata(String method) {
        return "faiss,l2,4,created,2026-12-14T00:00:00Z,example,,node," + method + ",float,,,3.9.0";
    }

    @Test
    public void parsesStockCatalogueEntries() {
        var hnsw = KnnModels.parse("g", metadata(
            "{name=hnsw;parameters=[ef_search=100;ef_construction=80;encoder={name=pq;parameters=[code_size=8;m=2;]};m=16;]}"));
        assertEquals(16, hnsw.config().m());
        assertEquals(100, hnsw.efSearch());
        assertEquals(80, hnsw.config().efConstruction());
        assertEquals(new KnnFieldConfig.ProductEncoder(2, 8), hnsw.config().product());
        var ivf = KnnModels.parse("v", metadata(
            "{name=ivf;parameters=[nprobes=3;nlist=8;encoder={name=pq;parameters=[code_size=4;m=2;]};]}"));
        assertEquals(8, ivf.config().clusterSize());
        assertEquals(3, ivf.probes());
        assertEquals(4, ivf.config().dimension());
        assertEquals(new KnnFieldConfig.ProductEncoder(2, 4), ivf.config().product());
        assertTrue(KnnModels.parse("flat", metadata("{name=ivf;parameters=[nlist=4;]}")).config().ivf());
    }

    @Test
    public void requiresACreatedSupportedModel() {
        for (String bad : new String[] { null, "faiss,l2,4,training", metadata("{name=ivf;parameters=[]}").replace("created", "failed"),
            metadata("{name=ivf;parameters=[encoder={name=sq;parameters=[]};]}"), metadata("{name=hnsw;parameters=[]}") }) {
            try {
                KnnModels.parse("v", bad);
                fail("unexpected model " + bad);
            } catch (MapperParsingException expected) {
                assertTrue(expected.getMessage().contains("model") || expected.getMessage().contains("Model"));
            }
        }
    }
}
