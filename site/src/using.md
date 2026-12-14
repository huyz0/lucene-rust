# OpenSearch plugin

`accelerated-search` runs search, aggregations, stored-field reads, indexing and merging inside OpenSearch 3.9.0. The Java plugin loads the [native engine](engine.md) through the Foreign Function & Memory API.

An unsupported query can still run through standard OpenSearch. The plugin records a fallback reason, which helps you [identify the execution path](learn/learn-eligible.md). File compatibility is a separate decision. Before removing the plugin, [check stored formats and mappings](learn/migration.md), especially extended vector fields and adaptive doc values.

[Install the plugin](get-started.md) and [operate it](reference/operations.md). The plugin's settings are on [Plugin settings](settings.md). The engine's own settings, outside OpenSearch, are on [Engine settings](engine-settings.md).

| Page | What you will find |
|---|---|
| [Get started](get-started.md) | requirements, installing the zip on every node, checking that it works, and how to switch parts of it off |
| [What the plugin runs natively](features.md) | the two halves (native search and the accelerated engine) and the highlights of each |
| [Feature matrix](reference/feature-matrix.md) | every query, request feature, aggregation and indexing feature, with what falls back and why |
| [Running beside stock OpenSearch](guides/stock-compatibility.md) | dropping the plugin into a stock cluster, mixed stock and plugin clusters, faiss across node types, and the known gaps |
| [Compatibility with stock OpenSearch](reference/compatibility.md) | what stays identical to stock, what is added, what deviates and the measured cost of each deviation |
| [Plugin settings](settings.md) | every setting the plugin adds, by feature: default, scope, what it does, when to change it, and how it differs from stock |
| [Operating it](reference/operations.md) | install, configure, watch, failure signatures, upgrading onto the plugin and rolling back |
| [Performance](performance.md) | measured results against stock on search, logs, indexing and vectors |
| [Direct search](guides/direct-search.md) | answering plain searches from the REST layer: when it applies and what it skips |
| [Replication and recovery](learn/replication.md) | document and segment replication, and what a promoted replica must be able to read |
| [What replaces which stock plugin](guides/native-ports.md) | per stock plugin, what is served natively, what differs, what is opt-in and what is not provided |
