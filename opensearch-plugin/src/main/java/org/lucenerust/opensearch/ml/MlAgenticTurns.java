/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.time.Instant;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import org.opensearch.core.action.ActionListener;

/** V1 question/answer pairs and their traces. Unified agents use structured messages instead. */
final class MlAgenticTurns implements AutoCloseable {
    private final MlCommons ml;
    private final String container;
    private final MlRemoteMemory remote;
    private final MlChatRunner.Run run;
    private final Map<String, Object> root = new LinkedHashMap<>();

    private MlAgenticTurns(MlCommons ml, MlChatRunner.Run run, String container, MlRemoteMemory remote) {
        this.ml = ml;
        this.run = run;
        this.container = container;
        this.remote = remote;
    }

    static void open(MlCommons ml, MlChatRunner.Run run, Map<?, ?> memory, ActionListener<MlAgenticTurns> listener) {
        String container = run.params.get("memory_container_id");
        if (container == null || container.isBlank()) container = (String) memory.get("memory_container_id");
        if (container == null || container.isBlank()) throw new IllegalArgumentException("memory_container_id is required");
        String id = container;
        var config = MlRemoteMemory.configuration(run.params.remove("memory_configuration"));
        if ("remote_agentic_memory".equals(memory.get("type")) || MlRemoteMemory.endpoint(config) != null) {
            MlRemoteMemory.open(ml, id, config, ActionListener.wrap(client ->
                listener.onResponse(new MlAgenticTurns(ml, run, id, client)), listener::onFailure));
        } else {
            listener.onResponse(new MlAgenticTurns(ml, run, id, null));
        }
    }

    private void call(MlActions.Type type, String action, String id, Map<String, Object> body,
                      ActionListener<Map<String, Object>> listener) {
        if (remote != null) {
            remote.turn(action, id, body, listener);
            return;
        }
        var params = new LinkedHashMap<String, String>();
        params.put("memory_container_id", container);
        if (type == MlActions.SEARCH_AM_MEMORIES || id != null) params.put("memory_type", "working");
        if (id != null) params.put("memory_id", id);
        MlActions.call(ml.client(), type, params, body, listener);
    }

    void history(String session, int limit, ActionListener<List<Map<String, Object>>> listener) {
        if (session == null || session.isEmpty()) {
            call(MlSessionActions.CREATE, "create_session", null, Map.of("summary", run.question), ActionListener.wrap(result -> {
                run.memoryId = (String) result.get("session_id");
                listener.onResponse(List.of());
            }, listener::onFailure));
            return;
        }
        run.memoryId = session;
        var query = Map.of("bool", Map.of("must", List.of(Map.of("term", Map.of("namespace.session_id", session))),
            "must_not", List.of(Map.of("term", Map.of("metadata.type", "trace")))));
        call(MlActions.SEARCH_AM_MEMORIES, "search_memories", null,
            Map.of("query", query, "size", limit, "sort", List.of(Map.of("created_time", "asc"))), ActionListener.wrap(result -> {
                var turns = new ArrayList<Map<String, Object>>();
                var hits = (Map<?, ?>) result.get("hits");
                for (var item : (List<?>) hits.get("hits")) {
                    var source = (Map<?, ?>) ((Map<?, ?>) item).get("_source");
                    if (source.get("structured_data_blob") instanceof Map<?, ?> pair
                        && pair.get("input") instanceof String input && pair.get("response") instanceof String response
                        && !response.isEmpty()) {
                        turns.add(Map.of("input", input, "response", response));
                    }
                }
                listener.onResponse(turns);
            }, listener::onFailure));
    }

    void add(Map<String, Object> message, ActionListener<String> listener) {
        boolean trace = message.containsKey("trace_number");
        Map<String, Object> data = trace ? new LinkedHashMap<>() : root;
        String now = Instant.now().toString();
        data.put("create_time", now);
        data.put("updated_time", now);
        data.put("input", message.get("input"));
        data.put("response", message.getOrDefault("response", ""));
        var metadata = new LinkedHashMap<String, String>();
        metadata.put("type", trace ? "trace" : "message");
        var body = new LinkedHashMap<String, Object>();
        if (trace) {
            body.put("message_id", message.get("trace_number"));
            for (String key : List.of("trace_number", "parent_message_id", "origin")) {
                data.put(key, message.get(key));
                metadata.put(key, message.get(key).toString());
            }
        } else {
            data.put("final_answer", true);
        }
        body.put("memory_container_id", container);
        body.put("metadata", metadata);
        body.put("structured_data_blob", data);
        body.put("namespace", Map.of("session_id", run.memoryId));
        body.put("infer", false);
        call(MlActions.ADD_AM_MEMORY, "add_memory", null, body, ActionListener.wrap(result -> {
            if (!(result.get("working_memory_id") instanceof String id) || id.isBlank()) {
                throw new IllegalArgumentException("Missing working_memory_id");
            }
            listener.onResponse(id);
        }, listener::onFailure));
    }

    void finish(String response, ActionListener<Map<String, Object>> listener) {
        call(MlActions.GET_AM_MEMORY, "get_memory", run.parent, null, ActionListener.wrap(doc -> {
            if (!(doc.get("namespace") instanceof Map<?, ?> ns) || !run.memoryId.equals(ns.get("session_id"))
                || !container.equals(doc.get("memory_container_id"))) {
                throw new IllegalArgumentException("Working memory does not belong to this session");
            }
            if (doc.get("structured_data_blob") instanceof Map<?, ?> blob) {
                blob.forEach((key, value) -> root.put(key.toString(), value));
            }
            root.put("response", response);
            root.put("additional_info", Map.of());
            root.put("updated_time", Instant.now().toString());
            call(MlActions.UPDATE_AM_MEMORY, "update_memory", run.parent, Map.of("structured_data_blob", root), listener);
        }, listener::onFailure));
    }

    @Override
    public void close() {
        if (remote != null) remote.close();
    }
}
