#!/usr/bin/env python3
"""The Rust engine in a three-node cluster, driven by scripts/verify-opensearch-cluster.sh.

os1 and os2 serve Rust-engine indices with the Rust writer; os3 runs with
indices.engine.accelerated.node_enabled: false and serves them with OpenSearch's own engine. Every write
the test makes is recorded in a model of what was acknowledged, and every copy of the shard --
read with preference=_only_nodes -- must hold exactly that, after each of:

  1. document replication, a Rust primary and a Rust replica;
  2. peer recovery of a new replica on the Java node: a Rust primary with a Java replica;
  3. failover: the primary's node stops, a replica is promoted, writes continue;
  4. the stopped node rejoins and recovers as a replica;
  5. relocation Rust -> Java: the primary moves to the Java node, whose engine then writes into
     the Rust-written segments -- a Java primary with Rust replicas once they return;
  6. relocation Java -> Rust: back to a Rust node, whose writer then soft-deletes documents in
     Java-written (compound) segments;
  7. segment replication: a Java primary whose replicas open its segments and answer the plugin's
     native queries;
  8. segment replication with a Rust primary: replicas copy the Rust writer's segments, a replica
     is promoted into the Rust engine when the primary's node stops, the node rejoins as a
     replica, a replica on the Java node joins, and a force merge replicates.

Standard library only.
"""
import json
import nodectl
from pathlib import Path
import random
import sys
import time
import urllib.error
import urllib.request

NODES = {"os1": 9201, "os2": 9202, "os3": 9203}
FAILURES = []
CHECKS = [0]
DOWN = set()


def req(method, path, body=None, ndjson=False, node=None):
    targets = [node] if node else [n for n in NODES if n not in DOWN]
    last = None
    for n in targets:
        data = None
        headers = {}
        if body is not None:
            data = body.encode() if isinstance(body, str) else json.dumps(body).encode()
            headers["content-type"] = "application/x-ndjson" if ndjson else "application/json"
        r = urllib.request.Request(f"http://localhost:{NODES[n]}{path}", data=data, method=method, headers=headers)
        try:
            with urllib.request.urlopen(r, timeout=120) as resp:
                return resp.status, json.load(resp)
        except urllib.error.HTTPError as e:
            text = e.read().decode()
            try:
                return e.code, json.loads(text)
            except ValueError:
                return e.code, {"raw": text}
        except (urllib.error.URLError, ConnectionError, OSError) as e:
            last = e
    raise RuntimeError(f"{method} {path}: no node answered ({last})")


def must(method, path, body=None, ndjson=False, node=None):
    status, out = req(method, path, body, ndjson, node)
    if status not in (200, 201):
        raise RuntimeError(f"{method} {path}: {status} {json.dumps(out)[:600]}")
    return out


def check(ok, what):
    CHECKS[0] += 1
    if not ok:
        FAILURES.append(what)
        print("FAIL:", what, flush=True)


def wait(pred, what, timeout=180):
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            if pred():
                return True
        except RuntimeError:
            pass
        time.sleep(1)
    check(False, f"timed out waiting for {what}")
    return False


def health(index, status):
    st, h = req("GET", f"/_cluster/health/{index}?wait_for_status={status}&timeout=5s")
    return st == 200 and h.get("status") in (("green",) if status == "green" else ("green", status)) \
        and not h.get("timed_out", False) and h.get("relocating_shards", 0) == 0 and h.get("initializing_shards", 0) == 0


def copies(index):
    """{node name: primary?} for shard 0."""
    rows = must("GET", f"/_cat/shards/{index}?format=json&h=shard,prirep,state,node")
    return {r["node"]: r["prirep"] == "p" for r in rows if r["state"] == "STARTED"}


def primary(index):
    return next(n for n, p in copies(index).items() if p)


def engines(node):
    return must("GET", "/_plugins/accelerated/stats", node=node).get("engines", {})


WORDS = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu".split()


class Model:
    def __init__(self, index, seed):
        self.index = index
        self.docs = {}
        self.r = random.Random(seed)

    def source(self, i):
        r = self.r
        return {"title": " ".join(r.choice(WORDS) for _ in range(1 + r.randrange(5))),
                "n": r.randrange(100000), "tag": f"t{r.randrange(8)}"}

    def ops(self, count, ids=400):
        lines, expect = [], []
        present = set(self.docs)  # as the bulk will leave it, operation by operation
        for _ in range(count):
            doc_id = f"d{self.r.randrange(ids)}"
            k = self.r.random()
            if k < 0.6 or doc_id not in present:
                present.add(doc_id)
                src = self.source(doc_id)
                lines += [{"index": {"_id": doc_id}}, src]
                expect.append((doc_id, "index", src))
            elif k < 0.8:
                patch = {"n": self.r.randrange(100), "tag": "upd"}
                lines += [{"update": {"_id": doc_id}}, {"doc": patch}]
                expect.append((doc_id, "update", patch))
            else:
                present.discard(doc_id)
                lines += [{"delete": {"_id": doc_id}}]
                expect.append((doc_id, "delete", None))
        out = must("POST", f"/{self.index}/_bulk", "\n".join(json.dumps(l) for l in lines) + "\n", ndjson=True)
        for item, (doc_id, kind, payload) in zip(out["items"], expect):
            (_, res), = item.items()
            status = res.get("status", 500)
            if status >= 300:
                check(status == 404 and kind == "delete", f"{self.index}: {kind} {doc_id} failed: {res}")
                continue
            if kind == "index":
                self.docs[doc_id] = dict(payload)
            elif kind == "update":
                self.docs[doc_id].update(payload)
            else:
                self.docs.pop(doc_id, None)
        must("POST", f"/{self.index}/_refresh")

    def copy_matches(self, node):
        out = must("POST", f"/{self.index}/_search?preference=_only_nodes:{node}&request_cache=false",
                   {"size": 10000, "query": {"match_all": {}}})
        got = {h["_id"]: h["_source"] for h in out["hits"]["hits"]}
        self.last_diff = {
            "missing": sorted(set(self.docs) - set(got))[:10],
            "extra": sorted(set(got) - set(self.docs))[:10],
            "different": sorted(k for k in set(got) & set(self.docs) if got[k] != self.docs[k])[:10],
        }
        return got == self.docs

    def verify(self, label):
        """Every started copy holds exactly the acknowledged documents, and a query agrees."""
        nodes = sorted(copies(self.index))
        for node in nodes:
            ok = wait(lambda: self.copy_matches(node), f"{label}: copy on {node} to catch up", 120)
            check(ok, f"{label}: copy on {node} holds the acknowledged documents {'' if ok else self.last_diff}")
        query = {"size": 50, "query": {"match": {"title": "alpha gamma"}}, "sort": [{"_id": "asc"}]}
        results = {}
        for node in nodes:
            out = must("POST", f"/{self.index}/_search?preference=_only_nodes:{node}&request_cache=false", query)
            results[node] = ([h["_id"] for h in out["hits"]["hits"]], out["hits"]["total"]["value"])
        check(len(set(map(json.dumps, results.values()))) == 1, f"{label}: a query agrees on every copy: {results}")
        print(f"{label}: {len(self.docs)} documents on {nodes}", flush=True)


def docker(verb, name):
    """What `docker stop`/`start` did to a container: SIGTERM or relaunch the node of that name."""
    {"stop": nodectl.stop, "start": lambda n: nodectl.start(n, wait=False)}[verb](name)


def settings(index, s):
    must("PUT", f"/{index}/_settings", s)


def realtime_docrep():
    """A coordinator with no copies searches both replicas immediately after each bulk ack."""
    index = "realtime_docrep"
    must("PUT", f"/{index}", {"settings": {
        "number_of_shards": 2, "number_of_replicas": 1, "index.replication.type": "DOCUMENT",
        "index.routing.allocation.include._name": "os1,os2", "index.engine.accelerated": True,
        "index.search.realtime.enabled": True, "index.search.realtime.max_staleness": "0ms",
        "refresh_interval": "-1"}, "mappings": {"properties": {"tag": {"type": "keyword"}, "revision": {"type": "keyword"}}}})
    wait(lambda: health(index, "green"), "realtime document replicas ready")
    nodes = {node_id: node["name"] for node_id, node in must("GET", "/_nodes")["nodes"].items()}

    def stats():
        out = must("GET", f"/{index}/_stats/search,refresh,indexing?level=shards")
        info = out["indices"][index]
        copies = {}
        for shard, group in info["shards"].items():
            for copy in group:
                routing = copy["routing"]
                node = nodes[routing["node"]]
                # External segment stats can hide a segment opened only by the internal reader.
                data = Path(nodectl.data_dir(node))
                directory, = data.glob(f"**/indices/{info['uuid']}/{shard}/index")
                copy["files"] = {p.name for p in directory.glob("*.si")}
                copies[shard, routing["primary"], node] = copy
        return copies

    ids = [str(i) for i in range(16)]
    query = {"size": len(ids), "aggs": {tag: {"filter": {"term": {"tag": tag}}}
                                       for tag in ("pending", "replaced", "updated")}}

    expected = {}

    def mutate(before, action, targets, body, result):
        lines = []
        for i in targets:
            lines.append({action: {"_id": i}})
            if action == "index":
                # A partial update must preserve the latest untouched field for this exact ID.
                expected[i] = {**body, "revision": f"{body['revision']}-{i}"}
                lines.append(expected[i])
            elif action == "update":
                expected[i].update(body["doc"])
                lines.append(body)
            else:
                del expected[i]
        bulk = must("POST", f"/{index}/_bulk?refresh=false&wait_for_active_shards=all",
                    "".join(json.dumps(line) + "\n" for line in lines), ndjson=True)
        check(not bulk["errors"] and len(bulk["items"]) == len(targets) and
              all(item[action]["result"] == result and item[action]["_shards"]["successful"] == 2
                  for item in bulk["items"]), f"{action}: expected {result} on both copies: {bulk}")
        # Check the live sources and all indexed tags in the very first search.
        out = must("POST", f"/{index}/_search?preference=_replica&request_cache=false&allow_partial_search_results=false",
                   query, node="os3")
        hits = out["hits"]
        check(out["_shards"]["successful"] == 2 and hits["total"]["value"] == len(expected) and
              {h["_id"]: h["_source"] for h in hits["hits"]} == expected,
              f"{action}: replica hits differ from acknowledged state: {out}")
        counts = {name: out["aggregations"][name]["doc_count"] for name in query["aggs"]}
        check(counts == {name: sum(doc["tag"] == name for doc in expected.values()) for name in query["aggs"]},
              f"{action}: unexpected replica term counts {counts}")
        repeated = must("POST", f"/{index}/_search?preference=_replica&request_cache=false&allow_partial_search_results=false",
                        query, node="os3")
        check(repeated["hits"]["total"] == hits["total"] and
              {h["_id"]: h["_source"] for h in repeated["hits"]["hits"]} == expected and
              repeated["aggregations"] == out["aggregations"], f"{action}: repeated replica search changed")
        after = stats()
        check(len(before) == 4 and before.keys() == after.keys(), f"{action}: same four shard copies")
        metric = "delete_total" if action == "delete" else "index_total"
        for key, old in before.items():
            new = after[key]
            queries = new["search"]["query_total"] - old["search"]["query_total"]
            check(queries == (0 if key[1] else 2), f"{action} {key}: replica-only query count delta {queries}")
            check(new["indexing"][metric] > old["indexing"][metric], f"{action} {key}: received mutations")
            for counter in ("total", "external_total"):
                check(new["refresh"][counter] == old["refresh"][counter], f"{result} {key}: no refresh ({counter})")
            check(new["files"] == old["files"], f"{result} {key}: segments {old['files']} -> {new['files']}")
        print(f"realtime replicas after {action}: {counts}", flush=True)
        return after

    created = mutate(stats(), "index", ids, {"tag": "pending", "revision": "first"}, "created")
    usage = must("GET", f"/{index}/_stats/segments")["_all"]["total"]["segments"]
    check(usage["version_map_memory_in_bytes"] == 0, f"ordinary IDs use writer buffers: {usage}")
    original = must("GET", f"/{index}/_doc/0", node="os3")
    check(original["_version"] == 1 and original["_source"] == expected["0"], "buffered GET after insert")
    replaced = mutate(created, "index", ids, {"tag": "replaced", "revision": "second"}, "updated")
    stale = f"if_seq_no={original['_seq_no']}&if_primary_term={original['_primary_term']}"
    status, _ = req("PUT", f"/{index}/_doc/0?{stale}", {"tag": "stale"}, node="os3")
    check(status == 409, f"stale buffered write returned {status}")
    updated = mutate(replaced, "update", ids, {"doc": {"tag": "updated"}}, "updated")
    deleted = mutate(updated, "delete", ids[::2], None, "deleted")
    check(req("GET", f"/{index}/_doc/0", node="os3")[0] == 404, "tombstone masks buffered source")
    recreated = mutate(deleted, "index", ids[::2], {"tag": "pending", "revision": "again"}, "created")
    current = must("GET", f"/{index}/_doc/0", node="os3")
    check(current["_version"] == 5 and current["_source"] == expected["0"], "recreated ID and version")
    mutate(recreated, "delete", ids[::2], None, "deleted")
    must("POST", f"/{index}/_refresh")
    # Prime the empty view. The next replacement must invalidate it on both replicas.
    for _ in range(2):
        out = must("POST", f"/{index}/_search?preference=_replica&request_cache=false&allow_partial_search_results=false",
                   query, node="os3")
        check({h["_id"]: h["_source"] for h in out["hits"]["hits"]} == expected, "replicas after refresh")
    refreshed = stats()
    check(len(refreshed) == 4 and all(c["files"] for c in refreshed.values()), "explicit refresh writes every copy")
    # Exercise the new version map and mask the previous versions in refreshed segments.
    remaining = ids[1::2]
    replaced = mutate(refreshed, "index", remaining, {"tag": "replaced", "revision": "third"}, "updated")
    mutate(replaced, "update", remaining, {"doc": {"tag": "pending"}}, "updated")
    must("DELETE", f"/{index}")


def realtime_reader_handoff():
    """GET must use the installed reader even while external searches retain older buffers."""
    for disabled in (False, True):
        index = f"handoff-{int(disabled)}"
        must("PUT", f"/{index}", {"settings": {
            "number_of_shards": 1, "number_of_replicas": 1, "index.replication.type": "DOCUMENT",
            "index.routing.allocation.include._name": "os1,os2", "index.engine.accelerated": True,
            "index.search.realtime.enabled": True, "refresh_interval": "-1"},
            "mappings": {"_source": {"enabled": not disabled}}})
        try:
            wait(lambda: health(index, "green"), "handoff replicas")
            for boundary in ("_refresh", "_flush"):
                path = f"/{index}/_doc/{boundary[1:]}"
                if not disabled:
                    path += "?routing=route42"
                must("PUT", path, {"tag": boundary})
                must("POST", f"/{index}/{boundary}")
                for preference in ("_primary", "_replica"):
                    url = path + ("?" if disabled else "&") + "preference=" + preference
                    doc = must("GET", url, node="os3")
                    check(doc["found"] and doc["_version"] == 1, f"{boundary} {preference} missing document")
                    if disabled:
                        check("_source" not in doc, f"{boundary} {preference} unexpected source")
                    else:
                        check(doc.get("_routing") == "route42" and doc.get("_source") == {"tag": boundary},
                              f"{boundary} {preference} routed GET: {doc}")
        finally:
            must("DELETE", f"/{index}")


def main():
    wait(lambda: must("GET", "/_cluster/health")["number_of_nodes"] == 3, "three nodes", 300)
    for idx in ("docrep", "segrep", "segrep_rust", "realtime_docrep"):
        req("DELETE", f"/{idx}")

    realtime_docrep()
    realtime_reader_handoff()

    # 1. Document replication: a Rust primary and a Rust replica.
    must("PUT", "/docrep", {"settings": {
        "number_of_shards": 1, "number_of_replicas": 1, "index.replication.type": "DOCUMENT",
        "index.engine.accelerated": True, "index.routing.allocation.include._name": "os1,os2"}})
    wait(lambda: health("docrep", "green"), "docrep green")
    m = Model("docrep", 1)
    for _ in range(5):
        m.ops(300)
    m.verify("document replication (Rust primary, Rust replica)")
    for node in ("os1", "os2"):
        check(engines(node).get("accelerated", 0) >= 1, f"{node} runs the accelerated engine: {engines(node)}")

    # 2. Peer recovery onto the Java node.
    settings("docrep", {"index.number_of_replicas": 2, "index.routing.allocation.include._name": "os1,os2,os3"})
    wait(lambda: health("docrep", "green"), "three copies")
    check(engines("os3").get("standard", 0) >= 1, f"os3 runs Java's engine: {engines('os3')}")
    m.verify("peer recovery (Rust primary, new Java replica)")
    m.ops(300)
    m.verify("writes to a Rust primary with a Java replica")

    # 3. Failover: stop the primary's node.
    p = primary("docrep")
    docker("stop", p)
    DOWN.add(p)
    wait(lambda: health("docrep", "yellow") and primary("docrep") != p, "a replica promoted")
    q = primary("docrep")
    print(f"primary {p} stopped; {q} promoted", flush=True)
    m.ops(300)
    m.verify(f"writes after failover to {q}")

    # 4. The stopped node rejoins as a replica.
    docker("start", p)
    DOWN.discard(p)
    wait(lambda: must("GET", "/_cluster/health", node=q)["number_of_nodes"] == 3, "the node rejoins", 300)
    wait(lambda: health("docrep", "green"), "green again", 300)
    m.verify("the stopped node recovered as a replica")

    # 5. Relocation Rust -> Java: one copy, pinned to os3; then Rust replicas return.
    settings("docrep", {"index.number_of_replicas": 0})
    wait(lambda: health("docrep", "green"), "one copy")
    if primary("docrep") == "os3":
        settings("docrep", {"index.routing.allocation.include._name": "os1"})
        wait(lambda: health("docrep", "green") and primary("docrep") == "os1", "the primary on os1")
        m.ops(300)
    settings("docrep", {"index.routing.allocation.include._name": "os3"})
    wait(lambda: health("docrep", "green") and primary("docrep") == "os3", "the primary relocated to os3")
    m.ops(300)
    m.verify("relocated Rust -> Java; Java's engine writes into Rust-written segments")
    settings("docrep", {"index.number_of_replicas": 2, "index.routing.allocation.include._name": "os1,os2,os3"})
    wait(lambda: health("docrep", "green"), "Rust replicas of a Java primary", 300)
    if primary("docrep") == "os3":
        m.ops(300)
        m.verify("a Java primary with Rust replicas")

    # 6. Relocation Java -> Rust: the Rust writer soft-deletes into Java's compound segments.
    settings("docrep", {"index.number_of_replicas": 0, "index.routing.allocation.include._name": "os1"})
    wait(lambda: health("docrep", "green") and primary("docrep") == "os1", "the primary relocated to os1")
    m.ops(600)
    m.verify("relocated Java -> Rust; the accelerated writer updates Java-written segments")
    settings("docrep", {"index.number_of_replicas": 2, "index.routing.allocation.include._name": "os1,os2,os3"})
    wait(lambda: health("docrep", "green"), "three copies again", 300)
    m.verify("replicas recovered from the Rust primary")
    must("POST", "/docrep/_forcemerge?max_num_segments=1")
    must("POST", "/docrep/_refresh")
    m.verify("force-merged")

    # 7. Segment replication: a Java primary, replicas opening its segments natively...
    must("PUT", "/segrep", {"settings": {
        "number_of_shards": 1, "number_of_replicas": 2, "index.replication.type": "SEGMENT"}})
    wait(lambda: health("segrep", "green"), "segrep green")
    sr = Model("segrep", 2)
    for _ in range(4):
        sr.ops(300)
    sr.verify("segment replication (Java primary, replicas read natively)")
    replica = next(n for n, prim in copies("segrep").items() if not prim)
    before = must("GET", "/_plugins/accelerated/stats", node=replica)["accelerated_queries"]
    must("POST", f"/segrep/_search?preference=_only_nodes:{replica}&request_cache=false",
         {"query": {"match": {"title": "alpha"}}})
    after = must("GET", "/_plugins/accelerated/stats", node=replica)["accelerated_queries"]
    check(after > before, f"the replica on {replica} answered a match query natively: {before} -> {after}")

    # 8. Segment replication with a Rust primary: its replicas copy the Rust writer's segments.
    must("PUT", "/segrep_rust", {"settings": {
        "number_of_shards": 1, "number_of_replicas": 1, "index.replication.type": "SEGMENT",
        "index.engine.accelerated": True, "index.routing.allocation.include._name": "os1,os2"}})
    wait(lambda: health("segrep_rust", "green"), "segrep_rust green")
    rs = Model("segrep_rust", 3)
    for _ in range(4):
        rs.ops(300)
    rs.verify("segment replication (Rust primary, replica copying its segments)")
    p = primary("segrep_rust")
    r = next(n for n, prim in copies("segrep_rust").items() if not prim)
    check(engines(r).get("nrt_replica", 0) >= 1, f"the replica on {r} runs NRTReplicationEngine: {engines(r)}")
    native = engines(p).get("segrep_primary") == "accelerated"
    print(f"segment-replication primaries: {engines(p).get('segrep_primary')}", flush=True)
    if not native:
        check(engines(p).get("accelerated_indexer", 0) >= 1, f"the primary on {p} was built by AcceleratedIndexerFactory: {engines(p)}")

    # Promotion: the replica becomes a Rust primary on the segments it copied.
    rust_before = engines(r).get("accelerated", 0)
    docker("stop", p)
    DOWN.add(p)
    wait(lambda: health("segrep_rust", "yellow") and primary("segrep_rust") == r, "the segrep replica promoted")
    # The cluster state names r primary before its IndexShard swaps the NRTReplicationEngine for
    # a primary engine (the promotion runs on the shard's own thread after the primary-term
    # bump), so the new engine may not be counted yet: wait for it rather than read once.
    wait(lambda: engines(r).get("accelerated", 0) > rust_before, f"{r}'s promoted engine", 60)
    check(engines(r).get("accelerated", 0) > rust_before, f"{r} was promoted into the accelerated engine: {engines(r)}")
    if not native:
        check(engines(r).get("accelerated_indexer", 0) >= 1, f"the promoted engine on {r} went through AcceleratedIndexerFactory: {engines(r)}")
    rs.ops(300)
    rs.verify(f"writes after a segment-replication promotion to {r}")
    docker("start", p)
    DOWN.discard(p)
    wait(lambda: must("GET", "/_cluster/health", node=r)["number_of_nodes"] == 3, "the node rejoins", 300)
    wait(lambda: health("segrep_rust", "green"), "segrep_rust green again", 300)
    rs.verify("the stopped node rejoined as a segment-replication replica")

    # Relocation: the primary moves to the other Rust node, whose new Rust primary takes over
    # through a round of segment replication at handoff.
    src = primary("segrep_rust")
    dst = "os2" if src == "os1" else "os1"
    settings("segrep_rust", {"index.number_of_replicas": 0, "index.routing.allocation.include._name": src})
    wait(lambda: health("segrep_rust", "green") and set(copies("segrep_rust")) == {src}, "one segrep copy")
    settings("segrep_rust", {"index.routing.allocation.include._name": dst})
    wait(lambda: health("segrep_rust", "green") and primary("segrep_rust") == dst, f"the segrep primary relocated to {dst}")
    rs.ops(300)
    rs.verify(f"a segment-replication primary relocated {src} -> {dst}")

    # A replica on the Java node too, then a merge the replicas must copy.
    settings("segrep_rust", {"index.number_of_replicas": 2, "index.routing.allocation.include._name": "os1,os2,os3"})
    wait(lambda: health("segrep_rust", "green"), "three segrep copies", 300)
    rs.ops(300)
    rs.verify("a Rust segment-replication primary with a replica on the Java node")
    must("POST", "/segrep_rust/_forcemerge?max_num_segments=1")
    must("POST", "/segrep_rust/_refresh")
    rs.verify("segment replication after a force merge")

    def merged_everywhere():
        rows = must("GET", "/_cat/segments/segrep_rust?format=json&h=prirep,id,segment,docs.count")
        per_node = {}
        for row in rows:
            per_node.setdefault(row["id"], set()).add(row["segment"])
        return len(per_node) == 3 and all(len(v) == 1 for v in per_node.values()) and \
            len({next(iter(v)) for v in per_node.values()}) == 1
    if not wait(merged_everywhere, "every copy holds the one merged segment", 120):
        print(must("GET", "/_cat/segments/segrep_rust?format=json&h=prirep,id,segment"), flush=True)
    rs.ops(100)
    rs.verify("writes after the merge replicated")

    print(f"verify_cluster: {CHECKS[0]} checks, {len(FAILURES)} failures", flush=True)
    sys.exit(1 if FAILURES else 0)


if __name__ == "__main__":
    main()
