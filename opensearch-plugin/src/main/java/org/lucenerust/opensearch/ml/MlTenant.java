package org.lucenerust.opensearch.ml;

import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Set;
import org.opensearch.OpenSearchStatusException;
import org.opensearch.action.get.GetResponse;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.rest.RestStatus;
import org.opensearch.index.query.QueryBuilders;
import org.opensearch.rest.RestRequest;
import org.opensearch.search.builder.SearchSourceBuilder;
import org.opensearch.transport.client.Client;

/** Tenant-aware local metadata operations. The tenant comes from the request, never a resource body. */
final class MlTenant {
    private MlTenant() {}

    static final String MASTER_KEY = "master_key";
    static final String TENANT_KEY_PREFIX = MASTER_KEY + "_";
    private static final String HEADER = "x-tenant-id";
    private static final String CONTEXT = "_accelerated_ml_tenant";
    private static final String FIELD = "tenant_id";
    private static final Set<String> RESOURCES = Set.of(
        MlIndices.MODEL_GROUP, MlIndices.MODEL, MlIndices.TASK, MlIndices.CONFIG, MlIndices.CONNECTOR, MlIndices.AGENT,
        MlInsights.CONFIG, MlMemoryContainers.CONTAINER
    );

    static void accept(RestRequest request, Client client, MlActions.Type action) {
        var ml = MlCommons.get();
        if (ml == null || !ml.setting(MlSettings.ML_COMMONS_MULTI_TENANCY_ENABLED)) return;
        if (!action.name().startsWith(MlActions.ML)) return;
        String name = action.name().substring(MlActions.ML.length());
        boolean required = switch (name) {
            case "register_model_group", "update_model_group", "register_model", "create_connector", "update_connector",
                "register_model_meta", "upload_model_chunk", "deploy_model", "undeploy_models", "predict", "predict/stream",
                "train", "mcp/connector/list_tools", "config/get" -> true;
            default -> name.startsWith("model_groups/") || name.startsWith("models/") || name.startsWith("connectors/")
                || name.startsWith("agents/") || name.startsWith("tasks/") || name.startsWith("memory_containers/")
                || name.startsWith("controllers/") || name.startsWith("index_insight");
        };
        String tenant = request.header(HEADER);
        if (tenant == null || tenant.isBlank()) {
            if (required) throw new OpenSearchStatusException("Tenant ID header is missing or has no value", RestStatus.FORBIDDEN);
            return;
        }
        bind(client, tenant);
    }

    static void receive(MlCommons ml, String tenant) {
        if (ml.setting(MlSettings.ML_COMMONS_MULTI_TENANCY_ENABLED)) {
            if (tenant == null || tenant.isBlank()) throw forbidden();
            bind(ml.client(), tenant);
        } else if (tenant != null) {
            throw forbidden();
        }
    }

    private static void bind(Client client, String tenant) {
        var context = client.threadPool().getThreadContext();
        String current = context.getHeader(CONTEXT);
        if (current == null) context.putHeader(CONTEXT, tenant);
        else if (!current.equals(tenant)) throw forbidden();
    }

    static String current(Client client) {
        return client.threadPool().getThreadContext().getHeader(CONTEXT);
    }

    static String keyId(String tenant) {
        if (tenant == null) return MASTER_KEY;
        try {
            var hash = java.security.MessageDigest.getInstance("SHA-256");
            byte[] digest = hash.digest(tenant.getBytes(java.nio.charset.StandardCharsets.UTF_8));
            return TENANT_KEY_PREFIX + java.util.Base64.getUrlEncoder().encodeToString(digest);
        } catch (java.security.NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    private static OpenSearchStatusException forbidden() {
        return new OpenSearchStatusException("You don't have permission to access this resource", RestStatus.FORBIDDEN);
    }

    static Map<String, Object> stamp(Client client, String index, Map<String, Object> source) {
        String tenant = current(client);
        if (tenant == null || !RESOURCES.contains(index)) return source;
        var doc = new LinkedHashMap<>(source);
        doc.put(FIELD, tenant);
        return doc;
    }

    static ActionListener<GetResponse> checked(Client client, String index, ActionListener<GetResponse> listener) {
        String tenant = current(client);
        if (tenant == null || !RESOURCES.contains(index)) return listener;
        return ActionListener.wrap(response -> {
            if (response.isExists() && !tenant.equals(response.getSourceAsMap().get(FIELD))) throw forbidden();
            listener.onResponse(response);
        }, listener::onFailure);
    }

    static void search(Client client, org.opensearch.cluster.service.ClusterService cluster,
                       org.opensearch.action.search.SearchRequest request,
                       ActionListener<org.opensearch.action.search.SearchResponse> listener) {
        String index = request.indices()[0];
        if (!cluster.state().metadata().hasIndex(index)) {
            request.indicesOptions(org.opensearch.action.support.IndicesOptions.lenientExpandOpen());
        }
        filter(client, index, request.source());
        MlIndices.system(client, l -> client.search(request, l), listener);
    }

    static void filter(Client client, String index, SearchSourceBuilder source) {
        String tenant = current(client);
        if (tenant == null || !RESOURCES.contains(index)) return;
        // A global aggregation and suggestions run outside the main query.
        if (source.suggest() != null || (source.aggregations() != null
            && source.aggregations().getAggregatorFactories().stream().anyMatch(agg -> "global".equals(agg.getType())))) {
            throw forbidden();
        }
        var scoped = QueryBuilders.boolQuery().filter(QueryBuilders.termQuery(FIELD, tenant));
        if (source.query() != null) scoped.must(source.query());
        source.query(scoped);
    }
}
