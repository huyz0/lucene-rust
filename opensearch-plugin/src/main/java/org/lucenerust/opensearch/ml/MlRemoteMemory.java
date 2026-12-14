/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.net.URI;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import org.opensearch.core.action.ActionListener;

/** A request-scoped memory connector. Neither its credentials nor its endpoint belong to the agent model. */
final class MlRemoteMemory implements AutoCloseable {
    private final MlCommons ml;
    private final String container;
    private final String user;
    private final long handle;

    private MlRemoteMemory(MlCommons ml, String container, String user, long handle) {
        this.ml = ml;
        this.container = container;
        this.user = user;
        this.handle = handle;
    }

    static Map<?, ?> configuration(String configuration) {
        return configuration != null && MlAgentRunner.json(configuration) instanceof Map<?, ?> m ? m : Map.of();
    }

    static String endpoint(Map<?, ?> config) {
        if (config.get("endpoint") instanceof String value && !value.isEmpty()) return value;
        return config.get("memory_endpoint") instanceof String value && !value.isEmpty() ? value : null;
    }

    static void open(MlCommons ml, String container, Map<?, ?> config, ActionListener<MlRemoteMemory> listener) {
        if (!ml.remote().enabled()) throw new IllegalArgumentException(RemoteModels.DISABLED);
        if (container == null || container.isBlank()) {
            throw new IllegalArgumentException("Memory container ID is required for RemoteAgenticConversationMemory. "
                + "Please provide 'memory_container_id' in the agent configuration.");
        }
        if (!container.matches("[a-zA-Z0-9_-]+")) throw new IllegalArgumentException("Invalid memory container ID");
        String endpoint = endpoint(config);
        if (endpoint == null) {
            throw new IllegalArgumentException("Endpoint is required for RemoteAgenticConversationMemory");
        }
        URI uri = URI.create(endpoint);
        if (uri.getHost() == null || !("http".equals(uri.getScheme()) || "https".equals(uri.getScheme()))
            || uri.getRawUserInfo() != null || uri.getRawFragment() != null || uri.getRawQuery() != null
            || endpoint.contains("${") || !uri.normalize().equals(uri)) {
            throw new IllegalArgumentException("Invalid remote memory endpoint");
        }
        String root = endpoint.replaceFirst("/+$", "") + "/_plugins/_ml/memory_containers/" + container + "/memories";
        String user = config.get("user_id") instanceof String name ? name : null;
        Map<?, ?> credential = config.get("credential") instanceof Map<?, ?> c ? c : Map.of();
        Map<String, Object> params = new LinkedHashMap<>();
        Object role = config.get("roleArn") instanceof String s && !s.isEmpty() ? s : config.get("role_arn");
        if (role instanceof String arn && !arn.isEmpty()) credential = Map.of("roleArn", arn);
        boolean signed = config.get("region") instanceof String region && !region.isEmpty() && !credential.isEmpty();
        if (signed) {
            params.put("region", config.get("region"));
            params.put("service_name", uri.getHost().matches(".*[.]es(-staging|-integ)?[.]amazonaws[.]com") ? "es" : "aoss");
        }
        var actions = List.of(action("create_session", "POST", root + "/sessions"),
            action("search_memories", "GET", root + "/working/_search"), action("add_memory", "POST", root),
            action("get_memory", "GET", root + "/working/${parameters.memory_id}"),
            action("update_memory", "PUT", root + "/working/${parameters.memory_id}"));
        var doc = ml.remote().connectorDoc(Map.of("name", "Remote agentic memory", "version", "1", "parameters", params,
            "protocol", signed ? "aws_sigv4" : "http", "actions", actions, "credential", credential), false);
        ml.remote().encrypt(doc, ActionListener.wrap(encrypted -> ml.remote().open(Map.of("connector", encrypted),
            ActionListener.wrap(h -> listener.onResponse(new MlRemoteMemory(ml, container, user, h)), listener::onFailure)), listener::onFailure));
    }

    private static Map<String, Object> action(String name, String method, String url) {
        return Map.of("action_type", "EXECUTE", "name", name, "method", method, "url", url,
            "headers", Map.of("Content-Type", "application/json"), "request_body", "${parameters.body}");
    }

    private List<?> search(String id, int size, String order) throws Exception {
        var terms = List.of(Map.of("term", Map.of("namespace.session_id", id)), Map.of("term", Map.of("metadata.type", "structured_message")));
        var result = ml.remote().memoryRequest(handle, "search_memories", Map.of("query", Map.of("bool", Map.of("must", terms)),
            "size", size, "sort", List.of(Map.of("message_id", order))));
        if (!(result.get("hits") instanceof Map<?, ?> hits) || !(hits.get("hits") instanceof List<?> list)) {
            throw new IllegalArgumentException("Missing search hits from remote memory");
        }
        return list;
    }

    private static Map<?, ?> source(Object hit) {
        if (hit instanceof Map<?, ?> h && h.get("_source") instanceof Map<?, ?> source) return source;
        throw new IllegalArgumentException("Missing remote memory source");
    }

    @SuppressWarnings("unchecked")
    void history(String given, String summary, ActionListener<MlMemoryContainers.History> listener) {
        ml.remoteWork(() -> {
            try {
                Object key = given == null || given.isEmpty()
                    ? ml.remote().memoryRequest(handle, "create_session", summary == null ? Map.of() : Map.of("summary", summary)).get("session_id") : given;
                if (!(key instanceof String id) || id.isBlank()) throw new IllegalArgumentException("Missing session_id from remote memory");
                List<Map<String, Object>> messages = new ArrayList<>();
                for (Object hit : search(id, 10000, "asc")) {
                    if (source(hit).get("structured_data_blob") instanceof Map<?, ?> blob && blob.get("message") instanceof Map<?, ?> message) {
                        messages.add((Map<String, Object>) message);
                    }
                }
                List<?> last = search(id, 1, "desc");
                int next = last.isEmpty() ? 0 : Math.incrementExact(((Number) source(last.getFirst()).get("message_id")).intValue());
                listener.onResponse(new MlMemoryContainers.History(container, null, null, id, next, messages));
            } catch (Exception e) {
                listener.onFailure(e);
            }
        });
    }

    void append(MlMemoryContainers.History history, int offset, Map<String, Object> message, ActionListener<Void> listener) {
        Map<String, String> namespace = new LinkedHashMap<>();
        namespace.put("session_id", history.session());
        if (user != null && !user.isEmpty()) namespace.put("user_id", user);
        Map<String, Object> body = Map.of("memory_container_id", container, "message_id", Math.addExact(history.next(), offset),
            "structured_data_blob", Map.of("message", message), "namespace", namespace, "infer", false,
            "metadata", Map.of("type", "structured_message", "role", message.get("role")));
        ml.remoteWork(() -> {
            try {
                ml.remote().memoryRequest(handle, "add_memory", body);
                listener.onResponse(null);
            } catch (Exception e) {
                listener.onFailure(e);
            }
        });
    }

    void turn(String action, String id, Map<String, Object> body, ActionListener<Map<String, Object>> listener) {
        if (id != null && !id.matches("[a-zA-Z0-9_-]+")) throw new IllegalArgumentException("Invalid working memory ID");
        if (user != null && !user.isEmpty() && body != null && body.get("namespace") instanceof Map<?, ?> ns) {
            body.put("namespace", Map.of("session_id", ns.get("session_id"), "user_id", user));
        }
        ml.remoteWork(() -> {
            try {
                listener.onResponse(ml.remote().memoryRequest(handle, action, body, id));
            } catch (Exception error) {
                listener.onFailure(error);
            }
        });
    }

    @Override
    public void close() {
        ml.closeConnector(handle);
    }
}
