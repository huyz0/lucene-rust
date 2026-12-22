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
 * No native pointer survives a downcall. The visitor borrows the heap buffer synchronously, unless
 * its read keeps the frame: then the buffer is never refilled and stays with what kept it.
 */
final class NativeDocumentBatch {
    // Frame limits shared with jvm_fetch.rs.
    private static final int FETCH_BATCH_DOCS = 32;
    private static final int FETCH_BATCH_BYTES = 65536;
    private static final ValueLayout.OfInt WORD = ValueLayout.JAVA_INT_UNALIGNED.withOrder(ByteOrder.LITTLE_ENDIAN);
    private static final ThreadLocal<NativeDocumentBatch> CURRENT = new ThreadLocal<>();
    private static final class Binding {
        private static final String SYMBOL = "ffi_jvm_reader_documents";
        private static final MethodHandle READ = NativeLibrary.lookup().find(SYMBOL).isEmpty() ? null :
            NativeCall.bind(SYMBOL, FunctionDescriptor.of(JAVA_INT, JAVA_LONG, JAVA_INT, ADDRESS, JAVA_LONG, JAVA_INT, ADDRESS, JAVA_LONG, ADDRESS, JAVA_LONG));
    }

    // Preserve the old bound on linear leaf lookups and retained metadata.
    // Each planned leaf previously took at least two of the 1,024 ID slots.
    private static final int MAX_LEAVES = NativeStoredFieldsReader.PREFETCH_BATCH / 2;
    // Keep the ordinary plan between requests. A larger sorted window is fetch-local.
    static final int MAX_PLAN = 10_000;
    private final int[] small = new int[NativeStoredFieldsReader.PREFETCH_BATCH];
    private int[] ids = small;
    // Most requests have very few leaves. Forget every wrapper at fetch end.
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
    /** A read failed or the frame was invalid: the rest of this fetch reads one document at a time, not retrying the batch. */
    private boolean refused;
    /** Stop probing this leaf after two consecutive hits overflow the entire buffer. */
    private int oversized;
    /** The frames leave {@code _source} out: only a read whose visitor wants none is served from them. */
    private boolean skipSource;
    /** A read kept slices of {@link #buffer}: the next fill copies into a new array. */
    private boolean lent;
    /** The frames' {@code _source} has the fetch's filter applied: only the fetch's own read is served from them. */
    private byte[] sourceFilter;
    /** Counts the fetch phases this batch has ended: a {@link Cursor} of an earlier one reads nothing. */
    private long generation;

    static void plan(Object leaf, int[] ids, int from, int count, boolean skipSource) {
        plan(leaf, ids, from, count, skipSource, null);
    }

    /** {@code sourceFilter}: the fetch's {@code _source} filter for native code, or null. */
    static void plan(Object leaf, int[] ids, int from, int count, boolean skipSource, byte[] sourceFilter) {
        if (count < 2 || Binding.READ == null) {
            return;
        }
        NativeDocumentBatch batch = CURRENT.get();
        if (batch == null) {
            batch = new NativeDocumentBatch();
            CURRENT.set(batch);
        }
        if (batch.size >= MAX_LEAVES || count > MAX_PLAN - batch.planned || batch.find(leaf) >= 0) {
            return;
        }
        if (count > batch.ids.length - batch.planned) {
            NativeMemory.chargeHeap((long) MAX_PLAN * Integer.BYTES);
            batch.ids = Arrays.copyOf(batch.ids, MAX_PLAN);
        }
        if (batch.size == batch.leaves.length) {
            batch.leaves = Arrays.copyOf(batch.leaves, batch.size * 2);
            batch.starts = Arrays.copyOf(batch.starts, batch.leaves.length + 1);
        }
        if (batch.size == 0) {
            batch.skipSource = skipSource;
            batch.sourceFilter = sourceFilter;
        } else if (batch.skipSource != skipSource || batch.sourceFilter != sourceFilter) {
            return;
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
            batch.ids = batch.small;
            batch.active = -1;
            batch.charged = false;
            batch.refused = false;
            batch.oversized = 0;
            batch.skipSource = false;
            batch.sourceFilter = null;
            batch.generation++;
            if (batch.lent) {
                batch.buffer = null;
                batch.lent = false;
            }
        }
    }

    /**
     * This thread's plan for {@code leaf} in the running fetch phase, looked up once for every read
     * that leaf's reader makes in it; null when there is none.
     */
    static Cursor cursor(Object leaf) {
        NativeDocumentBatch batch = CURRENT.get();
        if (batch == null || batch.busy || batch.refused) {
            return null;
        }
        int slot = batch.find(leaf);
        return slot < 0 ? null : new Cursor(batch, slot);
    }

    /**
     * One leaf's plan, bound to the thread and fetch phase that made it: what {@link #read} finds
     * through the thread's batch on every read, found once.
     */
    static final class Cursor {
        private final Thread thread = Thread.currentThread();
        private final NativeDocumentBatch batch;
        private final long generation;
        private final int slot;

        private Cursor(NativeDocumentBatch batch, int slot) {
            this.batch = batch;
            this.generation = batch.generation;
            this.slot = slot;
        }

        /** The frames leave {@code _source} out: only a visitor that wants none reads through this cursor. */
        boolean skipsSource() {
            return batch.skipSource;
        }

        /** The frames' {@code _source} has the fetch's filter applied: only the fetch's own visitor reads through this cursor. */
        boolean filtersSource() {
            return batch.sourceFilter != null;
        }

        /** Whether this cursor still reads for the calling thread's running fetch phase. */
        boolean current() {
            return thread == Thread.currentThread() && batch.generation == generation && batch.busy == false && batch.refused == false;
        }

        /** {@link #read}, for a {@link #current} cursor. */
        boolean read(long handle, int segment, int doc, boolean keep, Visitor visitor) throws IOException {
            batch.busy = true;
            try {
                return batch.visit(slot, handle, segment, doc, keep, visitor);
            } finally {
                batch.busy = false;
            }
        }
    }

    @FunctionalInterface
    interface Visitor {
        void read(ByteBuffer bytes) throws IOException;
    }

    static boolean read(Object leaf, long handle, int segment, int doc, boolean sourceUnwanted, Visitor visitor) throws IOException {
        return read(leaf, handle, segment, doc, sourceUnwanted, false, false, visitor);
    }

    static boolean read(Object leaf, long handle, int segment, int doc, boolean sourceUnwanted, boolean keep, Visitor visitor)
        throws IOException {
        return read(leaf, handle, segment, doc, sourceUnwanted, false, keep, visitor);
    }

    /**
     * {@code keep}: the visitor keeps slices of the frame past the read, so the buffer that holds it
     * is never refilled. {@code filtered}: the visitor may read a {@code _source} with the fetch's
     * filter applied.
     */
    static boolean read(Object leaf, long handle, int segment, int doc, boolean sourceUnwanted, boolean filtered, boolean keep, Visitor visitor)
        throws IOException {
        NativeDocumentBatch batch = CURRENT.get();
        if (batch == null || batch.busy || batch.refused || batch.skipSource && !sourceUnwanted || batch.sourceFilter != null && !filtered) {
            return false;
        }
        int slot = batch.find(leaf);
        if (slot < 0) {
            return false;
        }
        batch.busy = true;
        try {
            return batch.visit(slot, handle, segment, doc, keep, visitor);
        } finally {
            batch.busy = false;
        }
    }

    private boolean visit(int slot, long handle, int segment, int doc, boolean keep, Visitor visitor) throws IOException {
        int limit = starts[slot + 1];
        if (slot != active || next >= limit || ids[next] != doc) {
            if (slot != active) {
                oversized = 0;
            }
            active = slot;
            end = next = Arrays.binarySearch(ids, starts[slot], limit, doc);
            if (next < 0) {
                active = -1;
                return false;
            }
        }
        // A multi-hit plan can have one hit left after either frame limit.
        // Reuse its buffer instead of allocating and freeing a single-document blob.
        if (next == end && (oversized >= 2 || !fill(handle, segment, keep))) {
            // No callback ran. The caller reads this hit alone.
            next++;
            end = next;
            return false;
        }
        buffer.clear();
        int length = buffer.getInt(offset);
        offset += Integer.BYTES;
        buffer.position(offset).limit(offset + length);
        offset += length;
        next++;
        NativeMemory.chargeHeap(2L * length);
        lent |= keep;
        visitor.read(buffer);
        return true;
    }

    private boolean refuse() {
        refused = true;
        return false;
    }

    private boolean fill(long handle, int segment, boolean keep) {
        if (!charged) {
            NativeMemory.chargeHeap(FETCH_BATCH_BYTES + (long) small.length * Integer.BYTES);
            charged = true;
        }
        int count = Math.min(FETCH_BATCH_DOCS, starts[active + 1] - next);
        try (NativeCall.Scratch scratch = NativeCall.Scratch.open()) {
            MemorySegment docs = scratch.alloc((long) count * Integer.BYTES);
            MemorySegment bytes = scratch.alloc(FETCH_BATCH_BYTES);
            MemorySegment filter = MemorySegment.NULL;
            if (sourceFilter != null) {
                filter = scratch.alloc(sourceFilter.length);
                MemorySegment.copy(sourceFilter, 0, filter, ValueLayout.JAVA_BYTE, 0, sourceFilter.length);
            }
            MemorySegment.copy(ids, next, docs, JAVA_INT, 0, count);
            int rc;
            try {
                rc = (int) Binding.READ.invokeExact(handle, segment, docs, (long) count, skipSource ? NativeCall.SKIP_SOURCE : 0,
                    filter, (long) (sourceFilter == null ? 0 : sourceFilter.length), bytes, (long) FETCH_BATCH_BYTES);
            } catch (Throwable t) {
                throw NativeCall.rethrow(t);
            }
            NativeMemory.check(rc);
            if (rc != NativeBridge.OK) {
                return refuse(); // No visitor ran. Retry only the requested document.
            }
            int frames = bytes.get(WORD, 0);
            if (frames == 0) {
                // A valid empty prefix means this hit did not fit, not a read error.
                oversized++;
                return false;
            }
            if (frames < 0 || frames > count) {
                return refuse();
            }
            int used = Integer.BYTES;
            for (int i = 0; i < frames; i++) {
                int length = bytes.get(WORD, used);
                if (length < Integer.BYTES || length > FETCH_BATCH_BYTES - used - Integer.BYTES) {
                    return refuse();
                }
                used += Integer.BYTES + length;
            }
            if (keep) {
                // The hits keep their values: an array of their own, sized to these frames, as
                // each hit would have copied its values anyway.
                buffer = ByteBuffer.allocate(used).order(ByteOrder.LITTLE_ENDIAN);
                lent = false;
            } else if (lent || buffer == null || buffer.capacity() < used) {
                // Never refill an array whose frames a hit kept.
                lent = false;
                int capacity = Math.max(4096, Integer.highestOneBit(used - 1) << 1);
                buffer = ByteBuffer.allocate(capacity).order(ByteOrder.LITTLE_ENDIAN);
            }
            MemorySegment.copy(bytes, ValueLayout.JAVA_BYTE, 0, buffer.array(), 0, used);
            oversized = 0;
            offset = Integer.BYTES;
            end = next + frames;
            return true;
        }
    }
}
