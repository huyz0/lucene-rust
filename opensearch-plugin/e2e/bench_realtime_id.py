#!/usr/bin/env python3
"""Run against an isolated verify_cluster.py cluster before its failover tests.

Run once per engine build. Emit one JSON record per phase. Discard the first
two warmup rounds before comparing the medians across builds. Each round
uses fresh shards and identical prebuilt requests.
"""
import json
import time
import uuid

from verify_cluster import health, must, wait


COUNT = 10000
BATCH = 500


def requests(action, tag):
    for start in range(0, COUNT, BATCH):
        lines = []
        for i in range(start, start + BATCH):
            lines.append({action: {"_id": str(i)}})
            lines.append({"doc": {"tag": tag}} if action == "update" else {"tag": tag, "revision": str(i)})
        yield "".join(json.dumps(line) + "\n" for line in lines)


def measure(index, trial, workloads):
    path = f"/{index}/_stats/segments,refresh"
    before = must("GET", path)["_all"]["total"]["refresh"]
    for phase, batches in workloads:
        start = time.perf_counter()
        for batch in batches:
            out = must("POST", f"/{index}/_bulk?refresh=false&wait_for_active_shards=all&filter_path=errors",
                       batch, ndjson=True, node="os3")
            if out != {"errors": False}:
                raise RuntimeError(out)
        elapsed = time.perf_counter() - start
        stats = must("GET", path)["_all"]
        total = stats["total"]
        if any(total["refresh"][k] != before[k] for k in ("total", "external_total")):
            raise RuntimeError(f"{phase}: a refresh invalidated the sample")
        hits = must("POST", f"/{index}/_search?preference=_replica&request_cache=false&allow_partial_search_results=false",
                    {"size": 0, "track_total_hits": True, "query": {"term": {"tag": phase}}}, node="os3")
        if hits["hits"]["total"]["value"] != COUNT:
            raise RuntimeError(hits)
        print(json.dumps(dict(trial=trial, phase=phase, docs_per_second=round(COUNT / elapsed),
                              primary_map=stats["primaries"]["segments"]["version_map_memory_in_bytes"],
                              total_map=total["segments"]["version_map_memory_in_bytes"],
                              total_writer=total["segments"]["index_writer_memory_in_bytes"])), flush=True)


def main():
    if not wait(lambda: must("GET", "/_cluster/health")["number_of_nodes"] == 3, "three nodes", 180):
        raise RuntimeError("cluster unavailable")
    workloads = [(tag, list(requests(op, tag))) for op, tag in
                 [("index", "insert"), ("index", "replace"), ("update", "partial")]]
    for trial in range(7):
        index = f"idbench-{uuid.uuid4().hex}"
        must("PUT", f"/{index}", {"settings": {
            "number_of_shards": 2, "number_of_replicas": 1, "index.replication.type": "DOCUMENT",
            "index.routing.allocation.include._name": "os1,os2", "index.engine.accelerated": True,
            "index.search.realtime.enabled": True, "index.search.realtime.max_staleness": "0ms",
            "refresh_interval": "-1"}, "mappings": {"properties": {
                "tag": {"type": "keyword"}, "revision": {"type": "keyword"}}}})
        try:
            if not wait(lambda: health(index, "green"), "both replicas"):
                raise RuntimeError("unassigned replica")
            measure(index, trial, workloads)
        finally:
            must("DELETE", f"/{index}")


if __name__ == "__main__":
    main()
