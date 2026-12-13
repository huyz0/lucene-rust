#!/usr/bin/env python3
"""Mixed cluster: stock 3.9.0 nodes (s1 data, s2 cluster manager+data, bundled k-NN/neural/ml-commons) and
one node with accelerated-search (p1: data+ingest). Parts a-i, k pick checks (python3 mixed_cluster.py abcdefghi).
Part w runs e with a single ML worker per model, one stock and one accelerated."""
import json, os, random, sys, time, urllib.request, urllib.error, subprocess, threading, http.server
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import nodectl

PORTS = {"s1": 9201, "s2": 9202, "p1": 9203, "s3": 9204}
TP = {"s1": 9301, "s2": 9302, "p1": 9303, "s3": 9304}
REPO = os.environ.get("MIXED_WORK", "/tmp/mixed") + "/repo"
OUT = []


def say(*a):
    s = " ".join(str(x) for x in a)
    print(s, flush=True)
    OUT.append(s)


def req(node, method, path, body=None, nd=False, timeout=120):
    data = None
    h = {}
    if body is not None:
        data = body.encode() if isinstance(body, str) else json.dumps(body).encode()
        h["content-type"] = "application/x-ndjson" if nd else "application/json"
    r = urllib.request.Request(f"http://127.0.0.1:{PORTS[node]}{path}", data=data, method=method, headers=h)
    try:
        with urllib.request.urlopen(r, timeout=timeout) as resp:
            return resp.status, json.load(resp)
    except urllib.error.HTTPError as e:
        t = e.read().decode()
        try:
            return e.code, json.loads(t)
        except ValueError:
            return e.code, {"raw": t}
    except Exception as e:  # noqa
        return -1, {"error": str(e)}


def any_up(method, path, body=None, nd=False):
    for n in PORTS:
        if n in DOWN:
            continue
        st, o = req(n, method, path, body, nd)
        if st != -1:
            return st, o
    return -1, {}


DOWN = set()


def start(name, variant, roles=None):
    nodectl.run(name, variant, PORTS[name], transport=TP[name], heap="768m", wait=False, lib=(os.environ.get("PLUGIN_LIB") if variant == "plugin" else None),
                settings=["cluster.name=mixed",
                          "discovery.seed_hosts=127.0.0.1:9301,127.0.0.1:9302,127.0.0.1:9303",
                          "cluster.initial_cluster_manager_nodes=" + os.environ.get("MASTERS", "s2"),
                          f"path.repo={REPO}",
                          ]
                         + (os.environ.get("PLUGIN_SETTINGS", "").split(",") if variant == "plugin" and os.environ.get("PLUGIN_SETTINGS") else [])
                         + ([f"node.roles={roles}"] if roles else []))


def wait_nodes(n, timeout=240):
    t = time.time() + timeout
    while time.time() < t:
        st, o = any_up("GET", "/_cluster/health?timeout=2s")
        if st == 200 and o.get("number_of_nodes", 0) >= n:
            return True
        time.sleep(2)
    return False


def shards(idx):
    st, o = any_up("GET", f"/_cat/shards/{idx}?format=json&h=shard,prirep,state,node,unassigned.reason")
    return o if st == 200 else []


def wait_state(idx, want, timeout=180):
    t = time.time() + timeout
    while time.time() < t:
        rows = shards(idx)
        if rows and all(r["state"] == "STARTED" for r in rows) and len(rows) >= want:
            return True
        time.sleep(2)
    return False


def bulk(node, idx, ops):
    lines = []
    for op in ops:
        lines.append(json.dumps(op[0]))
        if op[1] is not None:
            lines.append(json.dumps(op[1]))
    st, o = req(node, "POST", f"/{idx}/_bulk?refresh=true", "\n".join(lines) + "\n", nd=True)
    err = [i for i in o.get("items", []) if list(i.values())[0].get("status", 200) >= 300] if st == 200 else ["bulk " + str(st)]
    return err


def copy_view(idx, node_name, nodes_for_query):
    """count and sum(v) as read from node_name's own copy."""
    st, o = req(nodes_for_query, "POST", f"/{idx}/_search?preference=_only_nodes:{node_name}",
                {"size": 0, "track_total_hits": True, "aggs": {"s": {"sum": {"field": "v"}}}})
    if st != 200:
        return ("ERR", st, json.dumps(o)[:160])
    return (o["hits"]["total"]["value"], int(o["aggregations"]["s"]["value"]))


class Model:
    def __init__(self):
        self.d = {}
        self.n = 0
        self.r = random.Random(7)

    def ops(self, adds, upd, dele, idx_node=None):
        ops = []
        for _ in range(adds):
            self.n += 1
            i = str(self.n)
            v = self.r.randint(1, 1000)
            self.d[i] = v
            ops.append(({"index": {"_id": i}}, {"v": v, "t": f"doc {i}"}))
        keys = list(self.d)
        for i in self.r.sample(keys, min(upd, len(keys))):
            v = self.r.randint(1, 1000)
            self.d[i] = v
            ops.append(({"index": {"_id": i}}, {"v": v, "t": f"upd {i}"}))
        for i in self.r.sample(list(self.d), min(dele, len(self.d))):
            del self.d[i]
            ops.append(({"delete": {"_id": i}}, None))
        return ops

    def expect(self):
        return (len(self.d), sum(self.d.values()))


def check_copies(idx, model, label, nodes):
    exp = model.expect()
    res = {}
    for n in nodes:
        coord = next(x for x in PORTS if x not in DOWN)
        res[n] = copy_view(idx, n, coord)
    ok = all(v == exp for v in res.values())
    for n in nodes:
        try:
            coord = next(x for x in PORTS if x not in DOWN)
            st, o = req(coord, "POST", f"/{idx}/_search?preference=_only_nodes:{n}", {"size": 10000, "_source": ["t"], "query": {"match_all": {}}})
            bad = [h["_id"] for h in o["hits"]["hits"] if not h["_source"]["t"].endswith(" " + h["_id"])]
            ids = [h["_id"] for h in o["hits"]["hits"]]
            extra = [i for i in ids if i not in model.d]
            say(f"    id/source check {n}: hits {len(ids)} id!=source {len(bad)} not-in-model {len(extra)} sample {extra[:5]}")
        except Exception as e:
            say("    id check failed", e)
    if not ok and os.environ.get("SNAP") and "after failover" in label:
        coord = next(x for x in PORTS if x not in DOWN)
        st, o = req(coord, "GET", f"/{idx}/_settings")
        uid = o[idx]["settings"]["index"]["uuid"]
        for n in nodes:
            subprocess.call(f"rm -rf /tmp/snap_{n}; cp -r ~/os-native/nodes/{n}/data/nodes/0/indices/{uid}/0/index /tmp/snap_{n}", shell=True)
    say(f"  [{'OK' if ok else 'DIFF'}] {label}: expected {exp}; per-copy {res}")
    return ok


def primary_of(idx):
    for r in shards(idx):
        if r["prirep"] == "p":
            return r["node"]


def engines(node):
    st, o = req(node, "GET", "/_plugins/accelerated/stats")
    return o.get("engines") if st == 200 else f"no stats ({st})"


# ----------------------------------------------------------------------------------------------
def part_a():
    say("\n== A. peer recovery / failover between a stock node and the plugin node")
    idx = "a1"
    st, o = req("s1", "PUT", f"/{idx}", {"settings": {"number_of_shards": 1, "number_of_replicas": 1,
                                                         "index.routing.allocation.include._name": "s1,p1"},
                                          "mappings": {"properties": {"v": {"type": "long"}, "t": {"type": "text"}}}})
    say("  create", st, o.get("acknowledged"))
    wait_state(idx, 2)
    say("  copies:", [(r["node"], r["prirep"]) for r in shards(idx)], "p1 engines:", engines("p1"))
    m = Model()
    e = bulk("s1", idx, m.ops(3000, 0, 0))
    e += bulk("s1", idx, m.ops(500, 300, 200))
    say("  bulk errors:", e[:3])
    check_copies(idx, m, "initial (index via stock node)", ["s1", "p1"])
    for rnd in range(2):
        for target in ("p1", "s1"):
            prim = primary_of(idx)
            if prim != target:
                other = prim
                nodectl.stop(other) if hasattr(nodectl, "stop") else None
                DOWN.add(other)
                t = time.time() + 120
                while time.time() < t and primary_of(idx) != target:
                    time.sleep(2)
                say(f"  stopped {other}; primary now {primary_of(idx)}")
                coord = target
                bulk(coord, idx, m.ops(500, 200, 100))
                check_copies(idx, m, f"after failover to {target}, writes while {other} down", [target])
                nodectl.start(other)
                DOWN.discard(other)
                ok = wait_state(idx, 2, 240)
                say(f"  {other} rejoined, recovery as replica from {target} primary: green={ok}")
                bulk(coord, idx, m.ops(300, 100, 50))
                check_copies(idx, m, f"{other} replica (recovered from {target}) after more writes", ["s1", "p1"])
    # a fresh replica by file copy from each primary type
    for prim_node in ("p1", "s1"):
        if primary_of(idx) != prim_node:
            continue
    req("s1", "PUT", f"/{idx}/_settings", {"index.routing.allocation.include._name": "s1,s2,p1", "index.number_of_replicas": 2})
    ok = wait_state(idx, 3, 240)
    say(f"  added second replica on s2 (primary on {primary_of(idx)}): started={ok}")
    check_copies(idx, m, "three copies", ["s1", "s2", "p1"])
    st, o = req("s1", "POST", f"/{idx}/_forcemerge?max_num_segments=1")
    say("  force merge via stock node:", st, "shards", o.get("_shards"))
    check_copies(idx, m, "after force merge", ["s1", "s2", "p1"])
    return m


def part_b(m):
    say("\n== B. snapshot / restore across node types")
    os.makedirs(REPO, exist_ok=True)
    os.system(f"chmod -R 777 {REPO}")
    st, o = req("s1", "PUT", "/_snapshot/r", {"type": "fs", "settings": {"location": REPO}})
    say("  repo register:", st, json.dumps(o)[:150])
    # snapshot of an index whose only copy is on p1, restored onto stock only
    req("s1", "PUT", "/b_p", {"settings": {"number_of_shards": 1, "number_of_replicas": 0,
                                            "index.routing.allocation.include._name": "p1"},
                               "mappings": {"properties": {"v": {"type": "long"}, "t": {"type": "text"}}}})
    wait_state("b_p", 1)
    mp = Model()
    bulk("p1", "b_p", mp.ops(3000, 300, 100))
    st, o = req("s1", "PUT", "/_snapshot/r/snap_p?wait_for_completion=true", {"indices": "b_p"})
    say("  snapshot of plugin-node index:", st, o.get("snapshot", {}).get("state"), o.get("snapshot", {}).get("shards"))
    st, o = req("s1", "POST", "/_snapshot/r/snap_p/_restore?wait_for_completion=true",
                {"indices": "b_p", "rename_pattern": "b_p", "rename_replacement": "b_p_on_stock",
                 "index_settings": {"index.routing.allocation.include._name": "s2"}})
    say("  restore of it onto stock node:", st, json.dumps(o)[:150])
    wait_state("b_p_on_stock", 1)
    check_copies("b_p_on_stock", mp, "restored on stock node s2", ["s2"])
    st, o = req("s1", "POST", "/_snapshot/r/snap_p/_restore?wait_for_completion=true",
                {"indices": "b_p", "rename_pattern": "b_p", "rename_replacement": "b_p_on_plugin",
                 "index_settings": {"index.routing.allocation.include._name": "p1"}})
    wait_state("b_p_on_plugin", 1)
    check_copies("b_p_on_plugin", mp, "restored on plugin node p1", ["p1"])
    # snapshot of the mixed index a1 (replicated on all), restore onto each type
    st, o = req("s2", "PUT", "/_snapshot/r/snap_a?wait_for_completion=true", {"indices": "a1"})
    say("  snapshot of a1 (3 copies, taken via stock):", st, o.get("snapshot", {}).get("state"))
    for node in ("p1", "s2"):
        nm = f"a1_on_{node}"
        req("s1", "POST", "/_snapshot/r/snap_a/_restore?wait_for_completion=true",
            {"indices": "a1", "rename_pattern": "a1", "rename_replacement": nm,
             "index_settings": {"index.routing.allocation.include._name": node, "index.number_of_replicas": 0}})
        wait_state(nm, 1)
        check_copies(nm, m, f"a1 restored on {node}", [node])
    # snapshot taken by the plugin node as the coordinator
    st, o = req("p1", "PUT", "/_snapshot/r/snap_by_p1?wait_for_completion=true", {"indices": "a1"})
    say("  snapshot request sent to plugin node:", st, o.get("snapshot", {}).get("state"))


def part_c():
    say("\n== C. plugin-only formats, mappings and settings next to stock nodes")
    # Adaptive90: clustered numeric column on the plugin node, replica on a stock node
    idx = "c_adapt"
    req("p1", "PUT", f"/{idx}", {"settings": {"number_of_shards": 1, "number_of_replicas": 0,
                                               "index.routing.allocation.include._name": "p1"},
                                  "mappings": {"properties": {"ts": {"type": "long"}, "v": {"type": "long"}}}})
    wait_state(idx, 1)
    ops = []
    for i in range(100000):
        ops.append(({"index": {}}, {"ts": 1700000000000 + i * 1000, "v": random.randint(0, 1 << 30)}))
        if len(ops) == 5000:
            bulk("p1", idx, ops)
            ops = []
    req("p1", "POST", f"/{idx}/_flush?force=true")
    req("p1", "POST", f"/{idx}/_forcemerge?max_num_segments=1")
    d = nodectl.data_dir("p1")
    res = subprocess.run(f"grep -rl Adaptive90 {d} 2>/dev/null | head -3", shell=True, capture_output=True, text=True).stdout.strip()
    say("  files naming Adaptive90 in p1's data dir:", res.replace("\n", " ") or "none")
    req("s1", "PUT", f"/{idx}/_settings", {"index.number_of_replicas": 1, "index.routing.allocation.include._name": "p1,s1"})
    time.sleep(20)
    say("  add replica on stock s1 ->", [(r["node"], r["prirep"], r["state"], r.get("unassigned.reason")) for r in shards(idx)])
    st, o = req("s1", "GET", "/_cluster/allocation/explain", {"index": idx, "shard": 0, "primary": False})
    say("  allocation explain:", json.dumps(o)[:400])
    # settings / mappings the plugin adds, through stock and plugin coordinators
    cases = [
        ("explicit index.engine.accelerated=true", {"settings": {"index.engine.accelerated": True}}),
        ("hex_id mapping", {"mappings": {"properties": {"x": {"type": "hex_id"}}}}),
        ("index.codec.adaptive_doc_values=true", {"settings": {"index.codec.adaptive_doc_values": True}}),
        ("index.search.accelerated=false", {"settings": {"index.search.accelerated": False}}),
        ("index.knn.target_recall", {"settings": {"index.knn": True, "index.knn.target_recall": 0.9}}),
    ]
    for label, body in cases:
        for coord in ("s1", "p1"):
            name = "c_" + str(abs(hash((label, coord))))[:6]
            st, o = req(coord, "PUT", f"/{name}", body)
            tail = json.dumps(o)[:140]
            time.sleep(3)
            rows = shards(name) if st == 200 else []
            say(f"  create via {coord} [{label}] -> {st} {tail} | shards {[(r['node'], r['prirep'], r['state']) for r in rows]}")
            req("s1", "DELETE", f"/{name}")


def vecs(n, dim=4, seed=1):
    r = random.Random(seed)
    return [[round(r.random(), 4) for _ in range(dim)] for _ in range(n)]


def knn_query(node, idx, vec, pref=None, k=5):
    p = f"?preference=_only_nodes:{pref}" if pref else ""
    st, o = req(node, "POST", f"/{idx}/_search{p}", {"size": k, "query": {"knn": {"vec": {"vector": vec, "k": k}}}, "_source": False})
    if st != 200:
        return ("ERR", st, json.dumps(o)[:200])
    return [h["_id"] for h in o["hits"]["hits"]]


def part_d():
    say("\n== D. k-NN across node types")
    V = vecs(300)
    for engine, extra in (("faiss(default)", {}), ("lucene", {"engine": "lucene"})):
        for origin in ("stock-first", "plugin-first"):
            idx = f"d_{engine[:5]}_{origin[:5]}".replace("(", "").replace(")", "")
            first, second = ("s1", "p1") if origin == "stock-first" else ("p1", "s1")
            method = {"name": "hnsw", "space_type": "l2", "parameters": {}}
            method.update(extra)
            st, o = req("s1", "PUT", f"/{idx}", {"settings": {"index.knn": True, "number_of_shards": 1, "number_of_replicas": 0,
                                                              "index.routing.allocation.include._name": first},
                                                 "mappings": {"properties": {"vec": {"type": "knn_vector", "dimension": 4, "method": method}}}})
            say(f"  [{idx}] create ({engine}, primary first on {first}):", st, json.dumps(o)[:120])
            wait_state(idx, 1)
            ops = []
            for i, v in enumerate(V):
                ops.append(({"index": {"_id": str(i)}}, {"vec": v}))
            e = bulk("s1", idx, ops)
            req("s1", "POST", f"/{idx}/_flush?force=true")
            base = knn_query("s1", idx, V[0])
            say(f"    indexed 300 vectors via stock coordinator, errors={e[:2]}; knn from {first}: {base}")
            req("s1", "PUT", f"/{idx}/_settings", {"index.number_of_replicas": 1, "index.routing.allocation.include._name": "s1,p1"})
            ok = wait_state(idx, 2, 120)
            rows = [(r["node"], r["prirep"], r["state"], r.get("unassigned.reason")) for r in shards(idx)]
            say(f"    replica on {second}: started={ok} {rows}")
            if not ok:
                say(f"  [DIFF] {idx}: the replica on {second} did not start")
            if ok:
                for n in ("s1", "p1"):
                    say(f"    knn answered by {n}'s copy (coordinator s2): {knn_query('s2', idx, V[0], n)}")
                    say(f"    ... coordinator p1 asking {n}'s copy: {knn_query('p1', idx, V[0], n)}")
            else:
                st, o = req("s1", "GET", "/_cluster/allocation/explain", {"index": idx, "shard": 0, "primary": False})
                say("    explain:", json.dumps(o)[:500])
                # does the primary still answer?
                say(f"    primary-only knn from stock coordinator: {knn_query('s1', idx, V[0])}")


# ---- mock embedding server -------------------------------------------------------------------
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_POST(self):
        n = int(self.headers.get("content-length", 0))
        body = json.loads(self.rfile.read(n) or b"{}")
        inp = body.get("input", [])
        if isinstance(inp, str):
            inp = [inp]
        # The two worker fixtures reverse the first coordinate so a query
        # accidentally routed to the other model selects the wrong document.
        sign = -1 if body.get("model") == "mock-p1" else 1
        data = [{"object": "embedding", "index": i, "embedding": [sign * 0.125 * (len(t) % 7 + 1), -0.5, 0.01 * i, 2.0]} for i, t in enumerate(inp)]
        out = json.dumps({"object": "list", "data": data, "model": "m", "usage": {"total_tokens": 3}}).encode()
        self.send_response(200)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(out)))
        self.end_headers()
        self.wfile.write(out)


def task(node, tid, timeout=120):
    t = time.time() + timeout
    while time.time() < t:
        st, o = req(node, "GET", f"/_plugins/_ml/tasks/{tid}")
        if st == 200 and o.get("state") in ("COMPLETED", "FAILED", "COMPLETED_WITH_ERROR"):
            return o
        time.sleep(1)
    return {"state": "TIMEOUT"}


def register_deploy(node, label, worker=None):
    body = {"name": f"remote-{label}", "function_name": "remote", "description": "mock",
            "model_config": {"model_type": "text_embedding", "embedding_dimension": 4, "framework_type": "SENTENCE_TRANSFORMERS",
                             "additional_config": {"space_type": "l2"}},
            "connector": {"name": "mock", "description": "m", "version": "1", "protocol": "http",
                          "parameters": {"model": f"mock-{label}"}, "credential": {"k": "v"},
                          "actions": [{"action_type": "predict", "method": "POST",
                                       "url": "http://127.0.0.1:8767/v1/embeddings",
                                       "headers": {"content-type": "application/json"},
                                       "request_body": "{ \"input\": ${parameters.input}, \"model\": \"${parameters.model}\" }",
                                       "pre_process_function": "connector.pre_process.openai.embedding",
                                       "post_process_function": "connector.post_process.openai.embedding"}]}}
    st, o = req(node, "POST", "/_plugins/_ml/models/_register", body)
    if st != 200:
        return None, f"register {st} {json.dumps(o)[:200]}"
    t = task(node, o["task_id"])
    mid = t.get("model_id")
    if t.get("state") != "COMPLETED" or not mid:
        return None, f"register={t.get('state')} {t.get('error', '')}"
    plan = {"node_ids": [worker]} if worker else None
    st, o = req(node, "POST", f"/_plugins/_ml/models/{mid}/_deploy", plan)
    t2 = task(node, o.get("task_id", "")) if st == 200 else {"state": f"deploy {st} {json.dumps(o)[:150]}"}
    if t2.get("state") != "COMPLETED":
        return None, f"deploy={t2.get('state')} {t2.get('error', '')}"
    return mid, f"register={t.get('state')} deploy={t2.get('state')} {t2.get('error','')}"


def predict(node, mid):
    st, o = req(node, "POST", f"/_plugins/_ml/models/{mid}/_predict", {"parameters": {"input": ["hello world"]}})
    if st != 200:
        return f"{st} {json.dumps(o)[:200]}"
    try:
        return o["inference_results"][0]["output"][0]["data"]
    except Exception:
        return json.dumps(o)[:200]


def check_hits(label, response, expected):
    status, result = response
    shards_info = result.get("_shards", {})
    hits = result.get("hits", {}).get("hits", [])
    ids = [hit.get("_id") for hit in hits]
    if (status != 200 or result.get("timed_out") is not False or shards_info.get("failed") != 0
            or shards_info.get("successful") != 1 or shards_info.get("total") != 1
            or not all(isinstance(doc, str) for doc in ids) or sorted(ids) != sorted(expected)):
        say("[DIFF]", label, status, json.dumps(result)[:500])
    else:
        say(label, ids)


def check_worker(mid, worker):
    for coord in ("s1", "s2", "p1"):
        st, model = req(coord, "GET", f"/_plugins/_ml/models/{mid}")
        if (st != 200 or model.get("model_state") != "DEPLOYED"
                or model.get("planning_worker_nodes") != [worker]
                or model.get("current_worker_node_count") != 1):
            say("[DIFF] unexpected deployment", coord, mid, st, model.get("model_state"),
                model.get("planning_worker_nodes"), model.get("current_worker_node_count"))


def part_e(pinned=False):
    say("\n== E. ml-commons / neural across node types")
    workers = {}
    if pinned:
        st, nodes = req("s1", "GET", "/_nodes?filter_path=nodes.*.name,nodes.*.roles")
        workers = {node["name"]: key for key, node in nodes.get("nodes", {}).items() if "ml" in node["roles"]}
        if st != 200 or not {"s1", "p1"} <= workers.keys():
            raise RuntimeError("worker comparison requires s1 and p1 with the ml role")
    for n in ("s1", "p1"):
        st, o = req(n, "PUT", "/_cluster/settings", {"persistent": {"plugins.ml_commons.trusted_connector_endpoints_regex": [".*"],
                                                                       "plugins.ml_commons.connector.private_ip_enabled": True,
                                                                       **({"plugins.ml_commons.allow_custom_deployment_plan": True} if pinned else {}),
                                                                       **({"plugins.ml_commons.exclude_nodes._name": "p1"} if os.environ.get("EXCLUDE") else {})}})
        say(f"  cluster settings via {n}:", st, json.dumps(o)[:120])
        if st != 200 or not o.get("acknowledged"):
            say("[DIFF] cluster settings", n)
    ml = {}
    for n in ("s1", "p1"):
        mid, msg = register_deploy(n, n, workers.get(n))
        ml[n] = mid
        say(f"  model registered via {n}: id={mid} {msg}")
        if not mid:
            say("[DIFF] model unavailable via", n)
        elif pinned:
            say("  sole model worker", n, workers[n])
            check_worker(mid, workers[n])
    for mid_owner, mid in ml.items():
        if not mid:
            continue
        for n in ("s1", "s2", "p1"):
            result = predict(n, mid)
            say(f"  predict on model from {mid_owner} via {n}: {result}")
            if result != [-0.625 if mid_owner == "p1" else 0.625, -0.5, 0, 2]:
                say("[DIFF] wrong prediction", mid_owner, n)
    st, o = req("s1", "GET", "/_cat/plugins?format=json")
    say("  plugins per node:", sorted({(r['name'], r['component']) for r in o if 'ml' in r['component'] or 'neural' in r['component'] or 'knn' in r['component'] or 'accel' in r['component']}) if st == 200 else st)
    st, o = req("s1", "GET", "/_plugins/_ml/stats")
    say("  ml stats via stock:", st, json.dumps(o)[:300])
    # neural: text_embedding pipeline + neural query
    for mid_owner, mid in ml.items():
        if not mid:
            continue
        pipe = f"pl_{mid_owner}"
        idx = f"e_{mid_owner}"
        for coord in ("s1", "p1"):
            st, o = req(coord, "PUT", f"/_ingest/pipeline/{pipe}", {"processors": [{"text_embedding": {"model_id": mid, "field_map": {"text": "emb"}}}]})
            say(f"  pipeline text_embedding (model from {mid_owner}) created via {coord}: {st} {json.dumps(o)[:120]}")
            if st != 200 or not o.get("acknowledged"):
                say("[DIFF] pipeline", pipe, coord)
        st, o = req("s1", "PUT", f"/{idx}", {"settings": {"index.knn": True, "number_of_shards": 1, "number_of_replicas": 1,
                                                          "default_pipeline": pipe, "index.routing.allocation.include._name": "s1,p1"},
                                             "mappings": {"properties": {"text": {"type": "text"}, "emb": {"type": "knn_vector", "dimension": 4,
                                                          "method": {"name": "hnsw", "space_type": "l2", "engine": "lucene"}}}}})
        say(f"  neural index create {idx}: {st} {json.dumps(o)[:100]}")
        if st != 200 or not wait_state(idx, 2, 90):
            say("[DIFF] missing neural index copies", idx)
            continue
        # The mock maps lengths 1 and 5 to different coordinates. Probe both
        # with different words of the same lengths to rule out lexical matches.
        for ingest, text in (("s1", "a"), ("p1", "hello")):
            st, o = req(ingest, "PUT", f"/{idx}/_doc/{ingest}?refresh=true", {"text": text})
            say(f"    ingest via {ingest}: {st} {json.dumps(o)[:140]}")
            if st not in (200, 201) or o.get("_shards", {}).get("failed") != 0:
                say("[DIFF] ingest", idx, ingest)
        for coord in ("s1", "s2", "p1"):
            for copy in ("s1", "p1"):
                for text, expected in (("z", "s1"), ("world", "p1")):
                    query = {"size": 1, "query": {"neural": {"emb": {"query_text": text, "model_id": mid, "k": 1}}}}
                    result = req(coord, "POST", f"/{idx}/_search?preference=_only_nodes:{copy}", query)
                    check_hits(f"{idx} neural {coord} -> {copy} ({text})", result, [expected])
        if pinned:
            check_worker(mid, workers[mid_owner])


def part_f():
    say("\n== F. neural_sparse (query_tokens, seismic), hybrid, semantic across node types")
    # --- sparse: rank_features and a seismic sparse_vector index, copies on a stock and the plugin node
    docs = [{"id": str(i), "tokens": {"alpha": 1.0 + (i % 5), "beta": 0.5 + (i % 7), f"t{i % 11}": 2.0}} for i in range(200)]
    for kind in ("rank", "seismic"):
        for first, second in (("s1", "p1"), ("p1", "s1")):
            idx = f"f_{kind}_{first}"
            settings = {"number_of_shards": 1, "number_of_replicas": 0, "index.routing.allocation.include._name": first}
            if kind == "seismic":
                settings["index.sparse"] = True
                field = {"type": "sparse_vector", "method": {"name": "seismic", "parameters": {"n_postings": 4000, "cluster_ratio": 0.1, "summary_prune_ratio": 0.4, "approximate_threshold": 100}}}
            else:
                field = {"type": "rank_features"}
            st, o = req("s1", "PUT", f"/{idx}", {"settings": settings, "mappings": {"properties": {"emb": field}}})
            say(f"  [{idx}] create {st} {json.dumps(o)[:100] if st != 200 else ''}")
            wait_state(idx, 1)
            tok = {"alpha": "1", "beta": "2"}
            tk = (lambda t: {(tok.get(k) or str(100 + int(k[1:]))): v for k, v in t.items()}) if kind == "seismic" else (lambda t: t)
            e = bulk("s1", idx, [({"index": {"_id": d["id"]}}, {"emb": tk(d["tokens"])}) for d in docs])
            req("s1", "POST", f"/{idx}/_flush?force=true")
            req("s1", "POST", f"/{idx}/_forcemerge?max_num_segments=1")
            qt = {"alpha": 1.0, "beta": 0.5, "t3": 1.0}
            q = {"size": 5, "query": {"neural_sparse": {"emb": {"query_tokens": tk(qt)}}}, "_source": False}
            base = req("s1", "POST", f"/{idx}/_search", q)
            ids = lambda r: [h["_id"] for h in r[1].get("hits", {}).get("hits", [])] if r[0] == 200 else (r[0], json.dumps(r[1])[:150])
            say(f"    indexed (errors {e[:1]}); neural_sparse via s1 on {first}'s copy: {ids(base)}")
            req("s1", "PUT", f"/{idx}/_settings", {"index.number_of_replicas": 1, "index.routing.allocation.include._name": "s1,p1"})
            ok = wait_state(idx, 2, 100)
            say(f"    replica on {second}: started={ok} {[(r['node'], r['prirep'], r['state']) for r in shards(idx)]}")
            for coord in ("s2", "p1"):
                for copy in ("s1", "p1"):
                    r = req(coord, "POST", f"/{idx}/_search?preference=_only_nodes:{copy}", q)
                    say(f"    coordinator {coord} -> {copy}'s copy: {ids(r)}")
    # --- hybrid and semantic: a remote dense model (mock server), deployed on stock nodes, p1 excluded
    req("s1", "PUT", "/_cluster/settings", {"persistent": {"plugins.ml_commons.trusted_connector_endpoints_regex": [".*"],
                                                           "plugins.ml_commons.connector.private_ip_enabled": True,
                                                           "plugins.ml_commons.exclude_nodes._name": "p1",
                                                           "cluster.search.enabled_system_generated_factories": ["*"]}})
    mid, msg = register_deploy("s1", "f")
    say("  dense model via s1:", mid, msg)
    if not mid:
        say("[DIFF] semantic model unavailable")
    idx = "f_hybrid"
    req("s1", "PUT", "/_search/pipeline/norm", {"phase_results_processors": [{"normalization-processor": {
        "normalization": {"technique": "min_max"}, "combination": {"technique": "arithmetic_mean"}}}]})
    st, o = req("s1", "PUT", f"/{idx}", {"settings": {"index.knn": True, "number_of_shards": 2, "number_of_replicas": 1,
                                                       "index.routing.allocation.include._name": "s1,p1", "index.search.default_pipeline": "norm"},
                                          "mappings": {"properties": {"text": {"type": "text"}, "vec": {"type": "knn_vector", "dimension": 4,
                                                       "method": {"name": "hnsw", "space_type": "l2", "engine": "lucene"}}}}})
    say("  hybrid index:", st, json.dumps(o)[:100] if st != 200 else "")
    wait_state(idx, 4, 120)
    V = vecs(100, 4, 5)
    bulk("s1", idx, [({"index": {"_id": str(i)}}, {"text": f"word{i % 9} common", "vec": V[i]}) for i in range(100)])
    hq = {"size": 5, "query": {"hybrid": {"queries": [{"match": {"text": "word3 common"}}, {"knn": {"vec": {"vector": V[3], "k": 20}}}]}}, "_source": False}
    for coord in ("s1", "s2", "p1"):
        for copy in ("s1", "p1"):
            st, o = req(coord, "POST", f"/{idx}/_search?preference=_only_nodes:{copy}", hq)
            say(f"    hybrid coordinator {coord} -> {copy}'s copies: {st} " + (str([h['_id'] for h in o['hits']['hits']]) if st == 200 else json.dumps(o)[:220]))
    # semantic field
    if mid:
        idx = "f_semantic"
        st, o = req("s1", "PUT", f"/{idx}", {"settings": {"index.knn": True, "number_of_shards": 1, "number_of_replicas": 1, "index.routing.allocation.include._name": "s1,p1"},
                                              "mappings": {"properties": {"body": {"type": "semantic", "model_id": mid}}}})
        say("  semantic index:", st, json.dumps(o)[:160] if st != 200 else "")
        if st != 200 or not wait_state(idx, 2, 100):
            say("[DIFF] semantic index unavailable")
            return
        for ingest in ("s1", "p1"):
            st, o = req(ingest, "PUT", f"/{idx}/_doc/{ingest}?refresh=true", {"body": f"hello from {ingest}"})
            say(f"    semantic ingest via {ingest}: {st} {json.dumps(o)[:150] if st >= 300 else 'ok'}")
            if st not in (200, 201) or o.get("_shards", {}).get("failed") != 0:
                say("[DIFF] semantic ingest", ingest)
        for coord in ("s1", "s2", "p1"):
            for copy in ("s1", "p1"):
                st, o = req(coord, "POST", f"/{idx}/_search?preference=_only_nodes:{copy}", {"query": {"match": {"body": "hello"}}, "_source": False})
                check_hits(f"semantic {coord} -> {copy}", (st, o), ["s1", "p1"])


def part_i():
    say("\n== I. a stock node deploys, runs and undeploys a remote model on every node, the plugin node included")
    req("s1", "PUT", "/_cluster/settings", {"persistent": {"plugins.ml_commons.trusted_connector_endpoints_regex": [".*"],
                                                           "plugins.ml_commons.connector.private_ip_enabled": True,
                                                           "plugins.ml_commons.exclude_nodes._name": None}})
    mid, msg = register_deploy("s1", "i")
    say("  registered and deployed via s1:", mid, msg)
    if not mid:
        say("[DIFF] deployment unavailable", msg)
        return
    time.sleep(25)
    st, o = req("s1", "GET", f"/_plugins/_ml/models/{mid}")
    say(f"  model state after the sync-up job ran: {o.get('model_state')} on {o.get('current_worker_node_count')} of {o.get('planning_worker_node_count')} nodes")
    if o.get("model_state") != "DEPLOYED" or o.get("current_worker_node_count") != 3:
        say("  [DIFF] a stock deploy must end DEPLOYED on all three nodes")
    for n in ("s1", "s2", "p1"):
        res = []
        for _ in range(9):
            st, o = req(n, "POST", f"/_plugins/_ml/_predict/text_embedding/{mid}", {"text_docs": ["hello world"], "return_number": True, "target_response": ["sentence_embedding"]})
            res.append("ok" if st == 200 else f"{st} {json.dumps(o)[:120]}")
        say(f"  text_embedding predict via {n}, nine calls over the three workers: {sorted(set(res))}")
        if set(res) != {"ok"}:
            say(f"  [DIFF] predict via {n} failed on a worker")
    st, o = req("s1", "POST", f"/_plugins/_ml/models/{mid}/_undeploy")
    time.sleep(15)
    st, o2 = req("p1", "GET", f"/_plugins/_ml/models/{mid}")
    say(f"  undeploy via s1 -> {st}, state {o2.get('model_state')}")
    if o2.get("model_state") != "UNDEPLOYED":
        say("  [DIFF] a stock undeploy must end UNDEPLOYED")
    st, o = req("s1", "POST", f"/_plugins/_ml/models/{mid}/_deploy")
    time.sleep(15)
    st, o2 = req("p1", "GET", f"/_plugins/_ml/models/{mid}")
    say(f"  redeploy via s1 -> {st}, state {o2.get('model_state')} on {o2.get('current_worker_node_count')} nodes")
    if o2.get("model_state") != "DEPLOYED":
        say("  [DIFF] a stock redeploy must end DEPLOYED")
    st, h = any_up("GET", "/_cluster/health?timeout=3s")
    say(f"  cluster status {h.get('status')}")


def part_h(pair=("s1", "p1")):
    say(f"\n== H. segment replication, {pair[0]} and {pair[1]} as primaries")
    idx = "h_seg_" + "".join(pair)
    st, o = req("s1", "PUT", f"/{idx}", {"settings": {"number_of_shards": 1, "number_of_replicas": 1, "index.replication.type": "SEGMENT",
                                                       "index.routing.allocation.include._name": ",".join(pair)},
                                          "mappings": {"properties": {"v": {"type": "long"}, "t": {"type": "text"}}}})
    say("  create:", st, json.dumps(o)[:150] if st != 200 else "")
    wait_state(idx, 2)
    m = Model()
    bulk("s1", idx, m.ops(3000, 200, 100))
    req("s1", "POST", f"/{idx}/_refresh")
    time.sleep(3)
    say("  copies:", [(r["node"], r["prirep"], r["state"]) for r in shards(idx)])
    check_copies(idx, m, "segment replication, initial", list(pair))
    for rnd in range(2):
        for target in (pair[1], pair[0]):
            prim = primary_of(idx)
            if prim != target:
                nodectl.stop(prim)
                DOWN.add(prim)
                t = time.time() + 120
                while time.time() < t and primary_of(idx) != target:
                    time.sleep(2)
                say(f"  stopped {prim}; primary now {primary_of(idx)}")
                bulk(target, idx, m.ops(400, 100, 50))
                req(target, "POST", f"/{idx}/_refresh")
                check_copies(idx, m, f"primary {target} after failover", [target])
                nodectl.start(prim)
                DOWN.discard(prim)
                ok = wait_state(idx, 2, 240)
                time.sleep(3)
                say(f"  {prim} rejoined as segment-replication replica of {target}: started={ok}")
                bulk(target, idx, m.ops(200, 50, 20))
                req(target, "POST", f"/{idx}/_refresh")
                time.sleep(4)
                check_copies(idx, m, f"both copies after rejoin of {prim}", list(pair))
    st, o = req("s1", "POST", f"/{idx}/_forcemerge?max_num_segments=1")
    time.sleep(4)
    check_copies(idx, m, "after force merge", list(pair))


def part_g():
    say("\n== G. plugin node as the cluster manager (stock data nodes)")
    st, o = any_up("GET", "/_cat/cluster_manager?format=json")
    say("  cluster manager:", json.dumps(o))
    for label, body in [
        ("explicit index.engine.accelerated=true", {"settings": {"index.engine.accelerated": True, "number_of_replicas": 1}}),
        ("hex_id mapping", {"settings": {"number_of_replicas": 1}, "mappings": {"properties": {"x": {"type": "hex_id"}}}}),
        ("index.search.accelerated=false", {"settings": {"index.search.accelerated": False, "number_of_replicas": 1}}),
        ("plain index", {"settings": {"number_of_replicas": 1}, "mappings": {"properties": {"x": {"type": "keyword"}}}}),
    ]:
        name = "g_" + str(abs(hash(label)))[:5]
        st, o = req("p1", "PUT", f"/{name}", body)
        time.sleep(8)
        rows = shards(name) if st == 200 else []
        say(f"  create [{label}] via plugin master -> {st} {json.dumps(o)[:120] if st != 200 else ''} | shards {[(r['node'], r['prirep'], r['state'], r.get('unassigned.reason')) for r in rows]}")
        if label != "plain index":
            on_stock = [r for r in rows if r["node"] in ("s1", "s2")]
            primary = [r for r in rows if r["prirep"] == "p"]
            if on_stock or not primary or primary[0]["state"] != "STARTED" or primary[0]["node"] != "p1":
                say(f"  [DIFF] [{label}]: a plugin-only index must keep every copy on the plugin node (primary on p1, no copy on a stock node)")
        st, h = any_up("GET", "/_cluster/health?timeout=3s")
        say(f"    cluster status {h.get('status')} nodes {h.get('number_of_nodes')}")
    st, o = req("p1", "PUT", "/g_live", {"settings": {"number_of_replicas": 1}})
    wait_state("g_live", 2, 60)
    st, o = req("p1", "PUT", "/g_live/_settings", {"index.search.aggregation_segment_cache.enabled": True})
    time.sleep(10)
    rows = shards("g_live")
    say(f"  plain index with copies on stock nodes, then a plugin-only setting arrives -> {st} | shards {[(r['node'], r['prirep'], r['state']) for r in rows]}")
    st, h = any_up("GET", "/_cluster/health?timeout=3s")
    say(f"  cluster status {h.get('status')} (the stock copy keeps serving and ignores the setting)")
    if h.get("status") == "red" or any(r["state"] != "STARTED" for r in rows if r["prirep"] == "p"):
        say("  [DIFF] a plugin-only setting added to a live index must not fail a shard")
    st, ex = any_up("GET", "/_cluster/allocation/explain", {"index": "g_live", "shard": 0, "primary": False})
    say("  allocation explain:", json.dumps(ex)[:300])
    for n in ("s1", "s2"):
        log = open(os.path.expanduser(f"~/os-native/nodes/{n}/logs/mixed.log")).read()
        bad = [l for l in log.splitlines() if "unknown setting" in l or "No handler for type" in l or "failed to apply cluster state" in l.lower()]
        say(f"  {n} log lines about unknown settings / mapping types / failed cluster state: {len(bad)}", bad[:2])


def main():
    only = sys.argv[1] if len(sys.argv) > 1 else "abcde"
    os.makedirs(REPO, exist_ok=True)
    if not os.environ.get("REUSE"):
        for n in PORTS:
            nodectl.rm(n)
        ml = "ml" if os.environ.get("P1_ML") or "w" in only else None
        start("s1", "stock", roles="data,ingest,ml,remote_cluster_client")
        start("s2", "stock", roles=("" if os.environ.get("P1_MASTER") else "cluster_manager,") + "data,ingest,ml,remote_cluster_client")
        start("p1", "plugin", roles="data,ingest" + ("," + ml if ml else "")
              + (",cluster_manager" if os.environ.get("P1_MASTER") else ""))
    ok = wait_nodes(3, 300)
    st, o = any_up("GET", "/_cat/nodes?format=json&h=name,node.role,master,version")
    say("nodes:", json.dumps(o), "ready:", ok)
    if not ok:
        sys.exit("mixed cluster did not reach three nodes")
    st, o = any_up("GET", "/_cat/plugins?format=json&h=name,component,version")
    if "w" in only:
        installed = {(r["name"], r["component"]) for r in o} if st == 200 else set()
        expected = {(n, plugin) for n in ("s1", "s2") for plugin in ("opensearch-ml", "opensearch-neural-search")}
        expected.add(("p1", "accelerated-search"))
        if not expected <= installed:
            sys.exit(f"missing mixed-cluster plugins: {expected - installed}")
    say("plugins:", sorted({(r['name'], r['component']) for r in o}))
    m = None
    if "a" in only:
        m = part_a()
    if "b" in only:
        part_b(m or Model())
    if "c" in only:
        part_c()
    if "d" in only:
        part_d()
    if any(part in only for part in "ewfi"):
        with http.server.ThreadingHTTPServer(("127.0.0.1", 8767), H) as server:
            threading.Thread(target=server.serve_forever, daemon=True).start()
            try:
                if "w" in only or "e" in only:
                    part_e(pinned="w" in only)
                for part, run in (("f", part_f), ("i", part_i)):
                    if part in only:
                        run()
            finally:
                server.shutdown()
    if "h" in only:
        part_h()
    if "c" in only and False:
        pass
    if "k" in only:
        start("s3", "stock", roles="data,ingest")
        wait_nodes(4, 240)
        part_h(("s1", "s3"))
    if "g" in only:
        part_g()
    open(os.environ.get("MIXED_WORK", "/tmp/mixed") + "/result.txt", "w").write("\n".join(OUT))
    sys.exit(1 if any("[DIFF]" in line for line in OUT) else 0)


if __name__ == "__main__":
    cleanup = bool(os.environ.get("MIXED_CLEANUP"))
    if cleanup:
        if os.environ.get("REUSE") or any(os.path.exists(os.path.join(nodectl.NODE_HOME, "nodes", n)) for n in PORTS):
            sys.exit("MIXED_CLEANUP requires unused nodectl names s1, s2, s3 and p1 and no REUSE")
    try:
        main()
    finally:
        if cleanup:
            for node in PORTS:
                nodectl.rm(node)
