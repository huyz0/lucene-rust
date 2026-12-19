/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.Map;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;

import org.apache.logging.log4j.LogManager;
import org.opensearch.action.bulk.BulkRequest;
import org.opensearch.action.bulk.BulkResponse;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.action.support.WriteRequest;
import org.opensearch.action.update.UpdateRequest;
import org.opensearch.action.update.UpdateResponse;
import org.opensearch.common.unit.TimeValue;
import org.opensearch.core.action.ActionListener;
import org.opensearch.search.builder.SearchSourceBuilder;
import org.opensearch.search.sort.SortOrder;
import org.opensearch.threadpool.Scheduler;
import org.opensearch.threadpool.ThreadPool;

/** Only the elected manager in a fully accelerated cluster owns the retention timer.
 * Recheck its election term, policy revision and the document version before applying a page. */
final class MlExpiryJob implements AutoCloseable {
    private final MlCommons ml;
    private final ThreadPool pool;
    private final Scheduler.Cancellable timer;
    private final AtomicBoolean running = new AtomicBoolean();
    private volatile boolean closed;
    private volatile long last = MlCommons.now();

    MlExpiryJob(MlCommons ml, ThreadPool pool) {
        this.ml = ml;
        this.pool = pool;
        timer = pool.scheduleWithFixedDelay(this::tick, TimeValue.timeValueMinutes(1), ThreadPool.Names.GENERIC);
    }

    @Override
    public void close() {
        closed = true;
        timer.cancel();
    }

    static boolean remote(MlCommons ml) {
        return switch (ml.setting(MlSettings.REMOTE_METADATA_TYPE)) {
            case "RemoteOpenSearch", "AWSDynamoDB", "AWSOpenSearchService" -> true;
            default -> false;
        };
    }

    private boolean active(long term) {
        var state = ml.clusterState();
        return !closed && MlRoutingSync.localManager(state) && state.term() == term
            && ml.setting(MlSettings.ML_COMMONS_MEMORY_RETENTION_ENABLED)
            && ml.setting(MlSettings.ML_COMMONS_AGENTIC_MEMORY_ENABLED) && !remote(ml)
            && state.nodes().getNodes().values().stream().allMatch(MlStockNodes::ours);
    }

    private void tick() {
        long interval = TimeUnit.HOURS.toMillis(ml.setting(MlSettings.ML_COMMONS_MEMORY_RETENTION_JOB_INTERVAL_HOURS));
        var state = MlRoutingSync.scheduledState(ml.clusterService.isStateInitialised(), ml::clusterState);
        if (MlCommons.now() - last < interval || !MlRoutingSync.localManager(state) || !active(state.term())) return;
        last = MlCommons.now();
        if (!ml.clusterState().metadata().hasIndex(".plugins-ml-jobs")) {
            trigger();
            return;
        }
        ml.getDoc(".plugins-ml-jobs", "MEMORY_RETENTION", ActionListener.wrap(job -> {
            if (!job.isExists() || !Boolean.FALSE.equals(job.getSourceAsMap().get("enabled"))) trigger();
        }, e -> LogManager.getLogger(MlExpiryJob.class).warn("Unable to read retention job", e)));
    }

    private static Map<String, Object> response(String status, String message) {
        boolean started = status.equals("triggered");
        return Map.of("status", status, "message", message, "acknowledged", started, "triggered", started);
    }

    @SuppressWarnings("try") // Do not retain the triggering administrator in background work.
    Map<String, Object> trigger() {
        if (remote(ml)) return response("remote_metadata_store",
            "Memory retention job cannot run while a remote metadata store is configured; the container registry is not in the local cluster.");
        if (!ml.setting(MlSettings.ML_COMMONS_MEMORY_RETENTION_ENABLED)) return response("retention_disabled",
            "Memory retention is disabled (plugins.ml_commons.memory.retention_enabled=false); nothing was triggered.");
        long term = ml.clusterState().term();
        if (!active(term)) throw new org.opensearch.OpenSearchStatusException("Cluster manager not available", org.opensearch.core.rest.RestStatus.SERVICE_UNAVAILABLE);
        if (!running.compareAndSet(false, true)) return response("already_running",
            "Memory retention job is already in progress; this invocation was skipped to avoid double-running.");
        try (var ignored = pool.getThreadContext().stashContext()) {
            pool.generic().execute(() -> next(term, null));
        } catch (RuntimeException e) {
            running.set(false);
            throw e;
        }
        return response("triggered", "Memory retention job triggered. Deletions run asynchronously per configured retention policy.");
    }

    private void stop(Exception failure) {
        running.set(false);
        if (failure != null) LogManager.getLogger(MlExpiryJob.class).warn("Memory retention scan stopped", failure);
    }

    private void next(long term, Object[] cursor) {
        try {
            if (!active(term) || !ml.clusterState().metadata().hasIndex(MlMemoryContainers.CONTAINER)) {
                stop(null);
                return;
            }
            var source = new SearchSourceBuilder().size(1).seqNoAndPrimaryTerm(true).sort("_id", SortOrder.ASC);
            if (cursor != null) source.searchAfter(cursor);
            ml.searchDocs(new SearchRequest(MlMemoryContainers.CONTAINER).source(source).allowPartialSearchResults(false), ActionListener.wrap(page -> {
                var hits = page.getHits().getHits();
                if (hits.length == 0) {
                    stop(null);
                    return;
                }
                var hit = hits[0];
                var after = hit.getSortValues();
                String id = hit.getId();
                ActionListener<Map<String, Object>> done = ActionListener.wrap(result -> delay(term, after), failure -> {
                    LogManager.getLogger(MlExpiryJob.class).warn("Memory retention skipped container [{}]", id, failure);
                    delay(term, after);
                });
                var run = new Run(term, id, hit.getSeqNo(), hit.getPrimaryTerm());
                new MlExpiry(ml, id, hit.getSourceAsMap()).execute(run, done);
            }, this::stop));
        } catch (RuntimeException e) {
            stop(e);
        }
    }

    private void delay(long term, Object[] after) {
        int seconds = ml.setting(MlSettings.ML_COMMONS_MEMORY_RETENTION_JOB_THROTTLE_SECONDS);
        pool.schedule(() -> next(term, after), TimeValue.timeValueSeconds(seconds), ThreadPool.Names.GENERIC);
    }

    final class Run {
        private final long term;
        private final String id;
        private long seq;
        private long primary;

        Run(long term, String id, long seq, long primary) {
            this.term = term;
            this.id = id;
            this.seq = seq;
            this.primary = primary;
        }

        void stamp(Map<String, Object> fields, ActionListener<Void> then) {
            if (!active(term)) throw new IllegalStateException("Retention job no longer active");
            var update = new UpdateRequest(MlMemoryContainers.CONTAINER, id).doc(fields).setIfSeqNo(seq).setIfPrimaryTerm(primary)
                .setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
            MlIndices.system(ml.client(), l -> ml.client().update(update, l), ActionListener.<UpdateResponse>wrap(r -> {
                seq = r.getSeqNo();
                primary = r.getPrimaryTerm();
                then.onResponse(null);
            }, then::onFailure));
        }

        void remove(BulkRequest batch, ActionListener<Void> then) {
            if (batch.numberOfActions() == 0) {
                then.onResponse(null);
                return;
            }
            ml.getDoc(MlMemoryContainers.CONTAINER, id, ActionListener.wrap(doc -> {
                if (!active(term) || !doc.isExists() || doc.getSeqNo() != seq || doc.getPrimaryTerm() != primary) {
                    throw new IllegalStateException("Retention policy or cluster manager changed");
                }
                batch.setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
                MlIndices.system(ml.client(), l -> ml.client().bulk(batch, l), ActionListener.<BulkResponse>wrap(result -> {
                    if (result.hasFailures()) throw new IllegalStateException("Memory changed during expiry");
                    then.onResponse(null);
                }, then::onFailure));
            }, then::onFailure));
        }
    }
}
