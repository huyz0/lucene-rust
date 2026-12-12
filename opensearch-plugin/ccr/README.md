# Cross-cluster replication with followers on the accelerated engine

Both clusters need the official CCR plugin. A fully stock OpenSearch 3.9.0
follower can follow an accelerated leader whose index inherits the node default
and uses stock-compatible mappings, settings, and segments. Leave
`index.engine.accelerated` unset for this setup. Stock CCR 3.9.0.0 can replay
documents for an index with that explicit setting, but metadata sync on a fully
stock follower fails when it encounters the unknown setting.

To write accelerated segments on a follower, install accelerated-search on both
clusters. For `extended` k-NN fields, accelerated-search must own the vector
mapping on both sides, so remove the bundled stock k-NN plugin from those nodes.

1. Set `index.engine.accelerated: true` explicitly when creating the leader index.
2. Set `indices.engine.accelerated.ccr_followers: true` in `opensearch.yml` on
   every follower node and restart those nodes.
3. Start replication through the normal CCR API.

The setting defaults to `false`. With stock CCR and the setting off, CCR
serves every follower with its Java engine. Even with the setting on, an index
whose leader inherits the engine default or explicitly disables acceleration
keeps CCR's Java engine. The stock integration uses OpenSearch 3.9.0's
`IndexModule.indexerFactory` field, the same field accelerated-search uses for
segment replication. The accelerated follower keeps the leader's sequence
numbers and leaves gaps for the leader to resolve. Replay accounts for its
buffer usage without refusing writes through the local indexing-buffer breaker.
Followers with `index.seq_no.index_options: doc_values_only` require the
accelerated follower engine on reopen because Java needs sequence-number points
for history queries.

Run `e2e/verify_ccr_follower.py` against a leader on :9200/:9300 and a follower
on :9201. It checks that the follower used the expected engine, caught up with
the leader, and took a write after stopping replication. Run it with
`MODE=replication` and the follower opt-in off to check Java followers.
`scripts/soak.sh run ccr` exercises the official plugin across follower
promotion, restarts, and pause/resume.

The earlier delegate mode is still available. Build the custom CCR plugin with
`build.sh` and set `plugins.replication.follower.engine: delegate` on the
follower nodes to use it. Choose one follower mode per node.
