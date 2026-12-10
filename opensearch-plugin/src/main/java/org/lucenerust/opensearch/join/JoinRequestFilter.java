/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.join;

import org.opensearch.action.ActionRequest;
import org.opensearch.action.search.SearchAction;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.action.support.ActionFilter;
import org.opensearch.action.support.ActionFilterChain;
import org.opensearch.action.support.ActionRequestMetadata;
import org.opensearch.cluster.node.DiscoveryNode;
import org.opensearch.cluster.node.DiscoveryNodes;
import org.opensearch.cluster.service.ClusterService;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.action.ActionResponse;
import org.opensearch.search.builder.SearchSourceBuilder;
import org.opensearch.tasks.Task;

import java.util.function.Supplier;

/**
 * Wraps the {@code has_child} and {@code has_parent} queries of a search request in {@link
 * NativeJoinQueryBuilder}s, so the shards searched natively run the joins natively. A request
 * that names a remote cluster's index is left alone: that cluster may not have this plugin to read
 * the wrapper. So is every request while a data node of this cluster lacks the plugin ({@link
 * #NODE_ATTRIBUTE}): a stock node cannot read the wrapper, and OpenSearch's own join runs instead.
 */
public final class JoinRequestFilter implements ActionFilter {
    /** The node attribute every node running this plugin carries. */
    public static final String NODE_ATTRIBUTE = "accelerated_search";

    private final Supplier<ClusterService> clusterService;

    public JoinRequestFilter(Supplier<ClusterService> clusterService) {
        this.clusterService = clusterService;
    }

    @Override
    public int order() {
        return 0;
    }

    @Override
    public <Request extends ActionRequest, Response extends ActionResponse> void apply(
        Task task,
        String action,
        Request request,
        ActionRequestMetadata<Request, Response> metadata,
        ActionListener<Response> listener,
        ActionFilterChain<Request, Response> chain
    ) {
        if (SearchAction.NAME.equals(action) && request instanceof SearchRequest s) {
            if (everyDataNodeRuns(clusterService.get())) {
                wrap(s);
            }
        }
        chain.proceed(task, action, request, listener);
    }

    /** Whether every data node of the cluster carries the plugin, so each can read a wrapped query. */
    static boolean everyDataNodeRuns(ClusterService cluster) {
        return cluster != null && everyDataNodeRuns(cluster.state().nodes());
    }

    static boolean everyDataNodeRuns(DiscoveryNodes nodes) {
        for (DiscoveryNode node : nodes.getDataNodes().values()) {
            if (node.getAttributes().containsKey(NODE_ATTRIBUTE) == false) {
                return false;
            }
        }
        return true;
    }

    static void wrap(SearchRequest s) {
        SearchSourceBuilder source = s.source();
        if (source == null || source.query() == null || remote(s.indices())) {
            return;
        }
        if (JoinQueries.holdsJoin(source.query())) {
            source.query(JoinQueries.wrap(source.query()));
        }
    }

    private static boolean remote(String[] indices) {
        for (String index : indices) {
            if (index.indexOf(':') >= 0) {
                return true;
            }
        }
        return false;
    }
}
