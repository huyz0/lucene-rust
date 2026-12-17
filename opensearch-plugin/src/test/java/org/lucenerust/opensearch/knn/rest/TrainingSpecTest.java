/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.knn.rest;

import org.junit.Test;
import org.lucenerust.opensearch.knn.KnnFieldConfig.ProductEncoder;

import static org.junit.Assert.assertEquals;

public class TrainingSpecTest {
    @Test
    public void compressionLevelMatchesStockPqRounding() {
        assertEquals("1x", TrainingSpec.compressionLevel(4, null));
        // (768 * 32) / (384 * 8) = 8.
        assertEquals("8x", TrainingSpec.compressionLevel(768, new ProductEncoder(384, 8)));
        // 128 * 32 / (8 * 8) = 64: past the largest level.
        assertEquals("64x", TrainingSpec.compressionLevel(128, new ProductEncoder(8, 8)));
        // 3.0 rounds down to 2x; 1.5 to 1x.
        assertEquals("2x", TrainingSpec.compressionLevel(6, new ProductEncoder(8, 8)));
        assertEquals("1x", TrainingSpec.compressionLevel(3, new ProductEncoder(8, 8)));
    }
}
