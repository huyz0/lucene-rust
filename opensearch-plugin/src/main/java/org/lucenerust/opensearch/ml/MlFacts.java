/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

import org.apache.logging.log4j.LogManager;
import org.opensearch.action.delete.DeleteRequest;
import org.opensearch.action.delete.DeleteResponse;
import org.opensearch.action.index.IndexRequest;
import org.opensearch.action.index.IndexResponse;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.action.support.WriteRequest;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.xcontent.NamedXContentRegistry;

/** Extract one strategy's facts after a successful working-memory write. The model may only
 * modify records returned by the scoped similarity search, at their observed revisions. */
final class MlFacts {
    private final MlCommons ml;
    private final NamedXContentRegistry registry;
    private final Map<String, Object> config;
    private final Map<String, Object> scope = new LinkedHashMap<>();
    private final Map<?, ?> strategy;
    private final String path;
    private final String model;
    private final int limit;
    private final String index;
    private record Match(String text, long seq, long term, Map<String, Object> source) {}
    private final Map<String, Match> matches = new LinkedHashMap<>();
    private final List<Map<String, Object>> prior = new ArrayList<>();

    static void extract(MlCommons ml, NamedXContentRegistry registry, Map<String, Object> config, Map<String, Object> doc, Object options) {
        if (!(config.get("strategies") instanceof List<?> strategies) || !(doc.get("namespace") instanceof Map<?, ?> ns)) return;
        for (Object item : strategies) {
            if (!(item instanceof Map<?, ?> s) || Boolean.FALSE.equals(s.get("enabled")) || !(s.get("namespace") instanceof List<?> keys)
                || keys.isEmpty() || !ns.keySet().containsAll(keys)) continue;
            Map<String, Object> namespace = new LinkedHashMap<>();
            for (Object key : keys) namespace.put(key.toString(), ns.get(key));
            MlFacts facts = new MlFacts(ml, registry, config, s, namespace, doc, options);
            try {
                if (doc.get("messages") instanceof List<?> messages) facts.extract(messages);
            } catch (Exception e) {
                facts.failed(e);
            }
        }
    }

    private MlFacts(MlCommons ml, NamedXContentRegistry registry, Map<String, Object> config, Map<?, ?> strategy,
                    Map<String, Object> namespace, Map<String, Object> doc, Object options) {
        this.ml = ml;
        this.registry = registry;
        this.config = config;
        this.strategy = strategy;
        for (String key : List.of("memory_container_id", "owner_id", "tags")) if (doc.containsKey(key)) scope.put(key, doc.get(key));
        scope.put("namespace", namespace);
        scope.put("namespace_size", namespace.size());
        index = MlMemoryContainers.index(config, "long-term");
        limit = config.get("max_infer_size") instanceof Number n ? Math.clamp(n.intValue(), 1, 10) : 5;
        Map<?, ?> custom = strategy.get("configuration") instanceof Map<?, ?> c ? c : Map.of();
        model = custom.get("llm_id") instanceof String id ? id : String.valueOf(config.get("llm_id"));
        path = custom.get("llm_result_path") instanceof String override ? override
            : options instanceof Map<?, ?> map && map.get("llm_result_path") instanceof String p ? p
            : config.get("parameters") instanceof Map<?, ?> params && params.get("llm_result_path") instanceof String p ? p
            : "$.output.message.content[0].text";
    }

    private void extract(List<?> messages) {
        String type = String.valueOf(strategy.get("type"));
        String prompt = switch (type) {
            case "USER_PREFERENCE" -> MlMemoryPrompts.USER_PREFERENCE_FACTS_EXTRACTION_PROMPT;
            case "SUMMARY" -> MlMemoryPrompts.SUMMARY_FACTS_EXTRACTION_PROMPT;
            default -> MlMemoryPrompts.SEMANTIC_FACTS_EXTRACTION_PROMPT;
        };
        if (strategy.get("configuration") instanceof Map<?, ?> cfg && cfg.get("system_prompt") instanceof String custom && !custom.isBlank()) {
            if (!custom.contains("\"facts\"") || !custom.contains("JSON")) {
                throw new IllegalArgumentException("Custom prompt must specify JSON response format with 'facts' array");
            }
            prompt = custom;
        }
        String system = prompt;
        MlFactSchema.lookup(ml, model, ActionListener.wrap(schema -> extract(messages, system, type, schema), this::failed));
    }

    private void extract(List<?> messages, String prompt, String type, MlFactSchema schema) {
        String enforcement = type.equals("USER_PREFERENCE") ? MlMemoryPrompts.USER_PREFERENCE_JSON_ENFORCEMENT_MESSAGE
            : MlMemoryPrompts.JSON_ENFORCEMENT_MESSAGE;
        List<Object> inputs = new ArrayList<>(messages);
        if (schema.parameters().isEmpty()) inputs.add(Map.of("role", "user", "content", List.of(Map.of("text", enforcement, "type", "text"))));
        ask(schema, prompt, "Analyze the following conversation and extract information:", inputs, "facts", found -> {
            List<String> facts = found.stream().filter(String.class::isInstance).map(String.class::cast).toList();
            if (!facts.isEmpty()) search(facts, 0);
        });
    }

    private void ask(MlFactSchema schema, String system, String instruction, Object input, String key, java.util.function.Consumer<List<?>> consumer) {
        String prompt = instruction + "\n```json\n" + MlCommons.json(input) + "\n```";
        var params = new LinkedHashMap<>(schema.parameters());
        params.put("system_prompt", system);
        params.put("user_prompt", prompt);
        String resultPath = schema.resultPath() == null ? path : schema.resultPath();
        MlMemoryInference.infer(ml, model, params, resultPath, ActionListener.wrap(answer -> {
            int start = answer.indexOf('{');
            int end = answer.lastIndexOf('}');
            if (start < 0 || end <= start || !(MlAgentRunner.json(answer.substring(start, end + 1)) instanceof Map<?, ?> result)) {
                throw new IllegalArgumentException("Invalid memory inference response");
            }
            if (result.get(key) instanceof List<?> items) consumer.accept(items);
        }, this::failed));
    }

    private void search(List<String> facts, int pos) {
        if (pos == Math.min(limit, facts.size())) {
            if (prior.isEmpty()) {
                apply(facts.stream().map(text -> Map.of("event", "ADD", "text", text)).toList(), 0);
            } else {
                Map<String, Object> input = new LinkedHashMap<>();
                input.put("old_memory", prior);
                input.put("retrieved_facts", facts);
                ask(MlFactSchema.NONE, MlMemoryPrompts.DEFAULT_UPDATE_MEMORY_PROMPT,
                    "Analyze the following old memories and newly extracted facts, then make memory decisions:", input,
                    "memory_decision", items -> apply(items, 0));
            }
            return;
        }
        String query = "TEXT_EMBEDDING".equals(config.get("embedding_model_type")) ? "neural" : "neural_sparse";
        List<Object> filters = new ArrayList<>();
        ((Map<?, ?>) scope.get("namespace")).forEach((k, v) -> filters.add(Map.of("term", Map.of("namespace." + k, v))));
        for (String key : List.of("memory_container_id", "owner_id", "namespace_size")) {
            if (scope.get(key) != null) filters.add(Map.of("term", Map.of(key, scope.get(key))));
        }
        filters.add(Map.of("term", Map.of("strategy_id", strategy.get("id"))));
        var neural = Map.of(query, Map.of("memory_embedding", Map.of("query_text", facts.get(pos), "model_id", config.get("embedding_model_id"))));
        var body = Map.of("query", Map.of("bool", Map.of("must", neural, "filter", filters)), "size", limit);
        try {
            var source = MlActions.Search.parseSource(registry, MlCommons.json(body).getBytes(StandardCharsets.UTF_8))
                .seqNoAndPrimaryTerm(true);
            ml.searchDocs(new SearchRequest(index).source(source).allowPartialSearchResults(false), ActionListener.wrap(r -> {
                if (r.isTimedOut() || r.getFailedShards() != 0) throw new IllegalStateException("Incomplete memory search");
                for (var hit : r.getHits()) {
                    if (hit.getSourceAsMap().get("memory") instanceof String text) {
                        matches.put(hit.getId(), new Match(text, hit.getSeqNo(), hit.getPrimaryTerm(), hit.getSourceAsMap()));
                        Map<String, Object> old = new LinkedHashMap<>();
                        old.put("id", hit.getId());
                        old.put("text", text);
                        old.put("score", hit.getScore());
                        prior.add(old);
                    }
                }
                search(facts, pos + 1);
            }, this::failed));
        } catch (java.io.IOException e) {
            failed(e);
        }
    }

    private void apply(List<?> decisions, int pos) {
        while (pos < decisions.size()) {
            Object item = decisions.get(pos++);
            if (!(item instanceof Map<?, ?> d) || !(d.get("event") instanceof String name)) continue;
            String event = name.toUpperCase(Locale.ROOT);
            if (!List.of("ADD", "UPDATE", "DELETE").contains(event)) continue;
            String text = d.get("text") instanceof String t ? t : null;
            String id = d.get("memory_id") instanceof String key ? key : (String) d.get("id");
            Match match = matches.get(id);
            if (!event.equals("ADD") && match == null) continue;
            if (text == null && !event.equals("DELETE")) continue;
            int next = pos;
            ActionListener<String> done = ActionListener.wrap(key -> {
                Map<String, Object> fields = new LinkedHashMap<>();
                fields.put("action", event);
                fields.put("memory_id", key);
                if (event.equals("UPDATE")) fields.put("before", Map.of("memory", match.text()));
                if (text != null) fields.put("after", Map.of("memory", text));
                record(fields);
                apply(decisions, next);
            }, this::failed);
            long now = MlCommons.now();
            if (event.equals("ADD")) {
                Map<String, Object> doc = new LinkedHashMap<>(scope);
                doc.put("strategy_type", strategy.get("type"));
                doc.put("strategy_id", strategy.get("id"));
                doc.put("memory", text);
                doc.put("created_time", now);
                doc.put("last_updated_time", now);
                var request = new IndexRequest(index).source(doc).setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
                MlIndices.system(ml.client(), l -> ml.client().index(request, l),
                    ActionListener.<IndexResponse>wrap(r -> done.onResponse(r.getId()), done::onFailure));
            } else if (event.equals("DELETE")) {
                var request = new DeleteRequest(index, id).setIfSeqNo(match.seq()).setIfPrimaryTerm(match.term())
                    .setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
                MlIndices.system(ml.client(), l -> ml.client().delete(request, l),
                    ActionListener.<DeleteResponse>wrap(r -> done.onResponse(id), done::onFailure));
            } else {
                // Stock's decision update preserves the original vector. A direct REST edit re-embeds it.
                var doc = new LinkedHashMap<>(match.source());
                doc.put("memory", text);
                doc.put("last_updated_time", now);
                var request = new IndexRequest(index).id(id).source(doc).setPipeline("_none")
                    .setIfSeqNo(match.seq()).setIfPrimaryTerm(match.term()).setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
                MlIndices.system(ml.client(), l -> ml.client().index(request, l),
                    ActionListener.<IndexResponse>wrap(r -> done.onResponse(id), done::onFailure));
            }
            return;
        }
    }

    private void failed(Exception e) {
        record(Map.of("error", e.getMessage() == null ? e.getClass().getSimpleName() : e.getMessage()));
    }

    private void record(Map<String, Object> fields) {
        if (Boolean.TRUE.equals(config.get("disable_history"))) return;
        Map<String, Object> doc = new LinkedHashMap<>(scope);
        doc.putAll(fields);
        doc.put("created_time", MlCommons.now());
        var request = new IndexRequest(MlMemoryContainers.index(config, "history")).source(doc)
            .setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
        MlIndices.system(ml.client(), l -> ml.client().index(request, l),
            ActionListener.<IndexResponse>wrap(r -> {}, e -> LogManager.getLogger(MlFacts.class).warn("Cannot write memory history", e)));
    }
}
