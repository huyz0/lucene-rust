/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.store;

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.lang.foreign.Arena;
import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.Linker;
import java.lang.foreign.MemorySegment;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.Collections;
import java.util.Map;
import java.util.Set;
import java.util.WeakHashMap;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicLong;

import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;
import org.apache.lucene.store.Directory;
import org.apache.lucene.store.IOContext;
import org.apache.lucene.store.IndexInput;
import org.lucenerust.opensearch.NativeBridge;
import org.lucenerust.opensearch.NativeStore;

import static java.lang.foreign.ValueLayout.ADDRESS;
import static java.lang.foreign.ValueLayout.JAVA_BYTE;
import static java.lang.foreign.ValueLayout.JAVA_LONG;

/**
 * Directories whose bytes only Java can read -- a searchable snapshot's {@code remote_snapshot}
 * directory, whose files come block by block from the repository through the node's file cache --
 * made readable by the native engine. Each bound directory gets a key, a path that names no file
 * ({@link #key}), which native readers open as they would a shard path; the library reads its
 * files by range through one upcall ({@code RangeUpcall} in {@code store/jvm_source.rs}) that
 * reads the directory's own {@code IndexInput}s. The file cache stays the disk tier, with its own
 * budget and eviction.
 *
 * <p>The upcall never throws: an exception crossing an upcall would end the JVM. A failed read
 * returns -1 and is logged.
 */
public final class JvmSources {
    private static final Logger logger = LogManager.getLogger(JvmSources.class);
    private static final String KEY_PREFIX = "/accelerated-jvm-source/";

    private static final Map<Long, Source> SOURCES = new ConcurrentHashMap<>();
    private static final Map<Directory, Source> BY_DIRECTORY = new ConcurrentHashMap<>();
    /** Directories whose store closed: never bound again (a reader opened late reads on Java). */
    private static final Set<Directory> RELEASED = Collections.newSetFromMap(new WeakHashMap<>());
    private static final AtomicLong NEXT = new AtomicLong(1);
    private static final ThreadLocal<byte[]> BUFFER = ThreadLocal.withInitial(() -> new byte[64 * 1024]);
    private static volatile boolean installed;

    private JvmSources() {}

    /** A bound directory: its files, opened once each, with absolute mapped reads or short-lived clones. */
    private static final class Source {
        final long handle;
        final Directory dir;
        final Path key;
        final Map<String, IndexInput> inputs = new ConcurrentHashMap<>();
        volatile boolean closed;

        Source(long handle, Directory dir) {
            this.handle = handle;
            this.dir = dir;
            this.key = Path.of(KEY_PREFIX + handle);
        }

        IndexInput input(String name) throws IOException {
            IndexInput in = inputs.get(name);
            if (in == null) {
                synchronized (this) {
                    in = inputs.get(name);
                    if (in == null) {
                        if (closed) {
                            throw new SourceClosedException(handle);
                        }
                        in = dir.openInput(name, IOContext.DEFAULT);
                        inputs.put(name, in);
                    }
                }
            }
            return in;
        }

        synchronized void close() {
            closed = true;
            for (IndexInput in : inputs.values()) {
                try {
                    in.close();
                } catch (IOException e) {
                    logger.debug("closing a JVM-sourced input failed", e);
                }
            }
            inputs.clear();
        }
    }

    /** Registers the range upcall with the native library, once per JVM. */
    @SuppressWarnings("restricted") // an upcall stub is the point
    public static synchronized void install() {
        if (installed) {
            return;
        }
        try {
            MethodHandle target = MethodHandles.lookup()
                .findStatic(
                    JvmSources.class,
                    "upcall",
                    MethodType.methodType(long.class, long.class, MemorySegment.class, long.class, long.class, MemorySegment.class, long.class)
                );
            FunctionDescriptor fd = FunctionDescriptor.of(JAVA_LONG, JAVA_LONG, ADDRESS, JAVA_LONG, JAVA_LONG, ADDRESS, JAVA_LONG);
            MemorySegment stub = Linker.nativeLinker().upcallStub(target, fd, Arena.global());
            int rc = NativeStore.storeSetRangeUpcall(stub);
            if (rc != NativeBridge.OK) {
                throw new IllegalStateException("accelerated-search: registering the range upcall failed: " + NativeBridge.lastError());
            }
            installed = true;
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    /**
     * The key native readers open {@code dir} at, binding it on first use, or {@code null} when it
     * cannot be bound (the library refused it; the reason is logged).
     */
    public static Path key(Directory dir) {
        Source bound = BY_DIRECTORY.get(dir);
        if (bound != null) {
            return bound.key;
        }
        synchronized (JvmSources.class) {
            bound = BY_DIRECTORY.get(dir);
            if (bound != null) {
                return bound.key;
            }
            if (RELEASED.contains(dir)) {
                return null;
            }
            install();
            Source source = new Source(NEXT.getAndIncrement(), dir);
            byte[] files;
            try {
                files = fileList(dir);
            } catch (IOException e) {
                logger.warn("accelerated-search: listing a searchable snapshot's files failed", e);
                return null;
            }
            SOURCES.put(source.handle, source);
            int rc = NativeStore.storeBindJvmSource(source.key.toString(), source.handle, files);
            if (rc != NativeBridge.OK) {
                SOURCES.remove(source.handle);
                logger.warn("accelerated-search: binding a searchable snapshot failed ({}): {}", rc, NativeBridge.lastError());
                return null;
            }
            BY_DIRECTORY.put(dir, source);
            return source.key;
        }
    }

    /** Unbinds {@code dir} (its store closed): readers already open fail their next page miss. */
    public static synchronized void release(Directory dir) {
        RELEASED.add(dir);
        Source source = BY_DIRECTORY.remove(dir);
        if (source == null) {
            return;
        }
        NativeStore.storeUnbind(source.key.toString());
        SOURCES.remove(source.handle);
        source.close();
    }

    /** Sources bound now. */
    public static int bound() {
        return SOURCES.size();
    }

    /** A read on a source whose store closed. */
    private static final class SourceClosedException extends IOException {
        SourceClosedException(long handle) {
            super("searchable snapshot source " + handle + " is closed");
        }
    }

    static byte[] fileList(Directory dir) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        DataOutputStream out = new DataOutputStream(bytes);
        for (String name : dir.listAll()) {
            byte[] utf8 = name.getBytes(StandardCharsets.UTF_8);
            out.writeInt(utf8.length);
            out.write(utf8);
            out.writeLong(dir.fileLength(name));
        }
        out.flush();
        return bytes.toByteArray();
    }

    /** The native engine's read; see {@code store/jvm_source.rs}'s {@code RangeUpcall}. */
    @SuppressWarnings("restricted") // the segments are the native caller's, sized by its contract
    static long upcall(long source, MemorySegment name, long nameLen, long offset, MemorySegment out, long len) {
        try {
            String file = new String(name.reinterpret(nameLen).toArray(JAVA_BYTE), StandardCharsets.UTF_8);
            return read(source, file, offset, out.reinterpret(len));
        } catch (SourceClosedException e) {
            // Every page miss of a search still running on a closed shard lands here: no trace.
            logger.debug("accelerated-search: {}", e.getMessage());
            return -1;
        } catch (Throwable t) {
            logger.warn("accelerated-search: reading a searchable snapshot's file for the native engine failed", t);
            return -1;
        }
    }

    static long read(long handle, String file, long offset, MemorySegment out) throws IOException {
        Source source = SOURCES.get(handle);
        if (source == null) {
            throw new SourceClosedException(handle);
        }
        IndexInput root = source.input(file);
        long n = Math.min(out.byteSize(), Math.max(0, root.length() - offset));
        // Do not close a mapped clone or full-file slice. In Lucene 10.5
        // those share the root's segment array and close clears it.
        if (root instanceof org.apache.lucene.store.MemorySegmentAccessInput mapped) {
            MemorySegment slice = mapped.segmentSliceOrNull(offset, n);
            if (slice != null) {
                MemorySegment.copy(slice, 0, out, 0, n);
                return n;
            }
            // A range crossing a mapping boundary needs the buffered path.
            // The buffered read moves the shared cursor, so serialize these rare reads.
            synchronized (root) {
                return copyRange(root, offset, out, n);
            }
        }
        // Close ordinary clones promptly so snapshot cache blocks remain evictable.
        try (IndexInput in = root.clone()) {
            return copyRange(in, offset, out, n);
        }
    }

    private static long copyRange(IndexInput in, long offset, MemorySegment out, long n) throws IOException {
        in.seek(offset);
        byte[] buf = BUFFER.get();
        long done = 0;
        while (done < n) {
            int chunk = (int) Math.min(buf.length, n - done);
            in.readBytes(buf, 0, chunk);
            MemorySegment.copy(buf, 0, out, JAVA_BYTE, done, chunk);
            done += chunk;
        }
        return n;
    }
}
