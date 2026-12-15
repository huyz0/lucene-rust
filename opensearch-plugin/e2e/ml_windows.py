"""Check hybrid windows against stock with disjoint document-level permissions."""
import json


def setup(call, replicas=0):
    call("PUT", "windows", {
        # Stock breaks score ties by local doc ID. Recover every replica
        # from the same committed segment instead of replaying the writes.
        "settings": {"number_of_shards": 1, "number_of_replicas": 0, "refresh_interval": -1},
        "mappings": {"properties": {"audience": {"type": "keyword"}, "n": {"type": "integer"}}}})
    api = "_plugins/_security/api/"
    for user in ("owner", "other"):
        role = "windows_" + user
        permissions = {"index_patterns": ["windows"], "allowed_actions": ["read"],
                       "dls": json.dumps({"term": {"audience": user}})}
        call("PUT", api + "roles/" + role, {"index_permissions": [permissions]}, status=201)
        call("PUT", api + "rolesmapping/" + role, {"users": [user]}, status=201)
    for n in range(12):
        for user in ("owner", "other"):
            call("PUT", f"windows/_doc/{user}-{n}", {"audience": user, "n": n}, status=201)
    call("POST", "windows/_refresh")
    if replicas:
        call("POST", "windows/_flush?force=true")
        call("PUT", "windows/_settings", {"index.number_of_replicas": replicas})
    for name, processor in [
        ("scaled", {"normalization-processor": {"normalization": {"technique": "min_max"},
                                               "combination": {"technique": "arithmetic_mean"}}}),
        ("ranked", {"score-ranker-processor": {"combination": {"technique": "rrf"}}}),
    ]:
        call("PUT", "_search/pipeline/" + name, {"phase_results_processors": [processor]})


def windows(call, preference=""):
    responses = {}
    for name in ("scaled", "ranked"):
        path = "windows/_search?allow_partial_search_results=false&search_pipeline=" + name + preference
        for user in ("owner", "other"):
            pages = []
            for start, size in ((0, 12), (0, 4), (4, 4), (8, 4), (0, 0)):
                query = {"hybrid": {"queries": [{"match_all": {}}, {"range": {"n": {"gte": 4}}}],
                                    "pagination_depth": 12}}
                body = {"query": query, "from": start, "size": size,
                        "aggs": {"audiences": {"terms": {"field": "audience"}}, "sum": {"sum": {"field": "n"}}}}
                reply = call("POST", path, body, user)
                aggs = reply["aggregations"]
                hits = reply["hits"]
                ids = [hit["_id"] for hit in hits["hits"]]
                if (reply["timed_out"] or reply["_shards"]["failed"] or len(ids) != size
                        or any(hit["_source"]["audience"] != user for hit in hits["hits"])
                        or aggs["audiences"]["buckets"] != [{"key": user, "doc_count": 12}]
                        or aggs["sum"]["value"] != 66):
                    raise AssertionError((path, user, start, size, reply))
                if size == 12 and set(ids) != {f"{user}-{n}" for n in range(12)}:
                    raise AssertionError((path, user, ids))
                pages.append(ids)
                responses[name, user, start, size] = (hits["total"], hits["max_score"], ids,
                                                      [hit["_score"] for hit in hits["hits"]], aggs)
            if pages[0] != pages[1] + pages[2] + pages[3]:
                raise AssertionError((path, user, pages))
    return responses


def compare(call, expected, preference=""):
    for case, actual in windows(call, preference).items():
        if actual != expected[case]:
            raise AssertionError(("hybrid windows", preference, case, actual, expected[case]))
