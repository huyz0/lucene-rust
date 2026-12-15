#!/usr/bin/env python3
"""Generate native sparse payloads and query answers with the stock 3.9 Java plugin."""
import json
from pathlib import Path
import runpy
import secrets

fixture = runpy.run_path(str(Path(__file__).with_name("gen-seismic-fixture.py")))
nodes = fixture["nodectl"]
req = fixture["req"]
out = Path(__file__).resolve().parents[1] / "fixtures/data/nsparse"


def generate():
    name = "native-sparse-fixture-" + secrets.token_hex(5)
    try:
        plugins = Path(nodes.dist("stock")) / "plugins"
        native = ":".join(str(plugins / module / "lib") for module in ("opensearch-knn", "opensearch-neural-search"))
        nodes.run(name, "stock", fixture["PORT"], java_opts=["-Djava.library.path=" + native])
        req("PUT", "/_cluster/settings", {"persistent": {"plugins.neural_search.sparse.native_engine_enabled": True}})
        out.mkdir(parents=True, exist_ok=True)
        for index, threshold, layout in [("inverted", 1000, "shared"), ("shared", 100, "shared"),
                                         ("inline", 100, "per_block")]:
            params = {**fixture["PARAMS"], "approximate_threshold": threshold, "forward_index": layout,
                      "n_postings": 150, "cluster_ratio": 0.007, "summary_prune_ratio": 1.0}
            field = {"type": "sparse_vector", "method": {"name": "seismic", "engine": "native", "parameters": params}}
            settings = {"index.sparse": True, "number_of_shards": 1, "number_of_replicas": 0, "refresh_interval": -1}
            req("PUT", "/" + index, {"settings": settings, "mappings": {"properties": {"emb": field}}})
            rows = []
            for i in range(121):
                rows.append(json.dumps({"index": {"_id": str(i)}}))
                vector = {"0": 0.25 + i / 64, str(1 + i % 6): 0.5 + (i % 13) / 16}
                rows.append(json.dumps({} if i % 11 == 0 else {"emb": vector}))
            result = req("POST", f"/{index}/_bulk", "\n".join(rows) + "\n", ndjson=True)
            if result["errors"]:
                raise AssertionError(result["items"][:3])
            flushed = req("POST", f"/{index}/_flush")
            if flushed["_shards"]["failed"]:
                raise AssertionError(flushed)
            req("POST", f"/{index}/_refresh")
            uuid = req("GET", f"/{index}/_settings")[index]["settings"]["index"]["uuid"]
            directory = Path(nodes.data_dir(name)) / "nodes/0/indices" / uuid / "0/index"
            files = list(directory.glob("*.nsparse*"))
            if len(files) != 1:
                raise AssertionError((index, files))
            data = files[0].read_bytes()
            print(index, files[0].name, len(data), data[:24].hex(), flush=True)
            answers = []
            for tokens in ({"0": 1.5}, {"1": 1.25, "2": 0.5}, {"4": 2.0, "5": 0.25, "6": 1.0}):
                query = {"query_tokens": tokens, "method_parameters": {"k": 10, "top_n": 10, "heap_factor": 1.0}}
                result = req("POST", f"/{index}/_search", {"size": 10, "query": {"neural_sparse": {"emb": query}}})
                hits = result["hits"]["hits"]
                if len(hits) != 10 or result["_shards"]["failed"]:
                    raise AssertionError(result)
                answers.append("\t".join([",".join(f"{k}:{v}" for k, v in tokens.items())]
                                         + [f"{hit['_id']}:{hit['_score']}" for hit in hits]))
            (out / (index + ".nsparse")).write_bytes(data)
            (out / (index + ".tsv")).write_text("\n".join(answers) + "\n", encoding="utf-8")
    finally:
        nodes.rm(name)


if __name__ == "__main__":
    generate()
