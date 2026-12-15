#!/usr/bin/env python3
"""Measure local indexing, search and visibility on a dedicated single node.

Run with PORT stock on the standard distribution, PORT accelerated on the
plugin build, and PORT visibility or PORT stages on the same plugin. JSON lines on stdout.
PORT routes checks that the same single-shard queries use direct search with
either partial-results policy. PORT off runs only the accelerated baseline.
Each run owns and deletes only its randomly named indices.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from http.client import HTTPConnection
import json
import math
import time
import uuid


def emit(**row):
    print(json.dumps(row), flush=True)


def call(conn, method, path, body=None):
    if isinstance(body, dict):
        body = json.dumps(body).encode()
    mime = "application/x-ndjson" if "_bulk" in path else "application/json"
    conn.request(method, path, body, {"Content-Type": mime})
    response = conn.getresponse()
    data = response.read()
    end = time.perf_counter_ns()
    doc = json.loads(data)
    if (response.status not in (200, 201) or doc.get("_shards", {}).get("failed")
            or doc.get("timed_out") or doc.get("errors")):
        raise RuntimeError((path, response.status, str(doc)[:500]))
    return doc, end


@contextmanager
def fresh(conn, mode):
    path = "/rtbench-" + uuid.uuid4().hex
    settings = {"number_of_shards": 1, "number_of_replicas": 0, "refresh_interval": "-1",
                "index.queries.cache.enabled": False}
    if mode != "stock":
        settings["index.engine.accelerated"] = True
    if mode in ("strict", "shared"):
        settings["index.search.realtime.enabled"] = True
        if mode == "strict":
            settings["index.search.realtime.max_staleness"] = "0ms"
    call(conn, "PUT", path, {"settings": settings, "mappings": {"properties": {
        "bucket": {"type": "keyword"}, "tag": {"type": "keyword"}}}})
    try:
        call(conn, "GET", "/_cluster/health" + path + "?wait_for_status=green&timeout=30s")
        yield path
    finally:
        call(conn, "DELETE", path)


def counters(conn, path):
    total = call(conn, "GET", path + "/_stats/refresh,segments")[0]["_all"]["total"]
    return (total["refresh"]["total"], total["refresh"]["external_total"], total["segments"]["count"])


def percentiles(samples):
    ordered = sorted(samples)
    return [round(ordered[math.ceil(p * len(ordered)) - 1] / 1e6, 4) for p in (.5, .95, .99)]


def batches(tag, count=10000, size=500):
    partial = tag == "partial"
    for start in range(0, count, size):
        lines = []
        for i in range(start, start + size):
            lines.append({"update" if partial else "index": {"_id": str(i)}})
            lines.append({"doc": {"tag": tag}} if partial else {"bucket": str(i % 100), "tag": tag})
        yield "".join(json.dumps(line) + "\n" for line in lines).encode()


SEARCH = "/_search?request_cache=false&allow_partial_search_results=false"
BULK = "/_bulk?refresh=false&filter_path=errors,items.*.error"


def search(conn, url, query, expected):
    start = time.perf_counter_ns()
    doc, end = call(conn, "POST", url, query)
    hits = doc["hits"]
    if (hits["total"]["value"] != 100 or len(hits["hits"]) != 10
            or any(hit["_source"]["bucket"] != expected for hit in hits["hits"])):
        raise RuntimeError(doc)
    return end - start


def paced(port, path, writes, start):
    writer = HTTPConnection("127.0.0.1", port, timeout=30)
    try:
        for i, body in enumerate(writes):
            time.sleep(max(0, start + i * .1 - time.perf_counter()))
            call(writer, "POST", path + BULK, body)
        return time.perf_counter() - start
    finally:
        writer.close()


def direct_count(conn):
    return call(conn, "GET", "/_plugins/accelerated/stats")[0]["direct_searches"]


def routes(conn, workloads, queries):
    """Compare the direct response with a forced search action on the same reader."""
    with fresh(conn, "off") as path:
        for bodies in workloads.values():
            for body in bodies:
                call(conn, "POST", path + BULK, body)
            call(conn, "POST", path + "/_refresh")
        base = path + "/_search?request_cache=false"
        reference = []
        mismatches = []
        for param in ("&preference=_only_local", "", "&allow_partial_search_results=false",
                      "&allow_partial_search_results=true"):
            url = base + param
            before = direct_count(conn)
            for i, (query, _) in enumerate(queries):
                result = call(conn, "POST", url, query)[0]
                if param.startswith("&preference"):
                    reference.append(result["hits"])
                elif result["hits"] != reference[i]:
                    raise RuntimeError((param, result["hits"], reference[i]))
            samples = [search(conn, url, *query) for _ in range(10) for query in queries]
            direct = direct_count(conn) - before
            emit(param=param, direct=direct, total=len(queries) + len(samples), ms=percentiles(samples))
            if direct != (0 if param.startswith("&preference") else len(queries) + len(samples)):
                mismatches.append(param)
        conn.request("POST", base + "&allow_partial_search_results=invalid", queries[0][0],
                     {"Content-Type": "application/json"})
        response = conn.getresponse()
        response.read()
        if response.status != 400:
            raise RuntimeError(("invalid boolean", response.status))
        if mismatches:
            raise RuntimeError(("unexpected direct routing", mismatches))


def measure(conn, mode, trial, workloads, queries, writes):
    rates = {}
    with fresh(conn, mode) as path:
        url = path + SEARCH
        for phase, bodies in workloads.items():
            start = time.perf_counter()
            for body in bodies:
                call(conn, "POST", path + BULK, body)
            rates[phase] = round(10000 / (time.perf_counter() - start))
            call(conn, "POST", path + "/_refresh")
        for q in queries:
            search(conn, url, *q)
        direct = direct_count(conn) if mode != "stock" else 0
        idle = [search(conn, url, *q) for _ in range(5) for q in queries]
        before = counters(conn, path)
        mixed = []
        with ThreadPoolExecutor(1) as pool:
            start = time.perf_counter()
            writer = pool.submit(paced, conn.port, path, writes, start)
            while time.perf_counter() < start + len(writes) * .1:
                mixed.append(search(conn, url, *queries[len(mixed) % len(queries)]))
            elapsed = writer.result()
        after = counters(conn, path)
        if before != after or elapsed > len(writes) * .1:
            raise RuntimeError((before, after, elapsed))
        if mode != "stock":
            direct = direct_count(conn) - direct
        emit(mode=mode, trial=trial, rates=rates, idle=percentiles(idle), mixed=percentiles(mixed),
             direct=direct, searches=len(idle) + len(mixed),
             mixed_qps=round(len(mixed) / (len(writes) * .1)), segments=after[2])


def stages(conn, mode, trial, workloads, queries):
    """Compare identical keyword queries across changes to the buffer and refresh state."""
    with fresh(conn, mode) as path:
        def probe(phase):
            for query in queries:
                search(conn, path + SEARCH, *query)
            before = counters(conn, path)
            timings = [search(conn, path + SEARCH, *q) for _ in range(3) for q in queries]
            if before != counters(conn, path):
                raise RuntimeError("refresh during probe")
            emit(mode=mode, trial=trial, phase=phase, ms=percentiles(timings), segments=before[2])

        for phase, bodies in workloads.items():
            for body in bodies:
                call(conn, "POST", path + BULK, body)
            call(conn, "POST", path + "/_refresh")
            probe(phase)
        call(conn, "PUT", path + "/_doc/0?refresh=false", {"bucket": "0", "tag": "one"})
        probe("one buffered")
        call(conn, "POST", path + "/_refresh")
        probe("refreshed again")


def visibility(conn, mode, trial):
    with fresh(conn, mode) as path:
        before = counters(conn, path)
        samples = {k: [] for k in ("insert", "replace", "partial", "delete")}
        for i in range(-50, 500):
            key = str(i)
            query = json.dumps({"size": 2, "query": {"term": {"bucket": key}}}).encode()
            for phase, tag in zip(samples, ("a", "b", "c", None)):
                partial = phase == "partial"
                expected = {"bucket": key, "tag": tag} if tag else None
                method = "POST" if partial else "PUT" if tag else "DELETE"
                url = path + ("/_update/" if partial else "/_doc/") + key + "?refresh=false"
                ack, start = call(conn, method, url, {"doc": {"tag": tag}} if partial else expected)
                if ack["_shards"]["successful"] != 1 or ack["result"] != {
                    "insert": "created", "delete": "deleted"}.get(phase, "updated"):
                    raise RuntimeError(ack)
                attempts = 0
                while True:
                    doc, end = call(conn, "POST", path + SEARCH, query)
                    attempts += 1
                    hits = doc["hits"]
                    if hits["total"]["value"] == int(bool(tag)) and (
                            not tag or (hits["hits"][0]["_id"] == key and hits["hits"][0]["_source"] == expected)):
                        break
                    if end - start > 2_000_000_000:
                        raise RuntimeError((ack, doc))
                    time.sleep(.0005)
                if i >= 0:
                    samples[phase].append((end - start, attempts))
        if counters(conn, path) != before or before[2]:
            raise RuntimeError("refresh or segment change during visibility test")
        for phase, group in list(samples.items()) + [("all", sum(samples.values(), []))]:
            emit(mode=mode, trial=trial, phase=phase, count=len(group),
                 first=sum(a == 1 for _, a in group), ms=percentiles([ns for ns, _ in group]))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("port", type=int)
    parser.add_argument("suite", choices=["stock", "accelerated", "visibility", "stages", "profile", "routes", "off"])
    args = parser.parse_args()
    conn = HTTPConnection("127.0.0.1", args.port, timeout=30)
    if call(conn, "GET", "/_cluster/health")[0]["number_of_nodes"] != 1:
        raise RuntimeError("expected a single node")
    nodes = call(conn, "GET", "/_nodes/plugins")[0]["nodes"]
    plugins = next(iter(nodes.values()))["plugins"]
    if any(p["name"] == "accelerated-search" for p in plugins) != (args.suite != "stock"):
        raise RuntimeError(plugins)
    emit(version=call(conn, "GET", "/")[0]["version"]["number"], suite=args.suite)
    if args.suite == "visibility":
        for trial, mode in enumerate(["strict", "shared", "shared", "strict"]):
            visibility(conn, mode, trial)
    else:
        workloads = {k: list(batches(k)) for k in ("insert", "replace", "partial")}
        queries = [(json.dumps({"size": 10, "track_total_hits": True,
                                "query": {"term": {"bucket": str(i)}}}).encode(), str(i)) for i in range(100)]
        writes = list(batches("mixed", 3000, 50))
        modes = ["stock"] if args.suite == "stock" else ["off", "shared", "strict"]
        if args.suite == "routes":
            routes(conn, workloads, queries)
            conn.close()
            return
        if args.suite == "off":
            modes = ["off"]
        if args.suite == "profile":
            # Start the node with ACCELERATED_LIVE_TIMING=1 for five-second phase reports.
            with fresh(conn, "strict") as path:
                for name in ("insert", "replace"):
                    for body in workloads[name]:
                        call(conn, "POST", path + BULK, body)
                    call(conn, "POST", path + "/_refresh")
                for _ in range(3):
                    end = time.perf_counter() + 6
                    times = []
                    while time.perf_counter() < end:
                        times.append(search(conn, path + SEARCH, *queries[len(times) % len(queries)]))
                    emit(mode="strict", phase="after replacement", count=len(times), ms=percentiles(times))
            conn.close()
            return
        if args.suite == "stages":
            for trial in range(4):
                for mode in modes:
                    stages(conn, mode, trial, workloads, queries)
                modes = modes[1:] + modes[:1]
            conn.close()
            return
        for trial in range(7):
            for mode in modes:
                measure(conn, mode, trial, workloads, queries, writes)
            modes = modes[1:] + modes[:1]
    conn.close()


if __name__ == "__main__":
    main()
