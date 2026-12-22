/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.io.IOException;
import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;

import org.opensearch.common.lease.Releasable;
import org.opensearch.core.common.bytes.DirectResponseBytes;

/** One direct JSON response. Never used for pooled scratch, batches or general search hits. */
final class SourceLease implements AutoCloseable {
    static final AtomicLong LIVE = new AtomicLong();
    static final AtomicLong PEAK = new AtomicLong();
    static final AtomicLong SENT = new AtomicLong();
    static final AtomicLong FALLBACK = new AtomicLong();
    static final AtomicLong WRAPS = new AtomicLong();
    private static final long LIMIT = 128L << 20;
    private final AtomicInteger refs = new AtomicInteger(1);
    private Arena arena;
    private final ArrayList<ByteBuffer> sources = new ArrayList<>();
    private final ArrayList<Integer> offsets = new ArrayList<>();
    private long bytes;
    private boolean transferred;

    private boolean reserve(long n) {
        long old;
        do {
            old = LIVE.get();
            if (n > LIMIT - old) {
                FALLBACK.incrementAndGet();
                return false;
            }
        } while (!LIVE.compareAndSet(old, old + n));
        PEAK.accumulateAndGet(old + n, Math::max);
        bytes += n;
        return true;
    }

    /** Only the owned document result can take this path. Register its exact pointer and length once. */
    @SuppressWarnings("restricted")
    void read(MemorySegment owned, NativeBridge.Borrowed use) throws IOException {
        boolean adopted = false;
        try {
            var reader = pendingReader;
            pendingReader = null;
            if (reader != null && owned.byteSize() >= 8192) {
                var entry = new DirectDocs.Entry(owned);
                adopted = true;
                share(entry, use, reader);
            } else if (owned.byteSize() >= 8192 && reserve(owned.byteSize())) {
                if (arena == null) arena = Arena.ofShared();
                MemorySegment scoped = owned.reinterpret(arena, ignored -> free(owned));
                adopted = true;
                use.read(scoped);
            } else {
                adopted = true;
                NativeCall.lend(owned, use);
            }
        } finally {
            if (!adopted) free(owned);
        }
    }

    private org.apache.lucene.index.IndexReader.CacheHelper pendingReader;
    private DirectDocs.Key pendingKey;

    boolean cached(org.apache.lucene.index.IndexReader.CacheHelper reader, int doc, NativeBridge.Borrowed use) throws IOException {
        pendingReader = null;
        if (reader == null) return false;
        DirectDocs.Key key = new DirectDocs.Key(reader.getKey(), doc);
        DirectDocs.Entry entry = DirectDocs.acquire(key);
        if (entry == null) {
            pendingReader = reader;
            pendingKey = key;
            return false;
        }
        share(entry, use, null);
        return true;
    }

    @SuppressWarnings("restricted")
    private void share(DirectDocs.Entry entry, NativeBridge.Borrowed use, org.apache.lucene.index.IndexReader.CacheHelper reader)
        throws IOException {
        boolean adopted = false;
        try {
            if (reserve(entry.data.byteSize())) {
                if (arena == null) arena = Arena.ofShared();
                MemorySegment scoped = entry.data.reinterpret(arena, ignored -> entry.release());
                adopted = true;
                use.read(scoped.asReadOnly());
                if (reader != null) DirectDocs.remember(reader, pendingKey, entry);
            } else {
                try (Arena temp = Arena.ofConfined()) {
                    use.read(entry.data.reinterpret(temp, null).asReadOnly());
                }
            }
        } finally {
            if (!adopted) entry.release();
        }
    }

    static void free(MemorySegment owned) {
        try {
            NativeCall.H.FREE_BYTES.invokeExact(owned, owned.byteSize());
        } catch (Throwable t) {
            throw NativeCall.rethrow(t);
        }
    }

    boolean owns(ByteBuffer b) {
        return arena != null && b.isDirect() && MemorySegment.ofBuffer(b).scope().equals(arena.scope());
    }

    void source(int position, ByteBuffer data) {
        if (!owns(data)) throw new IllegalStateException("borrowed source");
        sources.add(data);
        offsets.add(position);
    }

    org.opensearch.core.common.bytes.BytesReference finish(byte[] buf, int len) {
        if (sources.isEmpty()) return null;
        if (!reserve(len)) {
            // A mixed response can include large heap fallbacks. Never bypass the cap for framing.
            int size = len;
            for (ByteBuffer source : sources) size = Math.addExact(size, source.remaining());
            ByteBuffer copy = ByteBuffer.allocate(size);
            int from = 0;
            for (int i = 0; i < sources.size(); i++) {
                int pos = offsets.get(i);
                copy.put(buf, from, pos - from).put(sources.get(i).duplicate());
                from = pos;
            }
            copy.put(buf, from, len - from);
            return new org.opensearch.core.common.bytes.BytesArray(copy.array());
        }
        // One small direct allocation for the JSON framing. The payload stays in Rust's allocations.
        ByteBuffer framing = arena.allocate(len).asByteBuffer();
        framing.put(buf, 0, len).flip();
        ArrayList<ByteBuffer> parts = new ArrayList<>(2 * sources.size() + 1);
        int at = 0;
        long payload = 0;
        for (int i = 0; i < sources.size(); i++) {
            int pos = offsets.get(i);
            if (pos > at) parts.add(framing.slice(at, pos - at));
            parts.add(sources.get(i));
            payload += sources.get(i).remaining();
            at = pos;
        }
        if (len > at) parts.add(framing.slice(at, len - at));
        return Body.create(this, parts.toArray(ByteBuffer[]::new), payload);
    }

    final class Body extends DirectResponseBytes implements Releasable {
        // Keep the subtype check inside this optional class so stock can verify SourceLease.
        static org.opensearch.core.common.bytes.BytesReference create(SourceLease owner, ByteBuffer[] parts, long payload) {
            return owner.new Body(parts, payload);
        }

        private final long payload;
        private final java.util.concurrent.atomic.AtomicBoolean closed = new java.util.concurrent.atomic.AtomicBoolean();

        Body(ByteBuffer[] parts, long payload) {
            super(parts);
            this.payload = payload;
        }

        @Override
        public void retainTransport() {
            int n;
            do {
                n = refs.get();
                if (n == 0) throw new IllegalStateException("closed native response");
            } while (!refs.compareAndSet(n, n + 1));
            WRAPS.incrementAndGet();
            SENT.addAndGet(payload);
        }

        @Override
        public void releaseTransport() {
            release();
        }

        @Override
        public void close() {
            if (closed.compareAndSet(false, true)) release();
        }
    }

    void transfer() {
        transferred = true;
    }

    private void release() {
        if (refs.decrementAndGet() == 0) {
            try {
                if (arena != null) arena.close();
            } finally {
                LIVE.addAndGet(-bytes);
            }
        }
    }

    @Override
    public void close() {
        if (!transferred) release();
    }
}
