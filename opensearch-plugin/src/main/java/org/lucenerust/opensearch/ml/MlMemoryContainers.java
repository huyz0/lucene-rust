package org.lucenerust.opensearch.ml;

import org.opensearch.OpenSearchException;
import org.opensearch.OpenSearchParseException;
import org.opensearch.OpenSearchStatusException;
import org.opensearch.ResourceAlreadyExistsException;
import org.opensearch.action.admin.indices.create.CreateIndexRequest;
import org.opensearch.action.admin.indices.create.CreateIndexResponse;
import org.opensearch.action.DocWriteResponse;
import org.opensearch.action.delete.DeleteRequest;
import org.opensearch.action.delete.DeleteResponse;
import org.opensearch.action.get.GetRequest;
import org.opensearch.action.get.GetResponse;
import org.opensearch.action.index.IndexRequest;
import org.opensearch.action.index.IndexResponse;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.action.search.SearchResponse;
import org.opensearch.action.support.WriteRequest;
import org.opensearch.action.update.UpdateRequest;
import org.opensearch.action.update.UpdateResponse;
import org.opensearch.common.settings.Settings;
import org.opensearch.common.xcontent.XContentFactory;
import org.opensearch.common.xcontent.XContentType;
import org.opensearch.common.xcontent.json.JsonXContent;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.common.Strings;
import org.opensearch.core.rest.RestStatus;
import org.opensearch.core.xcontent.DeprecationHandler;
import org.opensearch.core.xcontent.NamedXContentRegistry;
import org.opensearch.core.xcontent.XContentBuilder;
import org.opensearch.core.xcontent.XContentParser;
import org.opensearch.core.xcontent.XContentParserUtils;
import org.opensearch.index.IndexNotFoundException;
import org.opensearch.index.query.QueryBuilders;
import org.opensearch.search.sort.SortOrder;
import org.opensearch.search.builder.SearchSourceBuilder;

import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

/**
 * Agentic memory containers and the sessions, messages, facts and history they hold.
 * Working writes may create a summarized session and trigger asynchronous fact extraction.
 */
final class MlMemoryContainers {
    static final String CONTAINER = ".plugins-ml-am-memory-container";
    private static final List<String> TYPES = List.of("sessions", "working", "long-term", "history");
    private static final String NOT_FOUND = "Memory container not found";
    private static final Set<String> INVALID_PREFIX = Set.of(" ", "\"", "*", "\\", "<", "|", ",", ">", "/", "?");
    private static final String PREFIX_MESSAGE = "must not contain the following characters [ , \", *, \\, <, |, ,, >, /, ?]";

    private final MlCommons ml;

    MlMemoryContainers(MlCommons ml) {
        this.ml = ml;
    }

    void enabled() {
        if (ml.setting(MlSettings.ML_COMMONS_AGENTIC_MEMORY_ENABLED) == false) {
            throw new OpenSearchStatusException(MlSettings.ML_COMMONS_AGENTIC_MEMORY_DISABLED_MESSAGE, RestStatus.FORBIDDEN);
        }
    }

    static String resource(String file) {
        try (InputStream in = MlMemoryContainers.class.getResourceAsStream("mappings/" + file)) {
            if (in == null) {
                throw new IllegalStateException("no mapping resource " + file);
            }
            return new String(in.readAllBytes(), StandardCharsets.UTF_8);
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    /** The name of the index holding {@code type} memories of a container with {@code configuration}. */
    static String index(Map<String, Object> configuration, String type) {
        String prefix = configuration.get("index_prefix") == null ? "default" : String.valueOf(configuration.get("index_prefix"));
        boolean system = Boolean.FALSE.equals(configuration.get("use_system_index")) == false;
        return (system ? ".plugins-ml-am-" : "") + (system ? prefix + "-memory-" : prefix + "-memory-") + type;
    }

    @SuppressWarnings("deprecation")
    void ensure(String index, String mapping, String expand, ActionListener<Void> then) {
        if (ml.clusterState().metadata().hasIndex(index)) {
            then.onResponse(null);
            return;
        }
        CreateIndexRequest request = new CreateIndexRequest(index).mapping(resource(mapping), XContentType.JSON)
            .settings(Settings.builder().put("index.number_of_shards", 1).put("index.auto_expand_replicas", expand).build());
        MlIndices.system(ml.client(), l -> ml.client().admin().indices().create(request, l), ActionListener.<CreateIndexResponse>wrap(r -> then.onResponse(null), e -> {
            if (e instanceof ResourceAlreadyExistsException) {
                then.onResponse(null);
            } else {
                then.onFailure(e);
            }
        }));
    }

    // ---- Containers ---------------------------------------------------------------------------

    /** {@code POST memory_containers/_create}. */
    @SuppressWarnings("unchecked")
    void create(Map<String, Object> body, ActionListener<Map<String, Object>> listener) {
        enabled();
        if (body.get("name") == null) {
            throw new IllegalArgumentException("name is null");
        }
        Map<String, Object> given = body.get("configuration") instanceof Map<?, ?> c ? (Map<String, Object>) c : Map.of();
        String prefix = given.get("index_prefix") == null || String.valueOf(given.get("index_prefix")).isBlank() ? null : String.valueOf(given.get("index_prefix"));
        if (prefix != null) {
            for (String bad : INVALID_PREFIX) {
                if (prefix.contains(bad)) {
                    throw new OpenSearchParseException("missing or invalid index prefix [" + prefix + "] " + PREFIX_MESSAGE);
                }
            }
        }
        strategies(given, null, false);
        Object maxInfer = given.get("max_infer_size");
        if (maxInfer instanceof Number n && n.intValue() > 10) {
            throw new IllegalArgumentException("Maximum infer size cannot exceed 10");
        }
        validateEmbedding(given);
        models(given, ActionListener.wrap(v -> {
            Map<String, Object> configuration = new LinkedHashMap<>();
            MlRetention.configure(ml, given, configuration, true);
            configuration.put("index_prefix", prefix == null ? "default" : prefix);
            for (String f : List.of("llm_id", "embedding_model_id", "embedding_model_type", "embedding_dimension", "strategies", "index_settings", "parameters")) {
                if (given.get(f) != null) {
                    configuration.put(f, given.get(f));
                }
            }
            if (maxInfer instanceof Number n && n.intValue() > 0) {
                configuration.put("max_infer_size", n.intValue());
            }
            configuration.put("disable_history", Boolean.TRUE.equals(given.get("disable_history")));
            configuration.put("disable_session", Boolean.TRUE.equals(given.get("disable_session")));
            configuration.put("use_system_index", Boolean.FALSE.equals(given.get("use_system_index")) == false);
            if (configuration.containsKey("llm_id")) configuration.putIfAbsent("max_infer_size", 5);
            MlFactIndices.strategies(configuration);
            Map<String, Object> doc = new LinkedHashMap<>();
            doc.put("name", String.valueOf(body.get("name")));
            if (body.get("description") != null) {
                doc.put("description", String.valueOf(body.get("description")));
            }
            long t = MlCommons.now();
            doc.put("created_time", t);
            doc.put("last_updated_time", t);
            doc.put("configuration", configuration);
            var owner = MlResourceAccess.caller(ml.client());
            if (owner != null) {
                doc.put("owner", Map.of("name", owner.getName(), "backend_roles", owner.getBackendRoles()));
            }
            if (body.get("backend_roles") instanceof List<?> roles) {
                doc.put("backend_roles", roles);
            }
            boolean system = (boolean) configuration.get("use_system_index");
            ml.indices().ensure(CONTAINER, ActionListener.wrap(a -> ensure(index(configuration, "working"), "am_working.json", system ? "0-all" : "0-all", ActionListener.wrap(b -> {
                ActionListener<Void> store = ActionListener.wrap(c -> {
                    IndexRequest request = new IndexRequest(CONTAINER).source(doc).setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
                    MlIndices.system(ml.client(), l -> ml.client().index(request, l), ActionListener.<IndexResponse>wrap(r -> {
                        Map<String, Object> out = new LinkedHashMap<>();
                        out.put("memory_container_id", r.getId());
                        out.put("status", "created");
                        listener.onResponse(out);
                    }, listener::onFailure));
                }, listener::onFailure);
                ActionListener<Void> facts = ActionListener.wrap(vv -> MlFactIndices.ensure(ml, configuration, store), listener::onFailure);
                if (Boolean.TRUE.equals(configuration.get("disable_session"))) {
                    facts.onResponse(null);
                } else {
                    ensure(index(configuration, "sessions"), "am_sessions.json", "0-all", facts);
                }
            }, listener::onFailure)), listener::onFailure));
        }, listener::onFailure));
    }

    /** The refusal of strategies without both models; {@code current} holds the configuration they join. */
    private static void strategies(Map<String, Object> given, Map<String, Object> current, boolean namespaces) {
        if (given.get("strategies") instanceof List<?> l && l.isEmpty() == false) {
            for (Object o : l) {
                if (o instanceof Map<?, ?> strategy) {
                    Object type = strategy.get("type");
                    if (type != null && Set.of("SEMANTIC", "USER_PREFERENCE", "SUMMARY").contains(String.valueOf(type).toUpperCase(Locale.ROOT)) == false) {
                        throw new IllegalArgumentException("Invalid memory type: " + type + ". Must be SEMANTIC, USER_PREFERENCE, or SUMMARY");
                    }
                }
            }
            if (namespaces) {
                for (Object o : l) {
                    if (!(o instanceof Map<?, ?> strategy) || !(strategy.get("namespace") instanceof List<?> n) || n.isEmpty()) {
                        throw new IllegalArgumentException("Strategy namespace is required. Please provide a non-empty namespace array.");
                    }
                }
            }
            Map<String, Object> merged = new LinkedHashMap<>(current == null ? Map.of() : current);
            merged.putAll(given);
            boolean llm = merged.get("llm_id") != null;
            boolean embedding = merged.get("embedding_model_id") != null && merged.get("embedding_model_type") != null && merged.get("embedding_dimension") != null;
            if (llm == false || embedding == false) {
                String missing = llm == false && embedding == false
                    ? "LLM model and embedding model"
                    : llm == false ? "LLM model" : "embedding model (embedding_model_id, embedding_model_type, dimension)";
                throw new IllegalArgumentException(
                    "Strategies require both an LLM model and embedding model to be configured. Missing: " + missing
                        + ". Strategies use LLM for fact extraction and embedding model for semantic search."
                );
            }
        }
    }

    private static void validateEmbedding(Map<String, Object> given) {
        String embeddingType = given.get("embedding_model_type") == null ? null : String.valueOf(given.get("embedding_model_type"));
        if (embeddingType == null && given.get("embedding_model_id") != null) {
            throw new IllegalArgumentException("Embedding model type is required when embedding model ID is provided");
        }
        if (embeddingType != null && given.get("embedding_model_id") == null) {
            throw new IllegalArgumentException("Embedding model ID is required when embedding model type is provided");
        }
        if (embeddingType != null && !Set.of("TEXT_EMBEDDING", "SPARSE_ENCODING").contains(embeddingType)) {
            throw new IllegalArgumentException("Embedding model type must be either TEXT_EMBEDDING or SPARSE_ENCODING");
        }
        if ("SPARSE_ENCODING".equals(embeddingType) && given.get("embedding_dimension") != null) {
            throw new IllegalArgumentException("Dimension is not allowed for SPARSE_ENCODING");
        }
        if (embeddingType != null && given.get("embedding_dimension") == null && "TEXT_EMBEDDING".equals(embeddingType)) {
            throw new IllegalArgumentException("Dimension is required for TEXT_EMBEDDING");
        }
    }

    private void models(Map<String, Object> given, ActionListener<Void> then) {
        String llm = given.get("llm_id") == null ? null : String.valueOf(given.get("llm_id"));
        String embedding = given.get("embedding_model_id") == null ? null : String.valueOf(given.get("embedding_model_id"));
        ActionListener<Void> embeddings = ActionListener.wrap(v -> {
            if (embedding == null) {
                then.onResponse(null);
                return;
            }
            modelType(embedding, ActionListener.wrap(found -> {
                if (found == null) {
                    throw new IllegalArgumentException("Embedding model with ID " + embedding + " not found");
                }
                if (!found.equals("REMOTE") && !found.equals(given.get("embedding_model_type"))) {
                    throw new IllegalArgumentException("Embedding model must be of type " + given.get("embedding_model_type") + " or REMOTE, found: " + found);
                }
                then.onResponse(null);
            }, then::onFailure));
        }, then::onFailure);
        if (llm == null) {
            embeddings.onResponse(null);
            return;
        }
        modelType(llm, ActionListener.wrap(found -> {
            if (found == null) {
                throw new IllegalArgumentException("LLM model with ID " + llm + " not found");
            }
            if (!found.equals("REMOTE")) throw new IllegalArgumentException("LLM model must be a REMOTE model, found: " + found);
            embeddings.onResponse(null);
        }, then::onFailure));
    }

    private void modelType(String modelId, ActionListener<String> listener) {
        ml.getDoc(MlIndices.MODEL, modelId, ActionListener.wrap(r -> listener.onResponse(r.isExists() ? String.valueOf(r.getSourceAsMap().get("algorithm")) : null), e -> {
            if (e instanceof IndexNotFoundException) {
                listener.onResponse(null);
            } else {
                listener.onFailure(e);
            }
        }));
    }

    /** {@code GET memory_containers/<id>}. */
    void get(String id, ActionListener<Map<String, Object>> listener) {
        enabled();
        String missing = "Failed to find memory container with the provided memory container id: " + id;
        ml.getDoc(CONTAINER, id, ActionListener.wrap(r -> {
            if (r.isExists() == false) {
                throw new OpenSearchStatusException(missing, RestStatus.NOT_FOUND);
            }
            Map<String, Object> doc = r.getSourceAsMap();
            checkContainer(doc);
            doc.remove("tenant_id");
            doc.remove("owner");
            listener.onResponse(doc);
        }, e -> listener.onFailure(e instanceof IndexNotFoundException ? new OpenSearchStatusException(missing, RestStatus.NOT_FOUND) : e)));
    }

    void checkContainer(Map<String, Object> doc) {
        var caller = MlResourceAccess.caller(ml.client());
        if (caller == null || caller.getRoles().contains("all_access")) return;
        Map<?, ?> owner = doc.get("owner") instanceof Map<?, ?> map ? map : Map.of();
        if (caller.getName().equals(owner.get("name"))) return;
        Object allowed = doc.get("backend_roles") instanceof List<?> roles && !roles.isEmpty() ? roles : owner.get("backend_roles");
        if (!(allowed instanceof List<?> shared) || java.util.Collections.disjoint(shared, caller.getBackendRoles())) {
            throw new OpenSearchStatusException("Memory container access denied", RestStatus.FORBIDDEN);
        }
    }

    /** The stored container {@code id}, or the refusal stock gives for a missing one. */
    private void container(String id, ActionListener<Map<String, Object>> listener) {
        ml.getDoc(CONTAINER, id, ActionListener.wrap(r -> {
            if (r.isExists() == false) {
                throw new OpenSearchStatusException(NOT_FOUND, RestStatus.NOT_FOUND);
            }
            Map<String, Object> doc = r.getSourceAsMap();
            checkContainer(doc);
            listener.onResponse(doc);
        }, e -> listener.onFailure(e instanceof IndexNotFoundException ? new OpenSearchStatusException(NOT_FOUND, RestStatus.NOT_FOUND) : e)));
    }

    /** {@code PUT memory_containers/<id>}. */
    @SuppressWarnings("unchecked")
    void update(String id, Map<String, Object> body, ActionListener<UpdateResponse> listener) {
        enabled();
        container(id, ActionListener.wrap(current -> {
            Map<String, Object> fields = new LinkedHashMap<>();
            if (body.get("name") != null) {
                fields.put("name", String.valueOf(body.get("name")));
            }
            if (body.get("description") != null) {
                fields.put("description", String.valueOf(body.get("description")));
            }
            if (body.get("backend_roles") instanceof List<?> roles) {
                fields.put("backend_roles", roles);
            }
            if (body.get("configuration") instanceof Map<?, ?> c) {
                Map<String, Object> given = (Map<String, Object>) c;
                Map<String, Object> existing = current.get("configuration") instanceof Map<?, ?> e ? (Map<String, Object>) e : Map.of();
                Map<String, Object> configuration = new LinkedHashMap<>();
                MlRetention.configure(ml, given, configuration, false);
                MlFactIndices.merge(existing, given, configuration);
                if (given.get("llm_id") != null) configuration.put("llm_id", given.get("llm_id"));
                strategies(configuration, existing, true);
                Map<String, Object> merged = new LinkedHashMap<>(existing);
                merged.putAll(configuration);
                validateEmbedding(merged);
                if (given.get("llm_id") != null) {
                    Object max = given.get("max_infer_size") != null ? given.get("max_infer_size") : 5;
                    configuration.put("max_infer_size", max);
                }
                if (configuration.isEmpty() == false) {
                    fields.put("configuration", configuration);
                }
            }
            fields.put("last_updated_time", MlCommons.now());
            UpdateRequest request = new UpdateRequest(CONTAINER, id).doc(fields).retryOnConflict(5);
            ActionListener<Void> save = ActionListener.wrap(v ->
                MlIndices.system(ml.client(), l -> ml.client().update(request, l), listener), listener::onFailure);
            Map<String, Object> existing = configuration(current);
            if (fields.get("configuration") instanceof Map<?, ?> patch && patch.containsKey("strategies")
                && (!(existing.get("strategies") instanceof List<?> list) || list.isEmpty())) {
                Map<String, Object> merged = new LinkedHashMap<>(existing);
                merged.putAll((Map<String, Object>) patch);
                models(merged, ActionListener.wrap(v -> MlFactIndices.ensure(ml, merged, save), listener::onFailure));
            } else save.onResponse(null);
        }, listener::onFailure));
    }

    /** {@code DELETE memory_containers/<id>}. */
    void delete(String id, ActionListener<DeleteResponse> listener) {
        enabled();
        container(id, ActionListener.wrap(current -> {
            var caller = MlResourceAccess.caller(ml.client());
            if (caller != null && !caller.getRoles().contains("all_access")
                && (!(current.get("owner") instanceof Map<?, ?> owner) || !caller.getName().equals(owner.get("name")))) {
                throw new OpenSearchStatusException("Only container owner can delete container", RestStatus.FORBIDDEN);
            }
            DeleteRequest request = new DeleteRequest(CONTAINER, id).setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
            MlIndices.system(ml.client(), l -> ml.client().delete(request, l), listener);
        }, listener::onFailure));
    }

    /** {@code POST memory_containers/_search}. */
    void search(byte[] body, SearchSourceBuilder source, ActionListener<SearchResponse> listener) {
        enabled();
        if (body.length == 0) {
            throw new OpenSearchParseException("request body or source parameter is required");
        }
        var caller = MlResourceAccess.caller(ml.client());
        if (caller != null && !caller.getRoles().contains("all_access")) {
            var visible = QueryBuilders.boolQuery().should(QueryBuilders.termsQuery("backend_roles.keyword", caller.getBackendRoles()))
                .should(QueryBuilders.nestedQuery("owner", QueryBuilders.termQuery("owner.name.keyword", caller.getName()),
                    org.apache.lucene.search.join.ScoreMode.None));
            var query = QueryBuilders.boolQuery().filter(visible);
            if (source.query() != null) query.must(source.query());
            source.query(query);
        }
        ml.search(CONTAINER, source, listener);
    }

    // ---- Memories -----------------------------------------------------------------------------

    private static String type(String type) {
        if (TYPES.contains(type) == false) {
            throw new IllegalArgumentException("Invalid memory type: " + type + ". Must be one of: " + String.join(", ", TYPES));
        }
        return type;
    }

    @SuppressWarnings("unchecked")
    static Map<String, Object> configuration(Map<String, Object> container) {
        return container.get("configuration") instanceof Map<?, ?> c ? (Map<String, Object>) c : Map.of();
    }

    private static OpenSearchStatusException pinnedWorking() {
        return new OpenSearchStatusException("pinned field is not supported for working memory type."
            + " To preserve a conversation, pin the session instead.", RestStatus.BAD_REQUEST);
    }

    /** The working memory a request body describes, as it is stored. */
    private static Map<String, Object> working(byte[] body, boolean[] infer) throws IOException {
        Map<String, Object> doc = new LinkedHashMap<>();
        Map<String, String> namespace = new LinkedHashMap<>();
        String payload = "conversational";
        boolean inferred = false;
        List<Object> messages = new ArrayList<>();
        try (XContentParser p = JsonXContent.jsonXContent.createParser(NamedXContentRegistry.EMPTY, DeprecationHandler.IGNORE_DEPRECATIONS, body.length == 0 ? "{}".getBytes(StandardCharsets.UTF_8) : body)) {
            XContentParserUtils.ensureExpectedToken(XContentParser.Token.START_OBJECT, p.nextToken(), p);
            while (p.nextToken() != XContentParser.Token.END_OBJECT) {
                String field = p.currentName();
                p.nextToken();
                switch (field) {
                    case "messages" -> {
                        XContentParserUtils.ensureExpectedToken(XContentParser.Token.START_ARRAY, p.currentToken(), p);
                        while (p.nextToken() != XContentParser.Token.END_ARRAY) {
                            messages.add(message(p));
                        }
                    }
                    case "pinned" -> {
                        if (p.currentToken() != XContentParser.Token.VALUE_NULL) throw pinnedWorking();
                    }
                    case "message_id" -> doc.put("message_id", p.intValue());
                    case "structured_data", "structured_data_blob" -> {
                        if (p.currentToken() == XContentParser.Token.START_OBJECT) {
                            doc.put(field, p.map());
                        } else {
                            p.skipChildren();
                            doc.put(field, new LinkedHashMap<>());
                        }
                    }
                    case "binary_data" -> doc.put("binary_data", p.text());
                    case "namespace" -> {
                        namespace.putAll(strings(p));

                    }
                    case "parameters" -> doc.put("parameters", p.map());
                    case "metadata", "tags" -> doc.put(field, strings(p));
                    case "infer" -> inferred = p.booleanValue();
                    case "payload_type" -> {
                        String given = p.text();
                        if (given.equalsIgnoreCase("conversational") == false && given.equalsIgnoreCase("data") == false) {
                            throw new IllegalArgumentException("Invalid working memory type: " + given + ". Must be one of: CONVERSATIONAL, DATA");
                        }
                        payload = given.toLowerCase(Locale.ROOT);
                    }
                    case "checkpoint_id" -> doc.put("checkpoint_id", p.text());
                    default -> p.skipChildren();
                }
            }
        }
        infer[0] = inferred;
        doc.put("payload_type", payload);
        long t = MlCommons.now();
        doc.put("created_time", t);
        doc.put("last_updated_time", t);
        doc.put("infer", inferred);
        if (namespace.isEmpty() == false) {
            doc.put("namespace_size", namespace.size());
            doc.put("namespace", namespace);
            if (namespace.get("session_id") != null) {
                doc.put("session_id", namespace.get("session_id"));
            }
        }
        if (messages.isEmpty() == false) {
            doc.put("messages", messages);
        }
        return doc;
    }

    private static Map<String, Object> message(XContentParser p) throws IOException {
        XContentParserUtils.ensureExpectedToken(XContentParser.Token.START_OBJECT, p.currentToken(), p);
        String role = null;
        List<Object> content = null;
        while (p.nextToken() != XContentParser.Token.END_OBJECT) {
            String field = p.currentName();
            p.nextToken();
            switch (field) {
                case "role" -> role = p.text();
                case "content" -> {
                    XContentParserUtils.ensureExpectedToken(XContentParser.Token.START_ARRAY, p.currentToken(), p);
                    content = new ArrayList<>();
                    while (p.nextToken() != XContentParser.Token.END_ARRAY) {
                        content.add(p.map());
                    }
                }
                default -> p.skipChildren();
            }
        }
        if (role == null || content == null) {
            throw new IllegalArgumentException("Message must have role and content");
        }
        Map<String, Object> out = new LinkedHashMap<>();
        out.put("role", role);
        out.put("content", content);
        return out;
    }

    /** An object whose values are kept as text: numbers as written, objects and arrays as their JSON. */
    private static Map<String, String> strings(XContentParser p) throws IOException {
        Map<String, String> out = new LinkedHashMap<>();
        if (p.currentToken() != XContentParser.Token.START_OBJECT) {
            p.skipChildren();
            return out;
        }
        while (p.nextToken() != XContentParser.Token.END_OBJECT) {
            String key = p.currentName();
            XContentParser.Token token = p.nextToken();
            switch (token) {
                case VALUE_NULL -> {
                }
                case START_OBJECT, START_ARRAY -> {
                    try (XContentBuilder b = XContentFactory.jsonBuilder()) {
                        b.copyCurrentStructure(p);
                        out.put(key, b.toString());
                    }
                }
                default -> out.put(key, p.text());
            }
        }
        return out;
    }

    /** {@code POST memory_containers/<id>/memories}. */
    void add(NamedXContentRegistry registry, String containerId, byte[] body, ActionListener<Map<String, Object>> listener) throws IOException {
        enabled();
        if (body.length == 0) {
            throw new IOException("Add memory request has empty body");
        }
        boolean[] infer = new boolean[1];
        Map<String, Object> doc = working(body, infer);
        container(containerId, ActionListener.wrap(container -> {
            Map<String, Object> configuration = configuration(container);
            if (infer[0] && configuration.get("llm_id") == null) {
                throw new IllegalArgumentException("infer=true requires llm_model_id to be configured in memory storage");
            }
            doc.put("memory_container_id", containerId);
            owner(doc);
            String workingIndex = index(configuration, "working");
            boolean generated = "conversational".equals(doc.get("payload_type")) && configuration.get("llm_id") != null && doc.get("session_id") == null && Boolean.TRUE.equals(configuration.get("disable_session")) == false;
            Object given = doc.get("namespace");
            if (generated) {
                String id = org.opensearch.common.UUIDs.base64UUID();
                Map<String, Object> namespace = new LinkedHashMap<>();
                if (given instanceof Map<?, ?> m) {
                    m.forEach((k, v) -> namespace.put(String.valueOf(k), v));
                }
                namespace.put("session_id", id);
                doc.put("session_id", id);
                doc.put("namespace", namespace);
                doc.put("namespace_size", namespace.size());
            }
            Object session = doc.get("session_id");
            ActionListener<Void> store = ActionListener.wrap(v -> ensure(workingIndex, "am_working.json", "0-all", ActionListener.wrap(w -> {
                // Session creation or inference can outlive an expiry sweep that started after parsing.
                doc.put("last_updated_time", MlCommons.now());
                var options = doc.remove("parameters");
                IndexRequest request = new IndexRequest(workingIndex).source(doc).setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
                MlIndices.system(ml.client(), l -> ml.client().index(request, l), ActionListener.<IndexResponse>wrap(r -> {
                    Map<String, Object> out = new LinkedHashMap<>();
                    if (session != null) {
                        out.put("session_id", session);
                    }
                    out.put("working_memory_id", r.getId());
                    listener.onResponse(out);
                    if (infer[0]) MlFacts.extract(ml, registry, configuration, doc, options);
                }, listener::onFailure));
            }, listener::onFailure)), listener::onFailure);
            if (session == null || Boolean.TRUE.equals(configuration.get("disable_session"))) {
                store.onResponse(null);
            } else if (generated) {
                MlMemoryInference.summary(ml, configuration, doc, ActionListener.wrap(summary ->
                    session(containerId, configuration, String.valueOf(session), given == null ? Map.of() : given, summary, store), listener::onFailure));
            } else {
                session(containerId, configuration, String.valueOf(session), doc.get("namespace"), null, store);
            }
        }, listener::onFailure));
    }

    void createSession(String containerId, Map<String, Object> body, ActionListener<Map<String, Object>> listener) {
        enabled();
        container(containerId, ActionListener.wrap(container -> {
            var config = configuration(container);
            if (Boolean.TRUE.equals(config.get("disable_session"))) {
                throw new IllegalArgumentException("Session is disabled for this container");
            }
            String index = index(config, "sessions");
            String id = body.get("session_id") instanceof String s && !s.isBlank() ? s : null;
            Map<String, Object> doc = new LinkedHashMap<>();
            doc.put("memory_container_id", containerId);
            long now = MlCommons.now();
            doc.put("created_time", now);
            doc.put("last_updated_time", now);
            String user = MlResourceAccess.username(ml.client());
            if (user != null) doc.put("owner_id", user);
            for (String key : List.of("summary", "agents", "metadata", "additional_info", "namespace")) {
                if (body.get(key) != null) doc.put(key, body.get(key));
            }
            ensure(index, "am_sessions.json", "0-all", ActionListener.wrap(v -> {
                IndexRequest request = new IndexRequest(index).source(doc).setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
                if (id != null) request.id(id).opType(org.opensearch.action.DocWriteRequest.OpType.CREATE);
                MlIndices.system(ml.client(), l -> ml.client().index(request, l), ActionListener.<IndexResponse>wrap(
                    r -> listener.onResponse(Map.of("session_id", r.getId(), "status", "created")), e -> {
                        if (id != null && e instanceof org.opensearch.index.engine.VersionConflictEngineException) {
                            getMemory(containerId, "sessions", id, ActionListener.wrap(
                                existing -> listener.onResponse(Map.of("session_id", id, "status", "exists")), listener::onFailure));
                        } else listener.onFailure(e);
                    }));
            }, listener::onFailure));
        }, listener::onFailure));
    }

    /** Makes sure session {@code id} exists and notes it was used. */
    private void session(String containerId, Map<String, Object> configuration, String id, Object namespace, String summary, ActionListener<Void> then) {
        String sessions = index(configuration, "sessions");
        ensure(sessions, "am_sessions.json", "0-all", ActionListener.wrap(v -> {
            Map<String, Object> doc = new LinkedHashMap<>();
            long t = MlCommons.now();
            if (summary != null) {
                doc.put("summary", summary);
            }
            doc.put("created_time", t);
            doc.put("last_updated_time", t);
            doc.put("namespace", namespace);
            doc.put("memory_container_id", containerId);
            owner(doc);
            IndexRequest create = new IndexRequest(sessions).id(id).source(doc).opType(org.opensearch.action.DocWriteRequest.OpType.CREATE);
            MlIndices.system(ml.client(), l -> ml.client().index(create, l), ActionListener.<IndexResponse>wrap(r -> {
                if (summary != null) {
                    then.onResponse(null);
                } else {
                    touch(sessions, id, then);
                }
            }, e -> {
                if (e instanceof org.opensearch.index.engine.VersionConflictEngineException) {
                    ml.getDoc(sessions, id, ActionListener.wrap(found -> {
                        if (!found.isExists()) throw new OpenSearchStatusException("Memory not found", RestStatus.NOT_FOUND);
                        checkMemory(containerId, found.getSourceAsMap());
                        touch(sessions, id, then);
                    }, then::onFailure));
                } else {
                    then.onFailure(e);
                }
            }));
        }, then::onFailure));
    }

    private void touch(String sessions, String id, ActionListener<Void> then) {
        UpdateRequest update = new UpdateRequest(sessions, id).doc(Map.of("last_updated_time", MlCommons.now())).retryOnConflict(5);
        MlIndices.system(ml.client(), l -> ml.client().update(update, l), ActionListener.<UpdateResponse>wrap(r -> then.onResponse(null), then::onFailure));
    }

    /** The index holding {@code type} memories of {@code container}, or the refusal for one not there. */
    private String existing(Map<String, Object> container, String type) {
        String index = index(configuration(container), type);
        if (ml.clusterState().metadata().hasIndex(index) == false) {
            throw new OpenSearchStatusException("Memory index not found", RestStatus.NOT_FOUND);
        }
        return index;
    }

    /** {@code GET memory_containers/<id>/memories/<type>/<memory_id>}. */
    void getMemory(String containerId, String type, String id, ActionListener<Map<String, Object>> listener) {
        enabled();
        type(type);
        container(containerId, ActionListener.wrap(container -> {
            String index = existing(container, type);
            ml.getDoc(index, id, ActionListener.wrap(r -> {
                if (r.isExists() == false) {
                    throw new OpenSearchStatusException("Memory not found", RestStatus.NOT_FOUND);
                }
                checkMemory(containerId, r.getSourceAsMap());
                listener.onResponse(shape(type, r.getSourceAsMap()));
            }, listener::onFailure));
        }, listener::onFailure));
    }

    /** A stored memory as the API reads it back. */
    @SuppressWarnings("unchecked")
    private static Map<String, Object> shape(String type, Map<String, Object> stored) {
        Map<String, Object> out = new LinkedHashMap<>();
        List<String> fields = switch (type) {
            case "working" -> List.of("memory_container_id", "payload_type", "messages", "binary_data", "structured_data", "structured_data_blob", "namespace", "namespace_size", "infer", "metadata", "tags", "message_id", "checkpoint_id", "created_time", "last_updated_time");
            case "sessions" -> List.of("memory_container_id", "summary", "created_time", "last_updated_time", "metadata", "agents", "additional_info", "namespace", "pinned");
            case "long-term" -> List.of("memory", "strategy_type", "tags", "namespace", "namespace_size", "created_time",
                "last_updated_time", "memory_embedding", "owner_id", "strategy_id", "pinned");
            default -> List.copyOf(stored.keySet());
        };
        if (type.equals("working") && stored.get("messages") instanceof List<?> messages) {
            for (Object m : messages) {
                Map<String, Object> message = m instanceof Map<?, ?> mm ? (Map<String, Object>) mm : Map.of();
                if (message.get("role") == null || message.get("content") == null) {
                    throw new IllegalArgumentException("Message must have role and content");
                }
            }
        }
        for (String f : fields) {
            if (stored.get(f) != null) {
                out.put(f, stored.get(f));
            }
        }
        return out;
    }

    /** {@code PUT memory_containers/<id>/memories/<type>/<memory_id>}. */
    void updateMemory(String containerId, String type, String id, Map<String, Object> body, ActionListener<UpdateResponse> listener) {
        enabled();
        type(type);
        if (body.isEmpty()) {
            throw new IllegalArgumentException("Text cannot be null or empty");
        }
        container(containerId, ActionListener.wrap(container -> {
            String index = existing(container, type);
            Map<String, Object> fields = new LinkedHashMap<>();
            if (type.equals("history")) throw new OpenSearchStatusException("Can't update memory history", RestStatus.NOT_FOUND);
            boolean working = type.equals("working");
            if (body.containsKey("pinned")) {
                if (!ml.setting(MlSettings.ML_COMMONS_MEMORY_RETENTION_ENABLED)) {
                    throw new OpenSearchStatusException(MlSettings.ML_COMMONS_MEMORY_PINNED_DISABLED_MESSAGE, RestStatus.FORBIDDEN);
                }
                if (working) throw pinnedWorking();
            }
            for (String f : working ? List.of("tags", "metadata", "structured_data", "structured_data_blob", "binary_data", "messages")
                : type.equals("long-term") ? List.of("memory", "tags", "pinned")
                : List.of("summary", "metadata", "agents", "additional_info", "pinned")) {
                if (body.containsKey(f)) {
                    fields.put(f, body.get(f));
                }
            }
            if (working ? body.containsKey("messages") || body.containsKey("binary_data") || body.containsKey("structured_data")
                || body.containsKey("structured_data_blob") : body.containsKey(type.equals("long-term") ? "memory" : "summary")) {
                fields.put("last_updated_time", MlCommons.now());
            }
            replace(containerId, index, id, fields, listener);
        }, listener::onFailure));
    }

    /** Sets {@code fields} on document {@code id}, each replacing the stored value as a whole, and answers as an update does. */
    private void replace(String containerId, String index, String id, Map<String, Object> fields, ActionListener<UpdateResponse> listener) {
        ml.getDoc(index, id, ActionListener.wrap(r -> {
            if (r.isExists() == false) {
                throw new OpenSearchStatusException("Memory not found", RestStatus.NOT_FOUND);
            }
            Map<String, Object> source = new LinkedHashMap<>(r.getSourceAsMap());
            checkMemory(containerId, source);
            source.putAll(fields);
            IndexRequest request = new IndexRequest(index).id(id)
                .source(source)
                .setIfSeqNo(r.getSeqNo())
                .setIfPrimaryTerm(r.getPrimaryTerm())
                .setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
            MlIndices.system(ml.client(), l -> ml.client().index(request, l), ActionListener.<IndexResponse>wrap(w -> {
                UpdateResponse out = new UpdateResponse(w.getShardInfo(), w.getShardId(), w.getId(), w.getSeqNo(), w.getPrimaryTerm(), w.getVersion(), DocWriteResponse.Result.UPDATED);
                out.setForcedRefresh(w.forcedRefresh());
                listener.onResponse(out);
            }, listener::onFailure));
        }, listener::onFailure));
    }

    /** {@code DELETE memory_containers/<id>/memories/<type>/<memory_id>}. */
    void deleteMemory(String containerId, String type, String id, ActionListener<DeleteResponse> listener) {
        enabled();
        type(type);
        container(containerId, ActionListener.wrap(container -> {
            String index = existing(container, type);
            ml.getDoc(index, id, ActionListener.wrap(found -> {
                if (!found.isExists()) {
                    throw new OpenSearchStatusException("Memory not found", RestStatus.NOT_FOUND);
                }
                checkMemory(containerId, found.getSourceAsMap());
                DeleteRequest request = new DeleteRequest(index, id).setIfSeqNo(found.getSeqNo()).setIfPrimaryTerm(found.getPrimaryTerm());
                MlIndices.system(ml.client(), l -> ml.client().delete(request, l), listener);
            }, listener::onFailure));
        }, listener::onFailure));
    }

    /** {@code POST memory_containers/<id>/memories/<type>/_search}. */
    void searchMemories(String containerId, String type, byte[] body, SearchSourceBuilder source, ActionListener<SearchResponse> listener) {
        enabled();
        type(type);
        if (body.length == 0) {
            throw new IllegalArgumentException("Search memories request has empty body");
        }
        container(containerId, ActionListener.wrap(container -> {
            String index = index(configuration(container), type);
            if (ml.clusterState().metadata().hasIndex(index) == false) {
                throw new OpenSearchException("Search execution failed: index must not be null", new NullPointerException("index must not be null"));
            }
            var query = scoped(containerId);
            if (source.query() != null) {
                query.must(source.query());
            }
            source.query(query);
            MlIndices.system(ml.client(), l -> ml.client().search(new SearchRequest(index).source(source), l), listener);
        }, listener::onFailure));
    }

    private void checkMemory(String containerId, Map<String, Object> source) {
        if (!containerId.equals(source.get("memory_container_id"))) {
            throw new OpenSearchStatusException("Memory not found", RestStatus.NOT_FOUND);
        }
        var caller = MlResourceAccess.caller(ml.client());
        if (caller != null && !caller.getRoles().contains("all_access") && !caller.getName().equals(source.get("owner_id"))) {
            throw new OpenSearchStatusException("User doesn't have permissions to update this memory", RestStatus.FORBIDDEN);
        }
    }

    private org.opensearch.index.query.BoolQueryBuilder scoped(String containerId) {
        var query = QueryBuilders.boolQuery().filter(QueryBuilders.termQuery("memory_container_id", containerId));
        var caller = MlResourceAccess.caller(ml.client());
        if (caller != null && !caller.getRoles().contains("all_access")) {
            query.filter(QueryBuilders.termQuery("owner_id", caller.getName()));
        }
        return query;
    }

    record History(String container, String index, String sessions, String session, int next, List<Map<String, Object>> messages) {}

    /** The latest window, oldest first. Use the stored sequence even when older messages have expired. */
    @SuppressWarnings("unchecked")
    void history(String containerId, String given, String summary, int window, ActionListener<History> listener) {
        enabled();
        container(containerId, ActionListener.wrap(doc -> {
            Map<String, Object> config = configuration(doc);
            String index = index(config, "working");
            String id = given == null ? org.opensearch.common.UUIDs.base64UUID() : given;
            if (given == null) {
                session(containerId, config, id, Map.of(), summary == null ? "" : summary, ActionListener.wrap(
                    v -> listener.onResponse(new History(containerId, index, index(config, "sessions"), id, 0, List.of())), listener::onFailure));
                return;
            }
            ml.getDoc(index(config, "sessions"), id, ActionListener.wrap(session -> {
                if (!session.isExists()) {
                    throw new OpenSearchStatusException("Memory not found", RestStatus.NOT_FOUND);
                }
                checkMemory(containerId, session.getSourceAsMap());
                var query = scoped(containerId).filter(QueryBuilders.termQuery("namespace.session_id", id))
                    .filter(QueryBuilders.termQuery("metadata.type", "structured_message"));
                SearchSourceBuilder source = new SearchSourceBuilder().query(query).size(Math.max(1, window)).sort("message_id", SortOrder.DESC);
                ml.searchDocs(new SearchRequest(index).source(source), ActionListener.wrap(result -> {
                    List<Map<String, Object>> history = new ArrayList<>();
                    int next = 0;
                    for (var hit : result.getHits()) {
                        var stored = hit.getSourceAsMap();
                        if (stored.get("message_id") instanceof Number n) {
                            next = Math.max(next, Math.incrementExact(n.intValue()));
                        }
                        if (window > 0 && stored.get("structured_data_blob") instanceof Map<?, ?> blob
                            && blob.get("message") instanceof Map<?, ?> message) {
                            history.add((Map<String, Object>) message);
                        }
                    }
                    java.util.Collections.reverse(history);
                    listener.onResponse(new History(containerId, index, index(config, "sessions"), id, next, history));
                }, listener::onFailure));
            }, listener::onFailure));
        }, listener::onFailure));
    }

    void append(History history, int offset, Map<String, Object> message, ActionListener<Void> listener) {
        Map<String, Object> doc = new LinkedHashMap<>();
        long time = MlCommons.now();
        doc.put("created_time", time);
        doc.put("last_updated_time", time);
        doc.put("memory_container_id", history.container());
        doc.put("session_id", history.session());
        doc.put("namespace", Map.of("session_id", history.session()));
        doc.put("namespace_size", 1);
        int position = Math.addExact(history.next(), offset);
        doc.put("message_id", position);
        doc.put("payload_type", "conversational");
        doc.put("infer", false);
        doc.put("structured_data_blob", Map.of("message", message));
        doc.put("metadata", Map.of("type", "structured_message", "role", message.get("role")));
        owner(doc);
        // Resuming a conversation must make an old retention candidate stale before publishing a new message.
        ml.getDoc(history.sessions(), history.session(), ActionListener.wrap(parent -> {
            if (!parent.isExists()) throw new OpenSearchStatusException("Memory not found", RestStatus.NOT_FOUND);
            checkMemory(history.container(), parent.getSourceAsMap());
            var touch = new UpdateRequest(history.sessions(), history.session()).doc(Map.of("last_updated_time", MlCommons.now()))
                .setIfSeqNo(parent.getSeqNo()).setIfPrimaryTerm(parent.getPrimaryTerm()).setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
            MlIndices.system(ml.client(), l -> ml.client().update(touch, l), ActionListener.<UpdateResponse>wrap(updated -> {
                doc.put("last_updated_time", MlCommons.now());
                IndexRequest request = new IndexRequest(history.index()).id(history.session() + ":" + position)
                    .opType(org.opensearch.action.DocWriteRequest.OpType.CREATE).source(doc).setRefreshPolicy(WriteRequest.RefreshPolicy.IMMEDIATE);
                MlIndices.system(ml.client(), l -> ml.client().index(request, l), ActionListener.<IndexResponse>wrap(
                    r -> listener.onResponse(null), listener::onFailure));
            }, listener::onFailure));
        }, listener::onFailure));
    }

    private void owner(Map<String, Object> doc) {
        String user = MlResourceAccess.username(ml.client());
        if (user != null) {
            doc.put("owner_id", user);
            doc.put("owner", Map.of("name", user));
        }
    }

    static boolean blank(String s) {
        return Strings.isNullOrEmpty(s);
    }
}
