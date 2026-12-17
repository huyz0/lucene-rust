"""direct_safety_check.py BASE: what direct search keeps of the search action's safety.

Run on a node with the plugin (direct search on, the default). Checks, for the REST shortcut (one shard) and the
in-action path (two shards):
- a running direct search is a task under `indices:data/read/search`, `_tasks/<id>/_cancel` stops it, and the
  request fails with `task_cancelled_exception` instead of running again on the search action;
- closing the client connection cancels it (the task goes and the search pool idles well before the search would
  have finished);
- the request circuit breaker refuses it (429, `circuit_breaking_exception`) as it refuses the search action;
- `search.default_search_timeout` or `search.cancel_after_time_interval` set in the cluster leaves the request to
  the search action (`direct_searches` does not move);
- a direct SQL statement is a cancellable task too.
The slow request is a native Painless script filter with an inner loop over a few hundred thousand documents."""
import http.client
import json
import sys
import threading
import time
import urllib.parse

here = __import__("os").path.dirname(__import__("os").path.abspath(__file__))
sys.path.insert(0, here + "/../../opensearch-plugin/e2e")
import bench_nodes as bn  # noqa: E402

bn.BASE = sys.argv[1]
URL = urllib.parse.urlparse(bn.BASE)
DOCS = int(sys.argv[2]) if len(sys.argv) > 2 else 300_000
LOOP = int(sys.argv[3]) if len(sys.argv) > 3 else 3000
SLOW = {"query": {"bool": {"filter": {"script": {"script": {
    "source": "long s = 0; for (int i = 0; i < params.n; i++) { s += (doc['n'].value ^ i) & 7; } return s >= 0;",
    "params": {"n": LOOP}}}}}}, "size": 10}
FAILED = []


def raw(method, path, body=None, timeout=600):
    """A request on its own connection: (status, parsed body)."""
    c = http.client.HTTPConnection(URL.hostname, URL.port, timeout=timeout)
    try:
        data = json.dumps(body).encode() if body is not None else None
        c.request(method, path, data, {"Content-Type": "application/json"} if data else {})
        r = c.getresponse()
        return r.status, json.loads(r.read() or b"{}")
    finally:
        c.close()


def ok(label, cond, detail=""):
    print("%-4s %-60s %s" % ("ok" if cond else "FAIL", label, detail))
    if not cond:
        FAILED.append(label)


def direct():
    return bn.req("GET", "/_plugins/accelerated/stats")["direct_searches"]


def search_tasks(action="indices:data/read/search"):
    nodes = bn.req("GET", "/_tasks?actions=" + urllib.parse.quote(action) + "&detailed=true")["nodes"]
    return [(n + ":" + str(t["id"]), t) for n, v in nodes.items() for t_id, t in v["tasks"].items()]


def active():
    return int(bn.req("GET", "/_cat/thread_pool/search?h=active&format=json")[0]["active"])


def put(index, shards):
    try:
        bn.req("DELETE", "/" + index)
    except Exception:  # noqa: BLE001
        pass
    bn.req("PUT", "/" + index, {"settings": {"index.engine.accelerated": True, "index.number_of_shards": shards,
                                             "index.number_of_replicas": 0},
                                "mappings": {"properties": {"n": {"type": "long"}, "t": {"type": "keyword"}}}})
    for start in range(0, DOCS, 20_000):
        lines = []
        for i in range(start, min(start + 20_000, DOCS)):
            lines += [json.dumps({"index": {"_id": i}}), json.dumps({"n": i, "t": "t%d" % (i % 17)})]
        bn.req("POST", "/%s/_bulk" % index, ("\n".join(lines) + "\n").encode(), ndjson=True)
    bn.req("POST", "/%s/_refresh" % index)
    bn.req("POST", "/%s/_forcemerge?max_num_segments=1" % index)


def timed(index):
    before = direct()
    t = time.time()
    status, body = raw("POST", "/%s/_search" % index, SLOW)
    return time.time() - t, status, direct() - before, body


def cancel_check(index, label):
    took, status, moved, _ = timed(index)
    ok("%s: slow search is direct and takes long enough" % label, status == 200 and moved == 1 and took > 1.0,
       "took %.2fs direct=%d" % (took, moved))
    result = {}

    def run():
        result["v"] = timed(index)
    th = threading.Thread(target=run)
    th.start()
    task = None
    for _ in range(100):
        tasks = [t for t in search_tasks() if t[1].get("parent_task_id") is None]
        if tasks:
            task = tasks[0]
            break
        time.sleep(0.02)
    ok("%s: listed under _tasks" % label, task is not None and task[1]["cancellable"],
       task and json.dumps({k: task[1].get(k) for k in ("action", "cancellable", "description")})[:160])
    t0 = time.time()
    if task:
        bn.req("POST", "/_tasks/%s/_cancel" % task[0])
    th.join()
    took_c, status_c, moved_c, body = result["v"]
    kind = json.dumps(body)
    ok("%s: _tasks/_cancel stops it" % label,
       task is not None and status_c >= 400 and "task_cancelled_exception" in kind and time.time() - t0 < took / 2,
       "status %d after %.2fs (uncancelled %.2fs) %s" % (status_c, time.time() - t0, took, kind[:120]))
    time.sleep(0.3)
    ok("%s: no task left" % label, not search_tasks(), "")

    # A client that gives up: the connection closes and the search stops.
    c = http.client.HTTPConnection(URL.hostname, URL.port, timeout=0.3)
    try:
        c.request("POST", "/%s/_search" % index, json.dumps(SLOW).encode(), {"Content-Type": "application/json"})
        c.getresponse()
    except Exception:  # noqa: BLE001
        pass
    c.close()
    t0 = time.time()
    while (search_tasks() or active() > 0) and time.time() - t0 < took:
        time.sleep(0.05)
    gone = time.time() - t0
    ok("%s: closing the connection cancels it" % label, gone < took / 2, "idle %.2fs after close (search takes %.2fs)" % (gone, took))


def put_big(index, shards):
    """30 documents of 300 KB each: fetching them copies about 18 MB onto the heap."""
    try:
        bn.req("DELETE", "/" + index)
    except Exception:  # noqa: BLE001
        pass
    bn.req("PUT", "/" + index, {"settings": {"index.engine.accelerated": True, "index.number_of_shards": shards, "index.number_of_replicas": 0},
                                "mappings": {"properties": {"n": {"type": "long"}, "blob": {"type": "text", "index": False}}}})
    lines = []
    for i in range(30):
        lines += [json.dumps({"index": {"_id": i}}), json.dumps({"n": i, "blob": ("x%05d " % i) * 43_000})]
    bn.req("POST", "/%s/_bulk?refresh=true" % index, ("\n".join(lines) + "\n").encode(), ndjson=True)


def breaker_check(index, label, body, limit, params=""):
    """`body` must be answered directly and refused at `limit`, as the search action refuses it (when `same`)."""
    before = direct()
    s, _ = raw("POST", "/%s/_search%s" % (index, params), body)
    ok("%s: answered directly under the default limit" % label, s == 200 and direct() - before == 1, "")
    bn.req("PUT", "/_cluster/settings", {"transient": {"indices.breaker.request.limit": limit}})
    try:
        before = direct()
        s_direct, b_direct = raw("POST", "/%s/_search%s" % (index, params), body)
        moved = direct() - before
        s_std, b_std = raw("POST", "/%s/_search%s" % (index, params), dict(body, version=True))
    finally:
        bn.req("PUT", "/_cluster/settings", {"transient": {"indices.breaker.request.limit": None}})
    ok("%s: request breaker refuses it at %s" % (label, limit),
       s_direct == 429 and "circuit_breaking_exception" in json.dumps(b_direct) and moved == 0,
       "direct %d (%s); search action %d" % (s_direct, json.dumps(b_direct)[60:170], s_std))
    return s_std


def timeout_check(index, label):
    body = {"query": {"term": {"t": "t3"}}, "size": 5}
    for key, value in (("search.default_search_timeout", "30s"), ("search.cancel_after_time_interval", "30s")):
        bn.req("PUT", "/_cluster/settings", {"transient": {key: value}})
        try:
            before = direct()
            s, _ = raw("POST", "/%s/_search" % index, body)
            moved = direct() - before
        finally:
            bn.req("PUT", "/_cluster/settings", {"transient": {key: None}})
        ok("%s: %s set leaves it to the search action" % (label, key), s == 200 and moved == 0, "direct=%d" % moved)
    before = direct()
    raw("POST", "/%s/_search" % index, body)
    ok("%s: direct again once unset" % label, direct() - before == 1, "")


def sql_check(index):
    """Statements on 4 connections for up to 10 s until one is caught running: it must be a cancellable task."""
    action = "indices:data/read/accelerated_sql"
    stmt = {"query": "SELECT t, COUNT(*), SUM(n), MAX(n) FROM %s WHERE n %% 3 = 0 GROUP BY t" % index}
    stop = threading.Event()
    statuses = []

    def run():
        while not stop.is_set():
            statuses.append(raw("POST", "/_plugins/accelerated/sql", stmt)[0])
    threads = [threading.Thread(target=run) for _ in range(4)]
    for th in threads:
        th.start()
    seen = None
    t0 = time.time()
    while seen is None and time.time() - t0 < 10:
        tasks = search_tasks(action)
        seen = tasks[0] if tasks else None
    stop.set()
    for th in threads:
        th.join()
    ok("sql: direct statement is a cancellable task", seen is not None and seen[1]["cancellable"],
       json.dumps(seen and {k: seen[1].get(k) for k in ("action", "cancellable", "description")})[:160])
    ok("sql: answers", statuses and set(statuses) == {200}, "%d statements" % len(statuses))


put("dsafe1", 1)
put("dsafe2", 2)
cancel_check("dsafe1", "1 shard (REST)")
cancel_check("dsafe2", "2 shards (action)")
big = {"query": {"match_all": {}}, "size": 30}
put_big("dsafeb", 1)
breaker_check("dsafeb", "1 shard (REST), 30 x 300 KB sources", big, "4mb")
put_big("dsafeb2", 2)
breaker_check("dsafeb2", "2 shards (action), 30 x 300 KB sources", big, "4mb")
breaker_check("dsafe1", "1 shard (REST), terms aggregation", {"size": 0, "aggs": {"a": {"terms": {"field": "t"}}}}, "512kb",
              "?request_cache=false")
timeout_check("dsafe1", "1 shard (REST)")
timeout_check("dsafe2", "2 shards (action)")
sql_check("dsafe1")
print("FAILED: %s" % FAILED if FAILED else "all passed")
sys.exit(1 if FAILED else 0)
