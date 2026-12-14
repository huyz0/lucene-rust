#!/usr/bin/env python3
"""Compare paginated expiry with stock, then interrupt an accelerated scan between containers."""
import argparse
import json
from pathlib import Path
import runpy
import secrets
import time
import urllib.request

ml = runpy.run_path(str(Path(__file__).with_name("check-ml-v2.py")))["ml"]
base = "/_plugins/_ml/memory_containers/"
execute = base + "_retention/_execute"
registry = "/.plugins-ml-am-memory-container"
working = "/.plugins-ml-am-default-memory-working"
prefix = "plugins.ml_commons.memory."
size = 1003


def configure(node, throttle):
    settings = {"plugins.ml_commons.agentic_memory_enabled": True, prefix+"retention_enabled": True,
                prefix+"retention_job_interval_hours": 1, prefix+"retention_job_throttle_seconds": throttle,
                prefix+"orphan_ttl_days": 1}
    node.ok("PUT", "/_cluster/settings", {"persistent": settings})


def seed(node, suffix):
    policy = {"sessions": {"max_count": 2}}
    cid = node.ok("POST", base+"_create", {"name": "paged-"+suffix, "configuration": {"retention_policy": policy}})["memory_container_id"]
    sid = node.ok("POST", base+cid+"/memories/sessions", {})["session_id"]
    node.ok("POST", base+cid+"/memories", {"namespace": {"session_id": sid}, "structured_data": {"val": suffix}})
    node.ok("POST", "/_refresh")
    hit = node.ok("POST", base+cid+"/memories/working/_search", {"query": {"match_all": {}}})["hits"]["hits"][0]
    # Preserve a real document and its live parent, add an old sibling and a recent orphan.
    old = int(time.time()*1000) - 3*86400000
    lines = []
    for i in range(size+2):
        parent = sid if i == size else f"missing-{i}"
        item = dict(hit["_source"], session_id=parent, namespace={"session_id": parent})
        if i <= size:
            item.update(created_time=old, last_updated_time=old)
        lines.extend([json.dumps({"create": {"_id": f"{suffix}-{i:04d}"}}), json.dumps(item)])
    req = urllib.request.Request(node.url+working+"/_bulk?refresh=true", data=("\n".join(lines)+"\n").encode(),
                                 headers={"Content-Type": "application/x-ndjson"})
    with urllib.request.urlopen(req, timeout=90) as response:
        bulk = json.load(response)
        if bulk["errors"]:
            raise AssertionError(next(item for item in bulk["items"] if item["create"]["status"] != 201))
    preview(node, cid, 0)
    node.ok("POST", registry+"/_update/"+cid+"?refresh=true", {"doc": {"orphan_sweep_baseline_time": old}})
    preview(node, cid, size)
    return cid, {hit["_id"], f"{suffix}-{size:04d}", f"{suffix}-{size+1:04d}"}


def preview(node, cid, count):
    result = node.ok("POST", base+cid+"/_retention/_dry_run", {})
    if result["total_would_delete"] != count or result["would_delete"]["working_memory"]["by_reason"]["orphan"] != count:
        raise AssertionError((cid, count, result))


def survivors(node, fixture):
    cid, keep = fixture
    hits = node.ok("POST", working+"/_search", {"size": 4, "query": {"term": {"memory_container_id": cid}}})["hits"]["hits"]
    ids = {h["_id"] for h in hits}
    if len(ids) <= len(keep) and ids != keep:
        raise AssertionError((cid, ids, keep))
    return ids == keep


def wait_until(predicate, timeout=120, interval=1):
    deadline = time.monotonic()+timeout
    while not predicate():
        if time.monotonic() > deadline:
            raise AssertionError("retention deadline exceeded")
        time.sleep(interval)


def trigger(node, expected="triggered"):
    result = node.ok("POST", execute)
    if result["status"] != expected or result["triggered"] != (expected == "triggered"):
        raise AssertionError(result)


def check(variant, timer=False):
    count = 1 if variant == "stock" else 3
    cluster = "expiry-"+secrets.token_hex(5)
    nodes = {f"{cluster}-{i}": ml.Node(f"http://localhost:{19271+i}") for i in range(count)}
    settings = [] if count == 1 else ["cluster.name="+cluster, "cluster.initial_cluster_manager_nodes="+",".join(nodes),
                                     "discovery.seed_hosts="+",".join(f"127.0.0.1:{19371+i}" for i in range(count))]
    started = time.monotonic()
    try:
        for i, name in enumerate(nodes):
            ml.nodectl.run(name, variant, 19271+i, transport=19371+i, settings=settings, heap="1g", wait=False)
        first = next(iter(nodes.values()))
        ml.wait(first)
        health = first.ok("GET", f"/_cluster/health?wait_for_nodes={count}&timeout=90s")
        if health["timed_out"]:
            raise AssertionError(health)
        configure(first, 1 if count == 1 else 20)
        fixtures = [seed(first, "one")]
        if count > 1:
            fixtures.append(seed(first, "two"))
        print(variant, "preview checked", len(fixtures), flush=True)
        if count == 1:
            trigger(first)
            wait_until(lambda: survivors(first, fixtures[0]))
            print(variant, "paged sweep passed", flush=True)
            return
        state = first.ok("GET", "/_cluster/state/cluster_manager_node,nodes")
        manager = state["nodes"][state["cluster_manager_node"]]["name"]
        others = [n for name, n in nodes.items() if name != manager]
        if first.ok("GET", "/_cluster/health?wait_for_status=green&timeout=60s")["timed_out"]:
            raise AssertionError("replicas not ready")
        trigger(others[0])
        trigger(others[1], "already_running")
        wait_until(lambda: sum(survivors(others[0], f) for f in fixtures) == 1)
        ml.nodectl.rm(manager)
        health = others[0].ok("GET", "/_cluster/health?wait_for_nodes=2&wait_for_status=yellow&timeout=90s")
        if health["timed_out"] or sum(survivors(others[0], f) for f in fixtures) != 1:
            raise AssertionError(("scan did not stop between containers", health))
        configure(others[1], 1)
        trigger(others[1])
        wait_until(lambda: all(survivors(others[0], f) for f in fixtures))
        for node in others:
            for cid, _ in fixtures:
                preview(node, cid, 0)
        print(variant, "manager failover and retrigger passed", flush=True)
        if timer:
            # The manual pass has one final throttled lookup. Require the scheduled
            # fixture to survive until the minimum real interval has elapsed.
            time.sleep(5)
            scheduled = seed(others[1], "timer")
            print("waiting for hourly schedule", flush=True)
            wait_until(lambda: survivors(others[0], scheduled), 3800, interval=15)
            if time.monotonic() - started < 3600:
                raise AssertionError("unexpected early expiry before the hourly deadline")
            preview(others[1], scheduled[0], 0)
            print("hourly schedule passed", flush=True)
    finally:
        for name in nodes:
            ml.nodectl.rm(name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--timer", action="store_true")
    args = parser.parse_args()
    check("stock")
    check("plugin", args.timer)
