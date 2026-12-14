/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.TimeUnit;

import org.opensearch.OpenSearchStatusException;
import org.opensearch.action.bulk.BulkRequest;
import org.opensearch.action.delete.DeleteRequest;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.rest.RestStatus;
import org.opensearch.index.query.QueryBuilders;
import org.opensearch.search.SearchHit;
import org.opensearch.search.builder.SearchSourceBuilder;
import org.opensearch.search.sort.SortOrder;

/** One container at a time. Scan metadata only, in pages, with stable document IDs as tie breakers. */
final class MlExpiry {
    private static final String BASELINE = "orphan_sweep_baseline_time";
    private static final int PAGE = 500;
    private static final int COUNT_CAP = 50000;
    private static final String[] FIELDS = {"created_time", "last_updated_time", "session_id", "namespace.session_id", "pinned", "memory_container_id"};
    private final MlCommons ml;
    private final String id;
    private final Map<String, Object> config;
    private final Map<String, Object> policy = new LinkedHashMap<>();
    private final String origin;
    private final long now = MlCommons.now();
    private final List<String> warnings = new ArrayList<>();
    private final Set<String> expired = new HashSet<>();
    private final Map<String, Map<String, Long>> counts = new LinkedHashMap<>();
    private final int ttl;
    private final long baseline;
    private long skipped;
    private MlExpiryJob.Run run;

    void execute(MlExpiryJob.Run job, ActionListener<Map<String, Object>> listener) {
        run = job;
        if (policy.isEmpty()) {
            listener.onResponse(result());
            return;
        }
        Map<String, Object> stamp = new HashMap<>();
        if (origin.equals("default")) stamp.put("configuration", Map.of("retention_policy", policy));
        if (baseline == 0 && !Boolean.TRUE.equals(config.get("disable_session"))) stamp.put(BASELINE, now);
        if (stamp.isEmpty()) evaluate(listener);
        else job.stamp(stamp, ActionListener.wrap(v -> evaluate(listener), listener::onFailure));
    }

    private void select(BulkRequest batch, SearchHit hit, String type) {
        if (run == null) return;
        if (!index(type).equals(hit.getIndex()) || !id.equals(hit.getSourceAsMap().get("memory_container_id"))) {
            throw new IllegalArgumentException("Retention document outside container");
        }
        batch.add(new DeleteRequest(hit.getIndex(), hit.getId()).setIfSeqNo(hit.getSeqNo()).setIfPrimaryTerm(hit.getPrimaryTerm()));
    }

    private void apply(BulkRequest batch, ActionListener<Void> next) {
        if (run == null) next.onResponse(null);
        else run.remove(batch, next);
    }

    MlExpiry(MlCommons ml, String id, Map<String, Object> container) {
        this.ml = ml;
        this.id = id;
        config = MlMemoryContainers.configuration(container);
        baseline = time(container.get(BASELINE));
        ttl = ml.setting(MlSettings.ML_COMMONS_MEMORY_WORKING_MEMORY_TTL_DAYS);
        if (config.get("retention_policy") instanceof Map<?, ?> stored && !stored.isEmpty()) {
            stored.forEach((k, v) -> policy.put(k.toString(), v));
            origin = "stored";
        } else {
            if (!config.containsKey("retention_policy") || config.get("retention_policy") != null) MlRetention.defaults(ml, policy);
            origin = policy.isEmpty() ? "none" : "default";
        }
        for (String type : List.of("sessions", "long_term", "history", "working_memory")) counts.put(type, new LinkedHashMap<>());
        counts.get("working_memory").putAll(Map.of("cascade", 0L, "ttl", 0L, "orphan", 0L));
    }

    static void preview(MlCommons ml, String id, ActionListener<Map<String, Object>> listener) {
        ml.containers().enabled();
        if (id == null) {
            var source = new SearchSourceBuilder().size(1001).sort("_id", SortOrder.ASC);
            ml.searchDocs(new SearchRequest(MlMemoryContainers.CONTAINER).source(source), ActionListener.wrap(response -> {
                var containers = new LinkedHashMap<String, Map<String, Object>>();
                for (SearchHit hit : response.getHits()) {
                    var doc = hit.getSourceAsMap();
                    try {
                        ml.containers().checkContainer(doc);
                        containers.put(hit.getId(), doc);
                    } catch (OpenSearchStatusException denied) {
                        if (denied.status() != RestStatus.FORBIDDEN) throw denied;
                    }
                }
                more(ml, containers.entrySet().iterator(), new ArrayList<>(), 0, listener);
            }, listener::onFailure));
            return;
        }
        ml.getDoc(MlMemoryContainers.CONTAINER, id, ActionListener.wrap(found -> {
            if (!found.isExists()) {
                throw new OpenSearchStatusException("Failed to find memory container with the provided memory container id: " + id, RestStatus.NOT_FOUND);
            }
            var doc = found.getSourceAsMap();
            ml.containers().checkContainer(doc);
            new MlExpiry(ml, id, doc).evaluate(listener);
        }, listener::onFailure));
    }

    private static void more(MlCommons ml, java.util.Iterator<Map.Entry<String, Map<String, Object>>> docs,
                             List<Object> results, int failures, ActionListener<Map<String, Object>> listener) {
        while (docs.hasNext() && results.size() < 1000) {
            var entry = docs.next();
            var job = new MlExpiry(ml, entry.getKey(), entry.getValue());
            if (job.disabled()) {
                results.add(job.result());
                continue;
            }
            job.evaluate(ActionListener.wrap(r -> {
                results.add(r);
                more(ml, docs, results, failures, listener);
            }, e -> more(ml, docs, results, failures + 1, listener)));
            return;
        }
        listener.onResponse(Map.of("skipped_count", failures, "truncated", docs.hasNext(), "results", results));
    }

    private boolean disabled() {
        if (MlExpiryJob.remote(ml)) {
            warnings.add("a remote metadata store is configured; the scheduled retention job does not run, so nothing would be deleted");
            return true;
        }
        if (!ml.setting(MlSettings.ML_COMMONS_MEMORY_RETENTION_ENABLED)) {
            warnings.add("retention is disabled cluster-wide (plugins.ml_commons.memory.retention_enabled=false);"
                + " the scheduled job will not run, so nothing would be deleted");
            return true;
        }
        return false;
    }

    private Map<String, Object> result() {
        Map<String, Object> effective = new LinkedHashMap<>();
        policy.forEach((k, v) -> effective.put(k.replace('-', '_'), v));
        if (ttl > 0) effective.put("working_memory_ttl_days", ttl);
        Map<String, Object> deletions = new LinkedHashMap<>();
        long total = 0;
        for (var entry : counts.entrySet()) {
            long sum = entry.getValue().values().stream().mapToLong(Long::longValue).sum();
            total += sum;
            deletions.put(entry.getKey(), Map.of("total", sum, "by_reason", entry.getValue()));
        }
        return Map.of("container_id", id, "evaluated_at", now, "policy_source", origin, "effective_policy", effective,
            "would_delete", deletions, "total_would_delete", total, "pinned_would_skip", skipped, "warnings", warnings);
    }

    private static long time(Object value) {
        if (!(value instanceof Number n) || n.longValue() <= 0) return 0;
        return n.longValue() < 10_000_000_000L ? n.longValue() * 1000L : n.longValue();
    }

    private boolean old(long stamp, int days) {
        return days > 0 && stamp > 0 && stamp < now - TimeUnit.DAYS.toMillis(days);
    }

    private String index(String type) {
        return MlMemoryContainers.index(config, type);
    }

    private void evaluate(ActionListener<Map<String, Object>> listener) {
        if (disabled()) {
            listener.onResponse(result());
            return;
        }
        if (policy.isEmpty()) {
            warnings.add("container has no retention policy and no cluster defaults apply; nothing would be deleted");
            listener.onResponse(result());
            return;
        }
        ActionListener<Void> work = ActionListener.wrap(v -> working(listener), listener::onFailure);
        ActionListener<Void> history = ActionListener.wrap(v -> scan("history", work), listener::onFailure);
        ActionListener<Void> facts = ActionListener.wrap(v -> scan("long-term", history), listener::onFailure);
        scan("sessions", facts);
    }

    private void scan(String type, ActionListener<Void> done) {
        boolean sessions = type.equals("sessions");
        boolean facts = config.get("llm_id") != null && config.get("strategies") instanceof List<?> list && !list.isEmpty();
        if (!(policy.get(type) instanceof Map<?, ?> rule) || sessions && Boolean.TRUE.equals(config.get("disable_session"))
            || !sessions && !facts || type.equals("history") && (Boolean.TRUE.equals(config.get("disable_history")) || rule.get("max_count") == null)) {
            done.onResponse(null);
            return;
        }
        String label = type.replace('-', '_');
        Map<String, Long> reasons = counts.get(label);
        reasons.put("retention_days", 0L);
        reasons.put("max_count", 0L);
        int max = rule.get("max_count") instanceof Number n ? n.intValue() : 0;
        int days = rule.get("retention_days") instanceof Number n ? n.intValue() : 0;
        String field = type.equals("history") ? "created_time" : "last_updated_time";
        // Keep the newest unpinned records directly. A separate count could become stale before the scan.
        // Walk newest first to protect the retained prefix. Only keep identifiers and versions of
        // the oldest overflow, so a capped sweep deletes in the same order as stock.
        var oldest = new java.util.ArrayDeque<Candidate>();
        long[] seen = {0, 0};
        pages(type, field, null, (hits, next) -> {
            BulkRequest batch = new BulkRequest();
            for (SearchHit hit : hits) {
                var doc = hit.getSourceAsMap();
                boolean aged = old(time(doc.get(field)), days);
                if (Boolean.TRUE.equals(doc.get("pinned"))) {
                    seen[1]++;
                    if (aged) skipped++;
                    continue;
                }
                if (aged) {
                    reasons.merge("retention_days", 1L, Long::sum);
                    if (sessions) expired.add(hit.getId());
                    select(batch, hit, type);
                } else if (max > 0 && ++seen[0] > max) {
                    if (!index(type).equals(hit.getIndex()) || !id.equals(doc.get("memory_container_id"))) {
                        throw new IllegalArgumentException("Retention document outside container");
                    }
                    if (oldest.size() == COUNT_CAP) oldest.removeFirst();
                    oldest.addLast(new Candidate(hit.getId(), hit.getSeqNo(), hit.getPrimaryTerm()));
                }
            }
            apply(batch, next);
        }, ActionListener.wrap(v -> {
            reasons.put("max_count", (long) oldest.size());
            if (run == null && (seen[0] - max > COUNT_CAP || sessions && oldest.size() == COUNT_CAP)) {
                warnings.add("count-based eviction for " + label + " exceeds the per-run cap of " + COUNT_CAP
                    + "; the dry-run reports the single-run amount and the remainder would be removed over subsequent runs");
            }
            if (sessions) oldest.forEach(candidate -> expired.add(candidate.key()));
            if (max > 0 && seen[1] > max) warnings.add("pinned count (" + seen[1] + ") exceeds max_count (" + max + ") for "
                + label + " \u2014 container will grow unbounded");
            if (run == null) done.onResponse(null);
            else drain(type, oldest, done);
        }, done::onFailure));
    }

    private record Candidate(String key, long sequence, long primary) {}

    private void drain(String type, java.util.Deque<Candidate> oldest, ActionListener<Void> done) {
        if (oldest.isEmpty()) {
            done.onResponse(null);
            return;
        }
        BulkRequest batch = new BulkRequest();
        while (!oldest.isEmpty() && batch.numberOfActions() < PAGE) {
            Candidate candidate = oldest.removeLast();
            batch.add(new DeleteRequest(index(type), candidate.key()).setIfSeqNo(candidate.sequence()).setIfPrimaryTerm(candidate.primary()));
        }
        apply(batch, ActionListener.wrap(v -> drain(type, oldest, done), done::onFailure));
    }

    private interface Page {
        void process(SearchHit[] hits, ActionListener<Void> next);
    }

    private void pages(String type, String field, Object[] after, Page consumer, ActionListener<Void> done) {
        var source = new SearchSourceBuilder().size(PAGE).fetchSource(FIELDS, null).seqNoAndPrimaryTerm(true)
            .query(QueryBuilders.termQuery("memory_container_id", id));
        if (field != null) source.sort(field, SortOrder.DESC);
        source.sort("_id", field == null ? SortOrder.ASC : SortOrder.DESC);
        if (after != null) source.searchAfter(after);
        ml.searchDocs(new SearchRequest(index(type)).source(source).allowPartialSearchResults(false), ActionListener.wrap(r -> {
            var hits = r.getHits().getHits();
            if (hits.length < PAGE) {
                consumer.process(hits, done);
            } else {
                Object[] cursor = hits[PAGE - 1].getSortValues();
                consumer.process(hits, ActionListener.wrap(v -> pages(type, field, cursor, consumer, done), done::onFailure));
            }
        }, done::onFailure));
    }

    private void working(ActionListener<Map<String, Object>> listener) {
        boolean sessionless = Boolean.TRUE.equals(config.get("disable_session"));
        int grace = ml.setting(MlSettings.ML_COMMONS_MEMORY_ORPHAN_TTL_DAYS);
        boolean sweep = !sessionless && !policy.isEmpty() && ml.clusterState().metadata().hasIndex(index("sessions"))
            && ml.clusterState().metadata().hasIndex(index("working"));
        if (sweep && baseline == 0) warnings.add("orphan sweep has not yet observed this container (no baseline); orphaned working memory would be"
            + " deferred one orphan_ttl_days window before any deletion");
        else if (sweep && !old(baseline, grace)) warnings.add("orphan sweep is within its first-observation grace window for this container;"
            + " orphaned working memory would not be deleted until the window elapses");
        boolean orphans = sweep && old(baseline, grace);
        if (!orphans && expired.isEmpty() && !(sessionless && ttl > 0)) {
            listener.onResponse(result());
            return;
        }
        Map<String, Long> reasons = counts.get("working_memory");
        pages("working", null, null, (hits, next) -> {
            BulkRequest batch = new BulkRequest();
            Map<String, List<DeleteRequest>> candidates = new HashMap<>();
            for (var hit : hits) {
                var doc = hit.getSourceAsMap();
                long stamp = time(doc.get("created_time"));
                // A replacement session may reuse the same ID after its predecessor expired.
                if (stamp >= now || time(doc.get("last_updated_time")) >= now) continue;
                Object session = doc.get("session_id");
                if (session == null && doc.get("namespace") instanceof Map<?, ?> ns) session = ns.get("session_id");
                if (expired.contains(session)) reasons.merge("cascade", 1L, Long::sum);
                else if (sessionless && old(stamp, ttl)) reasons.merge("ttl", 1L, Long::sum);
                else if (orphans && old(stamp, grace)) {
                    if (session instanceof String key && !key.isBlank()) {
                        if (!index("working").equals(hit.getIndex()) || !id.equals(doc.get("memory_container_id"))) {
                            throw new IllegalArgumentException("Retention document outside container");
                        }
                        candidates.computeIfAbsent(key, k -> new ArrayList<>()).add(new DeleteRequest(hit.getIndex(), hit.getId())
                            .setIfSeqNo(hit.getSeqNo()).setIfPrimaryTerm(hit.getPrimaryTerm()));
                        continue;
                    }
                    reasons.merge("orphan", 1L, Long::sum);
                } else continue;
                select(batch, hit, "working");
            }
            if (candidates.isEmpty()) {
                apply(batch, next);
                return;
            }
            var source = new SearchSourceBuilder().size(PAGE).fetchSource(false)
                .query(QueryBuilders.idsQuery().addIds(candidates.keySet().toArray(String[]::new)));
            ml.searchDocs(new SearchRequest(index("sessions")).source(source).allowPartialSearchResults(false), ActionListener.wrap(r -> {
                for (var hit : r.getHits()) candidates.remove(hit.getId());
                for (var missing : candidates.values()) {
                    reasons.merge("orphan", (long) missing.size(), Long::sum);
                    if (run != null) missing.forEach(batch::add);
                }
                apply(batch, next);
            }, next::onFailure));
        }, ActionListener.wrap(v -> listener.onResponse(result()), listener::onFailure));
    }
}
