/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;
import org.apache.lucene.index.IndexReader;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.ScoreDoc;
import org.lucenerust.opensearch.knn.KnnHitsQuery;
import org.lucenerust.opensearch.knn.KnnLeafVectorQuery;
import org.lucenerust.opensearch.knn.KnnTarget;
import org.lucenerust.opensearch.knn.KnnTopVectorQuery;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;

/**
 * The KNN nodes of the query tree ({@code queries.rs}) and the whole-reader KNN request
 * ({@code knn.rs}):
 *
 * <ul>
 *   <li>{@link KnnLeafVectorQuery}, node 39: the field, the target, the kind ({@link #KNN_TOP_K}
 *       with {@code k} and {@code ef_search}, or {@link #KNN_RADIAL} with the least score), then
 *       the filter when there is one;
 *   <li>{@link KnnHitsQuery}, node 40: the reader's segment doc bases, then the hits as global doc
 *       id and score pairs.
 * </ul>
 *
 * The whole-reader request ends with the grouping: {@code 0}, or {@code 1}, the group field, its
 * kind ({@link NativeCollapse#NUMERIC} or {@link NativeCollapse#KEYWORD}) and the group size.
 *
 * {@link #topHits} is {@link KnnTopVectorQuery}'s native rewrite.
 */
final class KnnEncoder {
    private static final Logger logger = LogManager.getLogger(KnnEncoder.class);

    static final byte NODE_KNN = 39;
    static final byte NODE_DOC_AND_SCORE = 40;
    static final byte KNN_TOP_K = 0;
    static final byte KNN_RADIAL = 1;
    static final byte KNN_TARGET_FLOAT = 0;
    static final byte KNN_TARGET_BYTE = 1;

    /** What {@link #node} returns for a query that is none of these. */
    static final String NOT_KNN = "not_knn";

    private KnnEncoder() {}

    /** Appends {@code q} when it is a KNN query: null when written, a fallback reason when not, {@link #NOT_KNN} otherwise. */
    static String node(Query q, ByteArrayOutputStream out, ExtendedEncoder.Child child) {
        if (q instanceof KnnLeafVectorQuery k) {
            out.write(NODE_KNN);
            writeString(out, k.field());
            target(out, k.target());
            if (k.isRadial()) {
                out.write(KNN_RADIAL);
                writeInt(out, Float.floatToIntBits(k.minScore()));
            } else {
                out.write(KNN_TOP_K);
                writeInt(out, k.k());
                writeInt(out, k.efSearch());
            }
            if (k.filter() == null) {
                out.write(0);
                return null;
            }
            out.write(1);
            return child.node(k.filter());
        }
        if (q instanceof KnnHitsQuery h) {
            out.write(NODE_DOC_AND_SCORE);
            writeInt(out, h.docBases().length);
            for (int b : h.docBases()) {
                writeInt(out, b);
            }
            writeInt(out, h.docs().length);
            for (int i = 0; i < h.docs().length; i++) {
                writeInt(out, h.docs()[i]);
                writeInt(out, Float.floatToIntBits(h.scores()[i]));
            }
            return null;
        }
        if (q instanceof KnnTopVectorQuery) {
            return "clause_KnnTopVectorQuery_unrewritten";
        }
        return NOT_KNN;
    }

    /**
     * {@code q}'s hits over the searcher's native reader, or null when the reader has none (or its
     * filter cannot be written, or the native search fails), for Lucene to find.
     */
    static KnnHitsQuery topHits(NativeReaders readers, IndexSearcher searcher, KnnTopVectorQuery q) {
        IndexReader reader = searcher.getIndexReader();
        // A view of the writer's buffers: they are searched beside the native reader's segments,
        // numbered as the view's leaves.
        LiveDirectoryReader live = LiveDirectoryReader.find(reader);
        NativeReaders.Acquired acquired = readers.acquire(reader);
        if (acquired.handle() == 0) {
            return null;
        }
        ByteArrayOutputStream request = new ByteArrayOutputStream();
        writeString(request, q.field());
        target(request, q.target());
        writeInt(request, q.k());
        writeInt(request, q.candidates());
        if (q.filter() == null) {
            request.write(0);
        } else {
            request.write(1);
            if (QueryEncoder.encodeNode(q.filter(), request, searcher.getTopReaderContext()) != null) {
                return null;
            }
        }
        if (q.parents() == null) {
            request.write(0);
        } else {
            Query parents;
            try {
                parents = ExtendedEncoder.parentsQuery(q.parents());
            } catch (ReflectiveOperationException e) {
                parents = null;
            }
            if (parents == null) {
                return null;
            }
            request.write(1);
            if (QueryEncoder.encodeNode(parents, request, searcher.getTopReaderContext()) != null) {
                return null;
            }
            request.write(q.expand() ? 1 : 0);
        }
        writeInt(request, q.nprobes());
        if (q.explorationSlack() == null) {
            request.write(0);
        } else {
            request.write(1);
            writeInt(request, Float.floatToIntBits(q.explorationSlack()));
        }
        KnnTopVectorQuery.Grouping grouping = q.grouping();
        if (grouping == null) {
            request.write(0);
        } else {
            request.write(1);
            writeString(request, grouping.field());
            request.write(grouping.keyword() ? NativeCollapse.KEYWORD : NativeCollapse.NUMERIC);
            writeInt(request, grouping.size());
        }
        KnnTopVectorQuery.RecallTarget recall = q.recallTarget();
        if (recall != null) {
            writeLong(request, Double.doubleToLongBits(recall.recall()));
            writeLong(request, Double.doubleToLongBits(recall.sampleRate()));
            writeLong(request, Double.doubleToLongBits(recall.budget()));
            writeString(request, recall.key());
        }
        byte[] blob = request.toByteArray();
        // An expanded search returns every scored child of the k parents: a few per parent, usually;
        // a grouped one up to group_size documents of each of the k groups.
        int room = q.expand() ? (int) Math.min((long) q.k() * 8, Integer.MAX_VALUE - 8)
            : grouping != null ? (int) Math.min((long) q.k() * grouping.size(), Integer.MAX_VALUE - 8)
            : q.k();
        int[] docs = new int[room];
        float[] scores = new float[room];
        int[] count = new int[1];
        int rc = knn(acquired.handle(), live, blob, room, docs, scores, count);
        if (rc == NativeBridge.BUFFER_TOO_SMALL && count[0] > room) {
            room = count[0];
            docs = new int[room];
            scores = new float[room];
            rc = knn(acquired.handle(), live, blob, room, docs, scores, count);
        }
        if (rc != NativeBridge.OK) {
            // As every native search does: a failure falls back to Lucene rather than failing the query.
            logger.debug("accelerated-search: [knn] native search failed ({}): {}", rc, NativeBridge.lastError());
            return null;
        }
        ScoreDoc[] hits = new ScoreDoc[count[0]];
        for (int i = 0; i < hits.length; i++) {
            hits[i] = new ScoreDoc(docs[i], scores[i]);
        }
        return KnnHitsQuery.of(reader, hits);
    }

    /** How long a k-NN search Lucene answers waits for a buffer being flushed to be published. */
    private static final long FLUSH_WAIT_MILLIS = 30_000;

    /**
     * Gives Lucene the buffered documents of the searcher's realtime view (if it reads one), for a
     * k-NN search the native engine could not answer: without them Lucene would miss the buffered
     * vectors. Without a native reader of the searcher the committed segments answer alone, as
     * every other search over it does; throws when the buffers cannot be read.
     */
    static void readBuffersByLucene(NativeReaders readers, IndexSearcher searcher) throws IOException {
        IndexReader reader = searcher.getIndexReader();
        LiveDirectoryReader live = LiveDirectoryReader.find(reader);
        if (live == null || live.readsLucene()) {
            return;
        }
        NativeReaders.Acquired acquired = readers.acquireCommit(reader);
        if (acquired.handle() == 0) {
            return;
        }
        if (live.readByLucene(acquired.handle(), FLUSH_WAIT_MILLIS, reader) == false) {
            throw new IllegalStateException("realtime search: the buffered documents cannot be read by Lucene: " + NativeBridge.lastError());
        }
    }

    private static int knn(long handle, LiveDirectoryReader live, byte[] blob, int room, int[] docs, float[] scores, int[] count) {
        return live == null
            ? NativeSearch.readerKnn(handle, blob, room, docs, scores, count)
            : NativeSearch.liveViewKnn(handle, live.view().id(), blob, room, docs, scores, count);
    }

    private static void target(ByteArrayOutputStream out, KnnTarget t) {
        if (t.floats() != null) {
            out.write(KNN_TARGET_FLOAT);
            writeInt(out, t.floats().length);
            for (float f : t.floats()) {
                writeInt(out, Float.floatToIntBits(f));
            }
        } else {
            out.write(KNN_TARGET_BYTE);
            writeInt(out, t.bytes().length);
            out.writeBytes(t.bytes());
        }
    }

    private static void writeString(ByteArrayOutputStream out, String s) {
        byte[] b = s.getBytes(StandardCharsets.UTF_8);
        writeInt(out, b.length);
        out.writeBytes(b);
    }

    private static void writeLong(ByteArrayOutputStream out, long v) {
        writeInt(out, (int) v);
        writeInt(out, (int) (v >>> 32));
    }

    private static void writeInt(ByteArrayOutputStream out, int v) {
        out.write(v);
        out.write(v >>> 8);
        out.write(v >>> 16);
        out.write(v >>> 24);
    }
}
