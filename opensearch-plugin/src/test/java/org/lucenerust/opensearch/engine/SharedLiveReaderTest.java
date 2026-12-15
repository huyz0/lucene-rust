/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.engine;

import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.store.ByteBuffersDirectory;
import org.junit.Test;
import org.opensearch.common.lucene.index.OpenSearchDirectoryReader;
import org.opensearch.core.index.shard.ShardId;

import static org.junit.Assert.*;

public class SharedLiveReaderTest {
    @Test
    public void strictViewCannotBePublishedAcrossAMutationOrRefresh() throws Exception {
        SharedLiveReader cache = new SharedLiveReader();
        ShardId shard = new ShardId("strict", "uuid", 0);
        try (var dir = new ByteBuffersDirectory();
             var writer = new IndexWriter(dir, new IndexWriterConfig());
             var base = OpenSearchDirectoryReader.wrap(DirectoryReader.open(writer), shard);
             var view = OpenSearchDirectoryReader.wrap(DirectoryReader.open(writer), shard)) {
            long before = cache.generation();
            assertNull(cache.take(before, 0, base));
            assertNull(cache.keep(before, 0, base, null));
            assertNull(cache.take(before, 0, base).reader());
            assertNull(cache.take(before, 0, view));

            // A write completes while another search is building its view.
            cache.changed();
            long after = cache.generation();
            assertNull(cache.keep(before, 0, base, view));
            assertEquals(1, view.getRefCount());
            assertNull(cache.take(after, 0, base));
            assertNull(cache.keep(after, 0, base, view));
            assertNull(cache.take(after, 42, base));
            var active = cache.take(after, 0, base);
            assertSame(view, active.reader());
            assertEquals(3, view.getRefCount());

            // Refresh drops the cache reference, never the active search's.
            cache.clear(false).decRef();
            assertEquals(2, view.getRefCount());
            assertNull(cache.keep(after, 0, base, view));
            assertNull(cache.take(cache.generation(), 0, base));
            active.reader().decRef();
            cache.clear(true);
            assertNull(cache.keep(cache.generation(), 0, base, view));
            assertEquals(1, view.getRefCount());
        }
    }
}
