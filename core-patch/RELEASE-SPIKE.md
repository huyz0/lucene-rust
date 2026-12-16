# Ref-counted hit release for native-backed `_source`: safe design, measured (2026-12-16)

Branch `claude/project-thread-cladvy` (keep-only, on top of `claude/fetch-core-patch`): plugin `NativeSource`, core patch `core-patch/opensearch-3.9.0-release-hooks.patch` (+ the earlier fetch-visitor patch), `core-patch/bench/patch-lib.sh` (patched 3.9.0 lib/ without a Gradle build of OpenSearch), harness `count` mode, node checks in `core-patch/bench/node/`.

## Recommendation
Do not build this. The safe version works and keeps the per-hit gain, but end to end it is within noise on 1 KB docs and about -4% node CPU on 20 KB x 100 hits, and it needs a 7-file OpenSearch core patch that the plugin cannot ship. Revisit only if OpenSearch itself adds ref-counted hits (Elasticsearch did, for the same reason).

## Safe design (no JVM crash, no cross-request bytes)
- Blocks (64 KiB) are pooled and stay mapped; they are only unmapped by closing their own shared arena, so a late read throws instead of segfaulting.
- Each fill has a generation; a slice reads only while it is current, checked before and after the copy (seqlock). Early release -> `IllegalStateException` for that request, never another batch's bytes. Unit test: 1M concurrent reads under reuse, 0 mixed (fails when the second check is removed).
- Never-released slices: a weak reference per fill; a sweeper (1 s) reclaims blocks whose fill nothing reaches. Cap 1024 blocks (64 MiB), then fetch copies to heap as today.
- Release points (core patch): after RestSearchAction / scroll / msearch build their response (synchronous serialization), and after shard fetch results are sent on a `transport` channel (not `direct`, the local-node hand-off). `SearchHit.releaseSource` walks inner hits. PIT and search_after go through RestSearchAction; collapse/expand and has_child/nested inner hits sit under the outer hits.
- Not released promptly (fall back to GC reclaim, safe): filtered `_source` (the fetch source phase replaces the original), `top_hits` in aggs, internal clients (reindex, update_by_query, async search, plugins that keep a SearchResponse), stream search, CCS.

## Correctness on real nodes (patched 3.9.0, plugin)
19 request kinds (match, sort 500, source include/exclude, highlight, top_hits, nested/collapse/has_child/has_parent inner hits, get, mget, scroll, msearch, PIT + search_after, reindex, update_by_query) on 1 node and on 2 nodes (remote shard fetch over transport): responses identical to native_source off, 0 stale reads. Per-case GC check: no reclaim except filtered source (one block per shard per request). Reindex held 202 blocks (13 MB) until the next GC, then swept and trimmed to 64.

## Numbers
Harness, wall ns per hit after decode (cloud VM, interleaved, 20 rounds):
| case | plugin (#829) | safe native-backed | unsafe emulation |
|---|---|---|---|
| 1 KB hot | 454 | 289 (-36%) | 234 |
| 1 KB hot + response | 1529 | 1280 (-16%) | 1157 |
| 20 KB hot | 5096 | 1140 (-78%) | 1280 |
| 20 KB hot + response | 9243 | 6104 (-34%) | 6125 |
| 1 KB page 100 (incl. decode) | 1287 | 1100 (-15%) | |
| 1 KB random 100 (incl. decode) | 4862 | 4704 (-3%) | |

Instructions per hit, main thread, huylinux i5-13600KF P-core (N 100k vs 600k/1.1M, median of 3):
| case | plugin | safe | emulation |
|---|---|---|---|
| 1 KB hot | 3444 | 3550 (+3%) | 2235 |
| 1 KB hot + response | 7304 | 8079 | 5662 |
| 20 KB hot | 9203 | 5924 (-36%) | 3634 |
| 20 KB hot + response | 19703 | 17074 (-13%) | 15815 |
| 1 KB page 100 / random 100 | 16127 / 57924 | 15400 / 59240 | |
At 1 KB the gain is copy bandwidth and allocation (GC threads), which instruction counts on one thread do not show (`rep movsb` is one instruction). Whole-process counts were too noisy (JIT threads ~10 G per run). Raw: huylinux /tmp/rc-fetch-results (tmpfs).

End to end (1 node, 3 shards, alternating restarts, 3-4 rounds): latency 1 KB size 100/500 within +-8% noise both ways; node CPU per request 20 KB x 100 hits 7.6 vs 7.9 ms (~-4%), 1 KB x 500 not separable from noise.

## Downsides
Core patch (FieldsVisitor + SearchHit/SearchHits + 3 REST actions + SearchTransportService) carried as a fork or upstreamed; up to 64 MiB native per node held until GC on paths without a release; a future core path that reads hits after the REST listener would turn into request errors (not crashes); one more sweeper thread.
