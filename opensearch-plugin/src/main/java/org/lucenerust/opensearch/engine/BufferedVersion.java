/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.engine;

import org.apache.lucene.util.BytesRef;
import org.lucenerust.opensearch.NativeLive;
import org.opensearch.index.engine.Engine;
import org.opensearch.index.translog.Translog;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.Arrays;

/** One transient point read under the engine's ID lock. Never installed in the version map. */
final class BufferedVersion extends VersionValue {
    /**
     * {@link #lookup}'s answer when the buffers hold a query delete not yet resolved: the caller
     * refreshes its internal reader and reads that, as for a version map unsafe to read.
     */
    static final VersionValue UNRESOLVED = new VersionValue(-1, -1, -1) {
        @Override
        public String toString() {
            return "UNRESOLVED";
        }
    };
    private final byte[] bytes;

    private BufferedVersion(ByteBuffer data) {
        super(data.getLong(), data.getLong(), data.getLong());
        bytes = data.array();
    }

    Translog.Index operation(String id) {
        return new Translog.Index(id, seqNo, term, version, Arrays.copyOfRange(bytes, 24, bytes.length), null, -1);
    }

    static void record(org.opensearch.index.engine.DocumentIndexWriter writer, LiveVersionMap map,
                       Engine.Index index, Engine.IndexResult result, boolean trackLocation) {
        boolean live = writer instanceof AcceleratedIndexWriter w && w.liveSearch();
        if (live && canOmit((AcceleratedIndexWriter) writer, map, index)) return;
        Translog.Location location = live || trackLocation ? result.getTranslogLocation() : null;
        IndexVersionValue value = new IndexVersionValue(location, result.getVersion(), index.seqNo(), index.primaryTerm());
        if (live) {
            map.putIndexUnderLock(index.uid().bytes(), value);
        } else {
            map.maybePutIndexUnderLock(index.uid().bytes(), value);
        }
    }

    /** A map entry from recovery or an earlier ineligible write must stay authoritative until refresh. */
    private static boolean canOmit(AcceleratedIndexWriter writer, LiveVersionMap map, Engine.Index index) {
        if (writer.live().idLookup() == false || index.routing() != null || index.docs().size() != 1) return false;
        BytesRef stored = index.parsedDoc().rootDoc().getBinaryValue("_source");
        if (stored == null || stored.length == 0 || stored.equals(index.source().toBytesRef()) == false) return false;
        BytesRef uid = index.uid().bytes();
        VersionValue previous = map.getUnderLock(uid);
        if (previous == null) return true;
        if (previous.isDelete() == false) return false;
        map.removeTombstoneUnderLock(uid);
        return true;
    }

    static VersionValue lookup(AcceleratedIndexWriter writer, AcceleratedReaderManager readers, BytesRef uid, boolean source) {
        if (writer.live().idLookup() == false) return null;
        try {
            // The map miss precedes acquisition, so its retired entries are
            // covered by this reader or an earlier one.
            var reader = readers.acquire();
            long version;
            try {
                version = AcceleratedReaderManager.version(reader);
            } finally {
                readers.release(reader);
            }
            byte[][] out = new byte[1][];
            writer.indexingLock().readLock().lock();
            try {
                writer.check(NativeLive.liveId(writer.handle(), uid, source, version, out), "looking up buffered ID");
            } finally {
                writer.indexingLock().readLock().unlock();
            }
            byte[] data = out[0];
            if (data.length == 0) return null;
            if (data.length == 1) return UNRESOLVED;
            if (data.length < 24 || (source && data.length == 24)) {
                throw new IOException("incomplete buffered ID result");
            }
            return new BufferedVersion(ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN));
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }
}
