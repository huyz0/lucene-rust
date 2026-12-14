/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.Map;

import org.opensearch.OpenSearchStatusException;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.action.search.SearchResponse;
import org.opensearch.action.support.ActionFilters;
import org.opensearch.common.inject.Inject;
import org.opensearch.common.xcontent.json.JsonXContent;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.rest.RestStatus;
import org.opensearch.core.xcontent.DeprecationHandler;
import org.opensearch.core.xcontent.NamedXContentRegistry;
import org.opensearch.core.xcontent.ToXContent;
import org.opensearch.core.xcontent.XContentParser;
import org.opensearch.index.query.AbstractQueryBuilder;
import org.opensearch.index.query.QueryBuilder;
import org.opensearch.index.query.QueryBuilders;
import org.opensearch.index.reindex.BulkByScrollResponse;
import org.opensearch.index.reindex.DeleteByQueryAction;
import org.opensearch.index.reindex.DeleteByQueryRequest;
import org.opensearch.search.builder.SearchSourceBuilder;
import org.opensearch.transport.TransportService;

import org.lucenerust.opensearch.ml.MlActions.Request;
import org.lucenerust.opensearch.ml.MlActions.Response;

/** Long-term retrieval and bulk deletion share the same container and caller scope as ordinary reads. */
public abstract class MlMemorySearch extends MlActions.Base {
    private static final String PREFIX = MlActions.ML + "memory_containers/memories/";
    static final MlActions.Type SEMANTIC = new MlActions.Type(PREFIX + "semantic_search");
    static final MlActions.Type HYBRID = new MlActions.Type(PREFIX + "hybrid_search");
    static final MlActions.Type DELETE = new MlActions.Type(PREFIX + "delete_by_query");
    private final NamedXContentRegistry registry;
    private final MlActions.Type action;

    private MlMemorySearch(MlActions.Type action, TransportService t, ActionFilters f, NamedXContentRegistry x) {
        super(action, t, f);
        this.action = action;
        registry = x;
    }

    public static final class Semantic extends MlMemorySearch {
        @Inject
        public Semantic(TransportService t, ActionFilters f, NamedXContentRegistry x) { super(SEMANTIC, t, f, x); }
    }

    public static final class Hybrid extends MlMemorySearch {
        @Inject
        public Hybrid(TransportService t, ActionFilters f, NamedXContentRegistry x) { super(HYBRID, t, f, x); }
    }

    public static final class Delete extends MlMemorySearch {
        @Inject
        public Delete(TransportService t, ActionFilters f, NamedXContentRegistry x) { super(DELETE, t, f, x); }
    }

    @Override
    void run(MlCommons ml, Request r, ActionListener<Response> listener) throws Exception {
        MlMemoryContainers containers = ml.containers();
        containers.enabled();
        String id = r.param("memory_container_id");
        boolean delete = action == DELETE;
        String type = delete ? MlMemoryContainers.type(r.param("memory_type")) : "long-term";
        Input input = new Input();
        if (r.body.length > 0) {
            try (var p = JsonXContent.jsonXContent.createParser(registry, DeprecationHandler.THROW_UNSUPPORTED_OPERATION, r.body)) {
                input.read(p, delete, action == HYBRID);
            }
        } else if (!delete) {
            throw new IllegalArgumentException(label() + " search memories request has empty body");
        }
        if (delete && input.filter == null) {
            throw org.opensearch.action.ValidateActions.addValidationError("Query is required", null);
        }
        if (!delete) input.validate(action == HYBRID);
        containers.container(id, ActionListener.wrap(doc -> {
            var config = MlMemoryContainers.configuration(doc);
            String index = MlMemoryContainers.index(config, type);
            boolean system = !Boolean.FALSE.equals(config.get("use_system_index"));
            var scope = containers.scoped(id);
            if (input.filter != null) scope.filter(input.filter);
            if (delete) {
                if ((type.equals("sessions") && Boolean.TRUE.equals(config.get("disable_session")))
                    || (type.equals("history") && Boolean.TRUE.equals(config.get("disable_history")))) {
                    throw new OpenSearchStatusException("Invalid memory type or memory type is disabled: " + type,
                        RestStatus.BAD_REQUEST);
                }
                var request = new DeleteByQueryRequest(index).setQuery(scope).setRefresh(true);
                ActionListener<BulkByScrollResponse> done = ActionListener.wrap(
                    result -> listener.onResponse(Response.of((ToXContent) result)), listener::onFailure);
                if (system) MlIndices.system(ml.client(), l -> ml.client().execute(DeleteByQueryAction.INSTANCE, request, l), done);
                else ml.client().execute(DeleteByQueryAction.INSTANCE, request, done);
                return;
            }
            validateConfig(config);
            input.namespace.forEach((k, v) -> scope.filter(QueryBuilders.termQuery("namespace." + k, v)));
            input.tags.forEach((k, v) -> scope.filter(QueryBuilders.termQuery("tags." + k, v)));
            String name = "TEXT_EMBEDDING".equals(config.get("embedding_model_type")) ? "neural" : "neural_sparse";
            var neural = Map.of(name, Map.of("memory_embedding",
                Map.of("query_text", input.query, "model_id", config.get("embedding_model_id"), "k", input.k)));
            var source = new SearchSourceBuilder().size(input.k);
            if (input.minScore != null) source.minScore(input.minScore);
            if (action == SEMANTIC) {
                source.query(scope.must(QueryBuilders.wrapperQuery(MlCommons.json(neural))));
            } else {
                var queries = List.of(Map.of("match", Map.of("memory", input.query)), neural);
                source.query(QueryBuilders.wrapperQuery(MlCommons.json(Map.of("hybrid", Map.of("queries", queries, "filter", scope)))));
                source.searchPipelineSource(input.pipeline());
            }
            var request = new SearchRequest(index).source(source);
            ActionListener<SearchResponse> done = ActionListener.wrap(
                result -> listener.onResponse(Response.of((ToXContent) result)),
                e -> listener.onFailure(new org.opensearch.OpenSearchException(label() + " search execution failed: " + e.getMessage(), e)));
            if (system) MlIndices.system(ml.client(), l -> ml.client().search(request, l), done);
            else ml.client().search(request, done);
        }, listener::onFailure));
    }

    private String label() { return action == SEMANTIC ? "Semantic" : "Hybrid"; }

    private void validateConfig(Map<String, Object> config) {
        if (config.get("embedding_model_type") == null) {
            throw new OpenSearchStatusException("This memory container does not have an embedding model configured. " + label()
                + " search requires a memory container with an embedding model (TEXT_EMBEDDING or SPARSE_ENCODING). "
                + "Please update the memory container configuration to add an embedding model.", RestStatus.BAD_REQUEST);
        }
        if (!(config.get("embedding_model_id") instanceof String id) || id.isBlank()) {
            throw new OpenSearchStatusException("This memory container does not have an embedding model ID configured. "
                + "Please update the memory container configuration to add an embedding model ID.", RestStatus.BAD_REQUEST);
        }
        if (!(config.get("strategies") instanceof List<?> list) || list.isEmpty()) {
            throw new OpenSearchStatusException("This memory container does not have any memory strategies configured. " + label()
                + " search requires long-term memories which are created through memory strategies. "
                + "Please update the memory container configuration to add at least one strategy.", RestStatus.BAD_REQUEST);
        }
    }

    private static final class Input {
        String query;
        int k = 10;
        Map<String, String> namespace = Map.of();
        Map<String, String> tags = Map.of();
        Float minScore;
        QueryBuilder filter;
        float bm25 = 0.5f;
        float neural = 0.5f;

        void read(XContentParser p, boolean delete, boolean hybrid) throws java.io.IOException {
            if (p.nextToken() != XContentParser.Token.START_OBJECT) throw new IllegalArgumentException("Expected an object");
            while (p.nextToken() == XContentParser.Token.FIELD_NAME) {
                String field = p.currentName();
                p.nextToken();
                if (delete) {
                    if ("query".equals(field)) filter = AbstractQueryBuilder.parseInnerQueryBuilder(p);
                    else p.skipChildren();
                    continue;
                }
                switch (field) {
                    case "query" -> query = p.text();
                    case "k" -> k = p.intValue();
                    case "namespace" -> namespace = p.mapStrings();
                    case "tags" -> tags = p.mapStrings();
                    case "min_score" -> minScore = p.floatValue();
                    case "filter" -> filter = AbstractQueryBuilder.parseInnerQueryBuilder(p);
                    case "bm25_weight" -> { if (hybrid) bm25 = p.floatValue(); else p.skipChildren(); }
                    case "neural_weight" -> { if (hybrid) neural = p.floatValue(); else p.skipChildren(); }
                    default -> p.skipChildren();
                }
            }
        }

        void validate(boolean hybrid) {
            if (query == null || query.isBlank()) throw new IllegalArgumentException("query cannot be null or blank");
            if (k < 1 || k > 10000) throw new IllegalArgumentException("k must be between 1 and 10000");
            if (!hybrid) return;
            if (!(bm25 >= 0 && bm25 <= 1 && neural >= 0 && neural <= 1)) {
                throw new IllegalArgumentException("bm25_weight and neural_weight must be between 0.0 and 1.0");
            }
            float sum = bm25 + neural;
            if (Math.abs(sum - 1f) > 0.001f) {
                throw new IllegalArgumentException("bm25_weight and neural_weight must sum to 1.0, got " + sum);
            }
        }

        Map<String, Object> pipeline() {
            // OpenSearch removes processor settings as it consumes them. Give each request a mutable tree.
            var parameters = Map.of("weights", List.of((double) bm25, (double) neural));
            var processor = Map.of("normalization", Map.of("technique", "min_max"),
                "combination", Map.of("technique", "arithmetic_mean", "parameters", parameters));
            var pipeline = Map.of("phase_results_processors", List.of(Map.of("normalization-processor", processor)));
            return MlCommons.parse(MlCommons.json(pipeline).getBytes(StandardCharsets.UTF_8));
        }
    }
}
