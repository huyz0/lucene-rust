#!/usr/bin/env python3
"""Reopen V2 text, model and tool history across replacement and rollback, with a loopback provider."""
import http.server
import json
from pathlib import Path
import runpy
import secrets
import tempfile
import threading

ml = runpy.run_path(str(Path(__file__).with_name("bench-neural-plugin.py")))["cn"].ml
base = "/_plugins/_ml/"
provider = "openai/v1/chat/completions"


class Handler(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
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
        data = json.dumps({"choices": [{"message": message, "finish_reason": "tool_calls" if tool else "stop"}],
                           "usage": {"prompt_tokens": 1 if tool else 8, "completion_tokens": 2,
                                     "total_tokens": 3 if tool else 10}}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def register(n, url, stage):
    cid = n.ok("POST", base+"memory_containers/_create", {"name": f"v2-{stage}"})["memory_container_id"]
    public = {"model_provider": provider, "model_id": f"mock-{stage}"}
    model = dict(public, credential={"openai_api_key": "placeholder"}, model_parameters={"temperature": 0.1})
    memory = {"type": "agentic_memory", "memory_container_id": cid}
    body = {"name": "v2", "type": "conversational_v2", "memory": memory, "model": model,
            "tools": [{"type": "ListIndexTool"}]}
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


def turn(n, srv, url, agent, session=None):
    path, model_path, cid = agent
    connector = n.ok("GET", model_path)["connector"]
    if [a["url"] for a in connector["actions"]] != [url] or "credential" in connector:
        raise AssertionError("expected only the local provider")
    srv.ask = session is None
    srv.requests.clear()
    request = {"input": "hello"} if not session else {
        "input": [{"type": "text", "text": "next"}], "parameters": {"memory_id": session}}
    reply = n.ok("POST", path+"/_execute", request)
    sid = reply.pop("memory_id")
    usage = {"inputTokens": 8, "outputTokens": 2, "totalTokens": 10} if session else {
        "inputTokens": 9, "outputTokens": 4, "totalTokens": 13}
    if not sid or (session and sid != session) or reply != {
            "message": {"role": "assistant", "content": [{"text": "Hello test"}]},
            "stop_reason": "end_turn", "metrics": {"total_usage": usage}}:
        raise AssertionError((reply, session, sid))
    if len(srv.requests) != (1 if session else 2):
        raise AssertionError("unexpected provider calls")
    payload = srv.requests[-1]
    messages = payload["messages"]
    if (messages[1]["content"][0]["text"] != "hello" or messages[2]["tool_calls"][0]["id"] != "c1"
            or messages[3]["tool_call_id"] != "c1" or "health,status,index" not in messages[3]["content"][0]["text"]
            or payload["temperature"] != 0.1 or payload["tools"][0]["function"]["name"] != "ListIndexTool"):
        raise AssertionError(payload)
    if session and (messages[-2]["content"][0]["text"] != "Hello test" or messages[-1]["content"][0]["text"] != "next"):
        raise AssertionError(messages)
    query = {"query": {"term": {"session_id": sid}}, "sort": [{"message_id": "asc"}]}
    path = base+"memory_containers/"+cid+"/memories/working/_search"
    docs = [h["_source"] for h in n.ok("POST", path, query)["hits"]["hits"]]
    if [d["message_id"] for d in docs] != list(range(len(messages))):
        raise AssertionError([d["message_id"] for d in docs])
    if [d["structured_data_blob"]["message"]["role"] for d in docs] != [m["role"] for m in messages[1:]]+["assistant"]:
        raise AssertionError("stored roles differ")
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


def check(srv, data):
    url = f"http://127.0.0.1:{srv.server_port}/"
    settings = dict(ml.SETTINGS["persistent"])
    settings.update({"plugins.ml_commons.agentic_memory_enabled": True,
                     "plugins.ml_commons.connector.private_ip_enabled": True,
                     "plugins.ml_commons.trusted_connector_endpoints_regex": [url.replace(".", "[.]")+".*", "https://api[.]openai[.]com/.*",
                         "https://generativelanguage[.]googleapis[.]com/.*", "https://bedrock-runtime[.].*[.]amazonaws[.]com/.*"]})
    name = "v2-" + secrets.token_hex(6)
    n = ml.Node("http://localhost:19262")
    runs = []
    for stage, variant in enumerate(("stock", "plugin", "stock")):
        try:
            ml.nodectl.run(name, variant, 19262, transport=19362, data=data, heap="1g", wait=False)
            ml.wait(n)
            n.ok("PUT", "/_cluster/settings", {"persistent": settings})
            for agent, sid in runs:
                turn(n, srv, url, agent, sid)
            if stage < 2:
                agent = register(n, url, stage)
                runs.append((agent, turn(n, srv, url, agent)))
            if stage == 1:
                path = base+"memory_containers/"+agent[2]+"/memories/working/_search"
                if n.ok("POST", path, {"query": {"match_all": {}}})["hits"]["total"]["value"] != 4:
                    raise AssertionError("unexpected messages from another container")
            if stage < 2:
                limits(n, srv, agent, runs[-1][1], stage)
                multiple(n, srv, agent[0])
                generated = registrations(n, stage, agent[2])
                if not stage:
                    expected = generated
                elif generated != expected:
                    for i, (ours, stock) in enumerate(zip(generated, expected)):
                        if ours != stock:
                            raise AssertionError((i, ours, stock))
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
