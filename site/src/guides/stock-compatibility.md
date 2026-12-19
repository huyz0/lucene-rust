# Running beside stock OpenSearch

When adding an accelerated node to an OpenSearch 3.9.0 cluster, check two things separately. Can existing clients send the same requests? Can every node that might receive a shard open its files? A successful search on one node only answers the first question for that request.

Check [stock plugin replacements](native-ports.md) before installation. The [compatibility reference](https://huyz0.github.io/lucene-rust/reference/compatibility) gives the feature-by-feature evidence.

## Checking an ML connector before migration

If your connector uses `input_processors`, compare the request body at the
model endpoint on both clusters. For `output_processors`, compare the returned
model output and the final tool result. Test a missing `response_filter` path
as well. In that case the processor chain can see the full response.

For online embedding requests, keep `input_docs_processed_step_size` between
1 and 2,147,483,647. Check that the final short batch returns the remaining
vectors in input order.

Local text models accept tensor filters at the top level or in
`result_filter`. If you provide both, the nested filter takes precedence.
Use arrays for `target_response` and `target_response_positions`. Stock 3.9
returns HTTP 500 for scalar targets. During migration, verify that setting
`return_number` to false suppresses tensor data through every coordinator.

For agentic query translation use a `flow` or `conversational` agent.
Conversational agents must return a JSON object with a `dsl_query` field.
Pass the response memory ID into the next query to keep the conversation.
Assign the remote model an explicit model group so users have consistent
access when a pipeline reranks results during migration.

After losing a worker during local deployment, check both the deployment
task and the model state. The task can remain `RUNNING` until the configured
`plugins.ml_commons.ml_task_timeout_in_seconds` expires. The model has a
separate reconciliation interval. Once deployment fails, retry the original
model ID on an eligible worker and verify a prediction before resuming traffic.

If the coordinating node disappears after accepting a deployment, the
task can stay `CREATED` even after the model reaches `DEPLOY_FAILED`.
Check the model before retrying. A successful retry has a new task ID.

Avoid issuing two explicit deployments of the same model at once. If a
coordinator disconnects, check the model state and worker count before
retrying. When a duplicate task reports an error and the model has no
active workers, undeploy the failed model before starting another deployment.

A coordinating node can send local model registration to a dedicated ML
worker in either direction during migration. Check the task's `worker_node`
and wait for `COMPLETED` before deployment. With a custom `model_id`, a
second registration cannot overwrite the existing model. Avoid IDs ending
in an underscore and digits because ML Commons reserves them for chunks.
Keep IDs short enough for stock rollback. A 256-character ID passed stock
validation but failed when the worker created its cache directory on Linux.

## Dropping it into a stock cluster

- **Moving shards.** A stock node needs compatible settings, mappings and segment formats. Check the [migration guide](../learn/migration.md) before moving a shard or removing the plugin. Plugin-only settings can prevent opening an index even when the files are readable.
- **Writer defaults.** An index can inherit the accelerated writer from the node without storing an explicit index setting. If the writer cannot handle the configuration or creation mapping, the inherited default allows standard execution. Explicit plugin settings and optional formats such as `extended` k-NN need a separate compatibility check.
- **Other plugins.** The plugin serves k-NN, neural-search and ml-commons itself, so it replaces those three on a node. Plugins it does not replace, such as the learning-to-rank plugin, the security plugin, SQL and alerting, keep working as they do on stock. The stock learning-to-rank plugin (`opensearch-ltr`) runs unchanged beside it: in a measured run (100,000 documents, a three-feature set, a LambdaMART model) it returned the same top 100 ids and scores as stock, and feature logging and model upload worked. A search with an `sltr` rescore runs its first phase natively and the learning-to-rank rescorer in Java over those hits, with no fallback; in a measured run the ids and scores were identical to stock. This single-client comparison checked result parity. Measure latency separately with your own model and concurrency.
- **Security plugin.** Measured against a stock node under the security plugin: document-level and field-level security and field masking, bulk, by-query and reindex permissions, scroll, point-in-time and multi-search, snapshot and restore, the SQL endpoint, `lucene` and `faiss` k-NN under document-level security, the k-NN model APIs (same cluster permissions), `semantic` fields, rows held by the hot tier, the Arrow source, hybrid search, and a mixed stock and plugin cluster all behave as on stock, and searches stay native under it. Direct search and direct SQL are never used when the security plugin is installed. Gaps are in the table below. See also [Scripts and field security](scripts-and-security.md).
- **Cross-cluster replication.** An accelerated leader replicates through stock CCR. On OpenSearch 3.9.0, the [accelerated follower opt-in](native-ports.md#cross-cluster-replication) lets stock CCR followers write accelerated segments and follow `extended` k-NN fields.

## Stock and plugin nodes in one cluster

You can add plugin nodes to a running stock cluster and move over node by node. Measured on a three-node cluster (two stock nodes, one plugin node, OpenSearch 3.9.0), these work in both directions:

- peer recovery and failover with copies on both node types, force merge, snapshot and restore
- `lucene` and `faiss` k-NN searches that cross node types, and neural, neural sparse, Seismic and hybrid queries
- remote-model predict across node types
- segment replication with either node type as primary

The plugin sends a stock node only what stock understands. The k-NN query and ml-commons predict use stock's wire layout, plugin settings are stored on an index only when you set them, and plugin nodes advertise the node attribute `accelerated_search` so stock nodes ignore it. The table in [Compatibility, section 3.4](https://huyz0.github.io/lucene-rust/reference/compatibility#34-mixed-clusters-stock-and-plugin-nodes-together) lists each item and when it reaches a stock node, and [section 5a](https://huyz0.github.io/lucene-rust/reference/compatibility#5a-mixed-clusters-stock-nodes-and-plugin-nodes-together) the measurements.

### Faiss across node types

A `faiss` k-NN index opens on both node types. A plugin node reads the per-field `.faiss` files a stock node wrote, and by default writes its own faiss fields in the same layout, so a stock replica can open them. In the measured run, 20,000 vectors force merged on a plugin node gave recall 0.99 on the stock copy and 1.0 on the plugin copy. Fields written earlier in the plugin's own layout keep it until a merge rewrites them. To keep writing the own layout, set the node setting `plugins.accelerated.knn.faiss.stock_layout` to `false`.

### What to set only when every data node has the plugin

An explicit plugin setting or mapping makes a stock node refuse the shard, so use these only on a cluster of plugin nodes, or with allocation filtered to plugin nodes:

- index settings `index.engine.accelerated`, `index.search.accelerated`, and `index.codec.adaptive_doc_values: true`
- mapping types `hex_id`, `sparse_vector` and `semantic`, and the query types `neural_sparse`, `hybrid`, `neural` and `max_sim`
- the `_plugins/accelerated/*` endpoints

A stock cluster manager refuses plugin-only settings and mappings at index creation with a 400. A plugin cluster manager accepts them and keeps the index on plugin nodes (a replica stays unassigned until a second plugin node exists), so the index is yellow, not red. A plugin-only setting added later to an index that already has a stock copy is ignored by that copy. Stock-started remote-model deploys, undeploys and sync-ups work on plugin nodes, so no `exclude_nodes` setting is needed.

## Deploying and moving ML Commons models

For ML Commons deployment, omit `node_ids` or use an empty array to deploy
to all eligible workers. To select specific workers, enable
`plugins.ml_commons.allow_custom_deployment_plan` first. The default is
`false`. A targeted deployment omits `deploy_to_all_nodes` from the model response.

With `plugins.ml_commons.multi_tenancy_enabled` enabled, provision local
metadata indices with stock mappings before switching nodes. Use a trusted
gateway to set `x-tenant-id` from the authenticated identity and prevent
clients from overriding it. A caller-supplied header alone cannot establish
tenant identity. Keep the tenant ID stable across migration and rollback
because it selects the encryption key for stored connectors. The local
rollback check covers model deployments, predictions and insight settings.
For training with tenant isolation, keep an eligible accelerated worker
available. Batch inference slots are shared across tenants.
External metadata stores and mixed-cluster tenant enforcement remain unverified.

During a rolling change, either coordinator type can create, update or
delete a user rate limiter on a deployed local model. Updating just the
limit preserves its time unit. A new rule takes effect when it has both
a limit and a unit. Workers share the configured rate by
dividing it among themselves. A user can exhaust one worker's allowance
while another worker still has capacity.

For Conversational V2 text agents using local agentic memory, pass the
returned `memory_id` under `parameters` on the next request. A top-level
`memory_id` starts a new session. A loopback test checks that stock can
resume conversations created by the accelerated plugin and vice versa.
The test covers OpenAI-format text, image payloads and tool calls.
Undeploy a model before replacing its inline connector. Send the full new
connector including its credentials, then redeploy the model. Replacement
requires an accelerated cluster so every worker can confirm undeployment.

For conversational and V2 agents with `remote_agentic_memory`, enable
`plugins.ml_commons.remote_agentic_memory_enabled` and supply the trusted
memory service URL in `parameters.memory_configuration.endpoint` on each
turn. Use `parameters.memory_id` to resume the session. The rollback test
uses an unsigned loopback service. Signed deployments still need verification.
V2 video and document inputs remain unsupported.

V1 conversational agents accept a named `context_management_name` or
inline `context_management`. Register named configurations under
`_plugins/_ml/context_management/{name}`. A runtime name takes precedence.
The separate `_plugins/_ml/agentic_search_templates` registry uses existing
stored Mustache scripts and index mappings. Stock and accelerated nodes
disable it by default through `plugins.ml_commons.agentic_search_template_enabled`.

Use `VisualizationTool` to search saved charts by title. `QueryPlanningTool`
uses an index mapping and a sample document with the configured model.
For index insights, enable `plugins.ml_commons.index_insight_feature_enabled`
and have an administrator send `{"is_enable":true}` to
`PUT /_plugins/_ml/index_insight_config`. Read statistics at
`GET /_plugins/_ml/insights/{index}/statistical_data`. Field descriptions
and log analysis need the configured `os_index_insight_agent`. These
requests can send field names and sample values to that agent's model.
Accelerated nodes recompute insights for authenticated callers, aliases
and wildcard expressions. This prevents sharing results across different
document and field permissions. Repeated requests can incur model costs.

For dense facts, send `{"query":"apples","k":5}` to
`_plugins/_ml/memory_containers/{id}/memories/long-term/_semantic_search`
or `_hybrid_search`. Hybrid weights default to 0.5 each. When specifying
`bm25_weight` and `neural_weight`, choose values that sum to one.
`POST .../memories/{type}/_delete_by_query` requires a query and only
removes matching records in the caller's scope.

For sparse facts use `.../memories/long-term/_search` with a
`neural_sparse` query on `memory_embedding`. Omit `k` and set `size` at
the top level. Both 3.9 shortcuts above supply `k`, which the sparse
query rejects with HTTP 500.

For model-backed memory, the migration test covers session summaries and
a semantic strategy using a dense embedding model. A model-directed update
keeps the original vector, as in stock 3.9. Use
`POST _plugins/_ml/memory_containers/{id}/_retention/_dry_run` to preview
expiry for one container. The on-demand `_retention/_execute` action runs
cluster-wide and can delete data. The automatic timer still needs verification.

ML Commons training supports K-means, linear and logistic regression,
AD_LIBSVM, FIT_RCF, BATCH_RCF and RCF_SUMMARIZE. A single-node restart
test reopens saved model IDs in both directions. As in stock 3.9, users with
ML prediction permission can predict by ID across backend roles for newly
trained, ungrouped tabular models. Existing stored owner restrictions still
apply on accelerated nodes. Remote batch status is
refreshed when a task is read. In a fully accelerated cluster, the manager
also polls active jobs once a minute. Rolling training jobs, successful remote
cancellation and streaming still need end-to-end verification. See the
[release checks](https://github.com/huyz0/lucene-rust/blob/main/docs/plugin-parity.md).

## Known gaps

| Gap | What to do |
|---|---|
| Model group and connector permissions have [single-node checks](scripts-and-security.md). Mixed-node authorization is unverified. | Keep security-plugin roles on ML actions. Verify resource access before migration. |
| Under field-level security, a hidden embedding is not searchable: a `neural` query on a `semantic` field whose embedding the role hides finds nothing. Stock k-NN still ranks by the hidden embedding. | Grant the field if the role should search by it. |
| Model training reads the training index as the caller, so document- and field-level rules apply to the sample. Stock reads every document. | Train as a user who can read the whole sample. |
| A hybrid query with aggregations under the security plugin can return a different top-N window than stock. | Check results if you depend on exact windows. |
| Indices with `index.engine.accelerated: true` cannot be opened by a node without the plugin. | Reindex before removing the plugin. |
| The `adaptive` doc-value format written by a plugin node cannot be read by stock. | Off by default (`indices.codec.adaptive_doc_values.default: false`); turn it on only when no stock node holds a copy. |
| `_segments` and `_cat/segments` count hard deletes only. | Use index-level `docs.count` and `docs.deleted`, which are exact. |
| One plugin per node may register a `QueryPhaseSearcher`, so stock `neural-search` cannot run on the same node. | Install this plugin instead of it, not beside it. |

The full list of deviations is in [Compatibility, section 5](https://huyz0.github.io/lucene-rust/reference/compatibility#5-known-deviations-in-one-place).

For the source of a difference in a bundled component, [compare the plugin code with its upstream version](https://huyz0.github.io/lucene-rust/reference/upstream-forks).
