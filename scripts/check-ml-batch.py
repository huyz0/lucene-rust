#!/usr/bin/env python3
"""Offline batch tasks and multimodal inference across replacement and rollback."""
import argparse
import concurrent.futures
import http.server
import json
import os
import subprocess
import time
from pathlib import Path
import runpy
import secrets
import tempfile
import threading
import zipfile

ml = runpy.run_path(str(Path(__file__).with_name("bench-neural-plugin.py")))["cn"].ml
base = "/_plugins/_ml/"


class Provider(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        request = json.loads(self.rfile.read(int(self.headers["content-length"])))
        self.server.calls.append((self.path, request))
        if request.get("task") == "held":
            self.server.entered.set()
            self.server.release.wait(60)
        if request.get("task") == "blocked" and hasattr(self.server, "entered"):
            self.server.entered.set()
            self.server.release.wait(60)
            return
        response = {"embedding": [0.25, 0.75]} if self.path == "/embed" else {"TransformJobArn": "local/job"}
        if self.path == "/bedrock/model-invocation-job":
            response = {"jobArn": "arn:test:job/group/id"}
        data = json.dumps(response).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def register(n, url, name, actions, mapping=None, worker=None):
    connector = {"name": name, "version": "1.0", "description": name, "protocol": "http",
                 "parameters": {"model": "x"}, "credential": {"k": "test"}, "actions": []}
    if mapping is not None:
        connector["batch_job_status"] = mapping
    for action in actions:
        connector["actions"].append({"method": "POST", "headers": {"content-type": "application/json"},
                                     **action, "url": url + action["url"]})
    result = n.ok("POST", base + "models/_register?deploy=" + ("true" if worker is None else "false"),
                  {"name": name, "function_name": "remote", "connector": connector})
    task = n.task(result["task_id"])
    if task["state"] != "COMPLETED":
        raise AssertionError(task)
    model = base + "models/" + result["model_id"]
    if worker is not None:
        deploy = n.ok("POST", model + "/_deploy", {"node_ids": [worker]})
        state = n.task(deploy["task_id"])
        if state["state"] != "COMPLETED" or n.ok("GET", model).get("planning_worker_nodes") != [worker]:
            raise AssertionError(("custom plan", worker, state))
    return model


def reject(n, path, body, status, reason):
    code, response = n.call("GET" if body is None else "POST", path, body)
    if code != status or reason not in str(response):
        raise AssertionError((path, code, response))


def running(n, task):
    code, response = n.call("DELETE", task)
    if code != 500 or "Task cannot be deleted in running state" not in str(response):
        raise AssertionError((task, code, response))


def batch_model(n, url, stage, worker=None):
    return register(n, url, f"batch-{stage}", [
        {"action_type": a, "url": a, "request_body": '{"task":"${parameters.TransformJobName}"}'}
        for a in ("predict", "batch_predict", "batch_predict_status", "cancel_batch_predict")], worker=worker)


def mixed(nodes, variants):
    """Run the same batch through each coordinator with only its peer eligible."""
    ids = {n.url: next(iter(n.ok("GET", "/_nodes/_local")["nodes"])) for n in nodes}
    stock = nodes[variants.index("stock")]
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Provider) as server:
        server.calls = []
        threading.Thread(target=server.serve_forever, daemon=True).start()
        url = f"http://127.0.0.1:{server.server_port}/"
        try:
            for i, n in enumerate(nodes):
                worker = ids[nodes[1-i].url]
                local = n.ok("GET", "/_nodes/_local")["nodes"][ids[n.url]]["name"]
                settings = {**ml.SETTINGS["persistent"], "plugins.ml_commons.connector.private_ip_enabled": True,
                            "plugins.ml_commons.trusted_connector_endpoints_regex": [url.replace(".", "[.]") + ".*"],
                            "plugins.ml_commons.exclude_nodes._name": local,
                            "plugins.ml_commons.max_batch_inference_tasks": 10}
                stock.ok("PUT", "/_cluster/settings", {"persistent": settings})
                model = batch_model(stock, url, "mixed-" + str(i))
                deadline = time.monotonic() + 60
                while True:
                    state = stock.ok("GET", model)
                    if state.get("model_state") == "DEPLOYED":
                        break
                    if time.monotonic() >= deadline:
                        raise AssertionError(("mixed deployment", state.get("model_state")))
                    time.sleep(0.2)
                if state.get("planning_worker_nodes") != [worker]:
                    raise AssertionError(("unexpected batch plan", state.get("planning_worker_nodes"), worker))
                server.calls.clear()
                queue = {"bucket": "example-bucket", "region": "us-east-1"}
                body = {"parameters": {"TransformJobName": "job"}, "dlq": queue}
                for invalid in ({"bucket": "example-bucket"}, {"region": "us-east-1"}):
                    reject(n, model + "/_batch_predict", {**body, "dlq": invalid}, 403, "Failed to Validate Access for ModelId " + model.rsplit("/", 1)[-1])
                job = n.ok("POST", model + "/_batch_predict", body)
                if job.get("status") != "CREATED" or job.get("remote_job") != {"TransformJobArn": "local/job", "dlq": queue}:
                    raise AssertionError(("mixed batch response", job))
                if server.calls != [("/batch_predict", {"task": "job"})]:
                    raise AssertionError(("unexpected provider traffic", server.calls))
                for reader in nodes:
                    doc = reader.ok("GET", "/.plugins-ml-task/_doc/" + job["task_id"])["_source"]
                    if (doc["worker_node"] != [worker] or doc["task_type"] != "BATCH_PREDICTION"
                            or doc["remote_job"] != job["remote_job"] or doc["state"] != "RUNNING" or doc["is_async"]):
                        raise AssertionError(("mixed batch task", doc))
                print(variants[i], "coordinator submitted on", variants[1-i], "worker", worker, flush=True)
        finally:
            server.shutdown()


def disjoint_workers(nodes, url, server):
    """Two jobs already occupy slots. The last slot must be shared across deployment plans."""
    nodes[0].ok("PUT", "/_cluster/settings", {"persistent": {
        "plugins.ml_commons.max_batch_inference_tasks": 3, "plugins.ml_commons.allow_custom_deployment_plan": True}})
    ids = [next(iter(n.ok("GET", "/_nodes/_local")["nodes"])) for n in nodes]
    paths = [batch_model(n, url, "pinned-" + str(i), ids[i]) + "/_batch_predict" for i, n in enumerate(nodes)]
    server.calls.clear()
    server.entered = threading.Event()
    server.release = threading.Event()
    with concurrent.futures.ThreadPoolExecutor(max_workers=1) as pool:
        first = pool.submit(nodes[1].call, "POST", paths[0], {"parameters": {"TransformJobName": "held"}})
        try:
            if not server.entered.wait(20):
                raise AssertionError(("provider never received held job", first.result() if first.done() else "pending"))
            reject(nodes[0], paths[1], {"parameters": {"TransformJobName": "other"}}, 429, "Exceeded maximum limit")
        finally:
            server.release.set()
        status, reply = first.result(timeout=30)
    if status != 200 or server.calls != [("/batch_predict", {"task": "held"})]:
        raise AssertionError((status, reply, server.calls))
    # GET /tasks/{id} also polls the provider. Inspect the persisted placement without a refresh.
    task = nodes[0].ok("GET", "/.plugins-ml-task/_doc/" + reply["task_id"])["_source"]
    if task["worker_node"] != [ids[0]]:
        raise AssertionError(("wrong plan", task))
    reject(nodes[1], paths[1], {"parameters": {"TransformJobName": "after"}}, 429, "Exceeded maximum limit")
    print("Disjoint worker plans shared one remaining slot before and after persistence", flush=True)


def distributed(nodes):
    """Six concurrent submissions through two coordinators must consume exactly two slots."""
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Provider) as server:
        server.calls = []
        threading.Thread(target=server.serve_forever, daemon=True).start()
        url = f"http://127.0.0.1:{server.server_port}/"
        try:
            settings = {**ml.SETTINGS["persistent"], "plugins.ml_commons.connector.private_ip_enabled": True,
                        "plugins.ml_commons.trusted_connector_endpoints_regex": [url.replace(".", "[.]") + ".*"],
                        "plugins.ml_commons.exclude_nodes._name": None,
                        "plugins.ml_commons.max_batch_inference_tasks": 2}
            nodes[0].ok("PUT", "/_cluster/settings", {"persistent": settings})
            model = batch_model(nodes[0], url, "distributed")
            # Registration completes before its deploy=true follow-up. Start
            # the lifecycle assertions only once both workers have loaded it.
            deadline = time.monotonic() + 60
            while True:
                state = nodes[0].ok("GET", model)
                if state.get("model_state") == "DEPLOYED" and state.get("current_worker_node_count") == len(nodes):
                    break
                if time.monotonic() >= deadline:
                    raise AssertionError(("batch deployment", state.get("model_state"), state.get("current_worker_node_count")))
                time.sleep(0.2)
            barrier = threading.Barrier(6)

            def submit(i):
                barrier.wait(timeout=30)
                return nodes[i % 2].call("POST", model + "/_batch_predict", {"parameters": {"TransformJobName": str(i)}})

            with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool:
                answers = list(pool.map(submit, range(6)))
            if sorted(code for code, _ in answers) != [200, 200, 429, 429, 429, 429]:
                raise AssertionError(answers)
            accepted = sorted(str(i) for i, (code, _) in enumerate(answers) if code == 200)
            if sorted(body["task"] for path, body in server.calls if path == "/batch_predict") != accepted:
                raise AssertionError((accepted, server.calls))
            for node in nodes:
                reject(node, model + "/_batch_predict", {"parameters": {"TransformJobName": "extra"}}, 429, "Exceeded maximum limit")
            if len(server.calls) != 2:
                raise AssertionError(server.calls)
            connector = nodes[0].ok("GET", model)["connector"]
            connector["credential"] = {"k": "replacement"}
            for node in nodes:
                code, _ = node.call("PUT", model, {"connector": connector})
                if code != 409:
                    raise AssertionError(("replaced deployed connector", code))
            nodes[0].ok("POST", model + "/_undeploy", {})
            state = nodes[1].ok("GET", model)
            if state.get("model_state") != "UNDEPLOYED" or state.get("current_worker_node_count") != 0:
                raise AssertionError(("batch undeployment", state.get("model_state"), state.get("current_worker_node_count")))
            nodes[1].ok("PUT", model, {"connector": connector})
            print("Two coordinators admitted exactly two remote jobs and verified undeployment", flush=True)
            disjoint_workers(nodes, url, server)
        finally:
            server.shutdown()


def failover(variant):
    """Lose the only eligible worker between provider receipt and reply."""
    prefix = "batch-" + secrets.token_hex(5)
    names = [prefix + suffix for suffix in ("-coord", "-worker", "-spare")]
    nodes = [ml.Node(f"http://localhost:{19266+i}") for i in range(3)]
    coordinator, _, spare = nodes
    exclude = "plugins.ml_commons.exclude_nodes._name"
    settings = ["cluster.name=" + prefix, "discovery.seed_hosts=127.0.0.1:19366,127.0.0.1:19367,127.0.0.1:19368",
                "cluster.initial_cluster_manager_nodes=" + ",".join(names)]
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Provider) as server:
        server.calls = []
        server.entered, server.release = threading.Event(), threading.Event()
        threading.Thread(target=server.serve_forever, daemon=True).start()
        url = f"http://127.0.0.1:{server.server_port}/"
        try:
            for i, name in enumerate(names):
                ml.nodectl.run(name, variant, 19266+i, transport=19366+i, heap="1g", settings=settings, wait=False)
            for n in nodes:
                ml.wait(n)
            health = coordinator.ok("GET", "/_cluster/health?wait_for_nodes=3&timeout=60s")
            if health["number_of_nodes"] != 3:
                raise AssertionError(health)
            ids = {node["name"]: key for key, node in coordinator.ok("GET", "/_nodes")["nodes"].items()}
            params = {**ml.SETTINGS["persistent"], "plugins.ml_commons.connector.private_ip_enabled": True,
                      "plugins.ml_commons.trusted_connector_endpoints_regex": [url.replace(".", "[.]") + ".*"],
                      exclude: names[0] + "," + names[2], "plugins.ml_commons.max_batch_inference_tasks": 2}
            coordinator.ok("PUT", "/_cluster/settings", {"persistent": params})
            model = batch_model(coordinator, url, "interruption")
            path = model + "/_batch_predict"

            def deployed(worker):
                deadline = time.monotonic() + 60
                while time.monotonic() < deadline:
                    state = coordinator.ok("GET", model)
                    if state.get("model_state") == "DEPLOYED" and state.get("planning_worker_nodes") == [ids[worker]]:
                        return
                    time.sleep(0.25)
                raise AssertionError((variant, worker, state.get("planning_worker_nodes"), state.get("model_state")))

            deployed(names[1])
            body = lambda name: {"parameters": {"TransformJobName": name}}
            first = coordinator.ok("POST", path, body("first"))
            task = "/.plugins-ml-task/_doc/" + first["task_id"]
            if coordinator.ok("GET", task)["_source"]["worker_node"] != [ids[names[1]]]:
                raise AssertionError("wrong worker before interruption")
            health = coordinator.ok("GET", "/_cluster/health?wait_for_status=green&timeout=60s")
            if health["status"] != "green":
                raise AssertionError(health)
            with concurrent.futures.ThreadPoolExecutor(max_workers=1) as pool:
                pending = pool.submit(coordinator.call, "POST", path, body("blocked"))
                try:
                    if not server.entered.wait(30):
                        raise AssertionError(("provider did not receive request", server.calls))
                    ml.nodectl.kill(names[1])
                finally:
                    server.release.set()
                code, _ = pending.result(timeout=60)
                if code < 400:
                    raise AssertionError(("unexpected acknowledgement", code))
            health = spare.ok("GET", "/_cluster/health?wait_for_nodes=2&wait_for_status=yellow&timeout=60s")
            if health["number_of_nodes"] != 2:
                raise AssertionError(health)
            if spare.ok("GET", task)["_source"]["remote_job"]["TransformJobArn"] != "local/job":
                raise AssertionError("lost acknowledged job")
            coordinator.ok("PUT", "/_cluster/settings", {"persistent": {exclude: names[0]}})
            deployment = coordinator.ok("POST", model + "/_deploy", {})
            if coordinator.task(deployment["task_id"])["state"] != "COMPLETED":
                raise AssertionError(deployment)
            deployed(names[2])
            last = coordinator.ok("POST", path, body("resumed"))
            record = spare.ok("GET", "/.plugins-ml-task/_doc/" + last["task_id"])["_source"]
            if record["worker_node"] != [ids[names[2]]] or last["task_id"] == first["task_id"]:
                raise AssertionError(("wrong replacement worker or task", record))
            reject(coordinator, path, body("extra"), 429, "Exceeded maximum limit")
            if server.calls != [("/batch_predict", {"task": name}) for name in ("first", "blocked", "resumed")]:
                raise AssertionError(("unexpected provider retries", server.calls))
            print(variant, "retained the acknowledged job, rejected the interrupted request and resumed on the spare", flush=True)
        finally:
            server.release.set()
            server.shutdown()
            for name in names:
                ml.nodectl.rm(name)


def check(n, server, url, stage, jobs):
    settings = {**ml.SETTINGS["persistent"], "plugins.ml_commons.connector.private_ip_enabled": True,
                "plugins.ml_commons.trusted_connector_endpoints_regex": [url.replace(".", "[.]") + ".*"],
                "plugins.ml_commons.max_batch_inference_tasks": 100}
    n.ok("PUT", "/_cluster/settings", {"persistent": settings})
    server.calls.clear()
    for task in jobs:
        reject(n, task, None, 400, "private ip address")
        reject(n, task + "/_cancel", {}, 400, "private ip address")
    if server.calls:
        raise AssertionError(server.calls)
    if stage == 2:
        for task in jobs:
            running(n, task)
        return
    model = batch_model(n, url, stage)
    reject(n, model + "/_predict/stream", {"parameters": {}}, 500, "Streaming is currently disabled")
    body = {"parameters": {"TransformJobName": "job"}}
    job = n.ok("POST", model + "/_batch_predict", body)
    if job["status"] != "CREATED" or job["remote_job"] != {"dlq": None, "TransformJobArn": "local/job"}:
        raise AssertionError(job)
    jobs.append(base + "tasks/" + job["task_id"])
    running(n, jobs[-1])
    n.ok("PUT", "/_cluster/settings", {"persistent": {"plugins.ml_commons.max_batch_inference_tasks": len(jobs)}})
    reject(n, model + "/_batch_predict", body, 429, "Exceeded maximum limit")
    if server.calls != [("/batch_predict", {"task": "job"})]:
        raise AssertionError(server.calls)
    if stage == 1:
        n.ok("PUT", "/_cluster/settings", {"persistent": {"plugins.ml_commons.max_batch_inference_tasks": len(jobs) + 2}})
        with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool:
            answers = list(pool.map(lambda _: n.call("POST", model + "/_batch_predict", body), range(6)))
        if sorted(code for code, _ in answers) != [200, 200, 429, 429, 429, 429] or len(server.calls) != 3:
            raise AssertionError((answers, server.calls))
        for code, answer in answers:
            if code == 200:
                running(n, base + "tasks/" + answer["task_id"])
    server.calls.clear()
    embed = register(n, url, f"embed-{stage}", [
        {"action_type": "predict", "url": "embed",
         "pre_process_function": "connector.pre_process.bedrock.multimodal_embedding",
         "post_process_function": "connector.post_process.bedrock.embedding",
         "request_body": '{"text":"${parameters.inputText}","image":"${parameters.inputImage}"}'}])
    processor = {"model_id": embed.split("/")[-1], "embedding": "vector", "field_map": {"text": "title", "image": "photo"}}
    doc = {"title": "forest", "photo": "YWJj"}
    result = n.ok("POST", "/_ingest/pipeline/_simulate",
                  {"pipeline": {"processors": [{"text_image_embedding": processor}]}, "docs": [{"_source": doc}]})
    if result["docs"][0].get("doc", {}).get("_source") != {**doc, "vector": [0.25, 0.75]}:
        raise AssertionError(result)
    if server.calls != [("/embed", {"text": "forest", "image": "YWJj"})]:
        raise AssertionError(server.calls)


def provider_contract():
    """Compile the oracle against the stock distribution, with no provider network calls."""
    root = Path(__file__).resolve().parents[1]
    stock = Path(ml.nodectl.pristine())
    jdk = stock/"jdk/bin"
    plugins = stock/"plugins/opensearch-ml"
    cp = os.pathsep.join((str(stock/"lib/*"), str(plugins/"*")))
    source = root/"opensearch-plugin/src/main/java/org/lucenerust/opensearch/ml/MlBatchProvider.java"
    check = root/"opensearch-plugin/tools/MlBatchProviderCheck.java"
    with tempfile.TemporaryDirectory() as classes:
        subprocess.run([jdk/"javac", "-proc:none", "-cp", cp, "-d", classes, source, check], check=True)
        subprocess.run([jdk/"java", "-cp", os.pathsep.join((classes, cp)),
                        "org.lucenerust.opensearch.ml.MlBatchProviderCheck"], check=True)


def reply_contract():
    """Exercise both task response handlers on the same offline provider fixtures."""
    root = Path(__file__).resolve().parents[1]
    stock = Path(ml.nodectl.pristine())
    jdk = stock/"jdk/bin"
    tools = root/"opensearch-plugin/tools"
    libs = root/"target/batch-oracle"
    subprocess.run(["bash", "gradlew", "--no-daemon", "-q", "fetch", "-Pgroups=batchoracle", f"-PoutDir={libs}"],
                   cwd=root/"deps", check=True)
    with tempfile.TemporaryDirectory() as work, zipfile.ZipFile(ml.nodectl.latest_zip()) as archive:
        jar, = [name for name in archive.namelist() if name.startswith("lucene-rust-opensearch-") and name.endswith(".jar")]
        plugin = Path(work)/"accelerated.jar"
        plugin.write_bytes(archive.read(jar))
        cp = os.pathsep.join(map(str, (work, stock/"lib/*", stock/"plugins/opensearch-ml/*",
                                       stock/"plugins/opensearch-job-scheduler/*", plugin, libs/"*")))
        subprocess.run([jdk/"javac", "-proc:none", "-cp", cp, "-d", work, tools/"StockBatchReply.java",
                        tools/"MlBatchReplyCheck.java", tools/"MlProcessorCheck.java"], check=True)
        subprocess.run([jdk/"java", "-cp", cp, "org.lucenerust.opensearch.ml.MlProcessorCheck"], check=True)
        agent, = libs.glob("mockito-core-*.jar")
        subprocess.run([jdk/"java", f"-javaagent:{agent}", "-cp", cp,
                        "org.lucenerust.opensearch.ml.MlBatchReplyCheck"], check=True)


def provider_jobs(n, url, stage):
    settings = {"plugins.ml_commons.max_batch_inference_tasks": 100}
    n.ok("PUT", "/_cluster/settings", {"persistent": settings})
    mapping = {"field_name": "state", "mapping": {"DONE": "COMPLETED", "STOPPED": "CANCELLED"}}
    path = register(n, url, f"bedrock-{stage}", [
        {"action_type": "predict", "url": "predict", "request_body": "{}"},
        {"action_type": "batch_predict", "url": "bedrock/model-invocation-job", "request_body": "{}",
         "post_process_function": "connector.post_process.bedrock.batch_job_arn"}], mapping)
    connector = n.ok("GET", path)["connector"]
    if connector.get("batch_job_status") != mapping:
        raise AssertionError(connector.get("batch_job_status"))
    result = n.ok("POST", path + "/_batch_predict", {"parameters": {"name": "job"}})
    expected = {"jobArn": "arn:test:job/group/id", "processedJobArn": "arn:test:job%2Fgroup%2Fid", "dlq": None}
    if result["remote_job"] != expected:
        raise AssertionError(result)
    task = base+"tasks/"+result["task_id"]
    doc = "/.plugins-ml-task/_doc/"+result["task_id"]
    # The real providers are private loopback mocks. Explicit reads must consult
    # the provider even for terminal jobs. Never relax the public address check.
    n.ok("POST", "/.plugins-ml-task/_update/"+result["task_id"]+"?refresh=true", {"doc": {"state": "COMPLETED"}})
    reject(n, task, None, 400, "private ip address")
    reject(n, task+"/_cancel", {}, 400, "private ip address")
    stored = n.ok("GET", doc)["_source"]
    if stored["state"] != "COMPLETED" or stored["remote_job"] != expected:
        raise AssertionError(stored)
    print("Bedrock job metadata and terminal refresh checked", stage, flush=True)


def retry_states(n, docs):
    states = {}
    for doc in docs:
        hit = n.ok("GET", doc)
        task = hit["_source"]
        states[doc] = (task["state"], task["remote_job"].get("num_of_retries"), hit["_seq_no"])
    return states


def retry_checkpoint(n):
    # The stock task index has one primary on this single-node fixture.
    stats = n.ok("GET", "/.plugins-ml-task/_stats/docs?level=shards&filter_path=indices.*.shards.*.seq_no")
    shards = stats["indices"][".plugins-ml-task"]["shards"]
    if len(shards) != 1 or len(shards["0"]) != 1:
        raise AssertionError(shards)
    return shards["0"][0]["seq_no"]["local_checkpoint"]


def retry_check(n, task, url):
    """Exercise scheduled HTTP, provider derivation and model lookup failures."""
    model = register(n, url, "custom-no-status", [
        {"action_type": a, "url": "custom", "request_body": "{}"} for a in ("predict", "batch_predict")])
    submitted = n.ok("POST", model + "/_batch_predict", {"parameters": {"name": "job"}})
    docs = []
    for key, missing in ((task.rsplit("/", 1)[-1], False), (submitted["task_id"], False),
                         (submitted["task_id"], True)):
        seed = n.ok("GET", "/.plugins-ml-task/_doc/"+key)["_source"]
        seed["remote_job"]["num_of_retries"] = 10
        if missing:
            seed["model_id"] = "missing-" + secrets.token_hex(8)
        status, created = n.call("POST", "/.plugins-ml-task/_doc?refresh=true", seed)
        if status != 201:
            raise AssertionError(created)
        docs.append("/.plugins-ml-task/_doc/"+created["_id"])
    deadline = time.monotonic() + 95
    checkpoint = None
    while time.monotonic() < deadline:
        states = retry_states(n, docs)
        if all(state == "UNREACHABLE" for state, _, _ in states.values()):
            if any(count != 11 for _, count, _ in states.values()):
                raise AssertionError(states)
            # A realtime GET can see a write before translog sync. Wait for
            # persistence before nodectl.rm sends SIGKILL, without forcing a flush.
            checkpoint = retry_checkpoint(n)
            if checkpoint >= max(seq for _, _, seq in states.values()):
                print("Background retries persisted", states, "checkpoint", checkpoint, flush=True)
                return states
        time.sleep(1)
    raise AssertionError(("retry timeout", states, checkpoint))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--failover", action="store_true", help="run only the three-node worker loss comparison")
    if parser.parse_args().failover:
        for variant in ("stock", "plugin"):
            failover(variant)
        return
    provider_contract()
    reply_contract()
    name = "batch-" + secrets.token_hex(6)
    port = 19256
    n = ml.Node(f"http://localhost:{port}")
    jobs = []
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Provider) as server:
        server.calls = []
        threading.Thread(target=server.serve_forever, daemon=True).start()
        url = f"http://127.0.0.1:{server.server_port}/"
        try:
            with tempfile.TemporaryDirectory(dir=ml.nodectl.NODE_HOME) as data:
                for stage, variant in enumerate(("stock", "plugin", "stock")):
                    try:
                        ml.nodectl.run(name, variant, port, transport=port + 100, data=data, heap="1g", wait=False)
                        ml.wait(n)
                        check(n, server, url, stage, jobs)
                        if stage < 2:
                            provider_jobs(n, url, stage)
                        if stage == 1:
                            retry_before = retry_check(n, jobs[-1], url)
                        if stage == 2:
                            after = retry_states(n, retry_before)
                            if after != retry_before:
                                raise AssertionError(("stock rollback lost the retry state", retry_before, after))
                        print(variant, "passed stage", stage, flush=True)
                    finally:
                        ml.nodectl.rm(name, keep_data=True)
        finally:
            server.shutdown()


if __name__ == "__main__":
    main()
