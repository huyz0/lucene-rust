#!/usr/bin/env python3
"""Differential native sparse check with the bundled stock plugin and accelerated-search."""
import json
import os
import statistics
import sys
import time
from pathlib import Path
import runpy
import tempfile

suite = runpy.run_path(str(Path(__file__).with_name("check-sparse-plugin.py")))
nodes, req = suite["nodectl"], suite["req"]
PLUGIN, STOCK = ("nsparse-accelerated", 19211), ("nsparse-standard", 19212)
ENABLE = "plugins.neural_search.sparse.native_engine_enabled"
LAYOUTS = {"exact": (1000, "shared"), "shared": (100, "shared"), "inline": (100, "per_block")}


def mapping(index):
    threshold, layout = LAYOUTS[index]
    settings = {"index.sparse": True, "number_of_shards": 1, "number_of_replicas": 0, "refresh_interval": -1}
    params = {"approximate_threshold": threshold, "forward_index": layout, "n_postings": 150,
              "cluster_ratio": 0.007, "summary_prune_ratio": 1.0, "clustering_batch_size": 2}
    method = {"name": "seismic", "engine": "native", "parameters": params}
    field = {"type": "sparse_vector", "method": method}
    return {"settings": settings, "mappings": {"properties": {"emb": field, "x_emb": field, "tag": {"type": "keyword"}}}}


def enable(port, value):
    req(port, "PUT", "/_cluster/settings", {"persistent": {ENABLE: value}})


def rejected(port, method, path, body):
    try:
        req(port, method, path, body)
    except RuntimeError as exc:
        if "native sparse engine is disabled" in str(exc):
            return str(exc).split(": ", 1)[1].split()[0]
        raise
    raise AssertionError((port, path, "native engine unexpectedly accepted"))


def populate(port, index):
    req(port, "PUT", "/" + index, mapping(index))
    for start in (0, 121):
        lines = []
        for i in range(start, start + 121):
            doc = {"tag": str(i % 7)}
            if i % 11:
                doc["emb"] = {"0": 0.125 + i / 100, str(1 + i % 6): 0.5 + i / 128}
                doc["x_emb"] = {"0": 2.85 - i / 100, "9": 0.25}
            lines.extend([json.dumps({"index": {"_id": str(i)}}), json.dumps(doc)])
        result = req(port, "POST", f"/{index}/_bulk", "\n".join(lines) + "\n", ndjson=True)
        if result["errors"]:
            raise AssertionError(result["items"][:3])
        shards = req(port, "POST", f"/{index}/_flush")["_shards"]
        if shards["failed"]:
            raise AssertionError(shards)
    req(port, "POST", f"/{index}/_refresh")


def query(field="emb", tokens=None, tag=None):
    params = {"k": 10, "top_n": 10, "heap_factor": 1.0}
    if tag is not None:
        params["filter"] = {"term": {"tag": str(tag)}}
    return {"size": 10, "query": {"neural_sparse": {field: {
        "query_tokens": tokens or {"0": 1.5}, "method_parameters": params}}}}


RAW_IDS = ("0", "32768", "32767", "65535")


def raw_tokens(port):
    req(port, "PUT", "/raw", mapping("exact"))
    for token in RAW_IDS:
        req(port, "PUT", f"/raw/_doc/{token}", {"emb": {token: 1.0}})
    req(port, "POST", "/raw/_flush")
    req(port, "POST", "/raw/_refresh")


def compare(ports, stage):
    count = 0
    for token in RAW_IDS:
        for port in ports:
            reply = req(port, "POST", "/raw/_search", query(tokens={token: 1.0}))
            hits = [(h["_id"], h["_score"]) for h in reply["hits"]["hits"]]
            # SparseAnnQueryBuilder.preprocessQueryTokens folds IDs before constructing
            # the raw query map. The native index itself stores the original 16 bits.
            if reply["_shards"]["failed"] or hits != [(str(int(token) % 32768), 1.0)]:
                raise AssertionError((stage, token, port, hits))
        count += 1
    for index in LAYOUTS:
        for body in [query(), query("x_emb"), query(tokens={"0": 4.25, "2": 0.5}), query(tag=2)]:
            hits = []
            for port in ports:
                reply = req(port, "POST", f"/{index}/_search", body)
                if reply["_shards"]["failed"] or len(reply["hits"]["hits"]) != 10:
                    raise AssertionError((index, port, body, reply))
                hits.append([(hit["_id"], hit["_score"]) for hit in reply["hits"]["hits"]])
            if hits[0] != hits[1]:
                raise AssertionError((stage, index, body, hits))
            count += 1
    print(f"{stage}: {count} matching results", flush=True)

def launch(name, port, variant, data=None):
    options = []
    if variant == "stock":
        plugins = Path(nodes.dist("stock")) / "plugins"
        native = ":".join(str(plugins / module / "lib") for module in ("opensearch-knn", "opensearch-neural-search"))
        options = ["-Djava.library.path=" + native]
    nodes.run(name, variant, port, data=data, java_opts=options)
    if data:
        health = req(port, "GET", "/_cluster/health?wait_for_status=yellow&timeout=90s")
        if health["timed_out"]:
            raise AssertionError(health)


def measure(port, index, reference):
    proc = Path("/proc") / str(next(iter(req(port, "GET", "/_nodes/_local/process")["nodes"].values()))["process"]["id"])
    ticks, page = os.sysconf("SC_CLK_TCK"), os.sysconf("SC_PAGE_SIZE")

    def cpu():
        stats = (proc / "stat").read_text().rsplit(")", 1)[1].split()
        return (int(stats[11]) + int(stats[12])) / ticks

    timings, samples = [], []
    for i in range(120):
        if i == 20:
            before = cpu()
        start = time.perf_counter()
        response = req(port, "POST", f"/{index}/_search?request_cache=false", query())
        elapsed = (time.perf_counter() - start) * 1000
        if (response["_shards"]["failed"] or response["timed_out"]
                or [(h["_id"], h["_score"]) for h in response["hits"]["hits"]] != reference):
            raise AssertionError(response)
        if i >= 20:
            timings.append(elapsed)
            samples.append(int((proc / "statm").read_text().split()[1]) * page)
    return {"p95_ms": sorted(timings)[94], "cpu_ms_per_request": 10 * (cpu() - before),
            "median_rss_bytes": statistics.median(samples), "requests": len(timings)}


def benchmark():
    for index in LAYOUTS:
        results = req(STOCK[1], "POST", f"/{index}/_search", query())["hits"]["hits"]
        reference = [(hit["_id"], hit["_score"]) for hit in results]
        assert len(reference) == 10
        for name, port in [STOCK, PLUGIN, PLUGIN, STOCK]:
            print(json.dumps(dict(index=index, node=name, **measure(port, index, reference))), flush=True)


def run(root):
    ports = (PLUGIN[1], STOCK[1])
    try:
        launch(*PLUGIN, "plugin", str(root / "a"))
        launch(*STOCK, "stock", str(root / "b"))
        disabled = [rejected(port, "PUT", "/disabled", mapping("exact")) for port in ports]
        assert disabled[0] == disabled[1], disabled
        for port in ports:
            enable(port, True)
            raw_tokens(port)
            for index in LAYOUTS:
                populate(port, index)
        compare(ports, "flushed")
        if "--benchmark" in sys.argv:
            benchmark()
        for port in ports:
            for index in LAYOUTS:
                req(port, "DELETE", f"/{index}/_doc/241?refresh=true")
        compare(ports, "deleted")
        for port in ports:
            for index in LAYOUTS:
                shards = req(port, "POST", f"/{index}/_forcemerge?max_num_segments=1")["_shards"]
                if shards["failed"]:
                    raise AssertionError(shards)
                req(port, "POST", f"/{index}/_refresh")
        compare(ports, "merged")
        statuses = []
        for port in ports:
            enable(port, False)
            statuses.append((rejected(port, "POST", "/inline/_search", query()),
                             rejected(port, "PUT", "/shared/_doc/999", {"emb": {"1": 0.5}})))
            enable(port, True)
        assert statuses[0] == statuses[1], statuses
        print("disabled mapping, query, write", disabled, statuses, flush=True)
        for stage, variants in [("cross-read", ("stock", "plugin")), ("rollback", ("plugin", "stock"))]:
            for (name, port), variant in zip((PLUGIN, STOCK), variants):
                data = nodes.data_dir(name)
                nodes.stop(name)
                nodes.rm(name)
                launch(name, port, variant, data)
            compare(ports, stage)
    finally:
        for name, _ in (PLUGIN, STOCK):
            nodes.rm(name)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="native-sparse-") as tmp:
        run(Path(tmp))
