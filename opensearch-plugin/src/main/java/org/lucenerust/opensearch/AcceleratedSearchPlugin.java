/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import org.lucenerust.opensearch.hexid.HexIdDocValueFormat;
import org.lucenerust.opensearch.hexid.HexIdFieldMapper;
import org.lucenerust.opensearch.tensor.MaxSimQueryBuilder;
import org.lucenerust.opensearch.tensor.MultiVectorFieldMapper;
import org.lucenerust.opensearch.ml.MlActions;
import org.lucenerust.opensearch.ml.MlCommons;
import org.lucenerust.opensearch.ml.MlIndices;
import org.lucenerust.opensearch.ml.MlRestHandlers;
import org.lucenerust.opensearch.ml.MlSettings;
import org.opensearch.cluster.node.DiscoveryNodeRole;
import org.opensearch.indices.SystemIndexDescriptor;
import org.opensearch.plugins.SystemIndexPlugin;
import org.lucenerust.opensearch.knn.search.extension.MMRSearchExtBuilder;
import org.lucenerust.opensearch.knn.search.processor.KNNSourceExcludesProcessor;
import org.lucenerust.opensearch.knn.search.processor.mmr.MMRKnnQueryTransformer;
import org.lucenerust.opensearch.knn.search.processor.mmr.MMROverSampleProcessor;
import org.lucenerust.opensearch.knn.search.processor.mmr.MMRQueryTransformer;
import org.lucenerust.opensearch.neural.processor.mmr.MMRNeuralQueryTransformer;
import org.lucenerust.opensearch.neural.mapper.SemanticFieldMapper;
import org.lucenerust.opensearch.neural.mappingtransformer.SemanticMappingTransformer;
import org.lucenerust.opensearch.neural.ml.resolver.DefaultSemanticModelResolver;
import org.lucenerust.opensearch.neural.ml.resolver.SemanticModelResolver;
import org.lucenerust.opensearch.neural.processor.factory.SemanticFieldProcessorFactory;
import org.lucenerust.opensearch.neural.settings.SemanticModelSelectionSettingsAccessor;
import org.lucenerust.opensearch.neural.HybridSearch;
import org.lucenerust.opensearch.neural.NeuralSearchSettings;
import org.opensearch.plugins.SearchPipelinePlugin;
import org.opensearch.cluster.metadata.IndexNameExpressionResolver;
import org.opensearch.cluster.metadata.MappingMetadata;
import org.opensearch.cluster.node.DiscoveryNodes;
import org.opensearch.common.settings.ClusterSettings;
import org.opensearch.common.settings.IndexScopedSettings;
import org.opensearch.common.settings.Setting;
import org.opensearch.common.settings.Settings;
import org.opensearch.common.settings.SettingsFilter;
import org.opensearch.core.common.unit.ByteSizeUnit;
import org.opensearch.core.common.unit.ByteSizeValue;
import org.lucenerust.opensearch.engine.AcceleratedEngineFactory;
import org.lucenerust.opensearch.engine.AcceleratedEngineSupport;
import org.lucenerust.opensearch.engine.AcceleratedIndexerFactory;
import org.lucenerust.opensearch.store.LocalKeySource;
import org.lucenerust.opensearch.store.AcceleratedEncryptedDirectoryFactory;
import org.lucenerust.opensearch.store.StoreCrypto;
import org.opensearch.index.IndexModule;
import org.opensearch.index.IndexSettings;
import org.opensearch.index.engine.EngineFactory;
import org.opensearch.index.shard.SearchOperationListener;
import org.opensearch.search.internal.SearchContext;
import org.opensearch.core.common.breaker.CircuitBreaker;
import org.opensearch.indices.IndexingMemoryController;
import org.opensearch.indices.breaker.BreakerSettings;
import org.opensearch.index.analysis.AnalyzerProvider;
import org.opensearch.index.analysis.TokenizerFactory;
import org.opensearch.indices.analysis.AnalysisModule;
import org.opensearch.plugins.ActionPlugin;
import org.opensearch.plugins.AnalysisPlugin;
import org.opensearch.plugins.CircuitBreakerPlugin;
import org.opensearch.plugins.EnginePlugin;
import org.opensearch.index.codec.CodecServiceFactory;
import org.lucenerust.opensearch.knn.codec.KnnCodecService;
import org.opensearch.plugins.IndexStorePlugin;
import org.opensearch.plugins.MapperPlugin;
import org.opensearch.index.mapper.Mapper;
import org.lucenerust.opensearch.knn.KnnQueryBuilder;
import org.lucenerust.opensearch.knn.KnnSettings;
import org.lucenerust.opensearch.knn.KnnTopVectorQuery;
import org.lucenerust.opensearch.knn.KnnVectorFieldMapper;
import org.lucenerust.opensearch.knn.DerivedSource;
import org.opensearch.index.TieredMergePolicyProvider;
import org.opensearch.index.shard.IndexSettingProvider;
import org.lucenerust.opensearch.knn.rest.KnnModelHandlers;
import org.lucenerust.opensearch.knn.KnnModels;
import org.lucenerust.opensearch.knn.rest.KnnRestHandlers;
import org.opensearch.action.ActionRequest;
import org.opensearch.core.action.ActionResponse;
import org.lucenerust.opensearch.neural.ml.MLCommonsClientAccessor;
import org.lucenerust.opensearch.neural.processor.factory.RerankProcessorFactory;
import org.lucenerust.opensearch.neural.processor.rerank.RerankProcessor;
import org.lucenerust.opensearch.neural.query.ext.RerankSearchExtBuilder;
import org.lucenerust.opensearch.neural.query.ext.SemanticHighlighterExtBuilder;
import org.lucenerust.opensearch.neural.query.ext.AgentStepsSearchExtBuilder;
import org.lucenerust.opensearch.neural.query.AgenticSearchQueryBuilder;
import org.lucenerust.opensearch.neural.processor.AgenticContextResponseProcessor;
import org.lucenerust.opensearch.ml.InferenceProcessors;
import org.lucenerust.opensearch.ml.InferenceExtension;
import org.lucenerust.opensearch.ml.GenerativeQAParamExtBuilder;
import org.lucenerust.opensearch.ml.RagProcessors;
import org.lucenerust.opensearch.neural.query.NeuralKNNQueryBuilder;
import org.lucenerust.opensearch.neural.query.NeuralQueryBuilder;
import org.lucenerust.opensearch.neural.query.NeuralSparseQueryBuilder;
import org.lucenerust.opensearch.ml.HfAnalysis;
import org.opensearch.index.analysis.PreBuiltAnalyzerProviderFactory;
import org.opensearch.index.analysis.PreConfiguredTokenizer;
import org.opensearch.plugins.IngestPlugin;
import org.lucenerust.opensearch.sparse.SparseCodecService;
import org.lucenerust.opensearch.sparse.SparseSettings;
import org.lucenerust.opensearch.sparse.SparseVectorFieldMapper;
import org.opensearch.plugins.Plugin;
import org.opensearch.plugins.ScriptPlugin;
import org.opensearch.plugins.SearchPlugin;
import org.opensearch.script.ScriptContext;
import org.opensearch.script.ScriptEngine;
import org.lucenerust.opensearch.knn.script.KnnScoringScriptEngine;
import org.opensearch.rest.RestController;
import org.opensearch.rest.RestHandler;
import org.opensearch.search.query.QueryPhaseSearcher;

import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;
import org.opensearch.common.SetOnce;

import java.net.URISyntaxException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import java.util.function.Supplier;

/**
 * accelerated-search for OpenSearch: serves the query phase of supported searches from the Rust engine
 * ({@link AcceleratedQueryPhaseSearcher}) and everything else from Lucene, and -- for an index created with
 * {@code index.engine.accelerated: true} -- indexes through the Rust writer ({@link
 * AcceleratedEngineFactory}).
 *
 * <p>The native library is loaded, and its ABI checked, in the constructor: a plugin whose library
 * is missing or stale stops the node at startup with one clear message rather than failing
 * searches later.
 */
public class AcceleratedSearchPlugin extends Plugin implements
    SearchPlugin,
    ActionPlugin,
    EnginePlugin,
    CircuitBreakerPlugin,
    AnalysisPlugin,
    IndexStorePlugin,
    MapperPlugin,
    IngestPlugin,
    ScriptPlugin,
    SearchPipelinePlugin,
    SystemIndexPlugin, org.opensearch.plugins.ClusterPlugin {
    /**
     * Whether this node serves Rust-engine indices with the Rust writer; {@code false} serves them
     * with OpenSearch's own engine -- a mixed cluster, one index.
     */
    public static final Setting<Boolean> NODE_ENGINE_ENABLED = Setting.boolSetting(
        "indices.engine.accelerated.node_enabled",
        true,
        Setting.Property.NodeScope
    );

    /**
     * Whether this node installs the stored-fields reader wrapper. An index takes one
     * reader wrapper ({@code IndexModule.setReaderWrapper} is set-once), which the security plugin
     * also claims for field- and document-level security; the default is on unless the security
     * plugin is installed beside this one.
     */
    public static final Setting<Boolean> NODE_FETCH_WRAPPER = Setting.boolSetting(
        "indices.fetch.accelerated_reader",
        true,
        Setting.Property.NodeScope
    );

    /**
     * Deprecated and ignored. The Rust engine now always reads {@code encrypted} shard files
     * through the page cache where {@code userfaultfd} is permitted, decrypting each chunk once as it
     * is read in, within {@link #NODE_PAGE_CACHE_SIZE}; elsewhere files are decrypted whole.
     */
    public static final Setting<Boolean> NODE_LAZY_DECRYPT = Setting.boolSetting(
        "indices.store.encrypted.lazy_decrypt",
        false,
        Setting.Property.NodeScope,
        Setting.Property.Deprecated
    );

    /** Deprecated and ignored: decrypted pages count against {@link #NODE_PAGE_CACHE_SIZE}. */
    public static final Setting<ByteSizeValue> NODE_DECRYPT_CACHE = Setting.byteSizeSetting(
        "indices.store.encrypted.decrypt_cache_size",
        new ByteSizeValue(512, ByteSizeUnit.MB),
        new ByteSizeValue(1, ByteSizeUnit.MB),
        new ByteSizeValue(Long.MAX_VALUE, ByteSizeUnit.BYTES),
        Setting.Property.NodeScope,
        Setting.Property.Deprecated
    );

    /**
     * Bytes the page cache keeps resident across every shard whose {@code index.store.read_mode}
     * is {@code page_cache}, and every {@code encrypted} shard (as decrypted pages); pages past it
     * are released and read again from disk on their next touch.
     */
    public static final Setting<ByteSizeValue> NODE_PAGE_CACHE_SIZE = Setting.byteSizeSetting(
        "indices.store.page_cache.size",
        new ByteSizeValue(1, ByteSizeUnit.GB),
        new ByteSizeValue(1, ByteSizeUnit.MB),
        new ByteSizeValue(Long.MAX_VALUE, ByteSizeUnit.BYTES),
        Setting.Property.NodeScope
    );

    /**
     * Bytes the aggregation segment cache keeps collected parts in, across every index on this node
     * that opts in with {@code index.search.aggregation_segment_cache.enabled}; least recently
     * used parts past it are dropped. 0 turns the cache off.
     */
    public static final Setting<ByteSizeValue> NODE_AGG_SEGMENT_CACHE_SIZE = Setting.byteSizeSetting(
        "indices.aggregation_segment_cache.size",
        new ByteSizeValue(256, ByteSizeUnit.MB),
        new ByteSizeValue(0, ByteSizeUnit.BYTES),
        new ByteSizeValue(Long.MAX_VALUE, ByteSizeUnit.BYTES),
        Setting.Property.NodeScope
    );

    /**
     * How the Rust engine advises the kernel to read each mapped shard file, by extension, as
     * {@code ext:advice} entries ({@code normal}, {@code random}, {@code sequential},
     * {@code willneed} or {@code auto}; {@code *} for every extension not listed, Lucene's
     * {@code org.apache.lucene.store.defaultReadAdvice}). Empty (the default) advises random reads
     * for the files a vector search reads a vector at a time ({@code vec}, {@code vex},
     * {@code ivv}, {@code veq}, {@code vqd}), {@code auto} for stored fields ({@code fdt}: random,
     * each fetched chunk read in whole, once the file is larger than an eighth of memory; the OS
     * read-ahead otherwise) and leaves every other file to the OS read-ahead. A list replaces the
     * whole table. Random advice helps once those files no longer fit in memory, most on
     * IOPS-capped volumes such as EBS gp3; on local NVMe with free memory it changes little.
     */
    public static final Setting<List<String>> NODE_READ_ADVICE = Setting.listSetting(
        "indices.store.mmap.read_advice",
        List.of(),
        java.util.function.Function.identity(),
        Setting.Property.NodeScope
    );

    /**
     * Whether a file advised random that is small next to available memory (at most an eighth of
     * it) is read in once when a shard opens, so a cold start still warms it in large reads.
     */
    public static final Setting<Boolean> NODE_WARM_RANDOM = Setting.boolSetting(
        "indices.store.mmap.warm_random",
        true,
        Setting.Property.NodeScope
    );

    private static final Logger logger = LogManager.getLogger(AcceleratedSearchPlugin.class);
    /** Per thread, the memory scopes of the fetch phases running on it, innermost first. */
    private static final ThreadLocal<java.util.ArrayDeque<NativeMemory.Scope>> FETCH_MEMORY = ThreadLocal.withInitial(java.util.ArrayDeque::new);

    private final KnnModels knnModels = new KnnModels();
    private final SetOnce<org.opensearch.cluster.service.ClusterService> clusterService = new SetOnce<>();
    private final SetOnce<IndexNameExpressionResolver> resolver = new SetOnce<>();

    private final NativeReaders readers = NativeReaders.shared();
    private final SearchStats stats = new SearchStats();
    /** Direct search from the REST layer for single-shard plain searches; null unless {@link DirectSearch#ENABLED} and the security plugin is absent. */
    private final DirectSearch directSearch;
    /** Direct search at the search action, after the security plugin: several shards and nodes; null when direct search is off. */
    private final DirectShardSearch directShardSearch;
    /** SQL answered from the REST layer; null with the security plugin or {@link AcceleratedSql#DIRECT} off. */
    private final AcceleratedSql.Direct sqlDirect;
    final FlightRuntime flight;
    /** The node's settings, for the highlighters that read node settings. */
    private final Settings nodeSettings;
    private final String libraryPath;
    private final boolean nodeEngineEnabled;
    private final boolean fetchWrapper;
    /** Whether stored fields are read natively at all ({@link #NODE_FETCH_WRAPPER}): through the index's wrapper, or the engine's searchers. */
    private final boolean nativeFetch;
    private final LocalKeySource.Config localKey;
    /**
     * Whether the stock k-NN plugin is installed beside this one: it then owns {@code knn_vector},
     * {@code knn} and the {@code knn} settings, and the Rust writer leaves its fields alone.
     */
    private final boolean stockKnn;
    /** Whether the stock ml-commons plugin is installed beside this one: it then serves {@code _plugins/_ml}. */
    private final boolean stockMl;

    private MLCommonsClientAccessor mlClient;
    private org.opensearch.core.xcontent.NamedXContentRegistry xContentRegistry;
    private SemanticMappingTransformer semanticMappingTransformer;
    private volatile SemanticModelResolver modelResolver;

    public AcceleratedSearchPlugin(Settings settings, Path configPath) {
        this.nodeSettings = settings;
        this.libraryPath = NativeLibrary.load(pluginDir());
        org.apache.lucene.util.Version host = org.apache.lucene.util.Version.LATEST;
        if (NativeAnalysis.setHostLucene(host.major, host.minor, host.bugfix) != NativeBridge.OK) {
            throw new IllegalStateException("could not tell the native library the node's Lucene version [" + host + "]");
        }
        this.stockKnn = stockKnnInstalled();
        this.stockMl = MlCommons.stockInstalled(pluginDir());
        if (stockKnn) {
            logger.info("accelerated-search: the k-NN plugin is installed; it serves knn_vector and knn");
            org.lucenerust.opensearch.engine.AcceleratedEngineSupport.refuseKnnVectorFields();
        } else {
            KnnTopVectorQuery.setNative(new KnnTopVectorQuery.NativeSearch() {
                @Override
                public org.lucenerust.opensearch.knn.KnnHitsQuery search(org.apache.lucene.search.IndexSearcher searcher, KnnTopVectorQuery q) {
                    return KnnEncoder.topHits(readers, searcher, q);
                }

                @Override
                public void readBuffersByLucene(org.apache.lucene.search.IndexSearcher searcher) throws java.io.IOException {
                    KnnEncoder.readBuffersByLucene(readers, searcher);
                }
            });
        }
        addDataPackDirs(configPath);
        this.nodeEngineEnabled = NODE_ENGINE_ENABLED.get(settings);
        final boolean stockCcrFollowers = AcceleratedEngineSupport.STOCK_CCR_FOLLOWERS.get(settings);
        if (stockCcrFollowers && nodeEngineEnabled == false) {
            throw new IllegalArgumentException(
                "[" + AcceleratedEngineSupport.STOCK_CCR_FOLLOWERS.getKey() + "] requires [" + NODE_ENGINE_ENABLED.getKey() + ": true]"
            );
        }
        AcceleratedEngineSupport.readFollowerEngine(settings);
        org.lucenerust.opensearch.engine.IndexFormatSettings.readNodeDefault(settings);
        boolean security = Files.isDirectory(pluginDir().resolveSibling("opensearch-security"));
        this.nativeFetch = NODE_FETCH_WRAPPER.exists(settings) ? NODE_FETCH_WRAPPER.get(settings) : true;
        // The index's one reader wrapper is the security plugin's when it is installed: stored
        // fields are then read natively one layer lower, in the engine's searchers, under it.
        this.fetchWrapper = nativeFetch && security == false;
        flight = FlightRuntime.create(settings, security, pluginDir());
        AcceleratedSql.install(readers, stats);
        AcceleratedSql.configureTimeout(AcceleratedSql.TIMEOUT.get(settings));
        NativeSql.configure(AcceleratedSql.MAX_ROWS.get(settings), AcceleratedSql.MEMORY_LIMIT.get(settings).getBytes(), 0);
        this.sqlDirect = AcceleratedSql.DIRECT.get(settings) && security == false
            ? new AcceleratedSql.Direct(clusterService::get, resolver::get) : null;
        DirectSearch direct = DirectSearch.ENABLED.get(settings) ? new DirectSearch(readers, stats, clusterService::get, resolver::get) : null;
        // The REST shortcut needs the node's one REST wrapper, which the security plugin claims; the search action's is always there.
        this.directSearch = direct != null && security == false ? direct : null;
        this.directShardSearch = direct == null ? null : new DirectShardSearch(direct, stats, clusterService::get, resolver::get, security);
        if (nativeFetch) {
            org.lucenerust.opensearch.engine.EngineFetchLayer.install(
                (indexSettings, reader) -> NativeStoredFieldsReader.wrap(
                    reader,
                    readers,
                    stats,
                    () -> indexSettings.getValue(FETCH_ENABLED),
                    indexSettings.isDerivedSourceEnabled()
                )
            );
        }
        AcceleratedIndexerFactory.verify(stockCcrFollowers);
        // The keystore is only open during startup.
        this.localKey = LocalKeySource.Config.fromNode(settings);
        // The FIPS build checks its crypto now: a node that cannot encrypt with validated modules
        // does not start.
        if (StoreCrypto.buildIsFips()) {
            logger.info("accelerated-search: encrypted store crypto is {}", StoreCrypto.get().description());
        }
        configureLazyDecrypt(settings);
        configurePageCache(settings);
        NativeMemory.install(settings, NativeStore.storePageCacheAvailable() ? NODE_PAGE_CACHE_SIZE.get(settings).getBytes() : 0);
        configureAggSegmentCache(settings);
        configureReadAdvice(settings);
    }

    private static void configureAggSegmentCache(Settings settings) {
        int rc = NativeStore.aggCacheSetBudget(NODE_AGG_SEGMENT_CACHE_SIZE.get(settings).getBytes());
        if (rc != 0) {
            throw new IllegalStateException("accelerated-search: cannot configure the aggregation segment cache (status " + rc + ")");
        }
    }

    private static void configureReadAdvice(Settings settings) {
        String spec = String.join(",", NODE_READ_ADVICE.get(settings));
        int rc = NativeStore.storeSetReadAdvice(spec, NODE_WARM_RANDOM.get(settings));
        if (rc != 0) {
            throw new IllegalArgumentException(
                "accelerated-search: invalid [" + NODE_READ_ADVICE.getKey() + "] " + spec + ": " + NativeBridge.lastError()
            );
        }
    }

    private static void configurePageCache(Settings settings) {
        int rc = NativeStore.storeSetPageCacheBudget(NODE_PAGE_CACHE_SIZE.get(settings).getBytes());
        if (rc != 0) {
            throw new IllegalStateException("accelerated-search: cannot configure the page cache (status " + rc + ")");
        }
        if (NativeStore.storePageCacheAvailable() == false) {
            logger.info("accelerated-search: userfaultfd is unavailable here; indices with index.store.read_mode [page_cache] stay mapped");
        }
    }

    private static void configureLazyDecrypt(Settings settings) {
        if (NativeStore.storeLazyDecryptActive() == false) {
            logger.info(
                "accelerated-search: userfaultfd is unavailable here; encrypted shard files are decrypted whole when opened"
            );
        }
    }

    /**
     * The {@code encrypted} store type: encryption at rest with keys from a KMS, which Lucene
     * and the Rust engine both read and write ({@link AcceleratedEncryptedDirectoryFactory}).
     */
    @Override
    public Map<String, DirectoryFactory> getDirectoryFactories() {
        return Map.of(AcceleratedEncryptedDirectoryFactory.TYPE, new AcceleratedEncryptedDirectoryFactory(localKey));
    }

    /**
     * The breaker the Rust writers' buffers are accounted to -- native memory the JVM's own breakers
     * cannot see. {@code breaker.indexing_buffers.limit} sets it. The default is three times
     * {@code indices.memory.index_buffer_size} (30% of the heap by default): a writer stalls
     * indexing once its buffered and flushing bytes pass twice its RAM buffer, as Lucene's does, so
     * under steady load the buffer sits near that bound, and the breaker must sit above it. It trips
     * on its own limit. The page cache's resident bytes are charged to it too ({@link
     * org.lucenerust.opensearch.store.PageCacheAccounting}), never refusing anything, and the
     * default limit adds {@code indices.store.page_cache.size} for them. The parent breaker adds
     * it in only with {@code indices.breaker.total.use_real_memory: false}; with the default
     * real-memory parent, native bytes are outside the heap it measures.
     */
    @Override
    public BreakerSettings getCircuitBreaker(Settings settings) {
        long defaultLimit = 3 * indexBufferBytes(settings) + NODE_PAGE_CACHE_SIZE.get(settings).getBytes();
        return BreakerSettings.updateFromSettings(
            new BreakerSettings(
                AcceleratedEngineSupport.BREAKER_NAME,
                defaultLimit,
                1.0,
                CircuitBreaker.Type.MEMORY,
                CircuitBreaker.Durability.TRANSIENT
            ),
            settings
        );
    }

    /** {@code indices.memory.index_buffer_size} in bytes, clamped as IndexingMemoryController clamps a percentage. */
    static long indexBufferBytes(Settings settings) {
        long bytes = IndexingMemoryController.INDEX_BUFFER_SIZE_SETTING.get(settings).getBytes();
        String raw = settings.get(IndexingMemoryController.INDEX_BUFFER_SIZE_SETTING.getKey());
        if (raw == null || raw.endsWith("%")) {
            bytes = Math.max(bytes, IndexingMemoryController.MIN_INDEX_BUFFER_SIZE_SETTING.get(settings).getBytes());
            long max = IndexingMemoryController.MAX_INDEX_BUFFER_SIZE_SETTING.get(settings).getBytes();
            if (max >= 0) {
                bytes = Math.min(bytes, max);
            }
        }
        return bytes;
    }

    @Override
    public void setCircuitBreaker(CircuitBreaker circuitBreaker) {
        AcceleratedEngineSupport.setBreaker(circuitBreaker);
    }

    /**
     * Settings a new index gets unless its request or templates set them: under the accelerated
     * engine, {@code index.codec.adaptive_doc_values} from {@code
     * indices.codec.adaptive_doc_values.default}; and k-NN's for a knn index ({@code
     * KNNPlugin.getAdditionalIndexSettingProviders}): derived source on, and gentler merges (vector
     * merges are CPU heavy).
     */
    @Override
    public Collection<IndexSettingProvider> getAdditionalIndexSettingProviders() {
        return List.of(new IndexSettingProvider() {
            @Override
            public Settings getAdditionalIndexSettings(String indexName, boolean isDataStreamIndex, Settings templateAndRequestSettings) {
                Settings.Builder added = Settings.builder();
                String adaptive = adaptiveDocValuesDefault(templateAndRequestSettings);
                if (adaptive != null) {
                    added.put(AcceleratedEngineSupport.ADAPTIVE_DOC_VALUES.getKey(), adaptive);
                }
                if (stockKnn == false && templateAndRequestSettings.getAsBoolean(KnnSettings.KNN_INDEX.getKey(), false)) {
                    added.put(KnnSettings.DERIVED_SOURCE.getKey(), true)
                        .put(TieredMergePolicyProvider.INDEX_MERGE_POLICY_MAX_MERGE_AT_ONCE_SETTING.getKey(), 10)
                        .put(TieredMergePolicyProvider.INDEX_MERGE_POLICY_FLOOR_SEGMENT_SETTING.getKey(), new ByteSizeValue(2, ByteSizeUnit.MB));
                }
                return added.build();
            }
        });
    }

    /**
     * The cluster's {@code indices.codec.adaptive_doc_values.default} for a new index that does not
     * set {@code index.codec.adaptive_doc_values} and is served by the accelerated engine, or
     * {@code null} to add nothing: {@code false} stores no setting, and neither does an index on
     * OpenSearch's engine (asked for, the node default, or a node serving accelerated indices with
     * OpenSearch's engine), so a node without the plugin opens it unchanged.
     */
    private String adaptiveDocValuesDefault(Settings templateAndRequestSettings) {
        org.opensearch.cluster.service.ClusterService cluster = clusterService.get();
        if (cluster == null || nodeEngineEnabled == false || AcceleratedEngineSupport.ADAPTIVE_DOC_VALUES.exists(templateAndRequestSettings)) {
            return null;
        }
        // As IndexSettings sees them: the node's settings (indices.engine.accelerated.default)
        // under the index's own.
        Settings effective = Settings.builder().put(cluster.getSettings()).put(templateAndRequestSettings).build();
        if (AcceleratedEngineSupport.servedByRust(effective) == false) {
            return null;
        }
        // Only `true` is stored: it is not stock-readable whatever the settings say. `auto` and `false`
        // stay out of the index, so a node without the plugin still opens it (an unknown index setting
        // would refuse its replicas); an index without the setting follows the cluster default.
        String value = cluster.getClusterSettings().get(AcceleratedEngineSupport.ADAPTIVE_DOC_VALUES_DEFAULT);
        return "true".equals(value) ? value : null;
    }

    /** Installs the indexer for segment-replication primaries and opted-in stock CCR followers. */
    @Override
    public void onIndexModule(IndexModule indexModule) {
        AcceleratedIndexerFactory.install(indexModule);
        org.lucenerust.opensearch.store.JvmSourceRelease.install(indexModule);
        if (directSearch != null) {
            directSearch.track(indexModule);
        }
        if (sqlDirect != null) {
            sqlDirect.track(indexModule);
        }
        if (stockKnn == false && DerivedSource.forIndex(indexModule.getSettings())) {
            indexModule.addIndexOperationListener(new DerivedSource.Listener(AcceleratedEngineSupport.REALTIME_SEARCH.get(indexModule.getSettings())));
        }
        // The fuzzy-set _id postings format is refused at creation (AcceleratedEngineSupport.unsupported); the
        // setting is dynamic, so turning it on later is refused too, rather than ignored.
        if (AcceleratedEngineSupport.servedByRust(indexModule.getSettings())) {
            indexModule.addSettingsUpdateConsumer(IndexSettings.INDEX_DOC_ID_FUZZY_SET_ENABLED_SETTING, enabled -> {}, enabled -> {
                if (enabled) {
                    throw new IllegalArgumentException(AcceleratedEngineSupport.FUZZY_SET_REFUSED);
                }
            });
        }
        routeHighlighting(indexModule);
        // Every searcher OpenSearch hands out for the index -- the fetch
        // phase's, the get API's -- reads stored fields natively while
        // index.fetch.accelerated is on, and with Lucene otherwise
        // (either way timed, SearchStats.fetchTime).
        if (nativeFetch) {
            FetchFlag flag = new FetchFlag(FETCH_ENABLED.get(indexModule.getSettings()));
            indexModule.addSettingsUpdateConsumer(FETCH_ENABLED, flag::set);
            if (fetchWrapper) {
                try {
                    indexModule.setReaderWrapper(indexService -> {
                        boolean derivedSource = indexService.getIndexSettings().isDerivedSourceEnabled();
                        return reader -> NativeStoredFieldsReader.wrap(reader, readers, stats, flag::enabled, derivedSource);
                    });
                    org.lucenerust.opensearch.engine.EngineFetchLayer.exempt(indexModule.getIndex().getUUID());
                } catch (SetOnce.AlreadySetException e) {
                    // Another plugin wrapped the index's readers first: its wrapper stays, and the
                    // engine's searchers read stored fields natively under it.
                    logger.info("accelerated-search: [{}] already has a reader wrapper; stored fields are read natively under it", indexModule.getIndex());
                }
            }
            {
                // The fetch phase reads its hits one at a time; announcing them first lets a
                // segment read by range fetch their stored fields together.
                indexModule.addSearchOperationListener(new SearchOperationListener() {
                    @Override
                    public void onPreFetchPhase(SearchContext context) {
                        NativeStoredFieldsReader.fetchStarted(stockKnn == false && DerivedSource.vectorsDropped(context), NativeStoredFieldsReader.sourceUnused(context), NativeStoredFieldsReader.sourceFilter(context));
                        // What the fetch phase's native reads hold is the request's: charged to its
                        // request breaker, under the node's off-heap bound, and stopped by a cancel.
                        FETCH_MEMORY.get().push(NativeMemory.open(context, "accelerated_fetch"));
                        if (flag.enabled() == false) {
                            return;
                        }
                        // `stored_fields: _none_`: the fetch phase reads no stored fields.
                        if (context.storedFieldsContext() != null && context.storedFieldsContext().fetchFields() == false) {
                            return;
                        }
                        if (context.docIdsToLoadSize() == 0) {
                            // A query and fetch on one shard picks its documents after this call: announce them at the first read.
                            NativeStoredFieldsReader.deferPrefetch(context);
                            return;
                        }
                        NativeStoredFieldsReader.prefetchFor(context);
                    }

                    @Override
                    public void onFetchPhase(SearchContext context, long tookInNanos) {
                        fetchEnded();
                    }

                    @Override
                    public void onFailedFetchPhase(SearchContext context) {
                        fetchEnded();
                    }

                    private void fetchEnded() {
                        NativeStoredFieldsReader.fetchEnded();
                        NativeMemory.Scope memory = FETCH_MEMORY.get().poll();
                        if (memory != null) {
                            memory.close();
                            stats.nativeMemory(memory.peak());
                        }
                    }
                });
            }
        }
    }

    /** A search's unified, plain and fvh highlighting run accelerated while index.highlight.accelerated is on. */
    private void routeHighlighting(IndexModule indexModule) {
        if (org.lucenerust.opensearch.highlight.HighlightRouting.available()) {
            FetchFlag highlight = new FetchFlag(HIGHLIGHT_ENABLED.get(indexModule.getSettings()));
            indexModule.addSettingsUpdateConsumer(HIGHLIGHT_ENABLED, highlight::set);
            indexModule.addSearchOperationListener(new SearchOperationListener() {
                @Override
                public void onPreFetchPhase(SearchContext context) {
                    if (highlight.enabled()) {
                        org.lucenerust.opensearch.highlight.HighlightRouting.route(context);
                    }
                }
            });
        }
    }

    /**
     * Whether a search's {@code unified} highlighting (the default highlighter), {@code plain} and
     * {@code fvh} highlighting run natively ({@code NativeUnifiedHighlighter}, {@code
     * NativePlainHighlighter}, {@code NativeFvhHighlighter});
     * off, OpenSearch's highlighters run them.
     */
    public static final Setting<Boolean> HIGHLIGHT_ENABLED = Setting.boolSetting(
        "index.highlight.accelerated",
        true,
        Setting.Property.IndexScope,
        Setting.Property.Dynamic
    );

    /** Whether the index's stored fields are read natively. */
    public static final Setting<Boolean> FETCH_ENABLED = Setting.boolSetting(
        "index.fetch.accelerated",
        true,
        Setting.Property.IndexScope,
        Setting.Property.Dynamic
    );

    /**
     * {@code KNNPlugin.getCustomCodecServiceFactory}: OpenSearch's engine writes a k-NN index's
     * vector fields in the formats their mappings resolve to, as the Rust writer does. neural-search's:
     * it writes an {@code index.sparse} index's segments with their clustered postings, as the Rust
     * writer does, so a {@code neural_sparse} search scores them as stock's does whichever engine
     * wrote them.
     */
    @Override
    public Optional<CodecServiceFactory> getCustomCodecServiceFactory(IndexSettings indexSettings) {
        if (stockKnn == false && KnnSettings.KNN_INDEX.get(indexSettings.getSettings())) {
            return Optional.of(KnnCodecService::new);
        }
        if (SparseSettings.SPARSE_INDEX.get(indexSettings.getSettings())) {
            return Optional.of(SparseCodecService::new);
        }
        return Optional.empty();
    }

    @Override
    public Optional<EngineFactory> getEngineFactory(IndexSettings indexSettings) {
        // A searchable snapshot is read-only: OpenSearch serves it with its ReadOnlyEngine, and its
        // segments, whichever engine wrote them, are searched through the store's directory. For a
        // stock CCR follower, CCR supplies the factory, which onIndexModule adapts.
        if (indexSettings.isRemoteSnapshot() || AcceleratedEngineSupport.usesStockFollowerFactory(indexSettings.getSettings())) {
            return Optional.empty();
        }
        Optional<EngineFactory> openSearch = AcceleratedEngineSupport.servesFollower(indexSettings.getSettings())
            ? Optional.of(AcceleratedEngineFactory.standardFollower())
            : Optional.empty();
        if (AcceleratedEngineSupport.useOpenSearchEngineForIndex(indexSettings.getSettings())) {
            return openSearch;
        }
        // An index that asks for the Rust engine gets it, or a creation error saying why not; one
        // that only inherits the node default falls back to OpenSearch's engine where the Rust
        // writer cannot serve it. Realtime search is the Rust engine's alone, so asking for it
        // asks for the engine: it is never dropped silently.
        boolean asked = AcceleratedEngineSupport.ENGINE_ENABLED.exists(indexSettings.getSettings())
            || indexSettings.getValue(AcceleratedEngineSupport.REALTIME_SEARCH);
        boolean sorted = indexSettings.getIndexSortConfig().hasIndexSort();
        if (asked == false) {
            if (AcceleratedEngineSupport.unsupported(indexSettings, sorted) != null) {
                return openSearch;
            }
            MappingMetadata mapping = indexSettings.getIndexMetadata().mapping();
            if (mapping != null && AcceleratedEngineSupport.unsupportedField(mapping.sourceAsMap()) != null) {
                return openSearch;
            }
        }
        return Optional.of(new AcceleratedEngineFactory(nodeEngineEnabled, AcceleratedEngineSupport.servesFollower(indexSettings.getSettings())));
    }

    /**
     * Where Rust looks for the analysis modules' data packs (their dictionaries, see
     * {@link AcceleratedAnalysis}): {@code <config>/accelerated-search/packs}, then the plugin's own {@code packs}
     * directory (a zip built with {@code -PdataPacks}).
     */
    static void addDataPackDirs(Path configPath) {
        List<Path> dirs = new ArrayList<>();
        if (configPath != null) {
            dirs.add(configPath.resolve("accelerated-search").resolve("packs"));
        }
        dirs.add(pluginDir().resolve("packs"));
        for (Path dir : dirs) {
            if (NativeStore.addDataPackDir(dir.toAbsolutePath().toString()) != 0) {
                logger.warn("accelerated-search: cannot add data pack directory [{}]: {}", dir, NativeBridge.lastError());
            }
        }
    }

    /** Whether the stock k-NN plugin is installed beside this one. */
    public static boolean stockKnnInstalled() {
        return Files.isDirectory(pluginDir().resolveSibling("opensearch-knn"));
    }

    private static Path pluginDir() {
        try {
            return Path.of(AcceleratedSearchPlugin.class.getProtectionDomain().getCodeSource().getLocation().toURI()).getParent();
        } catch (URISyntaxException e) {
            throw new IllegalStateException("accelerated-search: cannot locate the plugin directory", e);
        }
    }

    /** The {@code rust_*} tokenizers ({@link AcceleratedAnalysis#TOKENIZERS}): Rust on the index and query side alike. */
    @Override
    public Map<String, AnalysisModule.AnalysisProvider<TokenizerFactory>> getTokenizers() {
        if (stockMl) {
            return AcceleratedAnalysis.tokenizers();
        }
        Map<String, AnalysisModule.AnalysisProvider<TokenizerFactory>> tokenizers = new java.util.HashMap<>(AcceleratedAnalysis.tokenizers());
        tokenizers.putAll(HfAnalysis.tokenizers());
        return tokenizers;
    }

    /** ml-commons' pre-built {@code bert-uncased} and {@code mbert-uncased} tokenizers. */
    @Override
    public List<PreConfiguredTokenizer> getPreConfiguredTokenizers() {
        return stockMl ? List.of() : HfAnalysis.preConfiguredTokenizers();
    }

    /** ml-commons' pre-built {@code bert-uncased} and {@code mbert-uncased} analyzers. */
    @Override
    public List<PreBuiltAnalyzerProviderFactory> getPreBuiltAnalyzerProviderFactories() {
        return stockMl ? List.of() : HfAnalysis.preBuiltAnalyzers();
    }

    @Override
    public Map<String, AnalysisModule.AnalysisProvider<AnalyzerProvider<? extends org.apache.lucene.analysis.Analyzer>>> getAnalyzers() {
        if (stockMl) {
            return AcceleratedAnalysis.analyzers();
        }
        Map<String, AnalysisModule.AnalysisProvider<AnalyzerProvider<? extends org.apache.lucene.analysis.Analyzer>>> analyzers = new java.util.HashMap<>(AcceleratedAnalysis.analyzers());
        analyzers.putAll(HfAnalysis.analyzers());
        return analyzers;
    }

    /** OpenSearch's {@code unified}, {@code plain} and {@code fvh} highlighters run natively, which {@link #HIGHLIGHT_ENABLED} routes to. */
    @Override
    public Map<String, org.opensearch.search.fetch.subphase.highlight.Highlighter> getHighlighters() {
        return SearchHighlighters.highlighters(readers, stats, nodeSettings, mlClient());
    }

    @Override
    public Optional<QueryPhaseSearcher> getQueryPhaseSearcher() {
        return Optional.of(new AcceleratedQueryPhaseSearcher(readers, stats));
    }

    @Override
    public List<Setting<?>> getSettings() {
        List<Setting<?>> settings = new ArrayList<>(AcceleratedEncryptedDirectoryFactory.settings());
        settings.addAll(List.of(
            AcceleratedQueryPhaseSearcher.ENABLED,
            DirectSearch.ENABLED,
            AcceleratedSql.ENABLED,
            AcceleratedArrow.ENABLED,
            AcceleratedArrow.TABLES,
            AcceleratedSql.DIRECT,
            AcceleratedSql.MAX_ROWS,
            AcceleratedSql.MEMORY_LIMIT,
            AcceleratedSql.TIMEOUT,
            FETCH_ENABLED,
            HIGHLIGHT_ENABLED,
            org.lucenerust.opensearch.highlight.ExtendedHighlighting.ENABLED,
            ExtendedScripts.ENABLED,
            NODE_FETCH_WRAPPER,
            AcceleratedQueryPhaseSearcher.NATIVE_SHAPES,
            AcceleratedQueryPhaseSearcher.NATIVE_APPROXIMATE,
            AcceleratedQueryPhaseSearcher.AGG_SEGMENT_CACHE,
            NODE_AGG_SEGMENT_CACHE_SIZE,
            AcceleratedEngineSupport.ENGINE_ENABLED,
            AcceleratedEngineSupport.ENGINE_DEFAULT,
            AcceleratedEngineSupport.STOCK_CCR_FOLLOWERS,
            AcceleratedEngineSupport.FAULT_INJECTION,
            AcceleratedEngineSupport.REALTIME_SEARCH,
            AcceleratedEngineSupport.REALTIME_MAX_STALENESS,
            AcceleratedEngineSupport.ADAPTIVE_DOC_VALUES,
            AcceleratedEngineSupport.ADAPTIVE_DOC_VALUES_DEFAULT,
            AcceleratedEngineSupport.ZSTD_TERMS,
            AcceleratedEngineSupport.MERGE_LZ4_HIGH_COMPRESSION,
            org.lucenerust.opensearch.engine.IndexFormatSettings.INDEX_FORMAT,
            AcceleratedEngineSupport.PAGED_ZSTD_STORED_FIELDS,
            AcceleratedEngineSupport.STORE_MODE,
            AcceleratedEngineSupport.PARTITION_FIELD,
            AcceleratedEngineSupport.IVF_PARTITION_CLUSTERS,
            AcceleratedEngineSupport.HOT_TIER_MAX_MEMORY,
            AcceleratedEngineSupport.HOT_TIER_MIN_UPDATE_RATE,
            AcceleratedEngineSupport.NODE_HOT_TIER_MAX_MEMORY,
            AcceleratedEngineSupport.KNN_TARGET_RECALL,
            AcceleratedEngineSupport.KNN_RECALL_SAMPLE_RATE,
            AcceleratedEngineSupport.KNN_RECALL_CHECK_BUDGET,
            NODE_ENGINE_ENABLED,
            LocalKeySource.KEY,
            LocalKeySource.KEY_ID,
            NODE_LAZY_DECRYPT,
            NODE_DECRYPT_CACHE,
            NODE_PAGE_CACHE_SIZE,
            NativeMemory.OFF_HEAP_LIMIT,
            NODE_READ_ADVICE,
            NODE_WARM_RANDOM,
            org.lucenerust.opensearch.logs.LogsPreset.ENABLED,
            SparseSettings.SPARSE_INDEX
        ));
        settings.addAll(org.lucenerust.opensearch.js.JsScripts.settings());
        settings.addAll(NeuralSearchSettings.all());
        if (stockKnn == false) {
            settings.addAll(KnnSettings.settings());
        }
        settings.addAll(org.lucenerust.opensearch.engine.BpReorderSettings.settings());
        settings.addAll(org.lucenerust.opensearch.engine.SeqNoSettings.settings());
        settings.add(org.lucenerust.opensearch.engine.NativeIngest.SOURCE_PARSING);
        if (stockMl == false) {
            settings.addAll(MlSettings.all());
        }
        return settings;
    }

    /**
     * neural-search's {@code sparse_vector} field, which the Rust engine clusters and searches, and
     * k-NN's {@code knn_vector}, whose HNSW graphs it builds and searches.
     */
    @Override
    public Map<String, Mapper.TypeParser> getMappers() {
        Map<String, Mapper.TypeParser> mappers = new HashMap<>();
        mappers.put(SparseVectorFieldMapper.CONTENT_TYPE, new SparseVectorFieldMapper.TypeParser(nodeSettings, clusterService::get));
        mappers.put(MultiVectorFieldMapper.CONTENT_TYPE, new MultiVectorFieldMapper.TypeParser());
        mappers.put(org.lucenerust.opensearch.patterntext.PatternTextFieldMapper.CONTENT_TYPE, org.lucenerust.opensearch.patterntext.PatternTextFieldMapper.PARSER);
        mappers.put(SemanticFieldMapper.CONTENT_TYPE, new SemanticFieldMapper.TypeParser());
        mappers.put(HexIdFieldMapper.CONTENT_TYPE, HexIdFieldMapper.PARSER);
        mappers.put(
            org.lucenerust.opensearch.substring.AcceleratedWildcardFieldMapper.CONTENT_TYPE,
            org.lucenerust.opensearch.substring.AcceleratedWildcardFieldMapper.PARSER
        );
        if (stockKnn == false) {
            mappers.put(KnnVectorFieldMapper.CONTENT_TYPE, new KnnVectorFieldMapper.TypeParser(knnModels));
        }
        return mappers;
    }

    /** neural-search's semantic field: adds the {@code semantic_info} fields its model needs to the mapping. */
    @Override
    public List<org.opensearch.index.mapper.MappingTransformer> getMappingTransformers() {
        semanticMappingTransformer = new SemanticMappingTransformer(mlClient(), xContentRegistry);
        if (modelResolver != null) {
            semanticMappingTransformer.setModelResolver(modelResolver);
        }
        return List.of(semanticMappingTransformer);
    }

    /** neural-search's system ingest processor, which writes a semantic field's embeddings. */
    @Override
    public Map<String, org.opensearch.ingest.Processor.Factory> getSystemIngestProcessors(org.opensearch.ingest.Processor.Parameters parameters) {
        return Map.of(
            SemanticFieldProcessorFactory.PROCESSOR_FACTORY_TYPE,
            new SemanticFieldProcessorFactory(
                mlClient(),
                parameters.env,
                parameters.ingestService.getClusterService(),
                parameters.analysisRegistry,
                parameters.client
            )
        );
    }

    /** k-NN's {@code knn_vector} doc-value format, which a shard's {@code docvalue_fields} results carry. */
    @Override
    public List<org.opensearch.core.common.io.stream.NamedWriteableRegistry.Entry> getNamedWriteables() {
        var hexId = new org.opensearch.core.common.io.stream.NamedWriteableRegistry.Entry(
            org.opensearch.search.DocValueFormat.class,
            HexIdDocValueFormat.NAME,
            HexIdDocValueFormat::fromStream
        );
        if (stockKnn) {
            return List.of(hexId);
        }
        return List.of(
            hexId,
            new org.opensearch.core.common.io.stream.NamedWriteableRegistry.Entry(
                org.opensearch.search.DocValueFormat.class,
                org.lucenerust.opensearch.knn.KnnVectorFieldData.Format.NAME,
                org.lucenerust.opensearch.knn.KnnVectorFieldData.Format::fromStream
            )
        );
    }

    /**
     * neural-search's {@code neural_sparse}, {@code hybrid}, and, over the plugin's k-NN,
     * {@code neural} and {@code neural_knn_query}; k-NN's {@code knn}.
     */
    @Override
    public List<QuerySpec<?>> getQueries() {
        List<QuerySpec<?>> queries = new ArrayList<>();
        queries.add(new QuerySpec<>(NeuralSparseQueryBuilder.NAME, NeuralSparseQueryBuilder::new, NeuralSparseQueryBuilder::fromXContent));
        queries.add(new QuerySpec<>(MaxSimQueryBuilder.NAME, MaxSimQueryBuilder::new, MaxSimQueryBuilder::fromXContent));
        queries.add(
            new QuerySpec<>(
                org.lucenerust.opensearch.join.NativeJoinQueryBuilder.NAME,
                org.lucenerust.opensearch.join.NativeJoinQueryBuilder::new,
                org.lucenerust.opensearch.join.NativeJoinQueryBuilder::fromXContent
            )
        );
        queries.add(HybridSearch.query());
        if (stockKnn == false) {
            queries.add(new QuerySpec<>(KnnQueryBuilder.NAME, KnnQueryBuilder::new, KnnQueryBuilder::fromXContent));
            queries.add(new QuerySpec<>(NeuralQueryBuilder.NAME, NeuralQueryBuilder::new, NeuralQueryBuilder::fromXContent));
            queries.add(new QuerySpec<>(AgenticSearchQueryBuilder.NAME, AgenticSearchQueryBuilder::new, AgenticSearchQueryBuilder::fromXContent));
            queries.add(new QuerySpec<>(NeuralKNNQueryBuilder.NAME, NeuralKNNQueryBuilder::new, NeuralKNNQueryBuilder::fromXContent));
        }
        return queries;
    }

    /** neural-search's model-backed ingest processors and {@code text_chunking}. */
    @Override
    public Map<String, org.opensearch.ingest.Processor.Factory> getProcessors(org.opensearch.ingest.Processor.Parameters parameters) {
        var processors = new java.util.HashMap<>(org.lucenerust.opensearch.neural.NeuralProcessors.factories(parameters, mlClient()));
        if (!stockMl) processors.put(InferenceProcessors.TYPE, InferenceProcessors.ingest());
        return processors;
    }

    /** neural-search's {@code ext.rerank}, the query context a rerank processor reads. */
    @Override
    public List<SearchExtSpec<?>> getSearchExts() {
        List<SearchExtSpec<?>> exts = new ArrayList<>();
        if (!stockMl) {
            exts.add(new SearchExtSpec<>(RagProcessors.RESPONSE, org.lucenerust.opensearch.ml.GenerativeSearchResponse::new, parser -> {
                throw new UnsupportedOperationException("RAG answers are response extensions");
            }));
            exts.add(new SearchExtSpec<>(InferenceProcessors.TYPE, InferenceExtension::new, InferenceExtension::parse));
            exts.add(new SearchExtSpec<>(GenerativeQAParamExtBuilder.PARAMETER_NAME, GenerativeQAParamExtBuilder::new, GenerativeQAParamExtBuilder::parse));
        }
        exts.add(new SearchExtSpec<>(SemanticHighlighterExtBuilder.NAME, SemanticHighlighterExtBuilder::new, SemanticHighlighterExtBuilder::parse));
        exts.add(new SearchExtSpec<>(RerankSearchExtBuilder.PARAM_FIELD_NAME, RerankSearchExtBuilder::new, RerankSearchExtBuilder::parse));
        exts.add(new SearchExtSpec<>(AgentStepsSearchExtBuilder.AGENT_STEPS_FIELD_NAME, AgentStepsSearchExtBuilder::new, parser -> {
            throw new UnsupportedOperationException("AgentStepsSearchExtBuilder should not be parsed from request");
        }));
        if (stockKnn == false) {
            exts.add(new SearchExtSpec<>(MMRSearchExtBuilder.NAME, MMRSearchExtBuilder::new, MMRSearchExtBuilder::parse));
        }
        return exts;
    }

    /**
     * k-NN's system search processors: {@code knn_default_excludes}, which leaves knn_vector fields out
     * of a search's {@code _source} unless asked for, and MMR's oversampling request processor.
     */
    @Override
    public Map<String, org.opensearch.search.pipeline.SystemGeneratedProcessor.SystemGeneratedFactory<org.opensearch.search.pipeline.SearchRequestProcessor>> getSystemGeneratedRequestProcessors(
        Parameters parameters
    ) {
        if (stockKnn) {
            return Map.of();
        }
        Map<String, MMRQueryTransformer<? extends org.opensearch.index.query.QueryBuilder>> transformers = Map.of(
            KnnQueryBuilder.NAME,
            new MMRKnnQueryTransformer(),
            NeuralQueryBuilder.NAME,
            new MMRNeuralQueryTransformer()
        );
        return Map.of(
            KNNSourceExcludesProcessor.Factory.TYPE,
            new KNNSourceExcludesProcessor.Factory(clusterService.get(), resolver.get()),
            MMROverSampleProcessor.MMROverSampleProcessorFactory.TYPE,
            new MMROverSampleProcessor.MMROverSampleProcessorFactory(parameters.client, transformers)
        );
    }

    /** k-NN's MMR rerank response processor. */
    @Override
    public Map<String, org.opensearch.search.pipeline.SystemGeneratedProcessor.SystemGeneratedFactory<org.opensearch.search.pipeline.SearchResponseProcessor>> getSystemGeneratedResponseProcessors(
        Parameters parameters
    ) {
        return SearchHighlighters.processors(stockKnn, mlClient());
    }

    /** neural-search's {@code neural_query_enricher} and {@code neural_sparse_two_phase_processor}. */
    @Override
    public Map<String, org.opensearch.search.pipeline.Processor.Factory<org.opensearch.search.pipeline.SearchRequestProcessor>> getRequestProcessors(
        Parameters parameters
    ) {
        org.lucenerust.opensearch.neural.util.NeuralSearchClusterUtil.instance().setSearchPipelineService(parameters.searchPipelineService);
        return org.lucenerust.opensearch.neural.NeuralProcessors.requests(stockMl, () -> xContentRegistry);
    }

    /** The node's neural-search view of ml-commons; one per node, made on first use. */
    private synchronized MLCommonsClientAccessor mlClient() {
        if (mlClient == null) {
            mlClient = new MLCommonsClientAccessor(() -> {
                if (stockMl) {
                    throw new IllegalStateException(
                        "neural search runs models through the accelerated-search plugin's ml-commons, which stands down when opensearch-ml is installed; remove opensearch-ml to use model inference"
                    );
                }
                return MlCommons.get();
            });
        }
        return mlClient;
    }

    @Override
    public java.util.Collection<Object> createComponents(
        org.opensearch.transport.client.Client client,
        org.opensearch.cluster.service.ClusterService clusterService,
        org.opensearch.threadpool.ThreadPool threadPool,
        org.opensearch.watcher.ResourceWatcherService resourceWatcherService,
        org.opensearch.script.ScriptService scriptService,
        org.opensearch.core.xcontent.NamedXContentRegistry xContentRegistry,
        org.opensearch.env.Environment environment,
        org.opensearch.env.NodeEnvironment nodeEnvironment,
        org.opensearch.core.common.io.stream.NamedWriteableRegistry namedWriteableRegistry,
        IndexNameExpressionResolver indexNameExpressionResolver,
        Supplier<org.opensearch.repositories.RepositoriesService> repositoriesServiceSupplier
    ) {
        this.clusterService.set(clusterService);
        knnModels.initialize(client, clusterService);
        this.resolver.set(indexNameExpressionResolver);
        AcceleratedEngineSupport.setAdaptiveDocValuesDefault(clusterService.getClusterSettings().get(AcceleratedEngineSupport.ADAPTIVE_DOC_VALUES_DEFAULT));
        clusterService.getClusterSettings()
            .addSettingsUpdateConsumer(AcceleratedEngineSupport.ADAPTIVE_DOC_VALUES_DEFAULT, AcceleratedEngineSupport::setAdaptiveDocValuesDefault);
        clusterService.getClusterSettings()
            .addSettingsUpdateConsumer(
                NativeMemory.OFF_HEAP_LIMIT,
                v -> NativeMemory.applyLimit(
                    v,
                    NativeStore.storePageCacheAvailable() ? NODE_PAGE_CACHE_SIZE.get(environment.settings()).getBytes() : 0
                )
            );
        if (stockKnn == false) {
            KnnSettings.setFaissStockLayout(clusterService.getClusterSettings().get(KnnSettings.FAISS_STOCK_LAYOUT));
            clusterService.getClusterSettings().addSettingsUpdateConsumer(KnnSettings.FAISS_STOCK_LAYOUT, KnnSettings::setFaissStockLayout);
        }
        HybridSearch.initialize(threadPool);
        if (directShardSearch != null) {
            directShardSearch.executor(threadPool.executor(org.opensearch.threadpool.ThreadPool.Names.SEARCH));
        }
        if (directSearch != null) {
            directSearch.executor(threadPool.executor(org.opensearch.threadpool.ThreadPool.Names.SEARCH));
        }
        org.lucenerust.opensearch.store.PageCacheAccounting.start(threadPool);
        NeuralQueryBuilder.initialize(mlClient());
        NeuralSparseQueryBuilder.initialize(mlClient());
        this.xContentRegistry = xContentRegistry;
        modelResolver = new DefaultSemanticModelResolver(new SemanticModelSelectionSettingsAccessor(clusterService));
        if (semanticMappingTransformer != null) {
            semanticMappingTransformer.setModelResolver(modelResolver);
        }
        org.lucenerust.opensearch.painless.PainlessScore.initialize(scriptService);
        org.lucenerust.opensearch.js.JsScripts.install(scriptService, clusterService.getSettings());
        if (org.lucenerust.opensearch.logs.LogsPreset.ENABLED.get(environment.settings())) {
            clusterService.addListener(new org.lucenerust.opensearch.logs.LogsPreset(client));
        }
        if (stockMl == false) {
            Path runtime = Path.of(libraryPath).resolveSibling(System.mapLibraryName("onnxruntime"));
            MlCommons.initialize(client, clusterService, threadPool, scriptService, environment.dataFiles()[0], runtime, xContentRegistry);
        }
        List<Object> components = new ArrayList<>(
            org.lucenerust.opensearch.neural.NeuralStats.initialize(clusterService, indexNameExpressionResolver, environment.settings())
        );
        if (flight != null) components.add(flight.leases);
        return components;
    }

    /**
     * The REST layer's hook for {@link DirectSearch}: the one place a request can be answered before the search
     * action exists. Deprecated in OpenSearch with no replacement for this; the wrapper only forwards unless the
     * node setting is on.
     */
    @Override
    @SuppressWarnings("removal")
    public java.util.function.UnaryOperator<org.opensearch.rest.RestHandler> getRestHandlerWrapper(
        org.opensearch.common.util.concurrent.ThreadContext threadContext
    ) {
        if (directSearch == null) {
            return null;
        }
        return handler -> new org.opensearch.rest.RestHandler() {
            @Override
            public void handleRequest(
                org.opensearch.rest.RestRequest request,
                org.opensearch.rest.RestChannel channel,
                org.opensearch.transport.client.node.NodeClient client
            ) throws Exception {
                if (directSearch.handle(request, channel, () -> handler.handleRequest(request, channel, client)) == false) {
                    handler.handleRequest(request, channel, client);
                }
            }

            @Override
            public java.util.List<Route> routes() {
                return handler.routes();
            }
        };
    }

    /**
     * Marks the node as running this plugin, so a coordinating node sends the plugin's own query
     * wrappers ({@code accelerated_join}) only where every data node can read them.
     */
    @Override
    public Settings additionalSettings() {
        return Settings.builder().put("node.attr." + org.lucenerust.opensearch.join.JoinRequestFilter.NODE_ATTRIBUTE, "true").build();
    }

    /** Shards of an index with plugin-only settings or field types stay off nodes without the plugin. */
    @Override
    public java.util.Collection<org.opensearch.cluster.routing.allocation.decider.AllocationDecider> createAllocationDeciders(Settings settings, ClusterSettings clusterSettings) {
        return List.of(new org.lucenerust.opensearch.join.PluginOnlyIndexDecider());
    }

    /** Gives {@link DirectRequestCache} and {@link DirectGuard} the node services the plugin is not otherwise handed. */
    @Override
    public java.util.Collection<org.opensearch.common.inject.Module> createGuiceModules() {
        return List.of(binder -> {
            binder.bind(DirectRequestCache.Holder.class).asEagerSingleton();
            binder.bind(DirectGuard.Holder.class).asEagerSingleton();
            if (directShardSearch != null) {
                binder.bind(DirectShardSearch.Holder.class).asEagerSingleton();
            }
        });
    }

    @Override
    public List<org.opensearch.action.support.ActionFilter> getActionFilters() {
        List<org.opensearch.action.support.ActionFilter> filters = new ArrayList<>(List.of(
            new RealtimePrimaryFilter(clusterService::get, resolver::get),
            HybridSearch.requestFilter(),
            new org.lucenerust.opensearch.join.JoinRequestFilter(clusterService::get)
        ));
        if (directShardSearch != null) {
            filters.add(directShardSearch);
        }
        return filters;
    }

    @Override
    public List<org.opensearch.threadpool.ExecutorBuilder<?>> getExecutorBuilders(Settings settings) {
        return AcceleratedExecutors.builders(settings, flight != null, stockKnn, stockMl);
    }

    /** k-NN's concurrent search decider: {@code auto} mode searches a knn query's segments concurrently. */
    @Override
    public Optional<org.opensearch.search.deciders.ConcurrentSearchRequestDecider.Factory> getConcurrentSearchRequestDeciderFactory() {
        return stockKnn ? Optional.empty() : Optional.of(new org.lucenerust.opensearch.knn.KnnConcurrentSearchDecider.Factory());
    }

    @Override
    public List<org.opensearch.search.query.QueryCollectorContextSpecFactory> getCollectorContextSpecFactories() {
        return List.of(HybridSearch.collectorContextSpecFactory());
    }

    @Override
    public Map<String, org.opensearch.search.pipeline.Processor.Factory<org.opensearch.search.pipeline.SearchPhaseResultsProcessor>> getSearchPhaseResultsProcessors(
        Parameters parameters
    ) {
        return HybridSearch.phaseResultsProcessors();
    }

    @Override
    public Map<String, org.opensearch.search.pipeline.Processor.Factory<org.opensearch.search.pipeline.SearchResponseProcessor>> getResponseProcessors(
        Parameters parameters
    ) {
        Map<String, org.opensearch.search.pipeline.Processor.Factory<org.opensearch.search.pipeline.SearchResponseProcessor>> processors =
            new java.util.HashMap<>(HybridSearch.responseProcessors());
        processors.put(RerankProcessor.TYPE, new RerankProcessorFactory(mlClient(), parameters.searchPipelineService.getClusterService()));
        if (!stockMl) {
            processors.put(InferenceProcessors.TYPE, InferenceProcessors.response());
            processors.put(RagProcessors.RESPONSE, RagProcessors.response());
        }
        processors.put(AgenticContextResponseProcessor.TYPE, new AgenticContextResponseProcessor.Factory());
        return processors;
    }

    @Override
    public List<RestHandler> getRestHandlers(
        Settings settings,
        RestController restController,
        ClusterSettings clusterSettings,
        IndexScopedSettings indexScopedSettings,
        SettingsFilter settingsFilter,
        IndexNameExpressionResolver indexNameExpressionResolver,
        Supplier<DiscoveryNodes> nodesInCluster
    ) {
        List<RestHandler> handlers = new ArrayList<>();
        handlers.add(new RestStatsAction(stats, readers, libraryPath)
            .withFlightStats(() -> flight == null ? java.util.Map.of() : flight.service().stats()));
        if (AcceleratedSql.ENABLED.get(settings)) {
            handlers.add(new AcceleratedSql.Rest(sqlDirect));
        }
        handlers.add(org.lucenerust.opensearch.neural.NeuralStats.restHandler());
        handlers.add(new org.lucenerust.opensearch.sparse.SparseShardsTransport.Rest(true));
        handlers.add(new org.lucenerust.opensearch.sparse.SparseShardsTransport.Rest(false));
        if (stockKnn == false) {
            handlers.addAll(KnnRestHandlers.all(clusterService::get, indexNameExpressionResolver));
            handlers.addAll(KnnModelHandlers.all(clusterService::get));
        }
        if (stockMl == false) {
            handlers.addAll(MlRestHandlers.all());
        }
        return handlers;
    }

    @Override
    public List<ActionHandler<? extends ActionRequest, ? extends ActionResponse>> getActions() {
        List<ActionHandler<? extends ActionRequest, ? extends ActionResponse>> actions = new ArrayList<>();
        if (flight != null) actions.add(new ActionHandler<>(AcceleratedArrow.Action.INSTANCE, AcceleratedArrow.Transport.class));
        actions.add(new ActionHandler<>(AcceleratedSql.Action.INSTANCE, AcceleratedSql.TransportAction.class));
        actions.add(org.lucenerust.opensearch.neural.NeuralStats.actionHandler());
        actions.add(
            new ActionHandler<>(
                org.lucenerust.opensearch.sparse.SparseShardsTransport.WarmupAction.INSTANCE,
                org.lucenerust.opensearch.sparse.SparseShardsTransport.WarmupTransportAction.class
            )
        );
        actions.add(
            new ActionHandler<>(
                org.lucenerust.opensearch.sparse.SparseShardsTransport.ClearCacheAction.INSTANCE,
                org.lucenerust.opensearch.sparse.SparseShardsTransport.ClearCacheTransportAction.class
            )
        );
        if (stockKnn == false) {
            KnnRestHandlers.register(actions);
        }
        if (stockMl == false) {
            actions.addAll(MlActions.handlers());
        }
        return actions;
    }

    /** ml-commons' system indices, unless the stock ml-commons plugin registers them. */
    @Override
    public Collection<SystemIndexDescriptor> getSystemIndexDescriptors(Settings settings) {
        return stockMl ? List.of() : MlIndices.descriptors();
    }

    /** ml-commons' {@code ml} node role. */
    @Override
    public Set<DiscoveryNodeRole> getRoles() {
        return stockMl ? Set.of() : Set.of(MlCommons.ML_ROLE);
    }

    @Override
    public void close() {
        if (flight == null) readers.closeAll();
        else flight.shutdown(readers);
        if (stockMl == false) {
            MlCommons.closeIfInitialized();
        }
    }

    /** k-NN's {@code knn} script language ({@code knn_score}), unless the stock k-NN plugin serves it. */
    @Override
    public ScriptEngine getScriptEngine(Settings settings, Collection<ScriptContext<?>> contexts) {
        return stockKnn ? null : new KnnScoringScriptEngine();
    }
}
