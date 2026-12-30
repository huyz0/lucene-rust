# Get started

Install the plugin on every node of an OpenSearch 3.9.0 cluster, then check that searches are served natively.

## Requirements

| | |
|---|---|
| OpenSearch | **3.9.0** exactly (a plugin must match its node's version) |
| JDK | the one OpenSearch 3.9.0 bundles (25) |
| Platform | Linux x86_64 or aarch64, glibc 2.34 or newer. No Windows or macOS. CPU: x86-64-v3 (Haswell, Zen 1 or newer); on aarch64, Armv8.2 with dotprod (Neoverse N1: Graviton 2 or newer, Ampere Altra, Axion). Graviton 1 and Cortex-A72 boards are not supported |
| Storage | a local file system, remote-backed storage, or searchable snapshots |
| Other plugins | none that registers a `QueryPhaseSearcher`; `neural-search` does, and this plugin serves its APIs itself |

## 1. Get the plugin zip

There is no published release yet, so there is no zip to download. Build it from a checkout of the
repository ([Build from source](building.md) lists the tools):

```sh
scripts/lr build
ls opensearch-plugin/build/distributions/accelerated-search-*.zip
```

The zip is named `accelerated-search-<version>.zip` and carries the native library for the platform it
was built on, so build it on the platform your nodes run.

## 2. Install it on every node

```sh
bin/opensearch-plugin install file:///path/to/lucene-rust/opensearch-plugin/build/distributions/accelerated-search-<version>.zip
echo '--enable-native-access=ALL-UNNAMED' > config/jvm.options.d/accelerated-search.options
```

Restart the node (a rolling restart for a running cluster). At startup the node loads the native
library and checks its version; a missing library or a platform mismatch stops the node with one
line naming the file.

Installing the plugin leaves existing data in place. After restart, eligible searches can run natively.
By default, a shard uses the accelerated writer when it opens if the configuration and mapping
allow it. An index that inherits this default can use the standard writer when needed. Check
[writer settings](settings.md) before explicitly selecting an engine.

## 3. Check that it works

```
GET /_plugins/accelerated/stats
```

Each search is counted as served natively (`accelerated_queries`) or as sent back to OpenSearch
under a named reason. Run your real traffic for an hour and take two readings. The difference is your
workload's mix. `scripts/fallback-report.py` turns every node's counters into
shares by reason.

## Switching things off

| To… | Set |
|---|---|
| stop native search on one index | `index.search.accelerated: false` |
| keep OpenSearch's engine for new indices on a node | `indices.engine.accelerated.default: false` |
| roll a node back to OpenSearch's engine entirely | `indices.engine.accelerated.node_enabled: false` |

Full install, upgrade and rollback procedures, failure signatures and memory sizing are in
[Operating it](reference/operations.md).

If a request ran on the standard path, [identify which part ran where](learn/learn-eligible.md).
