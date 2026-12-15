"""Compare the repeated two-keyword composite in split.py on an existing bench index.

Run once per node, alternating which node goes first. Pass the first stock JSON
as the third argument on later runs to compare the full page and after_key.
For a paired test, pass the stock URL first and the plugin URL third.
"""
import argparse
import json
import time
from pathlib import Path

import split


def paired(stock, plugin, path, body, page, output):
    """Alternate AB and BA so both nodes see the same changes in host load."""
    bn = split.bn
    bn.BASE = plugin
    segments = bn.req("GET", "/_cat/segments/bench?format=json")
    if len(segments) != 1 or int(segments[0]["docs.count"]) != 1_000_000 or int(segments[0]["docs.deleted"]):
        raise RuntimeError("expected one plugin segment with 1M live documents and no deletes")

    def request(base):
        return bn.bh.req(base, "POST", path, body)

    warmups = bn.bh.warm(lambda: (request(stock), request(plugin)), 200, 10.0)
    before = split.pstats()
    if not before:
        raise RuntimeError("plugin statistics unavailable")
    samples = {"stock": [], "plugin": []}
    nodes = [("stock", stock), ("plugin", plugin)]
    for i in range(3000):
        for key, url in (nodes if i % 2 == 0 else reversed(nodes)):
            start = time.perf_counter()
            response = request(url)
            samples[key].append((time.perf_counter() - start) * 1000)
            if response["timed_out"] or response["_shards"]["failed"] or response["aggregations"] != page:
                raise RuntimeError(f"{key} differed from stock at pair {i}")
    after = split.pstats()
    if not after or after["nat_n"] - before["nat_n"] != len(samples["plugin"]) or after["fb_n"] != before["fb_n"]:
        raise RuntimeError("expected one accelerated query per plugin request")
    summary = {key: bn.bh.summarize(values) for key, values in samples.items()}
    summary["native"] = after["nat_n"] - before["nat_n"]
    summary["fallback"] = after["fb_n"] - before["fb_n"]
    print(summary, flush=True)
    output.write_text(json.dumps(dict(summary=summary, warmups=warmups, page=page, samples=samples)))



def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base")
    parser.add_argument("output", type=Path)
    parser.add_argument("reference", nargs="?", help="stock JSON file or plugin URL")
    args = parser.parse_args()
    bn = split.bn
    bn.BASE = args.base
    names = {"composite category+tag", "composite category+tag 100"}
    shapes = [r[2:] for r in split.all_shapes() if r[1] in names]
    if len(shapes) != 2 or shapes[0] != shapes[1]:
        raise RuntimeError("the two sweep labels no longer describe one request (unset SHAPES)")
    index, body, params = shapes[0]
    segments = bn.req("GET", f"/_cat/segments/{index}?format=json")
    if len(segments) != 1 or int(segments[0]["docs.count"]) != 1_000_000 or int(segments[0]["docs.deleted"]):
        raise RuntimeError("expected one segment with 1M live documents and no deletes")
    path = f"/{index}/_search?request_cache=false{params}"

    def one():
        return bn.req("POST", path, body)

    response = one()
    page = response["aggregations"]
    if response["_shards"]["failed"] or response["timed_out"] or len(page["a"]["buckets"]) != 100:
        raise RuntimeError("incomplete composite response")
    if args.reference and args.reference.startswith(("http://", "https://")):
        return paired(args.base, args.reference, path, body, page, args.output)
    if args.reference and page != json.loads(Path(args.reference).read_text())["page"]:
        raise RuntimeError("bucket keys, counts or after_key differ from stock")
    warmups = bn.bh.warm(one, 100, 5.0)
    before = split.pstats()
    samples = bn.bh.measure(one, 500, 0, 0)
    after = split.pstats()
    summary = bn.bh.summarize(samples)
    if bool(before) != bool(after):
        raise RuntimeError("plugin statistics unavailable for part of the run")
    if before and after:
        for key in ("nat_n", "fb_n"):
            summary[key] = after[key] - before[key]
        if summary["nat_n"] != len(samples) or summary["fb_n"]:
            raise RuntimeError(f"expected one accelerated query per request, got {summary}")
        summary["core_mean_ms"] = (after["nat_ns"] - before["nat_ns"]) / len(samples) / 1e6
    if one()["aggregations"] != page:
        raise RuntimeError("composite page changed during timing")
    print(args.output, summary, flush=True)
    args.output.write_text(json.dumps(dict(summary=summary, warmups=warmups, page=page, samples=samples)))


if __name__ == "__main__":
    main()
