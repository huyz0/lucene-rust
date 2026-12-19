#!/usr/bin/env python3
"""Interrupt a pinned deployment on a disposable ML worker and recover on another node."""
import concurrent.futures
import json
import os
from pathlib import Path
import runpy
import secrets
import signal
import subprocess
import sys
import threading
import time

ml = runpy.run_path(str(Path(__file__).with_name("bench-neural-plugin.py")))["cn"].ml
base = "/_plugins/_ml/"


class Archives:
    """Hold the first registration open at the HTTP download on the assigned worker."""
    def __init__(self, content):
        self.content = content
        self.started = threading.Event()
        self.release = threading.Event()
        self.downloads = []

    def __getitem__(self, name):
        self.downloads.append(name)
        if name == "held":
            self.started.set()
            if not self.release.wait(60):
                raise TimeoutError("registration never released")
        return self.content


def contention(nodes, worker, files):
    def submit(node, name):
        return ml.register(node, name, files.content, "bert", "mean", True)["task_id"]

    files.started.clear()
    files.release.clear()
    files.downloads.clear()
    try:
        first = submit(nodes[0], "held")
        if not files.started.wait(30):
            raise AssertionError(("no registration download", nodes[2].ok("GET", base + "tasks/" + first)))
        for caller in nodes[1:]:
            task = nodes[0].task(submit(caller, "busy"))
            if (task["worker_node"] != [worker] or task["state"] != "FAILED"
                    or "exceed max running task limit" not in task.get("error", "")):
                raise AssertionError(("concurrent registration", task))
        if files.downloads != ["held"]:
            raise AssertionError(("unexpected download", files.downloads))
    finally:
        files.release.set()
    previous = nodes[3].task(first)
    retry = nodes[1].task(submit(nodes[2], "busy"))
    for task in (previous, retry):
        if task["worker_node"] != [worker] or task["state"] != "COMPLETED":
            raise AssertionError(("registration recovery", task))
        nodes[0].ok("GET", base + "models/" + task["model_id"])
    if previous["model_id"] == retry["model_id"] or files.downloads != ["held", "busy"]:
        raise AssertionError(("registration replay", previous, retry, files.downloads))
    print("Verified registration contention and recovery", worker, flush=True)


def prepare_stock():
    # All stock JVMs share one config directory. On a clean runner their
    # first starts can race creating the same opensearch.keystore.tmp.
    # The plugin variant already creates its keystore during installation.
    home = Path(ml.nodectl.dist("stock"))
    keystore = home / "config" / "opensearch.keystore"
    if not keystore.exists():
        env = dict(os.environ, OPENSEARCH_JAVA_HOME=str(home / "jdk"),
                   OPENSEARCH_PATH_CONF=str(home / "config"))
        subprocess.run([home / "bin" / "opensearch-keystore", "create"], env=env, check=True)
        ml.nodectl._chown(keystore)


def wait_for_worker_cleanup(node, worker_id, model_id, task_id):
    # A duplicate rejection updates the model document before the original
    # worker has finished loading. Even after its task disappears the profile
    # can briefly show a DEPLOYED predictor that orphan cleanup will evict.
    deadline = time.monotonic() + 60
    while True:
        profile = node.ok("GET", base + "profile")
        worker = profile.get("nodes", {}).get(worker_id, {})
        if task_id not in worker.get("tasks", {}) and model_id not in worker.get("models", {}):
            # Stock omits idle workers from the profile. Do not confuse a
            # departed worker with an idle one.
            local = node.ok("GET", "/_nodes/_local")["nodes"]
            if set(local) != {worker_id}:
                raise AssertionError(("missing deployment worker", worker_id, list(local)))
            return
        if time.monotonic() >= deadline:
            raise AssertionError(("orphan still on worker", worker_id, worker))
        time.sleep(.2)


def wait_for_deployment(nodes, worker_id, model_id, mixed):
    # The task acknowledgement can precede publication of the routing table.
    # Stock coordinators cannot query plugin workers through stock's profile
    # action, so check the actual worker there and the model on all survivors.
    deadline = time.monotonic() + 45
    for index, node in enumerate(nodes):
        while True:
            model = node.ok("GET", base + "models/" + model_id)
            ready = (model["model_state"] == "DEPLOYED"
                     and model.get("planning_worker_nodes") == [worker_id]
                     and model.get("current_worker_node_count") == 1)
            holders = None
            if ready and (not mixed or index == 1):
                profile = node.ok("GET", base + "profile/models?view=model")
                entry = profile.get("models", {}).get(model_id, {})
                holders = entry.get("worker_nodes")
                worker = entry.get("nodes", {}).get(worker_id, {})
                ready = holders == [worker_id] and worker.get("model_state") == "DEPLOYED"
            if ready:
                break
            if time.monotonic() >= deadline:
                raise AssertionError(("deployment not visible", node.url, model["model_state"], holders))
            time.sleep(.2)


def prove(variant, files, lose_coordinator=False, overlap=False):
    archive = files.content
    prefix = "deploy-" + secrets.token_hex(5)
    names = [prefix + suffix for suffix in ("-manager", "-worker", "-spare")]
    nodes = [ml.Node(f"http://localhost:{19266+i}") for i in range(3)]
    coord, _, spare = nodes
    if lose_coordinator:
        names.append(prefix + "-coordinator")
        nodes.append(ml.Node("http://localhost:19269"))
    settings = ["cluster.name=" + prefix, "discovery.seed_hosts=127.0.0.1:19366,127.0.0.1:19367,127.0.0.1:19368",
                "cluster.initial_cluster_manager_nodes=" + ",".join((names[0], names[2]))]
    if variant != "plugin":
        prepare_stock()
    try:
        for i, name in enumerate(names):
            # Keep both copies of ML metadata on the surviving data nodes.
            roles = ["node.roles=ml"] if i == 1 else ["node.roles=[]"] if i == 3 else []
            kind = ("plugin" if i == 1 else "stock") if variant == "mixed" else variant
            if variant == "reverse":
                kind = "stock" if i == 1 else "plugin"
            ml.nodectl.run(name, kind, 19266+i, transport=19366+i, heap="1g", settings=settings + roles, wait=False)
        try:
            for node in nodes:
                ml.wait(node)
        except (Exception, SystemExit):
            for name in names:
                lines = ml.nodectl.logs(name).splitlines()
                print(f"{name} startup log:", *lines[-40:], sep="\n", file=sys.stderr)
            raise
        health = coord.ok("GET", f"/_cluster/health?wait_for_nodes={len(nodes)}&timeout=60s")
        if health["timed_out"]:
            raise AssertionError(health)
        ids = {n["name"]: key for key, n in coord.ok("GET", "/_nodes")["nodes"].items()}
        coord.ok("PUT", "/_cluster/settings", {"persistent": {**ml.SETTINGS["persistent"],
            "plugins.ml_commons.allow_custom_deployment_plan": True,
            "plugins.ml_commons.only_run_on_ml_node": lose_coordinator,
            "plugins.ml_commons.max_deploy_model_tasks_per_node": 2 if overlap else 1,
            "plugins.ml_commons.model_auto_redeploy.enable": False,
            # The worker-loss case asserts an eight-second timeout. An overlapping
            # deployment can instead win on a cold worker and must finish loading.
            "plugins.ml_commons.ml_task_timeout_in_seconds": 45 if overlap else 8,
            "plugins.ml_commons.sync_up_job_interval_in_seconds": 2}})
        if lose_coordinator:
            # A success on a local stock worker would bypass the wire contract.
            key = "plugins.ml_commons.max_register_model_tasks_per_node"
            coord.ok("PUT", "/_cluster/settings", {"persistent": {key: 0}})
            denied = spare.task(ml.register(coord, "tiny-bert", archive, "bert", "mean", True)["task_id"])
            if denied["worker_node"] != [ids[names[1]]] or denied["state"] != "FAILED" or "exceed max running task limit" not in denied.get("error", ""):
                raise AssertionError(("registration quota", denied))
            coord.ok("PUT", "/_cluster/settings", {"persistent": {key: 1}})
            contention(nodes, ids[names[1]], files)
        options = {"model_id": "local-encoder", "is_enabled": True,
                   "guardrails": {"type": "local_regex", "input_guardrail": {"regex": ["blocked"]}},
                   "rate_limiter": {"limit": "200", "unit": "MINUTES"},
                   "deploy_setting": {"is_auto_deploy_enabled": False, "model_ttl_minutes": 60}} if lose_coordinator else {}
        if lose_coordinator:
            if variant == "plugin":
                # Stock validates 256 bytes but cannot create that cache component on Linux.
                long_id = "m" * 256
                extra = ml.register(coord, "tiny-bert", archive, "bert", "mean", True, model_id=long_id)
                if spare.task(extra["task_id"]).get("model_id") != long_id:
                    raise AssertionError("maximum model ID was not preserved")
                long_path = base + "models/" + long_id
                extra = coord.ok("POST", long_path + "/_deploy", {"node_ids": [ids[names[1]]]})
                loaded = spare.task(extra["task_id"])
                if loaded["state"] != "COMPLETED":
                    raise AssertionError(loaded)
                spare.ok("POST", long_path + "/_undeploy")
                spare.ok("DELETE", long_path)
            for pooling in ("WEIGHTED_MEAN", "LAST_TOKEN"):
                extra = ml.register(coord, "tiny-bert", archive, "bert", pooling, True)
                other = spare.task(extra["task_id"])
                saved = coord.ok("GET", base + "models/" + other["model_id"])
                if saved["model_config"]["pooling_mode"] != pooling:
                    raise AssertionError(("pooling", pooling, saved["model_config"]))
        request = dict(options, rate_limiter={"limit": 200, "unit": "MINUTES"}) if options else {}
        task = ml.register(coord, "tiny-bert", archive, "bert", "mean", True, **request)
        registration = coord.task(task["task_id"])
        if "model_id" not in registration:
            raise AssertionError(registration)
        if lose_coordinator and registration["worker_node"] != [ids[names[1]]]:
            raise AssertionError(("wrong registration worker", registration))
        mid = registration["model_id"]
        path = base + "models/" + mid
        if options:
            model = spare.ok("GET", path)
            print("registered", variant, mid, {key: model.get(key) for key in options if key != "model_id"}, flush=True)
            if mid != options["model_id"] or any(model.get(k) != v for k, v in options.items() if k != "model_id"):
                raise AssertionError(("registration fields", variant, mid))
            duplicate = ml.register(coord, "tiny-bert", archive, "bert", "mean", True, **dict(options, is_enabled=False))
            conflict = spare.task(duplicate["task_id"])
            print("duplicate", variant, conflict["state"], conflict.get("error"), flush=True)
            if (conflict["state"], conflict.get("error")) != ("FAILED", f"model id '{mid}' already exists"):
                raise AssertionError(("duplicate model", variant, conflict))
            if spare.ok("GET", path).get("is_enabled") is not True:
                raise AssertionError(("overwrote registered model", variant, conflict))
        health = coord.ok("GET", "/_cluster/health?wait_for_status=green&timeout=60s")
        if health["timed_out"]:
            raise AssertionError(health)
        if variant == "reverse":
            # Stock owns the deployment task when it is the only eligible worker.
            ack = nodes[3].ok("POST", path + "/_deploy", {"node_ids": [ids[names[1]]]})
            done = spare.task(ack["task_id"])
            if done["state"] != "COMPLETED" or done["worker_node"] != [ids[names[1]]]:
                raise AssertionError(done)
            for caller in nodes:
                prediction = caller.ok("POST", base + "_predict/text_embedding/" + mid, {"text_docs": ["hello"]})
                if len(prediction["inference_results"][0]["output"][0]["data"]) != 32:
                    raise AssertionError(prediction)
            print(variant, "stock worker registered and deployed, predictions on four coordinators", flush=True)
            return
        with concurrent.futures.ThreadPoolExecutor(max_workers=1) as pool:
            worker = ml.nodectl.pid(names[1])
            os.kill(worker, signal.SIGSTOP)
            try:
                sender = nodes[3] if lose_coordinator else coord
                future = pool.submit(sender.call, "POST", path + "/_deploy", {"node_ids": [ids[names[1]]]})
                for _ in range(100):
                    state = spare.ok("GET", path)
                    if state["model_state"] == "DEPLOYING":
                        break
                    if future.done() and future.result()[0] != 200:
                        raise AssertionError(future.result())
                    time.sleep(.05)
                else:
                    raise AssertionError(("deployment did not start", state["model_state"]))
                if lose_coordinator:
                    code, ack = future.result(timeout=20)
                    if code != 200:
                        raise AssertionError((code, ack))
                    if overlap:
                        second = spare.ok("POST", path + "/_deploy", {"node_ids": [ids[names[1]]]})
                        if second["task_id"] == ack["task_id"]:
                            raise AssertionError(("duplicate deployment task id", ack, second))
                    ml.nodectl.kill(names[3])
                    # The paused worker holds up publication. Wait for the manager to start
                    # processing the departure before allowing the worker to receive queued work.
                    for _ in range(100):
                        tasks = coord.ok("GET", "/_cluster/pending_tasks")["tasks"]
                        if any(t["source"] == "node-left" and t["executing"] for t in tasks):
                            break
                        if ids[names[3]] not in coord.ok("GET", "/_cluster/state/nodes?local=true")["nodes"]:
                            break
                        time.sleep(.05)
                    else:
                        raise AssertionError(("coordinator removal not started", tasks))
            finally:
                if lose_coordinator:
                    os.kill(worker, signal.SIGCONT)
                else:
                    ml.nodectl.kill(names[1])
            code, ack = future.result(timeout=60)
        if lose_coordinator:
            health = coord.ok("GET", "/_cluster/health?wait_for_nodes=3&timeout=60s")
            if health["timed_out"]:
                raise AssertionError(health)
            task_path = base + "tasks/" + ack["task_id"]
            for _ in range(90):
                model = coord.ok("GET", path)
                if overlap:
                    other = spare.ok("GET", base + "tasks/" + second["task_id"])
                    if model["model_state"] == "DEPLOYED" and other["state"] == "COMPLETED":
                        break
                    if model["model_state"] == "DEPLOY_FAILED" and other.get("error"):
                        break
                elif model["model_state"] == "DEPLOY_FAILED":
                    break
                time.sleep(.5)
            task = spare.ok("GET", task_path)
            print(variant, "coordinator loss", model["model_state"], model.get("current_worker_node_count"),
                  task["state"], task.get("error"), flush=True)
            if overlap and model["model_state"] == "DEPLOYED":
                # Both tasks queued while the worker was paused. Its executor may admit the survivor first.
                done = spare.task(second["task_id"])
                if (task["state"] != "CREATED" or task.get("error") or done["state"] != "COMPLETED"
                        or done.get("error") or done["worker_node"] != [ids[names[1]]]
                        or model.get("current_worker_node_count") != 1):
                    raise AssertionError(("surviving deployment", task, done))
                wait_for_deployment(nodes[:3], ids[names[1]], mid, variant == "mixed")
                for caller in nodes[:3]:
                    prediction = caller.ok("POST", base + "_predict/text_embedding/" + mid, {"text_docs": ["hello"]})
                    if len(prediction["inference_results"][0]["output"][0]["data"]) != 32:
                        raise AssertionError(prediction)
                print("surviving deployment completed", variant, flush=True)
                return
            if (model["model_state"], model.get("current_worker_node_count"), task["state"], task.get("error")) != (
                    "DEPLOY_FAILED", 0, "CREATED", None):
                raise AssertionError((model["model_state"], task))
            if overlap:
                other = spare.ok("GET", base + "tasks/" + second["task_id"])
                # A stock coordinator can publish a late RUNNING acknowledgement after the failure.
                states = ("FAILED",) if variant == "plugin" else ("FAILED", "RUNNING")
                worker = ids[names[1]]
                if (other["state"] not in states or other["worker_node"] != [worker]
                        or json.loads(other.get("error", "{}")) != {worker: "Duplicate deploy model task"}):
                    raise AssertionError(("overlapping deployment", other))
                print("duplicate deploy", variant, other["state"], other["error"], flush=True)
            predict = base + "_predict/text_embedding/" + mid
            for caller in nodes[:3]:
                code, _ = caller.call("POST", predict, {"text_docs": ["hello"]})
                if code != 400:
                    raise AssertionError(("orphan prediction", code))
            if overlap:
                if variant == "stock":
                    wait_for_worker_cleanup(nodes[1], worker, mid, ack["task_id"])
                spare.ok("POST", path + "/_undeploy")
            retry = spare.ok("POST", path + "/_deploy", {"node_ids": [ids[names[1]]]})
            done = coord.task(retry["task_id"])
            if done["state"] != "COMPLETED" or done["worker_node"] != [ids[names[1]]]:
                raise AssertionError(done)
            if overlap:
                wait_for_deployment(nodes[:3], ids[names[1]], mid, variant == "mixed")
            for caller in nodes[:3]:
                answer = caller.ok("POST", predict, {"text_docs": ["hello"]})
                if len(answer["inference_results"][0]["output"][0]["data"]) != 32:
                    raise AssertionError(answer)
            if coord.ok("GET", task_path)["state"] != "CREATED":
                raise AssertionError("retry changed the original coordinator's task")
            print(variant, "same worker retry succeeded through all three survivors", flush=True)
            return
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
    files = Archives(ml.golden.model_zip("tiny-bert"))
    ml.serve(files)
    for variant in ("stock", "plugin"):
        prove(variant, files)
        prove(variant, files, True)
    prove("mixed", files, True)
    prove("reverse", files, True)
    for variant in ("stock", "plugin", "mixed"):
        prove(variant, files, True, overlap=True)
