#!/usr/bin/env python3
"""Terms aggregations by field cardinality, a workload of our own beside the OSB ones.

One index of N documents (200,000 by default) with keyword fields of 100, 1,000, 10,000,
30,000 and 100,000 uniformly drawn values and one Zipf-distributed field, and a `size: 0`
match-all terms aggregation on each. Seeded, so every capture holds the same documents in the
same order. Its many-segment variant (scripts/osb-counts.py) is where a per-segment choice of
counting strategy shows: a segment of 25,000 documents holds 22,000 of the 100,000 values.

  python3 terms_scale.py CAPTURE [--docs N] [--base URL]
"""

import argparse
import json
import random

from capture import http, marker

CARDS = {"k100": 100, "k1k": 1000, "k10k": 10000, "k30k": 30000, "k100k": 100000}
INDEX = "terms_scale"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("capture")
    ap.add_argument("--docs", type=int, default=200_000)
    ap.add_argument("--base", default="http://localhost:9250")
    a = ap.parse_args()
    props = {f: {"type": "keyword"} for f in [*CARDS, "zipf"]}
    st, r = http(a.base, "PUT", f"/{INDEX}", {
        "settings": {"number_of_shards": 1, "number_of_replicas": 0, "refresh_interval": -1,
                     "index.engine.accelerated": True, "index.requests.cache.enable": False},
        "mappings": {"properties": props}})
    if st != 200:
        raise SystemExit(f"create {INDEX}: {r}")
    rnd = random.Random(7)
    weights = [1 / (i + 1) for i in range(50_000)]
    for start in range(0, a.docs, 10_000):
        n = min(10_000, a.docs - start)
        zipf = rnd.choices(range(50_000), weights=weights, k=n)
        lines = []
        for i in range(n):
            doc = {f: f"{f}-{rnd.randrange(c)}" for f, c in CARDS.items()}
            doc["zipf"] = f"z-{zipf[i]}"
            lines += [json.dumps({"index": {"_id": str(start + i)}}), json.dumps(doc)]
        st, r = http(a.base, "POST", f"/{INDEX}/_bulk", ("\n".join(lines) + "\n").encode(), ndjson=True)
        if st != 200 or r.get("errors"):
            raise SystemExit(f"bulk: {str(r)[:300]}")
    for path in ("_refresh", "_forcemerge?max_num_segments=1", "_refresh"):
        http(a.base, "POST", f"/{INDEX}/{path}")
    for f in [*CARDS, "zipf"]:
        marker(a.capture, f"{INDEX}/terms-{f}")
        st, r = http(a.base, "POST", f"/{INDEX}/_search?request_cache=false&max_concurrent_shard_requests=1",
                     {"size": 0, "aggs": {"t": {"terms": {"field": f, "size": 10}}}})
        if st != 200:
            raise SystemExit(f"terms-{f}: {r}")
    print(json.dumps({"sent": len(CARDS) + 1, "failed": 0}))


if __name__ == "__main__":
    main()
