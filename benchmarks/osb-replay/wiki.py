#!/usr/bin/env python3
"""The Wikipedia part of the capture: long-document ranked text search.

Indexes the first DOCS articles of one pinned English Wikipedia parquet file (HF
wikimedia/wikipedia, 20231101.en) into one accelerated shard and sends each query shape of
benchmarks/native-node/wiki_bench.py (term bands, OR/AND matches, real phrases, 6-word
fragments, titles, filters, exact counts) with NQ queries drawn from the corpus.

  python3 wiki.py PARQUET WORK_DIR CAPTURE_FILE [--base URL] [--docs N]
"""

import argparse
import json
import os
import re
import sys

# wiki_bench ranks terms with Counter.most_common, whose ties follow set iteration order, which
# follows string hashing: without a fixed seed each run picks different query terms.
if os.environ.get("PYTHONHASHSEED") != "0":
    os.execve(sys.executable, [sys.executable, *sys.argv], dict(os.environ, PYTHONHASHSEED="0"))

os.environ.setdefault("NQ", "3")
os.environ.setdefault("SHARDS", "1")
os.environ.setdefault("SAMPLE_EVERY", "1")
os.environ.setdefault("BULK_CLIENTS", "1")
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "../native-node"))
import wiki_bench  # noqa: E402

from capture import http, marker  # noqa: E402


def slug(name):
    return re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("parquet")
    ap.add_argument("work")
    ap.add_argument("capture")
    ap.add_argument("--base", default="http://localhost:9250")
    ap.add_argument("--docs", type=int, default=20_000)
    a = ap.parse_args()
    if not os.path.exists(os.path.join(a.work, "queries.json")):
        wiki_bench.prep(a.parquet, a.work, a.docs)
    wiki_bench.load(a.base, a.work, json.dumps({"index.engine.accelerated": True,
                                                  "index.requests.cache.enable": False}))
    queries = json.load(open(os.path.join(a.work, "queries.json")))
    for shape, qs in queries.items():
        marker(a.capture, f"wiki/{slug(shape)}")
        hits = None
        for q in qs[:int(os.environ["NQ"])]:
            st, r = http(a.base, "POST", f"/{wiki_bench.INDEX}/_search?request_cache=false&max_concurrent_shard_requests=1", wiki_bench.body_for(shape, q))
            if st != 200:
                print(f"{shape}: {st} {json.dumps(r)[:300]}", file=sys.stderr)
            hits = r.get("hits", {}).get("total", {}).get("value")
        print(f"{slug(shape)}\t{hits}", file=sys.stderr)
    marker(a.capture, "end")


if __name__ == "__main__":
    main()
