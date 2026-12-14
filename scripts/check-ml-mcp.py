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
        raise AssertionError((n.url, method, (params or {}).get('name'), answer))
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


def mixed():
    """Check coordinator acknowledgements and immediate cross-node registry visibility."""
    prefix = "mcp-" + secrets.token_hex(5)
    names = [prefix + "-a", prefix + "-b"]
    nodes = [ml.Node(f"http://localhost:{19257+i}") for i in range(2)]
    settings = ["cluster.name=" + prefix, "discovery.seed_hosts=127.0.0.1:19357,127.0.0.1:19358",
                "cluster.initial_cluster_manager_nodes=" + ",".join(names)]
    try:
        for i, variant in enumerate(("stock", "plugin")):
            ml.nodectl.run(names[i], variant, 19257+i, transport=19357+i, heap="1g", settings=settings, wait=False)
        for n in nodes:
            ml.wait(n)
            if n.ok("GET", "/_cluster/health?wait_for_nodes=2&timeout=60s")["number_of_nodes"] != 2:
                raise AssertionError("MCP cluster did not form")
        ids = {v["name"]: k for k, v in nodes[0].ok("GET", "/_nodes")["nodes"].items()}
        nodes[0].ok("PUT", "/_cluster/settings", {"persistent": {"plugins.ml_commons.mcp_server_enabled": True}})
        nodes[0].ok("PUT", "/catalog-example", {"mappings": {"properties": {"fruit": {"type": "keyword"}}}})
        if nodes[0].call("PUT", "/catalog-example/_doc/1?refresh=true", {"fruit": "pear"})[0] != 201:
            raise AssertionError("failed to index the MCP fixture")
        schema = {"type": "object", "properties": {"index": {"type": "string", "enum": ["catalog-example"]}},
                  "required": ["index"], "additionalProperties": False}
        mapping = {"name": "mapping", "description": "map", "type": "IndexMappingTool",
                   "attributes": {"input_schema": schema}}
        search = {"name": "search", "description": "search", "type": "SearchIndexTool",
                  "attributes": {"input_schema": {"type": "object", "properties": {"index": {"type": "string"},
                                                  "query": {"type": "object"}}, "required": ["index", "query"]}}}
        for i, n in enumerate(nodes):
            def mutate(op, body, key):
                result = n.ok("POST", base + "/tools/_" + op, body)
                if result != {ids[names[i]]: {key: True}}:
                    raise AssertionError((op, result))
            peer = nodes[1-i]
            mutate("register", {"tools": [mapping, search]}, "created")
            for node in (nodes[0], nodes[1]):
                for name, args, expected in [
                    ("mapping", {"index": "catalog-example"}, "fruit"),
                    ("search", {"index": "catalog-example", "query": {"query": {"term": {"fruit": "pear"}}}}, "pear")
                ]:
                    answer = rpc(node, "tools/call", {"name": name, "arguments": args})
                    if answer.get("isError") or expected not in answer["content"][0]["text"]:
                        raise AssertionError(answer)
                for args in ({}, {"index": 1}, {"index": "other"}, {"index": "catalog-example", "extra": True}):
                    result = node.ok("POST", base, {"jsonrpc": "2.0", "id": 8, "method": "tools/call",
                                                   "params": {"name": "mapping", "arguments": args}})
                    if args.get("index") in (1, "other"):
                        expected_error = {"code": -32603, "message": f"no such index [{args['index']}]"}
                        if result.get("error") != expected_error:
                            raise AssertionError((node.url, args, result))
                    else:
                        expected_text = "fruit" if args else "There were no results searching the index parameter [null]."
                        if expected_text not in result["result"]["content"][0]["text"] or result["result"]["isError"]:
                            raise AssertionError((node.url, args, result))
            for op, body, expected in [
                ("register", {"tools": [mapping, dict(mapping, name="extra")]}, 400),
                ("update", {"tools": [dict(mapping, description="invalid"), dict(mapping, name="absent")]}, 500),
                ("remove", ["search", "absent"], 500)
            ]:
                code, result = n.call("POST", base + "/tools/_" + op, body)
                visible = {t["name"]: t["description"] for t in rpc(peer, "tools/list")["tools"]}
                if code != expected or visible != {"mapping": "map", "search": "search"}:
                    raise AssertionError((n.url, op, code, result, visible))
            mutate("update", {"tools": [dict(mapping, type="ListIndexTool", description="updated")]}, "updated")
            updated = next(t for t in peer.ok("GET", base + "/tools/_list")["tools"] if t["name"] == "mapping")
            if updated["type"] != "IndexMappingTool" or updated["description"] != "updated":
                raise AssertionError(updated)
            mutate("remove", ["mapping", "search"], "removed")
            if rpc(peer, "tools/list")["tools"]:
                raise AssertionError("removed tools still visible")
            print(names[i], "mixed MCP registry and tool calls passed", flush=True)
    finally:
        for name in names:
            ml.nodectl.rm(name)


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
    mixed()
