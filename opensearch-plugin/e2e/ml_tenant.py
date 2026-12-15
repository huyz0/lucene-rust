"""Compare local tenant-aware metadata with the bundled ML Commons plugin."""
import http.server
import json
import threading
import tempfile
import zipfile
from pathlib import Path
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
                raise AssertionError((variant, method, path, tenant, status, response.status, str(reply)[:750]))
            return reply

    def search(collection, tenant):
        body = {"query": {"match_all": {}}, "aggs": {"visible": {"filter": {"match_all": {}}}}}
        result = call("POST", collection + "/_search", tenant, body)
        return {hit["_id"] for hit in result["hits"]["hits"]}, result["aggregations"]["visible"]["doc_count"]

    def check(collection, ids):
        for tenant, key in ids.items():
            path = collection + "/" + key
            call("GET", path, None, status=403)
            call("POST", collection + "/_search", None, {"query": {"match_all": {}}}, 403)
            call("GET", path, "orange", status=403)
            call("GET", path, tenant)
            matches, count = search(collection, tenant)
            if matches != {key} or count != 1:
                raise AssertionError((variant, collection, tenant, matches, count))
            if search(collection, "orange") != (set(), 0):
                raise AssertionError((variant, collection, "unexpected tenant result"))
        print(variant, collection, "passed", flush=True)

    observed = []

    class Provider(http.server.BaseHTTPRequestHandler):
        def do_POST(self):
            self.rfile.read(int(self.headers["Content-Length"]))
            observed.append(self.headers.get("X-Fixture") in ("blue", "red") and self.headers["X-Fixture"])
            data = b'{"result":"ok"}'
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def log_message(self, *args):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Provider)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    endpoint = f"http://127.0.0.1:{server.server_port}/predict"
    settings = ["plugins.ml_commons.multi_tenancy_enabled=true",
                "plugins.ml_commons.index_insight_feature_enabled=true",
                "plugins.ml_commons.agentic_memory_enabled=true",
                "plugins.ml_commons.connector.private_ip_enabled=true",
                "plugins.ml_commons.trusted_connector_endpoints_regex=" + endpoint.replace(".", "[.]")]

    def predict(tenant, model):
        model_path = "models/" + model
        call("POST", model_path + "/_deploy", tenant, {})
        before = len(observed)
        call("POST", model_path + "/_predict", tenant, {"parameters": {"example": "fixture"}})
        if observed[before:] != [tenant]:
            raise AssertionError((variant, tenant, "wrong mock request"))
        if variant == "plugin":
            call("POST", model_path + "/_predict", "orange", {"parameters": {"example": "fixture"}}, 403)
            if len(observed) != before + 1:
                raise AssertionError("denied request reached provider")
        call("POST", model_path + "/_undeploy", tenant, {})

    data = tempfile.TemporaryDirectory(dir=nodectl.NODE_HOME)
    try:
        nodectl.run(name, variant, port, settings=settings, data=data.name)
        # With multi-tenancy enabled stock expects provisioned metadata. Use the
        # mappings from the bundled stock jar for both fresh installations.
        jar = Path(nodectl.dist("stock")) / "plugins/opensearch-ml/opensearch-ml-common-3.9.0.0.jar"
        with zipfile.ZipFile(jar) as archive:
            for table in ("config", "model_group", "model", "connector", "task", "agent",
                          "index_insight_config", "index_insight_storage", "memory_container"):
                template = archive.read("index-mappings/ml_" + table + ".json")
                # Match stock IndexUtils.replacePlaceholders using its own resources.
                for field in ("user", "connector"):
                    token = (field.upper() + "_MAPPING_PLACEHOLDER").encode()
                    template = template.replace(token, archive.read("index-mappings/placeholders/" + field + ".json"))
                mapping = json.loads(template)
                suffix = "am-memory-container" if table == "memory_container" else table.replace("_", "-")
                config = urllib.request.Request(f"http://127.0.0.1:{port}/.plugins-ml-" + suffix,
                                                json.dumps({"mappings": mapping}).encode(),
                                                {"Content-Type": "application/json"}, method="PUT")
                with urllib.request.urlopen(config, timeout=20) as response:
                    if not json.load(response)["acknowledged"]:
                        raise AssertionError(("metadata index creation failed", table))
        register = "model_groups/_register"
        call("POST", register, None, {"name": "same"}, 403)
        groups = {}
        for tenant in ("blue", "red"):
            key = call("POST", register, tenant, {"name": "same"})["model_group_id"]
            path = "model_groups/" + key
            call("PUT", path, "orange", {"description": "foreign"}, 403)
            if variant == "plugin":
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
                         "url": endpoint, "headers": {"X-Fixture": "${credential.key}"}, "request_body": "{}"}]}
        for tenant, group in groups.items():
            connector["credential"]["key"] = tenant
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
        containers = {}
        for tenant in groups:
            result = call("POST", "memory_containers/_create", tenant, {"name": "shared"})
            containers[tenant] = result["memory_container_id"]
            call("PUT", "index_insight_config", tenant, {"is_enable": tenant == "blue"})
        check("memory_containers", containers)
        original = variant
        other = "stock" if original == "plugin" else "plugin"
        for stage, variant in enumerate((original, other, original)):
            if stage:
                nodectl.stop(name)
                nodectl.run(name, variant, port, settings=settings, data=data.name)
                health = f"http://127.0.0.1:{port}/_cluster/health?wait_for_status=yellow&timeout=90s"
                with urllib.request.urlopen(health, timeout=100) as response:
                    if json.load(response)["timed_out"]:
                        raise AssertionError((variant, "incomplete metadata recovery"))
            for tenant, key in models.items():
                enabled = call("GET", "index_insight_config", tenant)["is_enable"]
                if enabled != (tenant == "blue"):
                    raise AssertionError((variant, tenant, enabled))
                predict(tenant, key)
            print(variant, "tenant predictions passed at stage", stage, flush=True)
        for tenant, key in agents.items():
            if variant == "plugin":
                call("DELETE", "agents/" + key, "orange", status=403)
            call("DELETE", "agents/" + key, tenant)
    finally:
        server.shutdown()
        server.server_close()
        nodectl.rm(name)
        data.cleanup()


if __name__ == "__main__":
    exercise("stock", 19295)
    exercise("plugin", 19296)
