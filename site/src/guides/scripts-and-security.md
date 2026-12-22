# Scripts and field security

A search can run a script to compute a value and also restrict which fields a user may see. When tracing the result, check how the script runs and which data the caller can access. Those checks happen for different reasons.

## Painless runs natively, checked first

Painless is OpenSearch's default scripting language. The plugin runs Painless's own front end in the
node and executes the program in the library with Painless's semantics (`def` dispatch, casts, the
allow-listed classes). Scripts are used in `script_score`, `function_score`, script sorts and fields,
aggregation scripts, `terms_set`, intervals filters, scripted similarities and more
([Which searches run natively](../reference/accelerated-queries.md)).

- **Checked before it runs.** A script runs natively throughout or not at all. A static check, once per
  script (7 to 79 µs, then cached), decides whether every call, `def` access and cast resolves as
  Painless would, every `doc` read is a mapped field with a native reading, and only served methods are
  used. A refused script runs on OpenSearch's own classes and is counted by reason in the stats
  (`script_*` fallbacks).
- **No second run.** Once a native script has started, an error is reported as Painless would report it
  (the plugin re-executes only the failing document's script in Java to raise the exact exception) and
  the search is not rerun.
- **Opt-in extras.** `index.script.accelerated_extended: true` also runs natively the shapes that
  measured slower than OpenSearch's classes: Painless over `date` values, `random_score` seeded by
  `_id`, and Lucene expressions that score, sort or filter.

## JavaScript (opt-in)

`script.js.enabled: true` (default `false`) lets `"lang": "js"` scripts run in an embedded engine.
`script.js.timeout` (`10s`) bounds one search's script run over all its documents and
`script.js.max_heap` (`128mb`, 16 mb to 2 gb) caps each search thread's isolate, held outside the JVM
heap and its circuit breakers. Review who can send scripts before enabling it.

## Security plugin: document level, field level and masking

With the OpenSearch security plugin installed, native searches and fetches honour a user's document and
field level security:

- Each search checks the fields, live documents and masking rules of its security wrapper.
  Equivalent views of the same underlying reader can reuse a native handle. Even an unrestricted
  wrapper keeps a separate handle from the underlying reader.
- **Field masking runs natively.** A masked field shows masked values wherever a value is emitted
  (bucket keys, sort values, top hits, collapse keys, script results, cardinality input), using the
  security plugin's exact hash, salt and regex. Queries and ordering use the raw values, as the plugin's
  own wrapper does, so a masked field still matches and sorts as it would without masking.
  A compressed substring field refuses when masked.
- Stored fields are read natively beneath the security plugin's wrapper, which still filters and masks
  what is returned (`indices.fetch.accelerated_reader`).
- The aggregation segment cache is off for masked views.
- [Direct search](direct-search.md) and the [SQL](sql.md) direct mode are never used with the
  security plugin; SQL goes through a security-checked transport action instead.
- **Wrappers over the security plugin's reader.** OpenSearch puts a cancellation check over the reader the
  security plugin returns; the native side looks through such layers, so searches under security stay
  native rather than falling back.
- **Permissions of the plugin's own endpoints.** `GET /_plugins/accelerated/stats` needs the cluster monitor
  permission. A neural query, a neural ingest processor and the rerank processor call the ML predict and
  get-model actions as the user, so `cluster:admin/opensearch/ml/predict` and `.../models/get` are
  checked as they are on stock. The ML nodes' internal actions are `internal:` actions, so `ml_full_access`
  is enough to deploy and predict.
- With Security enabled, `plugins.ml_commons.model_access_control_enabled` and
  `plugins.ml_commons.connector_access_control_enabled` opt into resource checks.
  New groups and standalone connectors default to private when their check is enabled.
  Restricted resources require a matching backend role. Public resources still require
  ML action permissions. Enabling these settings does not assign owners to old resources.
  Keep action permissions in place. Mixed-node authorization and rollback remain unverified.
