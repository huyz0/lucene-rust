/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.lang.foreign.MemorySegment;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.Set;
import java.util.concurrent.atomic.AtomicInteger;

import org.apache.lucene.index.IndexReader;
import org.opensearch.common.settings.Setting;

/** Optional decoded stored fields for immutable leaves. Never caches authorization, hit selection or response JSON. */
final class DirectDocs {
    static final Setting<Integer> MB = Setting.intSetting(
        "search.accelerated.direct.source_cache_mb", 0, 0, 1024, Setting.Property.NodeScope);
    static volatile long limit;
    static volatile long bytes, hits, misses, evictions;
    private static final Set<IndexReader.CacheKey> readers = new HashSet<>();
    private static final LinkedHashMap<Key, Entry> docs = new LinkedHashMap<>(256, .75f, true);

    record Key(IndexReader.CacheKey reader, int doc) {}

    // The response owns the first reference. Eviction never revokes a pending Netty write.
    static final class Entry {
        final MemorySegment data;
        final AtomicInteger refs = new AtomicInteger(1);

        Entry(MemorySegment data) {
            this.data = data;
        }

        void release() {
            if (refs.decrementAndGet() == 0) SourceLease.free(data);
        }
    }

    static synchronized Entry acquire(Key key) {
        Entry e = docs.get(key);
        if (e != null) {
            hits++;
            e.refs.incrementAndGet();
        } else {
            misses++;
        }
        return e;
    }

    static synchronized void remember(IndexReader.CacheHelper helper, Key key, Entry e) {
        long n = e.data.byteSize();
        if (n > limit || docs.containsKey(key)) return;
        if (!readers.contains(key.reader())) {
            helper.addClosedListener(DirectDocs::invalidate);
            readers.add(key.reader());
        }
        while (bytes > limit - n) {
            drop(docs.pollFirstEntry().getValue());
            evictions++;
        }
        docs.put(key, e);
        e.refs.incrementAndGet();
        bytes += n;
    }

    private static void drop(Entry e) {
        bytes -= e.data.byteSize();
        e.release();
    }

    private static synchronized void invalidate(IndexReader.CacheKey reader) {
        readers.remove(reader);
        var it = docs.entrySet().iterator();
        while (it.hasNext()) {
            var item = it.next();
            if (item.getKey().reader() == reader) {
                it.remove();
                drop(item.getValue());
            }
        }
    }
}
