"""Local, single-node feasibility measurements. This is not the release gate.

Usage: python3 search_trials.py baseline=URL candidate=URL stock=URL
Run on the same Linux host as the disposable nodes. Each trial samples the node
process's RSS, including mapped pages. This does not measure allocated bytes.
"""
import concurrent.futures
import json
import math
import os
from pathlib import Path
import sys
import threading
import time
import uuid

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "opensearch-plugin/e2e"))
import benchhttp as http  # noqa: E402


def trial(base, pid, path, payload, clients, count):
    stop = threading.Event()
    started = []
    barrier = threading.Barrier(clients + 1, timeout=30, action=lambda: started.append(time.perf_counter()))
    rss = []

    def monitor():
        while not stop.is_set():
            fields = Path(f"/proc/{pid}/statm").read_text().split()
            rss.append(int(fields[1]))
            stop.wait(.01)

    def send():
        conn = http.for_thread(base)
        conn.json("POST", path, payload)
        barrier.wait()
        elapsed = []
        for _ in range(count):
            start = time.perf_counter_ns()
            status, data = conn.request("POST", path, payload)
            elapsed.append((time.perf_counter_ns() - start) / 1e6)
            if status != 200 or b'"failed":0' not in data:
                raise RuntimeError(data[:300])
        conn.close()
        return elapsed, time.perf_counter()

    with concurrent.futures.ThreadPoolExecutor(clients + 1) as pool:
        sampler = pool.submit(monitor)
        try:
            workers = [pool.submit(send) for _ in range(clients)]
            barrier.wait()
            start = started[0]
            runs = [worker.result() for worker in workers]
        finally:
            stop.set()
            sampler.result()
    seconds = max(end for _, end in runs) - start
    samples = sorted(ms for times, _ in runs for ms in times)
    return {"requests": len(samples), "rps": round(len(samples) / seconds, 1),
            "sampled_peak_rss_mib": round(max(rss) * os.sysconf("SC_PAGE_SIZE") / 2**20, 1),
            **{f"p{q}_ms": round(samples[math.ceil(len(samples) * q / 100) - 1], 3) for q in (50, 95, 99)}}


def main(nodes):
    if set(nodes) != {"baseline", "candidate", "stock"} or len(set(nodes.values())) != 3:
        raise ValueError("provide three distinct URLs for baseline, candidate and stock")
    path = "/trial-" + uuid.uuid4().hex
    query = path + "/_search?request_cache=false"
    bodies = {"count": {"size": 0, "query": {"term": {"tag": "a"}}},
              "fetch": {"size": 100, "sort": [{"n": "asc"}], "query": {"term": {"tag": "a"}}}}
    pids, created, expected = {}, [], {}
    try:
        for label, base in nodes.items():
            info = http.req(base, "GET", "/_nodes/_local/process")
            pids[label] = next(iter(info["nodes"].values()))["process"]["id"]
            settings = {"number_of_shards": 1, "number_of_replicas": 0}
            if label != "stock":
                settings["index.engine.accelerated"] = True
            http.req(base, "PUT", path, {"settings": settings, "mappings": {"properties": {
                "n": {"type": "long"}, "tag": {"type": "keyword"}, "text": {"type": "text", "index": False}}}})
            created.append(base)
            for start in range(0, 10000, 1000):
                data = "".join(json.dumps({"index": {"_id": str(i)}}) + "\n" +
                               json.dumps({"tag": "a" if i % 2 else "b", "n": i, "text": "x" * 1024}) + "\n"
                               for i in range(start, start + 1000))
                result = http.req(base, "POST", path + "/_bulk", data.encode(), ndjson=True)
                assert not result["errors"]
            http.req(base, "POST", path + "/_refresh")
            http.req(base, "POST", path + "/_forcemerge?max_num_segments=1")
            for name, body in bodies.items():
                hits = http.req(base, "POST", query, body)["hits"]
                assert hits["total"]["value"] == 5000 and expected.setdefault(name, hits) == hits
                for _ in range(100):
                    http.req(base, "POST", query, body)
        for repeat in range(2):
            for name, body in bodies.items():
                for clients in (1, 8, 32, 64):
                    for label in (list(nodes) if repeat == 0 else list(reversed(nodes))):
                        result = trial(nodes[label], pids[label], query, json.dumps(body).encode(),
                                       clients, max(10, 512 // clients))
                        print(json.dumps(dict(result, label=label, clients=clients, shape=name, repeat=repeat)), flush=True)
    finally:
        for base in created:
            http.req(base, "DELETE", path)


if __name__ == "__main__":
    main(dict(arg.split("=", 1) for arg in sys.argv[1:]))
