# Security CPU spike on the 5M-document OpenSearch fork

The code change lives entirely in [OpenSearch Security 3.9.0.0](https://github.com/opensearch-project/security/tree/3193d192d048a60fc8e63b3d172a7eb3dc9148a0). Apply [security.patch](security.patch) to that revision. It defaults off. The local JVM option `-Dsecurity.search_trial=511` selects all nine experiments. These are experimental switches introduced by this patch. The fork, Lucene-Rust, TLS provider and authorization configuration do not need changes for the optimizations. A temporary timing bridge let the harness rotate variants in one JVM. The plugin-only check used the original pre-spike OpenSearch jar without that bridge.

## Individual and combined results

All savings are in microseconds per top-10 search including source. Positive numbers indicate less time than the baseline. The first two columns show median paired differences for the affected method, summed across all its calls in one request and measured in 128-query blocks. The next columns show median differences for the same query run through the whole stack, with a different random variant order per query. A negative delta is a slowdown. Method spans include delegated work. Never add rows, particularly the DN and role rows.

| Mask and change | Method text | Method vector | Worker CPU text | Worker CPU vector | HTTPS text | HTTPS vector |
|---|---:|---:|---:|---:|---:|---:|
| 1 · Request DN reuse | +29.25 | +19.36 | +25.7 | +10.8 | +27.8 | +11.7 |
| 2 · Plain username fast path | +35.77 | +34.95 | +28.6 | +27.7 | +31.9 | +29.6 |
| 4 · Header snapshot | +2.25 | +1.96 | +0.3 | +4.5 | -0.9 | +0.4 |
| 8 · Precompiled REST patterns | +3.78 | +5.01 | -1.5 | +3.1 | +1.9 | +3.4 |
| 16 · Wildcard iteration | +6.92 | +7.30 | +3.4 | +5.6 | +1.4 | +3.9 |
| 32 · Request role mapping | +5.49 | -1.99 | +4.2 | -6.8 | +5.3 | -6.0 |
| 64 · Empty DLS allowlist | +7.17 | +8.44 | +6.3 | +0.9 | +6.0 | +2.6 |
| 128 · Default source serialization | +5.28 | +5.33 | +4.1 | -3.5 | +5.5 | -2.7 |
| 256 · System index reuse | +2.05 | +1.73 | +7.6 | -0.9 | +6.3 | -2.5 |
| 511 · All nine | — | — | +47.2 | +46.0 | +50.4 | +50.2 |
| 510 · All except DN reuse | — | — | +54.5 | +50.4 | +55.3 | +51.5 |

The mask is a sum of individual flags. Mask 510 skips the extra request DN cache and keeps the plain-name check. The two optimizations address the same parsing cost. Method rows for wildcard matching and mapped roles both measure the outer role mapper. The DLS header extraction span includes its own calls to getHeaders. The combined result is measured independently.

## Independent confirmation with longer blocks

Means over 12 blocks of 512 requests per configuration and workload. Server timing ends at the REST response handoff. Worker CPU and client elapsed time have different boundaries and overlap.

| Workload | Mode | Worker CPU | CPU saved | CPU wins | Server | HTTPS | Client p95 |
|---|---|---:|---:|---:|---:|---:|---:|
| fts | Baseline | 535.9 | +0.0% | 0/12 | 432.0 | 703.2 | 950.5 |
| fts | Plain username fast path | 540.9 | -0.9% | 6/12 | 415.1 | 693.8 | 974.1 |
| fts | All except DN reuse | 504.8 | +5.8% | 8/12 | 390.3 | 655.7 | 897.6 |
| fts | All nine | 491.8 | +8.2% | 10/12 | 373.4 | 639.5 | 859.6 |
| vec | Baseline | 1286.1 | +0.0% | 0/12 | 1164.0 | 1486.2 | 1997.3 |
| vec | Plain username fast path | 1303.7 | -1.4% | 5/12 | 1176.6 | 1499.0 | 1901.8 |
| vec | All except DN reuse | 1273.5 | +1.0% | 7/12 | 1148.7 | 1478.9 | 1985.2 |
| vec | All nine | 1208.2 | +6.1% | 11/12 | 1087.1 | 1389.0 | 1741.9 |

## What was exercised

- An ordinary admin username led to six attempts to parse an LDAP distinguished name per search. The request-local check caches only exact name membership for the same AdminDNs instance. The injected-user check still runs. Alone it avoided five parses on text and four on vector. A nonempty LDAP name needs an equals sign, so the fast path avoided all six for this user. Empty names and strings with an equals sign still go through the JDK parser.
- Each request reused the normalized case-insensitive Netty header map five times. The snapshot is read-only. Header mutation by custom authenticators needs compatibility review. The two REST route checks reused compiled slash patterns with the original matching semantics.
- The wildcard variant replaces stream traversal with iteration. It retains the existing matchers. The plugin already caches the DLS/FLS context. The privilege variant reuses only an immutable role set for the identical user, caller and compiled mapping generation in ThreadContext. It does not cache final authorization decisions. It avoids reverse DNS mode, retains injected-role validation and creates a fresh action-specific evaluation context. This fired once on text and zero times on vector. The vector timing for role reuse is a noise control.
- With an empty DLS request-header allowlist the original code already skipped JSON serialization. The spike skips the redundant scan and still publishes an empty list. Nonempty configured allowlists keep the existing validation and serialization. A separate change reuses only the serialized source-field descriptor for the exact shared-empty-array, fetch-enabled case. The wire header is still sent. Neither change removes DLS, FLS or masking.
- System-index membership is resolved once inside the evaluation and reused for the regular-index and cache checks. There is no cross-request index cache.

## Measurement and limitations

One local secured OpenSearch 3.9.0 fork node, baseline acceleration binaries, one primary and one searchable segment with 5,000,000 live documents per index, no replicas, one persistent HTTPS client using demo Basic authentication. Term queries and 128-dimensional k-NN used the earlier seeds, size 10 and request cache disabled. No response-buffer experiments were active. This measures a warmed single-user workload. TLS, policy complexity, authentication providers and production concurrency can alter the results.

The first sweep rotated 12 modes in ten blocks of 256 requests each. Long outliers and JVM/host drift made individual latency estimates unstable. The four-mode confirmation used reversed adjacent block orders. The tighter pass shuffled all 12 modes for each query, 512 queries repeated three times per workload. The median of paired differences describes a typical effect. It is not a difference of means. The paired CSV also gives raw means, p50, p95, a 10% trimmed mean difference and approximate median order-statistic bounds (lo and hi). Those bounds assume independent observations, so treat them as descriptive with repeated queries and shared JVM state. Worker CPU uses Linux schedstat deltas for search and transport worker thread IDs. Very small changes are hard to separate from noise. The instrumented method pass uses eight blocks of 128 requests each and includes timer overhead and possible waits. Per-method counters were read separately from end-to-end latency tests.


## Validation and reproduction

Each configuration matched 200 parsed responses from the original secured node (timing fields ignored). Coverage included paging, source filters, source disabled, pretty output and filter_path. Each also passed a separate mixed-size fixture with alternating admin and restricted searches, DLS, FLS, masking, and an expected 403 on an unrelated index. The plugin-only build with mask 511 repeated those checks with the pre-existing fork jar, without the mode bridge. The number 0 in that particular validation log is the unused test-controller value, not the static JVM mask. 5,017 DN inputs matched the JDK-based reference, including exception types for malformed input. The fixture checks returned hits and restrictions, not k-NN recall. Full Gradle checks, multi-node propagation, concurrent policy changes, custom authenticators, impersonation, and nonempty DLS request-header allowlists were not tested. Treat this as a spike.

See [paired results](paired.csv), [block results](blocks.csv) and [method results](methods.csv).

The live drivers are specific to the disposable workspace. They expect a prepared instrumented node, original jar backups, keys for probe offsets, the two indexes, test credentials and the patched source checkout. Those dependencies and private files are excluded. The switch bridge and timers are benchmark-only. For an independent plugin build apply the patch to tag 3.9.0.0, then use the plugin's normal build and test process. No patched binary is deployed.
