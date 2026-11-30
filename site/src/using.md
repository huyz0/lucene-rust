# OpenSearch plugin

`accelerated-search` is one way to run the [engine](engine.md): an OpenSearch 3.9.0 plugin that runs the hot paths of a shard (search, aggregations, stored-field reads, indexing and merging) on it, loaded by the node through Java's Foreign Function & Memory API. Anything it does not handle runs on OpenSearch exactly as before, so installing it never makes a request fail that worked without it, and the index files stay ordinary Lucene segments: remove the plugin and OpenSearch opens the same data.

Everything an operator needs, in the order most people read it. The plugin's settings are on [Plugin settings](settings.md); the engine's own, outside OpenSearch, on [Engine settings](engine-settings.md).

| Page | What you will find |
|---|---|
| [Get started](get-started.md) | requirements, installing the zip on every node, checking that it works, and how to switch parts of it off |
| [What the plugin runs natively](features.md) | the two halves (native search and the accelerated engine) and the highlights of each |
| [Feature matrix](reference/feature-matrix.md) | every query, request feature, aggregation and indexing feature, with what falls back and why |
| [Compatibility with stock OpenSearch](reference/compatibility.md) | what stays identical to stock, what is added, what deviates and the measured cost of each deviation |
| [Plugin settings](settings.md) | every setting the plugin adds, by feature: default, scope, what it does, when to change it, and how it differs from stock |
| [Operating it](reference/operations.md) | install, configure, watch, failure signatures, upgrading onto the plugin and rolling back |
| [Performance](performance.md) | measured results against stock on search, logs, indexing and vectors |
| [Direct search](guides/direct-search.md) | answering plain searches from the REST layer: when it applies and what it skips |
| [What replaces which stock plugin](guides/native-ports.md) | per stock plugin, what is served natively, what differs, what is opt-in and what is not provided |
