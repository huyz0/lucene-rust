#!/usr/bin/env python3
"""Realtime on a 3-node plugin cluster. usage: [START=1 PLUGIN_LIB=..] dist_check.py [test names...]  (nodes n1,n2,n3 on 9211-9213)"""
import json, os, sys, threading, time, uuid
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.expanduser("~/lucene-rust/opensearch-plugin/e2e"))
from realtime_lib import Api, bulk
import nodectl

P = {"n1": 9211, "n2": 9212, "n3": 9213}
nodes = {n: Api(port=p) for n, p in P.items()}
n1 = nodes["n1"]
results = []


def rec(name, ok, detail=""):
    results.append((name, ok, detail))
    print(("PASS " if ok else "FAIL ") + name, detail, flush=True)


def mk(name, shards=3, replicas=1, rt="0ms", segrep=False, refresh="-1", routing_required=False):
    n1.call("DELETE", f"/{name}")
    st = {"number_of_shards": shards, "number_of_replicas": replicas, "refresh_interval": refresh,
          "index.engine.accelerated": True}
    if rt:
        st.update({"index.search.realtime.enabled": True, "index.search.realtime.max_staleness": rt})
    if segrep:
        st["index.replication.type"] = "SEGMENT"
    m = {"properties": {"k": {"type": "keyword"}, "n": {"type": "long"}, "t": {"type": "text"}}}
    if routing_required:
        m["_routing"] = {"required": True}
    n1.ok("PUT", f"/{name}", {"settings": st, "mappings": m})
    n1.ok("GET", f"/_cluster/health/{name}?wait_for_status=green&timeout=60s")


def count_k(api, ix, k, pref=None, routing=None):
    q = f"/{ix}/_search?size=0&track_total_hits=true" + (f"&preference={pref}" if pref else "") + (f"&routing={routing}" if routing else "")
    s, d = api.call("POST", q, {"query": {"term": {"k": k}}})
    if s != 200:
        raise RuntimeError((s, d))
    return d["hits"]["total"]["value"]


def visibility(ix, label, iters=300, pref=None, searchers=("n1", "n2", "n3"), routing=None, want_zero_miss=True):
    miss = {s: 0 for s in searchers}
    total = 0
    names = list(nodes)
    for i in range(iters):
        w = nodes[names[i % 3]]
        k = uuid.uuid4().hex
        op = i % 4
        r = f"?routing={routing}&refresh=false" if routing else "?refresh=false"
        if op == 0:
            w.ok("PUT", f"/{ix}/_doc/{k}{r}", {"k": k, "n": i}); want = 1
        elif op == 1:
            w.ok("PUT", f"/{ix}/_doc/{k}{r}", {"k": "tmp", "n": i})
            w.ok("PUT", f"/{ix}/_doc/{k}{r}", {"k": k, "n": i}); want = 1
        elif op == 2:
            w.ok("PUT", f"/{ix}/_doc/{k}{r}", {"k": k, "n": i})
            w.ok("POST", f"/{ix}/_update/{k}{r}", {"doc": {"n": i + 1}}); want = 1
        else:
            w.ok("PUT", f"/{ix}/_doc/{k}{r}", {"k": k, "n": i})
            w.ok("DELETE", f"/{ix}/_doc/{k}{r}"); want = 0
        total += 1
        for s in searchers:
            if count_k(nodes[s], ix, k, pref, routing) != want:
                miss[s] += 1
    ok = (sum(miss.values()) == 0) if want_zero_miss else True
    rec(label, ok, f"first-search misses per coordinator {miss} of {total}")
    return miss


def wait_green(ix, t=90):
    n1.ok("GET", f"/_cluster/health/{ix}?wait_for_status=green&timeout={t}s")


def start_cluster():
    lib = os.environ.get("PLUGIN_LIB")
    for name in P:
        i = int(name[1])
        nodectl.run(name, "plugin", P[name], transport=9310 + i, heap="768m", wait=False, lib=lib,
                    settings=["discovery.seed_hosts=127.0.0.1:9311,127.0.0.1:9312,127.0.0.1:9313",
                              "cluster.initial_cluster_manager_nodes=n1,n2,n3"])
    for _ in range(120):
        try:
            if n1.ok("GET", "/_cluster/health")["number_of_nodes"] == 3:
                return
        except Exception:
            pass
        time.sleep(2)
    raise RuntimeError("cluster did not form")


def T_visibility_docrep():
    mk("v-docrep")
    visibility("v-docrep", "docrep strict 0ms: ack -> first search on every node, default copy choice")
    visibility("v-docrep", "docrep strict 0ms: preference=_replica", pref="_replica", iters=120)
    visibility("v-docrep", "docrep strict 0ms: preference=_primary", pref="_primary", iters=120)


def T_visibility_segrep():
    mk("v-segrep", segrep=True)
    visibility("v-segrep", "segrep strict 0ms: default (filter routes to primary)")
    visibility("v-segrep", "segrep strict 0ms: preference=_replica (inherent stale; informational)", pref="_replica", iters=60, want_zero_miss=False)
    mk("v-segrep-s", segrep=True, rt="20ms")
    visibility("v-segrep-s", "segrep 20ms: default (informational miss rate)", iters=120, want_zero_miss=False)


def T_visibility_shared():
    mk("v-shared", rt="20ms")
    visibility("v-shared", "docrep 20ms (informational miss rate)", iters=200, want_zero_miss=False)


def T_routing():
    mk("v-route", routing_required=True)
    visibility("v-route", "custom routing, strict, search with routing", routing="rkey", iters=150)
    s, d = n1.call("POST", "/v-route/_search", {"query": {"match_all": {}}})
    rec("routing_required: search without routing works", s == 200, f"status {s}")
    s, d = n1.call("GET", "/v-route/_doc/zzz")
    rec("routing_required: get without routing is 400", s == 400, f"status {s}")


def norm(d):
    d = json.loads(json.dumps(d))
    for h in d.get("hits", {}).get("hits", []):
        for f in ("_score", "_index", "_seq_no", "_primary_term", "_version", "_shard", "_node"):
            h.pop(f, None)
    for k in ("took", "_shards", "timed_out", "terminated_early"):
        d.pop(k, None)
    d.get("hits", {}).pop("max_score", None)
    return d


def T_multishard_equal():
    ix, ref = "m-live", "m-ref"
    mk(ix)
    mk(ref, rt=None)
    docs = [(i, {"k": f"g{i % 7}", "n": i, "t": f"alpha beta g{i % 13}"}) for i in range(3000)]
    for lo in range(0, 3000, 500):
        for name in (ix, ref):
            bulk(nodes["n2"], name, docs[lo:lo + 500])
    for name in (ix, ref):
        for i in range(0, 3000, 10):
            nodes["n3"].ok("DELETE", f"/{name}/_doc/{i}?refresh=false")
        for i in range(1, 3000, 10):
            nodes["n1"].ok("POST", f"/{name}/_update/{i}?refresh=false", {"doc": {"k": "upd", "n": i + 10000}})
    n1.ok("POST", f"/{ref}/_refresh")
    qs = {"match_all": {"size": 20, "sort": [{"n": "asc"}], "query": {"match_all": {}}},
          "term": {"size": 20, "sort": [{"n": "desc"}], "query": {"term": {"k": "upd"}}},
          "aggs": {"size": 0, "aggs": {"t": {"terms": {"field": "k"}}, "s": {"stats": {"field": "n"}}, "h": {"histogram": {"field": "n", "interval": 500}}}},
          "text_total": {"size": 5, "track_total_hits": True, "sort": [{"n": "asc"}], "query": {"match": {"t": "g3"}}},
          "range_count": {"size": 0, "track_total_hits": True, "query": {"range": {"n": {"gte": 1000, "lt": 2000}}}}}
    bad = []
    for coord in nodes:
        for qn, q in qs.items():
            a = nodes[coord].ok("POST", f"/{ix}/_search?track_total_hits=true", q)
            b = nodes[coord].ok("POST", f"/{ref}/_search?track_total_hits=true", q)
            if norm(a) != norm(b):
                bad.append((coord, qn))
                if len(bad) == 1:
                    print("  live", json.dumps(norm(a))[:600]); print("  ref ", json.dumps(norm(b))[:600])
    rec("multi-shard unrefreshed results equal refreshed reference (5 shapes x 3 coordinators)", not bad, str(bad))
    ca = n1.ok("POST", f"/{ix}/_count", {})["count"]
    cb = n1.ok("POST", f"/{ref}/_count", {})["count"]
    rec("_count equal", ca == cb, f"{ca} vs {cb}")

    def scroll_all(i):
        d = n1.ok("POST", f"/{i}/_search?scroll=1m", {"size": 250, "sort": ["_doc"], "_source": False})
        ids = []
        while d["hits"]["hits"]:
            ids += [h["_id"] for h in d["hits"]["hits"]]
            d = n1.ok("POST", "/_search/scroll", {"scroll": "1m", "scroll_id": d["_scroll_id"]})
        return sorted(ids)
    rec("scroll over all shards returns the same id set", scroll_all(ix) == scroll_all(ref))
    pit = n1.ok("POST", f"/{ix}/_search/point_in_time?keep_alive=2m")["pit_id"]
    p = {"size": 0, "track_total_hits": True, "pit": {"id": pit, "keep_alive": "2m"}}
    before = n1.ok("POST", "/_search", p)["hits"]["total"]["value"]
    for i in range(5000, 5100):
        n1.ok("PUT", f"/{ix}/_doc/{i}?refresh=false", {"k": "late", "n": i})
    after = n1.ok("POST", "/_search", p)["hits"]["total"]["value"]
    now = n1.ok("POST", f"/{ix}/_count", {})["count"]
    rec("PIT keeps its snapshot while unrefreshed writes continue", before == after and now == before + 100, f"pit {before}->{after}, live {now}")
    seen, sa = [], None
    pit2 = n1.ok("POST", f"/{ix}/_search/point_in_time?keep_alive=2m")["pit_id"]
    n_total = now
    while True:
        body = {"size": 400, "sort": [{"n": "asc"}, {"_id": "asc"}], "pit": {"id": pit2, "keep_alive": "2m"}}
        if sa:
            body["search_after"] = sa
        d = n1.ok("POST", "/_search", body)
        if not d["hits"]["hits"]:
            break
        seen += [h["_id"] for h in d["hits"]["hits"]]
        sa = d["hits"]["hits"][-1]["sort"]
        n1.ok("PUT", f"/{ix}/_doc/w{len(seen)}?refresh=false", {"k": "mid", "n": 999999})
    rec("PIT + search_after paging across shards, writes in between: no dup, no loss", len(seen) == len(set(seen)) == n_total, f"{len(seen)} unique {len(set(seen))} expected {n_total}")
    n1.ok("PUT", f"/{ix}/_doc/ubq1?refresh=false", {"k": "ubq", "n": 1})
    r = n1.ok("POST", f"/{ix}/_update_by_query?conflicts=proceed", {"query": {"term": {"k": "ubq"}}, "script": {"source": "ctx._source.n = 2"}})
    got = n1.ok("GET", f"/{ix}/_doc/ubq1")["_source"]["n"]
    rec("update_by_query on an unrefreshed doc (stock would only see refreshed docs)", got == 2 and r["updated"] == 1, f"updated {r['updated']} conflicts {r['version_conflicts']} n={got}")
    r = n1.ok("POST", f"/{ix}/_delete_by_query?conflicts=proceed", {"query": {"term": {"k": "late"}}})
    c = count_k(nodes["n3"], ix, "late")
    rec("delete_by_query then search: none left", c == 0 and r["deleted"] == 100, f"deleted {r['deleted']} left {c}")


def T_refresh_semantics():
    mk("r-sem", refresh="1s")
    t = time.time()
    n1.ok("PUT", "/r-sem/_doc/a?refresh=wait_for", {"k": "a"})
    el = time.time() - t
    rec("refresh=wait_for returns and doc visible", count_k(nodes["n2"], "r-sem", "a") == 1, f"{el*1000:.0f} ms")
    n1.ok("PUT", "/r-sem/_doc/b?refresh=true", {"k": "b"})
    rec("refresh=true then search sees doc", count_k(nodes["n3"], "r-sem", "b") == 1)
    n1.ok("PUT", "/r-sem/_doc/c?refresh=false", {"k": "c"})
    rec("refresh=false doc visible at once (realtime)", count_k(nodes["n3"], "r-sem", "c") == 1)
    n1.ok("POST", "/r-sem/_flush")
    rec("flush keeps docs visible", all(count_k(nodes[n], "r-sem", k) == 1 for n in nodes for k in "abc"))
    n1.ok("POST", "/r-sem/_forcemerge?max_num_segments=1")
    rec("forcemerge keeps docs visible", all(count_k(nodes[n], "r-sem", k) == 1 for n in nodes for k in "abc"))
    rec("realtime GET", n1.ok("GET", "/r-sem/_doc/c?realtime=true")["found"])


def T_concurrent():
    ix = "c-conc"
    mk(ix)
    stop = time.time() + 40
    errs, acked = [], {}
    lock = threading.Lock()
    names = list(nodes)

    def writer(w):
        a = Api(port=P[names[w % 3]])
        o = Api(port=P[names[(w + 1) % 3]])
        i = 0
        while time.time() < stop:
            k = f"w{w}-{i}"
            i += 1
            s, _ = a.call("PUT", f"/{ix}/_doc/{k}?refresh=false", {"k": k, "n": i})
            if s in (200, 201):
                if count_k(o, ix, k) != 1:
                    with lock:
                        errs.append(k)
                with lock:
                    acked[k] = 1
    th = [threading.Thread(target=writer, args=(w,)) for w in range(6)]
    [t.start() for t in th]
    [t.join() for t in th]
    tot = n1.ok("POST", f"/{ix}/_count", {})["count"]
    rec("6 concurrent writers, cross-node read-your-ack (40 s)", not errs and tot == len(acked), f"acked {len(acked)}, count {tot}, invisible-after-ack {len(errs)}")


def T_failover():
    for mode, seg in (("docrep", False), ("segrep", True)):
        ix = f"f-{mode}"
        mk(ix, segrep=seg)
        for lo in range(0, 2000, 500):
            bulk(n1, ix, [(i, {"k": f"k{i}", "n": i}) for i in range(lo, lo + 500)])
        for i in range(0, 2000, 7):
            n1.ok("PUT", f"/{ix}/_doc/{i}?refresh=false", {"k": f"k{i}-v2", "n": i})
        shards = n1.ok("GET", f"/_cat/shards/{ix}?format=json&h=shard,prirep,node,state")
        victim = max(("n2", "n3"), key=lambda n: sum(1 for s in shards if s["node"] == n and s["prirep"] == "p"))
        nodectl.kill(victim)
        time.sleep(3)
        t0 = time.time()
        while time.time() - t0 < 90:
            try:
                h = n1.ok("GET", f"/_cluster/health/{ix}?wait_for_status=yellow&timeout=5s")
                if h["status"] in ("yellow", "green"):
                    break
            except Exception:
                pass
        c = n1.ok("POST", f"/{ix}/_count", {})["count"]
        upd = n1.ok("POST", f"/{ix}/_search", {"size": 0, "track_total_hits": True, "query": {"wildcard": {"k": "*-v2"}}})["hits"]["total"]["value"]
        want_upd = len(range(0, 2000, 7))
        rec(f"{mode}: primary node killed with unrefreshed acked writes, all visible on the new primary", c == 2000 and upd == want_upd, f"count {c}/2000, updated {upd}/{want_upd}")
        nodectl.start(victim, wait=False)
        for _ in range(120):
            try:
                if n1.ok("GET", "/_cluster/health")["number_of_nodes"] == 3:
                    break
            except Exception:
                pass
            time.sleep(2)
        wait_green(ix, 120)
        c2 = [nodes[n].ok("POST", f"/{ix}/_count", {})["count"] for n in nodes]
        rec(f"{mode}: after rejoin and recovery all coordinators agree", set(c2) == {2000}, str(c2))
        for i in range(5000, 5050):
            n1.ok("PUT", f"/{ix}/_doc/{i}?refresh=false", {"k": f"late{i}", "n": i})
        nodectl.stop("n3")
        nodectl.start("n3", wait=False)
        time.sleep(8)
        wait_green(ix, 120)
        c3 = [count_k(nodes[n], ix, "late5010") for n in nodes]
        rec(f"{mode}: node restart, unrefreshed docs found from every coordinator", c3 == [1, 1, 1], str(c3))


def T_relocation():
    ix = "x-reloc"
    mk(ix, shards=1, replicas=0)
    stop = [False]
    errs, acked = [], []

    wa = Api(port=9211)

    def w():
        i = 0
        while not stop[0]:
            k = f"r{i}"
            i += 1
            s, _ = wa.call("PUT", f"/{ix}/_doc/{k}?refresh=false", {"k": k, "n": i})
            if s in (200, 201):
                acked.append(k)
                if count_k(wa, ix, k) != 1:
                    errs.append(k)
    t = threading.Thread(target=w)
    t.start()
    time.sleep(3)
    cur = n1.ok("GET", f"/_cat/shards/{ix}?format=json&h=node")[0]["node"]
    tgt = next(n for n in P if n != cur)
    n1.ok("POST", "/_cluster/reroute", {"commands": [{"move": {"index": ix, "shard": 0, "from_node": cur, "to_node": tgt}}]})
    for _ in range(120):
        sh = n1.ok("GET", f"/_cat/shards/{ix}?format=json&h=node,state")
        if len(sh) == 1 and sh[0]["node"] == tgt and sh[0]["state"] == "STARTED":
            break
        time.sleep(1)
    time.sleep(2)
    stop[0] = True
    t.join()
    c = n1.ok("POST", f"/{ix}/_count", {})["count"]
    rec("primary relocation under write load: no acked loss, read-your-ack held", c == len(acked) and not errs, f"acked {len(acked)} count {c} invisible-after-ack {len(errs)} moved {cur}->{tgt}")


TESTS = {k[2:]: v for k, v in globals().items() if k.startswith("T_")}
if __name__ == "__main__":
    only = sys.argv[1:] or list(TESTS)
    if os.environ.get("START"):
        start_cluster()
    for t in only:
        print("==", t, flush=True)
        try:
            TESTS[t]()
        except Exception as e:
            import traceback
            traceback.print_exc()
            rec(t + " (crashed)", False, repr(e)[:300])
    bad = [r for r in results if not r[1]]
    print(f"\n{len(results)-len(bad)} passed, {len(bad)} failed")
