/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.engine;

import org.opensearch.common.lucene.index.OpenSearchDirectoryReader;
import java.util.concurrent.atomic.AtomicLong;

/** One reader per writer. Strict searches validate a write generation before opening a native
 * view. With bounded staleness the native handle decides which searches can share a reader. */
final class SharedLiveReader {
    private final AtomicLong generation = new AtomicLong();
    private Entry kept;
    private boolean closed;

    /** A null reader records a successful empty view. The supplier already owns its base. */
    record Entry(long generation, long handle, OpenSearchDirectoryReader base, OpenSearchDirectoryReader reader) {}

    long generation() {
        return generation.get();
    }

    /** Called after native application and before acknowledging the write. */
    void changed() {
        generation.incrementAndGet();
    }

    /** Returns a reference for the caller, or null on a miss. Handle zero denotes strict mode. */
    synchronized Entry take(long stamp, long handle, OpenSearchDirectoryReader base) {
        if (kept == null || kept.generation != stamp || kept.handle != handle || kept.base != base) {
            return null;
        }
        return kept.reader == null || kept.reader.tryIncRef() ? kept : null;
    }

    /** Never install a view opened across a write or refresh. Release the old reference outside the lock. */
    synchronized OpenSearchDirectoryReader keep(long stamp, long handle, OpenSearchDirectoryReader base,
                                               OpenSearchDirectoryReader reader) {
        if (closed || stamp != generation()) {
            return null;
        }
        if (reader != null) {
            reader.incRef();
        }
        OpenSearchDirectoryReader old = kept == null ? null : kept.reader;
        kept = new Entry(stamp, handle, base, reader);
        return old;
    }

    synchronized OpenSearchDirectoryReader clear(boolean close) {
        closed |= close;
        changed();
        OpenSearchDirectoryReader old = kept == null ? null : kept.reader;
        kept = null;
        return old;
    }
}
