"""Security-enabled rolling ML comparison using disposable, loopback-only nodes."""
from concurrent.futures import ThreadPoolExecutor
import hashlib
import http.server
import io
import json
import math
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import tempfile
import threading
import time
import urllib.error
import zipfile

import ml_windows
import ml_mapped
import nodectl
from mixed_cluster import H
from ml_access import check_trained, client, configure, create_users, training


def await_cluster(names, calls, count=3):
    last = None
    for _ in range(240):
        for name in names:
            if not nodectl.pid(name):
                logs = Path(nodectl.NODE_HOME) / "nodes" / name / "logs"
                details = [line[:500] for log in logs.glob("*.log") for line in log.read_text(errors="replace").splitlines()
                           if "ERROR" in line or "Exception" in line or "Caused by" in line]
                raise RuntimeError(nodectl._tail_errors(name) + "\n" + "\n".join(details[-10:]))
        try:
            states = [call("GET", "_cluster/health") for call in calls]
            if all(s["number_of_nodes"] == count and s["status"] == "green" and s["relocating_shards"] == 0
                   for s in states):
                return
            last = [(s["number_of_nodes"], s["status"]) for s in states]
        except (urllib.error.URLError, AssertionError, TimeoutError) as exc:
            last = exc
        time.sleep(1)
    raise RuntimeError(("cluster did not recover", last))


def model_zip():
    fixtures = Path(__file__).resolve().parents[2] / "fixtures" / "ml"
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as archive:
        for name in ("tiny-bert.onnx", "tokenizer.json"):
            archive.write(fixtures / name, name)
    return buf.getvalue()


def completed(call, task):
    for _ in range(120):
        result = call("GET", "_plugins/_ml/tasks/" + task["task_id"])
        if result["state"] == "COMPLETED":
            return result
        if result["state"] in ("FAILED", "COMPLETED_WITH_ERROR", "CANCELLED"):
            raise AssertionError((task["task_id"], result.get("error")))
        time.sleep(1)
    raise AssertionError(("task stalled", task["task_id"]))


def embedding(call, mid):
    path = "_plugins/_ml/_predict/text_embedding/" + mid
    body = {"text_docs": ["hello"], "return_number": True, "target_response": ["sentence_embedding"]}
    call("POST", path, body, "other", 403)
    vector = call("POST", path, body, "peer")["inference_results"][0]["output"][0]["data"]
    if len(vector) != 32 or not math.isclose(math.sqrt(sum(x*x for x in vector)), 1, abs_tol=1e-5):
        raise AssertionError(("invalid local embedding", vector))
    return vector


def register_local(call, group, archive, name, worker=None):
    spec = {"name": name, "version": "1.0.0", "model_format": "ONNX",
            "model_group_id": group, "model_content_size_in_bytes": len(archive),
            "model_content_hash_value": hashlib.sha256(archive).hexdigest(),
            "total_chunks": 2,
            "model_config": {"model_type": "bert", "embedding_dimension": 32, "pooling_mode": "MEAN",
                             "framework_type": "sentence_transformers", "normalize_result": True}}
    mid = call("POST", "_plugins/_ml/models/meta", spec)["model_id"]
    split = len(archive) // 2
    for number, chunk in enumerate((archive[:split], archive[split:])):
        call("POST", f"_plugins/_ml/models/{mid}/upload_chunk/{number}", chunk)
    plan = {"node_ids": [worker]} if worker else {}
    path = f"_plugins/_ml/models/{mid}/_deploy"
    if worker:
        key = "plugins.ml_commons.max_deploy_model_tasks_per_node"
        previous = call("GET", "_cluster/settings?flat_settings=true")["transient"].get(key)
        call("PUT", "_cluster/settings", {"transient": {key: 0}})
        try:
            task = call("POST", path, plan)["task_id"]
            for _ in range(90):
                failed = call("GET", "_plugins/_ml/tasks/" + task)
                if failed["state"] in ("COMPLETED", "FAILED", "COMPLETED_WITH_ERROR"):
                    break
                time.sleep(1)
            if failed["state"] != "FAILED" or json.loads(failed["error"]) != {worker: "exceed max running task limit"}:
                raise AssertionError(("expected pinned worker refusal", failed))
            await_workers(call, [(mid, None)], absent=True)
        finally:
            call("PUT", "_cluster/settings", {"transient": {key: previous}})
    completed(call, call("POST", path, plan))
    if worker:
        await_workers(call, [(mid, None)], worker)
    return mid, embedding(call, mid)


def populate(call, url, key):
    # Keep stock's synchronization cadence during replacement. A shorter interval
    # can let stock reconciliation change the model state during its own deployment.
    interval = os.environ.get("ML_ROLLING_SYNC_SECONDS")
    call("PUT", "_cluster/settings", {"persistent": {
        "plugins.ml_commons.trusted_connector_endpoints_regex": [url.replace(".", "[.]"), url.replace(".", "[.]").replace("/embeddings", "/chat"),
                                                        url.replace(".", "[.]").replace("/embeddings", "/highlights"),
                                                        url.replace(".", "[.]").replace("/embeddings", "/mapped"),
                                                        "https://api[.]openai[.]com/.*"],
        "plugins.ml_commons.agentic_memory_enabled": True,
        "plugins.ml_commons.connector.private_ip_enabled": True,
        "plugins.ml_commons.only_run_on_ml_node": False,
        **({"plugins.ml_commons.sync_up_job_interval_in_seconds": int(interval)} if interval else {}),
        "plugins.ml_commons.allow_registering_model_via_local_file": True,
        "plugins.ml_commons.native_memory_threshold": 100,
        "plugins.ml_commons.jvm_heap_memory_threshold": 100,
        "plugins.ml_commons.connector_access_control_enabled": True}})
    call("PUT", "records", {"settings": {"number_of_shards": 1, "number_of_replicas": 2}})
    path = "_plugins/_ml/"
    acl = {"access_mode": "restricted", "backend_roles": ["alpha"]}
    group = call("POST", path + "model_groups/_register", dict(acl, name="group"), "owner")["model_group_id"]
    connector = dict(acl, name="mock", description="test", version="1", protocol="http", parameters={"model": "mock"},
                     credential={"k": key}, actions=[{
                         "action_type": "predict", "method": "POST", "url": url,
                         "headers": {"content-type": "application/json", "X-Test": "${credential.k}"},
                         "request_body": '{"input": ${parameters.input}}',
                         "pre_process_function": "connector.pre_process.openai.embedding",
                         "post_process_function": "connector.post_process.openai.embedding"}])
    cid = call("POST", path + "connectors/_create", connector, "owner")["connector_id"]
    model = {"name": "remote", "function_name": "remote", "model_group_id": group, "connector_id": cid}
    mid = call("POST", path + "models/_register?deploy=true", model, "owner")["model_id"]
    for _ in range(120):
        if call("GET", path + "models/" + mid)["model_state"] == "DEPLOYED":
            break
        time.sleep(1)
    else:
        raise AssertionError("initial deployment failed")
    call("PUT", "_ingest/pipeline/embed", {"processors": [{"text_embedding": {
        "model_id": mid, "field_map": {"body": "vector"}}}]})
    return group, cid, mid


def check(calls, resources, seen, stage, local):
    group, cid, mid = resources
    for i, call in enumerate(calls):
        for model, expected in local:
            current = embedding(call, model)
            if any(abs(a - b) > 1e-5 for a, b in zip(current, expected)):
                raise AssertionError(("local embedding changed", stage, i, model))
        for resource in ("model_groups/" + group, "connectors/" + cid, "models/" + mid):
            for user in ("owner", "peer", "other"):
                call("GET", "_plugins/_ml/" + resource, user=user, status=403 if user == "other" else 200)
        path = "_plugins/_ml/_predict/text_embedding/" + mid
        data = {"text_docs": ["hello"], "return_number": True, "target_response": ["sentence_embedding"]}
        prior = len(seen)
        call("POST", path, data, "other", 403)
        if len(seen) != prior:
            raise AssertionError("provider called for denied prediction")
        answer = call("POST", path, data, "peer")
        vector = answer["inference_results"][0]["output"][0]["data"]
        if vector != [0.75, -0.5, 0.0, 2.0]:
            raise AssertionError((stage, i, vector))
        call("PUT", f"records/_doc/{stage}-{i}?pipeline=embed&refresh=true", {"body": "hello"}, status=201)
        doc = call("GET", f"records/_doc/{stage}-{i}")["_source"]
        if doc["vector"] != vector:
            raise AssertionError(("ingest mismatch", doc))
        if len(seen) != prior + 2 or not all(seen[prior:]):
            raise AssertionError("provider did not receive both authorized requests with the original test credential")
    print("passed", stage, "on", len(calls), "coordinators", flush=True)


# Stock can charge both the coordinator and a different worker. Keep the
# worker chosen for one probe from consuming another probe's allowance.
PROBES = [f"quota-{stage}-{i}" for stage in range(7) for i in range(3)]


def deployment_count(name):
    # Stock 3.9 acknowledges the transport request as "received" before
    # deployControllerWithDeployedModel finishes updating the worker's cache.
    logs = Path(nodectl.NODE_HOME) / "nodes" / name / "logs"
    return sum(log.read_text(errors="replace").count("Successfully deployed model controller on node")
               for log in logs.glob("*.log"))


def update_budgets(caller, api, rules, stock_workers):
    # An exhausted quota cannot be probed for readiness without consuming
    # the newly granted prediction. Wait for each worker's callback instead.
    before = {name: deployment_count(name) for name in stock_workers}
    caller("PUT", api, {"user_rate_limiter": rules}, "owner")
    for _ in range(100):
        pending = [name for name, count in before.items() if deployment_count(name) <= count]
        if not pending:
            return
        time.sleep(.1)
    raise AssertionError(("stock controller deployment did not finish", pending))


def controller(calls, mid, stage, stock_workers):
    api = "_plugins/_ml/controllers/" + mid
    rules = {"user_rate_limiter": {user: {"limit": "3", "unit": "DAYS"} for user in PROBES}}

    def await_flag(enabled):
        # Stock starts a separate model update when it creates or deletes a
        # controller. Wait for that write without consuming a prediction.
        for _ in range(100):
            if all(c("GET", "_plugins/_ml/models/" + mid, user="owner").get("is_controller_enabled") is enabled
                   for c in calls):
                return
            time.sleep(.1)
        raise AssertionError(("controller flag did not converge", stage, enabled))

    if stage == 0:
        calls[0]("POST", api, rules, "owner")
        await_flag(True)
    predict = "_plugins/_ml/_predict/text_embedding/" + mid
    body = {"text_docs": ["hello"], "return_number": True, "target_response": ["sentence_embedding"]}
    for i, caller in enumerate(calls):
        stored = caller("GET", api, user="owner")["user_rate_limiter"]
        if {user: stored[user] for user in PROBES} != rules["user_rate_limiter"]:
            raise AssertionError(("controller changed", i, stage))
        caller("GET", api, user="other", status=403)
        user = f"quota-{stage}-{i}"
        caller("POST", predict, body, user)
        caller("POST", predict, body, user, 429)
        caller("POST", predict, body, "peer")
    # Repeat each mutation on both sides of the roll. Every coordinator must
    # enforce the new per-worker allowance, including workers of the other type.
    for index, allowance in ((0, 2), (2, 1)):
        pending = f"pending-{stage}-{index}"
        calls[index]("PUT", api, {"user_rate_limiter": {pending: {"limit": "3"}}}, "owner")
        for i, caller in enumerate(calls):
            caller("POST", predict, body, f"quota-{stage}-{i}", 429)
        update_budgets(calls[index], api, {pending: {"unit": "DAYS"}}, stock_workers)
        for i, caller in enumerate(calls):
            user = f"quota-{stage}-{i}"
            for _ in range(1 if index == 0 else 2):
                caller("POST", predict, body, user)
            caller("POST", predict, body, user, 429)
        patch = {"user_rate_limiter": {f"quota-{stage}-{i}": {"limit": str(3 * allowance), "unit": "DAYS"}
                                       for i in range(3)}}
        limits = {user: {"limit": rule["limit"]} for user, rule in patch["user_rate_limiter"].items()}
        update_budgets(calls[index], api, limits, stock_workers)
        for i, caller in enumerate(calls):
            user = f"quota-{stage}-{i}"
            if caller("GET", api, user="owner")["user_rate_limiter"][user] != patch["user_rate_limiter"][user]:
                raise AssertionError(("stale controller", stage, index, i))
            for _ in range(allowance):
                caller("POST", predict, body, user)
            caller("POST", predict, body, user, 429)
    if stage in (1, 2, 4, 5, 6):
        coordinator = 2 if stage in (2, 4) else 0
        original = calls[coordinator]("GET", api, user="owner")["user_rate_limiter"]
        calls[coordinator]("DELETE", api, user="owner")
        await_flag(False)
        for i, caller in enumerate(calls):
            # Keep a worker idle during removal. At stages 2 and 4 the
            # accelerated worker at index 1 must handle a stock removal.
            if stage == 6 or i != 1:
                caller("POST", predict, body, f"quota-{stage}-{i}")
        if stage != 6:
            calls[2 - coordinator]("POST", api, {"user_rate_limiter": original}, "owner")
            await_flag(True)
            for i, caller in enumerate(calls):
                user = f"quota-{stage}-{i}"
                caller("POST", predict, body, user)
                caller("POST", predict, body, user, 429)
    print("Verified controller at stage", stage, flush=True)


class IncompleteDeployment(AssertionError):
    def __init__(self, expected, actual, plans):
        super().__init__(("incomplete deployments", expected, actual, plans))
        self.expected, self.actual, self.plans = expected, actual, plans

    def stock_conflict(self, joining, offsets):
        # Stock 3.9 submits its retry counter update and the deployment
        # concurrently. Only retry a failure of the deployment itself, for
        # the exact missing model, in fresh stock logs from this join.
        missing = {mid: ids for mid, ids in self.actual.items() if ids != self.expected}
        if joining not in self.expected or not missing:
            return False
        for mid, workers in missing.items():
            plan = self.plans[mid]
            if (workers != self.expected - {joining} or plan["model_state"] != "PARTIALLY_DEPLOYED"
                    or set(plan["planning_worker_nodes"] or []) != self.expected
                    or plan["current_worker_node_count"] != len(workers)
                    or plan["deploy_to_all_nodes"] is not True or not plan["auto_redeploy_retry_times"]):
                return False
            failure = (f"Failed to deploy model {mid}\nOpenSearchStatusException[Document version conflict "
                       f"updating {mid} in index .plugins-ml-model]; nested: VersionConflictEngineException[[{mid}]:")
            if not any(f"TransportDeployModelAction] [{name}] {failure}" in nodectl.logs(name)[offset:]
                       for name, offset in offsets.items()):
                return False
        return True


def await_workers(call, local, worker=None, absent=False, members=None):
    if worker or absent:
        expected = set() if absent else {worker}
    else:
        nodes = call("GET", "_nodes")["nodes"]
        if members is not None and sorted(node["name"] for node in nodes.values()) != sorted(members):
            raise AssertionError(("unexpected deployment membership", members, list(nodes)))
        expected = set(nodes)
    for _ in range(90):
        profiles = call("GET", "_plugins/_ml/profile/models?view=model").get("models", {})
        actual = {mid: set(profiles.get(mid, {}).get("worker_nodes", [])) for mid, _ in local}
        if all(nodes == expected for nodes in actual.values()):
            return
        time.sleep(1)
    plans = {}
    for mid, _ in local:
        model = call("GET", "_plugins/_ml/models/" + mid)
        plans[mid] = {k: model.get(k) for k in ("model_state", "planning_worker_nodes", "current_worker_node_count",
                                                "auto_redeploy_retry_times", "deploy_to_all_nodes")}
    raise IncompleteDeployment(expected, actual, plans)


def await_survivors(call):
    health = call("GET", "_cluster/health?wait_for_nodes=2&wait_for_status=yellow&timeout=20s")
    if health["timed_out"]:
        raise AssertionError(health)


def await_replacement(names, calls, i, deployed, offsets):
    await_cluster(names, calls)
    try:
        for caller in calls:
            await_workers(caller, deployed, members=names)
    except IncompleteDeployment as failure:
        nodes = calls[0]("GET", "_nodes")["nodes"]
        joining = next(k for k, node in nodes.items() if node["name"] == names[i])
        if not failure.stock_conflict(joining, offsets):
            raise
        # Rejoin once without manually deploying any models. All original
        # worker, permission and inference checks still apply.
        print("Stock deployment version conflict, repeating join", names[i], failure, flush=True)
        nodectl.stop(names[i])
        remaining = [name for name in names if name != names[i]]
        for j, caller in enumerate(calls):
            if j != i:
                await_survivors(caller)
                await_workers(caller, deployed, members=remaining)
        nodectl.start(names[i], wait=False)
        await_cluster(names, calls)
        for caller in calls:
            await_workers(caller, deployed, members=names)


def snapshot(call, stage):
    result = call("PUT", f"_snapshot/migration/stage-{stage}?wait_for_completion=true",
                  {"indices": "records", "include_global_state": False})["snapshot"]
    if result["state"] != "SUCCESS" or result["shards"]["failed"]:
        raise AssertionError(result)


def verify_records(call, index, stages):
    if call("GET", index + "/_count")["count"] != 3 + 5 * stages:
        raise AssertionError(("acknowledged document count changed", index))
    for stage in range(stages + 1):
        ids = [f"{stage}-{i}" for i in range(3)]
        if stage:
            ids.extend(f"transition-{stage}-{i}" for i in range(2))
        for doc_id in ids:
            doc = call("GET", f"{index}/_doc/{doc_id}")["_source"]
            if doc != {"body": "hello", "vector": [0.75, -0.5, 0.0, 2.0]}:
                raise AssertionError((index, doc_id, doc))


def wire_contract():
    """Run both codecs against the bundled ML Commons implementation, offline."""
    stock = Path(nodectl.pristine())
    jdk = stock/"jdk/bin"
    source = Path(__file__).resolve().parents[1]/"tools/MlExecuteWireCheck.java"
    with tempfile.TemporaryDirectory() as work, zipfile.ZipFile(nodectl.latest_zip()) as archive:
        jar, = [name for name in archive.namelist() if name.startswith("lucene-rust-opensearch-") and name.endswith(".jar")]
        plugin = Path(work)/"accelerated.jar"
        plugin.write_bytes(archive.read(jar))
        cp = os.pathsep.join(map(str, (work, stock/"lib/*", stock/"plugins/opensearch-ml/*", plugin)))
        subprocess.run([jdk/"javac", "-proc:none", "-cp", cp, "-d", work, source], check=True)
        subprocess.run([jdk/"java", "-cp", cp, "org.lucenerust.opensearch.ml.MlExecuteWireCheck"], check=True)


def register_chat(call, url):
    api = "_plugins/_ml/"
    cid = call("POST", api+"memory_containers/_create", {"name": "chat", "backend_roles": ["alpha"]}, "owner")["memory_container_id"]
    model = {"model_provider": "openai/v1/chat/completions", "model_id": "rolling-chat",
             "credential": {"openai_api_key": "fixture"}}
    agent = {"name": "rolling", "type": "conversational_v2", "model": model,
             "memory": {"type": "agentic_memory", "memory_container_id": cid}}
    aid = call("POST", api+"agents/_register", agent, "owner")["agent_id"]
    path = api+"agents/"+aid
    mid = call("GET", path, user="owner")["llm"]["model_id"]
    model_path = api+"models/"+mid
    connector = call("GET", model_path, user="owner")["connector"]
    connector["actions"][0]["url"] = url
    connector["credential"] = {"openai_api_key": "fixture"}
    call("PUT", model_path, {"connector": connector}, "owner")
    return path+"/_execute", api+"memory_containers/"+cid+"/memories/working/_search", mid


def observe_worker(calls, path, captured, worker, index, entered, release):
    pair = [{"role":"user","content":[{"type":"text","text":"start"}]},
                     {"role":"assistant","content":[{"type":"text","text":"inspect"}],"toolCalls":[{"type":"function","id":"old","function":{"name":"ListIndexTool","arguments":"{}"}}]},
                     {"role":"tool","toolCallId":"old","content":[{"type":"text","text":"example"}]},
                     {"role":"user","content":[{"type":"text","text":"next"}]}]
    entered.clear()
    release.clear()
    try:
        with ThreadPoolExecutor(max_workers=1) as pool:
            future = pool.submit(calls[index], "POST", path, {"input": pair}, "owner")
            try:
                if not entered.wait(15):
                    raise AssertionError("provider did not receive paired tool history")
                nodes = calls[index]("GET", "_tasks?actions=cluster:admin/opensearch/ml/*")["nodes"]
                tasks = [(node["name"], task["action"]) for node in nodes.values() for task in node["tasks"].values()]
                for action in ("execute", "predict"):
                    if (worker, "cluster:admin/opensearch/ml/"+action) not in tasks:
                        raise AssertionError(("missing worker action", worker, action, tasks))
                print("Agent and prediction tasks observed on", worker, flush=True)
            finally:
                release.set()
            sid = future.result()["memory_id"]
    finally:
        release.set()
    messages = captured[-1]["messages"]
    if messages[-3]["tool_calls"] != pair[1]["toolCalls"] or messages[-2]["tool_call_id"] != "old":
        raise AssertionError(("lost tool exchange", messages))
    return sid


def chats(calls, agent, sessions, captured, stage):
    path, working, _ = agent
    for i, call in enumerate(calls):
        # Rotate each conversation across all coordinators during replacement.
        slot = (i+stage) % len(calls)
        previous = sessions.get(slot)
        question = f"stage {stage} slot {slot}"
        body = {"input": question, "parameters": {"message_history_limit": 50}}
        if stage in (2, 4):
            body["input"] = [{"role": "user", "content": [{"type": "text", "text": question}]}]
        if stage in (1, 5):
            body["input"] = [{"type": "text", "text": question}]
        if previous:
            body["parameters"]["memory_id"] = previous
        before = len(captured)
        reply = call("POST", path, body, "owner")
        sid = reply["memory_id"]
        if previous and sid != previous or reply["message"]["content"] != [{"text": "mock reply"}]:
            raise AssertionError((stage, slot, reply))
        sessions[slot] = sid
        if len(captured) != before+1:
            raise AssertionError(("provider call count", stage, slot))
        messages = captured[-1]["messages"][1:]
        expected = [item for turn in range(stage+1) for item in (("user", f"stage {turn} slot {slot}"), ("assistant", "mock reply"))]
        if [(m["role"], m["content"][0]["text"]) for m in messages] != expected[:-1]:
            raise AssertionError(("provider history", stage, slot, messages))
        query = {"query": {"term": {"session_id": sid}}, "size": 50, "sort": [{"message_id": "asc"}]}
        docs = call("POST", working, query, "owner")["hits"]["hits"]
        turns = [hit["_source"]["structured_data_blob"]["message"] for hit in docs]
        if [(m["role"], m["content"][0]["text"]) for m in turns] != expected:
            raise AssertionError(("stored history", stage, slot, turns))
        if call("POST", working, query, "peer")["hits"]["total"]["value"]:
            raise AssertionError("shared role returned another owner's messages")
        call("POST", working, query, "other", 403)
    print("V2 history passed", stage, flush=True)


def register_highlights(call, group, url):
    call("PUT", "_cluster/settings", {"persistent": {
        "cluster.search.enabled_system_generated_factories": ["semantic-highlighter"]}})
    call("PUT", "passages", {"settings": {"number_of_shards": 1, "number_of_replicas": 2},
                             "mappings": {"properties": {"n": {"type": "integer"}, "body": {"type": "text"}}}})
    for n in range(3):
        call("PUT", f"passages/_doc/{n}", {"n": n, "body": f"Weather {n}. Calm."}, status=201)
    call("POST", "passages/_refresh")
    api = "_plugins/_ml/"
    pre = """if (params.inputs != null) { return '{"parameters":{"inputs":' + params.inputs + '}}'; }
        return '{"parameters":{"question":"' + params.question + '","context":"' + params.context + '"}}';"""
    action = {"action_type": "predict", "method": "POST", "url": url, "pre_process_function": pre,
              "headers": {"content-type": "application/json"},
              "request_body": '{"question":"${parameters.question:-}","context":"${parameters.context:-}","inputs":${parameters.inputs:-null}}'}
    connector = {"name": "highlight", "description": "test", "version": "1", "protocol": "http",
                 "parameters": {}, "credential": {"key": "fixture"}, "actions": [action],
                 "access_mode": "restricted", "backend_roles": ["alpha"]}
    cid = call("POST", api + "connectors/_create", connector, "owner")["connector_id"]
    model = {"name": "highlight", "function_name": "remote", "model_group_id": group, "connector_id": cid}
    return call("POST", api + "models/_register?deploy=true", model, "owner")["model_id"]


def highlights(calls, names, mid, requests, reference=None, worker=None):
    await_workers(calls[0], [(mid, None)], worker)
    initial = reference is None
    if initial:
        reference = {}
    for i, caller in enumerate(calls):
        target = names[(i + 1) % len(names)]
        node_id = next(k for k, v in caller("GET", "_nodes")["nodes"].items() if v["name"] == target)
        for batch in (False, True):
            body = {"query": {"match": {"body": "weather"}}, "sort": ["n"],
                    "highlight": {"fields": {"body": {"type": "semantic"}}, "options": {"model_id": mid}},
                    "ext": {"semantic_highlighting_batch": batch}}
            requests.clear()
            result = caller("POST", "passages/_search?preference=_only_nodes:" + node_id +
                            "&allow_partial_search_results=false", body)
            rows = [(h["_id"], h.get("highlight")) for h in result["hits"]["hits"]]
            if (len(rows) != 3 or any(f"<em>Weather {n}.</em>" not in json.dumps(row) for n, row in enumerate(rows))
                    or len(requests) != (1 if batch else 3)):
                raise AssertionError(("highlight requests", i, target, batch, rows, requests))
            actual = rows, list(requests)
            if initial and i == 0:
                reference[batch] = actual
            elif actual != reference[batch]:
                raise AssertionError(("highlight replay", i, target, batch, actual, reference[batch]))
    return reference


def filtered_embeddings(call, mid):
    path = "_plugins/_ml/_predict/text_embedding/" + mid
    cases = [
        {"return_number": False},
        {"target_response_positions": [99]},
        {"result_filter": {"target_response_positions": ["0"], "return_number": "false"}},
        {"target_response": ["missing"], "result_filter": {"return_number": False}},
    ]
    answers = []
    for i, options in enumerate(cases):
        body = {"text_docs": ["hello", "the model"], **options}
        call("POST", path, body, "other", 403)
        rows = call("POST", path, body, "peer")["inference_results"]
        if len(rows) != 2:
            raise AssertionError(("filter lost document", i, rows))
        for row in rows:
            tensors = row.get("output", [])
            if len(tensors) != (0 if i == 1 else 1) or any("data" in t or "byte_buffer" in t for t in tensors):
                raise AssertionError(("filter lost in transit", i, rows))
        answers.append(rows)
    return answers


def pinned_filters(calls, names, group, archive, expected):
    call = calls[0]
    workers = {node["name"]: nid for nid, node in call("GET", "_nodes")["nodes"].items()}
    flag = "plugins.ml_commons.allow_custom_deployment_plan"
    call("PUT", "_cluster/settings", {"transient": {flag: True}})
    try:
        for pos in (0, 2):
            worker = workers[names[pos]]
            mid, _ = register_local(call, group, archive, f"filter-{pos}", worker)
            for caller in calls:
                await_workers(caller, [(mid, None)], worker)
                if filtered_embeddings(caller, mid) != expected:
                    raise AssertionError(("filtered tensors differ from stock", names[pos]))
                await_workers(caller, [(mid, None)], worker)
            call("POST", f"_plugins/_ml/models/{mid}/_undeploy", {})
            for caller in calls:
                await_workers(caller, [(mid, None)], absent=True)
            print("Verified local filters on sole worker", names[pos], flush=True)
    finally:
        call("PUT", "_cluster/settings", {"transient": {flag: None}})


def pinned_highlights(calls, names, highlighter, requests, reference):
    # Each index copy serves one search. A single deployment also pins the
    # prediction, even when the shard node prefers local model execution.
    api = "_plugins/_ml/models/"
    call = calls[0]
    original = call("GET", api + highlighter, user="owner")
    workers = {node["name"]: node_id for node_id, node in call("GET", "_nodes")["nodes"].items()}
    flag = "plugins.ml_commons.allow_custom_deployment_plan"
    call("PUT", "_cluster/settings", {"transient": {flag: True}})
    try:
        for position in (0, 2, None):
            worker = workers[names[position]] if position is not None else None
            model = {"name": f"pinned-{position}", "function_name": "remote",
                     "model_group_id": original["model_group_id"], "connector_id": original["connector_id"]}
            registered = call("POST", api + "_register", model, "owner")
            mid = registered["model_id"]
            plan = {"node_ids": [worker]} if worker else None
            call("POST", api + mid + "/_deploy", plan, "other", 403)
            completed(call, call("POST", api + mid + "/_deploy", plan, "owner"))
            for caller in calls:
                await_workers(caller, [(mid, None)], worker)
            highlights(calls, names, mid, requests, reference, worker)
            for caller in calls:
                await_workers(caller, [(mid, None)], worker)
            call("POST", api + mid + "/_undeploy", {}, "owner")
            for caller in calls:
                await_workers(caller, [(mid, None)], absent=True)
                if caller("GET", api + mid, user="owner")["model_state"] != "UNDEPLOYED":
                    raise AssertionError(("incomplete undeployment", mid))
            print("Verified highlight deployment and removal", names[position] if worker else "all workers", flush=True)
    finally:
        call("PUT", "_cluster/settings", {"transient": {flag: None}})


def run():
    wire_contract()
    prefix = "ml-roll-" + secrets.token_hex(5)
    names = [prefix + str(i) for i in range(3)]
    password = "Ab7!" + secrets.token_hex(20)
    key = secrets.token_hex(16)
    seen = []
    highlight_requests = []
    mapped = []
    captured, sessions = [], {}
    entered, release = threading.Event(), threading.Event()
    release.set()
    archive = model_zip()

    class Provider(H):
        def do_POST(self):
            if self.path == "/mapped":
                return ml_mapped.answer(self, mapped)
            if self.path == "/highlights":
                req = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                highlight_requests.append(req)
                pairs = req.get("inputs") or [req]
                offsets = [[{"start": 0, "end": pair["context"].index(".") + 1}] for pair in pairs]
                data = json.dumps({"highlights": offsets if req.get("inputs") else offsets[0]}).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)
                return
            if self.path == "/chat":
                captured.append(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
                entered.set()
                if not release.wait(20):
                    self.send_error(504)
                    return
                if self.headers.get("Authorization") != "Bearer fixture":
                    self.send_error(403)
                    return
                data = json.dumps({"choices": [{"message": {"role": "assistant", "content": "mock reply"},
                                                  "finish_reason": "stop"}]}).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)
                return
            seen.append(self.headers.get("X-Test") == key)
            super().do_POST()

    variants = [prefix + "-stock", prefix + "-accelerated"]
    homes = []
    os.environ["NODECTL_SECURITY"] = "1"
    common = ["opensearch-security", "opensearch-custom-codecs"]
    specs = [dict(keep=common + ["opensearch-job-scheduler", "opensearch-ml", "opensearch-neural-search", "opensearch-knn"], zips=[]),
             dict(keep=common, zips=[nodectl.latest_zip()], store_key=True)]
    with tempfile.TemporaryDirectory(dir=nodectl.NODE_HOME) as data, http.server.ThreadingHTTPServer(("127.0.0.1", 0), Provider) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            tls = []
            for variant, spec in zip(variants, specs):
                home = Path(nodectl.dist(variant, **spec))
                homes.append(home)
                tls.append(configure(home, password))
            calls = [None] * 3
            stock_workers = set()

            def launch(i, accelerated, initial=False):
                settings = ["cluster.name=" + prefix, "discovery.seed_hosts=" + ",".join(f"127.0.0.1:{19580+j}" for j in range(3))]
                settings.append("path.repo=" + str(Path(data) / "snapshots"))
                if initial:
                    settings.append("cluster.initial_cluster_manager_nodes=" + ",".join(names))
                nodectl.run(names[i], variants[accelerated], 19480 + i, transport=19580 + i, wait=False, settings=settings,
                            heap="1g", data=str(Path(data) / names[i]))
                calls[i] = client(tls[accelerated], password, 19480 + i)
                if accelerated:
                    stock_workers.discard(names[i])
                else:
                    stock_workers.add(names[i])

            for i in range(3):
                launch(i, False, initial=True)
                # Avoid three simultaneous JVM startup peaks on the 16 GiB test host.
                time.sleep(12)
            await_cluster(names, calls)
            create_users(calls[0], password, PROBES)
            ml_windows.setup(calls[0], replicas=2)
            resources = populate(calls[0], f"http://127.0.0.1:{server.server_port}/embeddings", key)
            await_cluster(names, calls)
            mapping = ml_mapped.setup(calls[0], f"http://127.0.0.1:{server.server_port}/mapped", resources[0])
            await_cluster(names, calls)
            for caller in calls:
                await_workers(caller, [(mapping, None)], members=names)
            ml_mapped.check(calls, names, mapped, 0, stock_workers)
            highlighter = register_highlights(calls[0], resources[0], f"http://127.0.0.1:{server.server_port}/highlights")
            await_cluster(names, calls)
            fragments = highlights(calls, names, highlighter, highlight_requests)
            reference = ml_windows.windows(calls[0])
            for caller in calls:
                ml_windows.compare(caller, reference, "&preference=_only_local")
            chat = register_chat(calls[0], f"http://127.0.0.1:{server.server_port}/chat")
            chats(calls, chat, sessions, captured, 0)
            local = [register_local(calls[0], resources[0], archive, "tiny-bert-stock")]
            filters = filtered_embeddings(calls[0], local[0][0])
            trained = [training(calls[0])]
            check(calls, resources, seen, 0, local)
            controller(calls, local[0][0], 0, stock_workers)
            calls[0]("PUT", "_snapshot/migration", {"type": "fs", "settings": {"location": "migration"}})
            snapshot(calls[0], 0)
            for stage, i in enumerate((0, 1, 2, 2, 1, 0), 1):
                # Training, controllers and snapshots can add indices after the
                # last restart. Do not stop a primary before its replica is ready.
                await_cluster(names, calls)
                deployed = [*local, (resources[2], None), (mapping, None), (highlighter, None), (chat[2], None)]
                for caller in calls:
                    await_workers(caller, deployed, members=names)
                nodectl.stop(names[i])
                survivors = [call for j, call in enumerate(calls) if j != i]
                for j, call in enumerate(survivors):
                    await_survivors(call)
                    call("PUT", f"records/_doc/transition-{stage}-{j}?pipeline=embed&refresh=true",
                         {"body": "hello"}, status=201)
                # The replacement reuses its persistent node ID. Wait for ML
                # routing on both survivors to drop the departed worker so
                # a stale route cannot count as a recovered deployment.
                remaining = [name for name in names if name != names[i]]
                for caller in survivors:
                    await_workers(caller, deployed, members=remaining)
                offsets = {name: len(nodectl.logs(name)) for name in stock_workers if name != names[i]}
                launch(i, stage <= 3)
                await_replacement(names, calls, i, deployed, offsets)
                if stage == 3:
                    mid, vector = register_local(calls[0], resources[0], archive, "tiny-bert-accelerated")
                    if any(abs(a - b) > 1e-5 for a, b in zip(vector, local[0][1])):
                        raise AssertionError("accelerated upload differs from original stock vector")
                    local.append((mid, local[0][1]))
                    for caller in calls:
                        await_workers(caller, [*local, (mapping, None)], members=names)
                check(calls, resources, seen, stage, local)
                ml_mapped.check(calls, names, mapped, stage, stock_workers)
                controller(calls, local[0][0], stage, stock_workers)
                for caller in calls:
                    for preference in ("_only_local", "_only_nodes:" + names[(stage + 1) % 3]):
                        ml_windows.compare(caller, reference, "&preference=" + preference)
                highlights(calls, names, highlighter, highlight_requests, fragments)
                if stage == 2:
                    pinned_filters(calls, names, resources[0], archive, filters)
                    pinned_highlights(calls, names, highlighter, highlight_requests, fragments)
                print("Verified hybrid DLS windows and highlights at stage", stage, flush=True)
                # The exclusion also affects stock remote inference. Wait until each
                # coordinator sees the chat deployment before restricting its workers.
                for caller in calls:
                    await_workers(caller, [(chat[2], None)])
                # Node 0 is accelerated and node 2 is stock throughout mixed stages.
                # Force both directions rather than relying on stock round-robin selection.
                worker = (0, 2, 1, 0, 2, 1)[stage-1]
                exclude = "plugins.ml_commons.exclude_nodes._name"
                calls[0]("PUT", "_cluster/settings", {"transient": {exclude: ",".join(n for n in names if n != names[worker])}})
                try:
                    chats(calls, chat, sessions, captured, stage)
                    index = 2 if worker == 0 else 0
                    ids = calls[0]("GET", "_nodes")["nodes"]
                    selected = next(nid for nid, node in ids.items() if node["name"] == names[worker])
                    trained.append(training(calls[index], selected))
                    for caller in calls:
                        for model in trained:
                            check_trained(caller, model)
                    print("Verified", len(trained), "trained models through all coordinators at stage", stage, flush=True)
                    sid = observe_worker(calls, chat[0], captured, names[worker], index, entered, release)
                    query = {"query": {"term": {"session_id": sid}}, "sort": [{"message_id": "asc"}]}
                    docs = calls[index]("POST", chat[1], query, "owner")["hits"]["hits"]
                    turns = [hit["_source"]["structured_data_blob"]["message"] for hit in docs]
                    if turns[1]["toolCalls"][0]["id"] != "old" or turns[2]["toolCallId"] != "old":
                        raise AssertionError(("stored tool exchange", turns))
                finally:
                    calls[0]("PUT", "_cluster/settings", {"transient": {exclude: None}})
                if stage == 3:
                    snapshot(calls[0], stage)
            for call in calls:
                verify_records(call, "records", 6)
            for stage in (0, 3):
                index = f"restored-{stage}"
                calls[0]("POST", f"_snapshot/migration/stage-{stage}/_restore?wait_for_completion=true",
                         {"indices": "records", "rename_pattern": "records", "rename_replacement": index,
                          "include_global_state": False})
                await_cluster(names, calls)
                for call in calls:
                    verify_records(call, index, stage)
            print("verified 33 documents and both restored snapshots after rollback", flush=True)
        finally:
            server.shutdown()
            for name in names:
                nodectl.rm(name)
            for home in homes:
                shutil.rmtree(home)


if __name__ == "__main__":
    run()
