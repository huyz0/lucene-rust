"""The `highlighter` section of check-ml-plugin.py: the sentence highlighting model.

Registers OpenSearch's semantic highlighter (by its published URL; by name stock refuses it) on both nodes, deploys
it and compares the answers to `question_answering` predict calls: the
highlighted sentences with their positions and offsets, contexts with
abbreviations, quotes and non-ASCII text, a context longer than one chunk,
and the refusals. The nodes download the 439 MB model from
artifacts.opensearch.org, so this section needs network access from both
(see --proxy-truststore) and is not part of the default run.
"""
import json

URL = ("https://artifacts.opensearch.org/models/ml-models/amazon/sentence-highlighting/"
       "opensearch-semantic-highlighter-v1/1.0.0/torch_script/"
       "sentence-highlighting_opensearch-semantic-highlighter-v1-1.0.0-torch_script.zip")
REGISTER = {
    "name": "opensearch-semantic-highlighter-v1", "version": "1.0.0", "function_name": "QUESTION_ANSWERING",
    "model_format": "TORCH_SCRIPT", "url": URL,
    "model_content_hash_value": "bb647ba4eaace03b3441059d372050a0786c9e063af50b2e3a113fd401760a86",
    "model_config": {"model_type": "sentence_highlighting", "framework_type": "huggingface_transformers"},
}

WEATHER = "The weather is nice, it is beautiful day. The sun is shining. The sky is blue."
LONG = " ".join(
    f"Sentence number {i} talks about {t}." for i, t in enumerate(
        ["cats", "the weather", "engines", "gardens", "the stock market", "rivers", "bread", "music"] * 40))

CASES = {
    "weather": {"question": "How is the weather?", "context": WEATHER},
    "unrelated": {"question": "What is the capital of France?", "context": WEATHER},
    "abbreviations": {"question": "Who visited the office?",
                      "context": "Dr. Smith visited the office on Monday. Mrs. Jones stayed home. "
                                 "The visit, i.e. the tour, ended at noon. Prof. Lee called e.g. at five."},
    "quotes": {"question": "What did he say?",
               "context": "He said \"we should go.\" Then he left the room. \"Why?\" she asked. It was late!"},
    "unicode": {"question": "Où est le chat ?",
                "context": "Le chat dort sur le canapé. 猫はソファで寝ています。 The dog barks \U0001F600 loudly. Café noir."},
    "initials": {"question": "Who is J.R. Smith?", "context": "It was J.R. Smith who came. He is a baker. U.S.A. is far."},
    "one sentence": {"question": "weather", "context": "no end mark here"},
    "whitespace": {"question": "weather", "context": "  The sun.\n\n  The   rain?  \t Yes! "},
    "empty context": {"question": "weather", "context": ""},
    "long context": {"question": "What is said about the stock market?", "context": LONG},
    "long context other": {"question": "Tell me about bread", "context": LONG},
    "no question": {"context": WEATHER},
    "no context": {"question": "weather"},
    "null question": {"question": None, "context": WEATHER},
    "null context": {"question": "weather", "context": None},
    "empty question": {"question": "", "context": WEATHER},
    "blank question": {"question": "  ", "context": WEATHER},
    "blank context": {"question": "weather", "context": "   "},
    "numeric question": {"question": 5, "context": WEATHER},
    "numeric context": {"question": "weather", "context": 5},
    "list context": {"question": "weather", "context": ["a"]},
    "boolean question": {"question": True, "context": WEATHER},
    "map context": {"question": "weather", "context": {"a": 1}},
    "list question only": {"question": ["a"]},
    "both empty": {"question": "", "context": ""},
    "both null": {"question": None, "context": None},
    "float question": {"question": 1.5, "context": "The sun is out. Rain."},
    "extra field": {"question": "How is the weather?", "context": WEATHER, "extra": 1},
}


def answer(n, mid, path, body):
    """The status and the body (or error reason), with the model's id masked."""
    s, o = n.call("POST", path.replace("{id}", mid), body)
    if s != 200:
        o = o.get("error", {}).get("reason", o) if isinstance(o, dict) else o
    return {"status": s, "body": json.loads(json.dumps(o).replace(mid, "<id>"))}


def highlighter(c, ours, stock, close, registration=REGISTER, remote=None, run=None):
    ids = {}
    for side, n in (("ours", ours), ("stock", stock)):
        s, r = n.call("POST", "/_plugins/_ml/models/_register", registration)
        assert s == 200, r
        t = n.task(r["task_id"])
        assert t.get("model_id"), t
        ids[side] = t["model_id"]
        d = n.ok("POST", f"/_plugins/_ml/models/{ids[side]}/_deploy")
        t = n.task(d["task_id"])
        assert t["state"] == "COMPLETED", t
    paths = {
        "predict": "/_plugins/_ml/_predict/question_answering/{id}",
        "predict by model path": "/_plugins/_ml/models/{id}/_predict",
        "wrong algorithm": "/_plugins/_ml/_predict/text_embedding/{id}",
    }
    for label, body in CASES.items():
        got = {side: answer(n, ids[side], paths["predict"], body) for side, n in (("ours", ours), ("stock", stock))}
        if label == "weather" and registration is not REGISTER:
            c.true("sentence fixture returned both ends of the context", got["stock"]["status"] == 200
                   and all(text in json.dumps(got["stock"]) for text in ("The weather is nice", "The sky is blue")), str(got["stock"]))
        c.same(f"highlighter {label}", got["ours"], got["stock"])
    body = {"question": "How is the weather?", "context": WEATHER}
    for label in ("predict by model path",):
        got = {side: answer(n, ids[side], paths[label], body) for side, n in (("ours", ours), ("stock", stock))}
        c.same(f"highlighter {label}", got["ours"], got["stock"])
    got = {side: answer(n, ids[side], paths["wrong algorithm"], {"text_docs": ["a"]}) for side, n in (("ours", ours), ("stock", stock))}
    c.same("highlighter wrong algorithm", got["ours"], got["stock"])
    if remote:
        semantic(c, ours, stock, ids, remote, run)


def semantic(c, ours, stock, local_ids, remote, run):
    """Compare search fragments and the calls that produced them, including nested inner hits."""
    index = f"/semantic-highlight-{run}".lower()
    factory = "cluster.search.enabled_system_generated_factories"
    texts = [WEATHER, "The weather <today> & tomorrow. It is raining.", "The weather is calm. No snow."]
    nested_texts = ["Passage " + text for text in texts]
    nodes = {"ours": ours, "stock": stock}
    remote_ids = {}
    for side, n in nodes.items():
        n.ok("PUT", index, {"settings": {"number_of_shards": 1, "number_of_replicas": 0},
                            "mappings": {"properties": {"body": {"type": "text"}, "rank": {"type": "integer"},
                                "parts": {"type": "nested", "properties": {"text": {"type": "text"}}}}}})
        for i, text in enumerate(texts):
            status, doc = n.call("PUT", f"{index}/_doc/{i}", {"rank": i, "body": text, "parts": [{"text": nested_texts[i]}]})
            assert status == 201, doc
        n.ok("POST", index + "/_refresh")
        n.ok("PUT", "/_cluster/settings", {"persistent": {
            "plugins.ml_commons.trusted_connector_endpoints_regex": [".*"],
            "plugins.ml_commons.connector.private_ip_enabled": True}, "transient": {factory: [], "plugins.neural_search.stats_enabled": True}})
        pre = """if (params.inputs != null) { return '{"parameters":{"inputs":' + params.inputs + '}}'; }
            return '{"parameters":{"question":"' + params.question + '","context":"' + params.context + '"}}';"""
        action = remote.act(f"http://{remote.H}/highlights",
                            '{"question":"${parameters.question:-}","context":"${parameters.context:-}","inputs":${parameters.inputs:-null}}',
                            {"Content-Type": "application/json"}, pre=pre)
        conn = remote.connector(f"highlights-{run}", "http", {}, [action], {"key": "test"})
        cid = n.ok("POST", "/_plugins/_ml/connectors/_create", conn)["connector_id"]
        reg = n.ok("POST", "/_plugins/_ml/models/_register",
                   {"name": f"highlight-remote-{run}", "function_name": "remote", "connector_id": cid})
        remote_ids[side] = reg["model_id"]
        task = n.ok("POST", f"/_plugins/_ml/models/{reg['model_id']}/_deploy")
        assert n.task(task["task_id"])["state"] == "COMPLETED"

    def compare(label, ids, options=None, query=None, tags=False, ext=None, nested=False, calls=None, error=False):
        observed = {}
        for side, n in nodes.items():
            field = "parts.text" if nested else "body"
            opts = {"model_id": ids[side], **(options or {})} if ids else {}
            highlight = {"fields": {field: {"type": "semantic"}}, "options": opts}
            if tags:
                highlight.update(pre_tags=["<mark>"], post_tags=["</mark>"])
            request = {"sort": ["rank"], "query": query or {"match": {field: "weather"}}}
            if nested:
                request["query"] = {"nested": {"path": "parts", "query": request["query"],
                                               "inner_hits": {"name": "passages", "highlight": highlight}}}
            else:
                request["highlight"] = highlight
            if ext is not None:
                request["ext"] = {"semantic_highlighting_batch": ext}
            remote.take()
            status, reply = n.call("POST", index + "/_search", request)
            payloads = [json.loads(e["body"]) for e in remote.take() if e["path"] == "/highlights"]
            if status != 200:
                observed[side] = status, reply["error"]["type"], payloads
                continue
            rows = []
            for hit in reply["hits"]["hits"]:
                targets = hit["inner_hits"]["passages"]["hits"]["hits"] if nested else [hit]
                rows.append((hit["_id"], [t.get("highlight", {}) for t in targets]))
            observed[side] = status, rows, payloads
        c.same("semantic search " + label, observed["ours"], observed["stock"])
        status, rows, payloads = observed["stock"]
        if error:
            c.true(label + " rejected", status >= 400 and not payloads, str(observed))
            return
        c.true(label + " returns fragments", status == 200 and len(rows) == 3 and
               ("<mark>" if tags else "<em>") in json.dumps(rows), str(observed))
        if calls is not None:
            if label == "no match snippet":
                c.true("empty row uses snippet", texts[-1][:12] in json.dumps(rows[-1]), str(rows))
            c.same(label + " provider batches", [len(p.get("inputs") or [p]) for p in payloads], calls)
            c.same(label + " provider contexts", [v["context"] for p in payloads for v in p.get("inputs") or [p]],
                   nested_texts if nested else texts)

    try:
        compare("local", local_ids)
        compare("boolean query", local_ids, query={"bool": {"must": [{"match": {"body": "weather"}}]}})
        compare("HTML", local_ids, {"encoder": "html"}, tags=True, ext=False)
        compare("missing model", None, error=True)
        compare("factory disabled", remote_ids, {"batch_inference": True}, error=True)
        compare("one at a time", remote_ids, calls=[1, 1, 1])
        for n in nodes.values():
            n.ok("PUT", "/_cluster/settings", {"transient": {factory: ["semantic-highlighter"]}})
        compare("local batch", local_ids, ext=True, error=True)
        compare("batch option", remote_ids, {"batch_inference": True, "max_inference_batch_size": 2}, calls=[2, 1])
        compare("extension", remote_ids, {"encoder": "html"}, ext=True, tags=True, calls=[3])
        compare("nested", remote_ids, ext=True, nested=True, calls=[3])
        compare("no match snippet", remote_ids, {"no_match_size": 12}, ext=True, calls=[3])
        counters = {}
        for side, n in nodes.items():
            path = "/_plugins/_neural/stats?flat_stat_paths=true&include_individual_nodes=false"
            stats = n.ok("GET", path)["all_nodes"]
            counters[side] = {k: v.get("value") if isinstance(v, dict) else v for k, v in stats.items()
                              if "semantic_highlighting" in k and "request_count" in k}
        c.same("semantic highlight counters", counters["ours"], counters["stock"])
        c.true("nonzero batch and single counters", len(counters["stock"]) == 2 and
               all(counters["stock"].values()), str(counters))
        # The stock builder takes the first ID. Never send a local field to
        # another model, even if that first target uses a valid remote model.
        def mixed(inner_id):
            def highlight(name, model):
                return {"fields": {name: {"type": "semantic"}}, "options": {"model_id": model}}
            body = {"query": {"nested": {"path": "parts", "query": {"match": {"parts.text": "weather"}},
                        "inner_hits": {"name": "passages", "highlight": highlight("parts.text", inner_id)}}},
                    "sort": ["rank"], "ext": {"semantic_highlighting_batch": True},
                    "highlight": highlight("body", remote_ids["ours"])}
            remote.take()
            status, reply = ours.call("POST", index + "/_search", body)
            events = remote.take()
            return status, reply, events

        status, reply, events = mixed(local_ids["ours"])
        c.true("validate all highlight models before dispatch", status >= 400 and
               "does not support batch inference" in str(reply) and not events, str((reply, events)))
        action = remote.act(f"http://{remote.H}/highlights",
                            '{"inputs":${parameters.inputs}}',
                            {"Content-Type": "application/json", "X-Highlight-Group": "nested"}, pre=pre)
        conn = remote.connector(f"nested-highlights-{run}", "http", {}, [action], {"key": "test"})
        cid = ours.ok("POST", "/_plugins/_ml/connectors/_create", conn)["connector_id"]
        second = ours.ok("POST", "/_plugins/_ml/models/_register",
                         {"name": f"nested-highlight-{run}", "function_name": "remote", "connector_id": cid})["model_id"]
        task = ours.ok("POST", f"/_plugins/_ml/models/{second}/_deploy")
        assert ours.task(task["task_id"])["state"] == "COMPLETED"
        status, reply, events = mixed(second)
        groups = [(next((v for k, v in e["headers"].items() if k.lower() == "x-highlight-group"), "body"),
                   [row["context"] for row in json.loads(e["body"])["inputs"]]) for e in events if e["path"] == "/highlights"]
        hits = reply.get("hits", {}).get("hits", [])
        c.true("separate top-level and nested highlight models", status == 200 and len(hits) == 3 and
               sorted(groups) == [("body", texts), ("nested", nested_texts)] and
               all(h.get("highlight", {}).get("body") and
                   h["inner_hits"]["passages"]["hits"]["hits"][0].get("highlight") for h in hits[:2]) and
               not hits[2].get("highlight") and not hits[2]["inner_hits"]["passages"]["hits"]["hits"][0].get("highlight"),
               str((reply, groups)))
        # A zero-sized slice cannot advance. Never ask a stock worker to repeat it.
        remote.take()
        invalid = {"query": {"match": {"body": "weather"}}, "ext": {"semantic_highlighting_batch": True},
                   "highlight": {"fields": {"body": {"type": "semantic"}},
                                 "options": {"model_id": remote_ids["ours"], "max_inference_batch_size": 0}}}
        status, reply = ours.call("POST", index + "/_search", invalid)
        c.true("nonpositive batch rejected before inference", status >= 400 and
               "max_inference_batch_size must be positive" in str(reply) and not remote.take(), str(reply))
    finally:
        for n in nodes.values():
            n.ok("PUT", "/_cluster/settings", {"transient": {factory: None, "plugins.neural_search.stats_enabled": None}})
            n.ok("DELETE", index)
