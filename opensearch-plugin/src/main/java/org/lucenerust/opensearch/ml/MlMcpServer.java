/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.opensearch.plugins.ActionPlugin.ActionHandler;
import org.opensearch.rest.RestHandler;
import org.opensearch.rest.RestHandler.Route;
import org.lucenerust.opensearch.ml.MlRestHandlers.Handler;
import static org.lucenerust.opensearch.ml.MlRestHandlers.BASE;
import static org.opensearch.rest.RestRequest.Method.GET;
import static org.opensearch.rest.RestRequest.Method.POST;
import org.opensearch.OpenSearchException;
import org.opensearch.action.bulk.BulkRequest;
import org.opensearch.action.bulk.BulkResponse;
import org.opensearch.action.delete.DeleteRequest;
import org.opensearch.action.index.IndexRequest;
import org.opensearch.action.support.ActionFilters;
import org.opensearch.action.support.WriteRequest;
import org.opensearch.action.update.UpdateRequest;
import org.opensearch.common.inject.Inject;
import org.opensearch.core.action.ActionListener;
import org.opensearch.search.builder.SearchSourceBuilder;
import org.opensearch.transport.TransportService;
import org.lucenerust.opensearch.ml.MlActions.Request;
import org.lucenerust.opensearch.ml.MlActions.Response;

/** Stateless MCP over HTTP. The registry is shared with stock nodes and read as of each request. */
public final class MlMcpServer {
    static final MlActions.Type SERVER = new MlActions.Type(MlActions.ML + "mcp/server");
    static final MlActions.Type REGISTER = new MlActions.Type(MlActions.ML + "mcp_tools/register");
    static final MlActions.Type UPDATE = new MlActions.Type(MlActions.ML + "mcp_tools/update");
    static final MlActions.Type REMOVE = new MlActions.Type(MlActions.ML + "mcp_tools/remove");
    static final MlActions.Type LIST = new MlActions.Type(MlActions.ML + "mcp_tools/list");
    private static final String INDEX = MlIndices.MCP;
    private MlMcpServer() {}

    public static List<ActionHandler<?, ?>> handlers() {
        return List.of(
            new ActionHandler<>(MlMcpServer.SERVER, MlMcpServer.Server.class),
            new ActionHandler<>(MlMcpServer.REGISTER, MlMcpServer.Register.class),
            new ActionHandler<>(MlMcpServer.UPDATE, MlMcpServer.Update.class),
            new ActionHandler<>(MlMcpServer.REMOVE, MlMcpServer.Remove.class),
            new ActionHandler<>(MlMcpServer.LIST, MlMcpServer.ListTools.class)
        );
    }

    public static List<RestHandler> routes() {
        return List.of(
            new Handler("ml_mcp_get_action", MlMcpServer.SERVER, Set.of(), Map.of("get", "true"), List.of(new Route(GET, BASE + "/mcp"))),
            new Handler("ml_mcp_server_action", MlMcpServer.SERVER, Set.of(), List.of(new Route(POST, BASE + "/mcp"))),
            new Handler("ml_mcp_register_action", MlMcpServer.REGISTER, Set.of(), List.of(new Route(POST, BASE + "/mcp/tools/_register"))),
            new Handler("ml_mcp_update_action", MlMcpServer.UPDATE, Set.of(), List.of(new Route(POST, BASE + "/mcp/tools/_update"))),
            new Handler("ml_mcp_remove_action", MlMcpServer.REMOVE, Set.of(), List.of(new Route(POST, BASE + "/mcp/tools/_remove"))),
            new Handler("ml_mcp_list_action", MlMcpServer.LIST, Set.of(), List.of(new Route(GET, BASE + "/mcp/tools/_list")))
        );
    }

    abstract static class Action extends MlActions.Base {
        private final MlActions.Type action;

        Action(MlActions.Type action, TransportService t, ActionFilters f) {
            super(action, t, f);
            this.action = action;
        }

        @Override
        void run(MlCommons ml, Request request, ActionListener<Response> listener) {
            if (!ml.setting(MlSettings.ML_COMMONS_MCP_SERVER_ENABLED)) {
                throw new OpenSearchException(MlSettings.ML_COMMONS_MCP_SERVER_DISABLED_MESSAGE);
            }
            if (action == SERVER) {
                if ("true".equals(request.param("get"))) listener.onResponse(new Response(new byte[0]));
                else rpc(ml, request, listener);
            } else if (action == LIST) {
                list(ml, ActionListener.wrap(tools -> listener.onResponse(Response.of(Map.of("tools", tools))), listener::onFailure));
            } else {
                mutate(ml, action, request, listener);
            }
        }
    }

    public static final class Server extends Action {
        @Inject public Server(TransportService t, ActionFilters f) { super(SERVER, t, f); }
    }

    public static final class Register extends Action {
        @Inject public Register(TransportService t, ActionFilters f) { super(REGISTER, t, f); }
    }

    public static final class Update extends Action {
        @Inject public Update(TransportService t, ActionFilters f) { super(UPDATE, t, f); }
    }

    public static final class Remove extends Action {
        @Inject public Remove(TransportService t, ActionFilters f) { super(REMOVE, t, f); }
    }

    public static final class ListTools extends Action {
        @Inject public ListTools(TransportService t, ActionFilters f) { super(LIST, t, f); }
    }

    private static void list(MlCommons ml, ActionListener<List<Map<String, Object>>> listener) {
        ml.search(INDEX, new SearchSourceBuilder().size(1000), ActionListener.wrap(response -> {
            List<Map<String, Object>> tools = new ArrayList<>();
            for (var hit : response.getHits()) {
                var tool = new LinkedHashMap<>(hit.getSourceAsMap());
                tool.values().removeIf(java.util.Objects::isNull);
                tools.add(tool);
            }
            listener.onResponse(tools);
        }, listener::onFailure));
    }

    private static void mutate(MlCommons ml, MlActions.Type action, Request request, ActionListener<Response> listener) {
        BulkRequest writes = new BulkRequest().setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
        String result;
        if (action == REMOVE) {
            Object body = MlAgentRunner.json(new String(request.body, StandardCharsets.UTF_8));
            if (!(body instanceof List<?> names)) throw new IllegalArgumentException("Expected a list of tool names");
            for (Object element : names) {
                if (!(element instanceof String name)) throw new IllegalArgumentException("Expected a tool name");
                Arrays.stream(name.split(",")).map(String::trim).filter(s -> !s.isEmpty()).distinct()
                    .forEach(id -> writes.add(new DeleteRequest(INDEX, id)));
            }
            result = "removed";
        } else {
            var names = new java.util.HashSet<String>();
            if (!(request.json().get("tools") instanceof List<?> tools)) throw new IllegalArgumentException("Missing tools");
            for (Object item : tools) {
                if (!(item instanceof Map<?, ?> tool) || !(tool.get("name") instanceof String name) || name.isBlank()) {
                    throw new IllegalArgumentException("Expected a tool name");
                }
                if (!names.add(name)) throw new IllegalArgumentException("duplicate tool name: " + name + " found in the request");
                if (action == REGISTER) {
                    if (MlAgents.tools().stream().noneMatch(t -> t.get("type").equals(tool.get("type")))) {
                        throw new IllegalArgumentException("Unrecognized tool in request");
                    }
                }
                Map<String, Object> doc = new LinkedHashMap<>();
                for (String field : List.of("name", "type", "description", "parameters", "attributes")) {
                    if (tool.get(field) != null) doc.put(field, tool.get(field));
                }
                if (action == REGISTER) {
                    doc.put("create_time", MlCommons.now());
                    writes.add(new IndexRequest(INDEX).id(name).create(true).source(doc));
                } else {
                    doc.remove("name");
                    doc.remove("type");
                    doc.put("last_update_time", MlCommons.now());
                    writes.add(new UpdateRequest(INDEX, name).doc(doc));
                }
            }
            result = action == REGISTER ? "created" : "updated";
        }
        if (writes.numberOfActions() == 0) throw new IllegalArgumentException("Empty tool list");
        if (action != REGISTER && !ml.clusterState().metadata().hasIndex(INDEX)) {
            throw new OpenSearchException("MCP tools index doesn't exist");
        }
        ml.indices().ensure(INDEX, ActionListener.wrap(v -> {
            // Check the entire request before submitting any writes. A bulk request by itself
            // can successfully mutate other entries alongside a duplicate or missing tool.
            var ids = writes.requests().stream().map(r -> r.id()).toArray(String[]::new);
            var query = org.opensearch.index.query.QueryBuilders.idsQuery().addIds(ids);
            var source = new SearchSourceBuilder().query(query).size(1000).fetchSource(false).seqNoAndPrimaryTerm(true);
            ml.search(INDEX, source, ActionListener.wrap(found -> {
                if (found.getFailedShards() > 0) throw new OpenSearchException("Failed to search mcp tools index");
                var hits = new LinkedHashMap<String, org.opensearch.search.SearchHit>();
                for (var hit : found.getHits()) hits.put(hit.getId(), hit);
                if (action == REGISTER) {
                    if (!hits.isEmpty()) {
                        throw new IllegalArgumentException("Unable to register tool: a tool with the same name already exists.");
                    }
                } else if (action == UPDATE) {
                    if (hits.isEmpty()) throw new OpenSearchException("Failed to update tools as none of them is found in index");
                    for (var write : writes.requests()) {
                        var hit = hits.get(write.id());
                        if (hit == null) throw new OpenSearchException("Failed to find one or more requested tools in system index");
                        write.setIfSeqNo(hit.getSeqNo());
                        write.setIfPrimaryTerm(hit.getPrimaryTerm());
                    }
                } else {
                    if (hits.isEmpty()) {
                        throw new OpenSearchException("Unable to remove tools as no tool in the request found in system index");
                    }
                    var missing = new ArrayList<>(Arrays.asList(ids));
                    hits.keySet().forEach(missing::remove);
                    if (!missing.isEmpty()) {
                        throw new OpenSearchException("Unable to remove tools as these tools: " + missing + " are not found in system index");
                    }
                }
                MlIndices.system(ml.client(), l -> ml.client().bulk(writes, l), ActionListener.<BulkResponse>wrap(response -> {
                    if (response.hasFailures()) throw new OpenSearchException(response.buildFailureMessage());
                    listener.onResponse(Response.of(Map.of(ml.localNodeId(), Map.of(result, true))));
                }, listener::onFailure));
            }, listener::onFailure));
        }, listener::onFailure));
    }

    private static void rpc(MlCommons ml, Request request, ActionListener<Response> listener) {
        Map<String, Object> message;
        try {
            message = request.json();
        } catch (RuntimeException e) {
            listener.onResponse(error(null, -32700, "Parse error"));
            return;
        }
        Object id = message.get("id");
        if (!"2.0".equals(message.get("jsonrpc")) || !(message.get("method") instanceof String method)) {
            listener.onResponse(error(null, -32600, "Invalid Request"));
            return;
        }
        if (id == null) {
            listener.onResponse(new Response(new byte[0]));
            return;
        }
        Map<?, ?> params = message.get("params") instanceof Map<?, ?> p ? p : Map.of();
        ActionListener<Object> reply = ActionListener.wrap(result -> listener.onResponse(
            Response.of(Map.of("jsonrpc", "2.0", "id", id, "result", result))),
            e -> {
                org.apache.logging.log4j.LogManager.getLogger(MlMcpServer.class).debug("MCP request failed", e);
                var missing = org.opensearch.ExceptionsHelper.unwrap(e, org.opensearch.index.IndexNotFoundException.class);
                listener.onResponse(error(id, -32603, missing == null ? "Internal server error" : missing.getMessage()));
            });
        switch (method) {
            case "initialize" -> {
                String version = String.valueOf(params.get("protocolVersion"));
                if (!List.of("2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25").contains(version)) version = "2025-11-25";
                reply.onResponse(Map.of("protocolVersion", version,
                    "serverInfo", Map.of("name", "OpenSearch-MCP-Stateless-Server", "version", "0.1.0"),
                    "instructions", "OpenSearch MCP Stateless Server - provides access to ML tools without sessions",
                    "capabilities", Map.of("tools", Map.of("listChanged", true), "logging", Map.of(),
                        "prompts", Map.of("listChanged", false), "resources", Map.of("subscribe", false, "listChanged", false))));
            }
            case "ping" -> reply.onResponse(Map.of());
            case "prompts/list" -> reply.onResponse(Map.of("prompts", List.of()));
            case "resources/list" -> reply.onResponse(Map.of("resources", List.of()));
            case "tools/list" -> list(ml, ActionListener.wrap(tools -> reply.onResponse(
                Map.of("tools", tools.stream().map(MlMcpServer::spec).toList())), reply::onFailure));
            case "tools/call" -> {
                if (!(params.get("name") instanceof String name) || name.isBlank()) {
                    listener.onResponse(error(id, -32602, "Missing tool name"));
                    return;
                }
                ml.getDoc(INDEX, name, ActionListener.wrap(r -> {
                    if (!r.isExists()) {
                        listener.onResponse(error(id, -32602, "Tool not found"));
                        return;
                    }
                    var tool = r.getSourceAsMap();
                    Object supplied = params.containsKey("arguments") ? params.get("arguments") : Map.of();
                    // Stock publishes the index mapping schema as a client hint. The tool
                    // handles absent indices and OpenSearch checks access to the actual index.
                    if (!(supplied instanceof Map<?, ?>) || (!"IndexMappingTool".equals(tool.get("type"))
                        && !valid(spec(tool).get("inputSchema"), supplied))) {
                        listener.onResponse(error(id, -32602, "Invalid tool arguments"));
                        return;
                    }
                    call(ml, tool, params, reply);
                }, reply::onFailure));
            }
            default -> listener.onResponse(error(id, -32601, "Method not found"));
        }
    }

    static Map<String, Object> spec(Map<String, Object> tool) {
        var defaults = MlAgents.tools().stream().filter(t -> t.get("type").equals(tool.get("type"))).findFirst().orElseThrow();
        Object schema = tool.get("attributes") instanceof Map<?, ?> attrs ? attrs.get("input_schema") : null;
        if (schema == null && defaults.get("attributes") instanceof Map<?, ?> attrs) schema = attrs.get("input_schema");
        if (schema instanceof String json) schema = MlAgentRunner.json(json);
        return Map.of("name", tool.get("name"), "description", tool.getOrDefault("description", defaults.get("description")),
            "inputSchema", schema instanceof Map<?, ?> ? schema : Map.of());
    }

    // Validate the types, required properties and arrays used by the built-in tool schemas.
    static boolean valid(Object schema, Object value) {
        if (!(schema instanceof Map<?, ?> spec)) return Boolean.TRUE.equals(schema);
        if (spec.get("enum") instanceof List<?> allowed && !allowed.contains(value)) return false;
        if (spec.get("type") instanceof String kind) {
            boolean matches = switch (kind) {
                case "object" -> value instanceof Map<?, ?>;
                case "array" -> value instanceof List<?>;
                case "string" -> value instanceof String;
                case "integer" -> value instanceof Number n && n.doubleValue() == n.longValue();
                case "number" -> value instanceof Number;
                case "boolean" -> value instanceof Boolean;
                case "null" -> value == null;
                default -> false;
            };
            if (!matches) return false;
        }
        if (value instanceof Map<?, ?> object) {
            if (spec.get("required") instanceof List<?> required && !object.keySet().containsAll(required)) return false;
            Map<?, ?> properties = spec.get("properties") instanceof Map<?, ?> p ? p : Map.of();
            for (var entry : object.entrySet()) {
                Object child = properties.containsKey(entry.getKey()) ? properties.get(entry.getKey()) : spec.get("additionalProperties");
                if (child != null && !valid(child, entry.getValue())) return false;
            }
        }
        if (value instanceof List<?> items && spec.containsKey("items")) {
            for (var item : items) if (!valid(spec.get("items"), item)) return false;
        }
        return true;
    }

    private static void call(MlCommons ml, Map<String, Object> tool, Map<?, ?> params, ActionListener<Object> reply) {
        var arguments = new LinkedHashMap<String, String>();
        if (params.get("arguments") instanceof Map<?, ?> supplied) {
            supplied.forEach((k, v) -> arguments.put(k.toString(), MlAgentRunner.text(v)));
        }
        if (tool.get("parameters") instanceof Map<?, ?> fixed) {
            fixed.forEach((k, v) -> arguments.put(k.toString(), MlAgentRunner.text(v)));
        }
        String type = (String) tool.get("type");
        ActionListener<MlAgentRunner.Answer> result = ActionListener.wrap(answer -> {
            String text = answer.text() != null ? answer.text() : MlCommons.json(answer.tensors());
            reply.onResponse(Map.of("content", List.of(Map.of("type", "text", "text", text)), "isError", false, "_meta", Map.of()));
        }, reply::onFailure);
        if ("ConnectorTool".equals(type) || "AgentTool".equals(type)) {
            String key = "ConnectorTool".equals(type) ? "connector_id" : "agent_id";
            if (!arguments.containsKey(key)) throw new IllegalArgumentException("Missing " + key);
            var read = "ConnectorTool".equals(type) ? MlActions.GET_CONNECTOR : MlActions.GET_AGENT;
            MlActions.call(ml.client(), read, Map.of(key, arguments.get(key)), null, ActionListener.wrap(
                ignored -> ml.agents().runner.tool(type, arguments, List.of(), result), result::onFailure));
        } else {
            ml.agents().runner.tool(type, arguments, List.of(), result);
        }
    }

    private static Response error(Object id, int code, String message) {
        Map<String, Object> data = new LinkedHashMap<>();
        data.put("jsonrpc", "2.0");
        data.put("id", id);
        data.put("error", Map.of("code", code, "message", message));
        return Response.of(data);
    }
}
