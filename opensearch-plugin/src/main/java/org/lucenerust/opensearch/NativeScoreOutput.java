/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.lang.foreign.MemorySegment;
import java.lang.invoke.MethodHandle;
import org.apache.lucene.index.Term;
import org.apache.lucene.search.ScoreDoc;

import static java.lang.foreign.ValueLayout.*;
import static org.lucenerust.opensearch.NativeBridge.OK;
import static org.lucenerust.opensearch.NativeCall.*;

/** Materialize search output before the caller releases its scratch frame. */
final class NativeScoreOutput {
    private NativeScoreOutput() {}

    static byte[] termBytes(Term shortcut) {
        var bytes = shortcut.bytes();
        return bytes.offset == 0 && bytes.length == bytes.bytes.length ? bytes.bytes
            : java.util.Arrays.copyOfRange(bytes.bytes, bytes.offset, bytes.offset + bytes.length);
    }

    static int searchInto(
        MethodHandle search,
        Scratch s,
        long handle,
        byte[] query,
        int topN,
        long countLimit,
        int[] outDocs,
        float[] outScores,
        long[] outCounts,
        NativeSearch.ScorePage page
    ) {
        MemorySegment docs = s.room(JAVA_INT, topN);
        MemorySegment scores = s.room(JAVA_FLOAT, topN);
        MemorySegment counts = s.alloc(3 * Long.BYTES);
        int rc;
        try {
            rc = (int) search.invokeExact(
                handle,
                s.bytes(query),
                (long) query.length,
                (long) topN,
                countLimit,
                docs,
                scores,
                (long) topN,
                counts,
                counts.asSlice(Long.BYTES),
                counts.asSlice(2 * Long.BYTES)
            );
        } catch (Throwable t) {
            throw rethrow(t);
        }
        if (rc != OK) {
            return rc;
        }
        int n = Math.toIntExact(counts.get(JAVA_LONG, 0));
        if (page == null) {
            MemorySegment.copy(docs, JAVA_INT, 0, outDocs, 0, n);
            MemorySegment.copy(scores, JAVA_FLOAT, 0, outScores, 0, n);
        } else {
            page.hits = new ScoreDoc[n];
            for (int i = 0; i < n; i++) {
                page.hits[i] = new ScoreDoc(docs.getAtIndex(JAVA_INT, i), scores.getAtIndex(JAVA_FLOAT, i));
            }
        }
        outCounts[0] = n;
        outCounts[1] = counts.get(JAVA_LONG, Long.BYTES);
        outCounts[2] = counts.get(JAVA_BOOLEAN, 2 * Long.BYTES) ? 1 : 0;
        return OK;
    }
}
