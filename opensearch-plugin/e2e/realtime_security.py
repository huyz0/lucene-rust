#!/usr/bin/env python3
"""Security vs realtime (node with the security plugin; users admin, alice (DLS team=red, FLS ~secret, mask ssn), bob, carol; see realtime_security_compare.py): run the same requests as several users against a realtime index with unrefreshed
writes (rt-live) and an identical non-realtime refreshed one (rt-ref); dump normalised answers to a json file.
usage: sec_check.py PORT OUT.json [stock]"""
import json, re, sys, time
sys.path.insert(0, __file__.rsplit("/", 1)[0])
from realtime_lib import Api, bulk

port, out = int(sys.argv[1]), sys.argv[2]
stock = len(sys.argv) > 3
USERS = {"admin": "Rt-Bench-2026!x", "alice": "Alice-Pass-2026!x", "bob": "Bob-Pass-2026!xy", "carol": "Carol-Pass-2026!x", "anon": None}
api = {u: Api(port=port, user=None if u == "anon" else u, pw=p) for u, p in USERS.items()}
adm = api["admin"]

def doc(i, team=None):
    return {"team": team or ("red" if i % 2 == 0 else "blue"), "ssn": f"123-45-{i:04d}", "secret": f"s{i}",
            "name": f"alpha beta gamma{i}", "n": i}

MAP = {"properties": {"team": {"type": "keyword"}, "ssn": {"type": "keyword"}, "secret": {"type": "keyword"},
                      "name": {"type": "text"}, "n": {"type": "long"}}}
def mk(name, realtime):
    adm.call("DELETE", f"/{name}")
    st = {"number_of_shards": 1, "number_of_replicas": 0, "refresh_interval": "-1"}
    if not stock:
        st["index.engine.accelerated"] = True
        if realtime:
            st.update({"index.search.realtime.enabled": True, "index.search.realtime.max_staleness": "0ms"})
    elif realtime:
        pass  # stock has no realtime: rt-live is a plain index with unrefreshed writes (the stock behaviour)
    adm.ok("PUT", f"/{name}", {"settings": st, "mappings": MAP})
for n, rt in (("rt-live", True), ("rt-ref", False), ("rt-open", True)):
    mk(n, rt)

ops = []
def op(name, method, path, body=None):
    ops.append((name, method, path, body))
Q = lambda q, **k: {"query": q, "size": 100, "sort": [{"n": "asc"}], **k}
for ix in ("rt-live", "rt-ref", "rt-open"):
    pass
def per_index(ix):
    op = lambda name, m, p, b=None: ops.append((f"{ix}:{name}", m, p, b))
    op("match_all", "POST", f"/{ix}/_search", Q({"match_all": {}}))
    op("term_team", "POST", f"/{ix}/_search", Q({"term": {"team": "blue"}}))
    op("text", "POST", f"/{ix}/_search", Q({"match": {"name": "gamma4"}}, highlight={"fields": {"name": {}}}))
    op("query_secret", "POST", f"/{ix}/_search", Q({"term": {"secret": "s4"}}))
    op("query_ssn", "POST", f"/{ix}/_search", Q({"term": {"ssn": "123-45-0004"}}))
    op("fields_dv", "POST", f"/{ix}/_search", Q({"match_all": {}}, docvalue_fields=["secret", "ssn", "team"], _source=False))
    op("fields_api", "POST", f"/{ix}/_search", Q({"match_all": {}}, fields=["secret", "ssn", "name"], _source=False))
    op("source_filter", "POST", f"/{ix}/_search", Q({"match_all": {}}, _source=["ssn", "secret", "n"]))
    op("agg_team", "POST", f"/{ix}/_search", {"size": 0, "aggs": {"t": {"terms": {"field": "team", "size": 10}}}})
    op("agg_ssn", "POST", f"/{ix}/_search", {"size": 0, "aggs": {"t": {"terms": {"field": "ssn", "size": 100}}}})
    op("agg_secret", "POST", f"/{ix}/_search", {"size": 0, "aggs": {"t": {"terms": {"field": "secret", "size": 100}}}})
    op("agg_stats", "POST", f"/{ix}/_search", {"size": 0, "aggs": {"s": {"stats": {"field": "n"}}, "c": {"cardinality": {"field": "ssn"}}}})
    op("count", "POST", f"/{ix}/_count", {"query": {"match_all": {}}})
    op("count_secret", "POST", f"/{ix}/_count", {"query": {"exists": {"field": "secret"}}})
    op("sort_secret", "POST", f"/{ix}/_search", {"size": 5, "sort": [{"secret": "asc"}, {"n": "asc"}]})
    op("search_after", "POST", f"/{ix}/_search", Q({"match_all": {}}, search_after=[10]))
    op("msearch", "POST", f"/{ix}/_msearch", '{}\n{"size":3,"sort":[{"n":"asc"}],"query":{"match_all":{}}}\n{}\n{"size":0,"track_total_hits":true}\n')
    op("get_1", "GET", f"/{ix}/_doc/1")
    op("get_0", "GET", f"/{ix}/_doc/0")
    op("mget", "POST", f"/{ix}/_mget", {"ids": ["0", "1", "2", "3"]})
    op("explain", "POST", f"/{ix}/_explain/4", {"query": {"match": {"name": "gamma4"}}})
    op("termvectors", "GET", f"/{ix}/_termvectors/4?fields=name")
    op("search_q", "GET", f"/{ix}/_search?q=team:red&size=3&sort=n:asc")
    op("scroll_first", "POST", f"/{ix}/_search?scroll=1m", Q({"match_all": {}}, size=5))
    op("pit_search", "PIT", f"/{ix}", None)
    op("direct_pref_primary", "POST", f"/{ix}/_search?preference=_primary", Q({"match_all": {}}, size=3))
for ix in ("rt-live", "rt-ref", "rt-open"):
    per_index(ix)
op("wildcard_all", "POST", "/rt-*/_search", {"size": 0, "aggs": {"i": {"terms": {"field": "_index"}}}})
op("write_forbidden", "PUT", "/rt-live/_doc/999", {"team": "red"})

SCRUB = re.compile(r'"(took|_shards|timed_out|_seq_no|_primary_term|_version|_scroll_id|pit_id|id|took_millis)": ?("[^"]*"|[0-9.]+|\{[^{}]*\}|true|false|null),?')
def norm(x, ix):
    s = json.dumps(x, sort_keys=True)
    s = re.sub(r'"(took|timed_out)": ?[^,}]+,? ?', "", s)
    s = re.sub(r'"_shards": ?\{[^{}]*\},? ?', "", s)
    s = re.sub(r'"(_seq_no|_primary_term|_version)": ?[0-9]+,? ?', "", s)
    s = re.sub(r'"(_scroll_id|pit_id|id)": ?"[^"]*"(,? ?)', "", s)
    s = re.sub(r'"(_score|max_score)": ?[0-9.]+', '"\\1": "N"', s)  # scores vary with segment layout
    return s.replace(ix, "IDX")

def run_ops(phase):
    res = {}
    for user, a in api.items():
        for name, method, path, body in ops:
            if name == "write_forbidden" and user == "admin":
                continue
            ix = path.split("/")[1]
            if method == "PIT":
                s, d = a.call("POST", f"{path}/_search/point_in_time?keep_alive=1m")
                if s == 200:
                    pid = d["pit_id"]
                    s2, d2 = a.call("POST", "/_search", Q({"match_all": {}}, size=100, pit={"id": pid, "keep_alive": "1m"}))
                    a.call("DELETE", "/_search/point_in_time", {"pit_id": [pid]})
                    d = [s, s2, d2]
                    s = s2
                else:
                    d = [s, str(d)[:80]]
            else:
                s, d = a.call(method, path, body, ndjson=isinstance(body, str))
            res[f"{phase}|{user}|{name}"] = [s, norm(d, ix)]
    return res

results = {}
first = [(i, doc(i)) for i in range(40)]
for ix in ("rt-live", "rt-open"):
    bulk(adm, ix, first)
bulk(adm, "rt-ref", first, refresh="true")
results.update(run_ops("p1"))
# mutations: team change, delete, insert, partial update
for ix in ("rt-live", "rt-ref", "rt-open"):
    adm.ok("PUT", f"/{ix}/_doc/0", doc(0, "blue"))
    adm.ok("DELETE", f"/{ix}/_doc/2")
    adm.ok("PUT", f"/{ix}/_doc/100", doc(100, "red"))
    adm.ok("POST", f"/{ix}/_update/4", {"doc": {"name": "delta epsilon4"}})
adm.ok("POST", "/rt-ref/_refresh")
results.update(run_ops("p2"))
for ix in ("rt-live", "rt-ref", "rt-open"):
    adm.call("DELETE", f"/{ix}")
json.dump(results, open(out, "w"), indent=0, sort_keys=True)
print("wrote", len(results), "results")
