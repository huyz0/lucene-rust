"""Compare model access on disposable Security-enabled OpenSearch 3.9 nodes."""
import base64
import http.server
import json
import os
from pathlib import Path
import secrets
import shutil
import ssl
import subprocess
import threading
import time
import urllib.error
import urllib.request

import ml_windows
import nodectl
from mixed_cluster import H


def configure(home, password):
    subprocess.run(["bash", "plugins/opensearch-security/tools/install_demo_configuration.sh",
                    "-y", "-i", "-s"], cwd=home, check=True, stdout=subprocess.DEVNULL,
                   env=dict(os.environ, OPENSEARCH_INITIAL_ADMIN_PASSWORD=password,
                            OPENSEARCH_JAVA_HOME=str(home / "jdk")))
    tls = ssl.create_default_context(cafile=str(home / "config/root-ca.pem"))
    tls.check_hostname = False  # Demo node certificate, loopback only.
    return tls


def client(tls, password, port):
    def call(method, path, body=None, user="admin", status=200):
        auth = base64.b64encode(f"{user}:{password}".encode()).decode()
        req = urllib.request.Request(f"https://127.0.0.1:{port}/{path}",
                                     body if body is None or isinstance(body, bytes) else json.dumps(body).encode(),
                                     {"Authorization": f"Basic {auth}", "Content-Type": "application/json"},
                                     method=method)
        try:
            response = urllib.request.urlopen(req, context=tls, timeout=30)
        except urllib.error.HTTPError as e:
            response = e
        with response:
            data = response.read()
            expected = status if isinstance(status, tuple) else (status,)
            if response.status not in expected:
                raise AssertionError((user, method, path, expected, response.status, data[:500]))
            return json.loads(data)
    return call


def create_users(call, password, extra=()):
    api = "_plugins/_security/api/"
    users = {"owner": "alpha", "peer": "alpha", "other": "beta"}
    users.update(dict.fromkeys(extra, "alpha"))
    for user, role in users.items():
        call("PUT", api + "internalusers/" + user, {"password": password, "backend_roles": [role]}, status=201)
    call("PUT", api + "roles/ml_test", {"cluster_permissions": ["cluster:admin/opensearch/ml/*", "cluster:monitor/nodes/info"]}, status=201)
    call("PUT", api + "rolesmapping/ml_test", {"users": list(users)}, status=201)
    call("PUT", "_cluster/settings", {"persistent": {"plugins.ml_commons.model_access_control_enabled": True}})


def exercise(stock, port, reference=None):
    name = "ml-access-" + secrets.token_hex(6)
    password = "Ab7!" + secrets.token_hex(20)
    spec = dict(keep=None, zips=[]) if stock else dict(
        keep=["opensearch-security", "opensearch-custom-codecs"],
        zips=[nodectl.latest_zip()], store_key=True)
    home = Path(nodectl.dist(name, **spec))
    try:
        tls = configure(home, password)
        os.environ["NODECTL_SECURITY"] = "1"
        nodectl.run(name, name, port, transport=port + 100, wait=False)

        call = client(tls, password, port)
        for _ in range(180):
            if not nodectl.pid(name):
                raise RuntimeError(nodectl._tail_errors(name))
            try:
                call("GET", "")
                break
            except (urllib.error.URLError, AssertionError):
                time.sleep(1)
        else:
            raise RuntimeError(nodectl._tail_errors(name))
        create_users(call, password)
        ml_windows.setup(call)
        if stock:
            reference = ml_windows.windows(call)
        else:
            ml_windows.compare(call, reference[0])
            reference, expected_prompts = reference
        ids = groups(call)
        prompts = models(call, ids)
        if not stock and prompts != expected_prompts:
            raise AssertionError(("RAG prompts", prompts, expected_prompts))
        memory(call)
        containers(call)
        if not stock:
            insight_visibility(call)
        training(call)
        print("stock" if stock else "accelerated", "resource and agentic search checks passed", flush=True)
        return reference, prompts
    finally:
        nodectl.rm(name)
        shutil.rmtree(home)


def containers(call):
    call("PUT", "_cluster/settings", {"persistent": {"plugins.ml_commons.agentic_memory_enabled": True}})
    base = "_plugins/_ml/memory_containers"
    cid = call("POST", base + "/_create", {"name": "shared", "backend_roles": ["alpha"]}, "owner")["memory_container_id"]
    path = base + "/" + cid
    for user in ("owner", "peer", "other"):
        call("GET", path, user=user, status=403 if user == "other" else 200)
    working = path + "/memories/working"
    for user in ("owner", "peer"):
        mid = call("POST", path + "/memories", {"structured_data": {"note": user}}, user)["working_memory_id"]
        call("GET", working + "/" + mid, user=user)
        for other in ("owner", "peer", "other"):
            if other != user:
                call("GET", working + "/" + mid, user=other, status=403)
    for user in ("owner", "peer"):
        hits = call("POST", working + "/_search", {"query": {"match_all": {}}}, user)["hits"]
        if hits["total"]["value"] != 1 or hits["hits"][0]["_source"]["owner_id"] != user:
            raise AssertionError((user, "working memory ownership"))
    query = {"query": {"match_all": {}}}
    call("POST", working + "/_delete_by_query", query, "other", status=403)
    deleted = call("POST", working + "/_delete_by_query", query, "peer")
    if deleted["deleted"] != 1 or deleted["failures"]:
        raise AssertionError(deleted)
    for user, count in (("owner", 1), ("peer", 0)):
        hits = call("POST", working + "/_search", query, user)["hits"]
        if hits["total"]["value"] != count:
            raise AssertionError((user, "delete by query crossed owner scope", hits))
    call("DELETE", path, user="peer", status=403)
    call("DELETE", path, user="owner")


def insight_visibility(call):
    """A shared aggregate cannot be reused across different document filters."""
    setting = "plugins.ml_commons.index_insight_feature_enabled"
    call("PUT", "_cluster/settings", {"persistent": {setting: True}})
    call("PUT", "_plugins/_ml/index_insight_config", {"is_enable": True})
    call("PUT", "visible-events", {"mappings": {"properties": {"owner": {"type": "keyword"}}}})
    for user in ("owner", "other"):
        role = "insight_" + user
        api = "_plugins/_security/api/"
        permissions = [{"index_patterns": ["visible-events"], "allowed_actions": ["read", "indices:admin/mappings/get"],
                        "dls": json.dumps({"term": {"owner": user}})}]
        call("PUT", api+"roles/"+role, {"index_permissions": permissions}, status=201)
        call("PUT", api+"rolesmapping/"+role, {"users": [user]}, status=201)
        call("PUT", "visible-events/_doc/"+user+"?refresh=true", {"owner": user}, status=201)
    for user in ("owner", "other", "owner"):
        reply = call("GET", "_plugins/_ml/insights/visible-events/statistical_data", user=user)
        data = json.loads(reply["index_insight"]["content"])
        if data["example_docs"] != [{"owner": user}]:
            raise AssertionError(("insight visibility", user, data))
    call("PUT", "_cluster/settings", {"persistent": {setting: None}})


def memory(call):
    path = "_plugins/_ml/memory"
    mid = call("POST", path, {"name": "notes"}, "owner")["memory_id"]
    message = call("POST", f"{path}/{mid}/messages", {"input": "hello", "response": "world"}, "owner")["message_id"]
    for user in ("owner", "peer", "other"):
        status = 200 if user == "owner" else 401
        call("GET", f"{path}/{mid}", user=user, status=status)
        call("GET", f"{path}/message/{message}", user=user, status=status)
        listed = call("GET", path, user=user)["memories"]
        hits = call("POST", path + "/_search", {"query": {"match_all": {}}}, user)["hits"]["hits"]
        expected = [mid] if user == "owner" else []
        if [m["memory_id"] for m in listed] != expected or [m["_id"] for m in hits] != expected:
            raise AssertionError(("memory owner filter", user))


def groups(call):
    path = "_plugins/_ml/model_groups/"
    ids = {}
    for mode, opts in [("private", {}), ("restricted", {"add_all_backend_roles": True}),
                       ("public", {"access_mode": "public"})]:
        ids[mode] = call("POST", path + "_register", dict(name=mode, **opts), "owner")["model_group_id"]
    for user, visible in [("owner", set(ids)), ("peer", {"public", "restricted"}),
                          ("other", {"public"}), ("admin", set(ids))]:
        for mode, group in ids.items():
            result = call("GET", path + group, user=user, status=200 if mode in visible else 403)
            if mode in visible and (result["access"] != mode or result["owner"]["name"] != "owner"):
                raise AssertionError((user, mode, result))
        for query in [{"match_all": {}}, {"bool": {"should": [{"term": {"name.keyword": "private"}}]}}]:
            result = call("POST", path + "_search", {"query": query}, user)
            hits = result["hits"]
            # Stock appends a filter to a bool, making implicit should clauses optional.
            expected = visible if "match_all" in query or user != "admin" else visible & {"private"}
            if hits["total"]["value"] != len(expected) or {h["_id"] for h in hits["hits"]} != {ids[m] for m in expected}:
                raise AssertionError((user, query, hits))
    call("POST", path + "_register", {"name": "invalid", "backend_roles": ["beta"]}, "owner", 400)
    call("PUT", path + ids["restricted"], {"access_mode": "public"}, "peer", 400)
    call("PUT", path + ids["private"], {"access_mode": "restricted", "backend_roles": ["alpha"]}, "owner")
    call("GET", path + ids["private"], user="peer")
    call("PUT", path + ids["private"], {"access_mode": "private"}, "owner")
    call("GET", path + ids["private"], user="peer", status=403)
    return ids


def models(call, ids):
    requests = []

    class Provider(H):
        def do_POST(self):
            requests.append(self.path)
            if self.path == "/answer":
                body = json.loads(self.rfile.read(int(self.headers["content-length"])))
                if "messages" in body:
                    echoed = json.dumps(body, sort_keys=True)
                    data = json.dumps({"choices": [{"message": {"role": "assistant", "content": echoed}}],
                                       "output": {"message": {"content": [{"text": echoed}]}}}).encode()
                else:
                    data = json.dumps({"answer": body["context"]}).encode()
                self.send_response(200)
                self.send_header("content-type", "application/json")
                self.send_header("content-length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)
                return
            if self.path == "/translate":
                body = json.loads(self.rfile.read(int(self.headers["content-length"])))
                question = body["question"]
                query = {"match_all": {}} if question == "everything" else {"term": {"label": question}}
                output = {"response": json.dumps({"query": query}), "vectors": [[1, -3], [3, -1]], "lower": question.lower()}
                if "chat-" in question:
                    label = "red&blue" if "chat-mixed" in question else "blue" if "chat-blue" in question else "red"
                    answer = {"dsl_query": {"query": {"term": {"label": label}}, "size": None}}
                    output = {"response": json.dumps(answer)}
                if "no-dsl" in question:
                    output = {"response": json.dumps({"query": {"match_all": {}}})}
                if question.startswith("rank-"):
                    output["priority"] = int(question.split("-")[1])
                data = json.dumps(output).encode()
                self.send_response(200)
                self.send_header("content-type", "application/json")
                self.send_header("content-length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)
                return
            super().do_POST()

    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Provider) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            endpoint = f"http://127.0.0.1:{server.server_port}/embeddings"
            call("PUT", "_cluster/settings", {"persistent": {
                "plugins.ml_commons.trusted_connector_endpoints_regex": [
                    endpoint.replace(".", "[.]").replace("embeddings", "(embeddings|translate|answer)")],
                "plugins.ml_commons.connector.private_ip_enabled": True}})
            path = "_plugins/_ml/models/"
            model = {"name": "test", "function_name": "remote", "model_group_id": ids["restricted"],
                     "connector": {"name": "mock", "description": "m", "version": "1", "protocol": "http",
                                   "parameters": {"model": "mock"}, "credential": {"k": "v"},
                                   "actions": [{"action_type": "predict", "method": "POST", "url": endpoint,
                                                "headers": {"content-type": "application/json"},
                                                "request_body": '{"input": ${parameters.input}}',
                                                "pre_process_function": "connector.pre_process.openai.embedding",
                                                "post_process_function": "connector.post_process.openai.embedding"}]}}
            mid = call("POST", path + "_register", model, "owner")["model_id"]
            call("GET", path + mid, user="peer")
            call("GET", path + mid, user="other", status=403)
            for user, expected in [("peer", [mid]), ("other", [])]:
                hits = call("POST", path + "_search", {"query": {"match_all": {}}}, user)["hits"]
                if [hit["_id"] for hit in hits["hits"]] != expected:
                    raise AssertionError((user, hits["total"]))
            call("POST", path + mid + "/_deploy", {}, "admin")
            for _ in range(60):
                if call("GET", path + mid)["model_state"] == "DEPLOYED":
                    break
                time.sleep(1)
            else:
                raise AssertionError("model did not deploy")
            predict = "_plugins/_ml/_predict/text_embedding/" + mid
            body = {"text_docs": ["hello"], "return_number": True, "target_response": ["sentence_embedding"]}
            controller = "_plugins/_ml/controllers/" + mid
            rules = {"user_rate_limiter": {"peer": {"limit": "1", "unit": "DAYS"}}}
            created = call("POST", controller, rules, "owner")
            if created.get("model_id") != mid or created.get("status") != "CREATED":
                raise AssertionError(created)
            if call("GET", controller, user="owner")["user_rate_limiter"] != rules["user_rate_limiter"]:
                raise AssertionError("controller changed")
            call("GET", controller, user="other", status=403)
            call("PUT", controller, {"user_rate_limiter": {"peer": {"limit": "2", "unit": "DAYS"}}}, "owner")
            call("POST", predict, body, "peer")
            call("POST", predict, body, "peer")
            call("POST", predict, body, "peer", 429)
            if requests != ["/embeddings", "/embeddings"]:
                raise AssertionError(requests)
            requests.clear()
            call("DELETE", controller, user="owner")
            call("POST", predict, body, "peer")
            call("POST", predict, body, "other", 403)
            call("PUT", "_plugins/_ml/model_groups/" + ids["restricted"], {"access_mode": "private"}, "owner")
            call("POST", predict, body, "peer", 403)
            if requests != ["/embeddings"]:
                raise AssertionError(requests)
            connectors(call, model["connector"])
            return agentic(call, endpoint.replace("embeddings", "translate"))
        finally:
            server.shutdown()


def connectors(call, template):
    path = "_plugins/_ml/connectors/"
    legacy = call("POST", path + "_create", dict(template, name="legacy"), "owner")["connector_id"]
    call("PUT", "_cluster/settings", {"persistent": {"plugins.ml_commons.connector_access_control_enabled": True}})
    call("GET", path + legacy, user="other")
    ids = {}
    for mode, opts in [("private", {}), ("restricted", {"backend_roles": ["alpha"]}),
                       ("public", {"access_mode": "public"})]:
        body = dict(template, name=mode, **opts)
        ids[mode] = call("POST", path + "_create", body, "owner")["connector_id"]
    for user, visible in [("owner", set(ids)), ("peer", {"restricted", "public"}),
                          ("other", {"public"}), ("admin", set(ids))]:
        for mode, cid in ids.items():
            data = call("GET", path + cid, user=user, status=200 if mode in visible else 403)
            if "credential" in data:
                raise AssertionError("connector returned credentials")
        hits = call("POST", path + "_search", {"query": {"match_all": {}}}, user)["hits"]["hits"]
        expected = {ids[m] for m in visible}
        if user == "admin":
            expected.add(legacy)
        if {hit["_id"] for hit in hits} != expected:
            raise AssertionError((user, visible, [hit["_id"] for hit in hits]))
        if any("credential" in hit["_source"] for hit in hits):
            raise AssertionError("connector search returned credentials")
    target = path + ids["private"]
    for mode, roles, status in [("restricted", ["alpha"], 200), ("private", [], 403)]:
        call("PUT", target, {"access_mode": mode, "backend_roles": roles}, "owner")
        call("GET", target, user="peer", status=status)
        hits = call("POST", path + "_search", {"query": {"match_all": {}}}, "peer")["hits"]["hits"]
        if (ids["private"] in {hit["_id"] for hit in hits}) != (status == 200):
            raise AssertionError(("connector visibility after update", mode))


def agentic(call, url):
    group = call("POST", "_plugins/_ml/model_groups/_register",
                 {"name": "translator-shared", "add_all_backend_roles": True}, "owner")["model_group_id"]
    model = {"name": "translator", "function_name": "remote", "model_group_id": group,
             "connector": {"name": "translator", "description": "test", "version": "1", "protocol": "http",
                           "credential": {"k": "v"}, "parameters": {"model": "mock"},
                           "actions": [{"action_type": "predict", "method": "POST", "url": url,
                                        "headers": {"content-type": "application/json"},
                                        "request_body": '{"question": "${parameters.question}"}'}]}}
    mid = call("POST", "_plugins/_ml/models/_register?deploy=true", model)["model_id"]
    for _ in range(60):
        if call("GET", "_plugins/_ml/models/" + mid)["model_state"] == "DEPLOYED":
            break
        time.sleep(1)
    else:
        raise AssertionError("translator model did not deploy")
    tool = {"type": "MLModelTool", "parameters": {"model_id": mid, "response_field": "response"}}
    aid = call("POST", "_plugins/_ml/agents/_register", {"type": "flow", "name": "translator", "tools": [tool]})["agent_id"]
    pipeline = {"request_processors": [{"agentic_query_translator": {"agent_id": aid}}],
                "response_processors": [{"agentic_context": {"dsl_query": True}}]}
    call("PUT", "_search/pipeline/translate", pipeline)
    call("PUT", "items", {"mappings": {"properties": {"label": {"type": "keyword"}}}})
    for label in ("red", "blue"):
        call("PUT", f"items/_doc/{label}?refresh=true", {"label": label, "extra": 42}, status=201)
    path = "items/_search?search_pipeline=translate"
    for label in ("red", "blue"):
        result = call("POST", path, {"query": {"agentic": {"query_text": label}}, "_source": ["label"]})
        if [h["_source"] for h in result["hits"]["hits"]] != [{"label": label}]:
            raise AssertionError(("wrong translated hits", label))
        if json.loads(result["ext"]["dsl_query"]) != {"query": {"term": {"label": label}}}:
            raise AssertionError(("wrong agentic context", label))
    result = call("POST", path, {"query": {"match_all": {}}})
    if result["hits"]["total"]["value"] != 2 or "dsl_query" in result.get("ext", {}):
        raise AssertionError("context carried over to ordinary search")
    inference(call, mid)
    chains(call, mid, aid)
    conversational = call("POST", "_plugins/_ml/agents/_register",
                          {"name": "chat-translate", "type": "conversational_flow",
                           "tools": [tool], "memory": {"type": "conversation_index"}})["agent_id"]
    pipeline["request_processors"][0]["agentic_query_translator"]["agent_id"] = conversational
    call("PUT", "_search/pipeline/chat-translate", pipeline)
    failed = call("POST", "items/_search?search_pipeline=chat-translate",
                  {"query": {"agentic": {"query_text": "blue"}}}, status=400)
    if "Unsupported agent type: conversational_flow" not in failed["error"]["reason"]:
        raise AssertionError(("unsupported translator", failed))
    chat = call("POST", "_plugins/_ml/agents/_register", {
        "name": "chat", "type": "conversational", "llm": {"model_id": mid, "parameters": {"max_iteration": "2"}},
        "tools": [{"type": "ListIndexTool"}], "memory": {"type": "conversation_index"}})["agent_id"]
    pipeline["request_processors"][0]["agentic_query_translator"]["agent_id"] = chat
    call("PUT", "_search/pipeline/chat-translate", pipeline)
    call("PUT", "items/_doc/mixed?refresh=true", {"label": "red&blue"}, status=201)
    memory = None
    for label in ("red", "blue", "mixed"):
        query = {"query_text": "chat-" + label}
        if memory:
            query["memory_id"] = memory
        result = call("POST", "items/_search?search_pipeline=chat-translate", {"query": {"agentic": query}})
        ext = result.get("ext", {})
        if [h["_id"] for h in result["hits"]["hits"]] != [label] or not ext.get("memory_id"):
            raise AssertionError(("conversational result", result))
        if memory and memory != ext["memory_id"]:
            raise AssertionError(("conversation changed", ext))
        expected = "red&blue" if label == "mixed" else label
        if json.loads(ext["dsl_query"]) != {"query": {"term": {"label": expected}}}:
            raise AssertionError(("conversation context", ext))
        if label == "mixed" and r"\u0026" not in ext["dsl_query"]:
            raise AssertionError(("unescaped keyword", ext))
        memory = ext["memory_id"]
    call("DELETE", "items/_doc/mixed?refresh=true")
    failure = call("POST", "items/_search?search_pipeline=chat-translate",
                   {"query": {"agentic": {"query_text": "no-dsl"}}}, status=400)
    if "No valid 'dsl_query' found in conversational agent response" not in failure["error"]["reason"]:
        raise AssertionError(("invalid conversational response", failure))
    print("Verified conversational DSL, memory reuse and invalid responses", flush=True)
    return rag(call, url.replace("translate", "answer"))


def rag(call, url):
    model = {"name": "answer", "function_name": "remote",
             "connector": {"name": "answer", "description": "test", "version": "1", "protocol": "http",
                           "credential": {"k": "v"}, "parameters": {"model": "mock"},
                           "actions": [{"action_type": "predict", "method": "POST", "url": url,
                                        "headers": {"content-type": "application/json"},
                                        "request_body": '{"context": "${parameters.inputs}"}'}]}}
    mid = call("POST", "_plugins/_ml/models/_register?deploy=true", model)["model_id"]
    for _ in range(60):
        if call("GET", "_plugins/_ml/models/" + mid)["model_state"] == "DEPLOYED":
            break
        time.sleep(1)
    else:
        raise AssertionError("answer model did not deploy")
    config = {"model_id": mid, "llm_model": "mock", "system_prompt": "Use labels", "context_field_list": ["label"]}
    call("PUT", "_search/pipeline/answer", {"request_processors": [{"question_rewrite": {"model_id": mid}}],
                                             "response_processors": [{"retrieval_augmented_generation": config}]})
    params = {"llm_question": "Which label?", "llm_response_field": "answer", "context_size": 1}
    result = call("POST", "items/_search?search_pipeline=answer",
                  {"query": {"term": {"label": "red"}}, "ext": {"generative_qa_parameters": params}})
    answer = result["ext"]["retrieval_augmented_generation"]["answer"]
    if "Use labels" not in answer or "SEARCH RESULT 1: red" not in answer or "QUESTION: Which label?" not in answer:
        raise AssertionError(("wrong context sent to provider", answer))
    memory = "_plugins/_ml/memory"
    session = call("POST", memory, {"name": "search history"})["memory_id"]
    path = memory + "/" + session + "/messages"
    for i in range(2):
        suffix = ' / "quoted"\n\U0001f30d' if i else ""
        call("POST", path, {"input": f"previous-{i}" + suffix, "response": f"answer-{i}"})
    history = []
    for i in range(2):
        question = "Which label next " + str(i) + "?"
        options = dict(params, memory_id=session, message_size=1 if i == 0 else 3, llm_question=question)
        result = call("POST", "items/_search?search_pipeline=answer",
                      {"query": {"term": {"label": "red"}}, "ext": {"generative_qa_parameters": options}})
        output = result["ext"]["retrieval_augmented_generation"]
        saved = call("GET", memory + "/message/" + output["message_id"])
        prompt = output["answer"]
        if (saved["input"] != question or saved["response"] != prompt or question not in prompt
                or "assistant: answer-0" not in prompt or "user: previous-0" not in prompt
                or (i == 0 and "previous-1" in prompt)
                or (i == 1 and ("previous-1" not in prompt or json.dumps(history[-1])[1:-1] not in prompt))):
            raise AssertionError(("RAG history", saved, output))
        history.append(prompt)
    for provider in ("openai", "bedrock-converse/mock"):
        action = model["connector"]["actions"][0]
        action["request_body"] = ('{"messages":${parameters.messages},"system":"${parameters.system_prompt:-}"}'
                                  if provider.startswith("bedrock") else '{"messages":${parameters.messages},"model":"${parameters.model}"}')
        model["name"] = model["connector"]["name"] = provider.split("/")[0]
        mid = call("POST", "_plugins/_ml/models/_register?deploy=true", model)["model_id"]
        for _ in range(60):
            if call("GET", "_plugins/_ml/models/" + mid)["model_state"] == "DEPLOYED":
                break
            time.sleep(1)
        else:
            raise AssertionError("structured model did not deploy")
        config.update(model_id=mid, llm_model=provider)
        call("PUT", "_search/pipeline/structured", {"response_processors": [{"retrieval_augmented_generation": config}]})
        options = {"memory_id": session, "message_size": 2, "llm_question": "Next?", "context_size": 1}
        result = call("POST", "items/_search?search_pipeline=structured",
                      {"query": {"term": {"label": "red"}}, "ext": {"generative_qa_parameters": options}})
        payload = json.loads(result["ext"]["retrieval_augmented_generation"]["answer"])
        if "answer-0" not in str(payload) or "answer-1" not in str(payload) or "Next?" not in str(payload):
            raise AssertionError((provider, payload))
        history.append(payload)
    return [answer, *history]


def training(call, worker=None):
    if worker is None:
        call("PUT", "_cluster/settings", {"persistent": {"plugins.ml_commons.only_run_on_ml_node": False}})
    base = "_plugins/_ml/"
    data = {"input_data": {"column_metas": [{"name": "x", "column_type": "DOUBLE"}],
                           "rows": [{"values": [{"column_type": "DOUBLE", "value": x}]} for x in (1., 2., 10., 11.)]}}
    job = call("POST", base + "_train/kmeans?async=true", dict(data, parameters={"centroids": 2}), "owner")
    path = base + "tasks/" + job["task_id"]
    for _ in range(100):
        task = call("GET", path, user="owner")
        if task["state"] == "COMPLETED":
            break
        if task["state"] == "FAILED":
            raise AssertionError(task.get("error"))
        time.sleep(.2)
    else:
        raise AssertionError("training timed out")
    if worker is not None and task["worker_node"] != [worker]:
        raise AssertionError(("wrong training worker", worker, task["worker_node"]))
    trained = path, task["model_id"], data
    check_trained(call, trained)
    return trained


def check_trained(call, trained):
    path, mid, data = trained
    base = "_plugins/_ml/"
    for user in ("owner", "peer", "other"):
        if call("GET", path, user=user)["model_id"] != mid:
            raise AssertionError((user, "training task"))
        model = call("GET", base + "models/" + mid, user=user)
        if model["model_state"] != "TRAINED" or "model_content" in model:
            raise AssertionError((user, "training metadata"))
        # Stock 3.9 allows any user granted the prediction action to use these ungrouped results.
        result = call("POST", base + "_predict/kmeans/" + mid, data, user)
        if len(result["prediction_result"]["rows"]) != 4:
            raise AssertionError((user, "training prediction"))


def chains(call, mid, aid):
    def infer(src, dest, field="lower", **options):
        return {"ml_inference": {"model_id": mid, "input_map": [{"question": src}],
                                 "output_map": [{dest: field}], **options}}

    path = "$.inference_results[0].output[0].dataAsMap.lower"
    steps = [infer("label", "normalized"), infer("normalized", "item.value", path, full_response_path=True)]
    docs = [{"_source": {"label": label}} for label in ("RED", "BLUE")]
    rows = call("POST", "_ingest/pipeline/_simulate", {"pipeline": {"processors": steps}, "docs": docs})["docs"]
    expected = [{"label": s, "normalized": s.lower(), "item": {"value": s.lower()}} for s in ("RED", "BLUE")]
    if [row.get("doc", {}).get("_source") for row in rows] != expected:
        raise AssertionError(("chained ingest", rows))

    # Preserve the agent context and the filtered source through both inference stages.
    pipeline = {
        "request_processors": [{"agentic_query_translator": {"agent_id": aid}},
                               infer("query.term.label.value", "query.term.label.value")],
        "response_processors": [infer("label", "normalized", one_to_one=True),
                                infer("normalized", "copy", path, full_response_path=True, one_to_one=True),
                                {"agentic_context": {"dsl_query": True}}],
    }
    call("PUT", "_search/pipeline/chained", pipeline)
    for label in ("BLUE", "RED"):
        result = call("POST", "items/_search?search_pipeline=chained",
                      {"query": {"agentic": {"query_text": label}}, "_source": ["label"]})
        hits = [hit["_source"] for hit in result["hits"]["hits"]]
        if hits != [{"label": label.lower(), "normalized": label.lower(), "copy": label.lower()}]:
            raise AssertionError(("chained source", result))
        if json.loads(result["ext"]["dsl_query"]) != {"query": {"term": {"label": label}}}:
            raise AssertionError(("chained context", result))
    call("PUT", "ranked", {"mappings": {"properties": {"audience": {"type": "keyword"}}}})
    for score in (1, 9, 4):
        doc = {"label": f"rank-{score}", "extra": "hidden", "audience": "other" if score == 9 else "peer"}
        call("PUT", f"ranked/_doc/{score}?refresh=true", doc, status=201)
    api = "_plugins/_security/api/"
    perm = {"index_patterns": ["ranked"], "allowed_actions": ["read"], "fls": ["label", "audience"],
            "dls": json.dumps({"term": {"audience": "peer"}})}
    call("PUT", api + "roles/ranked", {"index_permissions": [perm]}, status=201)
    call("PUT", api + "rolesmapping/ranked", {"users": ["peer"]}, status=201)
    rerank = {"rerank": {"by_field": {"target_field": "priority", "remove_target_field": True}}}
    processors = [infer("label", "priority", "priority", one_to_one=True), rerank]
    call("PUT", "_search/pipeline/ranked", {"request_processors": [pipeline["request_processors"][0]],
         "response_processors": [*processors, pipeline["response_processors"][-1]]})
    result = call("POST", "ranked/_search?search_pipeline=ranked", {"query": {"agentic": {"query_text": "everything"}}})
    if json.loads(result["ext"]["dsl_query"]) != {"query": {"match_all": {}}}:
        raise AssertionError(("ranked context", result))
    if [(h["_id"], h["_score"]) for h in result["hits"]["hits"]] != [("9", 9), ("4", 4), ("1", 1)]:
        raise AssertionError(("ranked order", result))
    call("GET", "_plugins/_ml/models/" + mid, user="peer")
    call("GET", "_plugins/_ml/models/" + mid, user="other", status=403)
    call("PUT", "_search/pipeline/visible", {"response_processors": processors})
    result = call("POST", "ranked/_search?search_pipeline=visible", {"query": {"match_all": {}}}, "peer")
    hits = [(h["_id"], h["_score"], h["_source"]) for h in result["hits"]["hits"]]
    if hits != [(str(n), n, {"label": f"rank-{n}", "audience": "peer"}) for n in (4, 1)]:
        raise AssertionError(("restricted reranking", result))
    print("Verified chained ingest, translation, inference, context and restricted reranking", flush=True)


def inference(call, mid):
    def mapping(src, dest):
        return {"ml_inference": {"model_id": mid, "input_map": [{"question": src}], "output_map": [{dest: "lower"}]}}

    simulate = {"pipeline": {"processors": [mapping("label", "normalized")]},
                "docs": [{"_source": {"label": "RED"}}, {"_source": {"label": "BLUE", "normalized": "keep"}}]}
    results = call("POST", "_ingest/pipeline/_simulate", simulate)["docs"]
    if [r["doc"]["_source"]["normalized"] for r in results] != ["red", "keep"]:
        raise AssertionError(("ingest inference", results))
    pool = mapping("label", "pooled")
    pool["ml_inference"]["output_map"] = [{"mean": "vectors.meanPooling()", "max": "vectors.maxPooling()"}]
    pooled = call("POST", "_ingest/pipeline/_simulate",
                  {"pipeline": {"processors": [pool]}, "docs": [{"_source": {"label": "RED"}}]})["docs"]
    if pooled[0].get("doc", {}).get("_source") != {"label": "RED", "mean": [2, -2], "max": [3, -1]}:
        raise AssertionError(("pooling", pooled))
    request = mapping("query.term.label.value", "query.term.label.value")
    response = mapping("label", "normalized")
    response["ml_inference"]["one_to_one"] = True
    call("PUT", "_search/pipeline/infer", {"request_processors": [request], "response_processors": [response]})
    result = call("POST", "items/_search?search_pipeline=infer", {"query": {"term": {"label": "BLUE"}}})
    if [hit["_source"] for hit in result["hits"]["hits"]] != [{"label": "blue", "extra": 42, "normalized": "blue"}]:
        raise AssertionError(("request and response inference", result))
    extra = mapping("$._request.ext.ml_inference.prompt", "ext.ml_inference.summary")
    call("PUT", "_search/pipeline/summary", {"response_processors": [extra]})
    result = call("POST", "items/_search?search_pipeline=summary",
                  {"query": {"match_all": {}}, "ext": {"ml_inference": {"prompt": "BLUE"}}})
    if result.get("ext", {}).get("ml_inference") != {"summary": "blue"}:
        raise AssertionError(("response extension", result))
    if len(result["hits"]["hits"]) != 2 or any("ext" in hit["_source"] for hit in result["hits"]["hits"]):
        raise AssertionError(("extension leaked into hits", result))
    nested = mapping("item.label", "item.normalized")
    nested["ml_inference"]["override"] = True
    runs = call("POST", "_ingest/pipeline/_simulate", {
        "pipeline": {"processors": [nested]},
        "docs": [{"_source": {"item": {"label": "RED", "normalized": "old"}}}]
    })["docs"]
    if runs[0].get("doc", {}).get("_source") != {"item": {"label": "RED", "normalized": "red"}}:
        raise AssertionError(("nested override", runs))
    combined = {"ml_inference": {"model_id": mid,
                                 "input_map": [{"question": "item.label"}, {"question": "title"}],
                                 "output_map": [{"color": "lower"}, {"name": "lower"}]}}
    runs = call("POST", "_ingest/pipeline/_simulate", {
        "pipeline": {"processors": [combined]},
        "docs": [{"_source": {"item": {"label": "RED"}, "title": "BLUE"}}]
    })["docs"]
    if runs[0].get("doc", {}).get("_source") != {"item": {"label": "RED"}, "title": "BLUE", "color": "red", "name": "blue"}:
        raise AssertionError(("two input maps", runs))
    request["ml_inference"]["optional_input_map"] = [{"unused": "query.term.label.absent"}]
    response["ml_inference"]["optional_input_map"] = [{"absent": "optional"}]
    response["ml_inference"]["optional_output_map"] = [{"skip": "missing"}]
    response["ml_inference"]["output_map"] = [{"enriched.normalized": "lower"}]
    call("PUT", "_search/pipeline/strict", {"request_processors": [request], "response_processors": [response]})
    failure = call("POST", "items/_search?search_pipeline=strict", {"query": {"term": {"label": "RED"}}}, status=500)
    if "model inference output cannot find field name: missing" not in failure["error"]["reason"]:
        raise AssertionError(("missing output failure", failure))
    response["ml_inference"]["ignore_missing"] = True
    call("PUT", "_search/pipeline/optional", {"request_processors": [request], "response_processors": [response]})
    result = call("POST", "items/_search?search_pipeline=optional", {"query": {"term": {"label": "RED"}}})
    fallback = {"lower": "red", "vectors": [[1, -3], [3, -1]], "response": json.dumps({"query": {"term": {"label": "red"}}})}
    expected = {"label": "red", "extra": 42, "enriched.normalized": "red", "skip": fallback}
    if [hit["_source"] for hit in result["hits"]["hits"]] != [expected]:
        raise AssertionError(("optional inference", result))


if __name__ == "__main__":
    stock_windows = exercise(True, 19340)
    exercise(False, 19341, stock_windows)
