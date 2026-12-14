#!/usr/bin/env python3
"""Offline batch tasks and multimodal inference across replacement and rollback."""
import concurrent.futures
import http.server
import json
from pathlib import Path
import runpy
import secrets
import tempfile
import threading

ml = runpy.run_path(str(Path(__file__).with_name("bench-neural-plugin.py")))["cn"].ml
base = "/_plugins/_ml/"


class Provider(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        request = json.loads(self.rfile.read(int(self.headers["content-length"])))
        self.server.calls.append((self.path, request))
        response = {"embedding": [0.25, 0.75]} if self.path == "/embed" else {"TransformJobArn": "local/job"}
        data = json.dumps(response).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def register(n, url, name, actions):
    connector = {"name": name, "version": "1.0", "description": name, "protocol": "http",
                 "parameters": {"model": "x"}, "credential": {"k": "test"}, "actions": []}
    for action in actions:
        connector["actions"].append({"method": "POST", "headers": {"content-type": "application/json"},
                                     **action, "url": url + action["url"]})
    result = n.ok("POST", base + "models/_register?deploy=true",
                  {"name": name, "function_name": "remote", "connector": connector})
    task = n.task(result["task_id"])
    if task["state"] != "COMPLETED":
        raise AssertionError(task)
    return base + "models/" + result["model_id"]


def reject(n, path, body, status, reason):
    code, response = n.call("GET" if body is None else "POST", path, body)
    if code != status or reason not in str(response):
        raise AssertionError((path, code, response))


def running(n, task):
    code, response = n.call("DELETE", task)
    if code != 500 or "Task cannot be deleted in running state" not in str(response):
        raise AssertionError((task, code, response))


def batch_model(n, url, stage):
    return register(n, url, f"batch-{stage}", [
        {"action_type": a, "url": a, "request_body": '{"task":"${parameters.TransformJobName}"}'}
        for a in ("predict", "batch_predict", "batch_predict_status", "cancel_batch_predict")])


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
            nodes[1].ok("PUT", model, {"connector": connector})
            print("Two coordinators admitted exactly two remote jobs and verified undeployment", flush=True)
        finally:
            server.shutdown()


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


def main():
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
                        print(variant, "passed stage", stage, flush=True)
                    finally:
                        ml.nodectl.rm(name, keep_data=True)
        finally:
            server.shutdown()


if __name__ == "__main__":
    main()
