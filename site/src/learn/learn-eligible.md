# Identify the execution path

You enabled the accelerated engine, yet the stats still show some searches falling back to standard execution. To understand why, trace a request through the three decisions below.

![REST → Shard path → Collect and fetch](../img/flow-learn-eligible.svg)

The engine that writes a shard, the search implementation for one request and the REST shortcut are three separate choices. Check which counter changed before adjusting the writer settings.

| Layer | Question | Evidence |
|---|---|---|
| Engine | Who owns the shard? | `engines` counts in plugin stats and index settings |
| Query and fetch | Which work ran natively? | Changes in `accelerated_queries`, `accelerated_fetches` and `fallbacks` |
| Direct search | Could the request bypass the ordinary search action? | [Eligibility conditions](../guides/direct-search.md) and node configuration |

## Isolate a shape

Use a quiet test node. Read the counters, run a single simple term lookup, read them again, then change only the requested feature. Compare full source with source disabled. Repeat with the same user and routing. The security plugin rules out direct search but eligible shard work can still run natively.

Consult [supported query combinations](../reference/accelerated-queries.md) when adding a rescore, join, script or highlighter. A fallback reason explains eligibility. An increment in `accelerated_errors` calls for investigating a failed attempt. See [diagnostic steps](diagnostics.md).
