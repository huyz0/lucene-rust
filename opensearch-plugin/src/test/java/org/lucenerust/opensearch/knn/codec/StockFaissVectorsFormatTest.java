/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.knn.codec;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import org.apache.lucene.codecs.KnnVectorsFormat;
import org.junit.Test;
import org.lucenerust.opensearch.engine.VectorsFormatSpec;

public class StockFaissVectorsFormatTest {
    @Test
    public void productCodesKeepTheFaissFormat() {
        for (boolean stock : new boolean[] { true, false }) {
            VectorsFormatSpec spec = VectorsFormatSpec.faissPq(stock, false, 16, 100, 4, 8);
            String name = stock ? "NativeEngines990KnnVectorsFormat" : "FaissEngineVectorsFormat";
            assertEquals(name, KnnCodecService.format(spec).getName());
        }
    }

    /** A segment the stock k-NN plugin wrote names its vectors format; this plugin answers to that name. */
    @Test
    public void stockFormatNameResolves() {
        KnnVectorsFormat format = KnnVectorsFormat.forName("NativeEngines990KnnVectorsFormat");
        assertTrue(format instanceof StockFaissVectorsFormat);
        assertEquals("NativeEngines990KnnVectorsFormat", format.getName());
        assertEquals("FaissEngineVectorsFormat", KnnVectorsFormat.forName("FaissEngineVectorsFormat").getName());
    }
}
