#!/usr/bin/env python3
"""ml-commons through the accelerated-search plugin against stock ml-commons.

Starts a node of the pinned OpenSearch image with the accelerated-search plugin (the
bundled plugins removed, ml-commons among them) and, unless --stock names a
running one, a stock node with ml-commons. Both run the same calls of the
model registry, deploy and predict APIs on the fixtures/ml models, which this
script serves over HTTP, and the answers are compared:

  groups     register, duplicate name, get, update, search, delete
  register   a model at a URL, into a named group or a new one; the task and
             the model document stock writes
  deploy     the task, the model's state, predict before and after
  predict    every fixture text under every model and pooling mode: the same
             vectors (relative 2e-5) or the same error status; target_response
  sparse     a SPARSE_TOKENIZE model (fixtures/ml tokenizer + an idf.json):
             the token weights by token and by token id
  encoding   a SPARSE_ENCODING ONNX model: token weights by token and by id,
             result filters, bad parameters
  similarity a TEXT_SIMILARITY cross-encoder: scores, bytes, bad inputs
  asymmetric query/passage prefixes, missing content types, result filters
  torchscript TorchScript models: sentence-transformers and Hugging Face text
             embedding (every pooling mode), sparse encoding, cross-encoder
  modelops   model update, register_meta + upload_chunk, profile and stats
  placement  default, empty and explicitly enabled deployment plans
  pretrained models registered by name (needs network: --proxy-truststore; not in the default run)
  agents     the agent registry (register, get, update, search, delete) and the tool catalogue
  highlighter the sentence highlighting model: highlights, chunks, refusals (same network need, not in the default run)
  tasks      delete while deployed, undeploy, delete, get after delete, tasks

A stock node needs libtorch for DJL, which it downloads from publish.djl.ai
unless --libtorch names a local libtorch directory (DJL's
pytorch/<version>-cpu-linux-x86_64 layout, PyTorch 2.5.1). The plugin's node
finds or downloads its own the same way, unless --our-libtorch names one
(scripts/fetch-libtorch.sh fetches it), given as PYTORCH_LIBRARY_PATH.

  scripts/check-ml-plugin.py [--stock http://localhost:9200] [--libtorch DIR] [--our-libtorch DIR]
                             [--keep] [--proxy-truststore P12] [--only groups,sparse,encoding,similarity,asymmetric,torchscript,models,tasks,remote,pretrained,modelops,placement,extractive,disk,limits,interrupted,highlighter,agents]

Needs the plugin zip in opensearch-plugin/build/distributions
(`gradle -p opensearch-plugin bundlePlugin`).
"""
from contextlib import ExitStack, contextmanager
import argparse, base64, glob, hashlib, http.server, importlib.util, io, json, os, shutil, subprocess, sys, threading, time, zipfile
import struct, urllib.error, urllib.request
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "opensearch-plugin", "e2e"))
import nodectl  # noqa: E402  (nodes are plain processes, no Docker)
VERSION = "3.9.0"
OURS = ("ml-check-rust", 19231)
STOCK = ("ml-check-stock", 19232)
SERVE = 8766
TOLERANCE = 2e-5
# Names carry the run's time, so that a reused --stock node's earlier models and groups do not count.
RUN = str(int(time.time()))

spec = importlib.util.spec_from_file_location("golden", os.path.join(ROOT, "scripts", "ml-golden.py"))
golden = importlib.util.module_from_spec(spec)
spec.loader.exec_module(golden)
spec = importlib.util.spec_from_file_location("remote_check", os.path.join(ROOT, "scripts", "ml-remote-check.py"))
remote_check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(remote_check)
spec = importlib.util.spec_from_file_location("modelops_check", os.path.join(ROOT, "scripts", "ml-modelops-check.py"))
modelops_check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(modelops_check)
spec = importlib.util.spec_from_file_location("agents_check", os.path.join(ROOT, "scripts", "ml-agents-check.py"))
agents_check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(agents_check)
spec = importlib.util.spec_from_file_location("highlighter_check", os.path.join(ROOT, "scripts", "ml-highlighter-check.py"))
highlighter_check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(highlighter_check)
spec = importlib.util.spec_from_file_location("pretrained_check", os.path.join(ROOT, "scripts", "ml-pretrained-check.py"))
pretrained_check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pretrained_check)

SETTINGS = {"persistent": {
    "plugins.ml_commons.only_run_on_ml_node": False,
    "plugins.ml_commons.allow_registering_model_via_url": True,
    "plugins.ml_commons.native_memory_threshold": 100,
    "plugins.ml_commons.jvm_heap_memory_threshold": 100,
    "plugins.ml_commons.max_model_on_node": 100}}


class Node:
    def __init__(self, url):
        self.url = url.rstrip("/")

    def call(self, method, path, body=None, headers=None):
        """(status, json) of one call."""
        r = urllib.request.Request(self.url + path, data=None if body is None else json.dumps(body).encode(),
                                   method=method, headers={"Content-Type": "application/json", **(headers or {})})
        try:
            with urllib.request.urlopen(r, timeout=300) as f:
                return f.status, json.loads(f.read() or b"null")
        except urllib.error.HTTPError as e:
            raw = e.read()
            try:
                return e.code, json.loads(raw)
            except ValueError:
                return e.code, raw.decode(errors="replace")

    def ok(self, method, path, body=None):
        status, r = self.call(method, path, body)
        if status != 200:
            raise RuntimeError(f"{self.url} {method} {path}: {status} {r}")
        return r

    def task(self, task_id):
        for _ in range(3000):
            t = self.ok("GET", f"/_plugins/_ml/tasks/{task_id}")
            if t["state"] in ("COMPLETED", "FAILED", "COMPLETED_WITH_ERROR"):
                return t
            time.sleep(0.2)
        raise RuntimeError(f"task {task_id} did not finish")


# JVM flags and a mount that send both nodes' downloads through the HTTPS proxy (--proxy-truststore).
JAVA_EXTRA, MOUNT_EXTRA = "", ()


def proxy_opts():
    """KEEP_JAVA_TOOL_OPTIONS=1: the -D flags (HTTPS proxy, truststore) of this shell's JAVA_TOOL_OPTIONS
    for the node, so DJL can download libtorch where egress goes through a TLS-intercepting proxy."""
    if not os.environ.get("KEEP_JAVA_TOOL_OPTIONS"):
        return []
    return [o for o in os.environ.get("JAVA_TOOL_OPTIONS", "").split() if o.startswith("-D") and "|" not in o]


def start(name, port, image, env=(), mounts=()):
    """Start node NAME on a nodectl variant (`plugin`, or `stock`). A mount `host:container[:ro]`
    of the old container run is a path now: its container path in env and JVM flags becomes the host's."""
    paths = {m.split(":")[1]: m.split(":")[0] for m in tuple(mounts) + MOUNT_EXTRA}

    def real(text):
        for container, host in paths.items():
            text = text.replace(container, host)
        return text
    env = [real(e) for e in env]
    nodectl.run(name, image, port, transport=port + 100, heap="1g",
                settings=[e for e in env if "." in e.split("=")[0]],
                env=[e for e in env if "." not in e.split("=")[0]],
                java_opts=real(JAVA_EXTRA).split() + proxy_opts(), wait=False)


def wait(node):
    for _ in range(150):
        try:
            if node.ok("GET", "/_cluster/health")["status"] in ("green", "yellow"):
                return
        except Exception:
            pass
        time.sleep(2)
    sys.exit(f"node {node.url} did not start")


def serve(zips):
    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            body = zips[self.path.strip("/").removesuffix(".zip")]
            self.send_response(200)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *args):
            pass

    server = http.server.ThreadingHTTPServer(("0.0.0.0", SERVE), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()


def same_flags(a, b):
    """Python considers True == 1 even in nested task and model documents."""
    if isinstance(a, bool) or isinstance(b, bool):
        return a is b
    if isinstance(a, dict) and isinstance(b, dict):
        return all(same_flags(a[k], b[k]) for k in a.keys() & b.keys())
    if isinstance(a, (tuple, list)) and isinstance(b, (tuple, list)):
        return all(same_flags(x, y) for x, y in zip(a, b))
    return True


class Check:
    def __init__(self):
        self.rows, self.failed = 0, []

    def section(self, name, run):
        before = self.rows
        failures = len(self.failed)
        run()
        count = self.rows - before
        if not count:
            raise RuntimeError(f"{name} ran no stock comparisons")
        print(f"{name}: {count} comparisons, {len(self.failed) - failures} mismatches", flush=True)

    def same(self, what, ours, stock):
        self.rows += 1
        if ours != stock or not same_flags(ours, stock):
            self.failed.append(f"{what}: ours {ours!r} stock {stock!r}")

    def true(self, what, cond, detail=""):
        self.rows += 1
        if not cond:
            self.failed.append(f"{what}: {detail}")


def reason(r):
    return r["error"]["reason"] if isinstance(r, dict) and "error" in r else r


# Model document fields both nodes must write alike (times and ids differ).
MODEL_FIELDS = [ "algorithm", "model_version", "model_format", "model_state", "model_content_hash_value",
                "model_content_size_in_bytes", "total_chunks", "model_config", "planning_worker_node_count",
                "current_worker_node_count", "deploy_to_all_nodes", "is_hidden"]
TASK_FIELDS = ["task_type", "function_name", "state", "is_async", "error"]


def pick(doc, fields):
    return {f: doc.get(f) for f in fields if f in doc}


def register(node, name, z, model_type, pooling, normalize, group=None, **options):
    body = {"name": f"{name}-{RUN}", "version": "1.0.0", "model_format": "ONNX",
            "model_content_hash_value": hashlib.sha256(z).hexdigest(), "model_content_size_in_bytes": len(z),
            "url": f"http://localhost:{SERVE}/{name}.zip",
            "model_config": {"model_type": model_type, "embedding_dimension": 32,
                             "framework_type": "sentence_transformers", "pooling_mode": pooling,
                             "normalize_result": normalize}}
    body.update(options)
    if group:
        body["model_group_id"] = group
    return node.ok("POST", "/_plugins/_ml/models/_register", body)


def close(a, b):
    if len(a) != len(b):
        return False
    return all(abs(x - y) <= TOLERANCE * max(1.0, abs(y)) for x, y in zip(a, b))


def approx(a, b):
    """Equal, floats within TOLERANCE, byte buffers compared as their little-endian floats."""
    if isinstance(a, bool) or isinstance(b, bool):
        return a is b
    if isinstance(a, dict) and isinstance(b, dict):
        if a.keys() != b.keys():
            return False
        for k in a:
            if k == "byte_buffer" and a.get("data_type") == "INT64":
                if a[k] != b[k]:
                    return False
            elif k == "byte_buffer":
                fa = struct.unpack(f"<{len(base64.b64decode(a[k]['array'])) // 4}f", base64.b64decode(a[k]["array"]))
                fb = struct.unpack(f"<{len(base64.b64decode(b[k]['array'])) // 4}f", base64.b64decode(b[k]["array"]))
                if a[k]["order"] != b[k]["order"] or not close(fa, fb):
                    return False
            elif not approx(a[k], b[k]):
                return False
        return True
    if isinstance(a, (list, tuple)) and isinstance(b, (list, tuple)):
        return len(a) == len(b) and all(approx(x, y) for x, y in zip(a, b))
    if isinstance(a, float) or isinstance(b, float):
        return isinstance(a, (int, float)) and isinstance(b, (int, float)) and close([a], [b])
    return a == b


def answer(r):
    """A call's status with its result, or with its error's type and reason."""
    s, o = r
    if s != 200 and isinstance(o, dict) and "error" in o:
        return s, o["error"].get("type"), o["error"].get("reason")
    return s, o


def onnx_model(n, name, function, z, config=None, fmt="ONNX"):
    body = {"name": f"{name}-{RUN}", "version": "1.0.0", "model_format": fmt, "function_name": function,
            "model_content_hash_value": hashlib.sha256(z).hexdigest(), "model_content_size_in_bytes": len(z),
            "url": f"http://localhost:{SERVE}/{name}.zip"}
    if config:
        body["model_config"] = config
    t = n.task(n.ok("POST", "/_plugins/_ml/models/_register", body)["task_id"])
    mid = t["model_id"]
    dt = n.task(n.ok("POST", f"/_plugins/_ml/models/{mid}/_deploy")["task_id"])
    return mid, [pick(t, TASK_FIELDS), pick(dt, TASK_FIELDS), pick(n.ok("GET", f"/_plugins/_ml/models/{mid}"), MODEL_FIELDS)]


def compare_calls(c, label, ours, stock, z, function, config, calls, fmt="ONNX"):
    out = {}
    for side, n in (("ours", ours), ("stock", stock)):
        mid, rows = onnx_model(n, label, function, z, config, fmt)
        for _, path, body in calls:
            rows.append(answer(n.call("POST", path.replace("<id>", mid), body)))
        n.ok("POST", f"/_plugins/_ml/models/{mid}/_undeploy")
        n.call("DELETE", f"/_plugins/_ml/models/{mid}")
        out[side] = [r if not isinstance(r, tuple) else tuple(x.replace(mid, "<id>") if isinstance(x, str) else x for x in r)
                     for r in rows]
    for i, what in enumerate(["register task", "deploy task", "model"] + [w for w, _, _ in calls]):
        a, b = out["ours"][i], out["stock"][i]
        c.true(f"{label} {what}", approx(a, b), f"ours {json.dumps(a)[:400]} stock {json.dumps(b)[:400]}")


def filter_cases(path):
    cases = [
        ("union", {"target_response": ["missing"], "target_response_positions": [0, 0, -1]}),
        ("name union", {"target_response": ["sentence_embedding"], "target_response_positions": [-1, 12]}),
        ("empty", {"target_response": [], "target_response_positions": []}),
        ("bytes only", {"return_bytes": True, "return_number": False}),
        ("metadata only", {"return_bytes": False, "return_number": False}),
        ("no outputs", {"target_response": ["missing"], "target_response_positions": [99]}),
        ("string index", {"target_response_positions": ["0"]}),
        ("string flag", {"return_number": "false"}),
        ("invalid flag", {"return_number": "unknown"}),
        ("invalid index", {"target_response_positions": ["x"]}),
        ("invalid positions", {"target_response_positions": 0}),
        ("invalid names", {"target_response": "missing"}),
    ]
    return [(f"filter {mode} {name}", path, {"text_docs": ["hello", "the model"], **params})
            for name, fields in cases
            for mode, params in (("flat", fields), ("nested", {"return_bytes": True, "result_filter": fields}))]


def encoding(c, ours, stock, z):
    p = "/_plugins/_ml/_predict/sparse_encoding/<id>"
    calls = [(f"text {i}", p, {"text_docs": [t]}) for i, t in enumerate(golden.TEXTS)]
    calls += [(f"text {i} by id", p, {"text_docs": [t], "parameters": {"sparse_embedding_format": "TOKEN_ID"}})
              for i, t in enumerate(golden.TEXTS)]
    calls += [
        ("two texts", p, {"text_docs": ["hello world", "the model"]}),
        ("lower-case format", p, {"text_docs": ["hello"], "parameters": {"sparse_embedding_format": "token_id"}}),
        ("bad format", p, {"text_docs": ["hello"], "parameters": {"sparse_embedding_format": "BYTES"}}),
        ("content type", p, {"text_docs": ["hello"], "parameters": {"content_type": "query"}}),
        ("target position", p, {"text_docs": ["hello"], "target_response_positions": [0]}),
        ("target name", p, {"text_docs": ["hello"], "target_response": ["output"]}),
        ("no texts", p, {}),
        ("null text", p, {"text_docs": [None]}),
        ("result filter", p, {"text_docs": ["hello"], "result_filter": {"target_response_positions": [1]}}),
        ("text embedding route", "/_plugins/_ml/_predict/text_embedding/<id>", {"text_docs": ["hello"]}),
        ("similarity route", "/_plugins/_ml/_predict/text_similarity/<id>", {"query_text": "q", "text_docs": ["a"]}),
        ("model route", "/_plugins/_ml/models/<id>/_predict", {"text_docs": ["search documents"]}),
    ]
    calls += filter_cases(p)
    compare_calls(c, "tiny-sparse", ours, stock, z, "SPARSE_ENCODING", None, calls)


def similarity(c, ours, stock, z):
    p = "/_plugins/_ml/_predict/text_similarity/<id>"
    calls = [("all texts", p, {"query_text": golden.QUERY, "text_docs": golden.TEXTS}),
             ("empty query", p, {"query_text": "", "text_docs": ["hello"]}),
             ("no query", p, {"text_docs": ["hello"]}),
             ("no docs", p, {"query_text": "q", "text_docs": []}),
             ("filters ignored", p, {"query_text": "q", "text_docs": ["a"], "return_number": False, "target_response": ["x"]}),
             ("model route", "/_plugins/_ml/models/<id>/_predict", {"query_text": "q", "text_docs": ["a b"]}),
             ("model route without docs", "/_plugins/_ml/models/<id>/_predict", {"query_text": "q"}),
             ("text embedding route", "/_plugins/_ml/_predict/text_embedding/<id>", {"text_docs": ["a"]})]
    config = {"model_type": "bert", "embedding_dimension": 1, "framework_type": "huggingface_transformers"}
    compare_calls(c, "tiny-cross-encoder", ours, stock, z, "TEXT_SIMILARITY", config, calls)


def asymmetric(c, ours, stock, z):
    p = "/_plugins/_ml/_predict/text_embedding/<id>"
    config = {"model_type": "bert", "embedding_dimension": 32, "framework_type": "sentence_transformers",
              "pooling_mode": "mean", "normalize_result": True}
    prefixed = dict(config, query_prefix="query: ", passage_prefix="passage: ")
    calls = [("no content type", p, {"text_docs": ["hello"]}),
             ("query", p, {"text_docs": ["hello", "world"], "parameters": {"content_type": "query"}}),
             ("passage", p, {"text_docs": ["hello"], "parameters": {"content_type": "PASSAGE"}}),
             ("no type in parameters", p, {"text_docs": ["hello"], "parameters": {}}),
             ("bad type", p, {"text_docs": ["hello"], "parameters": {"content_type": "doc"}})]
    compare_calls(c, "tiny-bert-prefixed", ours, stock, z, "TEXT_EMBEDDING", prefixed, calls)
    calls = [("parameters without prefixes", p, {"text_docs": ["hello"], "parameters": {"content_type": "query"}}),
             ("no numbers", p, {"text_docs": ["hello"], "return_number": False}),
             ("bytes", p, {"text_docs": ["hello"], "return_bytes": True}),
             ("target position", p, {"text_docs": ["hello"], "target_response_positions": [0]}),
             ("target position missing", p, {"text_docs": ["hello"], "target_response_positions": [3]}),
             ("target other", p, {"text_docs": ["hello"], "target_response": ["other"]}),
             ("null text", p, {"text_docs": ["hello", None]}),
             ("result filter", p, {"text_docs": ["hello"], "result_filter": {"return_number": False}}),
             ("result filter wins", p, {"text_docs": ["hello"], "return_number": False, "result_filter": {}})]
    calls += filter_cases(p)
    compare_calls(c, "tiny-bert-plain", ours, stock, z, "TEXT_EMBEDDING", config, calls)


def torch_zip(name):
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as f:
        f.write(os.path.join(golden.HERE, f"{name}.pt"), f"{name}.pt")
        f.write(os.path.join(golden.HERE, "tokenizer.json"), "tokenizer.json")
    return buf.getvalue()


TORCH_MODELS = ("tiny-st", "tiny-hf", "tiny-sparse-ts", "tiny-cross-ts")


def torchscript(c, ours, stock, zips):
    p = "/_plugins/_ml/_predict/text_embedding/<id>"
    calls = [(f"text {i}", p, {"text_docs": [t]}) for i, t in enumerate(golden.TEXTS)]
    calls += [("bytes", p, {"text_docs": ["hello"], "return_bytes": True}),
              ("sentence embedding only", p, {"text_docs": ["hello"], "target_response": ["sentence_embedding"]}),
              ("positions", p, {"text_docs": ["hello"], "target_response_positions": [0, 3]}),
              ("no numbers", p, {"text_docs": ["hello"], "return_number": False}),
              ("two texts", p, {"text_docs": ["hello world", "the model"]}),
              ("model route", "/_plugins/_ml/models/<id>/_predict", {"text_docs": ["search documents"]})]
    config = {"model_type": "bert", "embedding_dimension": 32, "framework_type": "sentence_transformers"}
    calls += filter_cases(p)
    compare_calls(c, "tiny-st", ours, stock, zips["tiny-st"], "TEXT_EMBEDDING", config, calls, "TORCH_SCRIPT")
    for pooling, normalize in golden.CASES:
        calls = [(f"text {i}", p, {"text_docs": [t]}) for i, t in enumerate(golden.TEXTS)]
        calls.append(("bytes", p, {"text_docs": ["hello"], "return_bytes": True}))
        config = {"model_type": "bert", "embedding_dimension": 32, "framework_type": "huggingface_transformers",
                  "pooling_mode": pooling, "normalize_result": normalize}
        compare_calls(c, f"tiny-hf-{pooling}-{normalize}", ours, stock, zips["tiny-hf"], "TEXT_EMBEDDING", config,
                      calls, "TORCH_SCRIPT")
    p = "/_plugins/_ml/_predict/sparse_encoding/<id>"
    calls = [(f"text {i}", p, {"text_docs": [t]}) for i, t in enumerate(golden.TEXTS)]
    calls += [(f"text {i} by id", p, {"text_docs": [t], "parameters": {"sparse_embedding_format": "TOKEN_ID"}})
              for i, t in enumerate(golden.TEXTS)]
    calls += [("target name", p, {"text_docs": ["hello"], "target_response": ["output"]}),
              ("text embedding route", "/_plugins/_ml/_predict/text_embedding/<id>", {"text_docs": ["hello"]})]
    compare_calls(c, "tiny-sparse-ts", ours, stock, zips["tiny-sparse-ts"], "SPARSE_ENCODING", None, calls, "TORCH_SCRIPT")
    p = "/_plugins/_ml/_predict/text_similarity/<id>"
    calls = [("all texts", p, {"query_text": golden.QUERY, "text_docs": golden.TEXTS}),
             ("empty query", p, {"query_text": "", "text_docs": ["hello"]}),
             ("model route", "/_plugins/_ml/models/<id>/_predict", {"query_text": "q", "text_docs": ["a b"]})]
    config = {"model_type": "bert", "embedding_dimension": 1, "framework_type": "huggingface_transformers"}
    compare_calls(c, "tiny-cross-ts", ours, stock, zips["tiny-cross-ts"], "TEXT_SIMILARITY", config, calls, "TORCH_SCRIPT")


def groups(c, ours, stock):
    rs = {}
    for label, n in (("ours", ours), ("stock", stock)):
        s1, r1 = n.call("POST", "/_plugins/_ml/model_groups/_register", {"name": f"check-group-{RUN}", "description": "d"})
        s2, r2 = n.call("POST", "/_plugins/_ml/model_groups/_register", {"name": f"check-group-{RUN}"})
        gid = r1.get("model_group_id")
        g = n.ok("GET", f"/_plugins/_ml/model_groups/{gid}")
        s3, r3 = n.call("PUT", f"/_plugins/_ml/model_groups/{gid}", {"description": "e"})
        g2 = n.ok("GET", f"/_plugins/_ml/model_groups/{gid}")
        hits = n.ok("POST", "/_plugins/_ml/model_groups/_search", {"query": {"term": {"name.keyword": f"check-group-{RUN}"}}})["hits"]["total"]["value"]
        s4, r4 = n.call("GET", "/_plugins/_ml/model_groups/missing-group")
        s5, _ = n.call("DELETE", f"/_plugins/_ml/model_groups/{gid}")
        s6, _ = n.call("GET", f"/_plugins/_ml/model_groups/{gid}")
        rs[label] = {
            "register": (s1, r1.get("status")), "duplicate": (s2, reason(r2).replace(gid, "<id>")),
            "get": pick(g, ["name", "description", "latest_version", "access"]), "update": (s3, r3),
            "after_update": g2.get("description"), "search": hits, "missing": (s4, reason(r4)),
            "delete": s5, "get_deleted": s6}
    for k in rs["ours"]:
        c.same(f"groups {k}", rs["ours"][k], rs["stock"][k])


def extractive(c, ours, stock, zips):
    config = {"model_type": "bert", "framework_type": "huggingface_transformers"}
    cases = [("a b c", "a b c"), ("the quick brown fox", "the quick brown"), ("unrecognized letters", "unr"),
             ("xxx y z", "xxx"), ("a, b c", "a , b"), ("\u6771\u4eac a b", "[UNK] [UNK] a"), ("x", None)]
    for name, fmt in (("tiny-qa", "ONNX"), ("tiny-qa-ts", "TORCH_SCRIPT")):
        for side, n in (("stock", stock), ("ours", ours)):
            mid, rows = onnx_model(n, name, "QUESTION_ANSWERING", zips[name], config, fmt)
            path = f"/_plugins/_ml/models/{mid}"
            label = f"{side} {name}"
            try:
                c.same(label + " deploy", rows[1]["state"], "COMPLETED")
                for context, expected in cases:
                    result = answer(n.call("POST", f"/_plugins/_ml/_predict/question_answering/{mid}",
                                           {"question": "q", "context": context}))
                    want = ((200, {"inference_results": [{"output": [{"result": expected}]}]}) if expected else
                            (500, "m_l_exception", f"Failed to inference QUESTION_ANSWERING model: {mid}"))
                    c.same(label + " " + context, result, want)
            finally:
                n.call("POST", path + "/_undeploy")
                n.call("DELETE", path)


def interrupted(c, ours, stock, z):
    # Seed the durable record left between starting deployment and writing its outcome.
    key = "plugins.ml_commons.sync_up_job_interval_in_seconds"
    for side, node in (("stock", stock), ("ours", ours)):
        auto = "plugins.ml_commons.model_auto_redeploy.enable"
        prior = node.ok("GET", "/_cluster/settings?flat_settings=true")["transient"]
        mid = node.task(register(node, "tiny-bert", z, "bert", "mean", True)["task_id"])["model_id"]
        model = "/_plugins/_ml/models/" + mid
        doc = "/.plugins-ml-model/_update/" + mid + "?refresh=true"
        plan = {"model_state": "DEPLOYING", "planning_worker_nodes": list(node.ok("GET", "/_nodes")["nodes"]),
                "deploy_to_all_nodes": False, "planning_worker_node_count": 1, "current_worker_node_count": 0}

        def await_state(state, workers):
            for _ in range(70):
                current = node.ok("GET", model)
                if (current.get("model_state"), current.get("current_worker_node_count")) == (state, workers):
                    return
                time.sleep(.5)
            raise AssertionError((side, state, workers, current.get("model_state"), current.get("current_worker_node_count")))

        try:
            node.ok("PUT", "/_cluster/settings", {"transient": {key: 2, auto: False}})
            node.ok("POST", doc, {"doc": dict(plan, last_updated_time=int(time.time() * 1000))})
            time.sleep(4)
            c.same(side + " deployment grace", node.ok("GET", model)["model_state"], "DEPLOYING")
            for stamp in (int(time.time() * 1000) - 60000, int(time.time() * 1000) + 120000):
                node.ok("POST", doc, {"doc": dict(plan, last_updated_time=stamp)})
                await_state("DEPLOY_FAILED", 0)
            retry = node.task(node.ok("POST", model + "/_deploy")["task_id"])
            c.same(side + " retry after interruption", retry["state"], "COMPLETED")
            await_state("DEPLOYED", 1)
            node.ok("POST", doc, {"doc": dict(plan, last_updated_time=int(time.time() * 1000) - 60000)})
            await_state("DEPLOYED", 1)
            output = node.ok("POST", "/_plugins/_ml/_predict/text_embedding/" + mid, {"text_docs": ["hello"]})
            c.same(side + " prediction after recovery", len(output["inference_results"][0]["output"][0]["data"]), 32)
            print(side, "interrupted deployment states matched", flush=True)
        finally:
            node.ok("PUT", "/_cluster/settings", {"transient": {key: prior.get(key), auto: prior.get(auto)}})
            node.call("POST", model + "/_undeploy")
            node.call("DELETE", model)


def stock_model_conflict(path, status, response):
    """The stock coordinator's optimistic update lost a race on this model."""
    if status != 409 or not isinstance(response, dict) or response.get("status") != 409:
        return False
    mid = path.rsplit("/", 1)[-1]
    error = response.get("error")
    if not isinstance(error, dict):
        return False
    cause = error.get("caused_by")
    return (error.get("type") == "status_exception"
            and error.get("reason") == f"Document version conflict updating {mid} in index .plugins-ml-model"
            and isinstance(cause, dict)
            and cause.get("type") == "version_conflict_engine_exception"
            and cause.get("index") == ".plugins-ml-model"
            and str(cause.get("reason")).startswith(f"[{mid}]: version conflict,"))


def duplicate_deploy(node, status, response):
    """The worker can report a duplicate synchronously, before returning a task ID."""
    if status != 500 or not isinstance(response, dict) or response.get("status") != 500:
        return False
    error = response.get("error")
    if not isinstance(error, dict) or error.get("type") != "m_l_exception":
        return False
    workers = node.ok("GET", "/_nodes")["nodes"]
    if len(workers) != 1:
        return False
    reason = json.dumps({next(iter(workers)): "Duplicate deploy model task"}, separators=(",", ":"))
    cause = {"type": "m_l_exception", "reason": reason}
    return error == dict(cause, root_cause=[cause])


def failed_duplicate_task(node, path, response, winner):
    """Require the plugin to have recorded the failed attempt against this model."""
    mid = path.rsplit("/", 1)[-1]
    tasks = node.ok("POST", "/_plugins/_ml/tasks/_search", {
        "query": {"bool": {"filter": [{"term": {"model_id": mid}}, {"term": {"task_type": "DEPLOY_MODEL"}}]}}
    })["hits"]["hits"]
    reason = response["error"]["reason"]
    worker = next(iter(json.loads(reason)))
    matches = [t for t in tasks if t["_id"] != winner and t["_source"].get("model_id") == mid
               and t["_source"].get("task_type") == "DEPLOY_MODEL"]
    if len(matches) != 1:
        raise AssertionError(("missing or ambiguous failed duplicate task", mid, len(matches)))
    # finishTask updates the task asynchronously. Its ID is already visible.
    task = node.task(matches[0]["_id"])
    if (task.get("state") != "FAILED" or task.get("worker_node") != [worker]
            or task.get("error") != reason or task.get("model_id") != mid):
        raise AssertionError(("unexpected duplicate deployment task", mid, task))


def remote_deploy_pair(node, path, *, stock=False):
    """Race two explicit remote loads. A submission arriving after completion is a warm hit."""
    barrier = threading.Barrier(2)

    def submit():
        barrier.wait(timeout=10)
        return node.call("POST", path + "/_deploy")

    with ThreadPoolExecutor(max_workers=2) as pool:
        tasks = [pool.submit(submit) for _ in range(2)]
        replies = [task.result() for task in tasks]
    ids = []
    for status, response in replies:
        if status == 200:
            ids.append(response["task_id"])
        elif not ((stock and stock_model_conflict(path, status, response))
                  or duplicate_deploy(node, status, response)):
            raise AssertionError(("unexpected deployment response", status, response))
    if not ids or len(set(ids)) != len(ids):
        raise AssertionError(("missing or duplicate remote tasks", replies))
    results = [node.task(task_id) for task_id in ids]
    if len(ids) == 1:
        # A node can reject a concurrent update or duplicate load before it
        # returns a task. Require the winner to complete, then resubmit
        # the loser once and still verify two independent task results.
        if results[0]["state"] != "COMPLETED" or results[0].get("error"):
            raise AssertionError(("competing deployment failed", results))
        if not stock:
            if results[0].get("model_id") != path.rsplit("/", 1)[-1] or results[0].get("task_type") != "DEPLOY_MODEL":
                raise AssertionError(("wrong winning deployment", path, results))
            failed_duplicate_task(node, path, next(r for s, r in replies if s == 500), ids[0])
        second = node.ok("POST", path + "/_deploy")["task_id"]
        if second in ids:
            raise AssertionError(("duplicate remote task id", second))
        warm = node.task(second)
        if warm["state"] != "COMPLETED" or warm.get("error"):
            raise AssertionError(("resubmitted deployment failed", warm))
        results.append(warm)
    if not any(t["state"] == "COMPLETED" for t in results):
        raise AssertionError(("neither deployment succeeded", results))
    for task in results:
        if task["state"] == "COMPLETED" and not task.get("error"):
            continue
        if task["state"] != "FAILED" or json.loads(task.get("error", "{}")) != {
                task["worker_node"][0]: "Duplicate deploy model task"}:
            raise AssertionError(("unexpected remote task", task))
    # A duplicate failure must not prevent another explicit deployment.
    retry = node.task(node.ok("POST", path + "/_deploy")["task_id"])
    if retry["state"] != "COMPLETED" or retry.get("error"):
        raise AssertionError(("remote retry", retry))
    prediction = node.ok("POST", path + "/_predict", {"parameters": {"q": "x"}})
    if not prediction.get("inference_results"):
        raise AssertionError(("remote prediction", prediction))


def task_limits(c, ours, stock, z):
    base = "/_plugins/_ml/"
    root = "plugins.ml_commons."
    keys = [root + f"max_{kind}_model_tasks_per_node" for kind in ("deploy", "register")]
    trust = root + "trusted_connector_endpoints_regex"
    auto = root + "model_auto_deploy.enable"
    private = root + "connector.private_ip_enabled"
    url = f"http://localhost:{remote_check.MOCK}/mock"
    error = "exceed max running task limit"
    for side, n in (("stock", stock), ("ours", ours)):
        def settings(values):
            n.ok("PUT", "/_cluster/settings", {"transient": values})

        def submit():
            return n.task(register(n, "tiny-bert", z, "bert", "mean", True)["task_id"])

        prior = n.ok("GET", "/_cluster/settings?flat_settings=true")["transient"]
        original = {key: prior.get(key) for key in keys}
        original[trust] = prior.get(trust)
        original[private] = prior.get(private)
        original[auto] = prior.get(auto)
        path = base + "models/" + submit()["model_id"]
        try:
            settings({keys[0]: 0})
            failed = n.task(n.ok("POST", path + "/_deploy")["task_id"])
            c.same(side + " deployment slots", failed["state"], "FAILED")
            c.same(side + " deployment worker refusal", json.loads(failed.get("error", "{}")), {failed["worker_node"][0]: error})
            settings({keys[0]: 1})
            c.same(side + " deployment slot recovery", n.task(n.ok("POST", path + "/_deploy")["task_id"])["state"], "COMPLETED")
            settings({keys[0]: 0, keys[1]: 0, trust: [url], private: True})
            repeated = n.task(n.ok("POST", path + "/_deploy")["task_id"])
            c.same(side + " warm deployment bypasses slots", repeated["state"], "COMPLETED")
            c.same(side + " warm model remains deployed", n.ok("GET", path)["model_state"], "DEPLOYED")
            task = submit()
            c.same(side + " registration slots", (task["state"], task.get("error")), ("FAILED", error))
            connector = {"name": "remote", "version": "1", "protocol": "http", "credential": {"key": "dummy"},
                         "actions": [{"action_type": "predict", "method": "POST", "url": url, "request_body": "{}"}]}
            status, result = n.call("POST", base + "models/_register", {"name": f"limit-{RUN}", "function_name": "remote",
                                                                        "connector": connector})
            details = result.get("error", {})
            c.same(side + " synchronous registration refusal", (status, details.get("type"), details.get("reason")),
                   (500, "m_l_limit_exceeded_exception", error))
            settings({keys[1]: 1})
            reg = n.ok("POST", base + "models/_register", {"name": f"auto-{RUN}", "function_name": "remote",
                                                           "connector": connector})
            remote = base + "models/" + reg["model_id"]
            try:
                settings({auto: False})
                status, result = n.call("POST", remote + "/_predict", {"parameters": {"q": "x"}})
                c.same(side + " cluster disables implicit deployment", (status, result.get("error", {}).get("reason")),
                       (400, "Model not ready yet. Please deploy the model first."))
                settings({auto: True})
                status, result = n.call("POST", remote + "/_predict", {"parameters": {"q": "x"}})
                c.same(side + " implicit deployment bypasses slots", (status, bool(result.get("inference_results"))), (200, True))
            finally:
                n.call("POST", remote + "/_undeploy")
                n.call("DELETE", remote)
            reg = n.ok("POST", base + "models/_register", {"name": f"manual-{RUN}", "function_name": "remote",
                       "connector": connector, "deploy_setting": {"is_auto_deploy_enabled": False}})
            remote = base + "models/" + reg["model_id"]
            try:
                status, result = n.call("POST", remote + "/_predict", {"parameters": {"q": "x"}})
                c.same(side + " model disables implicit deployment", (status, result.get("error", {}).get("reason")),
                       (400, "Auto deployment disabled for this model, please deploy model first Model ID: " + reg["model_id"]))
                settings({keys[0]: 2})
                remote_deploy_pair(n, remote, stock=side == "stock")
            finally:
                n.call("POST", remote + "/_undeploy")
                n.call("DELETE", remote)
            task = submit()
            c.same(side + " registration slot recovery", task["state"], "COMPLETED")
            if "model_id" in task:
                n.call("DELETE", base + "models/" + task["model_id"])
        finally:
            settings(original)
            n.call("POST", path + "/_undeploy")
            n.call("DELETE", path)


def disk_breaker(c, ours, stock, z):
    key = "plugins.ml_commons.disk_free_space_threshold"
    error = "Disk Circuit Breaker is open, please check your resources!"
    for side, n in (("stock", stock), ("ours", ours)):
        prior = n.ok("GET", "/_cluster/settings?flat_settings=true")["transient"].get(key)
        mid = n.task(register(n, "tiny-bert", z, "bert", "mean", True)["task_id"])["model_id"]
        path = f"/_plugins/_ml/models/{mid}"
        try:
            n.task(n.ok("POST", path + "/_deploy")["task_id"])
            n.ok("PUT", "/_cluster/settings", {"transient": {key: "100tb"}})
            status, body = n.call("POST", path + "/_predict", {"text_docs": ["hello"]})
            c.same(side + " disk predict", (status, body.get("error", {}).get("reason")), (429, error))
            c.same(side + " disk exception", body.get("error", {}).get("type"), "circuit_breaking_exception")
            n.ok("POST", path + "/_undeploy")
            task = n.task(n.ok("POST", path + "/_deploy")["task_id"])
            c.same(side + " disk deploy", task["state"], "FAILED")
            c.same(side + " disk worker", json.loads(task.get("error", "{}")), {task["worker_node"][0]: error})
            task = n.task(register(n, "tiny-bert", z, "bert", "mean", True)["task_id"])
            c.same(side + " disk register", (task["state"], task.get("error")), ("FAILED", error))
            n.ok("PUT", "/_cluster/settings", {"transient": {key: "0b"}})
            c.same(side + " restored deployment", n.task(n.ok("POST", path + "/_deploy")["task_id"])["state"], "COMPLETED")
            c.same(side + " restored prediction", n.call("POST", path + "/_predict", {"text_docs": ["hello"]})[0], 200)
        finally:
            n.ok("PUT", "/_cluster/settings", {"transient": {key: prior}})
            n.call("POST", path + "/_undeploy")
            n.call("DELETE", path)


def placement(c, ours, stock, z):
    key = "plugins.ml_commons.allow_custom_deployment_plan"
    for side, n in (("ours", ours), ("stock", stock)):
        node = next(iter(n.ok("GET", "/_nodes")["nodes"]))
        settings = n.ok("GET", "/_cluster/settings?flat_settings=true")
        prior = settings["transient"].get(key)
        try:
            for enabled, targets in ((False, [node]), (False, []), (True, [node])):
                n.ok("PUT", "/_cluster/settings", {"transient": {key: enabled}})
                task = n.task(register(n, "tiny-bert", z, "bert", "mean", True)["task_id"])
                path = "/_plugins/_ml/models/" + task["model_id"]
                label = f"{side} deployment enabled={enabled}, targets={len(targets)}"
                try:
                    status, response = n.call("POST", path + "/_deploy", {"node_ids": targets})
                    if status == 200:
                        state = n.task(response["task_id"])["state"]
                        model = n.ok("GET", path)
                        observed = (state, model.get("deploy_to_all_nodes"), model.get("planning_worker_nodes"))
                    else:
                        observed = (status, reason(response))
                    expected = (400, "Don't allow custom deployment plan") if targets and not enabled else (
                        "COMPLETED", None if targets else True, [node])
                    c.same(label, observed, expected)
                finally:
                    n.call("POST", path + "/_undeploy")
                    n.call("DELETE", path)
        finally:
            n.ok("PUT", "/_cluster/settings", {"transient": {key: prior}})


@contextmanager
def paused_sync(ours, stock):
    # A stale MLSyncUpCron routing snapshot can overwrite a successful
    # undeploy or remove the worker during a live model update. Isolate writes,
    # as in ml-remote-check. The interrupted section exercises reconciliation.
    key = "plugins.ml_commons.sync_up_job_interval_in_seconds"
    with ExitStack() as restore:
        for node in (ours, stock):
            prior = node.ok("GET", "/_cluster/settings?flat_settings=true")["transient"].get(key)
            restore.callback(node.ok, "PUT", "/_cluster/settings", {"transient": {key: prior}})
            node.ok("PUT", "/_cluster/settings", {"transient": {key: 0}})
        yield


def models(c, ours, stock, zips):
    with paused_sync(ours, stock):
        compare_models(c, ours, stock, zips)


def modelops(c, ours, stock, zips):
    with paused_sync(ours, stock):
        modelops_check.modelops(c, ours, stock, zips, register, RUN)


def compare_models(c, ours, stock, zips):
    texts = golden.TEXTS
    for name, model_type in golden.MODELS:
        z = zips[name]
        for pooling, normalize in golden.CASES:
            label = f"{name} {pooling} {normalize}"
            state = {}
            for side, n in (("ours", ours), ("stock", stock)):
                r = register(n, name, z, model_type, pooling, normalize)
                t = n.task(r["task_id"])
                mid = t.get("model_id")
                m = n.ok("GET", f"/_plugins/_ml/models/{mid}")
                before = n.call("POST", f"/_plugins/_ml/_predict/text_embedding/{mid}", {"text_docs": ["hi"]})
                d = n.ok("POST", f"/_plugins/_ml/models/{mid}/_deploy")
                dt = n.task(d["task_id"])
                md = n.ok("GET", f"/_plugins/_ml/models/{mid}")
                outs = []
                for text in texts:
                    s, o = n.call("POST", f"/_plugins/_ml/_predict/text_embedding/{mid}", {"text_docs": [text]})
                    outs.append((s, o))
                s_t, o_t = n.call("POST", f"/_plugins/_ml/models/{mid}/_predict",
                                  {"text_docs": ["hello world"], "target_response": ["sentence_embedding"]})
                s_del, r_del = n.call("DELETE", f"/_plugins/_ml/models/{mid}")
                u = n.ok("POST", f"/_plugins/_ml/models/{mid}/_undeploy")
                mu = n.ok("GET", f"/_plugins/_ml/models/{mid}")
                c.same(f"{label} {side} post-undeploy state", mu.get("model_state"), "UNDEPLOYED")
                s_d2, _ = n.call("DELETE", f"/_plugins/_ml/models/{mid}")
                s_g, r_g = n.call("GET", f"/_plugins/_ml/models/{mid}")
                state[side] = dict(register=(r.get("status"), pick(t, TASK_FIELDS)), model=pick(m, MODEL_FIELDS),
                                   before=(before[0], reason(before[1])), deploy=(d.get("status"), d.get("task_type")),
                                   deploy_task=pick(dt, TASK_FIELDS), deployed=pick(md, MODEL_FIELDS), outs=outs,
                                   target=(s_t, o_t), delete_deployed=(s_del, reason(r_del)),
                                   undeploy=sorted(v["stats"][mid] for v in u.values()),
                                   undeployed=pick(mu, ["model_state", "planning_worker_node_count", "current_worker_node_count"]),
                                   delete=s_d2, get_deleted=(s_g, reason(r_g).replace(mid, "<id>")))
            a, b = state["ours"], state["stock"]
            for k in ("register", "model", "before", "deploy", "deploy_task", "deployed", "delete_deployed",
                      "undeploy", "undeployed", "delete", "get_deleted"):
                c.same(f"{label} {k}", a[k], b[k])
            for i, ((sa, oa), (sb, ob)) in enumerate(zip(a["outs"], b["outs"])):
                if sa != 200 or sb != 200:
                    c.same(f"{label} text {i} status", sa, sb)
                    continue
                ta, tb = oa["inference_results"][0]["output"][0], ob["inference_results"][0]["output"][0]
                c.same(f"{label} text {i} tensor", {k: ta[k] for k in ("name", "data_type", "shape")},
                       {k: tb[k] for k in ("name", "data_type", "shape")})
                c.true(f"{label} text {i} vector", close(ta["data"], tb["data"]), f"{ta['data'][:4]} vs {tb['data'][:4]}")
            c.same(f"{label} target_response status", a["target"][0], b["target"][0])


IDF = {"search": 3.25, "documents": 1.5, "model": 0.75, "##s": 2.0}
SPARSE_TEXTS = ["search documents models search", "", "the model", "Neural search finds documents by meaning",
                "café über straße naïve"]


def sparse_zip():
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as f:
        f.write(os.path.join(golden.HERE, "tokenizer.json"), "tokenizer.json")
        f.writestr("idf.json", json.dumps(IDF))
    return buf.getvalue()


def sparse(c, ours, stock, z):
    out = {}
    for side, n in (("ours", ours), ("stock", stock)):
        r = n.ok("POST", "/_plugins/_ml/models/_register", {
            "name": f"sparse-{RUN}", "version": "1.0.0", "model_format": "TORCH_SCRIPT", "function_name": "SPARSE_TOKENIZE",
            "model_content_hash_value": hashlib.sha256(z).hexdigest(), "model_content_size_in_bytes": len(z),
            "url": f"http://localhost:{SERVE}/sparse.zip"})
        t = n.task(r["task_id"])
        mid = t["model_id"]
        dt = n.task(n.ok("POST", f"/_plugins/_ml/models/{mid}/_deploy")["task_id"])
        m = n.ok("GET", f"/_plugins/_ml/models/{mid}")
        rows = [pick(t, TASK_FIELDS), pick(dt, TASK_FIELDS), pick(m, MODEL_FIELDS)]
        for fmt in (None, "TOKEN_ID"):
            body = {"text_docs": SPARSE_TEXTS}
            if fmt:
                body["parameters"] = {"sparse_embedding_format": fmt}
            rows.append(n.call("POST", f"/_plugins/_ml/_predict/sparse_tokenize/{mid}", body))
        n.ok("POST", f"/_plugins/_ml/models/{mid}/_undeploy")
        out[side] = rows
    for i, what in enumerate(["register task", "deploy task", "model", "predict by token", "predict by id"]):
        c.same(f"sparse {what}", out["ours"][i], out["stock"][i])


def tasks(c, ours, stock):
    for path in ("/_plugins/_ml/tasks/missing-task",):
        sa, ra = ours.call("GET", path)
        sb, rb = stock.call("GET", path)
        c.same(f"GET {path}", (sa, reason(ra)), (sb, reason(rb)))
    for side in (ours, stock):
        side.ok("POST", "/_plugins/_ml/tasks/_search", {"query": {"match_all": {}}})
    sa, ra = ours.call("POST", "/_plugins/_ml/models/_register", {"name": "x"})
    sb, rb = stock.call("POST", "/_plugins/_ml/models/_register", {"name": "x"})
    c.same("register without format", (sa, reason(ra)), (sb, reason(rb)))
    sa, ra = ours.call("POST", "/_plugins/_ml/_predict/text_embedding/missing-model", {"text_docs": ["a"]})
    sb, rb = stock.call("POST", "/_plugins/_ml/_predict/text_embedding/missing-model", {"text_docs": ["a"]})
    c.same("predict missing model", (sa, reason(ra)), (sb, reason(rb)))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--stock")
    ap.add_argument("--libtorch")
    ap.add_argument("--our-libtorch")
    ap.add_argument("--keep", action="store_true")
    ap.add_argument("--only", help="comma-separated sections to run (default: all)")
    ap.add_argument("--proxy-truststore", help="PKCS12 truststore (password changeit) holding the HTTPS proxy's CA: "
                    "both nodes then download through $HTTPS_PROXY, which the pretrained section needs")
    a = ap.parse_args()
    if a.proxy_truststore:
        global JAVA_EXTRA, MOUNT_EXTRA
        host, port = os.environ["HTTPS_PROXY"].rsplit("//", 1)[1].rsplit("@", 1)[-1].rsplit(":", 1)
        JAVA_EXTRA = (f" -Xms3g -Xmx3g -Dhttps.proxyHost={host} -Dhttps.proxyPort={port} -Djavax.net.ssl.trustStore=/proxy-ts.p12"
                      " -Djavax.net.ssl.trustStorePassword=changeit -Djavax.net.ssl.trustStoreType=PKCS12")
        MOUNT_EXTRA = (f"{os.path.abspath(a.proxy_truststore)}:/proxy-ts.p12:ro",)
    zips_dir = glob.glob(os.path.join(ROOT, "opensearch-plugin", "build", "distributions", "accelerated-search-*.zip"))
    if not zips_dir:
        sys.exit("no plugin zip: run gradle -p opensearch-plugin bundlePlugin")
    image = "plugin"  # the nodectl variant: the pinned OpenSearch with the built plugin zip
    if a.our_libtorch:
        start(OURS[0], OURS[1], image, ("PYTORCH_LIBRARY_PATH=/opt/libtorch",),
              (f"{os.path.abspath(a.our_libtorch)}:/opt/libtorch",))
    else:
        start(OURS[0], OURS[1], image)
    if a.stock:
        stock = Node(a.stock)
    else:
        env, mounts = (), ()
        if a.libtorch:
            flavor = "cpu-precxx11" if "cpu-precxx11" in os.path.basename(os.path.normpath(a.libtorch)) else "cpu"
            env = ("PYTORCH_LIBRARY_PATH=/opt/libtorch", "PYTORCH_VERSION=2.5.1", f"PYTORCH_FLAVOR={flavor}")
            mounts = (f"{os.path.abspath(a.libtorch)}:/opt/libtorch",)
        start(STOCK[0], STOCK[1], "stock", env, mounts)
        stock = Node(f"http://localhost:{STOCK[1]}")
    ours = Node(f"http://localhost:{OURS[1]}")
    zips = {name: golden.model_zip(name) for name, _ in golden.MODELS}
    zips["sparse"] = sparse_zip()
    zips["tiny-qa"] = golden.model_zip("tiny-qa")
    zips["tiny-qa-ts"] = torch_zip("tiny-qa-ts")
    zips["tiny-highlight"] = torch_zip("tiny-highlight")
    highlight = dict(highlighter_check.REGISTER, name=f"tiny-highlight-{RUN}",
                     url=f"http://localhost:{SERVE}/tiny-highlight.zip",
                     model_content_hash_value=hashlib.sha256(zips["tiny-highlight"]).hexdigest())
    for name in (golden.SPARSE, golden.CROSS):
        zips[name] = golden.model_zip(name)
    zips["tiny-bert-prefixed"] = zips["tiny-bert-plain"] = zips["tiny-bert"]
    for name in TORCH_MODELS:
        zips[name] = torch_zip(name)
    for pooling, normalize in golden.CASES:
        zips[f"tiny-hf-{pooling}-{normalize}"] = zips["tiny-hf"]
    serve(zips)
    c = Check()
    try:
        for n in (ours, stock):
            wait(n)
            n.ok("PUT", "/_cluster/settings", SETTINGS)
        sections = {
            # Profile and stats include all live models and cumulative counters.
            # Compare them on clean nodes before the other sections leave state.
            "modelops": lambda: modelops(c, ours, stock, zips),
            "groups": lambda: groups(c, ours, stock),
            "sparse": lambda: sparse(c, ours, stock, zips["sparse"]),
            "encoding": lambda: encoding(c, ours, stock, zips[golden.SPARSE]),
            "similarity": lambda: similarity(c, ours, stock, zips[golden.CROSS]),
            "asymmetric": lambda: asymmetric(c, ours, stock, zips["tiny-bert"]),
            "torchscript": lambda: torchscript(c, ours, stock, zips),
            "models": lambda: models(c, ours, stock, zips),
            "tasks": lambda: tasks(c, ours, stock),
            "remote": lambda: remote_check.remote(c, ours, stock, RUN),
            "limits": lambda: task_limits(c, ours, stock, zips["tiny-bert"]),
            "interrupted": lambda: interrupted(c, ours, stock, zips["tiny-bert"]),
            "disk": lambda: disk_breaker(c, ours, stock, zips["tiny-bert"]),
            "extractive": lambda: extractive(c, ours, stock, zips),
            "placement": lambda: placement(c, ours, stock, zips["tiny-bert"]),
            "pretrained": lambda: pretrained_check.pretrained(c, ours, stock, close),
            "agents": lambda: agents_check.agents(c, ours, stock, remote_check),
            "sentences": lambda: highlighter_check.highlighter(c, ours, stock, close, highlight, remote_check, RUN),
            "highlighter": lambda: highlighter_check.highlighter(c, ours, stock, close),
        }
        selected = (a.only.split(",") if a.only else [k for k in sections if k not in ("pretrained", "highlighter")])
        if {'agents', 'remote', 'limits', 'sentences'}.intersection(selected):
            remote_check.serve_mock()
        for name in selected:
            c.section(name, sections[name])
    finally:
        for f in c.failed:
            print("MISMATCH", f)
        if not a.keep:
            for _n in [OURS[0]] + ([] if a.stock else [STOCK[0]]):
                nodectl.rm(_n)
    print(f"check-ml-plugin: {c.rows - len(c.failed)}/{c.rows} rows match stock")
    sys.exit(1 if c.failed else 0)


if __name__ == "__main__":
    main()
