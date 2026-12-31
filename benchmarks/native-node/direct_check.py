"""Compare direct search with a forced search action on a quiet, disposable single node.

Use search.concurrent_segment_search.mode=none to exercise the aggregation cache.
Both routes must return the same hits, totals, aggregations and shard outcomes.

REALTIME=1 runs the same checks on realtime indices (index.search.realtime.enabled) whose writer holds
buffered documents: after the force merge each index gets new documents, updates and deletes that no
refresh publishes, so every search reads them through the view of the buffers.
"""
import json
import os
import sys

here = __import__("os").path.dirname(__import__("os").path.abspath(__file__))
sys.path.insert(0, here + "/../../opensearch-plugin/e2e")
import benchhttp
import bench_nodes as bn  # noqa: E402
from direct_contract import run_pair, valid_total  # noqa: E402

bn.BASE = sys.argv[1]
REALTIME = os.environ.get("REALTIME") == "1"
ACC = {"index.engine.accelerated": True}
if REALTIME:
    ACC = {**ACC, "index.search.realtime.enabled": True, "index.refresh_interval": "-1"}


def put(index, settings, mappings, docs, routing=None):
    try:
        bn.req("DELETE", "/" + index)
    except Exception:  # noqa: BLE001
        pass
    bn.req("PUT", "/" + index, {"settings": {**ACC, "index.number_of_shards": 1, "index.number_of_replicas": 0, **settings}, "mappings": mappings})
    lines = []
    for i, d in docs:
        meta = {"_id": i}
        if routing:
            meta["routing"] = routing
        lines += [json.dumps({"index": meta}), json.dumps(d)]
    bulk = bn.req("POST", "/%s/_bulk?refresh=true" % index, ("\n".join(lines) + "\n").encode(), ndjson=True)
    if bulk["errors"]:
        raise RuntimeError(f"bulk indexing failed for {index}")
    bn.req("POST", "/%s/_forcemerge?max_num_segments=1" % index)
    if REALTIME:
        buffer(index, docs, routing)


def buffer(index, docs, routing=None):
    """New documents, updates of a tenth of the committed ones and deletes of a twentieth, left in the writer's buffers."""
    lines = []
    meta = {"routing": routing} if routing else {}
    for i, d in docs[::10]:
        lines += [json.dumps({"index": {"_id": i, **meta}}), json.dumps({**d, "n": d.get("n", 0) + 7} if "n" in d else d)]
    for i, d in docs[::17]:
        lines += [json.dumps({"index": {"_id": "%s-new" % i, **meta}}), json.dumps(d)]
    for i, _ in docs[3::20]:
        lines.append(json.dumps({"delete": {"_id": i, **meta}}))
    bulk = bn.req("POST", "/%s/_bulk" % index, ("\n".join(lines) + "\n").encode(), ndjson=True)
    if bulk["errors"]:
        raise RuntimeError(f"buffered writes failed for {index}")


def direct():
    return bn.req("GET", "/_plugins/accelerated/stats")["direct_searches"]


def check(label, path, body, expect_direct):
    try:
        a, b = run_pair(bn.req, direct, path, body, expect_direct)
    except AssertionError as exc:
        print("FAIL", label, exc)
        return False

    def key(result):
        # Scores may differ by a few float ulps. Preserve missing, null and zero.
        hits = result["hits"]
        for item, field in [(hits, "max_score")] + [(hit, "_score") for hit in hits["hits"]]:
            if item.get(field) is not None:
                item[field] = round(item[field], 4)
        return hits, result["_shards"], result.get("aggregations"), result["timed_out"]

    ok = (valid_total(a["hits"]) and valid_total(b["hits"]) and key(a) == key(b)
          and not a["timed_out"] and a["_shards"]["failed"] == 0)
    print("ok" if ok else "FAIL", label, "direct", expect_direct, "total", a["hits"].get("total"))
    return ok


for left_over in ("dcb", "dcr", "dcm", "dcn", "dco"):
    try:
        bn.req("PUT", "/%s/_settings" % left_over, {"index.blocks.read": False})
        bn.req("DELETE", "/" + left_over)
    except Exception:  # noqa: BLE001
        pass
docs = [(i, {"tag": "t%d" % (i % 7), "n": i, "title": "word%d common" % (i % 13), "d": "2024-01-%02d" % (i % 28 + 1), "loc": {"lat": i % 90, "lon": i % 180}}) for i in range(1, 30001)]
docs[0] = ('quo"te\\backé\n', docs[0][1])
mapping = {"properties": {"tag": {"type": "keyword"}, "n": {"type": "long"}, "title": {"type": "text"}, "body": {"type": "text"}, "d": {"type": "date"}, "loc": {"type": "geo_point"}}}
put("dc", {}, mapping, docs)
ok = True
def request_cache(index):
    return bn.req("GET", "/%s/_stats/request_cache" % index)["_all"]["total"]["request_cache"]


def cache_check():
    """A direct size-0 aggregation goes through the shard request cache like OpenSearch's own: miss, then hit, same answer,
    nothing cached with request_cache=false, and a refresh that adds a document is not answered stale."""
    agg = {"size": 0, "aggs": {"t": {"terms": {"field": "tag"}}, "s": {"stats": {"field": "n"}}}, "query": {"term": {"tag": "t3"}}}

    def body(r):
        return {k: v for k, v in r.items() if k != "took"}
    bn.req("POST", "/dc/_cache/clear?request=true")
    base = request_cache("dc")
    d0 = direct()
    first = bn.req("POST", "/dc/_search", agg)
    second = bn.req("POST", "/dc/_search", agg)
    if direct() - d0 != 2:
        print("FAIL cache checks require two direct answers (set search.concurrent_segment_search.mode=none)")
        return False
    after = request_cache("dc")
    ok = body(first) == body(second)
    ok &= after["miss_count"] - base["miss_count"] == 1 and after["hit_count"] - base["hit_count"] == 1
    bn.req("POST", "/dc/_search?request_cache=false", agg)
    off = request_cache("dc")
    ok &= off["hit_count"] == after["hit_count"] and off["miss_count"] == after["miss_count"]
    bn.req("POST", "/dc/_bulk?refresh=true", (json.dumps({"index": {"_id": "cache-extra"}}) + "\n" + json.dumps({"tag": "t3", "n": 1, "title": "x"}) + "\n").encode(), ndjson=True)
    third = bn.req("POST", "/dc/_search", agg)
    ok &= third["aggregations"]["t"]["buckets"][0]["doc_count"] == first["aggregations"]["t"]["buckets"][0]["doc_count"] + 1
    bn.req("POST", "/dc/_cache/clear?request=true")
    ok &= request_cache("dc")["memory_size_in_bytes"] == 0
    print("%-4s direct size-0 aggregation uses the shard request cache (miss, hit, bypass, refresh, clear)" % ("ok" if ok else "FAIL"))
    return ok


P = "/dc/_search?request_cache=false"
for label, body in [
    ("term", {"query": {"term": {"tag": "t3"}}}),
    ("term size 0", {"size": 0, "query": {"term": {"tag": "t3"}}}),
    ("term size 100", {"size": 100, "query": {"term": {"tag": "t3"}}}),
    ("match_all", {"query": {"match_all": {}}}),
    ("no query", {"size": 5}),
    ("match", {"query": {"match": {"title": "word3 common"}}}),
    ("bool", {"query": {"bool": {"must": {"match": {"title": "word3"}}, "filter": [{"range": {"n": {"gte": 100, "lt": 20000}}}, {"term": {"tag": "t3"}}]}}}),
    ("range date", {"query": {"range": {"d": {"gte": "2024-01-05", "lte": "2024-01-09"}}}}),
    ("ids", {"query": {"ids": {"values": ["5", "6", 'quo"te\\backé\n']}}}),
    ("no hits", {"query": {"term": {"tag": "none"}}}),
    ("few hits exact total", {"query": {"term": {"n": 77}}}),
    ("from 5", {"from": 5, "size": 7, "query": {"term": {"tag": "t3"}}}),
    ("from past the hits", {"from": 50, "size": 10, "query": {"term": {"n": 77}}}),
    ("track_total_hits true", {"track_total_hits": True, "query": {"term": {"tag": "t3"}}}),
    ("track_total_hits true size 0", {"size": 0, "track_total_hits": True, "query": {"match": {"title": "word3"}}}),
    ("track_total_hits false", {"track_total_hits": False, "query": {"term": {"tag": "t3"}}}),
    ("track_total_hits zero", {"track_total_hits": 0, "query": {"term": {"tag": "t3"}}}),
    ("track_total_hits 500", {"track_total_hits": 500, "query": {"term": {"tag": "t3"}}}),
    ("sort long desc", {"sort": [{"n": "desc"}], "query": {"term": {"tag": "t3"}}}),
    ("sort long asc match_all", {"sort": [{"n": "asc"}], "query": {"match_all": {}}}),
    ("sort date then long", {"sort": [{"d": "desc"}, {"n": "asc"}], "size": 20, "query": {"match": {"title": "word3"}}}),
    ("sort keyword", {"sort": [{"tag": "asc"}, {"n": "desc"}], "query": {"match_all": {}}}),
    ("sort with from", {"from": 5, "size": 7, "sort": [{"n": "desc"}], "query": {"term": {"tag": "t3"}}}),
    ("sort size 0", {"size": 0, "sort": [{"n": "desc"}], "query": {"term": {"tag": "t3"}}}),
    ("sort no hits", {"sort": [{"n": "desc"}], "query": {"term": {"tag": "none"}}}),
    ("sort missing last", {"sort": [{"n": {"order": "desc", "missing": "_last"}}], "query": {"match_all": {}}}),
    ("_source false", {"_source": False, "query": {"term": {"tag": "t3"}}}),
    ("_source includes", {"_source": ["tag", "n"], "query": {"term": {"tag": "t3"}}}),
    ("_source object includes excludes", {"_source": {"includes": ["t*", "n"], "excludes": ["title"]}, "query": {"term": {"tag": "t3"}}}),
    ("_source filter matching nothing", {"_source": ["nothing"], "query": {"term": {"tag": "t3"}}}),
    ("sort by score", {"sort": ["_score"], "query": {"match": {"title": "word3"}}}),
    ("sort by score then long", {"sort": ["_score", {"n": "desc"}], "query": {"match": {"title": "word3"}}}),
    ("sort long then score", {"sort": [{"n": "desc"}, "_score"], "query": {"match": {"title": "word3"}}}),
    ("sort by script", {"sort": [{"_script": {"type": "number", "script": "doc['n'].value * 2", "order": "desc"}}], "query": {"term": {"tag": "t3"}}}),
    ("sort by geo distance", {"sort": [{"_geo_distance": {"loc": {"lat": 10, "lon": 20}, "order": "asc", "unit": "km"}}], "query": {"term": {"tag": "t3"}}}),
    ("search_after", {"search_after": [3000], "sort": [{"n": "asc"}], "query": {"term": {"tag": "t3"}}}),
    ("search_after two keys", {"search_after": ["t3", 3000], "sort": [{"tag": "asc"}, {"n": "asc"}], "query": {"match_all": {}}}),
    ("min_score", {"min_score": 0.9, "query": {"match": {"title": "word3 common"}}}),
    ("min_score with sort", {"min_score": 0.9, "sort": [{"n": "desc"}], "query": {"match": {"title": "word3 common"}}}),
    ("track_total_hits 5000 exact below", {"track_total_hits": 5000, "query": {"term": {"tag": "t3"}}}),
]:
    ok &= check(label, P, body, True)
for label, path, body in [
    ("URL size", P + "&size=3", {"query": {"term": {"tag": "t3"}}}),
    ("URL size overrides body", P + "&size=2", {"size": 7, "query": {"term": {"tag": "t3"}}}),
    ("URL from", P + "&from=4&size=3", {"query": {"term": {"tag": "t3"}}}),
    ("URL track_total_hits true", P + "&track_total_hits=true", {"query": {"match": {"title": "word3"}}}),
    ("URL track_total_hits false", P + "&track_total_hits=false", {"query": {"match": {"title": "word3"}}}),
    ("URL track_total_hits 50", P + "&track_total_hits=50", {"query": {"match": {"title": "word3"}}}),
    ("URL rest_total_hits_as_int", P + "&rest_total_hits_as_int=true", {"query": {"match": {"title": "word3"}}}),
    ("URL rest_total_hits_as_int small", P + "&rest_total_hits_as_int=true", {"query": {"term": {"n": 77}}}),
    ("URL _source false", P + "&_source=false", {"query": {"term": {"tag": "t3"}}}),
    ("URL _source_includes", P + "&_source_includes=tag,n", {"query": {"term": {"tag": "t3"}}}),
    ("URL _source_excludes", P + "&_source_excludes=title", {"query": {"term": {"tag": "t3"}}}),
    ("URL preference _local", P + "&preference=_local", {"query": {"term": {"tag": "t3"}}}),
    ("URL preference custom", P + "&preference=abc", {"query": {"term": {"tag": "t3"}}}),
    ("URL routing", P + "&routing=r1", {"query": {"term": {"tag": "t3"}}}),
    ("size 0 terms threshold zero", P, {"size": 0, "track_total_hits": 0, "aggs": {"t": {"terms": {"field": "tag"}}}}),
    ("size 0 terms and stats", P, {"size": 0, "aggs": {"t": {"terms": {"field": "tag"}}, "s": {"stats": {"field": "n"}}}, "query": {"term": {"tag": "t3"}}}),
    ("docvalue_fields", P, {"docvalue_fields": ["n", "tag"], "_source": False, "query": {"term": {"tag": "t3"}}}),
    ("stored_fields none with docvalue", P, {"stored_fields": "_none_", "docvalue_fields": ["n"], "query": {"term": {"tag": "t3"}}}),
    ("stored_fields unstored name", P, {"stored_fields": ["nothing"], "query": {"term": {"tag": "t3"}}}),
    # Aggregations the one native pass does not plan run the shard's query phase in process (DirectQueryPhase).
    ("URL overrides size-zero aggregation", P + "&size=2", {"size": 0, "aggs": {"s": {"stats": {"field": "n"}}}}),
    ("aggregation", P, {"aggs": {"a": {"terms": {"field": "tag"}}}, "query": {"term": {"tag": "t3"}}}),
]:
    ok &= check(label, path, body, True)
for label, path, body in [
    ("from + size above 100", P, {"from": 95, "size": 10, "query": {"term": {"tag": "t3"}}}),
    
    ("size above 100", P, {"size": 101, "query": {"term": {"tag": "t3"}}}),
    ("highlight", P, {"highlight": {"fields": {"title": {}}}, "query": {"match": {"title": "word3"}}}),
    ("request param", "/dc/_search?request_cache=false&search_type=dfs_query_then_fetch", {"query": {"term": {"tag": "t3"}}}),
]:
    ok &= check(label, path, body, False)
bn.req("POST", "/_aliases", {"actions": [{"add": {"index": "dc", "alias": "dca"}}]})
ok &= check("alias", "/dca/_search?request_cache=false", {"query": {"term": {"tag": "t3"}}}, True)
bn.req("POST", "/_aliases", {"actions": [{"add": {"index": "dc", "alias": "dcf", "filter": {"term": {"tag": "t3"}}}}]})
ok &= check("filtered alias", "/dcf/_search?request_cache=false", {"query": {"match_all": {}}}, False)
ok &= check("alias with a filtered sibling on the index", "/dca/_search?request_cache=false", {"query": {"match_all": {}}}, False)
bn.req("POST", "/_aliases", {"actions": [{"remove": {"index": "dc", "alias": "dcf"}}]})
put("uniq1", {}, mapping, docs[:500])
ok &= check("wildcard to one index", "/uniq*/_search?request_cache=false", {"query": {"term": {"tag": "t3"}}}, True)
ok &= check("wildcard matching several indices", "/dc*,uniq*/_search?request_cache=false", {"query": {"term": {"tag": "t3"}}}, False)
ok &= check("list of two indices", "/dc,uniq1/_search?request_cache=false", {"query": {"term": {"tag": "t3"}}}, False)
bn.req("POST", "/_aliases", {"actions": [{"add": {"index": "dc", "alias": "dcboth"}}, {"add": {"index": "uniq1", "alias": "dcboth"}}]})
ok &= check("alias over two indices", "/dcboth/_search?request_cache=false", {"query": {"term": {"tag": "t3"}}}, False)
put("dcr", {}, mapping, docs[:200], routing="r1")
ok &= check("hits with _routing", "/dcr/_search?request_cache=false", {"query": {"match_all": {}}}, True)
put("dcm", {"index.number_of_shards": 3}, mapping, docs[:300])
# Several shards are answered inside the search action (DirectShardSearch), which leaves realtime indices to it.
ok &= check("three shards", "/dcm/_search?request_cache=false", {"query": {"match_all": {}}}, not REALTIME)
put("dcn", {}, {"properties": {"c": {"type": "nested", "properties": {"x": {"type": "keyword"}}}}}, [(1, {"c": [{"x": "a"}]})])
ok &= check("nested mapping", "/dcn/_search?request_cache=false", {"query": {"match_all": {}}}, False)
put("dcb", {"index.blocks.read": True}, mapping, docs[:100])
status, data = benchhttp.for_thread(bn.BASE).request("POST", "/dcb/_search", {"query": {"match_all": {}}})
if status != 403 or json.loads(data)["error"]["type"] != "cluster_block_exception":
    print("FAIL expected read block", status, data[:200])
    ok = False
else:
    print("ok   read-blocked index is refused as OpenSearch refuses it")
put("dco", {"index.search.accelerated": False}, mapping, docs[:100])
ok &= check("index with accelerated search off", "/dco/_search?request_cache=false", {"query": {"match_all": {}}}, False)
if REALTIME:
    # The buffered writes are seen: 30,000 committed, 1,765 new, 1,500 deleted.
    total = bn.req("POST", P, {"size": 0, "track_total_hits": True, "query": {"match_all": {}}})["hits"]["total"]["value"]
    seen = total == 30265
    print("%-4s buffered writes visible to direct search (total %d)" % ("ok" if seen else "FAIL", total))
    ok &= seen
    bn.req("POST", "/dc/_bulk", (json.dumps({"index": {"_id": "rt-1"}}) + "\n" + json.dumps({"tag": "t3", "n": 7, "title": "word3 fresh"}) + "\n").encode(), ndjson=True)
    for label, body, direct_expected in [
        ("realtime fresh write", {"query": {"match": {"title": "fresh"}}}, True),
        ("realtime prefix", {"query": {"prefix": {"tag": "t"}}}, True),
        ("realtime wildcard", {"query": {"wildcard": {"title": "word1*"}}}, True),
        ("realtime regexp", {"query": {"regexp": {"tag": "t[2-4]"}}}, True),
        ("realtime terms", {"query": {"terms": {"tag": ["t1", "t5"]}}, "sort": [{"n": "desc"}]}, True),
        ("realtime sort fresh first", {"sort": [{"n": "asc"}], "size": 20, "query": {"term": {"tag": "t3"}}}, True),
        ("realtime stats", {"size": 0, "aggs": {"s": {"stats": {"field": "n"}}}, "query": {"term": {"tag": "t3"}}}, True),
        ("realtime terms agg", {"size": 0, "aggs": {"t": {"terms": {"field": "tag"}}}}, True),
        # Expanded or scored over the reader's terms alone: left to the search action, which gives Lucene the buffers.
        ("realtime fuzzy", {"query": {"fuzzy": {"title": "word3x"}}}, False),
        ("realtime prefix scoring rewrite", {"query": {"prefix": {"tag": {"value": "t", "rewrite": "scoring_boolean"}}}}, False),
        ("realtime cross_fields", {"query": {"multi_match": {"query": "word3 common", "fields": ["title", "body"], "type": "cross_fields"}}}, False),
    ]:
        ok &= check(label, P, body, direct_expected)
ok &= cache_check()
print("ALL OK" if ok else "FAILURES")
sys.exit(0 if ok else 1)
