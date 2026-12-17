/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;
import org.apache.lucene.index.IndexReader;
import org.apache.lucene.index.LeafReaderContext;
import org.apache.lucene.search.Explanation;
import org.apache.lucene.search.FilterWeight;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.ScoreDoc;
import org.apache.lucene.search.ScoreMode;
import org.apache.lucene.search.Weight;
import org.opensearch.search.internal.ContextIndexSearcher;
import org.lucenerust.opensearch.knn.KnnHitsMemo;
import org.lucenerust.opensearch.knn.KnnHitsQuery;

import java.io.IOException;

/**
 * The weight of a query only the native engine searches ({@code neural_sparse} on a {@code
 * sparse_vector} field) when OpenSearch asks for one outside the native query phase: the fetch
 * phase's {@code matched_queries}, {@code explain} and inner hits create the weight of the query
 * again, which failed the shard. The native engine finds every match over the searcher's reader,
 * once per request (kept with the reader context by {@link KnnHitsMemo}, so an explain per hit does
 * not search again), and the weight matches those: what the request's query phase matched.
 */
public final class NativeMatches {
    private static final Logger logger = LogManager.getLogger(NativeMatches.class);

    /**
     * The most matches kept for the request's later phases: a query matching more is searched
     * again by each weight, which bounds what a reader context holds.
     */
    static final int MAX_KEPT = 1 << 14;

    /** Hits fetched by the first native call: most queries match fewer, so one call answers them. */
    private static final int FIRST_ROOM = 1024;

    private NativeMatches() {}

    /**
     * The weight of {@code q}'s native matches over the searcher's reader; null when the native
     * engine does not answer it there (a searcher outside a search request, no native reader, a
     * query it does not encode, a realtime view whose buffers cannot be read), for the caller to build its own. Like a k-NN
     * rewrite's native search, the search runs to completion, past the request's timeout.
     */
    public static Weight weight(IndexSearcher searcher, Query q, ScoreMode scoreMode, float boost) throws IOException {
        if (searcher instanceof ContextIndexSearcher == false) {
            return null;
        }
        KnnHitsQuery hits = KnnHitsMemo.find(searcher, q);
        if (hits == null) {
            if (KnnHitsMemo.refused(searcher, q)) {
                return null;
            }
            ScoreDoc[] found = search(searcher, q);
            if (found == null) {
                KnnHitsMemo.refuse(searcher, q);
                return null;
            }
            hits = KnnHitsQuery.of(searcher.getIndexReader(), found);
            if (found.length <= MAX_KEPT) {
                KnnHitsMemo.keep(searcher, q, hits);
            }
        }
        Weight inner = hits.createWeight(searcher, scoreMode, boost);
        return new FilterWeight(q, inner) {
            @Override
            public Explanation explain(LeafReaderContext context, int doc) throws IOException {
                Explanation e = in.explain(context, doc);
                return e.isMatch()
                    ? Explanation.match(e.getValue(), q.toString())
                    : Explanation.noMatch(q + " does not match the document");
            }

            @Override
            public boolean isCacheable(LeafReaderContext ctx) {
                // Cached under q, these matches would answer a later search of q that Lucene runs.
                return false;
            }
        };
    }

    /**
     * Every match of {@code q} over the searcher's reader, by the native engine; null when it cannot
     * answer. Over a realtime view the writer's buffers are searched too, as segments after the
     * reader's (numbered as the view's leaves).
     */
    private static ScoreDoc[] search(IndexSearcher searcher, Query q) {
        IndexReader reader = searcher.getIndexReader();
        QueryEncoder.Encoded encoded = QueryEncoder.encode(q, field -> true, searcher.getTopReaderContext());
        if (encoded.blob() == null) {
            return null;
        }
        NativeReaders.Acquired acquired = NativeReaders.shared().acquire(reader);
        long handle = acquired.handle();
        if (handle == 0) {
            return null;
        }
        LiveDirectoryReader live = LiveDirectoryReader.find(reader);
        if (live != null) {
            // Only the terms the query reads; the view closes the handle.
            long[] whole = new long[1];
            int rc = NativeLive.liveViewReader(handle, live.view().id(), encoded.blob(), null, null, whole);
            if (rc != NativeBridge.OK) {
                NativeMemory.check(rc);
                logger.debug("accelerated-search: the buffers cannot be read as segments ({}): {}", rc, NativeBridge.lastError());
                return null;
            }
            handle = whole[0];
        }
        int room = Math.min(FIRST_ROOM, Math.max(1, reader.maxDoc()));
        int[] docs = new int[room];
        float[] scores = new float[room];
        long[] counts = new long[3];
        KnnHitsMemo.searched();
        int rc = NativeSearch.search(handle, encoded.blob(), room, Long.MAX_VALUE, docs, scores, counts);
        if (rc == NativeBridge.OK && counts[1] > room) {
            // Every match: at most the reader's documents.
            room = (int) Math.min(counts[1], reader.maxDoc());
            docs = new int[room];
            scores = new float[room];
            rc = NativeSearch.search(handle, encoded.blob(), room, Long.MAX_VALUE, docs, scores, counts);
        }
        if (rc != NativeBridge.OK) {
            logger.debug("accelerated-search: native matches of [{}] failed ({}): {}", q, rc, NativeBridge.lastError());
            return null;
        }
        int n = (int) counts[0];
        ScoreDoc[] out = new ScoreDoc[n];
        for (int i = 0; i < n; i++) {
            out[i] = new ScoreDoc(docs[i], scores[i]);
        }
        return out;
    }
}
