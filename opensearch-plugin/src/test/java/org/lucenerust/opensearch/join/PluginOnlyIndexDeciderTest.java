/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.join;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import java.util.List;
import java.util.Map;
import org.junit.Test;

/** Which index settings and field types a stock node refuses, so their shards stay on nodes running the plugin. */
public class PluginOnlyIndexDeciderTest {
    @Test
    public void settingsOnlyThePluginKnows() {
        assertTrue(PluginOnlyIndexDecider.pluginOnlySetting("index.engine.accelerated"));
        assertTrue(PluginOnlyIndexDecider.pluginOnlySetting("index.engine.accelerated_source_parsing"));
        assertTrue(PluginOnlyIndexDecider.pluginOnlySetting("index.search.realtime.max_staleness"));
        assertTrue(PluginOnlyIndexDecider.pluginOnlySetting("index.knn.target_recall_sample_rate"));
        assertTrue(PluginOnlyIndexDecider.pluginOnlySetting("index.hot_tier.max_memory"));
    }

    @Test
    public void settingsStockKnows() {
        assertFalse(PluginOnlyIndexDecider.pluginOnlySetting("index.knn"));
        assertFalse(PluginOnlyIndexDecider.pluginOnlySetting("index.knn.algo_param.ef_search"));
        assertFalse(PluginOnlyIndexDecider.pluginOnlySetting("index.number_of_replicas"));
        assertFalse(PluginOnlyIndexDecider.pluginOnlySetting("index.neural_search.semantic_ingest_batch_size"));
        assertFalse(PluginOnlyIndexDecider.pluginOnlySetting("index.codec"));
    }

    @Test
    public void fieldTypesInAMapping() {
        Map<String, Object> plain = Map.of("properties", Map.of("a", Map.of("type", "keyword"), "b", Map.of("type", "knn_vector")));
        assertFalse(PluginOnlyIndexDecider.holdsPluginOnlyType(plain));
        Map<String, Object> nested = Map.of("properties", Map.of("o", Map.of("properties", Map.of("id", Map.of("type", "hex_id")))));
        assertTrue(PluginOnlyIndexDecider.holdsPluginOnlyType(nested));
        Map<String, Object> multiField = Map.of("properties", Map.of("t", Map.of("type", "text", "fields", Map.of("p", Map.of("type", "pattern_text")))));
        assertTrue(PluginOnlyIndexDecider.holdsPluginOnlyType(multiField));
        assertTrue(PluginOnlyIndexDecider.holdsPluginOnlyType(Map.of("dynamic_templates", List.of(Map.of("x", Map.of("mapping", Map.of("type", "multi_vector")))))));
    }
}
