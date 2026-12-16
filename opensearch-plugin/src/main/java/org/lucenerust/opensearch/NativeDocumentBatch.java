/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.io.IOException;
import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.lang.invoke.MethodHandle;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.Arrays;

import static java.lang.foreign.ValueLayout.ADDRESS;
import static java.lang.foreign.ValueLayout.JAVA_INT;
import static java.lang.foreign.ValueLayout.JAVA_LONG;

/** Lazy fetch only. A plan belongs to one outer fetch phase and one exact leaf wrapper.
 * No native pointer survives a downcall. The visitor borrows the heap buffer synchronously.
 */
final class NativeDocumentBatch {
    // Frame limits shared with jvm_fetch.rs.
    private static final int FETCH_BATCH_DOCS = 32;
    private static final int FETCH_BATCH_BYTES = 65536;
    private static final ValueLayout.OfInt WORD = ValueLayout.JAVA_INT_UNALIGNED.withOrder(ByteOrder.LITTLE_ENDIAN);
    private static final ThreadLocal<NativeDocumentBatch> CURRENT = new ThreadLocal<>();
    private static final class Binding {
        private static final String LAZY_SYMBOL = "ffi_jvm_reader_lazy_documents";
        private static final MethodHandle LAZY = NativeLibrary.lookup().find(LAZY_SYMBOL).isEmpty() ? null :
            NativeCall.bind(LAZY_SYMBOL, FunctionDescriptor.of(JAVA_INT, JAVA_LONG, JAVA_INT, ADDRESS, JAVA_LONG, ADDRESS, JAVA_LONG));
        private static final String SYMBOL = "ffi_jvm_reader_documents";
        private static final MethodHandle READ = NativeLibrary.lookup().find(SYMBOL).isEmpty() ? null :
            NativeCall.bind(SYMBOL, FunctionDescriptor.of(JAVA_INT, JAVA_LONG, JAVA_INT, ADDRESS, JAVA_LONG, ADDRESS, JAVA_LONG));
    }

    // A fetch visits at most PREFETCH_BATCH ids. Reuse primitive storage only.
    // Most requests have very few leaves. Forget every wrapper at fetch end.
    private final int[] ids = new int[NativeStoredFieldsReader.PREFETCH_BATCH];
    private Object[] leaves = new Object[8];
    private int[] starts = new int[9];
    private int size;
    private ByteBuffer buffer;
    private int planned;
    private int active = -1;
    private int next;
    private int end;
    private int offset;
    private boolean busy;
    private boolean charged;
    private Runnable pending;
    private boolean sourceDisabled;
    private boolean lazy;

    static void deferValues() {
        NativeDocumentBatch batch = CURRENT.get();
        if (batch != null) {
            batch.sourceDisabled = true;
        }
    }

    // The single-shard shortcut fills docIdsToLoad after onPreFetchPhase.
    // Hold the context only until the first eligible read or fetchEnded.
    static void defer(Runnable plan) {
        current().pending = plan;
    }

    private static NativeDocumentBatch current() {
        NativeDocumentBatch batch = CURRENT.get();
        if (batch == null) {
            batch = new NativeDocumentBatch();
            CURRENT.set(batch);
        }
        return batch;
    }

    static void plan(Object leaf, int[] ids, int from, int count) {
        if (count < 2 || Binding.READ == null) {
            return;
        }
        NativeDocumentBatch batch = current();
        if (count > batch.ids.length - batch.planned || batch.find(leaf) >= 0) {
            return;
        }
        if (batch.size == batch.leaves.length) {
            batch.leaves = Arrays.copyOf(batch.leaves, batch.size * 2);
            batch.starts = Arrays.copyOf(batch.starts, batch.leaves.length + 1);
        }
        System.arraycopy(ids, from, batch.ids, batch.planned, count);
        batch.leaves[batch.size++] = leaf;
        batch.planned += count;
        batch.starts[batch.size] = batch.planned;
    }

    private int find(Object leaf) {
        if (active >= 0 && leaves[active] == leaf) {
            return active;
        }
        for (int i = 0; i < size; i++) {
            if (leaves[i] == leaf) {
                return i;
            }
        }
        return -1;
    }

    static void clear() {
        NativeDocumentBatch batch = CURRENT.get();
        if (batch != null) {
            Arrays.fill(batch.leaves, 0, batch.size, null);
            batch.size = batch.planned = 0;
            batch.active = -1;
            batch.pending = null;
            batch.charged = false;
            batch.sourceDisabled = batch.lazy = false;
        }
    }

    @FunctionalInterface
    interface Visitor {
        void read(ByteBuffer bytes) throws IOException;
    }

    static boolean read(Object leaf, long handle, int segment, int doc, Visitor visitor) throws IOException {
        NativeDocumentBatch batch = CURRENT.get();
        if (batch == null || batch.busy) {
            return false;
        }
        batch.busy = true;
        try {
            Runnable plan = batch.pending;
            if (plan != null) {
                batch.pending = null;
                plan.run();
            }
            int slot = batch.find(leaf);
            return slot >= 0 && batch.visit(slot, handle, segment, doc, visitor);
        } finally {
            batch.busy = false;
        }
    }

    private boolean visit(int slot, long handle, int segment, int doc, Visitor visitor) throws IOException {
        int limit = starts[slot + 1];
        if (slot != active || next >= limit || ids[next] != doc) {
            active = slot;
            end = next = Arrays.binarySearch(ids, starts[slot], limit, doc);
            if (next < 0) {
                active = -1;
                return false;
            }
        }
        if (next == end && (next + 1 == limit || !fill(handle, segment))) {
            return false;
        }
        buffer.clear();
        int length = buffer.getInt(offset);
        offset += Integer.BYTES;
        buffer.position(offset).limit(offset + length);
        offset += length;
        next++;
        NativeMemory.chargeHeap(2L * length);
        visitor.read(buffer);
        return true;
    }

    private boolean fill(long handle, int segment) {
        if (!charged) {
            NativeMemory.chargeHeap(FETCH_BATCH_BYTES + (long) ids.length * Integer.BYTES);
            charged = true;
        }
        int remaining = starts[active + 1] - next;
        int count = Math.min(FETCH_BATCH_DOCS, remaining);
        if (lazy && count + 1 == remaining) {
            count--; // Leave a pair for the last call.
        }
        try (NativeCall.Scratch scratch = NativeCall.Scratch.open()) {
            MemorySegment docs = scratch.alloc((long) count * Integer.BYTES);
            MemorySegment bytes = scratch.alloc(FETCH_BATCH_BYTES);
            MemorySegment.copy(ids, next, docs, JAVA_INT, 0, count);
            int rc;
            try {
                MethodHandle read = lazy ? Binding.LAZY : Binding.READ;
                rc = (int) read.invokeExact(handle, segment, docs, (long) count, bytes, (long) FETCH_BATCH_BYTES);
            } catch (Throwable t) {
                throw NativeCall.rethrow(t);
            }
            NativeMemory.check(rc);
            if (rc != NativeBridge.OK) {
                return false; // No visitor ran. Retry only the requested document.
            }
            int frames = bytes.get(WORD, 0);
            if (frames <= 0 || frames > count) {
                return false;
            }
            int used = Integer.BYTES;
            for (int i = 0; i < frames; i++) {
                int length = bytes.get(WORD, used);
                if (length < Integer.BYTES || length > FETCH_BATCH_BYTES - used - Integer.BYTES) {
                    return false;
                }
                used += Integer.BYTES + length;
            }
            if (buffer == null || buffer.capacity() < used) {
                int capacity = Math.max(4096, Integer.highestOneBit(used - 1) << 1);
                buffer = ByteBuffer.allocate(capacity).order(ByteOrder.LITTLE_ENDIAN);
            }
            MemorySegment.copy(bytes, ValueLayout.JAVA_BYTE, 0, buffer.array(), 0, used);
            // A partial batch indicates byte pressure. Preserve normal reads for small hits.
            if (sourceDisabled && frames < count && Binding.LAZY != null) {
                lazy = true;
            }
            offset = Integer.BYTES;
            end = next + frames;
            return true;
        }
    }
}
