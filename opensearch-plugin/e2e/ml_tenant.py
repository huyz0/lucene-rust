"""Compare local tenant-aware metadata with the bundled ML Commons plugin."""
import json
import secrets
import urllib.error
import urllib.request

import nodectl


def exercise(variant, port):
    name = "tenant-" + secrets.token_hex(6)
    base = f"http://127.0.0.1:{port}/_plugins/_ml/"

    def call(method, path, tenant, body=None, status=200):
        headers = {"Content-Type": "application/json"}
        if tenant is not None:
            headers["x-tenant-id"] = tenant
        data = None if body is None else json.dumps(body).encode()
        request = urllib.request.Request(base + path, data, headers, method=method)
        try:
            response = urllib.request.urlopen(request, timeout=30)
        except urllib.error.HTTPError as err:
            response = err
        with response:
            reply = json.load(response)
            if response.status != status:
                raise AssertionError((variant, method, path, tenant, status, response.status, str(reply)[:350]))
            return reply

    def search(collection, tenant):
        body = {"query": {"match_all": {}}, "aggs": {"tenants": {"terms": {"field": "tenant_id"}}}}
        result = call("POST", collection + "/_search", tenant, body)
        return {hit["_id"] for hit in result["hits"]["hits"]}, result["aggregations"]["tenants"]["buckets"]

    def check(collection, ids):
        for tenant, key in ids.items():
            path = collection + "/" + key
            call("GET", path, None, status=403)
            call("POST", collection + "/_search", None, {"query": {"match_all": {}}}, 403)
            call("GET", path, "orange", status=403)
            call("GET", path, tenant)
            matches, buckets = search(collection, tenant)
            if matches != {key} or buckets != [{"key": tenant, "doc_count": 1}]:
                raise AssertionError((variant, collection, tenant, matches, buckets))
            if search(collection, "orange") != (set(), []):
                raise AssertionError((variant, collection, "unexpected tenant result"))
        print(variant, collection, "passed", flush=True)

    try:
        nodectl.run(name, variant, port, settings=["plugins.ml_commons.multi_tenancy_enabled=true"])
        register = "model_groups/_register"
        call("POST", register, None, {"name": "same"}, 403)
        groups = {}
        for tenant in ("blue", "red"):
            key = call("POST", register, tenant, {"name": "same"})["model_group_id"]
            path = "model_groups/" + key
            call("PUT", path, "orange", {"description": "foreign"}, 403)
            call("DELETE", path, "orange", status=403)
            call("PUT", path, tenant, {"description": "own"})
            group = call("GET", path, tenant)
            if group["description"] != "own" or group["tenant_id"] != tenant:
                raise AssertionError((tenant, group))
            groups[tenant] = key
        check("model_groups", groups)
        connectors, models, tasks, agents = {}, {}, {}, {}
        connector = {"name": "example", "version": "1", "description": "test", "protocol": "http",
                     "parameters": {}, "credential": {"key": "fixture"}, "actions": [{
                         "action_type": "predict", "method": "POST",
                         "url": "https://api.openai.com/v1/embeddings", "request_body": "{}"}]}
        for tenant, group in groups.items():
            cid = call("POST", "connectors/_create", tenant, connector)["connector_id"]
            connectors[tenant] = cid
            model = {"name": "remote", "function_name": "remote", "model_group_id": group, "connector_id": cid}
            result = call("POST", "models/_register", tenant, model)
            models[tenant] = result["model_id"]
            tasks[tenant] = result["task_id"]
            agent = {"name": "flow", "type": "flow", "tools": [{"type": "ListIndexTool"}]}
            agents[tenant] = call("POST", "agents/_register", tenant, agent)["agent_id"]
        for collection, ids in [("connectors", connectors), ("models", models), ("tasks", tasks), ("agents", agents)]:
            check(collection, ids)
        for tenant, key in agents.items():
            call("DELETE", "agents/" + key, "orange", status=403)
            call("DELETE", "agents/" + key, tenant)
    finally:
        nodectl.rm(name)


if __name__ == "__main__":
    exercise("stock", 19295)
    exercise("plugin", 19296)
