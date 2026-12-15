#!/usr/bin/env python3
"""The plugin's knn REST output against stock k-NN's.

One plugin node and one stock node take the same indexes and the same knn
queries. Then both answer the k-NN stats, warmup and clear_cache calls, the
mapping and explain APIs, and the answers are compared:

  stats         the same keys at every level, cluster and node, for the full
                listing, one stat, a group stat, ?stat= and a node filter;
                the query counters (knn_query_requests, with filter, min_score,
                max_distance) hold the same values
  warmup        the same _shards counts for knn indexes; the same error status,
  clear_cache   type and reason for a non-knn index and a missing one
  errors        an unknown stat and _all mixed with names give stock's 400
  mapping       GET _mapping persists each knn_vector mapping as stock does
                (method filled in with its engine, space type and parameters,
                data_type upper case); where no engine is named, stock's
                default is faiss and the plugin persists lucene, so a stock
                node reading the index sees the lucene field it is
  models        the models API: get, delete and search answer as stock's with
                no model index and with one holding a stock model document;
                train Faiss models, map by ID, search and delete on both nodes
  explain       a knn hit's explanation
  _source       a document's _source by get (from the translog, then from the
                index) and by search, numbers' types included, with derived
                source on as stock turns it on for a knn index (the plugin's
                index on the Rust engine, which masks the vectors); the masked
                index must store less than one with derived source off

  scripts/check-knn-rest.py [--keep]

Needs the plugin zip in opensearch-plugin/build/distributions
(`gradle -p opensearch-plugin bundlePlugin`).
"""
import base64, glob, importlib.util, json, os, random, shutil, subprocess, sys, time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "opensearch-plugin", "e2e"))
import nodectl  # noqa: E402  (nodes are plain processes, no Docker)
_spec = importlib.util.spec_from_file_location("check_knn", os.path.join(ROOT, "scripts", "check-knn-plugin.py"))
ck = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ck)

OURS = ("knn-rest-ours", 19224)
STOCK = ("knn-rest-stock", 19225)
COUNTERS = ("knn_query_requests", "knn_query_with_filter_requests",
            "min_score_query_requests", "min_score_query_with_filter_requests",
            "max_distance_query_requests", "max_distance_query_with_filter_requests")


def setup(port):
    rng = random.Random(3)
    for index in ("vec-a", "vec-b"):
        ck.req(port, "PUT", f"/{index}", {
            "settings": {"index": {"knn": True, "number_of_shards": 2, "number_of_replicas": 0}},
            "mappings": {"properties": {"emb": {"type": "knn_vector", "dimension": 4,
                                                "method": {"name": "hnsw", "engine": "lucene", "space_type": "l2"}},
                                        "tag": {"type": "keyword"}}}})
        lines = []
        for i in range(50):
            lines.append('{"index":{"_id":"%d"}}' % i)
            lines.append('{"tag":"%s","emb":[%s]}' % ("even" if i % 2 == 0 else "odd",
                                                      ",".join(f"{rng.random():.4f}" for _ in range(4))))
        ck.req(port, "POST", f"/{index}/_bulk?refresh=true", "\n".join(lines) + "\n", ndjson=True)
    ck.req(port, "PUT", "/plain", {"settings": {"number_of_replicas": 0},
                                   "mappings": {"properties": {"tag": {"type": "keyword"}}}})
    target = [0.5, 0.5, 0.5, 0.5]
    flt = {"term": {"tag": "even"}}
    for body in ({"k": 5}, {"k": 5, "filter": flt}, {"min_score": 0.5}, {"min_score": 0.5, "filter": flt},
                 {"max_distance": 1.0}, {"max_distance": 1.0, "filter": flt}, {"k": 3}):
        ck.req(port, "POST", "/vec-a/_search", {"query": {"knn": {"emb": {"vector": target, **body}}}})


MAPPINGS = {
    "plain": {"type": "knn_vector", "dimension": 4},
    "space": {"type": "knn_vector", "dimension": 4, "space_type": "innerproduct"},
    "method": {"type": "knn_vector", "dimension": 4, "method": {"name": "hnsw", "parameters": {"m": 8}}},
    "lucene": {"type": "knn_vector", "dimension": 4,
               "method": {"name": "hnsw", "engine": "lucene", "space_type": "l2",
                          "parameters": {"m": 8, "ef_construction": 64}}},
    "bare": {"type": "knn_vector", "dimension": 4, "method": {"name": "hnsw", "engine": "lucene"}},
    "top": {"type": "knn_vector", "dimension": 4, "space_type": "innerproduct", "engine": "lucene",
            "method": {"name": "hnsw"}},
    "sq": {"type": "knn_vector", "dimension": 4,
           "method": {"name": "hnsw", "engine": "lucene", "parameters": {"encoder": {"name": "sq", "parameters": {"bits": 4}}}}},
    "mode": {"type": "knn_vector", "dimension": 4, "mode": "on_disk"},
    "mode_lucene": {"type": "knn_vector", "dimension": 4, "engine": "lucene", "mode": "on_disk"},
    "comp": {"type": "knn_vector", "dimension": 4, "compression_level": "4x"},
    "byte": {"type": "knn_vector", "dimension": 4, "data_type": "byte"},
    "float": {"type": "knn_vector", "dimension": 4, "data_type": "FLOAT"},
    "binary": {"type": "knn_vector", "dimension": 16, "data_type": "binary"},
    "binary_method": {"type": "knn_vector", "dimension": 16, "data_type": "binary",
                      "method": {"name": "hnsw", "engine": "lucene", "space_type": "hamming"}},
    "stored": {"type": "knn_vector", "dimension": 4, "doc_values": False, "store": True},
    "half": {"type": "knn_vector", "dimension": 4, "data_type": "half_float"},
    "half_cos": {"type": "knn_vector", "dimension": 4, "data_type": "half_float", "space_type": "cosinesimil",
                 "method": {"name": "hnsw", "engine": "lucene"}},
}


def values():
    """A document value for every mapping: a binary field takes dimension / 8 bytes."""
    return {k: [-3, 120] if v.get("data_type") == "binary" else [1, 2, 3, 4] for k, v in MAPPINGS.items()}


def faiss_serves(spec):
    """Whether the plugin's faiss engine can serve a mapping that names no engine: float vectors, an
    l2, cosinesimil or innerproduct space, hnsw or ivf, no mode, compression level or encoder."""
    method = spec.get("method", {})
    space = method.get("space_type", spec.get("space_type", "l2"))
    return (spec.get("data_type", "float").lower() == "float" and "mode" not in spec
            and "compression_level" not in spec and space in ("l2", "cosinesimil", "innerproduct")
            and method.get("name", "hnsw") in ("hnsw", "ivf") and "encoder" not in method.get("parameters", {}))


def stock_engine_to_ours(spec, persisted):
    """The stock mapping as the plugin persists it: stock's default, faiss, where the plugin's faiss
    serves a mapping that names no engine, and lucene where it does not."""
    out = dict(persisted)
    named = "engine" in spec or "engine" in spec.get("method", {})
    engine = "lucene" if named or not faiss_serves(spec) else "faiss"
    if "method" in out:
        out["method"] = {**out["method"], "engine": engine if not named else out["method"].get("engine", engine)}
    elif not named or "engine" not in spec:
        out["engine"] = engine
    return out


def compare_mappings(failures):
    got = {}
    for port in (OURS[1], STOCK[1]):
        ck.req(port, "PUT", "/mappings", {"settings": {"index": {"knn": True, "number_of_replicas": 0}},
                                          "mappings": {"properties": MAPPINGS}})
        ck.req(port, "PUT", "/mappings/_doc/1?refresh=true", values())
        got[port] = ck.req(port, "GET", "/mappings/_mapping")["mappings"]["mappings"]["properties"]
        # The persisted mapping must parse again: an update repeating the request's mapping is no conflict.
        ck.req(port, "PUT", "/mappings/_mapping", {"properties": MAPPINGS})
    for name, spec in MAPPINGS.items():
        want = stock_engine_to_ours(spec, got[STOCK[1]][name])
        if got[OURS[1]][name] != want:
            failures.append(f"mapping {name}: ours {got[OURS[1]][name]}, stock {got[STOCK[1]][name]}")
    return len(MAPPINGS)


def typed(v):
    """v with each number's JSON type kept: 1 and 1.0 differ."""
    if isinstance(v, dict):
        return {k: typed(x) for k, x in v.items()}
    if isinstance(v, list):
        return [typed(x) for x in v]
    return (type(v).__name__, v)


def sources(port, index):
    out = {"get": ck.req(port, "GET", f"/{index}/_doc/1")["_source"]}
    ck.req(port, "POST", f"/{index}/_refresh")
    out["get_refreshed"] = ck.req(port, "GET", f"/{index}/_doc/1")["_source"]
    out["search"] = ck.req(port, "POST", f"/{index}/_search", {"query": {"ids": {"values": ["1"]}}})["hits"]["hits"][0]["_source"]
    return out


def compare_sources(failures):
    doc = {"tag": "x", "secret": "s", "hidden": [5, 5, 5, 5], "nested_obj": {"inner": [9, 8, 7, 6]},
           **values()}
    props = {**MAPPINGS, "tag": {"type": "keyword"}, "secret": {"type": "keyword"},
             "hidden": {"type": "knn_vector", "dimension": 4},
             "nested_obj": {"properties": {"inner": {"type": "knn_vector", "dimension": 4}}}}
    n = 0
    # Filtered and whole _source; a copy_to field, which stock leaves whole; nested vectors, each
    # value its child document's, after another block so the children do not start at 0.
    nest = {"type": "nested", "properties": {"emb": {"type": "knn_vector", "dimension": 4},
                                             "b": {"type": "knn_vector", "dimension": 4, "data_type": "byte"},
                                             "t": {"type": "keyword"}}}
    nest_body = {"nest": [{"emb": [1, 2, 3, 4.5], "b": [1, -2, 3, 4], "t": "a"}, {"t": "b"},
                          {"emb": None, "b": [5, 6, 7, -8]}, {"emb": [0.25, 0, 0, 1]}]}
    variants = (("sources", {"excludes": ["secret", "hidden"]}, {}, {}),
                ("sources-whole", None, {"copied": {"type": "knn_vector", "dimension": 4, "copy_to": "copied_all"},
                                         "copied_all": {"type": "knn_vector", "dimension": 4}},
                 {"copied": [4, 3, 2, 1]}),
                ("sources-nested", None, {"nest": nest}, nest_body))
    for index, source, extra, more in variants:
        got = {}
        mappings = {"properties": {**props, **extra}}
        if source:
            mappings["_source"] = source
        body = {**doc, **more}
        for port in (OURS[1], STOCK[1]):
            settings = {"knn": True, "number_of_replicas": 0, **({"engine.accelerated": True} if port == OURS[1] else {})}
            ck.req(port, "PUT", f"/{index}", {"settings": {"index": settings}, "mappings": mappings})
            setting = ck.req(port, "GET", f"/{index}/_settings/index.knn.derived_source.enabled")
            got[port] = {"setting": setting[index]["settings"]["index"]["knn"]["derived_source"]["enabled"]}
            if more.get("nest"):
                ck.req(port, "PUT", f"/{index}/_doc/0", {"nest": [{"emb": [9, 9, 9, 9]}, {"emb": [8, 8, 8, 8]}]})
            ck.req(port, "PUT", f"/{index}/_doc/1", body)
            got[port].update(sources(port, index))
        n += 3
        if typed(got[OURS[1]]) != typed(got[STOCK[1]]):
            failures.append(f"{index} _source: ours {got[OURS[1]]}, stock {got[STOCK[1]]}")
    # Masking stores less: the same documents with derived source off take more room, for root
    # and nested vectors.
    rng = random.Random(5)
    vec = lambda: "[%s]" % ",".join(f"{rng.random():.6f}" for _ in range(64))
    lines = []
    for i in range(400):
        lines.append('{"index":{"_id":"%d"}}' % i)
        lines.append('{"v":%s,"nest":[{"w":%s},{"w":%s}]}' % (vec(), vec(), vec()))
    nested = {"type": "nested", "properties": {"w": {"type": "knn_vector", "dimension": 64}}}
    size = {}
    for index, derived in (("masked", True), ("whole", False)):
        ck.req(OURS[1], "PUT", f"/{index}", {"settings": {"index": {"knn": True, "number_of_replicas": 0,
                                                                    "engine.accelerated": True,
                                                                    "knn.derived_source.enabled": derived}},
                                             "mappings": {"properties": {"v": {"type": "knn_vector", "dimension": 64},
                                                                         "nest": nested}}})
        ck.req(OURS[1], "POST", f"/{index}/_bulk?refresh=true", "\n".join(lines) + "\n", ndjson=True)
        ck.req(OURS[1], "POST", f"/{index}/_forcemerge?max_num_segments=1")
        size[index] = ck.req(OURS[1], "GET", f"/{index}/_stats/store")["_all"]["primaries"]["store"]["size_in_bytes"]
        hit = ck.req(OURS[1], "GET", f"/{index}/_doc/7")["_source"]
        if len(hit["v"]) != 64 or [len(c["w"]) for c in hit["nest"]] != [64, 64]:
            failures.append(f"{index}: _source vectors {hit}")
    # Unmasked, the three vectors take about 6 bytes a number of _source text after the default
    # codec's compression (4 checked); masked, none.
    if size["whole"] - size["masked"] < 400 * 3 * 64 * 4:
        failures.append(f"masked index stores {size['masked']} bytes, not well below {size['whole']} unmasked")
    print(f"store: masked {size['masked']} bytes, whole {size['whole']}")
    return n


def compare_fields(failures):
    """`fields`, `docvalue_fields` and `stored_fields` of every mapping, on a knn index and a plain one,
    by search: the hits' fields (or the error) as stock returns them."""
    names = sorted(MAPPINGS)
    requests = [{"fields": names}, {"fields": ["*"], "_source": False}, {"docvalue_fields": names},
                {"docvalue_fields": [{"field": "plain", "format": "use_field_mapping"}]},
                {"stored_fields": ["stored"]}, {"stored_fields": ["*"], "_source": False}]
    requests += [{"docvalue_fields": [n]} for n in names] + [{"fields": [n]} for n in names]
    requests += [{"sort": [{"plain": "asc"}]}, {"size": 0, "aggs": {"t": {"terms": {"field": "plain"}}}}]
    n = 0
    for index, knn in (("fields-knn", True), ("fields-plain", False)):
        plain = ("plain", "space", "byte", "float", "stored", "half")
        mappings = {"properties": {k: v for k, v in MAPPINGS.items() if knn or k in plain}}
        for port in (OURS[1], STOCK[1]):
            settings = {"knn": knn, "number_of_replicas": 0, **({"engine.accelerated": True} if port == OURS[1] else {})}
            ck.req(port, "PUT", f"/{index}", {"settings": {"index": settings}, "mappings": mappings})
            body = {k: v for k, v in values().items() if k in mappings["properties"]}
            ck.req(port, "PUT", f"/{index}/_doc/1?refresh=true", body)
        for r in requests:
            got = []
            for port in (OURS[1], STOCK[1]):
                res = ck.req(port, "POST", f"/{index}/_search", {"query": {"match_all": {}}, **r}, ok_errors=True)
                if "error" in res and "status" in res:
                    e = (res["error"] or {}).get("error") or {}
                    cause = (e.get("root_cause") or [{}])[0]
                    got.append(("error", res["status"], cause.get("type"), cause.get("reason")))
                else:
                    hits = res["hits"]["hits"]
                    failed = res.get("_shards", {}).get("failures")
                    got.append(("failed", [f.get("reason", {}).get("type") for f in failed]) if failed
                               else typed({k: hits[0].get(k) for k in ("fields", "_source") if k in hits[0]}) if hits
                               else typed(res.get("aggregations")))
            n += 1
            if got[0] != got[1]:
                failures.append(f"{index} {r}: ours {got[0]}, stock {got[1]}")
    return n


def close(a, b):
    """a == b, floats within a few ulps: stock's scalar kernels fuse multiply-adds only on CPUs
    with fast FMA (Lucene's HAS_FAST_SCALAR_FMA), so its scores move by an ulp across runners."""
    if isinstance(a, float) and isinstance(b, float):
        return abs(a - b) <= 4e-7 * max(abs(a), abs(b))
    if isinstance(a, dict) and isinstance(b, dict):
        return a.keys() == b.keys() and all(close(a[k], b[k]) for k in a)
    if isinstance(a, list) and isinstance(b, list):
        return len(a) == len(b) and all(close(x, y) for x, y in zip(a, b))
    return a == b


def compare_explain(failures):
    n = 0
    for body in ({"k": 1}, {"k": 3}, {"k": 3, "filter": {"term": {"tag": "even"}}}):
        query = {"explain": True, "size": 3, "query": {"knn": {"emb": {"vector": [0.5, 0.5, 0.5, 0.5], **body}}}}
        o, s = (ck.req(p, "POST", "/vec-a/_search", query)["hits"]["hits"] for p in (OURS[1], STOCK[1]))
        eo = [h.get("_explanation") for h in o]
        es = [h.get("_explanation") for h in s]
        if not close(eo, es):
            failures.append(f"explain {body}: ours {eo}, stock {es}")
        n += 1
    return n


def shape(v):
    if isinstance(v, dict):
        return {k: shape(x) for k, x in v.items()}
    return type(v).__name__ if v is not None else "null"


def keys(v, path=""):
    out = set()
    if isinstance(v, dict):
        for k, x in v.items():
            out.add(f"{path}/{k}")
            out |= keys(x, f"{path}/{k}")
    return out


def node_stats(resp):
    nodes = resp.get("nodes", {})
    return next(iter(nodes.values())) if len(nodes) == 1 else None


def compare_stats(path, failures):
    ours, stock = ck.req(OURS[1], "GET", path), ck.req(STOCK[1], "GET", path)
    top_o = {k for k in ours if k != "nodes"}
    top_s = {k for k in stock if k != "nodes"}
    if top_o != top_s:
        failures.append(f"{path}: top-level keys {sorted(top_o ^ top_s)} differ")
    no, ns = node_stats(ours), node_stats(stock)
    if no is None or ns is None:
        failures.append(f"{path}: expected one node, got {ours.get('nodes')} / {stock.get('nodes')}")
        return
    ko, ks = keys(no), keys(ns)
    if ko != ks:
        failures.append(f"{path}: node keys only ours {sorted(ko - ks)[:10]}, only stock {sorted(ks - ko)[:10]}")
    for k in set(no) & set(ns):
        if shape(no[k]) != shape(ns[k]) and not (isinstance(no[k], (int, float)) and isinstance(ns[k], (int, float))):
            failures.append(f"{path}: {k} is {shape(no[k])} on ours, {shape(ns[k])} on stock")
    for c in COUNTERS:
        if c in ns and no.get(c) != ns[c]:
            failures.append(f"{path}: {c} = {no.get(c)}, stock {ns[c]}")
    for k in ("circuit_breaker_triggered", "model_index_status"):
        if k in stock and ours.get(k) != stock[k]:
            failures.append(f"{path}: {k} = {ours.get(k)!r}, stock {stock[k]!r}")


def error(port, method, path, body=None):
    r = ck.req(port, method, path, body, ok_errors=True)
    if "status" not in r or "error" not in r:
        return ("ok", r.get("_shards"))
    e = (r["error"] or {}).get("error", {})
    if isinstance(e, str):
        return (r["status"], e)
    return (r["status"], e.get("type"), e.get("reason"))


def same_answer(method, path, failures, body=None):
    o, s = error(OURS[1], method, path, body), error(STOCK[1], method, path, body)
    if o != s:
        failures.append(f"{method} {path} {'' if body is None else json.dumps(body)}: ours {o}, stock {s}")


MODELS = "/_plugins/_knn/models"
TRAIN = {"training_index": "vec-a", "training_field": "emb", "dimension": 4}
# The stock model document that a failed on_disk training leaves in the model index.
MODEL_DOC = {"model_version": "3.9.0", "compression_level": "32x", "space_type": "l2", "description": "",
             "model_id": "m1", "error": "training failed", "training_node_assignment": "n1", "mode": "on_disk",
             "engine": "faiss", "data_type": "FLOAT", "state": "failed", "dimension": 4,
             "timestamp": "2026-11-07T23:27:46.265017209Z",
             "model_definition": json.dumps({"name": "ivf", "parameters": {"nprobes": 1, "nlist": 4}})}


def train(port, model, body):
    result = ck.req(port, "POST", f"{MODELS}/{model}/_train", body)
    assert result["model_id"] == model, result
    for _ in range(240):
        doc = ck.req(port, "GET", f"{MODELS}/{model}")
        if doc.get("state") == "created":
            return doc
        assert doc.get("state") == "training", doc.get("error")
        time.sleep(.25)
    raise RuntimeError(f"model {model} did not finish training")


def check_shared_files(port, target, template):
    """Locate this index's own Faiss files and compare the learned values after a merge."""
    uuid = ck.req(port, "GET", f"/{target}/_settings")[target]["settings"]["index"]["uuid"]
    files = []
    for root, _, names in os.walk(nodectl.data_dir(OURS[0])):
        if uuid in root.split(os.sep):
            files.extend(os.path.join(root, name) for name in names if name.endswith((".faiss", ".faissc")))
    # An IVF template starts with its 37-byte header, nlist, nprobe and
    # the flat quantizer header and length. HNSW stores its books in IxPq.
    offset = template.index(b"IxPq") + 69 if template.startswith(b"IHNp") else 98
    learned = template[offset:offset + 64]
    assert len(learned) == 64 and files, (target, files)
    # Select the merged IDMap by ntotal. Old segments may still be pinned.
    for file in files:
        try:
            with open(file, "rb") as stream:
                data = stream.read()
        except FileNotFoundError:
            continue
        if int.from_bytes(data[8:16], "little") == 80:
            assert learned in data, f"retrained model in {file}"
            return
    raise AssertionError(f"missing merged model-backed file in {files}")


def compare_training(failures):
    """Exercise both nodes with the same training and field requests."""
    rng = random.Random(17)
    samples = [[rng.random() for _ in range(4)] for _ in range(1100)]
    lines = []
    for i, v in enumerate(samples):
        lines.extend([json.dumps({"index": {"_id": str(i)}}), json.dumps({"emb": v})])
    for port in (OURS[1], STOCK[1]):
        ck.req(port, "PUT", "/train-sample", {
            "settings": {"index.knn": True, "number_of_shards": 1, "number_of_replicas": 0},
            "mappings": {"properties": {"emb": {"type": "knn_vector", "dimension": 4,
                         "method": {"engine": "lucene", "space_type": "l2", "name": "hnsw"}}}}})
        r = ck.req(port, "POST", "/train-sample/_bulk?refresh=true", "\n".join(lines) + "\n", ndjson=True)
        assert not r["errors"], str(r)[:300]
    for name, bits, magic in (("ivf", 0, b"IwFl"), ("ivf", 4, b"IwPQ"), ("hnsw", 8, b"IHNp")):
        model = f"shared-{name}-{bits}"
        params = {"nlist": 4} if name == "ivf" else {"m": 4, "ef_construction": 100}
        if bits:
            params["encoder"] = {"name": "pq", "parameters": {"m": 2, "code_size": bits}}
        body = {**TRAIN, "training_index": "train-sample", "description": "shared vectors", "search_size": 128, "max_training_vector_count": 1024,
                "method": {"name": name, "engine": "faiss", "space_type": "l2", "parameters": params}}
        docs = []
        for port in (OURS[1], STOCK[1]):
            doc = train(port, model, body)
            docs.append(doc)
            assert base64.b64decode(doc["model_blob"])[:4] == magic, (port, model)
            for target in ("first-shared", "second-shared"):
                settings = {"index.knn": True, "number_of_shards": 1, "number_of_replicas": 0}
                if port == OURS[1]:
                    settings["index.engine.accelerated"] = True
                path = "/" + target
                field = {"type": "knn_vector", "model_id": model}
                ck.req(port, "PUT", path, {"settings": settings, "mappings": {"properties": {"emb": field}}})
                saved = ck.req(port, "GET", path + "/_mapping")[target]["mappings"]["properties"]["emb"]
                assert saved["model_id"] == model, saved
                for start in (0, 80):
                    data = "\n".join(lines[start:start + 80]) + "\n"
                    r = ck.req(port, "POST", path + "/_bulk?refresh=true", data, ndjson=True)
                    assert not r["errors"], str(r)[:500]
                merged = ck.req(port, "POST", path + "/_forcemerge?max_num_segments=1")
                assert merged["_shards"]["successful"] == 1, (port, model, target, merged)
                ck.req(port, "POST", path + "/_refresh")
                if port == OURS[1]:
                    check_shared_files(port, target, base64.b64decode(doc["model_blob"]))
                    if name == "ivf" and bits == 4 and target == "first-shared":
                        nodectl.restart(OURS[0])
                        ck.wait(port)
                        ck.req(port, "POST", path + "/_doc/new?refresh=true", {"emb": samples[89]})
                query = {"size": 5, "query": {"knn": {"emb": {"vector": samples[3], "k": 10}}}}
                hits = ck.req(port, "POST", path + "/_search", query)["hits"]["hits"]
                assert len(hits) == 5, (port, model, hits)
                if port == OURS[1]:
                    assert error(port, "DELETE", MODELS + "/" + model)[0] != "ok"
                ck.req(port, "DELETE", path)
            result = ck.req(port, "DELETE", MODELS + "/" + model)
            assert result["result"] == "deleted", result
        for key in ("state", "dimension", "engine", "description", "space_type", "data_type"):
            if docs[0].get(key) != docs[1].get(key):
                failures.append(f"{model} {key}: {docs[0].get(key)} vs stock {docs[1].get(key)}")


def compare_models(failures):
    """The models API: stock's answers without a model index and with a restored one; train once and reuse the same model on different indexes."""
    calls = [("GET", f"{MODELS}/m1", None), ("DELETE", f"{MODELS}/m1", None), ("GET", f"{MODELS}/_search", None),
             ("POST", f"{MODELS}/_search", {"query": {"match_all": {}}}),
             ("POST", f"{MODELS}/_train", {}), ("GET", f"{MODELS}/_train", None),
             ("PUT", f"{MODELS}/m2/_train", {**TRAIN, "method": {"name": "ivf", "engine": "faiss"}}),
             ("POST", f"{MODELS}/_train", {"training_field": "emb", "dimension": 4, "method": {"name": "ivf"}}),
             ("POST", f"{MODELS}/_train", {"training_index": "vec-a", "dimension": 4, "method": {"name": "ivf"}}),
             ("POST", f"{MODELS}/_train", {"training_index": "vec-a", "training_field": "emb", "method": {"name": "ivf"}}),
             ("POST", f"{MODELS}/_train", {**TRAIN, "bogus": 1, "method": {"name": "ivf"}}),
             ("POST", f"{MODELS}/m2/_train", {**TRAIN, "method": {"name": "hnsw", "engine": "lucene"}}),
             ("POST", f"{MODELS}/m2/_train", {**TRAIN, "method": {"name": "hnsw", "engine": "faiss"}}),
             ("POST", f"{MODELS}/_train", {**TRAIN, "method": {"name": "hnsw"}}),
             ("POST", f"{MODELS}/_train", {**TRAIN, "method": {"name": "HNSW", "engine": "faiss"}}),
             ("POST", f"{MODELS}/_train", {**TRAIN, "method": {"name": "bogus"}}),
             ("POST", f"{MODELS}/_train", {**TRAIN, "training_index": "nope", "method": {"name": "ivf"}}),
             ("POST", f"{MODELS}/_train", {**TRAIN, "training_index": "nope", "method": {"name": "hnsw"}})]
    for method, path, body in calls:
        same_answer(method, path, failures, body)
    compare_training(failures)
    for body in ({**TRAIN, "mode": "on_disk"},
                 {**TRAIN, "compression_level": "32x"}):
        got = error(OURS[1], "POST", f"{MODELS}/_train", body)
        if got[0] != 400 or "faiss" not in str(got[-1]):
            failures.append(f"train {json.dumps(body)}: ours {got}, expected a 400 naming faiss")
    for port in (OURS[1], STOCK[1]):
        ck.req(port, "PUT", "/.opensearch-knn-models/_doc/m1?refresh=true", MODEL_DOC)
    got = ck.req(OURS[1], "GET", f"{MODELS}/m1")
    want = ck.req(STOCK[1], "GET", f"{MODELS}/m1")
    if got != want or list(got) != list(want):
        failures.append(f"GET model: ours {got}, stock {want}")
    a = ck.req(OURS[1], "GET", f"{MODELS}/_search?q=state:failed")["hits"]["hits"]
    b = ck.req(STOCK[1], "GET", f"{MODELS}/_search?q=state:failed")["hits"]["hits"]
    if [h["_source"] for h in a] != [h["_source"] for h in b]:
        failures.append(f"model search: ours {a}, stock {b}")
    for method, path in (("GET", f"{MODELS}/nope"), ("DELETE", f"{MODELS}/nope")):
        same_answer(method, path, failures)
    o, s = ck.req(OURS[1], "DELETE", f"{MODELS}/m1"), ck.req(STOCK[1], "DELETE", f"{MODELS}/m1")
    if o != s:
        failures.append(f"DELETE model: ours {o}, stock {s}")
    same_answer("GET", f"{MODELS}/m1", failures)
    for port in (OURS[1], STOCK[1]):
        ck.req(port, "DELETE", "/train-sample")
    # An undersized sample fails asynchronously. Automatic IDs can be
    # polled and reused after deletion, just like caller-supplied IDs.
    body = {**TRAIN, "data_type": "float", "engine": "faiss", "max_training_vector_count": 2,
            "method": {"name": "ivf", "parameters": {"nlist": 4}}}
    assigned = ck.req(OURS[1], "POST", MODELS + "/_train", body)["model_id"]
    for _ in range(100):
        doc = ck.req(OURS[1], "GET", MODELS + "/" + assigned)
        if doc["state"] != "training":
            break
        time.sleep(.1)
    assert doc["state"] == "failed" and doc["error"], doc
    # GET can see the failed document before the cluster manager publishes
    # that same training attempt's final catalogue entry. Require both
    # before the single conditional delete, keeping conflicts observable.
    for _ in range(100):
        meta = ck.req(OURS[1], "GET", "/_cluster/state/metadata/.opensearch-knn-models")
        catalogue = meta["metadata"]["indices"][".opensearch-knn-models"].get("knn-models", {})
        entry = catalogue.get(assigned, "").split(",", 5)
        if entry[3:5] == ["failed", doc["timestamp"]]:
            break
        time.sleep(.1)
    else:
        raise RuntimeError(f"model {assigned} failed without publishing matching metadata: {entry[:5]}")
    deleted = ck.req(OURS[1], "DELETE", MODELS + "/" + assigned)
    assert deleted == {"model_id": assigned, "result": "deleted"}, deleted
    return len(calls) + 9


def main():
    keep = "--keep" in sys.argv
    zips = glob.glob(os.path.join(ROOT, "opensearch-plugin", "build", "distributions", "accelerated-search-*.zip"))
    if not zips:
        sys.exit("no plugin zip: run gradle -p opensearch-plugin bundlePlugin")
    image = "plugin"  # the nodectl variant: the pinned OpenSearch with the built plugin zip
    ck.start(OURS[0], OURS[1], image)
    ck.start(STOCK[0], STOCK[1], "stock")
    failures = []
    try:
        ck.wait(OURS[1])
        ck.wait(STOCK[1])
        for port in (OURS[1], STOCK[1]):
            setup(port)
        stats = ["/_plugins/_knn/stats", "/_plugins/_knn/stats/knn_query_requests",
                 "/_plugins/_knn/stats/graph_stats", "/_plugins/_knn/stats/knn_query_requests,hit_count",
                 "/_plugins/_knn/stats?stat=knn_query_requests", "/_plugins/_knn/_local/stats",
                 "/_plugins/_knn/_all/stats/_all"]
        for path in stats:
            compare_stats(path, failures)
        calls = [("GET", "/_plugins/_knn/stats/bogus"), ("GET", "/_plugins/_knn/stats/hit_coutn"),
                 ("GET", "/_plugins/_knn/stats/_all,hit_count"),
                 ("GET", "/_plugins/_knn/warmup/vec-a"), ("GET", "/_plugins/_knn/warmup/vec-a,vec-b"),
                 ("GET", "/_plugins/_knn/warmup/vec-*"), ("GET", "/_plugins/_knn/warmup/plain"),
                 ("GET", "/_plugins/_knn/warmup/missing"), ("POST", "/_plugins/_knn/clear_cache/vec-a"),
                 ("POST", "/_plugins/_knn/clear_cache/plain"), ("POST", "/_plugins/_knn/clear_cache/missing")]
        for method, path in calls:
            same_answer(method, path, failures)
        models = compare_models(failures)
        mappings = compare_mappings(failures)
        explains = compare_explain(failures)
        reads = compare_sources(failures)
        fields = compare_fields(failures)
        print(f"{len(stats)} stats calls, {len(calls)} warmup/clear_cache/error calls, {models} model calls, {mappings} mappings, "
              f"{explains} explains, {reads} _source reads, {fields} field fetches compared")
    finally:
        if not keep:
            for name in (OURS[0], STOCK[0]):
                nodectl.rm(name)
    if failures:
        print("\n".join(failures))
        sys.exit(1)
    print("ok")


if __name__ == "__main__":
    main()
