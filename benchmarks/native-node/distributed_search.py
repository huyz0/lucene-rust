"""Exercise distributed search on a disposable three-node accelerated cluster."""
import concurrent.futures
import json
import sys
import time
import urllib.error
import urllib.request
import uuid


def run(base):
    name = "enhanced-" + uuid.uuid4().hex
    good, bad = "/" + name + "-a", "/" + name + "-b"

    def request(method, path, body=None, tag=None):
        headers = {"Content-Type": "application/json"}
        if tag:
            headers["X-Opaque-Id"] = tag
        if isinstance(body, bytes):
            headers["Content-Type"] = "application/x-ndjson"
        elif body is not None:
            body = json.dumps(body).encode()
        req = urllib.request.Request(base + path, data=body, headers=headers, method=method)
        with urllib.request.urlopen(req, timeout=60) as response:
            return json.load(response)

    def tasks():
        result = request("GET", "/_tasks?actions=indices:data/read/search*&detailed=true")
        return {key: task for node in result["nodes"].values() for key, task in node["tasks"].items()
                if task.get("headers", {}).get("X-Opaque-Id") == name}

    created = []
    try:
        for index, shards, field in ((good, 8, "n"), (bad, 1, "other")):
            request("PUT", index, {"settings": {"number_of_shards": shards, "number_of_replicas": 1,
                                                  "index.engine.accelerated": True},
                                   "mappings": {"properties": {field: {"type": "long"}}}})
            created.append(index)
        request("POST", bad + "/_doc?refresh=true", {"other": 1})
        for start in range(0, 24000, 3000):
            lines = "".join('{"index":{}}\n' + json.dumps({"n": i, "text": "é\njson" + "x" * 300}) + "\n"
                            for i in range(start, start + 3000))
            assert not request("POST", good + "/_bulk", lines.encode())["errors"]
        request("POST", good + "/_refresh")
        health = request("GET", "/_cluster/health/" + name + "-*?wait_for_status=green&timeout=30s")
        assert health["number_of_nodes"] >= 3 and health["status"] == "green", health
        body = {"size": 9000, "sort": [{"n": "asc"}], "track_total_hits": True,
                "aggs": {"total": {"sum": {"field": "n"}}}}
        result = request("POST", good + "/_search?request_cache=false", body)
        assert [h["_source"]["n"] for h in result["hits"]["hits"]] == list(range(9000))
        assert result["aggregations"]["total"]["value"] == sum(range(24000))
        assert result["_shards"]["successful"] == 8
        print("ordered hits and reduction OK")
        path = "/" + name + "-*/_search?allow_partial_search_results="
        body["size"] = 5
        result = request("POST", path + "true", body)
        assert result["_shards"]["failed"] == 1 and result["_shards"]["successful"] == 8, result["_shards"]
        assert result["hits"]["total"]["value"] == 24000
        assert result["aggregations"]["total"]["value"] == sum(range(24000))
        try:
            request("POST", path + "false", body)
        except urllib.error.HTTPError as exc:
            assert json.load(exc)["error"]["type"] == "search_phase_execution_exception"
        else:
            raise AssertionError("strict search accepted a failed shard")
        print("partial and strict failures OK")
        # Use enough bucket work to catch live child tasks without a sleep inside a script.
        heavy = {"size": 0, "aggs": {"values": {"terms": {"field": "n", "size": 24000}}}}
        with concurrent.futures.ThreadPoolExecutor(1) as pool:
            pending = pool.submit(request, "POST", good + "/_search?request_cache=false", heavy, name)
            deadline = time.monotonic() + 10
            while not pending.done() and time.monotonic() < deadline:
                active = tasks()
                parent = next((key for key, task in active.items()
                               if task["action"] == "indices:data/read/search" and task["cancellable"]), None)
                if parent and any(t.get("parent_task_id") == parent for t in active.values()):
                    break
            else:
                raise AssertionError("no cancellable parent and child observed")
            start = time.monotonic()
            cancelled = request("POST", "/_tasks/" + parent + "/_cancel")
            assert any(parent in node.get("tasks", {}) for node in cancelled["nodes"].values()), cancelled
            try:
                pending.result()
            except urllib.error.HTTPError as exc:
                error = exc.read().decode()
                assert "cancel" in error.lower(), error[:400]
            else:
                raise AssertionError("cancelled search succeeded")
            while tasks():
                if time.monotonic() - start > 5:
                    raise AssertionError("orphaned tasks")
            print("parent and child cancellation observed in %.1f ms" % ((time.monotonic() - start) * 1000))
    finally:
        for index in created:
            request("DELETE", index)


if __name__ == "__main__":
    run(sys.argv[1].rstrip("/"))
