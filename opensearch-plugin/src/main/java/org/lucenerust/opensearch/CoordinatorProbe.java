package org.lucenerust.opensearch;

import java.util.HashMap;
import java.util.Map;
import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;
import org.apache.lucene.search.ScoreDoc;
import org.apache.lucene.search.TopDocs;
import org.opensearch.action.search.QueryPhaseResultConsumer;
import org.opensearch.action.search.SearchPhaseContext;
import org.opensearch.action.search.SearchPhaseName;
import org.opensearch.action.search.SearchPhaseResults;
import org.opensearch.search.SearchPhaseResult;
import org.opensearch.search.pipeline.AbstractProcessor;
import org.opensearch.search.pipeline.Processor;
import org.opensearch.search.pipeline.SearchPhaseResultsProcessor;

/** Opt-in shadow merge. Never consume, reorder or assign shard IDs to OpenSearch's own hits. */
final class CoordinatorProbe extends AbstractProcessor implements SearchPhaseResultsProcessor {
    static final String TYPE = "accelerated_merge_probe";
    private static final Logger LOG = LogManager.getLogger(CoordinatorProbe.class);

    static Map<String, Processor.Factory<SearchPhaseResultsProcessor>> register(
        Map<String, Processor.Factory<SearchPhaseResultsProcessor>> existing
    ) {
        var processors = new HashMap<>(existing);
        processors.put(TYPE, (factories, tag, description, ignoreFailure, config, context) ->
            new CoordinatorProbe(tag, description, ignoreFailure));
        return Map.copyOf(processors);
    }

    CoordinatorProbe(String tag, String description, boolean ignoreFailure) {
        super(tag, description, ignoreFailure);
    }

    @Override
    public String getType() {
        return TYPE;
    }

    @Override
    public SearchPhaseName getBeforePhase() {
        return SearchPhaseName.QUERY;
    }

    @Override
    public SearchPhaseName getAfterPhase() {
        return SearchPhaseName.FETCH;
    }

    @Override
    public <R extends SearchPhaseResult> void process(SearchPhaseResults<R> results, SearchPhaseContext context) {
        int count = context.getNumShards();
        if (!(results instanceof QueryPhaseResultConsumer) || count < 2 || count > 64) {
            return;
        }
        var source = context.getRequest().source();
        if (source == null || source.sorts() != null || source.aggregations() != null
            || source.collapse() != null || source.searchAfter() != null || source.rescores() != null) {
            return;
        }
        int from = Math.max(0, source.from());
        int size = source.size() < 0 ? 10 : source.size();
        if (size == 0 || size > 100 || from > 100 - size) {
            return;
        }
        var shards = results.getAtomicArray();
        if (shards.length() != count) {
            return;
        }
        TopDocs[] copies = new TopDocs[count];
        int candidates = 0;
        for (int i = 0; i < count; i++) {
            R shard = shards.get(i);
            var query = shard == null ? null : shard.queryResult();
            if (query == null || query.isNull() || query.hasConsumedTopDocs()) {
                return;
            }
            copies[i] = copy(query.topDocs().topDocs, i, from + size);
            if (copies[i] == null) {
                return;
            }
            candidates += copies[i].scoreDocs.length;
        }
        long start = System.nanoTime();
        TopDocs page = TopDocs.merge(from, size, copies);
        long elapsed = System.nanoTime() - start;
        LOG.info("accelerated_merge_probe shards={} candidates={} hits={} merge_ns={}",
            count, candidates, page.scoreDocs.length, elapsed);
    }

    static TopDocs copy(TopDocs docs, int shard, int limit) {
        if (docs.getClass() != TopDocs.class || docs.scoreDocs.length > limit) {
            return null;
        }
        ScoreDoc[] hits = new ScoreDoc[docs.scoreDocs.length];
        for (int i = 0; i < hits.length; i++) {
            ScoreDoc hit = docs.scoreDocs[i];
            if (hit.getClass() != ScoreDoc.class || hit.doc < 0 || !Float.isFinite(hit.score)) {
                return null;
            }
            hits[i] = new ScoreDoc(hit.doc, hit.score, shard);
        }
        return new TopDocs(docs.totalHits, hits);
    }
}
