/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.join;

import org.opensearch.cluster.metadata.IndexMetadata;
import org.opensearch.cluster.metadata.MappingMetadata;
import org.opensearch.cluster.routing.RoutingNode;
import org.opensearch.cluster.routing.ShardRouting;
import org.opensearch.cluster.routing.allocation.RoutingAllocation;
import org.opensearch.cluster.routing.allocation.decider.AllocationDecider;
import org.opensearch.cluster.routing.allocation.decider.Decision;

import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Keeps the shards of an index that uses a setting or a field type only this plugin knows on the nodes
 * that run it. A cluster manager running the plugin accepts such an index, a stock data node refuses
 * the setting or type and fails the shard, so the index would stay red; the shard is held back from stock
 * nodes instead (and moved off one when the setting arrives on a live index).
 */
public final class PluginOnlyIndexDecider extends AllocationDecider {
    /** Index setting keys, as prefixes, that a stock node does not register; checked against a stock 3.9.0 node. */
    static final List<String> SETTINGS = List.of(
        "index.codec.adaptive_doc_values",
        "index.codec.index_format",
        "index.codec.stored_fields.",
        "index.codec.terms_compression",
        "index.engine.accelerated",
        "index.fetch.accelerated",
        "index.highlight.accelerated",
        "index.hot_tier.",
        "index.knn.ivf.",
        "index.knn.target_recall",
        "index.merge.reorder.",
        "index.script.accelerated_extended",
        "index.search.accelerated",
        "index.search.aggregation_segment_cache.",
        "index.search.approximation.exact",
        "index.search.realtime.",
        "index.segment_partition.",
        "index.store.read_mode",
        "index.testing.fault_injection"
    );
    /** Field types a stock node has no mapper for. */
    static final List<String> TYPES = List.of("multi_vector", "pattern_text", "hex_id", "compact_wildcard");

    private final Map<String, Boolean> byMapping = new ConcurrentHashMap<>();

    @Override
    public Decision canAllocate(ShardRouting shard, RoutingNode node, RoutingAllocation allocation) {
        return decide(allocation.metadata().getIndexSafe(shard.index()), node);
    }

    @Override
    public Decision canRemain(ShardRouting shard, RoutingNode node, RoutingAllocation allocation) {
        return decide(allocation.metadata().getIndexSafe(shard.index()), node);
    }

    private Decision decide(IndexMetadata index, RoutingNode node) {
        if (node.node().getAttributes().containsKey(JoinRequestFilter.NODE_ATTRIBUTE)) {
            return Decision.YES;
        }
        if (usesPluginOnly(index)) {
            return Decision.single(
                Decision.Type.NO,
                "accelerated_search_only",
                "index [%s] uses a setting or a field type that only nodes running accelerated-search know",
                index.getIndex().getName()
            );
        }
        return Decision.YES;
    }

    private boolean usesPluginOnly(IndexMetadata index) {
        for (String key : index.getSettings().keySet()) {
            if (pluginOnlySetting(key)) {
                return true;
            }
        }
        MappingMetadata mapping = index.mapping();
        if (mapping == null) {
            return false;
        }
        String cacheKey = index.getIndexUUID() + "/" + index.getMappingVersion();
        Boolean known = byMapping.get(cacheKey);
        if (known == null) {
            if (byMapping.size() > 4096) {
                byMapping.clear();
            }
            known = holdsPluginOnlyType(mapping.sourceAsMap());
            byMapping.put(cacheKey, known);
        }
        return known;
    }

    static boolean pluginOnlySetting(String key) {
        for (String s : SETTINGS) {
            if (key.startsWith(s)) {
                return true;
            }
        }
        return false;
    }

    @SuppressWarnings("unchecked")
    static boolean holdsPluginOnlyType(Object node) {
        if (node instanceof Map<?, ?> map) {
            if (map.get("type") instanceof String type && TYPES.contains(type)) {
                return true;
            }
            for (Object child : map.values()) {
                if (holdsPluginOnlyType(child)) {
                    return true;
                }
            }
        } else if (node instanceof List<?> list) {
            for (Object child : list) {
                if (holdsPluginOnlyType(child)) {
                    return true;
                }
            }
        }
        return false;
    }
}
