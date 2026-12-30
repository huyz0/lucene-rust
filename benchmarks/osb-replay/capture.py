#!/usr/bin/env python3
"""Drive a plugin node through an OpenSearch Benchmark workload while it records native calls.

The node runs with ACCELERATED_CAPTURE=<file> (see crates/lucene-ffi/src/capture.rs), so the
library appends a record for every index write and search it is asked to do. This script loads
a slice of the workload's corpus into one-shard accelerated indices, force-merges them to one
segment, then sends each search operation of the workload once. Between operations it appends a
marker record (name `op`, the operation's name) to the same file, which `replay` uses to split
the searches by operation.

  python3 capture.py WORKLOADS_DIR WORKLOAD CORPUS_DIR CAPTURE_FILE [--docs N] [--base URL]

Needs `opensearch-benchmark` installed (it renders the workload's Jinja templates and runs the
workload's own parameter sources). The node must be idle apart from this script.
"""

import argparse
import fnmatch
import importlib.util
import json
import os
import random
import struct
import sys
import urllib.error
import urllib.request


PARAMS = {"distribution_version": "3.9.0"}
SEARCH_TYPES = {"search", "paginated-search", "scroll-search", "composite-agg", "vector-search"}


def http(base, method, path, body=None, ndjson=False):
    data = None
    headers = {}
    if body is not None:
        data = body if isinstance(body, bytes) else json.dumps(body).encode()
        headers["Content-Type"] = "application/x-ndjson" if ndjson else "application/json"
    req = urllib.request.Request(base + path, data=data, method=method, headers=headers)
    try:
        with urllib.request.urlopen(req, timeout=600) as r:
            return r.status, json.loads(r.read() or b"{}")
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def marker(capture, name):
    """Appends a record in capture.rs's layout: name `op`, one bytes argument."""
    arg = name.encode()
    rec = bytes([2]) + b"op" + struct.pack("<Qi", 0, 0) + bytes([1, 3]) + struct.pack("<I", len(arg)) + arg + bytes([0])
    with open(capture, "ab") as f:
        f.write(struct.pack("<I", len(rec)) + rec)


def render(wdir, name):
    import glob
    import types

    from osbenchmark.workload import loader  # only the OSB workloads need it

    # The workload's `collect(parts="operations/*.json")` keeps the directory's listing order, which
    # differs between file systems. Sorted, the operations run in the same order everywhere: an
    # operation's native calls can depend on what ran before it (the fetch phase reads natively
    # only through a reader an earlier search already opened).
    sorted_glob = lambda p, **k: sorted(glob.glob(p, **k))  # noqa: E731
    loader.TemplateSource.__init__.__defaults__ = (loader.io.FileSource, sorted_glob)
    loader.glob = types.SimpleNamespace(glob=sorted_glob)
    return json.loads(loader.render_template_from_file(os.path.join(wdir, name), PARAMS))


def param_sources(wdir):
    """The workload's own parameter sources (workload.py's register())."""
    path = os.path.join(wdir, "workload.py")
    if not os.path.exists(path):
        return {}
    sys.path.insert(0, wdir)
    spec = importlib.util.spec_from_file_location("osb_workload_" + os.path.basename(wdir), path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    found = {}

    class Registry:
        meta_data = {}

        def register_param_source(self, name, cls):
            found[name] = cls

        def __getattr__(self, _):
            return lambda *a, **k: None

    mod.register(Registry())
    return found


class Workload:
    def __init__(self, w):
        self.name = w["name"] if "name" in w else ""
        self.indices = [type("Index", (), {"name": i["name"]}) for i in w.get("indices", [])]
        self.data_streams = []
        self.corpora = []


def op_body(op, sources, wl, seed):
    """The request (index, body, params) one operation sends."""
    src = op.get("param-source")
    if src:
        cls = sources.get(src)
        if cls is None:
            return None
        random.seed(seed)
        p = cls(wl, dict(op))
        if hasattr(p, "partition"):
            p = p.partition(0, 1)
        got = p.params()
        return got.get("index") or op.get("index"), got.get("body"), got.get("request-params") or {}
    return op.get("index"), op.get("body"), op.get("request-params") or {}


def load(base, wdir, w, corpus_dir, docs):
    files = []
    for c in w.get("corpora", []):
        for d in c["documents"]:
            name = d["source-file"].rsplit(".", 1)[0]
            target = d.get("target-index") or c.get("target-index") or w["indices"][0]["name"]
            files.append((os.path.join(corpus_dir, name), target))
    files = [f for f in files if os.path.exists(f[0])]
    per = max(1, docs // max(1, len(files)))
    seq = 0
    for index in w.get("indices", []):
        if not any(t == index["name"] for _, t in files):
            continue
        body = render(wdir, index["body"]) if index.get("body") else {}
        settings = body.setdefault("settings", {})
        # Shard layout and refresh are this script's; `index.composite.*` (elb_logs) needs a
        # plugin the node does not have.
        drop = ("number_of", "refresh_interval", "composite")
        for k in [k for k in settings if any(d in k for d in drop)]:
            del settings[k]
        if isinstance(settings.get("index"), dict):
            for k in [k for k in settings["index"] if any(d in k for d in drop)]:
                del settings["index"][k]
        settings.update({"index.number_of_shards": 1, "index.number_of_replicas": 0,
                         "index.refresh_interval": "-1", "index.engine.accelerated": True,
                         "index.requests.cache.enable": False})
        http(base, "DELETE", "/" + index["name"])
        st, r = http(base, "PUT", "/" + index["name"], body)
        if st != 200:
            sys.exit(f"creating {index['name']}: {st} {json.dumps(r)[:400]}")
    for path, target in files:
        n = 0
        batch = []
        with open(path, "rb") as f:
            for line in f:
                if n >= per:
                    break
                # Fixed ids: auto-generated ones differ per run, and so would the index.
                batch.append(b'{"index":{"_index":"%s","_id":"%d"}}\n' % (target.encode(), seq))
                seq += 1
                batch.append(line if line.endswith(b"\n") else line + b"\n")
                n += 1
                if len(batch) >= 1000:
                    bulk(base, batch)
                    batch = []
        if batch:
            bulk(base, batch)
        print(f"loaded {n} docs into {target}", file=sys.stderr)
    for index in w.get("indices", []):
        http(base, "POST", f"/{index['name']}/_refresh")
        http(base, "POST", f"/{index['name']}/_forcemerge?max_num_segments=1")
        http(base, "POST", f"/{index['name']}/_refresh")


def bulk(base, lines):
    st, r = http(base, "POST", "/_bulk", b"".join(lines), ndjson=True)
    if st != 200 or r.get("errors"):
        first = next((i for i in r.get("items", []) if list(i.values())[0].get("error")), r)
        print(f"bulk: {st} {json.dumps(first)[:300]}", file=sys.stderr)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("workloads")
    ap.add_argument("workload")
    ap.add_argument("corpus")
    ap.add_argument("capture")
    ap.add_argument("--docs", type=int, default=50_000)
    ap.add_argument("--base", default="http://localhost:9250")
    ap.add_argument("--skip-load", action="store_true")
    ap.add_argument("--ops", help="only operations whose name matches this glob")
    a = ap.parse_args()

    wdir = os.path.join(a.workloads, a.workload)
    w = render(wdir, "workload.json")
    if not a.skip_load:
        load(a.base, wdir, w, a.corpus, a.docs)
    sources = param_sources(wdir)
    wl = Workload(w)
    default_index = ",".join(i["name"] for i in w.get("indices", []))
    seen = set()
    stats = {"sent": 0, "failed": 0, "skipped": 0}
    for i, op in enumerate(w.get("operations", [])):
        t = op.get("operation-type")
        name = op["name"]
        if name in seen or (a.ops and not fnmatch.fnmatch(name, a.ops)):
            continue
        seen.add(name)
        if t == "raw-request" and str(op.get("path", "")).endswith("/_search"):
            index, body, params = None, op.get("body"), op.get("request-params") or {}
            path = op["path"]
        elif t in SEARCH_TYPES:
            got = op_body(op, sources, wl, i)
            if got is None:
                stats["skipped"] += 1
                print(f"skip {name}: parameter source {op.get('param-source')}", file=sys.stderr)
                continue
            index, body, params = got
            path = f"/{index or default_index}/_search"
        else:
            continue
        params = dict(params)
        params["request_cache"] = "false"
        # One shard at a time: a sorted search hands each later shard the bottom value of the
        # ones that answered before it, so with several in flight the requests depend on timing.
        params["max_concurrent_shard_requests"] = "1"
        qs = "&".join(f"{k}={v}" for k, v in params.items())
        marker(a.capture, f"{a.workload}/{name}")
        st, r = http(a.base, "POST", f"{path}?{qs}", body or {})
        stats["sent"] += 1
        if st != 200:
            stats["failed"] += 1
            print(f"{name}: {st} {json.dumps(r)[:200]}", file=sys.stderr)
        else:
            hits = r.get("hits", {}).get("total", {})
            print(f"{name}\t{hits.get('value') if isinstance(hits, dict) else hits}", file=sys.stderr)
    marker(a.capture, "end")
    print(json.dumps(stats), file=sys.stderr)


if __name__ == "__main__":
    main()
