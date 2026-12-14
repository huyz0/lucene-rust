# Replication and recovery

A replica can return the same documents as its primary even when their files differ. What you should compare after a failover depends on whether the replica receives individual writes or completed segments.

![Document replication → Replica writer → Replica search. Segment replication → Replica engine → Replica search](../img/flow-replication.svg)

With document replication both the primary and replica apply operations through their writers. Their segment boundaries can differ while the visible documents agree. Compare logical results after refresh instead of comparing file names.

With segment replication the accelerated primary publishes segments and OpenSearch's `NRTReplicationEngine` copies them. Readers on a replica can serve those files through native search. Promotion opens a writer over the copied segments. Readers and every potential primary must support the stored formats.

## Rehearse failover in a test cluster

Index a deterministic ID range and retain an external record of acknowledged updates and deletes. Wait for the replica to catch up. Compare searches and selected IDs on each copy, then exercise a controlled relocation. Repeat after promotion and after a merge. Check shard allocation, engine counters, document counts and the latest value per ID. A count alone misses a lost update paired with an extra document.

For cross-cluster replication verify leader and follower compatibility separately. Review [engine constraints](../reference/opensearch-engine.md) and the [follower option](../guides/native-ports.md#cross-cluster-replication) before enabling extended vector formats.
