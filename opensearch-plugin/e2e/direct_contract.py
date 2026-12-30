"""Compare direct, ordinary search action and stock results on two quiet single-node clusters."""
import json
import sys
import uuid
from urllib.parse import parse_qsl, urlencode

import benchhttp


def reference_path(path):
    """All copies are local in this fixture. Both direct routes decline _only_local."""
    endpoint, _, params = path.partition("?")
    pairs = [(k, v) for k, v in parse_qsl(params, keep_blank_values=True) if k != "preference"]
    return endpoint + "?" + urlencode(pairs + [("preference", "_only_local")])


def run_pair(request, counter, path, body, expected_direct):
    before = counter()
    actual = request("POST", path, body)
    middle = counter()
    standard = request("POST", reference_path(path), body)
    after = counter()
    if middle - before != int(expected_direct) or after != middle:
        raise AssertionError(f"direct searches: candidate {middle - before}, expected {int(expected_direct)}, "
                             f"reference {after - middle}, expected 0")
    return actual, standard


def cases(shards=1):
    for value in (False, 0, 1, 3, True):
        for query in ({"match_all": {}}, {"match_none": {}}):
            for size in (0, 2):
                yield "", {"size": size, "query": query, "track_total_hits": value}, True
    yield "&track_total_hits=0", {"track_total_hits": True}, True
    yield "&track_total_hits=false", {"track_total_hits": 0}, True
    yield "", {"from": 1, "size": 2, "sort": ["n"], "track_total_hits": 0}, True
    yield "", {"size": 1, "sort": ["n"], "search_after": [1]}, True
    yield "", {"from": 1, "size": 0, "track_total_hits": 0}, True
    yield "", {"size": 1, "query": {"term": {"n": 1}}, "track_total_hits": 1}, True
    # One shard runs its own query phase in process; the search-action route leaves aggregations to it.
    yield "&size=2", {"size": 0, "aggs": {"s": {"stats": {"field": "n"}}}}, True if shards == 1 else "request"
    yield "", {"size": 1, "aggs": {"h": {"histogram": {"field": "n", "interval": 2}}}}, True if shards == 1 else "request"
    yield "", {"from": 99, "size": 1}, True
    yield "", {"from": 100, "size": 1}, "window"
    # DirectSearch.plain rejects size alone before DirectWindow checks from + size.
    yield "", {"size": 101}, "request"


def check_reason(before, after, expected):
    delta = {k: after.get(k, 0) - before.get(k, 0) for k in before.keys() | after.keys()
             if before.get(k, 0) != after.get(k, 0)}
    if delta != ({} if expected is True else {expected: 1}):
        raise AssertionError(f"fallback delta {delta}, expected {expected}")


def valid_total(hits):
    # Python considers False equal to 0. JSON search totals must be numbers.
    if "total" not in hits:
        return True
    total = hits["total"]
    return type(total) is int or (isinstance(total, dict) and type(total.get("value")) is int
                                  and total.get("relation") in ("eq", "gte"))


def answer(result):
    if result["timed_out"] or result["_shards"]["failed"] or not valid_total(result["hits"]):
        raise AssertionError(result)
    return result["_shards"], result["hits"], result.get("aggregations")


def check(plugin, stock, shards, accelerated=True):
    name = "/direct-contract-" + uuid.uuid4().hex
    settings = {"number_of_shards": shards, "number_of_replicas": 0}
    mapping = {"properties": {"n": {"type": "long"}}}
    lines = [line for n in range(3) for line in (json.dumps({"index": {"_id": str(n)}}), json.dumps({"n": n}))]
    created = []
    errors = []
    try:
        for node in (plugin, stock):
            options = dict(settings)
            if node == plugin:
                options["index.engine.accelerated"] = accelerated
                if accelerated:
                    options["index.search.realtime.enabled"] = False
            benchhttp.req(node, "PUT", name, {"settings": options, "mappings": mapping})
            created.append(node)
            bulk = benchhttp.req(node, "POST", name + "/_bulk?refresh=true", "\n".join(lines) + "\n", ndjson=True)
            if bulk["errors"]:
                raise AssertionError(bulk)
        def counter():
            stats = benchhttp.req(plugin, "GET", "/_plugins/accelerated/stats")
            fallbacks.append(stats["direct_fallbacks"])
            return stats["direct_searches"]

        alias = name + "-filtered"
        requests = [*cases(shards), ("", {"query": {"match_all": {}}}, "alias")] if accelerated else [
            ("", {"query": {"match_all": {}}}, "index"),
            ("", {"size": 0, "aggs": {"count": {"value_count": {"field": "n"}}}}, "index"),
        ]
        for suffix, body, expected in requests:
            if expected == "alias":
                for node in (plugin, stock):
                    benchhttp.req(node, "PUT", name + "/_alias" + alias, {"filter": {"term": {"n": 1}}})
            path = (alias if expected == "alias" else name) + "/_search?request_cache=false" + suffix
            try:
                fallbacks = []
                direct, action = run_pair(benchhttp.for_thread(plugin).json, counter, path, body, expected is True)
                before, middle, after = fallbacks
                check_reason(before, middle, expected)
                # The search-action route leaves aggregations to the search action before it reads the preference.
                reference = "request" if "aggs" in body and expected != "index" else "preference"
                check_reason(middle, after, expected if expected in ("request", "index") else reference)
                if expected == "alias" and [h["_id"] for h in direct["hits"]["hits"]] != ["1"]:
                    raise AssertionError("filtered alias returned unexpected documents")
                baseline = benchhttp.req(stock, "POST", path, body)
                if not answer(direct) == answer(action) == answer(baseline):
                    raise AssertionError(f"candidate={answer(direct)} action={answer(action)} stock={answer(baseline)}")
            except AssertionError as exc:
                errors.append(f"{shards} shard(s) {suffix} {body}: {exc}")
    finally:
        for node in created:
            benchhttp.req(node, "DELETE", name)
    return errors


def knn_cases():
    """(label, URL suffix, body, whether a direct search answers it with the excludes processor off, and on)."""
    text = {"match": {"t": "red"}}
    yield "default _source", "", {"query": text}, False, True
    yield "_source true", "", {"query": text, "_source": True}, False, False
    yield "_source false", "", {"query": text, "_source": False}, True, True
    yield "includes", "", {"query": text, "_source": {"includes": ["t", "n"]}}, True, True
    yield "includes a vector", "", {"query": text, "_source": {"includes": ["v"]}}, False, False
    yield "includes every field", "", {"query": text, "_source": {"includes": ["*"]}}, False, False
    yield "excludes the vectors", "", {"query": text, "_source": {"excludes": ["v", "o.v"]}}, True, True
    yield "excludes the object", "", {"query": text, "_source": {"excludes": ["v", "o"]}}, True, True
    yield "excludes one vector", "", {"query": text, "_source": {"excludes": ["v"]}}, False, True
    yield "excludes text", "", {"query": text, "_source": {"excludes": ["t"]}}, False, True
    yield "URL includes", "&_source_includes=t", {"query": text}, True, True
    yield "URL _source", "&_source=true", {"query": text}, False, False
    yield "sorted", "", {"query": {"range": {"n": {"gte": 1}}}, "sort": ["n"], "_source": {"includes": ["n"]}}, True, True
    yield "knn query", "", {"query": {"knn": {"v": {"vector": [0.5, 0.25, 0.0, 1.0], "k": 2}}}, "_source": {"includes": ["n"]}}, False, False


def stock_has_knn(stock):
    """Whether the stock node runs the k-NN plugin (`index.knn` is its setting)."""
    plugins = benchhttp.req(stock, "GET", "/_cat/plugins?format=json")
    return any(p.get("component") == "opensearch-knn" for p in plugins)


def check_knn(plugin, stock, shards):
    """An index.knn index whose vectors are stored as k-NN derived-source masks: a direct search
    answers what the search action and stock answer, with k-NN's knn_default_excludes processor
    off (the default) and on, and leaves the requests whose _source would show a vector."""
    name = "/direct-contract-knn-" + uuid.uuid4().hex
    vector = {"type": "knn_vector", "dimension": 4, "method": {"name": "hnsw", "engine": "lucene", "space_type": "l2"}}
    mapping = {"properties": {"t": {"type": "text"}, "n": {"type": "long"}, "v": vector, "o": {"properties": {"v": vector}}}}
    docs = [{"t": "red fox" if n % 2 else "blue dog", "n": n, "v": [n * 0.5, 0.25, 0.0, 1.0], "o": {"v": [0.0, n * 0.25, 0.5, 0.5]}}
            for n in range(6)]
    lines = [line for n, d in enumerate(docs) for line in (json.dumps({"index": {"_id": str(n)}}), json.dumps(d))]
    factories = "cluster.search.enabled_system_generated_factories"
    created, errors = [], []
    # A stock node without the k-NN plugin refuses `index.knn`: the direct path
    # is then held to the plugin's own search action alone.
    nodes = (plugin, stock) if stock_has_knn(stock) else (plugin,)
    if len(nodes) == 1:
        print("direct search: stock node has no k-NN plugin; k-NN cases compare direct with the search action only")
    try:
        for node in nodes:
            options = {"number_of_shards": shards, "number_of_replicas": 0, "index.knn": True,
                       "index.knn.derived_source.enabled": True}
            if node == plugin:
                options["index.engine.accelerated"] = True
                options["index.search.realtime.enabled"] = False
            benchhttp.req(node, "PUT", name, {"settings": options, "mappings": mapping})
            created.append(node)
            bulk = benchhttp.req(node, "POST", name + "/_bulk?refresh=true", "\n".join(lines) + "\n", ndjson=True)
            if bulk["errors"]:
                raise AssertionError(bulk)

        def counter():
            return benchhttp.req(plugin, "GET", "/_plugins/accelerated/stats")["direct_searches"]

        def unspliced():
            return benchhttp.req(plugin, "GET", "/_plugins/accelerated/stats")["accelerated_sources_without_vectors"]

        for excludes in (False, True):
            for node in nodes:
                benchhttp.req(node, "PUT", "/_cluster/settings",
                              {"persistent": {factories: ["knn_default_excludes_factory"] if excludes else None}})
            for label, suffix, body, off, on in knn_cases():
                path = name + "/_search?request_cache=false" + suffix
                try:
                    direct, action = run_pair(benchhttp.for_thread(plugin).json, counter, path, body, on if excludes else off)
                    if (on if excludes else off) and body.get("_source") is not False:
                        before = unspliced()
                        benchhttp.req(plugin, "POST", path, body)
                        if unspliced() == before:
                            raise AssertionError("the direct search put the vectors back into _source to drop them again")
                    baseline = benchhttp.req(stock, "POST", path, body) if stock in nodes else action
                    if "knn" in body["query"]:
                        # Both graphs find the same two of six documents; scores differ in the last bits.
                        got = [sorted(h["_id"] for h in r["hits"]["hits"]) for r in (direct, action, baseline)]
                        if not got[0] == got[1] == got[2]:
                            raise AssertionError(f"ids {got}")
                    elif not answer(direct) == answer(action) == answer(baseline):
                        raise AssertionError(f"candidate={answer(direct)} action={answer(action)} stock={answer(baseline)}")
                except AssertionError as exc:
                    errors.append(f"knn {shards} shard(s), excludes processor {'on' if excludes else 'off'}, {label}: {exc}")
    finally:
        for node in nodes:
            benchhttp.req(node, "PUT", "/_cluster/settings", {"persistent": {factories: None}})
        for node in created:
            benchhttp.req(node, "DELETE", name)
    return errors


if __name__ == "__main__":
    failures = [error for shards in (1, 2) for error in check(sys.argv[1], sys.argv[2], shards)]
    failures.extend(check(sys.argv[1], sys.argv[2], 2, accelerated=False))
    failures.extend(error for shards in (1, 2) for error in check_knn(sys.argv[1], sys.argv[2], shards))
    for error in failures:
        print(error)
    print(f"direct search: {len(failures)} failures in {2 * (len(list(cases())) + 1) + 2 + 4 * len(list(knn_cases()))} comparisons")
    sys.exit(bool(failures))
