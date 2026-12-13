# Choose the setting scope

Start with the behaviour you want to change. A parameter on a vector mapping cannot substitute for a setting on the node that reads it.

| Decision | Scope | How to verify |
|---|---|---|
| Native library features | Build or process | Check [engine build features](../engine-settings.md#build-features) |
| Shared cache size | Node | Inspect node configuration and cache stats |
| Realtime search or segment partitioning | Index creation | Inspect index settings before sending data |
| Candidate code | Vector field mapping | Check the resolved engine, method and parameters |
| Recall target | Dynamic index setting | Check `knn_recall` after representative queries |
| Probe count or graph search depth | Query | Inspect `method_parameters` and compare with the omitted case |

```http
GET /manual-lab/_settings?include_defaults=true
```

```http
GET /manual-lab/_mapping
```

Compare explicit settings with inherited defaults. A setting can be accepted while old segments still carry their original encoding. Use a fresh test index when evaluating write-time changes. Check the [compatibility plan](migration.md) before using optional formats.

The [plugin settings](../settings.md) apply inside OpenSearch. Environment variables and library features are documented separately under [engine settings](../engine-settings.md).
