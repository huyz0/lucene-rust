"""Regression check for standard-engine fetch underneath OpenSearch Security.

Run against a disposable Security-enabled test node with accelerated-search installed.
The node must use the standard engine by default and have no unrelated search traffic.
"""
import argparse
import concurrent.futures
import json
import os
import secrets
import ssl

from ml_access import client


def exercise(admin, reader, password, native=True):
    name = "fetch-" + secrets.token_hex(6)
    user = name + "-reader"
    denied = name + "-denied"
    restricted = {"dls": json.dumps({"term": {"team": "a"}}), "fls": ["~private"], "masked_fields": ["masked"]}
    policies = {user: restricted, **{name + "-" + key: {key: value} for key, value in restricted.items()}}
    api = "_plugins/_security/api/"
    path = name + "/_search?request_cache=false&allow_partial_search_results=false"
    properties = {f: {"type": "keyword"} for f in ("team", "private", "masked", "public")}
    properties["payload"] = {"type": "keyword", "index": False, "doc_values": False}
    properties["note"] = {"type": "keyword", "index": False, "doc_values": False, "store": True}
    properties["n"] = {"type": "long"}
    settings = {"number_of_shards": 1, "number_of_replicas": 0, "index.engine.accelerated": False,
                "index.queries.cache.enabled": False, "refresh_interval": "-1"}
    created = []

    def payload(i):
        # The odd ids are also visible with DLS. Cross both the batch and deferred-value limits.
        return "z" * {1: 65536, 81: 1048577}.get(i, 16384 if i % 6 == 3 else 256)

    def note(i):
        # A separately stored value may still be requested with _source disabled.
        return str(i) + "-" + "x" * 256

    def put(kind, key, body):
        route = api + kind + "/" + key
        admin("PUT", route, body, status=201)
        created.append(route)

    def stats():
        s = admin("GET", "_plugins/accelerated/stats")
        return s["accelerated_fetches"], s["accelerated_errors"], s.get("accelerated_batched_fetches")

    def search(who, body):
        result = (admin if who == "admin" else reader)("POST", path, body, who)
        assert result["_shards"]["successful"] == 1 and not result["timed_out"]
        hits = result["hits"]
        policy = policies.get(who, {})
        ids = list(range(1, 160, 2)) if "dls" in policy else list(range(160))
        if "query" in body or "post_filter" in body:
            ids = [i for i in ids if i % 2 == 1 and i < 80]
        actual = [int(hit["_id"]) for hit in hits["hits"]]
        if "sort" in body:
            assert actual == ids[::-1]
        else:
            assert sorted(actual) == ids
        assert hits["total"] == {"value": len(ids), "relation": "eq"}
        for i, hit in zip(actual, hits["hits"]):
            if body.get("_source") is False:
                assert "_source" not in hit
                if "stored_fields" in body:
                    assert hit.get("fields", {}) == ({"note": [note(i)]} if i % 4 == 1 else {})
                continue
            source = hit["_source"]
            if isinstance(body.get("_source"), list):
                assert source == {"n": i, "public": str(i)}
                continue
            assert source["payload"] == payload(i)
            assert source["n"] == i and source["public"] == str(i)
            assert source["team"] == ("a" if i % 2 else "b")
            if "fls" in policy:
                assert "private" not in source
            else:
                assert source["private"] == "secret"
            if "masked_fields" in policy:
                assert source["masked"] and "sensitive" not in source["masked"]
            else:
                assert source["masked"] == "sensitive"
        return hits["hits"]

    try:
        admin("PUT", name, {"settings": settings, "mappings": {"properties": properties}})
        created.append(name)
        for lo in (0, 80):
            lines = []
            for i in range(lo, lo + 80):
                lines.append(json.dumps({"index": {"_id": str(i)}}))
                document = dict(n=i, team="a" if i % 2 else "b", private="secret",
                                masked="sensitive", public=str(i), payload=payload(i))
                if i % 4 == 1:
                    document["note"] = note(i)
                lines.append(json.dumps(document))
            assert not admin("POST", name + "/_bulk", ("\n".join(lines) + "\n").encode())["errors"]
            admin("POST", name + "/_refresh")
        put("internalusers", denied, {"password": password})
        for login, policy in policies.items():
            permission = {"index_patterns": [name], "allowed_actions": ["read"], **policy}
            put("roles", login, {"cluster_permissions": ["cluster_composite_ops_ro"], "index_permissions": [permission]})
            put("internalusers", login, {"password": password})
            put("rolesmapping", login, {"users": [login]})
        query = {"bool": {"filter": [{"term": {"team": "a"}}, {"range": {"n": {"lt": 80}}}]}}
        shapes = ({}, {"sort": [{"n": "desc"}]}, {"_source": False},
                  {"_source": False, "stored_fields": ["note"], "sort": [{"n": "desc"}]},
                  {"post_filter": query, "min_score": 0.5},
                  {"_source": ["n", "public"], "sort": [{"n": "desc"}]}, {"query": query})
        cases = [(who, dict(size=160, track_total_hits=True, **opts))
                 for who in ("admin", *policies) for opts in shapes]
        reference = []
        for enabled in (False, True, False):
            admin("PUT", name + "/_settings", {"index.fetch.accelerated": enabled})
            reader("POST", path, {"size": 1}, denied, status=403)
            for k, (who, body) in enumerate(cases):
                before, errors, batched = stats()
                hits = search(who, body)
                after, now, replayed = stats()
                assert now == errors
                expected = len(hits) if enabled and native else 0
                assert after - before == expected, (enabled, who, k, after - before, expected)
                if batched is not None:
                    # A native fetch can still be one downcall per document. Check real batch use.
                    if expected:
                        assert 0 < replayed - batched <= expected
                    else:
                        assert replayed == batched
                if k >= len(reference):
                    reference.append(hits)
                else:
                    assert hits == reference[k]
            if enabled:
                with concurrent.futures.ThreadPoolExecutor(8) as pool:
                    def compare(k):
                        assert search(*cases[k]) == reference[k]
                    list(pool.map(compare, list(range(len(cases))) * 4))
        print("standard fetch security parity passed", flush=True)
    finally:
        for route in reversed(created):
            admin("DELETE", route)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--port", type=int, required=True)
    cli.add_argument("--ca", required=True)
    args = cli.parse_args()
    tls = ssl.create_default_context(cafile=args.ca)
    password = "Aa8!" + secrets.token_hex(24)
    exercise(client(tls, os.environ["PRESSURE_ADMIN_PASSWORD"], args.port), client(tls, password, args.port), password)
