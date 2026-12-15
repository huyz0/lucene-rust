"""Check role restrictions on a disposable three-node TLS cluster configured by ml_access."""
import json
import secrets
import sys
import time
import urllib.error

from ml_access import client, configure


def exercise(clients, password, accelerated):
    call = clients[0]
    api = "_plugins/_security/api/"
    index = "restricted-search"
    settings = {"number_of_shards": 8, "number_of_replicas": 1}
    if accelerated:
        settings["index.engine.accelerated"] = True
    call("PUT", index, {"settings": settings, "mappings": {"properties": {
        k: {"type": "keyword"} for k in ("team", "private", "masked", "public")}}})
    for i in range(32):
        call("PUT", f"{index}/_doc/{i}", {"team": "a" if i % 2 else "b", "private": "secret",
                                          "masked": "sensitive", "public": str(i)}, status=201)
    call("POST", index + "/_refresh")
    health = call("GET", "_cluster/health/" + index + "?wait_for_status=green&timeout=60s")
    assert health["status"] == "green" and health["number_of_nodes"] == 3, health
    role = {"cluster_permissions": ["cluster_composite_ops_ro"], "index_permissions": [{
        "index_patterns": [index], "allowed_actions": ["read"], "dls": json.dumps({"term": {"team": "a"}}),
        "fls": ["~private"], "masked_fields": ["masked"]}]}
    call("PUT", api + "roles/limited_search", role, status=201)
    call("PUT", api + "internalusers/limited_search", {"password": password}, status=201)
    call("PUT", api + "rolesmapping/limited_search", {"users": ["limited_search"]}, status=201)
    body = {"size": 32, "sort": ["public"], "query": {"bool": {"filter": [{"exists": {"field": "team"}}]}},
            "aggs": {"teams": {"terms": {"field": "team"}}}}
    def native_count():
        return sum(c("GET", "_plugins/accelerated/stats")["accelerated_queries"] for c in clients)

    before = native_count() if accelerated else 0
    for call in clients:
        result = call("POST", index + "/_search?request_cache=false&preference=_local", body, "limited_search")
        assert result["_shards"]["successful"] == 8
        hits = result["hits"]["hits"]
        assert sorted(int(h["_id"]) for h in hits) == list(range(1, 32, 2))
        assert all(h["_source"]["team"] == "a" and "private" not in h["_source"] and
                   h["_source"]["masked"] != "sensitive" for h in hits)
        assert result["aggregations"]["teams"]["buckets"] == [{"key": "a", "doc_count": 16}]
    if accelerated:
        print("restricted accelerated shard executions", native_count() - before, flush=True)
    print("restricted search OK", flush=True)
    return [(h["_id"], h["_source"]) for h in hits]


if __name__ == "__main__":
    import os
    import shutil
    import subprocess
    import tempfile
    from pathlib import Path

    # Use private copies only. The demo installer writes fresh test configuration.
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        source = Path(sys.argv[1]).resolve()
        password = "Aa8!" + secrets.token_hex(24)
        template = root / "template"
        for item in ("agent", "bin", "config", "jdk", "lib", "modules", "plugins"):
            shutil.copytree(source / item, template / item, symlinks=True)
        shutil.copytree(Path(sys.argv[2]).resolve(), template / "plugins/opensearch-security")
        tls = configure(template, password)
        processes = []
        try:
            for i in range(3):
                node = root / str(i)
                shutil.copytree(template, node, symlinks=True)
                (node / "logs").mkdir(exist_ok=True)
                opts = "-Xms768m -Xmx768m -XX:ActiveProcessorCount=2 -XX:-UseContainerSupport --enable-native-access=ALL-UNNAMED"
                cmd = ["bin/opensearch", "-Eindices.memory.native_index_buffer_size=64mb",
                       "-Enetwork.host=127.0.0.1", f"-Ehttp.port={19860+i}", f"-Etransport.port={19960+i}",
                       "-Ecluster.name=" + root.name, f"-Enode.name=secure{i}",
                       "-Ediscovery.seed_hosts=127.0.0.1:19960,127.0.0.1:19961,127.0.0.1:19962",
                       "-Ecluster.initial_cluster_manager_nodes=secure0,secure1,secure2"]
                with (root / f"{i}.log").open("w") as log:
                    processes.append(subprocess.Popen(cmd, cwd=node, env=dict(os.environ, OPENSEARCH_JAVA_OPTS=opts),
                                                      stdout=log, stderr=subprocess.STDOUT))
            call = client(tls, password, 19860)
            for _ in range(100):
                if any(p.poll() is not None for p in processes):
                    raise RuntimeError("node exited")
                try:
                    call("GET", "")
                    break
                except (urllib.error.URLError, AssertionError):
                    time.sleep(1)
            else:
                raise RuntimeError("Security startup timeout")
            exercise([client(tls, password, 19860 + i) for i in range(3)], password, (template / "plugins/accelerated-search").exists())
        except Exception:
            for i in range(len(processes)):
                lines = (root / f"{i}.log").read_text().splitlines()
                print([line[:200] for line in lines if "Caused by:" in line or "root cause" in line or "ERROR" in line][-3:])
            raise
        finally:
            for p in processes:
                p.terminate()
            for p in processes:
                p.wait(timeout=60)
