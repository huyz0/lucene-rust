/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;
import org.apache.lucene.index.FieldInfo;
import org.apache.lucene.util.BytesRef;
import org.apache.lucene.util.BytesRefIterator;
import org.opensearch.common.lease.Releasable;
import org.opensearch.core.common.bytes.AbstractBytesReference;
import org.opensearch.core.common.bytes.BytesReference;
import org.opensearch.core.common.io.stream.StreamInput;
import org.opensearch.index.fieldvisitor.FieldsVisitor;
import org.opensearch.index.mapper.SourceFieldMapper;

import java.io.EOFException;
import java.io.IOException;
import java.io.OutputStream;
import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.invoke.VarHandle;
import java.lang.ref.WeakReference;
import java.util.Objects;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;

/**
 * {@code _source} kept in native memory until the response is written, on an OpenSearch core
 * whose {@code FieldsVisitor} takes a {@code BytesReference} as it is ({@code
 * binaryField(FieldInfo, BytesReference)}, the fetch-visitor-down core patch). Without it,
 * {@link #available} is false and fetch copies as before.
 *
 * <p>A batch's frames are written by the native reader straight into a pooled {@link Block}, and
 * each hit's {@code _source} is a {@link Bytes} slice of it. The block goes back to the pool when
 * every slice has been released ({@link Bytes#close}, called by the core once the response holding
 * the hit is written) and the batch has moved on. Nothing here can crash the JVM or hand one
 * request another request's bytes, whatever the core does:
 * <ul>
 * <li>Blocks are never freed while a slice may point at them: a pooled block stays mapped, and a
 * block is only unmapped by closing its shared arena, which makes any late access throw.</li>
 * <li>Every block carries a generation, bumped when it goes back to the pool. A slice reads only
 * while the generation it was cut from is current, checked before and after each copy (as a
 * seqlock reader does), so a slice released too early throws {@link IllegalStateException}
 * instead of reading the next batch's bytes.</li>
 * <li>A slice never released (a caller that keeps the hit and never closes it) is found by the
 * sweeper once its batch is unreachable and its block reclaimed; {@link #leaked} counts them.</li>
 * <li>At most {@link #MAX_OUT} blocks are out; past that, fetch copies to the heap as before.</li>
 * </ul>
 */
final class NativeSource {
    private static final MethodHandle SOURCE_FIELD = sourceField();
    static boolean enabled = Boolean.getBoolean("accelerated.fetch.native_source");

    private NativeSource() {}

    private static MethodHandle sourceField() {
        try {
            return MethodHandles.publicLookup()
                .findVirtual(FieldsVisitor.class, "binaryField", MethodType.methodType(void.class, FieldInfo.class, BytesReference.class));
        } catch (NoSuchMethodException | IllegalAccessException e) {
            return null;
        }
    }

    /** Whether the node's core takes a {@code _source} without a copy, and this is not turned off. */
    static boolean available() {
        return SOURCE_FIELD != null && enabled;
    }

    /** Size of every block: one batch of frames. */
    static final long BLOCK = 1 << 16;
    /** Blocks out at once, leased or pooled, before fetch falls back to heap frames. */
    private static final int MAX_OUT = Integer.getInteger("accelerated.fetch.native_source.max_blocks", 1024);
    /** Idle blocks kept mapped; idle blocks past this for two sweeps in a row are unmapped. */
    private static final int KEEP_IDLE = 64;
    private static final long SWEEP_MILLIS = Long.getLong("accelerated.fetch.native_source.sweep_millis", 1000);

    private static final ConcurrentLinkedQueue<Block> POOL = new ConcurrentLinkedQueue<>();
    /** Every mapped block, leased or pooled: what the sweeper scans. */
    private static final Set<Block> MAPPED = ConcurrentHashMap.newKeySet();
    private static final AtomicInteger OUT = new AtomicInteger();
    private static final AtomicLong LEAKED = new AtomicLong();
    private static final AtomicLong STALE = new AtomicLong();
    private static volatile boolean sweeping;

    /** A mapped native block. */
    static final class Block {
        private static final VarHandle GEN;

        static {
            try {
                GEN = MethodHandles.lookup().findVarHandle(Block.class, "gen", int.class);
            } catch (ReflectiveOperationException e) {
                throw new ExceptionInInitializerError(e);
            }
        }

        private final Arena arena = Arena.ofShared();
        final MemorySegment memory = arena.allocate(BLOCK, 64);
        /** Bumped every time the block goes back to the pool; slices of an older generation are stale. */
        @SuppressWarnings("unused") // through GEN
        private volatile int gen;
        /** Slices not yet released, plus one while the batch that filled it still reads from it. */
        private final AtomicInteger refs = new AtomicInteger();
        /** The lease out on this block, or null while pooled; weak so the sweeper sees a lost lease. */
        private volatile WeakReference<Lease> owner;

        int generation() {
            return (int) GEN.getAcquire(this);
        }
    }

    /**
     * One fill of a block: what its slices hold. The batch that filled it holds one reference
     * until it refills or ends ({@link #drop}).
     */
    static final class Lease {
        final Block block;
        final int gen;
        private boolean dropped;

        private Lease(Block block) {
            this.block = block;
            this.gen = block.generation();
        }

        MemorySegment memory() {
            return block.memory;
        }

        /**
         * Hands a binary value at {@code offset} of this lease's block to {@code visitor}: a slice
         * kept as it is when the visitor keeps it as {@code _source}, a heap copy otherwise.
         */
        void binaryField(FieldsVisitor visitor, FieldInfo fi, long offset, int length) {
            if (SourceFieldMapper.NAME.equals(fi.name) == false) {
                visitor.binaryField(fi, new BytesRef(block.memory.asSlice(offset, length).toArray(ValueLayout.JAVA_BYTE)));
                return;
            }
            Bytes bytes = slice(offset, length);
            try {
                SOURCE_FIELD.invokeExact(visitor, fi, (BytesReference) bytes);
            } catch (Throwable t) {
                bytes.close();
                throw NativeCall.rethrow(t);
            }
            if (visitor.source() != bytes) {
                bytes.close(); // the visitor copied it (a source field of another name)
            }
        }

        /** A slice of the block that holds a reference until it is closed. */
        Bytes slice(long offset, int length) {
            Objects.checkFromIndexSize(offset, length, BLOCK);
            block.refs.incrementAndGet();
            return new Bytes(this, offset, length);
        }

        /** The filling batch is done with the block; its slices keep it until they are released. */
        void drop() {
            if (!dropped) {
                dropped = true;
                unref();
            }
        }

        private void unref() {
            if (block.refs.decrementAndGet() == 0) {
                recycle(block, gen);
            }
        }

        /** Throws unless this lease's bytes are still in the block. */
        void check() {
            if (block.generation() != gen) {
                STALE.incrementAndGet();
                throw new IllegalStateException("native _source read after its response released it");
            }
        }
    }

    /** A lease on a free block, or null when {@link #MAX_OUT} blocks are out (fetch then copies to the heap). */
    static Lease lease() {
        Block block = POOL.poll();
        if (block == null) {
            if (OUT.incrementAndGet() > MAX_OUT) {
                OUT.decrementAndGet();
                return null;
            }
            block = new Block();
            MAPPED.add(block);
            startSweeper();
        }
        block.refs.set(1);
        Lease lease = new Lease(block);
        block.owner = new WeakReference<>(lease);
        return lease;
    }

    private static void recycle(Block block, int gen) {
        // The generation moves on before the block can be found in the pool: the pool's CAS orders
        // the bump before the next fill's writes, so a slice that reads new bytes sees the new
        // generation on its second check.
        if (Block.GEN.compareAndSet(block, gen, gen + 1)) {
            block.owner = null;
            POOL.offer(block);
        }
    }

    /** Releases {@code source} if it is a native slice; anything else is left alone. */
    static void release(BytesReference source) {
        if (source instanceof Bytes b) {
            b.close();
        }
    }

    /** Slices never released, whose blocks the sweeper took back once nothing reached them. */
    static long leaked() {
        return LEAKED.get();
    }

    /** Reads refused because the slice was released first. */
    static long stale() {
        return STALE.get();
    }

    /** Blocks mapped now, leased or pooled. */
    static int mapped() {
        return MAPPED.size();
    }

    /** Blocks waiting in the pool. */
    static int pooled() {
        return POOL.size();
    }

    private static void startSweeper() {
        if (sweeping) {
            return;
        }
        synchronized (NativeSource.class) {
            if (sweeping) {
                return;
            }
            sweeping = true;
            Thread t = new Thread(NativeSource::sweepLoop, "accelerated-native-source-sweeper");
            t.setDaemon(true);
            t.start();
        }
    }

    private static final Logger LOG = LogManager.getLogger(NativeSource.class);
    private static String lastState = "";

    private static void sweepLoop() {
        int idleRuns = 0;
        while (true) {
            try {
                Thread.sleep(SWEEP_MILLIS);
            } catch (InterruptedException e) {
                return;
            }
            sweep();
            String state = "native _source blocks: mapped=" + MAPPED.size() + " pooled=" + POOL.size() + " leaked=" + LEAKED.get()
                + " stale=" + STALE.get();
            if (state.equals(lastState) == false) {
                LOG.debug(state);
                lastState = state;
            }
            idleRuns = POOL.size() > KEEP_IDLE ? idleRuns + 1 : 0;
            if (idleRuns >= 2) {
                trim();
                idleRuns = 0;
            }
        }
    }

    /** Takes back blocks whose lease nothing reaches: a slice was never released. */
    static void sweep() {
        for (Block block : MAPPED) {
            WeakReference<Lease> owner = block.owner;
            if (owner != null && owner.refersTo(null)) {
                // No slice and no batch reaches the lease, so nothing can read or release it now.
                LEAKED.incrementAndGet();
                block.refs.set(0);
                Block.GEN.getAndAdd(block, 1);
                block.owner = null;
                POOL.offer(block);
            }
        }
    }

    /** Unmaps idle blocks past {@link #KEEP_IDLE}. A stale slice of one throws on its next read. */
    static void trim() {
        while (POOL.size() > KEEP_IDLE) {
            Block block = POOL.poll();
            if (block == null) {
                return;
            }
            try {
                block.arena.close();
            } catch (IllegalStateException busy) {
                // A stale slice is mid-read; it will throw on its check. Keep the block for now.
                POOL.offer(block);
                return;
            }
            MAPPED.remove(block);
            OUT.decrementAndGet();
        }
    }

    /**
     * A {@code BytesReference} over a native block: read in place, copied only where a caller asks
     * for a {@code BytesRef}. Every read checks the slice is still current, so a read after release
     * throws rather than returning another batch's bytes. {@link #close} releases it; a slice cut
     * from it shares that release.
     */
    static final class Bytes extends AbstractBytesReference implements Releasable {
        private static final VarHandle RELEASED;

        static {
            try {
                RELEASED = MethodHandles.lookup().findVarHandle(Bytes.class, "released", boolean.class);
            } catch (ReflectiveOperationException e) {
                throw new ExceptionInInitializerError(e);
            }
        }

        private final Lease lease;
        private final long offset;
        private final int length;
        /** The slice handed to the visitor, which holds the reference; slices cut from it share it. */
        private final Bytes root;
        /** Set on {@link #root} once released: a second close does nothing. */
        @SuppressWarnings("unused") // through RELEASED
        private volatile boolean released;

        Bytes(Lease lease, long offset, int length) {
            this.lease = lease;
            this.offset = offset;
            this.length = length;
            this.root = this;
        }

        private Bytes(Bytes parent, long offset, int length) {
            this.lease = parent.lease;
            this.offset = offset;
            this.length = length;
            this.root = parent.root;
        }

        @Override
        public void close() {
            if (RELEASED.compareAndSet(root, false, true)) {
                lease.unref();
            }
        }

        /** Copies {@code n} bytes at {@code at} (relative to this slice) into {@code dst}, or throws if they are gone. */
        void copy(long at, byte[] dst, int dstOffset, int n) {
            lease.check();
            MemorySegment.copy(lease.memory(), ValueLayout.JAVA_BYTE, offset + at, dst, dstOffset, n);
            // The second check orders after the copy: a block refilled during it has moved on.
            VarHandle.acquireFence();
            lease.check();
        }

        @Override
        public byte get(int index) {
            Objects.checkIndex(index, length);
            lease.check();
            byte b = lease.memory().get(ValueLayout.JAVA_BYTE, offset + index);
            VarHandle.acquireFence();
            lease.check();
            return b;
        }

        @Override
        public int length() {
            return length;
        }

        @Override
        public BytesReference slice(int from, int length) {
            Objects.checkFromIndexSize(from, length, this.length);
            return new Bytes(this, offset + from, length);
        }

        @Override
        public long ramBytesUsed() {
            return length;
        }

        @Override
        public BytesRef toBytesRef() {
            byte[] copy = new byte[length];
            copy(0, copy, 0, length);
            return new BytesRef(copy);
        }

        @Override
        public BytesRefIterator iterator() {
            BytesRef whole = toBytesRef();
            return new BytesRefIterator() {
                private boolean done;

                @Override
                public BytesRef next() {
                    if (done) {
                        return null;
                    }
                    done = true;
                    return whole;
                }
            };
        }

        @Override
        public void writeTo(OutputStream os) throws IOException {
            byte[] chunk = new byte[Math.min(8192, length)];
            for (int at = 0; at < length; at += chunk.length) {
                int n = Math.min(chunk.length, length - at);
                copy(at, chunk, 0, n);
                os.write(chunk, 0, n);
            }
        }

        @Override
        public StreamInput streamInput() {
            return new Input(this);
        }
    }

    /** Reads a native slice in place, with mark and reset. */
    private static final class Input extends StreamInput {
        private final Bytes bytes;
        private int at;
        private int mark;

        Input(Bytes bytes) {
            this.bytes = bytes;
        }

        @Override
        public byte readByte() throws IOException {
            if (at >= bytes.length) {
                throw new EOFException();
            }
            return bytes.get(at++);
        }

        @Override
        public void readBytes(byte[] b, int offset, int len) throws IOException {
            if (len > bytes.length - at) {
                throw new EOFException();
            }
            bytes.copy(at, b, offset, len);
            at += len;
        }

        @Override
        public int read() {
            return at < bytes.length ? bytes.get(at++) & 0xff : -1;
        }

        @Override
        public int read(byte[] b, int offset, int len) {
            int left = bytes.length - at;
            if (left <= 0) {
                return len == 0 ? 0 : -1;
            }
            int n = Math.min(len, left);
            bytes.copy(at, b, offset, n);
            at += n;
            return n;
        }

        @Override
        public int available() {
            return bytes.length - at;
        }

        @Override
        protected void ensureCanReadBytes(int length) throws EOFException {
            if (length > bytes.length - at) {
                throw new EOFException();
            }
        }

        @Override
        public long skip(long n) {
            int s = (int) Math.max(0, Math.min(n, bytes.length - at));
            at += s;
            return s;
        }

        @Override
        public boolean markSupported() {
            return true;
        }

        @Override
        public void mark(int readLimit) {
            mark = at;
        }

        @Override
        public void reset() {
            at = mark;
        }

        @Override
        public void close() {}
    }
}
