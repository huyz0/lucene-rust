"""Compare late-mapped term vectors on dedicated stock and accelerated test nodes."""
import json
import sys
import urllib.request
import urllib.error
import uuid


def request(url, method, path, body=None):
    bulk = isinstance(body, str)
    if body is not None:
        body = (body if bulk else json.dumps(body)).encode()
    headers = {"Content-Type": "application/x-ndjson" if bulk else "application/json"}
    req = urllib.request.Request(url + path, data=body, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=45) as response:
            return json.load(response)
    except urllib.error.HTTPError as exc:
        raise RuntimeError(f"{url}{path} {exc.code} {exc.read().decode()}") from exc


def exercise(url, accelerated):
    index = "/tv-" + uuid.uuid4().hex
    settings = {"number_of_shards": 1, "number_of_replicas": 0}
    if accelerated:
        settings["index.engine.accelerated"] = True
    settings["analysis"] = {
        "analyzer": {"payload": {"type": "custom", "tokenizer": "whitespace", "filter": ["delimited_payload"]}}
    }
    request(url, "PUT", index, {"settings": settings})
    try:
        request(url, "PUT", index + "/_doc/0?refresh=true", {"other": 1})
        modes = ["yes", "with_positions", "with_offsets", "with_positions_offsets",
                 "with_positions_payloads", "with_positions_offsets_payloads"]
        fields = {mode: {"type": "text", "term_vector": mode,
                         "analyzer": "payload" if "payloads" in mode else "standard"} for mode in modes}
        fields["docs_only"] = {"type": "text", "index_options": "docs", "term_vector": "with_positions_offsets"}
        request(url, "PUT", index + "/_mapping", {"properties": fields})
        doc = {name: ["z|1 a z|2", "z"] if "payloads" in name else ["z a z", "z"] for name in fields}
        request(url, "PUT", index + "/_doc/1?refresh=true", doc)
        bulk = '{"index":{"_id":"2"}}\n' + json.dumps(doc) + '\n{"index":{"_id":"3"}}\n{"yes":""}\n'
        result = request(url, "POST", index + "/_bulk?refresh=true", bulk)
        if result["errors"]:
            raise AssertionError(result)

        def read():
            result = []
            for i in [1, 2, 3]:
                path = index + f"/_termvectors/{i}?realtime=false&field_statistics=false&term_statistics=false"
                result.append(request(url, "GET", path)["term_vectors"])
            return result

        before = read()
        request(url, "POST", index + "/_flush")
        request(url, "POST", index + "/_forcemerge?max_num_segments=1")
        request(url, "POST", index + "/_refresh")
        if before != read():
            raise AssertionError(f"{url} vectors changed during merge")
        request(url, "POST", index + "/_close")
        request(url, "POST", index + "/_open")
        request(url, "GET", "/_cluster/health" + index + "?wait_for_status=green&timeout=30s")
        if before != read():
            raise AssertionError(f"{url} vectors changed during reopen")
        request(url, "PUT", index + "/_doc/4?refresh=true", doc)
        stored = request(url, "GET", index + "/_termvectors/4?realtime=false&field_statistics=false&term_statistics=false")
        if stored["term_vectors"] != before[0]:
            raise AssertionError(stored)
        hits = request(url, "POST", index + "/_search", {"query": {"term": {"docs_only": "z"}}})
        if sorted(hit["_id"] for hit in hits["hits"]["hits"]) != ["1", "2", "4"]:
            raise AssertionError(hits)
        request(url, "PUT", index + "/_doc/1?refresh=true", {"with_positions": "new new"})
        replacement = read()[0]
        if set(replacement) != {"with_positions"} or set(replacement["with_positions"]["terms"]) != {"new"}:
            raise AssertionError(replacement)
        if before[0]["with_positions"]["terms"]["z"]["term_freq"] != 3:
            raise AssertionError(before)
        return before, replacement
    finally:
        request(url, "DELETE", index)


if __name__ == "__main__":
    stock = exercise(sys.argv[1], False)
    plugin = exercise(sys.argv[2], True)
    if stock != plugin:
        raise AssertionError(f"stock {stock!r}, accelerated {plugin!r}")
    print("Term vectors match stock before and after merge")
