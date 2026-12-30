#!/usr/bin/env python3
"""The k-NN part of the capture: the OpenSearch Benchmark `vectorsearch` workload's index
shapes and query kinds over seeded random vectors.

The workload's own corpora are multi-gigabyte HDF5 files of 768-dimension Cohere embeddings, so
this builds 20,000 clustered 128-dimension vectors instead and sends the workload's operation
kinds against them: top-k (k 100) on Faiss-compatible HNSW (float; the plugin refuses Faiss's `sq` encoder)
and Lucene HNSW (float and int8 scalar quantized), radial search by max distance and by min
score, k-NN with an efficient filter on attribute fields, and nested k-NN.

  python3 vectors.py CAPTURE_FILE [--base URL] [--docs N]
"""

import argparse
import json
import random
import sys

from capture import http, marker

DIM = 128


def vectors(n, seed):
    rng = random.Random(seed)
    centres = [[rng.gauss(0, 1) for _ in range(DIM)] for _ in range(32)]
    for _ in range(n):
        c = centres[rng.randrange(len(centres))]
        yield [round(x + rng.gauss(0, 0.3), 4) for x in c]


def method(engine, encoder=None):
    m = {"name": "hnsw", "space_type": "l2", "engine": engine, "parameters": {"m": 16, "ef_construction": 100}}
    if encoder:
        m["parameters"]["encoder"] = encoder
    return m


INDICES = {
    "faiss_fp32_index": method("faiss"),
    "lucene_fp32_index": method("lucene"),
    "lucene_sq_index": method("lucene", {"name": "sq", "parameters": {"bits": 7}}),
}


def create(base, name, props):
    http(base, "DELETE", "/" + name)
    body = {"settings": {"index.knn": True, "index.number_of_shards": 1, "index.number_of_replicas": 0,
                         "index.refresh_interval": "-1", "index.engine.accelerated": True,
                         "index.requests.cache.enable": False},
            "mappings": {"dynamic": "strict", "properties": props}}
    st, r = http(base, "PUT", "/" + name, body)
    if st != 200:
        sys.exit(f"creating {name}: {st} {json.dumps(r)[:400]}")


def bulk(base, name, docs):
    lines = []
    for i, d in enumerate(docs):
        lines.append(json.dumps({"index": {"_index": name, "_id": str(i)}}))
        lines.append(json.dumps(d))
        if len(lines) >= 2000:
            send(base, lines)
            lines = []
    if lines:
        send(base, lines)
    for path in (f"/{name}/_refresh", f"/{name}/_forcemerge?max_num_segments=1", f"/{name}/_refresh"):
        http(base, "POST", path)


def send(base, lines):
    st, r = http(base, "POST", "/_bulk", ("\n".join(lines) + "\n").encode(), ndjson=True)
    if st != 200 or r.get("errors"):
        sys.exit(f"bulk: {st} {json.dumps(r)[:300]}")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("capture")
    ap.add_argument("--base", default="http://localhost:9250")
    ap.add_argument("--docs", type=int, default=20_000)
    a = ap.parse_args()
    base = a.base
    rng = random.Random(7)
    # Queries come from the same clusters as the documents (the last three drawn).
    drawn = list(vectors(a.docs + 3, 1))
    corpus, queries = drawn[:-3], drawn[-3:]
    for name, m in INDICES.items():
        create(base, name, {"target_field": {"type": "knn_vector", "dimension": DIM, "method": m}})
        bulk(base, name, ({"target_field": v} for v in corpus))
    attrs = ["red", "blue", "green", "yellow"]
    create(base, "faiss_filter_index", {
        "target_field": {"type": "knn_vector", "dimension": DIM, "method": INDICES["faiss_fp32_index"]},
        "color": {"type": "keyword"}, "taste": {"type": "keyword"}, "age": {"type": "integer"}})
    bulk(base, "faiss_filter_index", ({"target_field": v, "color": rng.choice(attrs), "taste": rng.choice(["sweet", "salty"]),
                                       "age": rng.randrange(100)} for v in corpus))
    create(base, "faiss_nested_index", {"nested_field": {"type": "nested", "properties": {
        "nested_vector": {"type": "knn_vector", "dimension": DIM, "method": INDICES["faiss_fp32_index"]}}}})
    bulk(base, "faiss_nested_index", ({"nested_field": [{"nested_vector": v} for v in corpus[i:i + 4]]}
                                      for i in range(0, len(corpus), 4)))

    ops = []
    for name in INDICES:
        short = name.removesuffix("_index").replace("_", "-")
        ops.append((f"prod-queries-{short}", name, lambda q: {"size": 100, "query": {"knn": {"target_field": {"vector": q, "k": 100}}}}))
    for name in ("faiss_fp32_index", "lucene_fp32_index"):
        short = name.split("_")[0]
        ops.append((f"radial-queries-{short}-max-distance", name,
                    lambda q: {"size": 1000, "query": {"knn": {"target_field": {"vector": q, "max_distance": 23.0}}}}))
        ops.append((f"radial-queries-{short}-min-score", name,
                    lambda q: {"size": 1000, "query": {"knn": {"target_field": {"vector": q, "min_score": 0.042}}}}))
    ops.append(("filtered-queries-faiss-attributes", "faiss_filter_index", lambda q: {"size": 100, "query": {"knn": {"target_field": {
        "vector": q, "k": 100, "filter": {"bool": {"filter": [{"term": {"color": "red"}}, {"range": {"age": {"gte": 20, "lte": 60}}}]}}}}}}))
    ops.append(("filtered-queries-faiss-restrictive", "faiss_filter_index", lambda q: {"size": 100, "query": {"knn": {"target_field": {
        "vector": q, "k": 100, "filter": {"bool": {"filter": [{"term": {"color": "red"}}, {"term": {"taste": "salty"}},
                                                             {"range": {"age": {"lt": 5}}}]}}}}}}))
    ops.append(("nested-queries-faiss", "faiss_nested_index", lambda q: {"size": 100, "query": {"nested": {"path": "nested_field", "query": {
        "knn": {"nested_field.nested_vector": {"vector": q, "k": 100}}}}}}))
    for name, index, body in ops:
        marker(a.capture, f"vectorsearch/{name}")
        for q in queries:
            st, r = http(base, "POST", f"/{index}/_search?request_cache=false", body(q))
            if st != 200:
                print(f"{name}: {st} {json.dumps(r)[:300]}", file=sys.stderr)
        print(f"{name}\t{r.get('hits', {}).get('total', {}).get('value')}", file=sys.stderr)
    marker(a.capture, "end")


if __name__ == "__main__":
    main()
