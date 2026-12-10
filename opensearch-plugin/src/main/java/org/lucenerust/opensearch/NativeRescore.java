/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import org.apache.lucene.search.Query;
import org.opensearch.search.internal.ContextIndexSearcher;
import org.opensearch.search.internal.SearchContext;
import org.opensearch.search.rescore.QueryRescorer;
import org.opensearch.search.rescore.RescoreContext;

import java.io.IOException;
import java.util.List;

/**
 * One {@code rescore} entry run natively: OpenSearch's {@link QueryRescorer} (Lucene's {@code
 * QueryRescorer} with OpenSearch's {@code QueryRescoreMode} combination), the rescore query scored
 * by {@code rescore_hits} in {@code crates/lucene-engine/src/reader_search.rs}. RescoreProcessor's loop
 * runs in {@code AcceleratedQueryPhaseSearcher.rescore}.
 */
record NativeRescore(
    byte[] blob,
    int window,
    float queryWeight,
    float rescoreQueryWeight,
    int mode,
    RescoreContext context
) {
    /** Whether this rescorer runs in Java over the native hits: another plugin's, or a query only Java can score. */
    boolean java() {
        return blob == null;
    }

    /** Records the window's documents of a query rescorer, for explain; a Java rescorer keeps its own. */
    void rescored(java.util.Set<Integer> window) {
        if (context instanceof QueryRescorer.QueryRescoreContext q) {
            q.setRescoredDocs(window);
        }
    }

    /** Whether {@code ctx} rescores: a non-scroll search that asks for hits and has rescorers. */
    static boolean applies(SearchContext ctx) {
        return ctx.rescore() != null && ctx.rescore().isEmpty() == false && ctx.scrollContext() == null && ctx.size() > 0;
    }

    /** Whether every rescorer of {@code ctx} is OpenSearch's {@link QueryRescorer}, which runs natively. */
    static boolean nativeOnly(SearchContext ctx) {
        for (RescoreContext r : ctx.rescore()) {
            if (queryRescorer(r) == null) {
                return false;
            }
        }
        return true;
    }

    /**
     * Whether the rescorers of {@code ctx} can follow a native search: each is OpenSearch's {@link QueryRescorer}
     * (run natively) or another plugin's, whose {@code rescore} runs in Java over the native hits.
     */
    static boolean supported(SearchContext ctx) {
        for (RescoreContext r : ctx.rescore()) {
            if (r.rescorer() == QueryRescorer.INSTANCE && queryRescorer(r) == null) {
                return false;
            }
        }
        return true;
    }

    private static QueryRescorer.QueryRescoreContext queryRescorer(RescoreContext r) {
        return r.rescorer() == QueryRescorer.INSTANCE
            && r instanceof QueryRescorer.QueryRescoreContext q
            && q.parsedQuery() != null
            && q.scoreMode() != null ? q : null;
    }

    /** {@link #encode} for a caller that cannot run a Java rescorer; such an entry is a fallback reason. */
    static String encodeNativeOnly(SearchContext ctx, ContextIndexSearcher searcher, SimilarityEncoder similarities, List<NativeRescore> out) {
        String reason = encode(ctx, searcher, similarities, out);
        return reason == null && out.stream().anyMatch(NativeRescore::java) ? FallbackReason.RESCORE_ANY.key() + "java" : reason;
    }

    /**
     * Encodes each rescorer of {@code ctx} into {@code out}, its query rewritten as Lucene's
     * QueryRescorer rewrites it ({@code searcher.rewrite}); returns null, or why one cannot run.
     */
    static String encode(SearchContext ctx, ContextIndexSearcher searcher, SimilarityEncoder similarities, List<NativeRescore> out) {
        for (RescoreContext r : ctx.rescore()) {
            QueryRescorer.QueryRescoreContext q = queryRescorer(r);
            if (q == null) {
                out.add(new NativeRescore(null, r.getWindowSize(), 0f, 0f, 0, r));
                continue;
            }
            Query query;
            try {
                query = searcher.rewrite(q.parsedQuery().query());
            } catch (IOException | RuntimeException e) {
                return FallbackReason.RESCORE_QUERY.key();
            }
            // A root range or match_all that ContextIndexSearcher.rewrite resolved to OpenSearch's
            // approximation (for the search's own size) matches only the documents it visits
            // first: the rescore then scales the rest by query_weight alone, which the exact native
            // query does not reproduce.
            if (SearchSupport.approximated(query)) {
                return FallbackReason.RESCORE_APPROXIMATE.key();
            }
            QueryEncoder.Encoded enc = QueryEncoder.encode(query, similarities, searcher.getTopReaderContext());
            if (enc.fallbackReason() != null) {
                // A query only Java can score (another plugin's, such as learning to rank): OpenSearch's
                // QueryRescorer runs in Java over the native hits.
                out.add(new NativeRescore(null, q.getWindowSize(), 0f, 0f, 0, q));
                continue;
            }
            out.add(new NativeRescore(similarities.prefix(enc.blob()), q.getWindowSize(), q.queryWeight(), q.rescoreQueryWeight(), q.scoreMode().ordinal(), q));
        }
        return null;
    }
}
