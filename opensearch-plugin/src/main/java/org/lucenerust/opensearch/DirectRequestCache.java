/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.io.IOException;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.util.Map;
import java.util.TreeMap;

import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;
import org.apache.lucene.index.DirectoryReader;
import org.opensearch.common.CheckedConsumer;
import org.opensearch.common.inject.Inject;
import org.opensearch.core.common.bytes.BytesArray;
import org.opensearch.core.common.bytes.BytesReference;
import org.opensearch.core.common.io.stream.StreamInput;
import org.opensearch.core.common.io.stream.StreamOutput;
import org.opensearch.index.IndexService;
import org.opensearch.index.shard.IndexShard;
import org.opensearch.indices.IndicesRequestCache;
import org.opensearch.indices.IndicesService;
import org.opensearch.rest.RestRequest;
import org.opensearch.search.builder.SearchSourceBuilder;

/**
 * The shard request cache for {@link DirectSearch}: a direct {@code size: 0} search is cached in OpenSearch's own
 * {@code IndicesRequestCache}, so the cache's size limit, expiry, statistics, {@code _cache/clear} and the drop at a
 * refresh are the ones every request has. A search answered from it costs what the REST layer costs; without it a
 * dashboard's repeated aggregation request ran again on every refresh.
 *
 * <p>Only aggregation requests are cached: a plain count costs the native pass about 30 microseconds, less than a
 * lookup. What stock caches, this caches: a search with {@code size: 0} (or {@code request_cache=true}) on an index whose
 * {@code index.requests.cache.enable} is on, never one with {@code request_cache=false}, and never one that reads
 * the clock ({@code now}), whose answer changes with no new reader. The entry is the counts and the aggregations'
 * JSON, under a key of its own that no ordinary search produces; the response's {@code took} is the hit's.
 */
public final class DirectRequestCache {
    private static final Logger logger = LogManager.getLogger(DirectRequestCache.class);
    private static final byte[] MAGIC = "accelerated-direct\u0000".getBytes(StandardCharsets.UTF_8);
    private static final Method CACHE;
    private static volatile IndicesService indices;

    static {
        Method method = null;
        try {
            method = IndicesService.class.getDeclaredMethod(
                "cacheShardLevelResult", IndexShard.class, DirectoryReader.class, BytesReference.class, CheckedConsumer.class
            );
            method.setAccessible(true);
        } catch (ReflectiveOperationException | RuntimeException e) {
            logger.warn("accelerated-search: the shard request cache is not reachable from direct searches ({})", e.toString());
        }
        CACHE = method;
    }

    /** Hands the node's {@link IndicesService} to this class; bound as an eager singleton in the plugin's Guice module. */
    public static final class Holder {
        @Inject
        public Holder(IndicesService service) {
            indices = service;
        }
    }

    /** The loader found a search it leaves to OpenSearch. */
    private static final class Declined extends RuntimeException {
        Declined() {
            super(null, null, false, false);
        }
    }

    /** A native-side failure inside the loader, carried through the cache's checked signature. */
    private static final class Failed extends RuntimeException {
        Failed(Exception cause) {
            super(cause);
        }
    }

    private DirectRequestCache() {}

    /** Whether a search with this body and these parameters may be cached; false for anything stock would not cache. */
    static boolean eligible(IndexService service, SearchSourceBuilder source, RestRequest request, int room) {
        if (CACHE == null || indices == null || room != 0 || source.aggregations() == null) {
            return false;
        }
        String asked = request.param("request_cache");
        if ("false".equals(asked) || asked != null && "true".equals(asked) == false) {
            return false;
        }
        if (IndicesRequestCache.INDEX_CACHE_REQUEST_ENABLED_SETTING.get(service.getIndexSettings().getSettings()) == false) {
            return false;
        }
        // A date-math "now" in the query or an aggregation changes the answer without a new reader.
        return source.toString().contains("now") == false;
    }

    /** What the cached answer is keyed by: the body as OpenSearch parsed it and every query-string parameter. */
    static BytesReference key(SearchSourceBuilder source, RestRequest request) throws IOException {
        StringBuilder text = new StringBuilder(source.toString());
        for (Map.Entry<String, String> param : new TreeMap<>(request.params()).entrySet()) {
            text.append('\n').append(param.getKey()).append('=').append(param.getValue());
        }
        byte[] body = text.toString().getBytes(StandardCharsets.UTF_8);
        byte[] key = new byte[MAGIC.length + body.length];
        System.arraycopy(MAGIC, 0, key, 0, MAGIC.length);
        System.arraycopy(body, 0, key, MAGIC.length, body.length);
        return new BytesArray(key);
    }

    /** The loader's search: null leaves the request to OpenSearch. */
    @FunctionalInterface
    interface Search {
        DirectResponse.Hits run() throws Exception;
    }

    /**
     * The cached answer for this reader and key, or the search's, which is then cached. Null when the search
     * declines; a failure of the search is thrown as it is.
     */
    static DirectResponse.Hits answer(IndexShard shard, DirectoryReader reader, BytesReference key, Search search) throws Exception {
        CheckedConsumer<StreamOutput, IOException> loader = out -> {
            DirectResponse.Hits hits;
            try {
                hits = search.run();
            } catch (IOException | RuntimeException e) {
                throw e;
            } catch (Exception e) {
                throw new Failed(e);
            }
            if (hits == null || hits.sort() != null || hits.fields() != null) {
                throw new Declined();
            }
            for (long count : hits.counts()) {
                out.writeLong(count);
            }
            out.writeOptionalString(hits.aggregations());
        };
        BytesReference stored;
        try {
            stored = (BytesReference) CACHE.invoke(indices, shard, reader, key, loader);
        } catch (InvocationTargetException e) {
            Throwable cause = e.getCause();
            if (cause instanceof Declined) {
                return null;
            }
            if (cause instanceof Failed failed) {
                throw (Exception) failed.getCause();
            }
            if (cause instanceof Exception exception) {
                throw exception;
            }
            throw e;
        }
        try (StreamInput in = stored.streamInput()) {
            long[] counts = new long[5];
            for (int i = 0; i < counts.length; i++) {
                counts[i] = in.readLong();
            }
            String aggregations = in.readOptionalString();
            return new DirectResponse.Hits(new int[1], new float[1], counts, null, null, aggregations);
        }
    }
}
