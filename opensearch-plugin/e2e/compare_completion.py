"""Exercise a completion mapping added after the first refresh on dedicated test nodes."""
import json
import sys
import uuid

import verify_engine as api


def suggestions(index):
    rows = []
    for name, options in [
        ("s", {}), ("s", {"fuzzy": {"fuzziness": 1}}),
        ("ctx", {"contexts": {"kind": ["red"]}}),
    ]:
        body = {"suggest": {"test": {"prefix": "al", "completion": {"field": name, **options}}}}
        response = api.must("POST", index + "/_search", body)
        if response["_shards"]["failed"]:
            raise AssertionError(response)
        rows.append([(v["_id"], v["text"], v["_score"]) for v in response["suggest"]["test"][0]["options"]])
    return rows


def exercise(base, accelerated):
    api.BASE = base
    index = "/late-completion-" + uuid.uuid4().hex
    settings = {"number_of_shards": 1, "number_of_replicas": 0}
    if accelerated:
        settings["index.engine.accelerated"] = True
    api.must("PUT", index, {"settings": settings})
    try:
        api.must("PUT", index + "/_doc/0?refresh=true", {"other": 0})
        api.must("PUT", index + "/_mapping", {"properties": {
            "s": {"type": "completion", "analyzer": "stop"},
            "ctx": {"type": "completion", "contexts": [{"name": "kind", "type": "category"}]},
        }})
        def doc(term, weight, color):
            value = {"input": term, "weight": weight}
            return {"s": value, "ctx": {**value, "contexts": {"kind": [color]}}, "other": weight}

        # The first segment containing s has no terms to stamp a postings format on.
        api.must("PUT", index + "/_doc/stop?refresh=true", {"s": "the"})
        api.must("PUT", index + "/_doc/1?refresh=true", doc("alpha", 3, "red"))
        bulk = '{"index":{"_id":"2"}}\n' + json.dumps(doc("alpine", 8, "blue")) + "\n"
        status, result = api.req("POST", index + "/_bulk?refresh=true", bulk, ndjson=True)
        if status != 200 or result["errors"]:
            raise AssertionError(result)
        initial = suggestions(index)
        if [v[1] for v in initial[0]] != ["alpine", "alpha"] or [v[1] for v in initial[2]] != ["alpha"]:
            raise AssertionError(initial)
        api.must("POST", index + "/_flush")
        api.must("POST", index + "/_close")
        api.must("POST", index + "/_open")
        api.must("GET", "/_cluster/health" + index + "?wait_for_status=green&timeout=30s")
        api.must("POST", index + "/_forcemerge?max_num_segments=1")
        api.must("POST", index + "/_refresh")
        if suggestions(index) != initial:
            raise AssertionError("suggestions changed on reopen and merge")
        api.must("PUT", index + "/_doc/1?refresh=true", doc("algebra", 20, "blue"))
        changed = suggestions(index)
        if changed[2] or changed[0][0][1] != "algebra":
            raise AssertionError(changed)
        return initial, changed
    finally:
        api.must("DELETE", index)


if __name__ == "__main__":
    expected = exercise(sys.argv[1], False)
    found = exercise(sys.argv[2], True)
    if expected != found:
        raise AssertionError((expected, found))
    print("Completion results match stock before and after reopen, merge and replacement")
