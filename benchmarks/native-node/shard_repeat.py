"""Compare the nine shard collectors on separate stock and plugin copies of bench and jn.

Usage: python3 shard_repeat.py STOCK_URL PLUGIN_URL OUTPUT.json
Run on idle, single-shard nodes with identical merged indices and no replicas.
"""
import json
import os
from pathlib import Path
import sys
import time

import split

NAMES = {"terms agg with script", "scripted_metric", "matrix_stats", "auto_date_histogram 50",
         "variable_width_histogram", "sampler > terms", "diversified_sampler", "children agg", "parent agg"}


def main():
    stock, plugin, output = sys.argv[1:4]
    bn = split.bn
    bn.BASE = plugin
    samples = int(os.environ.get("REPEATS", "60"))
    shapes = [s for s in split.all_shapes() if s[1] in NAMES]
    if samples < 1 or len(shapes) != len(NAMES) or {s[1] for s in shapes} != NAMES:
        raise RuntimeError("expected all nine shapes and a positive sample count")
    for url in [stock, plugin]:
        for index, docs in [("bench", 1_000_000), ("jn", 1_333_332)]:
            segments = bn.bh.req(url, "GET", f"/_cat/segments/{index}?format=json")
            if len(segments) != 1 or int(segments[0]["docs.count"]) != docs or int(segments[0]["docs.deleted"]):
                raise RuntimeError(f"unexpected {index} segments on {url}")
    results = {}
    for _, name, index, body, params in shapes:
        path = f"/{index}/_search?request_cache=false{params}"

        def request(url):
            response = bn.bh.req(url, "POST", path, body)
            if response["timed_out"] or response["_shards"]["successful"] != 1 or response["_shards"]["failed"]:
                raise RuntimeError(f"{name}: incomplete response")
            return response["hits"], response["aggregations"]

        reference = request(stock)
        warm = bn.bh.warm(lambda: (request(stock), request(plugin)), 5, 3.0)
        before = split.pstats()
        if not before or "opensearch_collector_queries" not in bn.req("GET", "/_plugins/accelerated/stats"):
            raise RuntimeError("collector counters unavailable")
        wall = {"stock": [], "plugin": []}
        nodes = [("stock", stock), ("plugin", plugin)]
        for i in range(samples):
            for label, url in (nodes if i % 2 == 0 else reversed(nodes)):
                start = time.perf_counter()
                result = request(url)
                wall[label].append((time.perf_counter() - start) * 1000)
                if result != reference:
                    raise RuntimeError(f"{name}: {label} answer changed or differs from stock on pair {i}")
        after = split.pstats()
        counts = {k: after[k] - before[k] for k in ("nat_n", "collector_n", "fb_n")}
        if counts != {"nat_n": samples, "collector_n": 0, "fb_n": 0}:
            raise RuntimeError(f"{name}: expected only native collection, got {counts}")
        summary = {label: bn.bh.summarize(values) for label, values in wall.items()}
        results[name] = dict(summary=summary, counts=counts, warmups=warm, samples=wall, reference=reference)
        print(name, summary, counts, flush=True)
        Path(output).write_text(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
