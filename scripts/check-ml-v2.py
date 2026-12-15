#!/usr/bin/env python3
"""Reopen V2 text, model and tool history across replacement and rollback, with a loopback provider."""
from concurrent.futures import ThreadPoolExecutor
import hashlib
import http.server
import json
from pathlib import Path
import runpy
import secrets
import tempfile
import threading
import time

ml = runpy.run_path(str(Path(__file__).with_name("bench-neural-plugin.py")))["cn"].ml
base = "/_plugins/_ml/"
provider = "openai/v1/chat/completions"


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/tiny-sparse.zip":
            self.send_response(200)
            self.send_header("Content-Length", str(len(self.server.sparse)))
            self.end_headers()
            self.wfile.write(self.server.sparse)
            return
        self.server.memory_attempts.append((self.command, self.path))
        raw = self.rfile.read(int(self.headers.get("Content-Length", "0")))
        auth = self.headers.get("Authorization", "")
        allowed = not auth
        if getattr(self.server, "signed", False):
            event = {"method": self.command, "path": self.path, "headers": dict(self.headers), "body": raw.decode()}
            digest = hashlib.sha256(raw).hexdigest()
            allowed = ("Credential=AKIDEXAMPLE/" in auth and "/us-east-1/aoss/aws4_request" in auth
                       and self.headers.get("X-Amz-Content-Sha256", digest) == digest
                       and ml.remote_check.sigv4_ok(event))
        if not self.path.startswith(base+"memory_containers/") or not allowed:
            self.send_error(403)
            return
        body = json.loads(raw) if raw else None
        self.server.calls.append((self.command, self.path, body))
        status, result = self.server.node.call(self.command, self.path, body)
        data = json.dumps(result).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_PUT(self):
        return self.do_GET()

    def do_POST(self):
        if self.path.startswith("/media/"):
            self.server.requests.append(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
            text = {"text": "Media accepted"}
            if self.path == "/media/bedrock":
                result = {"output": {"message": {"role": "assistant", "content": [text]}}, "stopReason": "end_turn"}
                result["usage"] = {"inputTokens": "7", "outputTokens": 2, "cacheReadInputTokens": 3, "cacheWriteInputTokens": 1}
                if getattr(self.server, "decision", None):
                    result["decision"] = self.server.decision.pop(0)
            else:
                result = {"candidates": [{"content": {"role": "model", "parts": [text]}, "finishReason": "STOP"}]}
            data = json.dumps(result).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
            return
        if self.path == "/pairs":
            self.server.pair_prompts.append(json.loads(self.rfile.read(int(self.headers["Content-Length"])))["prompt"])
            data = json.dumps({"response": json.dumps({"final_answer": "saved answer"})}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
            return
        if self.path == "/insight":
            prompt = json.loads(self.rfile.read(int(self.headers["Content-Length"])))["prompt"]
            self.server.insight_calls.append(prompt)
            if "logs-overlap" in prompt and not self.server.waiting.is_set():
                self.server.waiting.set()
                if not self.server.release.wait(25):
                    raise AssertionError("overlap test timed out")
            response = "message: Event text" if "Fields to describe" in prompt else (
                '<RCA_analysis>{"is_log_index":true,"log_message_field":"message","trace_id_field":null}</RCA_analysis>')
            data = json.dumps({"response": response}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
            return
        if self.path == "/summary":
            self.server.summaries.append(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
            data = json.dumps({"summary": "fruit"}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
            return
        if self.path in ("/facts", "/embed", "/v1/chat/completions"):
            payload = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            if self.path == "/embed":
                self.server.embeddings.append(payload["input"])
                result = {"data": [{"index": i, "object": "embedding", "embedding": [0.8, 0.6]}
                                   for i, _ in enumerate(payload["input"])]}
            else:
                prompt = payload["prompt"]
                self.server.prompts.append(payload)
                if prompt.startswith("Summarize"):
                    text = "user likes fruit"
                elif prompt.startswith("Analyze the following conversation"):
                    text = json.dumps({"facts": ["Likes apples"]})
                else:
                    prior = json.loads(prompt.split("```json\n")[1].split("\n```")[0])["old_memory"][0]
                    text = json.dumps({"memory_decision": [{"memory_id": prior["id"], "old_memory": prior["text"],
                                       "event": self.server.event, "text": "Likes pears"}]})
                result = {"choices": [{"message": {"content": text}}]}
            data = json.dumps(result).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
            return
        if self.path != "/":
            return self.do_GET()
        self.server.requests.append(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
        if self.headers.get("Authorization") != "Bearer test-only":
            self.send_error(403)
            return
        tool = self.server.ask
        self.server.ask = False
        message = {"role": "assistant", "content": "Hello test"}
        if tool:
            message.update(content=None, tool_calls=[{"id": "c1", "type": "function",
                            "function": {"name": "ListIndexTool", "arguments": "{}"}}])
            if getattr(self.server, "multiple", False):
                message["tool_calls"].append(dict(message["tool_calls"][0], id="c2"))
        decision = getattr(self.server, "decision", None)
        if isinstance(decision, list):
            decision = decision.pop(0)
        usage = getattr(self.server, "usage", {"prompt_tokens": 1 if tool else 8, "completion_tokens": 2,
                                               "total_tokens": 3 if tool else 10})
        data = json.dumps({**({"decision": decision} if decision else {}), "choices": [{"message": message, "finish_reason": "tool_calls" if tool else "stop"}],
                           "usage": usage}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def register(n, url, stage, kind="agentic_memory", legacy=False, options=None):
    cid = n.ok("POST", base+"memory_containers/_create", {"name": f"v2-{stage}"})["memory_container_id"]
    public = {"model_provider": provider, "model_id": f"mock-{stage}"}
    model = dict(public, credential={"openai_api_key": "placeholder"}, model_parameters={"temperature": 0.1})
    memory = {"type": kind, "memory_container_id": cid}
    body = {"name": "v2", "type": "conversational" if legacy else "conversational_v2", "memory": memory, "model": model,
            "tools": [{"type": "ListIndexTool"}]}
    if options:
        body.update(options)
    aid = n.ok("POST", base+"agents/_register", body)["agent_id"]
    path = base+"agents/"+aid
    agent = n.ok("GET", path)
    if agent["model"] != public or agent["memory"] != memory or "placeholder" in json.dumps(agent):
        raise AssertionError("unexpected agent metadata")
    mid = agent["llm"]["model_id"]
    model_path = base+"models/"+mid
    connector = n.ok("GET", model_path)["connector"]
    if "credential" in connector or "placeholder" in json.dumps(connector):
        raise AssertionError("credential in model response")
    connector["actions"][0]["url"] = url
    connector["credential"] = {"openai_api_key": "test-only"}
    n.ok("PUT", model_path, {"connector": connector})
    return path, model_path, cid


def turn(n, srv, url, agent, session=None, remote=False, legacy=False, signed=False):
    path, model_path, cid = agent
    connector = n.ok("GET", model_path)["connector"]
    if [a["url"] for a in connector["actions"]] != [url] or "credential" in connector:
        raise AssertionError("expected only the local provider")
    srv.ask = session is None
    srv.requests.clear()
    request = {"input": "hello"} if not session else {
        "input": [{"type": "text", "text": "next"}], "parameters": {"memory_id": session}}
    if legacy:
        request.pop("input")
        request.setdefault("parameters", {})["question"] = "next" if session else "hello"
    srv.calls.clear()
    if remote:
        request.setdefault("parameters", {})["memory_configuration"] = {"endpoint": url.rstrip("/"), "user_id": "client"}
    if signed:
        request["parameters"]["memory_configuration"].update(region="us-east-1", credential=ml.remote_check.AWS)
    srv.signed = signed
    try:
        reply = n.ok("POST", path+"/_execute", request)
    finally:
        srv.signed = False
    sid = reply["inference_results"][0]["output"][0]["result"] if legacy else reply.pop("memory_id")
    usage = {"inputTokens": 8, "outputTokens": 2, "totalTokens": 10} if session else {
        "inputTokens": 9, "outputTokens": 4, "totalTokens": 13}
    if not sid or (session and sid != session):
        raise AssertionError((session, sid))
    if legacy:
        if reply != {"inference_results": [{"output": [{"name": "memory_id", "result": sid},
                         {"name": "response", "dataAsMap": {"additional_info": {}, "response": "Hello test"}}]}]}:
            raise AssertionError(reply)
    elif reply != {
            "message": {"role": "assistant", "content": [{"text": "Hello test"}]},
            "stop_reason": "end_turn", "metrics": {"total_usage": usage}}:
        raise AssertionError((reply, session, sid))
    if len(srv.requests) != (1 if session else 2):
        raise AssertionError("unexpected provider calls")
    payload = srv.requests[-1]
    messages = payload["messages"]
    def text(msg):
        content = msg["content"]
        return content if isinstance(content, str) else content[0]["text"]

    if (text(messages[1]) != "hello" or messages[2]["tool_calls"][0]["id"] != "c1"
            or messages[3]["tool_call_id"] != "c1" or "health,status,index" not in text(messages[3])
            or payload["temperature"] != 0.1 or payload["tools"][0]["function"]["name"] != "ListIndexTool"):
        raise AssertionError(payload)
    if session and (messages[-2]["content"][0]["text"] != "Hello test" or text(messages[-1]) != "next"):
        raise AssertionError(messages)
    query = {"query": {"term": {"session_id": sid}}, "sort": [{"message_id": "asc"}]}
    path = base+"memory_containers/"+cid+"/memories/working/_search"
    docs = [h["_source"] for h in n.ok("POST", path, query)["hits"]["hits"]]
    if [d["message_id"] for d in docs] != list(range(len(messages))):
        raise AssertionError([d["message_id"] for d in docs])
    if [d["structured_data_blob"]["message"]["role"] for d in docs] != [m["role"] for m in messages[1:]]+["assistant"]:
        raise AssertionError("stored roles differ")
    if remote:
        root = base+"memory_containers/"+cid+"/memories"
        terms = [{"term": {"namespace.session_id": sid}}, {"term": {"metadata.type": "structured_message"}}]
        expected = [] if session else [("POST", root+"/sessions", {"summary": "hello"} if legacy else {})]
        for size, order in [(10000, "asc"), (1, "desc")]:
            expected.append(("GET", root+"/working/_search",
                             {"query": {"bool": {"must": terms}}, "sort": [{"message_id": order}], "size": size}))
        # Stock can submit writes in parallel. Sequence numbers determine replay order.
        offset = len(expected)
        for doc in docs[-2 if session else -4:]:
            msg = doc["structured_data_blob"]["message"]
            expected.append(("POST", root, {"memory_container_id": cid, "message_id": doc["message_id"],
                             "namespace": {"session_id": sid, "user_id": "client"}, "infer": False,
                             "metadata": {"type": "structured_message", "role": msg["role"]},
                             "structured_data_blob": {"message": msg}}))
        actual = srv.calls[:offset]+sorted(srv.calls[offset:], key=lambda call: call[2]["message_id"])
        if actual != expected:
            raise AssertionError((actual, expected))
    elif srv.calls:
        raise AssertionError("local agent used remote memory")
    return sid


def registrations(n, stage, cid):
    """Inspect generated connector templates only. No predictions are made with these endpoints."""
    variants = {
        "bedrock/converse": {"access_key": "placeholder", "secret_key": "placeholder"},
        "gemini/v1beta/generatecontent": {"gemini_api_key": "placeholder"},
        provider: {"openai_api_key": "placeholder"},
    }
    results = []
    for i, (kind, credential) in enumerate(variants.items()):
        public = {"model_provider": kind, "model_id": f"registration-{i}"}
        options = {"top_p": 0.8} if i < 2 else {"reasoning_effort": "low"}
        model = dict(public, credential=credential, model_parameters=options)
        memory = {"type": "agentic_memory", "memory_container_id": cid}
        body = {"name": f"agent-{stage}-{i}", "type": "conversational_v2", "memory": memory, "model": model}
        aid = n.ok("POST", base+"agents/_register", body)["agent_id"]
        agent = n.ok("GET", base+"agents/"+aid)
        stored = n.ok("GET", base+"models/"+agent["llm"]["model_id"])
        if agent["model"] != public or "placeholder" in json.dumps([agent, stored]):
            raise AssertionError("unsafe agent or connector metadata")
        results.append((agent["parameters"], agent["llm"]["parameters"], stored["connector"]))
    return results


def rejected_turn(n, srv, path, cid, sid, part):
    query = {"query": {"term": {"session_id": sid}}, "sort": [{"message_id": "asc"}]}

    def history():
        docs = n.ok("POST", base+"memory_containers/"+cid+"/memories/working/_search", query)
        return [(hit["_id"], hit["_source"]) for hit in docs["hits"]["hits"]]

    before = history()
    srv.requests.clear()
    params = {"memory_id": sid}
    code, result = n.call("POST", path+"/_execute", {"input": [part], "parameters": params})
    n.ok("POST", "/_refresh")
    if code != 400 or srv.requests or not before or history() != before:
        raise AssertionError(("rejected turn touched a conversation", code, result, srv.requests))
    srv.ask = False
    result = n.ok("POST", path+"/_execute", {"input": "continue", "parameters": params})
    if len(srv.requests) != 1 or result["memory_id"] != sid:
        raise AssertionError(("session failed to resume", result, srv.requests))


def media(n, srv, url, stage, reference, runs):
    for path, sid in runs:
        srv.requests.clear()
        answer = n.ok("POST", path+"/_execute", {"input": "continue", "parameters": {"memory_id": sid}})
        if answer["memory_id"] != sid or srv.requests[0]["messages"][0] != reference["bedrock"]["messages"][0]:
            raise AssertionError((answer, srv.requests))
    if stage == 2:
        return
    for label, kind, creds in (
            ("bedrock", "bedrock/converse", {"access_key": "placeholder", "secret_key": "placeholder"}),
            ("gemini", "gemini/v1beta/generatecontent", {"gemini_api_key": "placeholder"}),
            ("openai", provider, {"openai_api_key": "placeholder"})):
        cid = n.ok("POST", base+"memory_containers/_create", {"name": f"media-{label}-{stage}"})["memory_container_id"]
        model = {"model_provider": kind, "model_id": f"media-{label}-{stage}", "credential": creds}
        body = {"name": f"media-{label}", "type": "conversational_v2", "model": model,
                "memory": {"type": "agentic_memory", "memory_container_id": cid}}
        if label == "bedrock":
            body["tools"] = [{"type": "ListIndexTool"}]
        path = base+"agents/"+n.ok("POST", base+"agents/_register", body)["agent_id"]
        model_path = base+"models/"+n.ok("GET", path)["llm"]["model_id"]
        connector = n.ok("GET", model_path)["connector"]
        connector["actions"][0]["url"] = url+"media/"+label
        connector["credential"] = creds
        n.ok("PUT", model_path, {"connector": connector})
        content = [{"type": t, "source": {"format": fmt, "type": src, "data": data}}
                   for t, fmt in (("video", "mp4"), ("document", "pdf"))
                   for src, data in (("base64", "YWJj"), ("url", "s3://example/file"))]
        for parts in ([content[:1], content[2:3]] if label == "openai" else [content]):
            srv.requests.clear()
            code, result = n.call("POST", path+"/_execute", {"input": [{"role": "user", "content": parts}]})
            if label == "openai":
                expected = parts[0]["type"].capitalize()+" content is not supported in OpenAI Chat Completions API. "
                if code != 400 or result["error"]["details"] != expected or srv.requests:
                    raise AssertionError((label, code, result, srv.requests))
                continue
            if len(srv.requests) != 1:
                raise AssertionError((label, code, result, srv.requests))
            if stage == 0:
                reference[label] = srv.requests[0]
            elif srv.requests[0] != reference[label]:
                raise AssertionError((label, reference[label], srv.requests[0]))
            if label == "gemini" and stage == 0:
                if code != 500 or "parseToUnifiedMessage is not yet supported" not in str(result):
                    raise AssertionError(result)
                continue
            if code != 200 or result["message"] != {"role": "assistant", "content": [{"text": "Media accepted"}]}:
                raise AssertionError((label, code, result))
            if label == "bedrock" and result["metrics"]["total_usage"] != {
                    "inputTokens": 7, "outputTokens": 2, "totalTokens": 9, "cacheReadInputTokens": 3, "cacheCreationInputTokens": 1}:
                raise AssertionError(result)
            query = {"query": {"term": {"session_id": result["memory_id"]}}, "sort": [{"message_id": "asc"}]}
            docs = n.ok("POST", base+"memory_containers/"+cid+"/memories/working/_search", query)["hits"]["hits"]
            expected = [{"type": p["type"].upper(), p["type"]: dict(p["source"], type=p["source"]["type"].upper())}
                        for p in parts]
            if docs[0]["_source"]["structured_data_blob"]["message"] != {"role": "user", "content": expected}:
                raise AssertionError(docs)
            if label == "bedrock":
                runs.append((path, result["memory_id"]))
                if stage == 1:
                    rejected_turn(n, srv, path, cid, result["memory_id"], {"type": "video", "source": {
                        "format": "mp4", "type": "url", "data": "https://example.invalid/file"}})
        if label == "bedrock":
            filtered_bedrock(n, srv, path)
        for t in ("document", "video"):
            srv.requests.clear()
            invalid = [{"type": t}, {"type": t, "source": {"type": "url", "data": "x"}},
                       {"type": t, "source": {"format": "txt", "type": "invalid", "data": "x"}}]
            if label == "bedrock":
                invalid.append({"type": t, "source": {"format": "txt", "type": "url", "data": "https://example.invalid/"}})
            for part in invalid:
                code, result = n.call("POST", path+"/_execute", {"input": [part]})
                if code != 400 or srv.requests:
                    raise AssertionError((label, part, code, result, srv.requests))
    print("V2 video and document checks", stage, flush=True)


def filtered_bedrock(n, srv, path):
    decision = {"stop_reason": "tool_use", "tool_calls": [{"tool_name": "ListIndexTool", "id": "a", "input": {}}]}
    srv.requests.clear()
    srv.decision = [decision, {"stop_reason": "end_turn"}]
    try:
        params = {"_llm_interface": "bedrock/converse/deepseek_r1", "llm_response_filter": "$.decision", "max_iteration": 2}
        result = n.ok("POST", path+"/_execute", {"input": "hi", "parameters": params})
        if result["stop_reason"] != "end_turn" or len(srv.requests) != 2:
            raise AssertionError(result)
        messages = srv.requests[-1]["messages"]
        tool = json.loads(messages[-1]["content"][0]["text"])
        if (len(messages) != 3 or messages[-1]["role"] != "user" or tool["tool_call_id"] != "a"
                or "health,status,index" not in tool["tool_result"]["text"]):
            raise AssertionError(messages)
    finally:
        srv.decision = None


def filtered(n, srv, path):
    interface = "bedrock/converse/deepseek_r1"
    try:
        for key, status, detail in (
                ("$.decision", 200, None), ("$.absent", 500, "No results for path: $['absent']"),
                ("$.choices[0].message", 500, "No results for path: $['stop_reason']"),
                ("$.usage.total_tokens", 400, "Unsupported response type")):
            srv.ask = False
            srv.requests.clear()
            srv.decision = {"stop_reason": "end_turn"}
            params = {"_llm_interface": interface, "llm_response_filter": key}
            code, result = n.call("POST", path+"/_execute", {"input": "hi", "parameters": params})
            if code != status or len(srv.requests) != 1:
                raise AssertionError((key, code, result, len(srv.requests)))
            if detail is not None and result["error"]["details"] != detail:
                raise AssertionError((key, result))
            if code == 200 and result["message"]["content"] != [{"text": "Hello test"}]:
                raise AssertionError(result)
        decision = {"stop_reason": "tool_use", "tool_calls": [{"tool_name": "ListIndexTool", "id": "a", "input": {}}]}
        for payload in (decision, json.dumps(decision)):
            srv.requests.clear()
            srv.decision = payload
            params = {"_llm_interface": interface, "llm_response_filter": "$.decision", "max_iteration": 1}
            result = n.ok("POST", path+"/_execute", {"input": "hi", "parameters": params})
            if (result["stop_reason"] != "max_iterations" or len(srv.requests) != 1
                    or result["message"] != {"role": "assistant", "content": [{"text": "Hello test"}]}):
                raise AssertionError(result)
        srv.requests.clear()
        srv.decision = [decision, {"stop_reason": "end_turn"}]
        params = {"_llm_interface": interface, "llm_response_filter": "$.decision", "max_iteration": 2}
        result = n.ok("POST", path+"/_execute", {"input": "hi", "parameters": params})
        if result["stop_reason"] != "end_turn" or len(srv.requests) != 2:
            raise AssertionError(result)
        messages = srv.requests[-1]["messages"]
        if len(messages) != 3 or messages[-1] != {"role": "assistant", "content": [{"type": "text", "text": "Hello test"}]}:
            raise AssertionError(messages)
        srv.decision = decision
        params["llm_response_exclude_path"] = json.dumps(["$.decision"])
        code, result = n.call("POST", path+"/_execute", {"input": "hi", "parameters": params})
        if code != 500 or "No results for path" not in str(result):
            raise AssertionError((code, result))
    finally:
        srv.decision = None


def limits(n, srv, agent, sid, stage):
    path, _, cid = agent
    image = {"type": "image", "source": {"format": "png", "type": "base64", "data": "YWJj"}}
    link = {"type": "image", "source": {"format": "png", "type": "url", "data": "https://example.invalid/image.png"}}
    srv.ask = True
    srv.requests.clear()
    result = n.ok("POST", path+"/_execute", {"input": [{"role": "user", "content": [image, link]}],
                                            "memory_id": sid, "parameters": {"max_iteration": 1}})
    if result["stop_reason"] != "max_iterations" or result["memory_id"] == sid or len(srv.requests) != 1:
        raise AssertionError(result)
    messages = srv.requests[0]["messages"]
    if len(messages) != 2 or messages[-1]["content"] != [
            {"type": "image_url", "image_url": {"url": "data:image/png;base64,YWJj"}},
            {"type": "image_url", "image_url": {"url": link["source"]["data"]}}]:
        raise AssertionError(messages)
    query = {"query": {"term": {"session_id": result["memory_id"]}}, "sort": [{"message_id": "asc"}]}
    docs = n.ok("POST", base+"memory_containers/"+cid+"/memories/working/_search", query)["hits"]["hits"]
    part = docs[0]["_source"]["structured_data_blob"]["message"]["content"][0]
    if part != {"type": "IMAGE", "image": {"type": "BASE64", "format": "png", "data": "YWJj"}}:
        raise AssertionError(part)
    for invalid in ({"text": "bad"}, [{"text": "bad"}], [{"type": "image"}]):
        if n.call("POST", path+"/_execute", {"input": invalid})[0] != 400:
            raise AssertionError(invalid)
    if len(srv.requests) != 1:
        raise AssertionError("unexpected extra provider requests")


    if stage == 1:
        rejected_turn(n, srv, path, cid, result["memory_id"], {"type": "document", "source": {
            "format": "pdf", "type": "base64", "data": "YWJj"}})
        # A provider must not receive a tool call without its matching response.
        n.ok("POST", path+"/_execute", {"input": "resume", "parameters": {"memory_id": result["memory_id"]}})
        if any("tool_calls" in msg for msg in srv.requests[-1]["messages"]):
            raise AssertionError("unanswered tool call in history")
        connector = n.ok("GET", agent[1])["connector"]
        connector["credential"] = {"openai_api_key": "test-only"}
        code, answer = n.call("PUT", agent[1], {"connector": connector})
        if code != 409 or "Undeploy" not in str(answer):
            raise AssertionError((code, answer))


def multiple(n, srv, path):
    srv.ask = srv.multiple = True
    srv.requests.clear()
    try:
        result = n.ok("POST", path+"/_execute", {"input": "list twice"})
        transport = srv.requests[-1]["messages"]
        if result["stop_reason"] != "end_turn" or [m["tool_call_id"] for m in transport if m["role"] == "tool"] != ["c1", "c2"]:
            raise AssertionError((result, transport))
    finally:
        srv.multiple = False


def fact_container(n, url, stage):
    models = {}
    for name, template in (("facts", '{"system":"${parameters.system_prompt}","prompt":"${parameters.user_prompt}"}'),
                           ("embed", '{"input":${parameters.input}}')):
        _, path, _ = register(n, url, f"{name}-{stage}")
        connector = n.ok("GET", path)["connector"]
        action = {"action_type": "PREDICT", "method": "POST", "url": url+name, "request_body": template}
        if name == "facts" and stage == 0:
            action.update(url=url+"v1/chat/completions", supports_structured_output=True)
        if name == "embed":
            action.update(pre_process_function="connector.pre_process.openai.embedding",
                          post_process_function="connector.post_process.openai.embedding")
        connector.update(actions=[action], credential={"openai_api_key": "test-only"})
        n.ok("PUT", path, {"connector": connector})
        models[name] = path.rsplit("/", 1)[1]
    config = {"index_prefix": f"facts{stage}", "llm_id": models["facts"], "embedding_model_id": models["embed"],
              "embedding_model_type": "TEXT_EMBEDDING", "embedding_dimension": 2,
              "parameters": {"llm_result_path": "$.choices[0].message.content", "session": {"max_summary_size": "7"}},
              "strategies": [{"type": "SEMANTIC", "namespace": ["user_id"]}]}
    result = n.ok("POST", base+"memory_containers/_create", {"name": "facts", "configuration": config})
    return base+"memory_containers/"+result["memory_container_id"], models


def facts(n, srv, url, container, step):
    path, models = container
    config = n.ok("GET", path)["configuration"]
    structured = config["index_prefix"] == "facts0"
    for name, mid in models.items():
        model = n.ok("GET", base+"models/"+mid)
        endpoint = "v1/chat/completions" if structured and name == "facts" else name
        if [act["url"] for act in model["connector"]["actions"]] != [url+endpoint]:
            raise AssertionError("expected local memory models")
    strategy = config["strategies"][0]
    if not strategy["id"] or not strategy["enabled"] or config["max_infer_size"] != 5:
        raise AssertionError(config)
    if step == 0:
        for flag in (False, True):
            patch = {"strategies": [{"id": strategy["id"], "enabled": flag}]}
            n.ok("PUT", path, {"configuration": patch})
            if n.ok("GET", path)["configuration"]["strategies"] != [dict(strategy, enabled=flag)]:
                raise AssertionError("strategy update lost existing fields")
        patch = {"embedding_model_id": models["embed"], "embedding_model_type": "TEXT_EMBEDDING", "embedding_dimension": 3}
        if n.call("PUT", path, {"configuration": patch})[0] != 400:
            raise AssertionError("changed shared embedding dimensions")
    srv.event = ["ADD", "UPDATE", "DELETE"][step]
    srv.prompts, srv.embeddings = [], []
    msg = {"messages": [{"role": "user", "content": [{"text": "I like apples"}]}], "namespace": {"user_id": "u"}}
    root = path+"/memories/"
    if step == 0:
        sid = n.ok("POST", root.rstrip("/"), dict(msg, infer=False))["session_id"]
        session = n.ok("GET", root+"sessions/"+sid)
        if session["summary"] != "user likes fruit" or "no more than 7 words" not in srv.prompts[0]["prompt"]:
            raise AssertionError(session)
        srv.prompts.clear()
    msg["namespace"]["session_id"] = "test-"+path.rsplit("/", 1)[1]
    n.ok("POST", root.rstrip("/"), dict(msg, infer=True))

    def read(kind):
        return n.ok("POST", root+kind+"/_search", {"query": {"match_all": {}}, "sort": [{"created_time": "asc"}]})["hits"]["hits"]

    deadline = time.monotonic()+45
    while True:
        events = [hit["_source"] for hit in read("history")]
        if len(events) >= step+1 or time.monotonic() > deadline:
            break
        time.sleep(0.3)
    if [event.get("action") for event in events] != ["ADD", "UPDATE", "DELETE"][:step+1]:
        raise AssertionError((events, srv.embeddings, len(srv.prompts)))
    docs = read("long-term")
    if len(srv.prompts) != (1 if step == 0 else 2) or srv.embeddings != [["Likes apples"]] * (2 if step == 0 else 1):
        raise AssertionError(("missing inference", len(srv.prompts), srv.embeddings))
    extraction = srv.prompts[0]
    inputs = json.loads(extraction["prompt"].split("```json\n")[1].split("\n```")[0])
    if structured:
        schema = {"type": "object", "properties": {"facts": {"type": "array", "items": {"type": "string"}}},
                  "required": ["facts"], "additionalProperties": False}
        expected = {"type": "json_schema", "json_schema": {"name": "facts_extraction", "strict": True, "schema": schema}}
        if extraction.get("response_format") != expected or len(inputs) != 1:
            raise AssertionError(("structured extraction", extraction.get("response_format"), len(inputs)))
    elif "response_format" in extraction or len(inputs) != 2:
        raise AssertionError("missing instruction for ordinary extraction")
    if any("response_format" in request for request in srv.prompts[1:]):
        raise AssertionError("fact schema used for a memory decision")
    if step == 2:
        if docs:
            raise AssertionError(docs)
        return
    doc = docs[0]["_source"]
    if (len(docs) != 1 or doc["memory"] != ["Likes apples", "Likes pears"][step]
            or doc["namespace"] != {"user_id": "u"} or doc["strategy_id"] != strategy["id"]
            or doc["memory_embedding"] != [0.8, 0.6] or any(e["memory_id"] != docs[0]["_id"] for e in events)):
        raise AssertionError((docs, events))
    if n.ok("GET", root+"long-term/"+docs[0]["_id"]).get("memory") != doc["memory"]:
        raise AssertionError("fact read differs")
    retrieval(n, root, docs[0])
    if step == 0:
        ranking(n, root, docs[0], config)
    history_id = read("history")[0]["_id"]
    if n.call("PUT", root+"history/"+history_id, {"memory": "edited"})[0] != 404:
        raise AssertionError("history should be immutable")
    if step and events[-1]["before"] != {"memory": "Likes apples"}:
        raise AssertionError(events)


def insight_claims(n, srv):
    """Overlap inference with another caller, then replace an expired claim."""
    import hashlib
    index = "logs-overlap"
    path = base+"insights/"+index+"/log_related_index_check"
    key = hashlib.sha256((index+"_LOG_RELATED_INDEX_CHECK").encode()).hexdigest()
    stored = "/.plugins-ml-index-insight-storage"
    n.ok("PUT", "/"+index, {"mappings": {"properties": {"message": {"type": "keyword"}}}})
    n.call("PUT", "/"+index+"/_doc/1?refresh=true", {"message": "sample event"})
    srv.waiting, srv.release = threading.Event(), threading.Event()
    with ThreadPoolExecutor(max_workers=1) as pool:
        first = pool.submit(n.call, "GET", path)
        try:
            if not srv.waiting.wait(15):
                raise AssertionError("insight model was not called")
            if n.call("GET", path)[0] != 429:
                raise AssertionError("overlapping insight was admitted")
            n.ok("POST", stored+"/_update/"+key+"?refresh=true", {"doc": {"last_updated_time": 1}})
            newer = n.ok("GET", path)
        finally:
            srv.release.set()
        if first.result()[0] != 429 or n.ok("GET", path) != newer:
            raise AssertionError("stale insight displaced a newer generation")
    n.ok("DELETE", "/"+index)
    n.ok("PUT", "/"+index, {"mappings": {"properties": {"message": {"type": "keyword"}}}})
    n.call("PUT", "/"+index+"/_doc/1?refresh=true", {"message": "replacement event"})
    n.ok("GET", path)
    if "replacement event" not in srv.insight_calls[-1]:
        raise AssertionError("recreated index reused a cached answer")


def insight_rollback(n, srv, url, stage, state):
    """Keep the config, agent, tool and cached insights on the original data path."""
    setting = "plugins.ml_commons.index_insight_feature_enabled"
    n.ok("PUT", "/_cluster/settings", {"persistent": {setting: True}})
    if not stage:
        n.ok("PUT", base+"index_insight_config", {"is_enable": True})
        _, path, _ = register(n, url, "insight", legacy=True)
        connector = n.ok("GET", path)["connector"]
        connector.update(actions=[{"method": "POST", "url": url+"insight", "action_type": "PREDICT",
                                   "request_body": '{"prompt":"${parameters.prompt}"}'}],
                         credential={"openai_api_key": "test-only"})
        n.ok("PUT", path, {"connector": connector})
        mid = path.rsplit("/", 1)[1]
        tool = {"type": "MLModelTool", "parameters": {"model_id": mid}}
        def flow(name, spec):
            body = {"name": name, "type": "flow", "tools": [spec]}
            return n.ok("POST", base+"agents/_register", body)["agent_id"]
        agent = flow("insight-model", tool)
        state.update(agent=agent, model=path, tool=flow("insight-tool", {"type": "IndexInsightTool"}), docs={})
        config = {"configuration": {"agent_id": agent}, "type": "agent"}
        code, doc = n.call("PUT", "/.plugins-ml-config/_doc/os_index_insight_agent?refresh=true&op_type=create", config)
        if code != 201:
            raise AssertionError(doc)
    if n.ok("GET", base+"index_insight_config") != {"is_enable": True}:
        raise AssertionError("missing index insight opt-in")
    model = n.ok("GET", state["model"])
    if [a["url"] for a in model["connector"]["actions"]] != [url+"insight"]:
        raise AssertionError("unexpected model target")
    if n.ok("GET", base+"config/os_index_insight_agent")["configuration"] != {"agent_id": state["agent"]}:
        raise AssertionError("agent configuration did not survive restart")
    srv.insight_calls = []
    for path, saved in state["docs"].items():
        if n.ok("GET", path) != saved:
            raise AssertionError(("cached insight changed", path))
    if srv.insight_calls:
        raise AssertionError("cached insight caused inference")
    if stage == 2:
        return
    index = f"logs-stage-{stage}"
    n.ok("PUT", "/"+index, {"settings": {"number_of_shards": 1}, "mappings": {"properties": {"message": {"type": "keyword"}}}})
    code, doc = n.call("PUT", f"/{index}/_doc/1?refresh=true", {"message": "sample event"})
    if code != 201:
        raise AssertionError(doc)
    for kind in ("statistical_data", "field_description", "log_related_index_check", "all"):
        path = base+f"insights/{index}/"+kind
        reply = n.ok("GET", path)
        row = reply["index_insight"]
        if row["status"] != "COMPLETED" or row["task_type"] != kind.upper() or row["index_name"] != index:
            raise AssertionError(reply)
        if kind == "field_description" and json.loads(row["content"]) != {"message": "Event text"}:
            raise AssertionError(reply)
        if kind == "log_related_index_check" and json.loads(row["content"])["log_message_field"] != "message":
            raise AssertionError(reply)
        if kind == "all" and any(label+":\n" not in row["content"] for label in
                                 ("STATISTICAL_DATA", "FIELD_DESCRIPTION", "LOG_RELATED_INDEX_CHECK")):
            raise AssertionError(reply)
        state["docs"][path] = reply
    request = {"parameters": {"indexName": index, "taskType": "FIELD_DESCRIPTION"}}
    reply = n.ok("POST", base+"agents/"+state["tool"]+"/_execute", request)
    text = reply["inference_results"][0]["output"][0]["result"]
    if json.loads(text) != state["docs"][base+f"insights/{index}/field_description"]["index_insight"]:
        raise AssertionError(text)
    if len(srv.insight_calls) != 2 or any(index not in prompt or "sample event" not in prompt for prompt in srv.insight_calls):
        raise AssertionError(srv.insight_calls)
    if stage == 1:
        insight_claims(n, srv)


def ranking(n, root, fact, config):
    """Run the same conflicting lexical and vector signals on both engines."""
    index = "/.plugins-ml-am-" + config["index_prefix"] + "-memory-long-term/_doc/"
    ids = []
    try:
        for key, text, vector in [("lex", "cider cider cider", [0.0, 1.0]), ("dense", "fruit", [0.6, 0.8])]:
            source = dict(fact["_source"], memory=text, memory_embedding=vector, namespace={"user_id": "rank"})
            status, result = n.call("PUT", index+key+"?pipeline=_none&refresh=true&op_type=create", source)
            if status != 201:
                raise AssertionError(result)
            ids.append(key)
        def search(kind, k, **weights):
            query = {"query": "cider", "k": k, "namespace": {"user_id": "rank"}, **weights}
            response = n.ok("POST", root+"long-term/_"+kind+"_search", query)
            hits = response["hits"]["hits"]
            return [hit["_id"] for hit in hits]
        lexical = search("hybrid", 3, bm25_weight=0.95, neural_weight=0.05)
        dense = search("hybrid", 3, bm25_weight=0.05, neural_weight=0.95)
        scoped = search("semantic", 1)
        # Stock applies the namespace after selecting the nearest semantic candidate.
        # The original fact is closer than either ranking fixture and must be withheld.
        if lexical != ["lex", "dense"] or dense != ["dense", "lex"] or scoped != []:
            raise AssertionError((lexical, dense, scoped))
    finally:
        for key in ids:
            n.ok("DELETE", index+key+"?refresh=true")


def retrieval(n, root, fact):
    expected = fact["_id"]
    for kind in ("semantic", "hybrid"):
        path = root+"long-term/_"+kind+"_search"
        query = {"query": fact["_source"]["memory"], "k": 1, "namespace": {"user_id": "u"},
                 "filter": {"ids": {"values": [expected]}}, "min_score": 0.01}
        if kind == "hybrid":
            query.update(bm25_weight=0.25, neural_weight=0.75)
        for method, patch, ids in [("POST", {}, [expected]), ("GET", {"namespace": {"user_id": "other"}}, []),
                                   ("POST", {"tags": {"project": "other"}}, []),
                                   ("POST", {"filter": {"match_none": {}}}, [])]:
            result = n.ok(method, path, dict(query, **patch))
            if result["_shards"]["failed"] or [h["_id"] for h in result["hits"]["hits"]] != ids:
                raise AssertionError((kind, patch, result))
        invalid = [{"query": " "}, {"k": 0}, {"k": 10001}]
        if kind == "hybrid":
            invalid.extend([{"bm25_weight": -1}, {"neural_weight": 0.2}])
        for patch in invalid:
            if n.call("POST", path, dict(query, **patch))[0] != 400:
                raise AssertionError(("invalid memory search", kind, patch))


def delete_scope(n):
    roots = []
    for name in ("first", "second"):
        cid = n.ok("POST", base+"memory_containers/_create", {"name": name})["memory_container_id"]
        root = base+"memory_containers/"+cid+"/memories"
        roots.append(root+"/working")
        for value in ("keep", "drop"):
            n.ok("POST", root, {"structured_data": {"name": value}, "namespace": {"user_id": value}})
        for kind in ("semantic", "hybrid"):
            path = root+"/long-term/_"+kind+"_search"
            code, error = n.call("POST", path, {"query": "apples"})
            if code != 400 or "embedding model" not in str(error):
                raise AssertionError((kind, code, error))
    n.ok("POST", "/_refresh")
    delete = roots[0]+"/_delete_by_query"
    if n.call("POST", delete, {})[0] != 400:
        raise AssertionError("missing query accepted")
    for query in ({"term": {"namespace.user_id": "drop"}}, {"match_all": {}}):
        response = n.ok("POST", delete, {"query": query})
        if response["deleted"] != 1 or response["failures"]:
            raise AssertionError(response)
    for root, expected in zip(roots, [0, 2]):
        hits = n.ok("POST", root+"/_search", {"query": {"match_all": {}}})["hits"]
        if hits["total"]["value"] != expected:
            raise AssertionError(("cross-container delete", root, hits))


def sparse_facts(n, srv, url, stage, llm):
    """Exercise the local sparse encoding model alongside the loopback extraction model."""
    import hashlib
    name = "sparse-memory-"+str(stage)
    archive = srv.sparse
    registration = {"name": name, "version": "1.0.0", "model_format": "ONNX", "function_name": "SPARSE_ENCODING",
                    "model_content_hash_value": hashlib.sha256(archive).hexdigest(), "model_content_size_in_bytes": len(archive),
                    "url": url+"tiny-sparse.zip"}
    registered = n.task(n.ok("POST", base+"models/_register", registration)["task_id"])
    if registered["state"] != "COMPLETED":
        raise AssertionError(registered)
    mid = registered["model_id"]
    deployed = n.task(n.ok("POST", base+"models/"+mid+"/_deploy")["task_id"])
    if deployed["state"] != "COMPLETED":
        raise AssertionError(deployed)
    config = {"index_prefix": name, "llm_id": llm, "embedding_model_id": mid, "embedding_model_type": "SPARSE_ENCODING",
              "parameters": {"llm_result_path": "$.choices[0].message.content"},
              "strategies": [{"type": "SEMANTIC", "namespace": ["user_id"]}]}
    result = n.ok("POST", base+"memory_containers/_create", {"name": name, "configuration": config})
    root = base+"memory_containers/"+result["memory_container_id"]+"/memories/"
    srv.prompts, srv.event = [], "ADD"
    n.ok("POST", root.rstrip("/"), {"messages": [{"role": "user", "content": [{"text": "I like apples"}]}],
         "namespace": {"user_id": "u", "session_id": name}, "infer": True})
    deadline = time.monotonic()+45
    while True:
        hits = n.ok("POST", root+"long-term/_search", {"query": {"match_all": {}}})["hits"]["hits"]
        if hits or time.monotonic() > deadline:
            break
        time.sleep(0.3)
    if len(hits) != 1 or not isinstance(hits[0]["_source"].get("memory_embedding"), dict):
        raise AssertionError(("sparse fact missing", hits, len(srv.prompts)))
    query = {"neural_sparse": {"memory_embedding": {"query_text": "Likes apples", "model_id": mid}}}
    found = n.ok("POST", root+"long-term/_search", {"query": query})["hits"]["hits"]
    if [item["_id"] for item in found] != [hits[0]["_id"]]:
        raise AssertionError(("sparse retrieval", found))
    # 3.9 supplies k to neural_sparse in both convenience routes. Its parser rejects that field.
    for kind in ("semantic", "hybrid"):
        status, reply = n.call("POST", root+"long-term/_"+kind+"_search", {"query": "Likes apples"})
        if status != 500 or "[neural_sparse] query does not support [k] field" not in str(reply):
            raise AssertionError(("sparse shortcut", kind, status, reply))
    n.ok("POST", base+"models/"+mid+"/_undeploy")


def hook_checks(n, srv, url, stage):
    saved = {"context_management_name": "saved"}
    hook = {"type": "ToolsOutputTruncateManager", "config": {"max_output_length": 24}}
    inline = {"context_management": {"name": "inline", "hooks": {"POST_TOOL": [hook]}}}
    invalid = dict(saved, **inline)
    common = {"name": "hook", "type": "conversational", "llm": {"model_id": "unused"}}
    for patch in (invalid, {"context_management_name": "missing"}, {"context_management": {"name": "BAD"}}):
        code, error = n.call("POST", base+"agents/_register", dict(common, **patch))
        if code != 400:
            raise AssertionError((patch, code, error))
    for label, options in (("named", saved), ("inline", inline), ("runtime", {})):
        path, model, _ = register(n, url, f"{label}-{stage}", legacy=True, options=options)
        stored = n.ok("GET", path)
        for key, value in options.items():
            if stored.get(key) != value:
                raise AssertionError(("context read", key, stored.get(key), value))
        if n.ok("GET", model)["connector"]["actions"][0]["url"] != url:
            raise AssertionError("unexpected model endpoint")
        srv.ask = True
        srv.requests.clear()
        params = {"question": "hello"}
        if label == "runtime":
            params.update(saved)
        response = n.ok("POST", path+"/_execute", {"parameters": params})
        messages = srv.requests[-1]["messages"]
        content = messages[-1]["content"]
        text = content if isinstance(content, str) else content[0]["text"]
        if len(srv.requests) != 2 or text.find("... [Output truncated - original length: ") != 24:
            raise AssertionError(("hook", label, text[:150], len(srv.requests)))
        if label == "runtime":
            saved_id = response["inference_results"][0]["output"][0]["result"]
            window = {"type": "SlidingWindowManager", "activation": {"message_count_exceed": 2}, "config": {"max_messages": 1}}
            name = f"trim-{stage}"
            n.ok("POST", base+"context_management/"+name, {"hooks": {"POST_MEMORY": [window]}})
            params.update(question="after trim", memory_id=saved_id, context_management_name=name)
            n.ok("POST", path+"/_execute", {"parameters": params})
            trimmed = srv.requests[-1]["messages"]
            if len(trimmed) != 3 or "Hello test" not in str(trimmed[1]) or "after trim" not in str(trimmed[2]):
                raise AssertionError(("POST_MEMORY", trimmed))
            n.ok("DELETE", base+"context_management/"+name)
            _, summary_path, _ = register(n, url, f"summary-{stage}", legacy=True)
            connector = n.ok("GET", summary_path)["connector"]
            template = '{"system":"${parameters.system_prompt}","prompt":"${parameters.prompt}"}'
            connector.update(actions=[{"method": "POST", "url": url+"summary", "action_type": "PREDICT", "request_body": template}],
                             credential={"openai_api_key": "test-only"})
            n.ok("PUT", summary_path, {"connector": connector})
            if n.ok("GET", summary_path)["connector"]["actions"][0]["url"] != url+"summary":
                raise AssertionError("unexpected summary endpoint")
            manager = {"type": "SummarizationManager", "config": {"summary_ratio": 0.5, "preserve_recent_messages": 1,
                       "summarization_model_id": summary_path.rsplit("/", 1)[1], "summarization_system_prompt": "Condense"}}
            n.ok("POST", base+"context_management/"+name, {"hooks": {"POST_MEMORY": [manager]}})
            params.update(question="summarize now", llm_response_filter="$.summary")
            srv.summaries = []
            n.ok("POST", path+"/_execute", {"parameters": params})
            condensed = srv.requests[-1]["messages"]
            if (len(srv.summaries) != 1 or srv.summaries[0]["system"] != "Condense" or "hello" not in srv.summaries[0]["prompt"]
                    or "Summarized previous interactions: fruit" not in str(condensed[1])):
                raise AssertionError(("summary", srv.summaries, condensed))
            n.ok("DELETE", base+"context_management/"+name)


def competing_models(n, containers):
    """Two first creates race for the same mapping. The winning model must remain bound."""
    start = threading.Barrier(2)

    def create(pair):
        config = n.ok("GET", pair[0])["configuration"]
        config["index_prefix"] = "concurrent"
        start.wait(timeout=15)
        code, reply = n.call("POST", base+"memory_containers/_create", {"name": "concurrent", "configuration": config})
        return code, reply, config["embedding_model_id"]

    with ThreadPoolExecutor(max_workers=2) as pool:
        results = list(pool.map(create, containers))
    winners = [model for code, _, model in results if code == 200]
    if sorted(code for code, _, _ in results) != [200, 400] or len(winners) != 1:
        raise AssertionError(results)
    index = ".plugins-ml-am-concurrent-memory-long-term"
    pipeline = n.ok("GET", "/"+index+"/_settings")[index]["settings"]["index"]["default_pipeline"]
    processor = n.ok("GET", "/_ingest/pipeline/"+pipeline)[pipeline]["processors"][0]["text_embedding"]
    if processor["model_id"] != winners[0]:
        raise AssertionError((winners, processor))
    winner = next(pair for pair in containers if pair[1]["embed"] == winners[0])
    config = n.ok("GET", winner[0])["configuration"]
    config["index_prefix"] = "concurrent"
    n.ok("POST", base+"memory_containers/_create", {"name": "shared", "configuration": config})


def retention(n):
    prefix = "plugins.ml_commons.memory."
    enabled = prefix+"retention_enabled"
    settings = {enabled: True, prefix+"retention_job_throttle_seconds": 1, prefix+"default_session_retention_days": 2, prefix+"default_long_term_max_count": 12}

    def create(config):
        response = n.ok("POST", base+"memory_containers/_create", {"name": "retention", "configuration": config})
        return base+"memory_containers/"+response["memory_container_id"]

    n.ok("PUT", "/_cluster/settings", {"persistent": {enabled: False}})
    execute = base+"memory_containers/_retention/_execute"
    if n.ok("POST", execute)["status"] != "retention_disabled" or n.call("POST", execute, {})[0] != 400:
        raise AssertionError("unexpected disabled retention trigger")
    root = create({})+"/memories"
    sid = n.ok("POST", root+"/sessions", {})["session_id"]
    path = root+"/sessions/"+sid
    original = n.ok("GET", path)
    if n.call("PUT", path, {"pinned": True})[0] != 403 or n.call("POST", root, {"pinned": True})[0] != 400:
        raise AssertionError("unexpected pinning response")
    body = {"name": "disabled", "configuration": {"retention_policy": {"sessions": {"max_count": 1}}}}
    if n.call("POST", base+"memory_containers/_create", body)[0] != 403:
        raise AssertionError("disabled retention policy accepted")
    n.ok("PUT", "/_cluster/settings", {"persistent": settings})
    try:
        for pin in (True, False):
            n.ok("PUT", path, {"pinned": pin})
            if n.ok("GET", path) != dict(original, pinned=pin):
                raise AssertionError("pinning changed session content or timestamp")
        scoped = create({"retention_policy": {"sessions": {"max_count": 1}}})
        for i in range(3):
            key = n.ok("POST", scoped+"/memories/sessions", {"summary": str(i)})["session_id"]
            n.ok("POST", scoped+"/memories", {"namespace": {"session_id": key}, "structured_data": {"val": i}})
        for count in [2, 1]:
            if count == 1:
                n.ok("PUT", scoped+"/memories/sessions/"+key, {"pinned": True})
            n.ok("POST", "/_refresh")
            preview = n.ok("POST", scoped+"/_retention/_dry_run", {})
            expected = {"sessions": {"total": count, "by_reason": {"retention_days": 0, "max_count": count}},
                        "working_memory": {"total": count, "by_reason": {"cascade": count, "ttl": 0, "orphan": 0}},
                        "history": {"total": 0, "by_reason": {}}, "long_term": {"total": 0, "by_reason": {}}}
            if preview["would_delete"] != expected or preview["total_would_delete"] != 2*count:
                raise AssertionError(preview)
            all_results = n.ok("POST", base+"memory_containers/_retention/_dry_run", {})
            if [r["would_delete"] for r in all_results["results"] if r["container_id"] == preview["container_id"]] != [expected]:
                raise AssertionError(all_results)
            for kind in ["sessions", "working"]:
                if n.ok("POST", scoped+"/memories/"+kind+"/_search", {"query": {"match_all": {}}})["hits"]["total"]["value"] != 3:
                    raise AssertionError("retention preview changed stored data")
        inherit = create({})
        if n.ok("GET", create({"retention_policy": None}))["configuration"]["retention_policy"] is not None:
            raise AssertionError("default applied to explicit null")
        expected = {"sessions": {"retention_days": 2}, "long-term": {"max_count": 12}}
        if n.ok("GET", inherit)["configuration"]["retention_policy"] != expected:
            raise AssertionError("retention defaults")
        for delta in ({"max_count": 5}, {"retention_days": None}, None):
            patch = None if delta is None else {"sessions": delta}
            n.ok("PUT", inherit, {"configuration": {"retention_policy": patch}})
            if delta is None:
                expected = None
            else:
                expected["sessions"].update(delta)
            if n.ok("GET", inherit)["configuration"]["retention_policy"] != expected:
                raise AssertionError(("retention update", delta))
        for bad in ({"history": {"retention_days": 1}}, {"working": {}}, {"sessions": {"max_count": 0}}):
            body["configuration"]["retention_policy"] = bad
            if n.call("POST", base+"memory_containers/_create", body)[0] != 400:
                raise AssertionError(bad)
        # The trigger applies cluster-wide. Clear defaults before it runs so that only
        # the explicitly scoped fixture is eligible for expiry on this disposable node.
        n.ok("PUT", "/_cluster/settings", {"persistent": {k: None for k in settings if "default_" in k}})
        if not n.ok("POST", execute)["triggered"] or n.ok("POST", execute)["status"] != "already_running":
            raise AssertionError("expected exactly one retention job")
        deadline = time.monotonic()+90
        while True:
            n.ok("POST", "/_refresh")
            stored = {kind: n.ok("POST", scoped+"/memories/"+kind+"/_search",
                                  {"query": {"match_all": {}}})["hits"]["hits"] for kind in ["sessions", "working"]}
            if all(len(hits) == 2 for hits in stored.values()):
                break
            if time.monotonic() > deadline:
                raise AssertionError(("retention timeout", stored))
            time.sleep(1)
        if {h["_id"] for h in stored["sessions"]} != {h["_source"]["session_id"] for h in stored["working"]}:
            raise AssertionError("session and working-memory expiry differ")
        if not n.ok("GET", scoped+"/memories/sessions/"+key)["pinned"]:
            raise AssertionError("lost pinned session")
    finally:
        n.ok("PUT", "/_cluster/settings", {"persistent": dict.fromkeys(settings)})


def pair_turns(n, srv, url, stage, runs):
    """A V1 llm-only agent writes a parent interaction and one trace per turn."""
    srv.pair_prompts = []
    if stage < 2:
        for remote in (False, True):
            name = f"prompt-pairs-{stage}-{remote}"
            cid = n.ok("POST", base+"memory_containers/_create", {"name": name})["memory_container_id"]
            connector = {"name": name, "description": name, "version": "1", "protocol": "http",
                         "credential": {"k": "test"}, "parameters": {"model": "local"},
                         "actions": [{"action_type": "predict", "method": "POST", "url": url+"pairs",
                                      "request_body": '{"prompt":"${parameters.prompt}"}'}]}
            model = n.ok("POST", base+"models/_register?deploy=true",
                         {"name": name, "function_name": "remote", "connector": connector})
            if n.task(model["task_id"])["state"] != "COMPLETED":
                raise AssertionError("pair model deployment")
            agent = {"name": name, "type": "conversational", "llm": {"model_id": model["model_id"]},
                     "memory": {"type": "remote_agentic_memory" if remote else "agentic_memory", "memory_container_id": cid},
                     "tools": [{"type": "ListIndexTool"}]}
            aid = n.ok("POST", base+"agents/_register", agent)["agent_id"]
            runs.append({"agent": aid, "container": cid, "remote": remote, "turns": []})
    for run in runs:
        question = f"question {stage}"
        params = {"question": question}
        if run["remote"]:
            params["memory_configuration"] = {"endpoint": url.rstrip("/"), "user_id": "client"}
        if "session" in run:
            params["memory_id"] = run["session"]
        srv.calls.clear()
        reply = n.ok("POST", base+"agents/"+run["agent"]+"/_execute", {"parameters": params})
        output = {t["name"]: t for t in reply["inference_results"][0]["output"]}
        session = output["memory_id"]["result"]
        parent = output["parent_interaction_id"]["result"]
        if run.setdefault("session", session) != session or output["response"]["dataAsMap"]["response"] != "saved answer":
            raise AssertionError(reply)
        prompt = srv.pair_prompts.pop()
        for previous in run["turns"]:
            if prompt.count("Human:"+previous+"\nAssistant:saved answer\n") != 1:
                raise AssertionError((run, prompt))
        run["turns"].append(question)
        path = base+"memory_containers/"+run["container"]+"/memories/working/_search"
        rows = n.ok("POST", path, {"query": {"term": {"namespace.session_id": session}}})["hits"]["hits"]
        docs = {h["_id"]: h["_source"] for h in rows}
        root = docs[parent]["structured_data_blob"]
        traces = [d for d in docs.values() if d["metadata"].get("parent_message_id") == parent]
        if (len(docs) != 2 * len(run["turns"]) or root["input"] != question or root["response"] != "saved answer"
                or len(traces) != 1 or traces[0]["metadata"]["origin"] != "LLM" or traces[0]["message_id"] != 1):
            raise AssertionError((run, docs))
        if run["remote"]:
            updates = [method for method, route, _ in srv.calls if route.endswith("/"+parent)]
            if updates != ["GET", "PUT"]:
                raise AssertionError(srv.calls)
    print("V1 agentic memory pairs checked", len(runs), flush=True)


def check(srv, data):
    url = f"http://127.0.0.1:{srv.server_port}/"
    settings = dict(ml.SETTINGS["persistent"])
    settings.update({"plugins.ml_commons.agentic_memory_enabled": True,
                     "plugins.ml_commons.connector.private_ip_enabled": True,
                     "plugins.ml_commons.trusted_connector_endpoints_regex": [url.replace(".", "[.]")+".*", "https://api[.]openai[.]com/.*",
                         "https://generativelanguage[.]googleapis[.]com/.*", "https://bedrock-runtime[.].*[.]amazonaws[.]com/.*"]})
    name = "v2-" + secrets.token_hex(6)
    n = ml.Node("http://localhost:19262")
    srv.sparse = ml.golden.model_zip(ml.golden.SPARSE)
    srv.node = n
    srv.calls = []
    srv.memory_attempts = []
    settings["plugins.ml_commons.remote_agentic_memory_enabled"] = True
    templates = runpy.run_path(str(Path(__file__).with_name("ml-templates-check.py")))["check"]
    reference = []
    insight_state = {}
    media_reference, media_runs = {}, []
    pair_runs = []
    fact_runs = []
    signed_runs = []
    remote_runs = []
    runs = []
    for stage, variant in enumerate(("stock", "plugin", "stock")):
        try:
            ml.nodectl.run(name, variant, 19262, transport=19362, data=data, heap="1g", wait=False)
            ml.wait(n)
            n.ok("PUT", "/_cluster/settings", {"persistent": settings})
            media(n, srv, url, stage, media_reference, media_runs)
            pair_turns(n, srv, url, stage, pair_runs)
            templates(n, stage, reference)
            insight_rollback(n, srv, url, stage, insight_state)
            if stage < 2:
                hook_checks(n, srv, url, stage)
            delete_scope(n)
            retention(n)
            for agent, sid in runs:
                session = base+"memory_containers/"+agent[2]+"/memories/sessions/"+sid
                before = n.ok("GET", session)["last_updated_time"]
                turn(n, srv, url, agent, sid)
                if variant == "plugin" and n.ok("GET", session)["last_updated_time"] <= before:
                    raise AssertionError("resumed session did not advance its retention timestamp")
            if stage < 2:
                agent = register(n, url, stage)
                runs.append((agent, turn(n, srv, url, agent)))
            if stage == 1:
                path = base+"memory_containers/"+agent[2]+"/memories/working/_search"
                if n.ok("POST", path, {"query": {"match_all": {}}})["hits"]["total"]["value"] != 4:
                    raise AssertionError("unexpected messages from another container")
            if stage < 2:
                srv.ask = True
                srv.requests.clear()
                status, result = n.call("POST", agent[0]+"/_execute",
                                        {"input": "hi", "parameters": {"_llm_interface": "bedrock/converse/deepseek_r1"}})
                if (status != 400 or result["error"]["details"] != "path can not be null or empty"
                        or len(srv.requests) != 1):
                    raise AssertionError((status, result, srv.requests))
                try:
                    for usage, expected_usage in [
                            ({"prompt_tokens": "5", "completion_tokens": "bad"},
                             {"inputTokens": 5, "outputTokens": None, "totalTokens": None}),
                            ({"prompt_tokens": 3, "completion_tokens": 2, "total_tokens": 0,
                              "prompt_tokens_details": {"cached_tokens": 2}},
                             {"inputTokens": 3, "outputTokens": 2, "totalTokens": 0, "cacheReadInputTokens": 2})]:
                        srv.usage = usage
                        srv.ask = False
                        result = n.ok("POST", agent[0]+"/_execute", {"input": "count tokens"})
                        if result["metrics"]["total_usage"] != expected_usage:
                            raise AssertionError(result)
                finally:
                    del srv.usage
                filtered(n, srv, agent[0])
                limits(n, srv, agent, runs[-1][1], stage)
                multiple(n, srv, agent[0])
                generated = registrations(n, stage, agent[2])
                if not stage:
                    expected = generated
                elif generated != expected:
                    for i, (ours, stock) in enumerate(zip(generated, expected)):
                        if ours != stock:
                            raise AssertionError((i, ours, stock))
            for agent, sid in signed_runs:
                turn(n, srv, url, agent, sid, remote=True, signed=True)
            if stage < 2:
                agent = register(n, url, f"signed-{stage}", "remote_agentic_memory")
                sid = turn(n, srv, url, agent, remote=True, signed=True)
                signed_runs.append((agent, sid))
                if stage == 1:
                    srv.memory_attempts.clear()
                    srv.requests.clear()
                    params = {"memory_id": sid, "memory_configuration": {"endpoint": url.rstrip("/"), "user_id": "client",
                                                                        "region": "us-east-1", "credential": ml.remote_check.AWS}}
                    video = {"type": "video", "source": {"format": "mp4", "type": "base64", "data": "YWJj"}}
                    code, _ = n.call("POST", agent[0]+"/_execute", {"input": [video], "parameters": params})
                    if code != 400 or srv.memory_attempts or srv.requests:
                        raise AssertionError("invalid video reached remote memory or inference")
                    turn(n, srv, url, agent, sid, remote=True, signed=True)
            print(variant, "signed remote sessions checked", len(signed_runs), flush=True)
            for agent, sid, legacy in remote_runs:
                turn(n, srv, url, agent, sid, remote=True, legacy=legacy)
            if stage < 2:
                agent = register(n, url, f"remote-{stage}", "remote_agentic_memory")
                code, error = n.call("POST", agent[0]+"/_execute", {"input": "no endpoint"})
                if code != 400 or "Endpoint is required" not in str(error):
                    raise AssertionError((code, error))
                remote_runs.append((agent, turn(n, srv, url, agent, remote=True), False))
                older = register(n, url, f"legacy-{stage}", "remote_agentic_memory", legacy=True)
                remote_runs.append((older, turn(n, srv, url, older, remote=True, legacy=True), True))
            if stage < 2:
                fact_runs.append(fact_container(n, url, stage))
            for start, container in enumerate(fact_runs):
                facts(n, srv, url, container, stage-start)
            if stage < 2:
                sparse_facts(n, srv, url, stage, fact_runs[-1][1]["facts"])
            if stage == 1:
                competing_models(n, fact_runs)
            print(variant, "fact containers checked", len(fact_runs), flush=True)
            print(variant, "remote sessions checked", len(remote_runs), flush=True)
            print(variant, "V2 conversations checked", len(runs), flush=True)
        finally:
            ml.nodectl.rm(name, keep_data=True)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=ml.nodectl.NODE_HOME) as data:
        with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler) as srv:
            srv.requests = []
            threading.Thread(target=srv.serve_forever, daemon=True).start()
            try:
                check(srv, data)
            finally:
                srv.shutdown()
