#!/usr/bin/env python3
"""Paired local embedding, hybrid retrieval and cross-encoder reranking on Linux.

Uses two disposable nodectl nodes and the plugin zip. CPU includes every JVM
thread and native worker in the node process. RSS is sampled, not a high-water
mark. Report results only after comparing ranked document IDs on each query.
"""
import argparse
import hashlib
import io
import json
import math
import os
from pathlib import Path
import random
import runpy
import statistics
import threading
import time
import zipfile

baseline = runpy.run_path(str(Path(__file__).with_name("bench-neural-plugin.py")))
cn = baseline["cn"]
ml = cn.ml
names = {"stock": ("local-hybrid-stock", 19251), "accelerated": ("local-hybrid-plugin", 19252)}


def model_hashes(archive):
    """Identify the model inputs independently of ZIP timestamps and compression."""
    with zipfile.ZipFile(io.BytesIO(archive)) as bundle:
        return {name: hashlib.sha256(bundle.read(name)).hexdigest() for name in sorted(bundle.namelist())}


def prepare(node, docs, zips):
    node.ok("PUT", "/_cluster/settings", ml.SETTINGS)
    dense = cn.text_model(node, zips["tiny-bert"])
    cross = cn.deploy(node, cn.golden.CROSS, "TEXT_SIMILARITY", zips[cn.golden.CROSS], cn.CROSS_CONFIG)
    node.ok("PUT", "/_ingest/pipeline/embed", {"processors": [
        {"text_embedding": {"model_id": dense, "field_map": {"text": "emb"}}}]})
    node.ok("PUT", "/_search/pipeline/rank", {
        "phase_results_processors": [{"normalization-processor": {
            "normalization": {"technique": "min_max"}, "combination": {"technique": "arithmetic_mean"}}}],
        "response_processors": [{"rerank": {"ml_opensearch": {"model_id": cross},
                                            "context": {"document_fields": ["text"]}}}]})
    node.ok("PUT", "/bench", {"settings": {"index.knn": True, "number_of_shards": 1, "number_of_replicas": 0,
                                           "default_pipeline": "embed", "refresh_interval": -1},
                              "mappings": {"properties": {"text": {"type": "text"},
                                  "emb": {"type": "knn_vector", "dimension": 32, "method": {
                                      "name": "hnsw", "engine": "lucene", "space_type": "l2"}}}}})
    for i in range(0, len(docs), 100):
        cn.bulk(node, "bench", docs[i:i + 100])
    node.ok("POST", "/bench/_forcemerge?max_num_segments=1")
    if node.ok("GET", "/bench/_count")["count"] != len(docs):
        raise RuntimeError("incomplete corpus")
    return dense


def search(node, model, query, ef_search=None):
    vector = {"query_text": query, "model_id": model, "k": 10}
    if ef_search is not None:
        vector["method_parameters"] = {"ef_search": ef_search}
    body = {"size": 10, "query": {"hybrid": {"queries": [
        {"match": {"text": query}}, {"neural": {"emb": vector}}]}},
        "ext": {"rerank": {"query_context": {"query_text": query}}}}
    result = node.ok("POST", "/bench/_search?search_pipeline=rank", body)
    ids = [h["_id"] for h in result["hits"]["hits"]]
    if result["timed_out"] or result["_shards"]["failed"] or len(set(ids)) != 10:
        raise RuntimeError(f"incomplete results for {query!r}")
    return ids


def measure(node, model, queries, ef_search=None):
    info = next(iter(node.ok("GET", "/_nodes/_local/process")["nodes"].values()))
    proc = Path("/proc") / str(info["process"]["id"])
    ticks = os.sysconf("SC_CLK_TCK")
    page = os.sysconf("SC_PAGE_SIZE")

    def cpu():
        stats = (proc / "stat").read_text().rsplit(")", 1)[1].split()
        return (int(stats[11]) + int(stats[12])) / ticks

    def rss():
        return int((proc / "statm").read_text().split()[1]) * page

    done = threading.Event()
    samples = [rss()]

    def sample():
        while not done.wait(0.05):
            samples.append(rss())

    monitor = threading.Thread(target=sample)
    times, rankings = [], []
    monitor.start()
    try:
        start = cpu()
        for query in queries:
            t = time.perf_counter()
            rankings.append(search(node, model, query, ef_search))
            times.append((time.perf_counter() - t) * 1000)
        used = cpu() - start
    finally:
        done.set()
        monitor.join()
    samples.append(rss())
    times.sort()
    return rankings, {"requests": len(times), "p95_ms": times[math.ceil(.95 * len(times)) - 1],
                      "p99_ms": times[math.ceil(.99 * len(times)) - 1], "cpu_s_per_success": used / len(times),
                      "median_rss_bytes": statistics.median(samples), "sampled_peak_rss_bytes": max(samples)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--docs", type=int, default=4000)
    parser.add_argument("--queries", type=int, default=400)
    parser.add_argument("--rounds", type=int, default=4)
    parser.add_argument("--ef-search", type=int, help="Lucene HNSW candidate budget on both nodes")
    args = parser.parse_args()
    if args.ef_search is not None and args.ef_search < 10:
        parser.error("--ef-search must be at least k (10)")
    if args.docs < 10 or args.queries < 1 or args.rounds < 1:
        parser.error("need at least ten documents, one query and one round")
    rng = random.Random(7)
    docs = [{"_id": str(i), "text": baseline["text"](rng, rng.randint(8, 40))} for i in range(args.docs)]
    queries = [baseline["text"](rng, rng.randint(2, 6)) for _ in range(args.queries)]
    zips = {name: cn.golden.model_zip(name) for name in ("tiny-bert", cn.golden.CROSS)}
    ml.serve(zips)
    nodes = {}
    for name, port in names.values():
        if (Path(ml.nodectl.NODE_HOME) / "nodes" / name).exists():
            raise RuntimeError(f"nodectl name already in use: {name}")
    try:
        for label, (name, port) in names.items():
            nodes[label] = ml.Node(f"http://localhost:{port}")
            ml.start(name, port, "stock" if label == "stock" else "plugin")
        models = {}
        for label, node in nodes.items():
            ml.wait(node)
            models[label] = prepare(node, docs, zips)
            for q in queries[:20]:
                search(node, models[label], q, args.ef_search)
        print(json.dumps({"workload": vars(args), "concurrency": 1,
                          "inputs_sha256": hashlib.sha256(json.dumps([docs, queries]).encode()).hexdigest(),
                          "models_sha256": {k: model_hashes(v) for k, v in zips.items()}}))
        for i in range(args.rounds):
            results = {}
            for label in (list(nodes) if i % 2 == 0 else list(reversed(nodes))):
                results[label] = measure(nodes[label], models[label], queries, args.ef_search)
            mismatches = sum(a != b for a, b in zip(results["stock"][0], results["accelerated"][0]))
            if mismatches:
                raise RuntimeError(f"{mismatches}/{len(queries)} rankings differ in round {i + 1}")
            print(json.dumps({"round": i + 1, **{k: v[1] for k, v in results.items()}}), flush=True)
    finally:
        for label in nodes:
            ml.nodectl.rm(names[label][0])


if __name__ == "__main__":
    main()
