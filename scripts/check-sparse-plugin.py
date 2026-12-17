#!/usr/bin/env python3
"""neural_sparse through the accelerated-search plugin against stock neural-search.

Starts two nodes of the pinned OpenSearch image: one with the lucene-rust
plugin (built by scripts/verify-opensearch.sh's steps; neural-search removed,
the two cannot share a node) and a stock one, which bundles neural-search.
Both get the same `index.sparse` indexes, written in two flushed segments,
with the documents scripts/gen-seismic-fixture.py generates, and answer the
same queries. The plugin node holds each index twice: written by the Rust
engine, and (`<index>-os`) by OpenSearch's own engine through the plugin's
codec, which must cluster the segments just as the Rust writer does.

  exact      clusters never pruned (`n_postings` past every posting list,
             whole summaries, a huge heap factor): every document sharing a
             walked token is scored, so both nodes must return the same hits
             with the same scores, filtered or not.
  merged     as exact, force-merged into one segment: the merge clusters it.
  fallback   `approximate_threshold` past the segment size: every segment runs
             the sum of linear FeatureField queries; same hits and scores.
  features   neural_sparse on a `rank_features` field; same hits and scores.
  approx     the fixture's parameters. Clusters come from random centres,
             which the two writers draw differently, so the hits may differ:
             the check is that the plugin's top 10 overlap stock's by at least
             MIN_RECALL on average, and that every query ran in Rust.

  scripts/check-sparse-plugin.py [--keep]

Needs the plugin zip in opensearch-plugin/build/distributions
(`gradle -p opensearch-plugin bundlePlugin`).
"""
import glob, importlib.util, json, os, shutil, subprocess, sys, time, urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "opensearch-plugin", "e2e"))
import nodectl  # noqa: E402  (nodes are plain processes, no Docker)
VERSION = "3.9.0"
OURS, STOCK = ("sparse-check-rust", 19211), ("sparse-check-stock", 19212)
MIN_RECALL = 0.8

spec = importlib.util.spec_from_file_location("fixture", os.path.join(ROOT, "scripts", "gen-seismic-fixture.py"))
fixture = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixture)

EXACT = {"approximate_threshold": 100, "n_postings": 100000, "cluster_ratio": 0.1, "summary_prune_ratio": 1.0}
FALLBACK = {"approximate_threshold": 100000}


def req(port, method, path, body=None, ndjson=False, timeout=120):
    data = None
    if body is not None:
        data = body.encode() if ndjson else json.dumps(body).encode()
    r = urllib.request.Request(f"http://localhost:{port}{path}", data=data, method=method,
                               headers={"Content-Type": "application/x-ndjson" if ndjson else "application/json"})
    try:
        with urllib.request.urlopen(r, timeout=timeout) as resp:
            return json.loads(resp.read() or b"null")
    except urllib.error.HTTPError as e:
        raise RuntimeError(f"{method} {path}: {e.code} {e.read().decode()[:2000]}") from None


def start(name, port, image, env=()):
    """Start node NAME on a nodectl variant (`plugin`, or `stock`: OpenSearch as shipped)."""
    nodectl.run(name, image, port, settings=[e for e in env if "." in e.split("=")[0]],
                env=[e for e in env if "." not in e.split("=")[0]], wait=False)


def wait(port):
    for _ in range(150):
        try:
            if req(port, "GET", "/_cluster/health")["status"] in ("green", "yellow"):
                return
        except Exception:
            pass
        time.sleep(2)
    sys.exit(f"node on {port} did not start")


def create(port, index, params, docs, rust, merge=False):
    settings = {"index.sparse": True, "number_of_shards": 1, "number_of_replicas": 0, "refresh_interval": -1}
    if rust is not None:
        settings["index.engine.accelerated"] = rust
    mapping = {"properties": {"tag": {"type": "keyword"}, "feat": {"type": "rank_features"},
               "emb": {"type": "sparse_vector", "method": {"name": "seismic", "parameters": params}}}}
    req(port, "PUT", f"/{index}", {"settings": settings, "mappings": mapping})
    half = len(docs) // 2
    for part in (docs[:half], docs[half:]):
        lines = []
        for d in part:
            lines.append(json.dumps({"index": {"_index": index, "_id": d["_id"]}}))
            lines.append(json.dumps({"tag": d["tag"], "emb": d["emb"], "feat": d["emb"]}))
        r = req(port, "POST", "/_bulk", "\n".join(lines) + "\n", ndjson=True)
        assert not r["errors"], json.dumps(r)[:2000]
        req(port, "POST", f"/{index}/_flush")
    if merge:
        req(port, "POST", f"/{index}/_forcemerge?max_num_segments=1")
    req(port, "POST", f"/{index}/_refresh")
    segs = req(port, "GET", f"/{index}/_segments")["indices"][index]["shards"]["0"][0]["segments"]
    return sorted(v["num_docs"] for v in segs.values() if v.get("search", True))


def search(port, index, field, tokens, mp):
    q = {"query_tokens": tokens}
    if mp is not None:
        q["method_parameters"] = mp
    r = req(port, "POST", f"/{index}/_search", {"size": 2000, "query": {"neural_sparse": {field: q}}})
    return [(h["_id"], h["_score"]) for h in r["hits"]["hits"]]


def main():
    keep = "--keep" in sys.argv
    zips = glob.glob(os.path.join(ROOT, "opensearch-plugin", "build", "distributions", "accelerated-search-*.zip"))
    if not zips:
        sys.exit("no plugin zip: run gradle -p opensearch-plugin bundlePlugin")
    image = "plugin"  # the nodectl variant: the pinned OpenSearch with the built plugin zip
    start(OURS[0], OURS[1], image)
    start(STOCK[0], STOCK[1], "stock")
    failures = []
    try:
        wait(OURS[1])
        wait(STOCK[1])
        for port in (OURS[1], STOCK[1]):
            req(port, "PUT", "/_cluster/settings", {"persistent": {"plugins.neural_search.stats_enabled": True}})
        rng = fixture.random.Random(fixture.SEED)
        docs = [{"_id": f"d{i}", "tag": "even" if i % 2 == 0 else "odd",
                 "emb": fixture.vector(rng, rng.randint(10, 60))} for i in range(fixture.DOCS)]
        queries = [fixture.vector(rng, rng.randint(5, 40)) for _ in range(12)]
        for index, params, merge in (("exact", EXACT, False), ("merged", EXACT, True),
                                     ("fallback", FALLBACK, False), ("approx", fixture.PARAMS, False)):
            ours = create(OURS[1], index, params, docs, True, merge)
            os_engine = create(OURS[1], f"{index}-os", params, docs, False, merge)
            stock = create(STOCK[1], index, params, docs, None, merge)
            print(f"{index}: segments {ours} (plugin) {os_engine} (plugin, OpenSearch engine) {stock} (stock)")
            if ours != stock or os_engine != stock:
                failures.append(f"{index}: segment sizes differ")

        before = req(OURS[1], "GET", "/_plugins/accelerated/stats")
        exact_params = [{"top_n": 1000, "k": 10, "heap_factor": 1e30},
                        {"top_n": 1000, "k": 50, "heap_factor": 1e30, "filter": {"term": {"tag": "even"}}},
                        {"top_n": 1000, "k": 3, "heap_factor": 1e30, "filter": {"term": {"tag": "odd"}}}]
        cases = [(index, "emb", mp) for index in ("exact", "merged") for mp in exact_params]
        cases += [("fallback", "emb", None), ("fallback", "emb", {"filter": {"term": {"tag": "odd"}}}),
                  ("exact", "feat", None)]
        checked = 0
        for index, field, mp in cases:
            for ours_index in (index, f"{index}-os"):
                for qi, tokens in enumerate(queries):
                    got = search(OURS[1], ours_index, field, tokens, mp)
                    want = search(STOCK[1], index, field, tokens, mp)
                    if got != want:
                        first = next((i for i, (a, b) in enumerate(zip(got, want)) if a != b), min(len(got), len(want)))
                        failures.append(f"{ours_index} {field} {mp} query {qi}: {len(got)} vs {len(want)} hits, "
                                        f"first difference at {first}: {got[first:first + 2]} vs {want[first:first + 2]}")
                    checked += 1
        print(f"same hits and scores on {checked - len([f for f in failures if 'query' in f])} of {checked} queries")

        for ours_index in ("approx", "approx-os"):
            recalls = []
            for mp in ({"top_n": 10, "k": 10, "heap_factor": 1.0}, {"top_n": 20, "k": 50, "heap_factor": 0.8}):
                for tokens in queries:
                    got = {i for i, _ in search(OURS[1], ours_index, "emb", tokens, mp)[:10]}
                    want = {i for i, _ in search(STOCK[1], "approx", "emb", tokens, mp)[:10]}
                    recalls.append(len(got & want) / max(len(want), 1))
            recall = sum(recalls) / len(recalls)
            print(f"{ours_index}: plugin's top 10 overlap stock's by {recall:.3f} on average")
            if recall < MIN_RECALL:
                failures.append(f"{ours_index}: overlap {recall:.3f} < {MIN_RECALL}")
        # The OpenSearch-engine copies go before the stats, which count the sparse_vector fields.
        for index in ("exact", "merged", "fallback", "approx"):
            req(OURS[1], "DELETE", f"/{index}-os")

        # Exercise both sides of DirectSearch's size bound. A speculative parse
        # followed by the ordinary action must count one request, just like a direct hit.
        for size in (10, 101):
            body = {"size": size, "query": {"neural_sparse": {"emb": {
                "query_tokens": queries[0], "method_parameters": exact_params[0]}}}}
            for port in (OURS[1], STOCK[1]):
                result = req(port, "POST", "/exact/_search", body)
                assert result["hits"]["hits"] and not result["_shards"]["failed"], result

        # Named: the fetch phase's matched_queries asks the neural_sparse query for a weight.
        named = {"size": 20, "query": {"bool": {"should": [
            {"neural_sparse": {"emb": {"query_tokens": queries[1], "method_parameters": exact_params[0], "_name": "s"}}},
            {"term": {"tag": {"value": "even", "_name": "t"}}}]}}}
        answers = []
        for port in (OURS[1], STOCK[1]):
            result = req(port, "POST", "/exact/_search", named)
            assert not result["_shards"]["failed"], result
            answers.append([(h["_id"], h["_score"], sorted(h.get("matched_queries", []))) for h in result["hits"]["hits"]])
        if answers[0] != answers[1]:
            failures.append(f"named neural_sparse: ours {answers[0][:3]}, stock {answers[1][:3]}")
        # The same over a realtime view: the documents are only in the writer's buffers.
        mapping = req(OURS[1], "GET", "/exact/_mapping")["exact"]["mappings"]
        req(OURS[1], "PUT", "/live", {"settings": {"index.sparse": True, "index.engine.accelerated": True,
            "index.search.realtime.enabled": True, "number_of_shards": 1, "number_of_replicas": 0,
            "refresh_interval": -1}, "mappings": mapping})
        lines = []
        for d in docs:
            lines.append(json.dumps({"index": {"_index": "live", "_id": d["_id"]}}))
            lines.append(json.dumps({"tag": d["tag"], "emb": d["emb"], "feat": d["emb"]}))
        assert not req(OURS[1], "POST", "/_bulk", "\n".join(lines) + "\n", ndjson=True)["errors"]
        result = req(OURS[1], "POST", "/live/_search", named)
        assert not result["_shards"]["failed"], result
        live = [(h["_id"], h["_score"], sorted(h.get("matched_queries", []))) for h in result["hits"]["hits"]]
        if live != answers[1]:
            failures.append(f"named neural_sparse, realtime: ours {live[:3]}, stock {answers[1][:3]}")
        req(OURS[1], "DELETE", "/live")

        # A reader reused after refresh must respect the current deletion mask.
        path = "/exact/_search"
        body["size"] = 10
        before_delete = req(STOCK[1], "POST", path, body)["hits"]["hits"]
        deleted = before_delete[0]["_id"]
        req(OURS[1], "POST", path, body)
        remaining = []
        for port in (STOCK[1], OURS[1]):
            req(port, "DELETE", f"/exact/_doc/{deleted}?refresh=true")
            result = req(port, "POST", path, body)
            hits = [(h["_id"], h["_score"]) for h in result["hits"]["hits"]]
            assert hits and not result["_shards"]["failed"] and deleted not in dict(hits), result
            remaining.append(hits)
        assert remaining[0] == remaining[1], remaining

        # neural-search's stats: the queries counted, the sparse_vector fields found (the memory
        # stats are 0 here: no JVM sparse caches).
        path = "/_plugins/_neural/stats?flat_stat_paths=true&include_individual_nodes=false"
        answers = []
        for port in (OURS[1], STOCK[1]):
            r = req(port, "GET", path)
            answers.append({k: v for sect in ("all_nodes", "info") for k, v in r.get(sect, {}).items()
                            if "sparse" in k and not k.startswith("memory.")})
        if answers[0] != answers[1]:
            failures.append(f"neural stats: ours {answers[0]}, stock {answers[1]}")
        print(f"neural stats: {answers[0]}")
        after = req(OURS[1], "GET", "/_plugins/accelerated/stats")
        ran = after["accelerated_queries"] - before["accelerated_queries"]
        fallbacks = {k: v - before.get("fallbacks", {}).get(k, 0) for k, v in after.get("fallbacks", {}).items()
                     if v != before.get("fallbacks", {}).get(k, 0)}
        print(f"plugin: {ran} shard queries in Rust, fallbacks {fallbacks}")
        if fallbacks:
            failures.append(f"queries fell back to Java: {fallbacks}")
    finally:
        if failures:
            logs = nodectl.logs(OURS[0])
            print("\n".join(l for l in logs.splitlines() if "WARN" in l or "ERROR" in l)[-5000:])
        if not keep:
            nodectl.rm(OURS[0])
            nodectl.rm(STOCK[0])
    for f in failures:
        print("FAIL:", f)
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
