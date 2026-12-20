"""Compare initial and late Lucene HNSW mappings on dedicated test nodes."""
import sys
import uuid

import verify_engine as api


def check(base, accelerated, late):
    previous = api.BASE
    api.BASE = base
    path = "/compare-vector-" + uuid.uuid4().hex
    settings = {"number_of_shards": 1, "number_of_replicas": 0, "index.knn": True}
    if accelerated:
        settings["index.engine.accelerated"] = True
    mapping = {"properties": {"emb": {"type": "knn_vector", "dimension": 3,
               "method": {"name": "hnsw", "engine": "lucene", "space_type": "l2"}}}}
    body = {"settings": settings}
    if not late:
        body["mappings"] = mapping
    try:
        api.must("PUT", path, body)
    except Exception:
        api.BASE = previous
        raise
    try:
        api.must("PUT", path + "/_doc/0?refresh=true", {"tag": "before"})
        if late:
            api.must("PUT", path + "/_mapping", mapping)
        api.must("PUT", path + "/_doc/1?refresh=true", {"emb": [1, 2, 3]})
        lines = '{"index":{"_id":"2"}}\n{"emb":[2,3,4]}\n'
        result = api.must("POST", path + "/_bulk?refresh=true", lines, ndjson=True)
        if result["errors"]:
            raise AssertionError(result)
        query = {"query": {"knn": {"emb": {"vector": [1, 2, 3], "k": 2}}}}

        def read():
            res = api.must("POST", path + "/_search", query)
            if res["_shards"]["failed"] or api.must("GET", path + "/_doc/0")["_source"]["tag"] != "before":
                raise AssertionError(res)
            return [(h["_id"], h["_score"]) for h in res["hits"]["hits"]]

        rows = read()
        if [r[0] for r in rows] != ["1", "2"]:
            raise AssertionError(rows)
        api.must("POST", path + "/_flush")
        api.must("POST", path + "/_close")
        api.must("POST", path + "/_open")
        api.must("GET", "/_cluster/health" + path + "?wait_for_status=green&timeout=30s")
        merge = api.must("POST", path + "/_forcemerge?max_num_segments=1")
        if merge["_shards"]["failed"]:
            raise AssertionError(merge)
        api.must("POST", path + "/_refresh")
        shards = api.must("GET", path + "/_segments")["indices"][path[1:]]["shards"]
        if len(shards["0"][0]["segments"]) != 1:
            raise AssertionError(shards)
        if rows != read():
            raise AssertionError("changed after merge")
        return rows
    finally:
        try:
            api.must("DELETE", path)
        finally:
            api.BASE = previous


def compare(stock, plugin):
    for late in [False, True]:
        expected = check(stock, False, late)
        actual = check(plugin, True, late)
        if actual != expected:
            raise AssertionError((actual, expected))
        print("Matched stock k-NN", late, actual)


if __name__ == "__main__":
    compare(sys.argv[1], sys.argv[2])
