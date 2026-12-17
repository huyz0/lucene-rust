/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.store;

import java.util.Deque;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentLinkedDeque;

import org.apache.lucene.store.Directory;
import org.apache.lucene.store.FilterDirectory;
import org.opensearch.common.settings.Settings;
import org.opensearch.core.index.shard.ShardId;
import org.opensearch.index.IndexModule;
import org.opensearch.index.shard.IndexEventListener;
import org.opensearch.index.shard.IndexShard;

/**
 * Unbinds a searchable snapshot shard's directory from {@link JvmSources} when its store closes,
 * that is once its last searcher is released, so a search still running on a closing shard reads
 * on as it does on stock.
 */
public final class JvmSourceRelease implements IndexEventListener {
    // A shard id can close, reopen and close again before the first store closes: stores close in
    // the order their shards did.
    private final Map<ShardId, Deque<Directory>> closing = new ConcurrentHashMap<>();

    private JvmSourceRelease() {}

    /** Adds the listener to a searchable snapshot index's module. */
    public static void install(IndexModule module) {
        if (IndexModule.Type.REMOTE_SNAPSHOT.match(module.getSettings())) {
            module.addIndexEventListener(new JvmSourceRelease());
        }
    }

    @Override
    public void beforeIndexShardClosed(ShardId shardId, IndexShard shard, Settings settings) {
        if (shard != null) {
            closing.computeIfAbsent(shardId, id -> new ConcurrentLinkedDeque<>()).add(FilterDirectory.unwrap(shard.store().directory()));
        }
    }

    @Override
    public void onStoreClosed(ShardId shardId) {
        Deque<Directory> dirs = closing.get(shardId);
        Directory dir = dirs == null ? null : dirs.poll();
        if (dir != null) {
            JvmSources.release(dir);
        }
        closing.computeIfPresent(shardId, (id, d) -> d.isEmpty() ? null : d);
    }
}
