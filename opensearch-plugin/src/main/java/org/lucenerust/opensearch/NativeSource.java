/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import org.apache.lucene.index.FieldInfo;
import org.apache.lucene.util.BytesRef;
import org.apache.lucene.util.BytesRefIterator;
import org.opensearch.core.common.bytes.AbstractBytesReference;
import org.opensearch.core.common.bytes.BytesReference;
import org.opensearch.core.common.io.stream.StreamInput;
import org.opensearch.index.fieldvisitor.FieldsVisitor;

import java.io.EOFException;
import java.io.IOException;
import java.io.OutputStream;
import java.lang.foreign.Arena;
import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.Linker;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * {@code _source} kept in native memory until the response is written, on an OpenSearch core
 * whose {@code FieldsVisitor} takes a {@code BytesReference} as it is ({@code
 * binaryField(FieldInfo, BytesReference)}, the fetch-visitor-down core patch). Without it,
 * {@link #available} is false and fetch copies as before.
 *
 * <p>A batch's frames are written by the native reader straight into a pooled native block, which
 * goes back to the pool when the last hit holding a slice of it is garbage: OpenSearch has no hook
 * that says a response has been written, so a block lives until the next GC that finds it
 * unreachable. That GC-tied release costs about what the copy it saves does on 1 KB hits; an
 * explicit release would need ref-counted hits in core (see the branch README).
 */
final class NativeSource {
    private static final MethodHandle SOURCE_FIELD = sourceField();
    static boolean enabled = Boolean.getBoolean("accelerated.fetch.native_source");
    private static final MethodHandle MALLOC;
    private static final MethodHandle FREE;

    static {
        MethodHandle[] h = libc();
        MALLOC = h[0];
        FREE = h[1];
    }

    @SuppressWarnings("restricted") // malloc/free: the block's only owner is its automatic arena
    private static MethodHandle[] libc() {
        Linker linker = Linker.nativeLinker();
        return new MethodHandle[] {
            linker.downcallHandle(
                linker.defaultLookup().find("malloc").orElseThrow(),
                FunctionDescriptor.of(ValueLayout.ADDRESS, ValueLayout.JAVA_LONG)
            ),
            linker.downcallHandle(linker.defaultLookup().find("free").orElseThrow(), FunctionDescriptor.ofVoid(ValueLayout.ADDRESS)) };
    }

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
    /** Blocks out at once, kept or waiting for GC, before fetch falls back to heap frames. */
    private static final int MAX_OUT = Integer.getInteger("accelerated.fetch.native_source.max_blocks", 1024);
    /** Free blocks kept for reuse; the rest go back to {@code malloc}. */
    private static final int MAX_POOLED = 256;
    private static final ConcurrentLinkedQueue<MemorySegment> POOL = new ConcurrentLinkedQueue<>();
    private static final AtomicInteger OUT = new AtomicInteger();
    private static final AtomicInteger POOLED = new AtomicInteger();

    /**
     * A {@link #BLOCK} of uninitialised native bytes, back in the pool once nothing reaches it, or
     * null when {@link #MAX_OUT} blocks are out. Reusing blocks keeps their pages mapped: a fresh
     * {@code malloc} per batch faulted in new pages and made this path slower than the heap copy.
     */
    @SuppressWarnings("restricted")
    static MemorySegment allocate() {
        if (OUT.incrementAndGet() > MAX_OUT) {
            OUT.decrementAndGet();
            return null;
        }
        MemorySegment raw = POOL.poll();
        if (raw != null) {
            POOLED.decrementAndGet();
        } else {
            try {
                raw = (MemorySegment) MALLOC.invokeExact(BLOCK);
            } catch (Throwable t) {
                OUT.decrementAndGet();
                throw NativeCall.rethrow(t);
            }
            if (raw.equals(MemorySegment.NULL)) {
                OUT.decrementAndGet();
                return null;
            }
        }
        MemorySegment block = raw;
        return block.reinterpret(BLOCK, Arena.ofAuto(), unreachable -> release(block));
    }

    private static void release(MemorySegment block) {
        OUT.decrementAndGet();
        if (POOLED.incrementAndGet() <= MAX_POOLED) {
            POOL.offer(block);
        } else {
            POOLED.decrementAndGet();
            free(block);
        }
    }

    private static void free(MemorySegment at) {
        try {
            FREE.invokeExact(at);
        } catch (Throwable t) {
            throw NativeCall.rethrow(t);
        }
    }

    /** Hands {@code value} to {@code visitor} as it is. */
    static void sourceField(FieldsVisitor visitor, FieldInfo fi, MemorySegment value) {
        try {
            SOURCE_FIELD.invokeExact(visitor, fi, (BytesReference) new Bytes(value));
        } catch (Throwable t) {
            throw NativeCall.rethrow(t);
        }
    }

    /** A {@code BytesReference} over native memory: read in place, copied only where a caller asks for a {@code BytesRef}. */
    static final class Bytes extends AbstractBytesReference {
        private final MemorySegment bytes;

        Bytes(MemorySegment bytes) {
            if (bytes.byteSize() > Integer.MAX_VALUE) {
                throw new IllegalArgumentException("a native value of " + bytes.byteSize() + " bytes");
            }
            this.bytes = bytes;
        }

        @Override
        public byte get(int index) {
            return bytes.get(ValueLayout.JAVA_BYTE, index);
        }

        @Override
        public int length() {
            return (int) bytes.byteSize();
        }

        @Override
        public BytesReference slice(int from, int length) {
            return new Bytes(bytes.asSlice(from, length));
        }

        @Override
        public long ramBytesUsed() {
            return bytes.byteSize();
        }

        @Override
        public BytesRef toBytesRef() {
            return new BytesRef(bytes.toArray(ValueLayout.JAVA_BYTE));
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
            byte[] chunk = new byte[(int) Math.min(8192, bytes.byteSize())];
            for (long at = 0; at < bytes.byteSize(); at += chunk.length) {
                int n = (int) Math.min(chunk.length, bytes.byteSize() - at);
                MemorySegment.copy(bytes, ValueLayout.JAVA_BYTE, at, chunk, 0, n);
                os.write(chunk, 0, n);
            }
        }

        @Override
        public StreamInput streamInput() {
            return new Input(bytes);
        }
    }

    /** Reads a native value in place, with mark and reset. */
    private static final class Input extends StreamInput {
        private final MemorySegment bytes;
        private long at;
        private long mark;

        Input(MemorySegment bytes) {
            this.bytes = bytes;
        }

        @Override
        public byte readByte() throws IOException {
            if (at >= bytes.byteSize()) {
                throw new EOFException();
            }
            return bytes.get(ValueLayout.JAVA_BYTE, at++);
        }

        @Override
        public void readBytes(byte[] b, int offset, int len) throws IOException {
            if (len > bytes.byteSize() - at) {
                throw new EOFException();
            }
            MemorySegment.copy(bytes, ValueLayout.JAVA_BYTE, at, b, offset, len);
            at += len;
        }

        @Override
        public int read() {
            return at < bytes.byteSize() ? bytes.get(ValueLayout.JAVA_BYTE, at++) & 0xff : -1;
        }

        @Override
        public int read(byte[] b, int offset, int len) {
            long left = bytes.byteSize() - at;
            if (left <= 0) {
                return len == 0 ? 0 : -1;
            }
            int n = (int) Math.min(len, left);
            MemorySegment.copy(bytes, ValueLayout.JAVA_BYTE, at, b, offset, n);
            at += n;
            return n;
        }

        @Override
        public int available() {
            return (int) Math.min(Integer.MAX_VALUE, bytes.byteSize() - at);
        }

        @Override
        protected void ensureCanReadBytes(int length) throws EOFException {
            if (length > bytes.byteSize() - at) {
                throw new EOFException();
            }
        }

        @Override
        public long skip(long n) {
            long s = Math.max(0, Math.min(n, bytes.byteSize() - at));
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
