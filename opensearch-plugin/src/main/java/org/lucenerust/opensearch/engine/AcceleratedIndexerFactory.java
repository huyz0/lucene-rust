/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.engine;

import org.lucenerust.opensearch.AcceleratedSearchPlugin;
import org.opensearch.cluster.metadata.IndexMetadata;
import org.opensearch.index.IndexModule;
import org.opensearch.index.IndexSettings;
import org.opensearch.index.engine.Engine;
import org.opensearch.index.engine.EngineBackedIndexer;
import org.opensearch.index.engine.EngineConfig;
import org.opensearch.index.engine.EngineFactory;
import org.opensearch.index.engine.InternalEngine;
import org.opensearch.index.engine.InternalEngineFactory;
import org.opensearch.index.engine.exec.EngineBackedIndexerFactory;
import org.opensearch.index.engine.exec.Indexer;
import org.opensearch.index.engine.exec.IndexerFactory;

import java.lang.reflect.Field;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.Function;

/**
 * Adapts indexers for segment replication, stock CCR followers and secured standard-engine fetch.
 *
 * <p>A primary's {@code CopyState} asks the shard's {@code Indexer} for its last refreshed
 * checkpoint, and {@code EngineBackedIndexer} answers only for an {@code InternalEngine} (whose
 * {@code lastRefreshedCheckpoint()} is final, and too much of which is final for a plugin engine to
 * be one). This factory wraps a {@link AcceleratedEngine} in an {@code EngineBackedIndexer} that answers
 * from the engine's own checkpoint listener -- the same {@code LastRefreshedCheckpointListener}
 * InternalEngine uses -- and builds every other engine as {@link EngineBackedIndexerFactory} does.
 *
 * <p>OpenSearch chooses the indexer factory in {@code IndicesService} and offers no hook for it.
 * The narrowest place to change it is the index's {@code IndexModule}: plugins see it in {@code
 * onIndexModule} before it builds the {@code IndexService}, which hands its factory to every shard,
 * and every writable engine a shard runs -- the first, a reset, a replica's promotion -- is built
 * through it. {@link #install} makes that one reflective write per index. The field is resolved
 * when this class loads, which the plugin forces at node start, so an OpenSearch version without
 * it fails the node rather than a shard at failover.
 */
public final class AcceleratedIndexerFactory extends EngineBackedIndexerFactory {
    /**
     * Whether this OpenSearch asks the engine itself -- an overridable {@code
     * Engine#lastRefreshedCheckpoint()}, which {@link AcceleratedEngine}'s public method then overrides --
     * rather than checking for {@code InternalEngine}. Then every accelerated engine can be a
     * segment-replication primary without changing the factory.
     */
    public static final boolean NATIVE = engineDeclaresRefreshCheckpoint();

    private static final class IndexModuleFactory {
        private static final Field FIELD = indexModuleField("indexerFactory");
    }

    private static final class IndexModuleSettings {
        private static final Field FIELD = indexModuleField("indexSettings");
    }

    private static Field indexModuleField(String name) {
        try {
            Field field = IndexModule.class.getDeclaredField(name);
            field.setAccessible(true);
            return field;
        } catch (ReflectiveOperationException e) {
            throw new ExceptionInInitializerError(e);
        }
    }

    private static boolean engineDeclaresRefreshCheckpoint() {
        try {
            Engine.class.getDeclaredMethod("lastRefreshedCheckpoint");
            Engine.class.getDeclaredMethod("currentOngoingRefreshCheckpoint");
            return true;
        } catch (NoSuchMethodException e) {
            return false;
        }
    }

    /** Set while this factory builds an engine: what {@link AcceleratedEngineSupport#checkSupported} checks. */
    private static final ThreadLocal<Boolean> BUILDING = ThreadLocal.withInitial(() -> false);

    /** Rust engines wrapped by this factory, for the plugin's stats. */
    public static final AtomicLong INDEXERS = new AtomicLong();

    AcceleratedIndexerFactory(EngineFactory engineFactory) {
        super(engineFactory);
    }

    @Override
    public Indexer createIndexer(EngineConfig engineConfig) {
        Engine engine;
        BUILDING.set(true);
        try {
            engine = getEngineFactory().newReadWriteEngine(engineConfig);
        } finally {
            BUILDING.set(false);
        }
        if (engine instanceof AcceleratedEngine rust) {
            INDEXERS.incrementAndGet();
            return new AcceleratedEngineIndexer(rust);
        }
        return new EngineBackedIndexer(engine);
    }

    /** Whether the engine being built on this thread is being built by this factory. */
    static boolean building() {
        return NATIVE || BUILDING.get();
    }

    /** Resolves the required fields at node start. */
    public static void verify(boolean stockCcrFollowers, boolean standardFetch) {
        if (NATIVE == false || stockCcrFollowers || standardFetch) {
            IndexModuleFactory.FIELD.getType();
        }
        if (stockCcrFollowers) {
            IndexModuleSettings.FIELD.getType();
        }
    }

    /** Adapts the engine factory already selected by OpenSearch, before any shard opens. */
    public static void install(IndexModule module, boolean standardFetch) {
        boolean stockFollower = AcceleratedEngineSupport.usesStockFollowerFactory(module.getSettings());
        if (NATIVE && stockFollower == false && standardFetch == false) {
            return;
        }
        try {
            IndexerFactory current = (IndexerFactory) IndexModuleFactory.FIELD.get(module);
            if (current instanceof AcceleratedIndexerFactory) {
                return;
            }
            if (stockFollower) {
                IndexSettings index = (IndexSettings) IndexModuleSettings.FIELD.get(module);
                if (index.getIndexMetadata().getState() != IndexMetadata.State.CLOSE) {
                    IndexModuleFactory.FIELD.set(module, new AcceleratedIndexerFactory(stockFollowerFactory(index, current)));
                }
            } else if (standardFetch && isStandard(current)
                && AcceleratedEngineSupport.follower(module.getSettings()) == false) {
                // Only decorate the default factory already selected by OpenSearch. Claiming
                // getEngineFactory here would conflict with CCR and other engine plugins.
                IndexModuleFactory.FIELD.set(module, new EngineBackedIndexerFactory(StandardFetchEngine::create));
            } else if (NATIVE == false && current instanceof EngineBackedIndexerFactory f
                && f.getEngineFactory() instanceof AcceleratedEngineFactory) {
                IndexModuleFactory.FIELD.set(module, new AcceleratedIndexerFactory(f.getEngineFactory()));
            }
        } catch (IllegalAccessException e) {
            throw new IllegalStateException("cannot install the accelerated engine's indexer", e);
        }
    }

    private static boolean isStandard(IndexerFactory current) {
        // Exact classes only. An indexer or factory subclass may customize writes or replication.
        return current instanceof EngineBackedIndexerFactory indexer
            && indexer.getClass() == EngineBackedIndexerFactory.class
            && indexer.getEngineFactory().getClass() == InternalEngineFactory.class;
    }

    /** Keep the stock writer and lifecycle. Only external searchers need the fetch layer. */
    private static final class StandardFetchEngine extends InternalEngine {
        static InternalEngine create(EngineConfig config) {
            IndexSettings index = config.getIndexSettings();
            if (index.getIndexMetadata().isSystem() || index.isRemoteSnapshot() || index.isRemoteStoreEnabled()
                || config.isReadOnlyReplica()) {
                return new InternalEngine(config);
            }
            return new StandardFetchEngine(config);
        }

        private StandardFetchEngine(EngineConfig config) {
            super(config);
        }

        @Override
        public SearcherSupplier acquireSearcherSupplier(
            Function<Searcher, Searcher> wrapper,
            SearcherScope scope
        ) {
            if (scope == SearcherScope.EXTERNAL && engineConfig.getIndexSettings().getValue(AcceleratedSearchPlugin.FETCH_ENABLED)) {
                wrapper = EngineFetchLayer.under(wrapper, engineConfig.getIndexSettings());
            }
            return super.acquireSearcherSupplier(wrapper, scope);
        }
    }

    private static EngineFactory stockFollowerFactory(IndexSettings index, IndexerFactory current) {
        // CCR's Kotlin SAM implementation is generated inside ReplicationPlugin. Reject any other
        // factory so a mapper admitted for accelerated writes can never land on an unrelated engine.
        if ((current instanceof EngineBackedIndexerFactory engineBacked)
            && engineBacked.getEngineFactory().getClass().getName().startsWith("org.opensearch.replication.ReplicationPlugin$")) {
            EngineFactory stock = engineBacked.getEngineFactory();
            EngineFactory accelerated = new AcceleratedEngineFactory(true, true);
            return config -> config.isReadOnlyReplica() && SeqNoSettings.docValuesOnly(config.getIndexSettings().getSettings()) == false
                ? stock.newReadWriteEngine(config)
                : accelerated.newReadWriteEngine(config);
        }
        throw new IllegalStateException(
            "stock CCR did not supply the engine factory for " + index.getIndex()
                + " (required by [" + AcceleratedEngineSupport.STOCK_CCR_FOLLOWERS.getKey() + "])"
        );
    }

    /** An {@code EngineBackedIndexer} over a {@link AcceleratedEngine}, answering its refresh checkpoints. */
    static final class AcceleratedEngineIndexer extends EngineBackedIndexer {
        private final AcceleratedEngine engine;

        AcceleratedEngineIndexer(AcceleratedEngine engine) {
            super(engine);
            this.engine = engine;
        }

        @Override
        public long lastRefreshedCheckpoint() {
            return engine.lastRefreshedCheckpoint();
        }

        @Override
        public long currentOngoingRefreshCheckpoint() {
            return engine.currentOngoingRefreshCheckpoint();
        }
    }
}
