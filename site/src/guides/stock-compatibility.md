# Running beside stock OpenSearch

The `accelerated-search` plugin is built to drop into an OpenSearch 3.9.0 cluster without changing how clients, mappings, tools or other plugins work. This page is the short guide: what carries over unchanged, how a cluster of stock and plugin nodes behaves, and the gaps to know about. The line-by-line ledger is [Compatibility with stock OpenSearch](../reference/compatibility.md); what replaces which stock plugin is [What replaces which stock plugin](native-ports.md).

## Dropping it into a stock cluster

- **Same API and data.** REST endpoints, query DSL, mapping parameters, setting names and defaults and error messages match stock. Shards stay in ordinary Lucene segments, so a stock node can open them and removing the plugin leaves the data readable.
- **Nothing is switched on silently.** Features that change what is written (an own index format, the `extended` k-NN engine, `index.engine.accelerated`) stay off until you set them. A request the plugin cannot serve natively is handled by OpenSearch as usual.
- **Other plugins.** The plugin serves k-NN, neural-search and ml-commons itself, so it replaces those three on a node. Plugins it does not replace, such as the learning-to-rank plugin, the security plugin, SQL and alerting, keep working as they do on stock. The stock learning-to-rank plugin (`opensearch-ltr`) runs unchanged beside it: in a measured run (100,000 documents, a three-feature set, a LambdaMART model) it returned the same top 100 ids and scores as stock, and feature logging and model upload worked. A search with a rescore that contains `sltr` is handed to OpenSearch's own search code, counted under the fallback reason `rescore_clause_RankerQuery`, so it gets no native speed-up (median 9.9 ms against 10.7 ms on stock). Larger models, more features and concurrent clients were not measured.
- **Security plugin.** Document-level and field-level security and field masking apply to native searches and fetches; direct search and direct SQL are never used when the security plugin is installed. See [Scripts and field security](scripts-and-security.md).
- **Cross-cluster replication.** A leader index replicates as with stock. A follower needs the small patch for the replication plugin to write accelerated segments; unpatched, it writes stock segments and an `extended` k-NN field cannot be followed. The fork is [huyz0/cross-cluster-replication](https://github.com/huyz0/cross-cluster-replication), and it is listed in [Forked code and its upstream](../reference/upstream-forks.md).

## Stock and plugin nodes in one cluster

You can add plugin nodes to a running stock cluster and move over node by node. Measured on a three-node cluster (two stock nodes, one plugin node, OpenSearch 3.9.0), these work in both directions:

- peer recovery and failover with copies on both node types, force merge, snapshot and restore
- `lucene` and `faiss` k-NN searches that cross node types, and neural, neural sparse, Seismic and hybrid queries
- remote-model predict across node types
- segment replication with either node type as primary

The plugin sends a stock node only what stock understands. The k-NN query and ml-commons predict use stock's wire layout, plugin settings are stored on an index only when you set them, and plugin nodes advertise the node attribute `accelerated_search` so stock nodes ignore it. The table in [Compatibility, section 3.4](../reference/compatibility.md#34-mixed-clusters-stock-and-plugin-nodes-together) lists each item and when it reaches a stock node, and [section 5a](../reference/compatibility.md#5a-mixed-clusters-stock-nodes-and-plugin-nodes-together) the measurements.

### Faiss across node types

A `faiss` k-NN index opens on both node types. A plugin node reads the per-field `.faiss` files a stock node wrote, and by default writes its own faiss fields in the same layout, so a stock replica can open them. In the measured run, 20,000 vectors force merged on a plugin node gave recall 0.99 on the stock copy and 1.0 on the plugin copy. Fields written earlier in the plugin's own layout keep it until a merge rewrites them. To keep writing the own layout, set the node setting `plugins.accelerated.knn.faiss.stock_layout` to `false`.

### What to set only when every data node has the plugin

An explicit plugin setting or mapping makes a stock node refuse the shard, so use these only on a cluster of plugin nodes, or with allocation filtered to plugin nodes:

- index settings `index.engine.accelerated`, `index.search.accelerated`, and `index.codec.adaptive_doc_values: true`
- mapping types `hex_id`, `sparse_vector` and `semantic`, and the query types `neural_sparse`, `hybrid`, `neural` and `max_sim`
- the `_plugins/accelerated/*` endpoints

Keep a stock node as cluster manager. A stock cluster manager refuses plugin-only settings and mappings at index creation with a 400, which is the safe outcome; a plugin cluster manager accepts them, and stock data nodes then fail those shards.

## Known gaps

| Gap | What to do |
|---|---|
| A stock node starting a remote-model deploy fans out to every eligible node, and a plugin node cannot answer that, so the model stays `PARTIALLY_DEPLOYED`. | Exclude plugin nodes: `plugins.ml_commons.exclude_nodes._name: <plugin node names>`. |
| Indices with `index.engine.accelerated: true` cannot be opened by a node without the plugin. | Reindex before removing the plugin. |
| The `adaptive` doc-value format written by a plugin node cannot be read by stock. | Off by default (`indices.codec.adaptive_doc_values.default: false`); turn it on only when no stock node holds a copy. |
| `_segments` and `_cat/segments` count hard deletes only. | Use index-level `docs.count` and `docs.deleted`, which are exact. |
| One plugin per node may register a `QueryPhaseSearcher`, so stock `neural-search` cannot run on the same node. | Install this plugin instead of it, not beside it. |

The full list of deviations is in [Compatibility, section 5](../reference/compatibility.md#5-known-deviations-in-one-place).
