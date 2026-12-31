/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.MemorySegment;
import java.lang.invoke.MethodHandle;
import org.apache.lucene.index.Term;
import org.apache.lucene.search.ScoreDoc;

import static java.lang.foreign.ValueLayout.*;
import static org.lucenerust.opensearch.NativeBridge.INVALID_ARGUMENT;
import static org.lucenerust.opensearch.NativeBridge.OK;
import static org.lucenerust.opensearch.NativeCall.*;

/** Materialize search output before the caller releases its scratch frame. */
final class NativeScoreOutput {
    private NativeScoreOutput() {}

    private static final class H {
        static final MethodHandle SEARCH_SLICED = bind(
            "ffi_jvm_reader_search_sliced",
            FunctionDescriptor.of(
                JAVA_INT,
                JAVA_LONG,
                ADDRESS,
                JAVA_LONG,
                ADDRESS,
                JAVA_LONG,
                JAVA_LONG,
                JAVA_LONG,
                ADDRESS,
                ADDRESS,
                JAVA_LONG,
                ADDRESS,
                ADDRESS,
                ADDRESS
            )
        );
    }

    /**
     * {@code NativeSearch.scorePage} for a concurrent search: {@code slices} (the searcher's
     * {@code LeafSlice}s, {@link #slices}) each collected by its own collector, as Lucene's
     * {@code TopScoreDocCollectorManager} collects them, their hits merged and totals summed. The
     * request must carry no {@code min_score}.
     */
    static int scorePageSliced(long handle, byte[] query, byte[] slices, int topN, long limit, Term shortcut, NativeSearch.ScorePage page) {
        if (query == null || slices == null || topN < 1) {
            return fail(INVALID_ARGUMENT, "scorePageSliced: a query, slices and topN of at least 1 are needed");
        }
        long[] counts = page.counts;
        try (Scratch s = Scratch.open()) {
            int rc = searchSlicedInto(s, handle, query, slices, topN, limit, null, null, counts, page);
            if (rc != OK) {
                return rc;
            }
        }
        if (shortcut == null) {
            return OK;
        }
        if (limit > 0 && counts[2] == 0) {
            counts[3] = counts[1];
            return OK;
        }
        long[] df = new long[1];
        int rc = NativeSearch.docFreq(handle, shortcut.field().getBytes(java.nio.charset.StandardCharsets.UTF_8), termBytes(shortcut), df);
        counts[3] = df[0];
        return rc;
    }

    /**
     * {@code NativeSearch.search} over {@code slices} ({@link SearchSlices}): the hits into
     * {@code outDocs}/{@code outScores}, or {@code page} when given, and {@code outCounts[0..3)}
     * as {@link #searchInto} writes them.
     */
    static int searchSliced(long handle, byte[] query, byte[] slices, int topN, long limit, int[] outDocs, float[] outScores, long[] outCounts) {
        if (query == null || slices == null || topN < 1) {
            return fail(INVALID_ARGUMENT, "searchSliced: a query, slices and topN of at least 1 are needed");
        }
        try (Scratch s = Scratch.open()) {
            return searchSlicedInto(s, handle, query, slices, topN, limit, outDocs, outScores, outCounts, null);
        }
    }

    private static int searchSlicedInto(Scratch s, long handle, byte[] query, byte[] slices, int topN, long limit, int[] outDocs, float[] outScores, long[] outCounts, NativeSearch.ScorePage page) {
        MemorySegment docs = s.room(JAVA_INT, topN);
        MemorySegment scores = s.room(JAVA_FLOAT, topN);
        MemorySegment out = s.alloc(3 * Long.BYTES);
        int rc;
        try {
            rc = (int) H.SEARCH_SLICED.invokeExact(
                handle,
                s.bytes(query),
                (long) query.length,
                s.bytes(slices),
                (long) slices.length,
                (long) topN,
                limit,
                docs,
                scores,
                (long) topN,
                out,
                out.asSlice(Long.BYTES),
                out.asSlice(2 * Long.BYTES)
            );
        } catch (Throwable t) {
            throw rethrow(t);
        }
        if (rc != OK) {
            return rc;
        }
        int n = Math.toIntExact(out.get(JAVA_LONG, 0));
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
        outCounts[1] = out.get(JAVA_LONG, Long.BYTES);
        outCounts[2] = out.get(JAVA_BOOLEAN, 2 * Long.BYTES) ? 1 : 0;
        return OK;
    }

    /**
     * The searcher's slices ({@code IndexSearcher.getSlices()}, intra-segment partitions
     * included) as {@code decode_partitions} reads them: per partition the leaf's ordinal and its
     * {@code [minDocId, maxDocId)}; null when the search is not concurrent or has one slice of
     * whole segments, which the sequential search answers alike.
     */
    static byte[] slices(org.opensearch.search.internal.SearchContext ctx) {
        if (ctx.shouldUseConcurrentSearch() == false) {
            return null;
        }
        return SearchSlices.encode(ctx.searcher().getSlices());
    }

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
