# Replication and recovery

Document replication behaves as in stock: primary and replica both apply operations through their writers, segment boundaries can differ, and the visible documents agree. Compare results, not file names.

With segment replication the accelerated primary publishes segments and OpenSearch's `NRTReplicationEngine` copies them. A replica serves those files through native search, and promotion opens a writer over the copied segments. Every node that can become primary must therefore support the stored formats, which matters for extended vector and adaptive doc-value files.

For cross-cluster replication, leader and follower must be compatible with each other; see the [engine constraints](../reference/opensearch-engine.md) and the [follower option](../guides/native-ports.md#cross-cluster-replication) before enabling extended vector formats.
