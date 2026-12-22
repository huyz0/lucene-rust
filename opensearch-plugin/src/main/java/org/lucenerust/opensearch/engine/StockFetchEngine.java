/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.engine;

import org.opensearch.index.engine.EngineConfig;
import org.opensearch.index.engine.EngineFactory;
import org.opensearch.index.engine.InternalEngine;
import org.opensearch.index.engine.InternalEngineFactory;
import org.opensearch.index.engine.NRTReplicationEngineFactory;

import java.util.function.Function;

/**
 * Stock writer with stored fields supplied beneath Security's reader wrapper.
 * Keep OpenSearch's own searcher supplier, reference counting and internal readers.
 */
final class StockFetchEngine extends InternalEngine {
    private StockFetchEngine(EngineConfig config) {
        super(config);
    }

    /** Only substitute OpenSearch's plain InternalEngine construction. Other plugins own their engines. */
    static EngineFactory adapt(EngineFactory original) {
        if (original.getClass() == InternalEngineFactory.class) {
            return StockFetchEngine::new;
        }
        if (original.getClass() == NRTReplicationEngineFactory.class) {
            return config -> config.isReadOnlyReplica() ? original.newReadWriteEngine(config) : new StockFetchEngine(config);
        }
        return original;
    }

    @Override
    public SearcherSupplier acquireSearcherSupplier(Function<Searcher, Searcher> wrapper, SearcherScope scope) {
        return super.acquireSearcherSupplier(
            scope == SearcherScope.EXTERNAL ? EngineFetchLayer.under(wrapper, engineConfig.getIndexSettings()) : wrapper,
            scope
        );
    }
}
