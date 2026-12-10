/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.knn.codec;

/**
 * The stock k-NN plugin's {@code NativeEngines990KnnVectorsFormat}, as a node without that plugin reads it:
 * the raw vectors are {@code Lucene99FlatVectorsFormat}'s files, and the Faiss index stock writes beside them
 * (one {@code <segment>_<version>_<field>.faiss} file per field) is searched by the native engine only. A search
 * through this class scores every accepted vector, so a segment of stock's, or one without an index, still
 * answers exactly.
 */
public final class StockFaissVectorsFormat extends FaissEngineVectorsFormat {
    public static final String STOCK_NAME = "NativeEngines990KnnVectorsFormat";

    public StockFaissVectorsFormat() {
        super(STOCK_NAME);
    }
}
