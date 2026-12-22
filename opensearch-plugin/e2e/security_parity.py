#!/usr/bin/env python3
"""k-NN model APIs, semantic fields and the hot tier under the security plugin, stock against accelerated.

Each side runs on a disposable Security-enabled node (stock: the tarball as shipped; accelerated: the plugin
over `opensearch-security` and `opensearch-custom-codecs`). The same users make the same calls on both;
every outcome (status, and the ids, sources or states a user sees) must be what the stock node gives.

  - k-NN models: `knn_full_access` and `knn_read_access` users (no permission on the model index), a user
    who may read every index but holds no k-NN permission, and one with neither; train, get, search, delete,
    plus direct reads of `.opensearch-knn-models`.
  - semantic fields: document-level security, field-level security (the source field and its embedding
    hidden) and masking, with `neural` queries on the semantic field and plain reads.
  - the hot tier: rows updated many times between refreshes, read by restricted users with realtime gets,
    `mget`, and searches after a refresh.
  - stock writer on the plugin node: compare searches and gets through the same security rules with
    native fetch disabled and enabled, checking that native reads occurred.

    python3 opensearch-plugin/e2e/security_parity.py     (needs a plugin zip: gradle -p opensearch-plugin bundlePlugin)
    python3 opensearch-plugin/e2e/security_parity.py --stock-fetch  (only stock-writer fetch on the plugin node)

`CACHE_DIR=dir` keeps each side's outcomes there and reuses the stock side's on the next run.
"""
import base64
import hashlib
import http.server
import json
import os
from pathlib import Path
import secrets
import shutil
import ssl
import sys
import threading
import time
import urllib.error
import urllib.request

import nodectl
from ml_access import configure

DIM = 8
USERS = {
    "knn_full": ["knn_full_access"],
    "knn_read": ["knn_read_access"],
    "reader": ["all_reader"],
    "nobody": ["monitor_only"],
    "dls": ["team_blue"],
    "fls": ["hide_body"],
    "mask": ["mask_team"],
}


class Embeddings(http.server.BaseHTTPRequestHandler):
    """An OpenAI-style embedding endpoint: a fixed vector per text, so both nodes rank alike."""

    def log_message(self, *args):
        pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers.get("content-length", 0))) or b"{}")
        texts = body.get("input", [])
        texts = [texts] if isinstance(texts, str) else texts
        data = [{"object": "embedding", "index": i, "embedding": embed(t)} for i, t in enumerate(texts)]
        out = json.dumps({"object": "list", "data": data, "model": "m", "usage": {"total_tokens": 1}}).encode()
        self.send_response(200)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(out)))
        self.end_headers()
        self.wfile.write(out)


def embed(text):
    vector = [0.0] * DIM
    for word in text.lower().split():
        digest = hashlib.sha256(word.encode()).digest()
        for i in range(DIM):
            vector[i] += (digest[i] - 128) / 128.0
    return [round(v, 4) for v in vector]


def client(tls, password, port):
    def call(method, path, body=None, user="admin"):
        auth = base64.b64encode(f"{user}:{password}".encode()).decode()
        data = None if body is None else body if isinstance(body, bytes) else json.dumps(body).encode()
        req = urllib.request.Request(f"https://127.0.0.1:{port}/{path}", data,
                                     {"Authorization": f"Basic {auth}", "Content-Type": "application/json"}, method=method)
        try:
            response = urllib.request.urlopen(req, context=tls, timeout=60)
        except urllib.error.HTTPError as e:
            response = e
        with response:
            raw = response.read()
            try:
                return response.status, json.loads(raw) if raw else {}
            except ValueError:
                return response.status, {"raw": raw[:300].decode(errors="replace")}
    return call


def ok(result, what):
    status, body = result
    if status >= 300:
        raise AssertionError((what, status, json.dumps(body)[:500]))
    return body


# Neural queries call ML predict as the searching user.
SEARCH_CLUSTER = ["cluster_composite_ops_ro", "cluster:admin/opensearch/ml/predict"]


def setup_security(call, password):
    api = "_plugins/_security/api/"
    roles = {
        "all_reader": {"index_permissions": [{"index_patterns": ["*"], "allowed_actions": ["read"]}]},
        "monitor_only": {"cluster_permissions": ["cluster:monitor/health"]},
        "team_blue": {"cluster_permissions": SEARCH_CLUSTER, "index_permissions": [
            {"index_patterns": ["sem", "hot", "stock-fetch"], "allowed_actions": ["read"], "dls": json.dumps({"term": {"team": "blue"}})}]},
        "hide_body": {"cluster_permissions": SEARCH_CLUSTER, "index_permissions": [
            {"index_patterns": ["sem", "hot", "stock-fetch"], "allowed_actions": ["read"], "fls": ["~body", "~body_semantic_info*", "~secret"]}]},
        "mask_team": {"cluster_permissions": SEARCH_CLUSTER, "index_permissions": [
            {"index_patterns": ["sem", "hot", "stock-fetch"], "allowed_actions": ["read"], "masked_fields": ["team", "secret"]}]},
    }
    for name, role in roles.items():
        ok(call("PUT", api + "roles/" + name, role), "role " + name)
    mapped = {}
    for user, user_roles in USERS.items():
        ok(call("PUT", api + "internalusers/" + user, {"password": password}), "user " + user)
        for role in user_roles:
            mapped.setdefault(role, []).append(user)
    for role, users in mapped.items():
        ok(call("PUT", api + "rolesmapping/" + role, {"users": users}), "mapping " + role)
    # Training reads its training index as the caller.
    ok(call("PUT", api + "roles/train_reader", {"index_permissions": [{"index_patterns": ["train"], "allowed_actions": ["read"]}]}), "train role")
    ok(call("PUT", api + "rolesmapping/train_reader", {"users": ["knn_full"]}), "train mapping")


def knn_models(call, out):
    ok(call("PUT", "train", {"settings": {"index.knn": True, "number_of_shards": 1, "number_of_replicas": 0},
                             "mappings": {"properties": {"v": {"type": "knn_vector", "dimension": 4}}}}), "train index")
    lines = []
    for i in range(400):
        lines.append(json.dumps({"index": {"_id": str(i)}}))
        lines.append(json.dumps({"v": [((i * 7 + k * 13) % 23) / 7.0 for k in range(4)]}))
    ok(call("POST", "train/_bulk?refresh=true", ("\n".join(lines) + "\n").encode()), "train bulk")
    spec = {"training_index": "train", "training_field": "v", "dimension": 4, "description": "secured", "search_size": 128,
            "method": {"name": "ivf", "engine": "faiss", "space_type": "l2", "parameters": {"nlist": 4}}}
    for user in ("nobody", "reader", "knn_read"):
        status, _ = call("POST", "_plugins/_knn/models/denied-" + user + "/_train", spec, user)
        out["train as " + user] = status
    status, body = call("POST", "_plugins/_knn/models/m1/_train", spec, "knn_full")
    out["train as knn_full"] = status
    if status != 200:
        out["train error"] = json.dumps(body)[:300]
        return
    for _ in range(120):
        status, body = call("GET", "_plugins/_knn/models/m1", user="knn_full")
        if status == 200 and body.get("state") != "training":
            break
        time.sleep(1)
    out["model state"] = body.get("state"), body.get("error")
    for user in USERS:
        status, body = call("GET", "_plugins/_knn/models/m1", user=user)
        out["get as " + user] = status, sorted(k for k in body if k != "model_blob") if status == 200 else None
        status, body = call("POST", "_plugins/_knn/models/_search", {"query": {"match_all": {}}, "_source": ["state"]}, user)
        out["search as " + user] = status, [h["_id"] for h in body.get("hits", {}).get("hits", [])] if status == 200 else None
        status, body = call("GET", ".opensearch-knn-models/_doc/m1", user=user)
        out["direct get as " + user] = status, body.get("found")
        status, body = call("POST", ".opensearch-knn-models/_search", {"query": {"match_all": {}}, "_source": ["state"]}, user)
        out["direct search as " + user] = status, [h["_id"] for h in body.get("hits", {}).get("hits", [])] if status == 200 else None
    out["search size 0"] = call("POST", "_plugins/_knn/models/_search?size=0", {}, "knn_full")[0]
    out["search index param"] = call("POST", "_plugins/_knn/models/_search?index=train", {}, "knn_full")[0]
    out["get missing"] = call("GET", "_plugins/_knn/models/none", user="knn_full")[0]
    for user in ("nobody", "reader", "knn_read", "knn_full"):
        status, body = call("DELETE", "_plugins/_knn/models/m1", user=user)
        out["delete as " + user] = status, body.get("error", {}).get("type") if isinstance(body.get("error"), dict) else None
    out["get after delete"] = call("GET", "_plugins/_knn/models/m1", user="knn_full")[0]


def deploy_model(call, endpoint):
    ok(call("PUT", "_cluster/settings", {"persistent": {
        "plugins.ml_commons.trusted_connector_endpoints_regex": [".*"],
        "plugins.ml_commons.connector.private_ip_enabled": True,
        "plugins.ml_commons.only_run_on_ml_node": False}}), "ml settings")
    body = {"name": "embed", "function_name": "remote", "description": "mock",
            "model_config": {"model_type": "text_embedding", "embedding_dimension": DIM, "framework_type": "SENTENCE_TRANSFORMERS",
                             "additional_config": {"space_type": "l2"}},
            "connector": {"name": "mock", "description": "m", "version": "1", "protocol": "http",
                          "parameters": {"model": "mock"}, "credential": {"k": "v"},
                          "actions": [{"action_type": "predict", "method": "POST", "url": endpoint,
                                       "headers": {"content-type": "application/json"},
                                       "request_body": "{ \"input\": ${parameters.input}, \"model\": \"${parameters.model}\" }",
                                       "pre_process_function": "connector.pre_process.openai.embedding",
                                       "post_process_function": "connector.post_process.openai.embedding"}]}}
    task = ok(call("POST", "_plugins/_ml/models/_register", body), "register")
    for _ in range(60):
        state = ok(call("GET", "_plugins/_ml/tasks/" + task["task_id"]), "task")
        if state.get("state") == "COMPLETED":
            mid = state["model_id"]
            break
        time.sleep(1)
    else:
        raise AssertionError(("register", state))
    ok(call("POST", f"_plugins/_ml/models/{mid}/_deploy"), "deploy")
    for _ in range(60):
        if ok(call("GET", "_plugins/_ml/models/" + mid), "model").get("model_state") == "DEPLOYED":
            return mid
        time.sleep(1)
    raise AssertionError("model did not deploy")


TEXTS = ["red apples and green pears", "blue ocean waves at night", "green forest after rain", "the blue whale sings",
         "night train to the city", "apples fall from trees", "rain on the ocean", "a city of lights"]


def hits(result):
    status, body = result
    if status != 200:
        return status, body.get("error", {}).get("type") if isinstance(body.get("error"), dict) else str(body)[:120]
    return status, [(h["_id"], round(h["_score"], 3) if h.get("_score") is not None else None, strip(h.get("_source")))
                    for h in body["hits"]["hits"]], body["hits"]["total"]["value"], buckets(body)


def buckets(body):
    return {name: [(b["key"], b["doc_count"]) for b in agg.get("buckets", [])]
            for name, agg in sorted(body.get("aggregations", {}).items())}


def strip(source):
    """The source a user sees, minus the embedding chunks (floats both engines store alike)."""
    if source is None:
        return None
    return {k: v for k, v in sorted(source.items()) if not k.endswith("_semantic_info")}


def semantic(call, mid, out):
    ok(call("PUT", "sem", {"settings": {"index.knn": True, "number_of_shards": 1, "number_of_replicas": 0},
                           "mappings": {"properties": {"body": {"type": "semantic", "model_id": mid},
                                                       "team": {"type": "keyword"}, "secret": {"type": "keyword"}}}}), "sem index")
    for i, text in enumerate(TEXTS):
        ok(call("PUT", f"sem/_doc/{i}", {"body": text, "team": "blue" if i % 2 else "red", "secret": f"s{i}"}), "sem doc")
    # One segment: stock's faiss takes k per segment, the plugin k per shard (a documented difference).
    ok(call("POST", "sem/_forcemerge?max_num_segments=1"), "merge")
    ok(call("POST", "sem/_refresh"), "refresh")
    out["semantic segments"] = len(call("GET", "_cat/segments/sem?format=json")[1])
    queries = {
        "neural": {"size": 5, "query": {"neural": {"body": {"query_text": "blue ocean"}}}},
        "neural k": {"size": 5, "query": {"neural": {"body": {"query_text": "apples rain", "k": 3}}}},
        "neural filtered": {"size": 5, "query": {"bool": {"must": [{"neural": {"body": {"query_text": "night city"}}}],
                                                              "filter": [{"term": {"secret": "s4"}}]}}},
        "match_all": {"size": 10, "sort": ["_doc"], "query": {"match_all": {}}},
        "team agg": {"size": 0, "aggs": {"t": {"terms": {"field": "team"}}}},
    }
    for user in ("admin", "dls", "fls", "mask", "reader", "nobody"):
        for name, query in queries.items():
            status, body = call("POST", "sem/_search", query, user)
            if name == "team agg" and status == 200:
                out[f"semantic {name} as {user}"] = status, [(b["key"], b["doc_count"]) for b in body["aggregations"]["t"]["buckets"]]
            else:
                out[f"semantic {name} as {user}"] = hits((status, body))
        status, body = call("GET", "sem/_doc/3", user=user)
        out[f"semantic get as {user}"] = status, body.get("found"), strip(body.get("_source"))


def hot_tier(call, out):
    ok(call("PUT", "hot", {"settings": {"number_of_shards": 1, "number_of_replicas": 0, "refresh_interval": -1},
                           "mappings": {"properties": {"team": {"type": "keyword"}, "n": {"type": "long"},
                                                       "body": {"type": "text"}, "secret": {"type": "keyword"}}}}), "hot index")
    ids = [f"h{i}" for i in range(6)]
    for i, doc_id in enumerate(ids):
        ok(call("PUT", f"hot/_doc/{doc_id}", {"team": "blue" if i % 2 else "red", "n": 0, "body": f"row {i}", "secret": f"k{i}"}), "hot doc")
    ok(call("POST", "hot/_refresh"), "refresh")
    # Updated many times a second between refreshes: what the hot tier holds.
    for step in range(1, 81):
        doc_id = ids[step % 3]
        ok(call("POST", f"hot/_update/{doc_id}", {"doc": {"n": step, "secret": f"k{doc_id}-{step}",
                                                         "team": "blue" if step % 4 == 0 else "red"}}), "hot update")

    def reads(label):
        for user in ("admin", "dls", "fls", "mask", "reader", "nobody"):
            for doc_id in ids[:4]:
                status, body = call("GET", f"hot/_doc/{doc_id}", user=user)
                out[f"hot {label} get {doc_id} as {user}"] = status, body.get("found"), body.get("_source")
            status, body = call("POST", "hot/_mget", {"ids": ids}, user)
            out[f"hot {label} mget as {user}"] = status, [(d.get("_id"), d.get("found"), d.get("_source")) for d in body.get("docs", [])]
            out[f"hot {label} search as {user}"] = hits(call("POST", "hot/_search", {"size": 10, "sort": ["_doc"]}, user))
            out[f"hot {label} sum as {user}"] = hits(call("POST", "hot/_search", {
                "size": 0, "query": {"range": {"n": {"gte": 40}}}, "aggs": {"t": {"terms": {"field": "team"}}}}, user))

    reads("unrefreshed")
    ok(call("POST", "hot/_refresh"), "refresh")
    reads("refreshed")


def stock_fetch(call):
    """Compare the same Security wrapper over Java and native stored fields on a stock writer."""
    settings = {"number_of_shards": 1, "number_of_replicas": 0, "index.engine.accelerated": False, "refresh_interval": -1}
    fields = {name: {"type": "keyword", "store": True} for name in ("team", "body", "secret")}
    ok(call("PUT", "stock-fetch", {"settings": settings, "mappings": {"properties": fields}}), "stock fetch index")

    def count():
        return ok(call("GET", "_plugins/accelerated/stats"), "fetch stats")["accelerated_fetches"]

    def reads(user, enabled):
        before = count()
        query = {"query": {"match_all": {}}, "_source": True, "stored_fields": list(fields)}
        result = ok(call("POST", "stock-fetch/_search?request_cache=false", query, user), user)
        assert result["_shards"]["failed"] == 0
        after_search = count()
        assert (after_search > before) == enabled, ("search", user, enabled)
        hits = {h["_id"]: (h["_source"], h.get("fields", {})) for h in result["hits"]["hits"]}
        docs = ok(call("POST", "stock-fetch/_mget?realtime=false", {"ids": ["0", "1"]}, user), "stock mget")["docs"]
        assert all("error" not in doc for doc in docs)
        # The search warmed the reader. Check a separate delta so a Java-only multi-get cannot pass.
        assert (count() > after_search) == enabled, ("mget", user, enabled)
        return {"hits": hits, "gets": [(doc["_id"], doc["found"], doc.get("_source")) for doc in docs]}

    for i, team in enumerate(("blue", "red")):
        doc = {"team": team, "secret": f"key{i}", "body": f"text{i}"}
        ok(call("PUT", f"stock-fetch/_doc/{i}?refresh=true", doc), "stock fetch doc")
    users = ("admin", "dls", "fls", "mask")
    for enabled in (False, True):
        ok(call("PUT", "stock-fetch/_settings", {"index.fetch.accelerated": enabled}), "toggle fetch")
        results = {user: reads(user, enabled) for user in users}
        if enabled:
            assert results == reference, results
        else:
            reference = results
            assert set(results["admin"]["hits"]) == {"0", "1"} and set(results["dls"]["hits"]) == {"0"}
            assert all("secret" not in part for parts in results["fls"]["hits"].values() for part in parts)
            assert results["mask"]["hits"]["0"][0]["secret"] != "key0"


def fixed_salt(home):
    """The demo configuration draws a random masking salt per node: both sides must hash alike."""
    yml = home / "config/opensearch.yml"
    lines = [l for l in yml.read_text().splitlines() if not l.startswith("plugins.security.compliance.salt")]
    lines.append("plugins.security.compliance.salt: parity-salt-0001")
    yml.write_text("\n".join(lines) + "\n")


def run_side(stock, port, *, fetch_only=False):
    name = ("sec-stock-" if stock else "sec-plugin-") + secrets.token_hex(4)
    # Without 1 and 5: read as "l" and "s", they make "f15" the user "fls",
    # and security refuses a password like the user's name.
    password = "Xy7!" + secrets.token_hex(16).replace("1", "6").replace("5", "7")
    spec = dict(keep=None, zips=[]) if stock else dict(
        keep=["opensearch-security", "opensearch-custom-codecs"], zips=[nodectl.latest_zip()], store_key=True)
    home = Path(nodectl.dist(name, **spec))
    out = {}
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Embeddings)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        tls = configure(home, password)
        fixed_salt(home)
        os.environ["NODECTL_SECURITY"] = "1"
        nodectl.run(name, name, port, transport=port + 100, heap="2g", wait=False)
        call = client(tls, password, port)
        for _ in range(240):
            if not nodectl.pid(name):
                raise RuntimeError(nodectl._tail_errors(name))
            try:
                if call("GET", "_cluster/health?wait_for_status=yellow&timeout=1s")[0] == 200:
                    break
            except urllib.error.URLError:
                pass
            time.sleep(1)
        else:
            raise RuntimeError(nodectl._tail_errors(name))
        setup_security(call, password)
        if not stock:
            stock_fetch(call)
            if fetch_only:
                print("Stock-writer search and multi-get passed under Security")
                return out
        knn_models(call, out)
        semantic(call, deploy_model(call, f"http://127.0.0.1:{server.server_port}/v1/embeddings"), out)
        hot_tier(call, out)
        return out
    finally:
        server.shutdown()
        if os.environ.get("KEEP_NODES"):
            print("kept", name, home, port, password, file=sys.stderr)
        else:
            nodectl.rm(name)
            shutil.rmtree(home)


def side(stock, port):
    """One side's outcomes, cached in CACHE_DIR when set (re-running the plugin side alone after a fix)."""
    cache = os.environ.get("CACHE_DIR")
    path = cache and os.path.join(cache, "stock.json" if stock else "plugin.json")
    if path and stock and os.path.isfile(path):
        return json.load(open(path))
    out = json.loads(json.dumps(run_side(stock, port), default=str))
    if path:
        json.dump(out, open(path, "w"), indent=1)
    return out


# Where the plugin is stricter than stock on purpose: these must find nothing.
STRICTER = {
    f"semantic {q} as fls": "stock k-NN still ranks by an embedding the role's field-level rule hides; "
                            "here a hidden vector field is absent like any hidden field"
    for q in ("neural", "neural k")
}


def main():
    if sys.argv[1:] == ["--stock-fetch"]:
        run_side(False, 19361, fetch_only=True)
        return
    stock = side(True, 19360)
    plugin = side(False, 19361)
    diffs = [k for k in stock if json.dumps(stock[k], default=str) != json.dumps(plugin.get(k), default=str)]
    # Stock's delete updates the model metadata as the caller or as the system, depending on which thread its
    # previous step answered on: knn_full_access lacks that permission, so stock's delete fails at random.
    if stock.get("delete as knn_full") == [403, "security_exception"] and plugin.get("delete as knn_full") == [200, None]:
        print("STOCK RACE delete as knn_full: stock refused on its metadata update")
        diffs = [k for k in diffs if k not in ("delete as knn_full", "get after delete")]
    for k in [k for k in diffs if k in STRICTER and plugin.get(k) == [200, [], 0, {}]]:
        print("STRICTER", k, "--", STRICTER[k])
        diffs.remove(k)
    diffs += [k for k in plugin if k not in stock]
    for k in diffs:
        print("DIFF", k, "\n  stock: ", json.dumps(stock.get(k), default=str)[:400], "\n  plugin:", json.dumps(plugin.get(k), default=str)[:400])
    print(f"{len(stock)} checks, {len(diffs)} differences")
    sys.exit(1 if diffs else 0)


if __name__ == "__main__":
    main()
