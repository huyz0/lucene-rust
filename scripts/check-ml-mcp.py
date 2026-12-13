#!/usr/bin/env python3
"""Exercise hosted MCP across stock, replacement and rollback on the same tool registry."""
from pathlib import Path
import runpy
import secrets
import tempfile

ml = runpy.run_path(str(Path(__file__).with_name("bench-neural-plugin.py")))["cn"].ml
base = "/_plugins/_ml/mcp"


def rpc(n, method, params=None):
    body = {"jsonrpc": "2.0", "id": 7, "method": method, "params": params or {}}
    answer = n.ok("POST", base, body)
    if answer.get("id") != 7 or answer.get("jsonrpc") != "2.0" or "result" not in answer:
        raise AssertionError((method, answer))
    return answer["result"]


def check(n, stage):
    n.ok("PUT", "/_cluster/settings", {"persistent": {"plugins.ml_commons.mcp_server_enabled": True}})
    hello = rpc(n, "initialize", {"protocolVersion": "2025-03-26", "capabilities": {},
                                  "clientInfo": {"name": "check", "version": "1.0"}})
    if hello["serverInfo"]["name"] != "OpenSearch-MCP-Stateless-Server" or "tools" not in hello["capabilities"]:
        raise AssertionError(hello)
    code, _ = n.call("POST", base, {"jsonrpc": "2.0", "method": "notifications/initialized"})
    if code != 202:
        raise AssertionError(code)
    schema = {"type": "object", "properties": {"indices": {"type": "array", "items": {"type": "string"}}},
              "additionalProperties": False}
    tool = {"name": "catalog", "type": "ListIndexTool", "description": "initial", "attributes": {"input_schema": schema}}
    if stage == 0:
        n.ok("PUT", "/catalog-example", {})
        n.ok("POST", base + "/tools/_register", {"tools": [tool]})
    expected = "updated" if stage == 2 else "initial"
    registered = n.ok("GET", base + "/tools/_list")
    if not any(t["name"] == "catalog" and t["description"] == expected for t in registered["tools"]):
        raise AssertionError(registered)
    tools = rpc(n, "tools/list")["tools"]
    entry = next(t for t in tools if t["name"] == "catalog")
    if entry["description"] != expected or entry["inputSchema"]["properties"] != schema["properties"]:
        raise AssertionError(entry)
    result = rpc(n, "tools/call", {"name": "catalog", "arguments": {"indices": ["catalog-example"]}})
    if result.get("isError") or "catalog-example" not in result["content"][0]["text"]:
        raise AssertionError(result)
    if stage == 1:
        n.ok("POST", base + "/tools/_update", {"tools": [dict(tool, description="updated")]})
        n.ok("POST", base + "/tools/_register", {"tools": [dict(tool, name="second")]})
        n.ok("POST", base + "/tools/_remove", ["second"])
        if [t["name"] for t in rpc(n, "tools/list")["tools"]] != ["catalog"]:
            raise AssertionError("removed tool still visible")
    if stage == 2:
        n.ok("POST", base + "/tools/_remove", ["catalog"])


def main():
    name = "hosted-mcp-" + secrets.token_hex(6)
    port = 19257
    n = ml.Node(f"http://localhost:{port}")
    with tempfile.TemporaryDirectory(dir=ml.nodectl.NODE_HOME) as data:
        for stage, variant in enumerate(("stock", "plugin", "stock")):
            try:
                ml.nodectl.run(name, variant, port, transport=port + 100, data=data, heap="1g", wait=False)
                ml.wait(n)
                check(n, stage)
                print(variant, "passed stage", stage, flush=True)
            finally:
                ml.nodectl.rm(name, keep_data=True)


if __name__ == "__main__":
    main()
