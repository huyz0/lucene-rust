"""Paired NDJSON benchmark. Compute expected membership from the fixture formula too."""
import json
import statistics
import struct
import subprocess
from collections import defaultdict

SHAPES = ("bool", "range", "match", "stats", "avg", "sum")
COUNTS = (1, 8, 64)


def request(shape, i):
    term = {"term": {"bucket": str(i)}}
    start = -2048 + 512 * i
    bounds = {"gte": start, "lt": start + 512} if i % 2 else {"gt": start - 1, "lte": start + 511}
    query = term
    if shape == "bool":
        query = {"bool": {"must": [term], "filter": [{"range": {"price": {"gte": -1024, "lt": 1024}}}],
                          "must_not": [{"range": {"price": {"gte": 0, "lte": 99}}}],
                          "should": [{"range": {"price": {"gte": 300, "lte": 699}}}]}}
    elif shape == "range":
        query = {"range": {"price": bounds}}
    elif shape == "match":
        query = {"match": {"body": f"CITY{i}, Region{i}" if i < 8 else "Absent NOTHING"}}
    else:
        return {"size": 0, "query": query, "aggs": {"metric": {shape: {"field": "amount"}}}}
    return {"query": query, "from": 7 if i % 2 else 0, "size": 10}


def fixtures(root):
    for shape in SHAPES:
        lines = ["{}\r\n" + json.dumps(request(shape, i), separators=(",", ":")) + "\r\n" for i in range(9)]
        for suffix, count in [("", 8), ("-check", 9)]:
            (root / f"{shape}{suffix}.ndjson").write_bytes("".join(lines[:count]).encode())


def expected():
    # doc values deliberately omit every eleventh document.
    totals, metrics = defaultdict(int), defaultdict(list)
    for s in range(64):
        for d in range(4096):
            bucket = (d + s + d // (37 + s % 9)) % 8
            price = (17 * d + 23 * s) % 4096 - 2048
            for n in COUNTS:
                if s >= n:
                    continue
                totals[n, "range", (price + 2048) // 512] += 1
                if -1024 <= price < 1024 and not 0 <= price <= 99:
                    totals[n, "bool", bucket] += 1
                for i in {d % 16, d // 16 % 16}:
                    if i < 8:
                        totals[n, "match", i] += 1
                totals[n, "metric", bucket] += 1
                if d % 11:
                    metrics[n, bucket].append(price)
    return totals, metrics


def validate(root, totals, metrics):
    checked = 0
    for n in COUNTS:
        for shape in SHAPES:
            pages = []
            for engine in ("java", "rust"):
                lines = (root / f"{engine}-{shape}-{n}.json").read_bytes().splitlines()
                if len(lines) != 9:
                    raise ValueError(f"expected nine pages for {engine} {shape} {n}")
                results = []
                for i, line in enumerate(lines):
                    page = json.loads(line)
                    what = f"{engine} {shape} shards={n} input={i}"
                    agg = shape in ("stats", "sum", "avg")
                    total = totals[n, "metric" if agg else shape, i]
                    if page["total"] != total:
                        raise ValueError(f"{what}: total {page['total']} != {total}")
                    if agg:
                        vals = metrics[n, i]
                        avg = sum(vals) / len(vals) if vals else None
                        stats = dict(count=len(vals), sum=sum(vals), min=min(vals, default=None),
                                     max=max(vals, default=None), avg=avg)
                        metric = stats if shape == "stats" else {"value": stats[shape]}
                        if page["aggregations"]["metric"] != metric or page["hits"]:
                            raise ValueError(f"{what}: expected {metric}, got {page}")
                    else:
                        if len(page["hits"]) != (10 if total else 0):
                            raise ValueError(f"{what}: wrong page length")
                        for hit in page["hits"]:
                            hit["score"] = struct.pack(">f", hit["score"])
                            if hit["_source"]["id"] != f"{hit['shard']}-{hit['doc']}":
                                raise ValueError(f"{what}: wrong source")
                    results.append(page)
                pages.append(results)
            for i, (j, r) in enumerate(zip(*pages)):
                if j != r:
                    raise ValueError(f"mismatch {shape} {n} {i}: {str(j)[:360]} vs {str(r)[:360]}")
                checked += 1
    print(f"{checked} matching pages with independent totals and metrics", flush=True)


def benchmark(root, commands, out):
    fixtures(root)
    subprocess.run([*commands["java"], "build"], check=True)
    oracle = expected()
    samples = defaultdict(list)
    for round_id, order in enumerate([("java", "rust"), ("rust", "java")]):
        for engine in order:
            print("round", round_id + 1, engine, flush=True)
            for old in root.glob(engine + "-*.json"):
                old.unlink()
            path = out / f"{engine}-{round_id}.txt"
            with path.open("w") as file:
                subprocess.run([*commands[engine], "extended"], stdout=file, check=True)
            times = defaultdict(list)
            for row in path.read_text().splitlines():
                phase, shape, n, ns = row.split()
                times[phase, shape, int(n)].append(int(ns))
            for shape in SHAPES:
                for phase, n in [("parse", 1), *(("stream", k) for k in COUNTS), *([("chunked", 1)] if engine == "rust" else [])]:
                    batches = times[phase, shape, n]
                    if len(batches) != 15 or min(batches) <= 0:
                        raise ValueError("missing timing")
                    samples[engine, phase, shape, n].append(statistics.median(batches))
        validate(root, *oracle)
    for shape in SHAPES:
        print("chunked Rust parse", shape, statistics.mean(samples["rust", "chunked", shape, 1]), "ns")
    print("phase shape shards Java_us Rust_us Java/Rust round_ratios")
    for phase in ("parse", "stream"):
        for n in ((1,) if phase == "parse" else COUNTS):
            for shape in SHAPES:
                j, r = (samples[engine, phase, shape, n] for engine in commands)
                jm, rm = statistics.mean(j), statistics.mean(r)
                print(f"{phase} {shape} {n} {jm/1000:.3f} {rm/1000:.3f} {jm/rm:.2f}x "
                      f"{j[0]/r[0]:.2f}x {j[1]/r[1]:.2f}x")
