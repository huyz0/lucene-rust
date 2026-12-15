#!/usr/bin/env python3
"""Interrupt a pinned deployment on a disposable ML worker and recover on another node."""
import concurrent.futures
import os
from pathlib import Path
import runpy
import secrets
import signal
import time

ml = runpy.run_path(str(Path(__file__).with_name("bench-neural-plugin.py")))["cn"].ml
base = "/_plugins/_ml/"


def prove(variant, archive):
    prefix = "deploy-" + secrets.token_hex(5)
    names = [prefix + suffix for suffix in ("-manager", "-worker", "-spare")]
    nodes = [ml.Node(f"http://localhost:{19266+i}") for i in range(3)]
    coord, _, spare = nodes
    settings = ["cluster.name=" + prefix, "discovery.seed_hosts=127.0.0.1:19366,127.0.0.1:19367,127.0.0.1:19368",
                "cluster.initial_cluster_manager_nodes=" + ",".join((names[0], names[2]))]
    try:
        for i, name in enumerate(names):
            # Keep both copies of ML metadata on the surviving data nodes.
            roles = ["node.roles=ml"] if i == 1 else []
            ml.nodectl.run(name, variant, 19266+i, transport=19366+i, heap="1g", settings=settings + roles, wait=False)
        for node in nodes:
            ml.wait(node)
        health = coord.ok("GET", "/_cluster/health?wait_for_nodes=3&timeout=60s")
        if health["timed_out"]:
            raise AssertionError(health)
        ids = {n["name"]: key for key, n in coord.ok("GET", "/_nodes")["nodes"].items()}
        coord.ok("PUT", "/_cluster/settings", {"persistent": {**ml.SETTINGS["persistent"],
            "plugins.ml_commons.allow_custom_deployment_plan": True,
            "plugins.ml_commons.model_auto_redeploy.enable": False,
            "plugins.ml_commons.ml_task_timeout_in_seconds": 8,
            "plugins.ml_commons.sync_up_job_interval_in_seconds": 2}})
        task = ml.register(coord, "tiny-bert", archive, "bert", "mean", True)
        mid = coord.task(task["task_id"])["model_id"]
        path = base + "models/" + mid
        health = coord.ok("GET", "/_cluster/health?wait_for_status=green&timeout=60s")
        if health["timed_out"]:
            raise AssertionError(health)
        with concurrent.futures.ThreadPoolExecutor(max_workers=1) as pool:
            worker = ml.nodectl.pid(names[1])
            os.kill(worker, signal.SIGSTOP)
            try:
                future = pool.submit(coord.call, "POST", path + "/_deploy", {"node_ids": [ids[names[1]]]})
                for _ in range(100):
                    state = spare.ok("GET", path)
                    if state["model_state"] == "DEPLOYING":
                        break
                    if future.done() and future.result()[0] != 200:
                        raise AssertionError(future.result())
                    time.sleep(.05)
                else:
                    raise AssertionError(("deployment did not start", state["model_state"]))
            finally:
                ml.nodectl.kill(names[1])
            code, ack = future.result(timeout=60)
        if code != 200:
            raise AssertionError((variant, code, ack))
        health = coord.ok("GET", "/_cluster/health?wait_for_nodes=2&timeout=60s")
        if health["timed_out"]:
            raise AssertionError(health)
        for _ in range(40):
            early = spare.ok("GET", base + "tasks/" + ack["task_id"])
            if early["state"] != "CREATED":
                break
            time.sleep(.1)
        if early["state"] != "RUNNING":
            raise AssertionError(("missing worker acknowledgement", variant, early))
        for _ in range(90):
            current = coord.ok("GET", path)
            failed = spare.ok("GET", base + "tasks/" + ack["task_id"])
            if current["model_state"] == "DEPLOY_FAILED" and failed["state"] == "FAILED":
                break
            time.sleep(.5)
        print(variant, "interrupted", current["model_state"], failed["state"], failed.get("error"), flush=True)
        if current["model_state"] != "DEPLOY_FAILED" or (failed["state"], failed.get("error")) != ("FAILED", "timeout after 8 seconds"):
            raise AssertionError(("deployment did not expire", current["model_state"], failed))
        coord.ok("PUT", "/_cluster/settings", {"persistent": {"plugins.ml_commons.ml_task_timeout_in_seconds": None}})
        retry = spare.ok("POST", path + "/_deploy", {"node_ids": [ids[names[2]]]})
        done = spare.task(retry["task_id"])
        if done["state"] != "COMPLETED" or done["worker_node"] != [ids[names[2]]]:
            raise AssertionError(done)
        for caller in (coord, spare):
            answer = caller.ok("POST", base + "_predict/text_embedding/" + mid, {"text_docs": ["hello"]})
            if len(answer["inference_results"][0]["output"][0]["data"]) != 32:
                raise AssertionError(answer)
        if coord.ok("GET", base + "tasks/" + ack["task_id"])["state"] != "FAILED":
            raise AssertionError("retry changed the interrupted task")
        print(variant, "resumed the original model on the spare", flush=True)
    finally:
        for name in names:
            ml.nodectl.rm(name)


if __name__ == "__main__":
    archive = ml.golden.model_zip("tiny-bert")
    ml.serve({"tiny-bert": archive})
    for variant in ("stock", "plugin"):
        prove(variant, archive)
