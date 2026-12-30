# Secured search optimizations

## What ships in the plugin

The stock engine can use accelerated queries and native stored-field decoding with Security enabled. Native decoding shipped in [#937](https://github.com/zeroio/lucene-rust/pull/937). In the original four-client HTTPS comparison, median round p95 fell from 2.047 to 1.930 ms for 10 hits without source and from 2.447 to 2.170 ms for 50 hits with source. With Java fetch, the same accelerated queries measured 2.096 and 2.676 ms. Confirm native fetch counters when reproducing the comparison.

The reader optimization caches reflection accessors by Java class. Every leaf still supplies its current masking rule. A wrapped view with no hidden fields, live-doc bitsets or masks uses a fixed key scoped to its underlying reader. It remains separate from the unwrapped reader. Restricted views retain their existing keys and unsupported wrappers fall back.

## Reproducing the measurements

Use OpenSearch 3.9.0 with Security enabled, the stock writer, three primaries, no replicas and one segment per shard. The synthetic snapshot had 100,000 documents. About 2% included 512 extra numeric fields. Four clients issued warm title-term searches with a team filter, exact totals and the request cache disabled. Measure through body read before JSON decoding. Rotate build order. Compare hit order, scores, fields and visibility for admin and restricted roles before timing.

The plugin measurements used a demo admin account on one host. The full stock installation and the accelerated installation had different plugin sets. Treat these as workload-specific comparisons. Do not add the effects of separate experiments.

## Upstream follow-up

The following branches target the OpenSearch 3.9 release family. The plugin does not require them.

- [OpenSearch core](https://github.com/zeroio/OpenSearch/tree/perf/local-exact-fetch-3.9/OPTIMIZATIONS.md) tracks local ranking, exact fetch, cancellation and executor work. Evaluate the opt-in path on multiple nodes before considering defaults.
- [OpenSearch Security](https://github.com/huyz0/security/tree/perf/reader-privileges-3.9/OPTIMIZATIONS.md) tracks administrator checks, role mapping and deferred field metadata. Validate role changes, field masking and audit behavior against the upstream suites.
