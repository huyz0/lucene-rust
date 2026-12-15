"""Exercise shard routing on a fresh local OpenSearch 3.9 installation with Security."""
import base64
import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
import time
import urllib.error
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

from ml_access import client, configure


def exercise(call, password):
    index = "secured-counts"
    props = {name: {"type": "keyword"} for name in ("tag", "group", "secret", "private_id")}
    props.update(price={"type": "long"}, visibility={"type": "integer"})
    call("PUT", index, {"settings": {"number_of_shards": 1, "number_of_replicas": 0,
         "refresh_interval": "-1", "index.queries.cache.enabled": False},
         "mappings": {"properties": props}})
    n = 65536
    def matches(i):
        a = i % 997 == 0
        b = i % 509 == 0 or i % 7976 == 0
        price = i * 7919 % n
        return (a and b, a or b, a and not b, 33200 <= price < 33232,
                33200 <= price < 34224, a and price < 4096)
    for start in range(0, n, 4096):
        parts = []
        for i in range(start, start + 4096):
            doc = dict(price=i * 7919 % n, visibility=i % 100, secret="hidden", private_id="plain")
            if i % 997 == 0:
                doc["tag"] = "a"
            if i % 509 == 0 or i % 7976 == 0:
                doc["group"] = "x"
            parts.extend(['{"index":{}}', json.dumps(doc)])
        result = call("POST", index + "/_bulk", ("\n".join(parts) + "\n").encode())
        assert not result["errors"]
        call("POST", index + "/_refresh")
    api = "_plugins/_security/api/"
    a = {"term": {"tag": "a"}}
    b = {"term": {"group": "x"}}
    def interval(lo, hi):
        return {"range": {"price": {"gte": lo, "lt": hi}}}
    queries = [{"bool": {"must": a, "filter": b}}, {"bool": {"should": [a, b]}},
               {"bool": {"must": a, "must_not": b}}, interval(33200, 33232),
               interval(33200, 34224), {"bool": {"must": a, "filter": interval(0, 4096)}},
               {"range": {"visibility": {"gte": 0, "lte": 99}}}, {"match_all": {}}]
    roles = {}
    endpoint = index + "/_search?request_cache=false"
    for pct in (1, 10, 50, 90):
        name = "restricted" + str(pct)
        role = {"cluster_permissions": ["cluster_composite_ops_ro"], "index_permissions": [{
            "index_patterns": [index], "allowed_actions": ["read"],
            "dls": json.dumps({"range": {"visibility": {"lt": pct}}}),
            "fls": ["~secret"], "masked_fields": ["private_id"]}]}
        call("PUT", api + "roles/" + name, role, status=201)
        call("PUT", api + "internalusers/" + name, {"password": password}, status=201)
        call("PUT", api + "rolesmapping/" + name, {"users": [name]}, status=201)
        roles[name] = [sum(col) for col in zip(*(matches(i) for i in range(n) if i % 100 < pct))]
        roles[name].append(sum(i % 100 < pct for i in range(n)))
        roles[name].append(roles[name][-1])
        check = call("POST", endpoint, {"size": 5, "track_total_hits": True}, name)["hits"]
        assert check["total"]["value"] == sum(i % 100 < pct for i in range(n))
        assert len(check["hits"]) == 5
        for hit in check["hits"]:
            doc = hit["_source"]
            assert doc["visibility"] < pct and "secret" not in doc and doc["private_id"] != "plain"
    def stats():
        counters = call("GET", "_plugins/accelerated/stats")
        return counters["accelerated_queries"], Counter(counters.get("fallbacks", {}))
    def count(pair):
        name, i = pair
        data = call("POST", endpoint, {"size": 0, "track_total_hits": True, "query": queries[i]}, name)
        assert data["_shards"]["successful"] == 1 and not data["timed_out"]
        assert data["hits"]["total"] == {"value": roles[name][i], "relation": "eq"}, (name, i, data["hits"]["total"])
    report = {}
    with ThreadPoolExecutor(max_workers=4) as pool:
        labels = ("and", "or", "exclude", "range32", "range1024", "term_range", "full_domain", "match_all")
        for i, label in enumerate(labels):
            tasks = [(name, i) for _ in range(5) for name in roles]
            old, reasons = stats()
            list(pool.map(count, tasks))
            new, end = stats()
            report[label] = dict(requests=len(tasks), accelerated=new - old, fallback_reasons=dict(end - reasons))
            print(label, report[label], flush=True)
        call("PUT", index + "/_settings", {"index.search.accelerated": False})
        for i, label in enumerate(labels):
            tasks = [(name, i) for _ in range(5) for name in roles]
            old, _ = stats()
            list(pool.map(count, tasks))
            new, _ = stats()
            assert new == old, (label, old, new)
            report[label]["java_controls"] = len(tasks)
    Path("secure-routes.json").write_text(json.dumps(report, indent=2) + "\n")


def main():
    home = Path(sys.argv[1]).resolve()
    if (home / "data").exists() or (home / "config/opensearch.keystore").exists():
        raise RuntimeError("Use a fresh disposable distribution")
    (home / "logs").mkdir(exist_ok=True)
    password = "Aa8!" + secrets.token_hex(24)
    env = dict(os.environ, OPENSEARCH_JAVA_HOME=str(home / "jdk"))
    ks = "bin/opensearch-keystore"
    subprocess.run([ks, "create"], cwd=home, env=env, check=True)
    subprocess.run([ks, "add", "--stdin", "--force", "indices.store.encrypted.local_key"],
                   input=base64.b64encode(secrets.token_bytes(32)), cwd=home, env=env, check=True)
    tls = configure(home, password)
    env["OPENSEARCH_JAVA_OPTS"] = "-Xms768m -Xmx768m -XX:ActiveProcessorCount=4 -XX:-UseContainerSupport --enable-native-access=ALL-UNNAMED"
    command = ["bin/opensearch", "-Ediscovery.type=single-node", "-Enetwork.host=127.0.0.1",
               "-Ehttp.port=19860", "-Etransport.port=19960", "-Eindices.memory.native_index_buffer_size=64mb"]
    with open("secure-node.log", "w") as log:
        node = subprocess.Popen(command, cwd=home, env=env, stdout=log, stderr=subprocess.STDOUT)
        try:
            call = client(tls, password, 19860)
            for _ in range(150):
                if node.poll() is not None:
                    raise RuntimeError("See secure-node.log")
                try:
                    call("GET", "")
                    break
                except (AssertionError, urllib.error.URLError):
                    time.sleep(1)
            else:
                raise RuntimeError("Security startup timeout")
            exercise(call, password)
        finally:
            node.terminate()
            node.wait(timeout=60)


if __name__ == "__main__":
    main()
