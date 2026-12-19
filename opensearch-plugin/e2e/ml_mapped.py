"""Mapped ingestion and secured search through every coordinator in ml_rolling."""
import json


def answer(provider, requests):
    question = json.loads(provider.rfile.read(int(provider.headers["Content-Length"])))["question"]
    requests.append(question)
    result = {"response": json.dumps({"query": {"match_all": {}}}), "lower": question.lower()}
    if question.startswith("rank-"):
        result["priority"] = int(question.split("-")[1])
    data = json.dumps(result).encode()
    provider.send_response(200)
    provider.send_header("Content-Type", "application/json")
    provider.send_header("Content-Length", str(len(data)))
    provider.end_headers()
    provider.wfile.write(data)


def setup(call, url, group):
    connector = {"name": "mapping", "description": "fixture", "version": "1", "protocol": "http",
                 "credential": {"k": "v"}, "parameters": {"model": "mock"},
                 "actions": [{"action_type": "predict", "method": "POST", "url": url,
                              "headers": {"content-type": "application/json"},
                              "request_body": '{"question": "${parameters.question}"}'}]}
    model = {"name": "mapping", "model_group_id": group, "function_name": "remote", "connector": connector}
    mid = call("POST", "_plugins/_ml/models/_register?deploy=true", model, "owner")["model_id"]
    tool = {"type": "MLModelTool", "parameters": {"model_id": mid, "response_field": "response"}}
    aid = call("POST", "_plugins/_ml/agents/_register", {"type": "flow", "name": "mapper", "tools": [tool]})["agent_id"]

    def infer(source, dest, field="lower", **opts):
        return {"ml_inference": {"model_id": mid, "input_map": [{"question": source}],
                                 "output_map": [{dest: field}], **opts}}

    path = "$.inference_results[0].output[0].dataAsMap.lower"
    call("PUT", "_ingest/pipeline/mapped", {"processors": [
        infer("label", "normalized"), infer("normalized", "item.copy", path, full_response_path=True)]})
    rank = [infer("label", "priority", "priority", one_to_one=True),
            {"rerank": {"by_field": {"target_field": "priority", "remove_target_field": True}}}]
    call("PUT", "_search/pipeline/visible", {"response_processors": rank})
    call("PUT", "_search/pipeline/translated", {
        "request_processors": [{"agentic_query_translator": {"agent_id": aid}}],
        "response_processors": [*rank, {"agentic_context": {"dsl_query": True}}]})
    settings = {"number_of_shards": 1, "number_of_replicas": 2}
    call("PUT", "mapped", {"settings": settings})
    call("PUT", "ranked", {"settings": settings, "mappings": {"properties": {"audience": {"type": "keyword"}}}})
    for score in (1, 9, 4):
        doc = {"label": f"rank-{score}", "extra": "hidden", "audience": "other" if score == 9 else "peer"}
        call("PUT", f"ranked/_doc/{score}?refresh=true", doc, status=201)
    api = "_plugins/_security/api/"
    perm = {"index_patterns": ["ranked"], "allowed_actions": ["read"], "fls": ["label", "audience"],
            "dls": json.dumps({"term": {"audience": "peer"}})}
    call("PUT", api + "roles/ranked", {"index_permissions": [perm]}, status=201)
    call("PUT", api + "rolesmapping/ranked", {"users": ["owner", "peer", "other"]}, status=201)
    return mid


def counts(call):
    nodes = call("GET", "_nodes/stats/ingest")["nodes"]
    return {v["name"]: v["ingest"]["pipelines"].get("mapped", {}).get("count", 0) for v in nodes.values()}


def searches(call):
    shards = call("GET", "ranked/_stats/search?level=shards")["indices"]["ranked"]["shards"]["0"]
    return {s["routing"]["node"]: s["search"]["query_total"] for s in shards}


def denied_rerank(call, path, requests, stage, coordinator, stock):
    # Stock MLInferenceSearchResponseProcessor sizes a grouped listener for
    # all hits, but stops dispatch on the first failure. A fast 403 can leave
    # it waiting forever for the next hit. Check both visible hits separately
    # there, with the hidden hit in each query. Keep the multi-hit denial on
    # accelerated coordinators and multi-hit success on every coordinator.
    expected = ["1", "4"]
    hits = call("POST", path, {"query": {"match_all": {}}}, "other")["hits"]["hits"]
    if sorted(h["_id"] for h in hits) != expected:
        raise AssertionError(("denial precondition", stage, coordinator, hits))
    probes = [{"query": {"match_all": {}}}]
    if stock:
        probes = []
        for doc in expected:
            query = {"query": {"ids": {"values": [doc, "9"]}}}
            hits = call("POST", path, query, "other")["hits"]["hits"]
            if [h["_id"] for h in hits] != [doc]:
                raise AssertionError(("single-hit denial precondition", stage, coordinator, doc, hits))
            probes.append(query)
    for query in probes:
        mark = len(requests)
        call("POST", path + "&search_pipeline=visible", query, "other", 403)
        if len(requests) != mark:
            raise AssertionError(("denied rerank called provider", stage, coordinator))


def check(calls, names, requests, stage, stock_workers):
    for i, call in enumerate(calls):
        label = f"ITEM-{stage}-{i}"
        lower = label.lower()
        before = counts(call)
        mark = len(requests)
        call("PUT", f"mapped/_doc/{lower}?pipeline=mapped&refresh=true", {"label": label}, status=201)
        after = counts(call)
        changed = [name for name in after if after[name] == before[name]+1]
        if changed != [names[i]] or requests[mark:] != [label, lower]:
            raise AssertionError(("ingest trace", names[i], changed, requests[mark:]))
        expected = {"label": label, "normalized": lower, "item": {"copy": lower}}
        actual = calls[(i+1) % 3]("GET", "mapped/_doc/" + lower)["_source"]
        if actual != expected:
            raise AssertionError(("mapped source", actual))
        shard = names[(i+1) % 3]
        path = f"ranked/_search?preference=_only_nodes:{shard}"
        query = {"query": {"match_all": {}}}
        denied_rerank(call, path, requests, stage, names[i], names[i] in stock_workers)
        for user in ("owner", "peer"):
            mark = len(requests)
            hits = call("POST", path + "&search_pipeline=visible", query, user)["hits"]["hits"]
            rows = [(h["_id"], h["_score"], h["_source"]) for h in hits]
            if rows != [(str(n), n, {"label": f"rank-{n}", "audience": "peer"}) for n in (4, 1)]:
                raise AssertionError(("role-filtered reranking", user, rows))
            if sorted(requests[mark:]) != ["rank-1", "rank-4"]:
                raise AssertionError(("role-filtered provider inputs", user, requests[mark:]))
        mark = len(requests)
        previous = searches(call)
        result = call("POST", path + "&search_pipeline=translated",
                      {"query": {"agentic": {"query_text": "everything"}}, "profile": True})
        current = searches(call)
        worker_id = next(k for k, v in call("GET", "_nodes")["nodes"].items() if v["name"] == shard)
        expected = previous.copy()
        expected[worker_id] += 1
        if current != expected:
            raise AssertionError(("shard execution", shard, previous, current, worker_id))
        if "profile" in result:
            raise AssertionError(("stock translation drops the profile", stage, i))
        if json.loads(result["ext"]["dsl_query"]) != query or [h["_id"] for h in result["hits"]["hits"]] != ["9", "4", "1"]:
            raise AssertionError(("translated result", result["hits"], result.get("ext")))
        if requests[mark:mark+1] != ["everything"] or sorted(requests[mark+1:]) != ["rank-1", "rank-4", "rank-9"]:
            raise AssertionError(("translated provider trace", requests[mark:]))
    expected_docs = {}
    for prior in range(stage + 1):
        for i in range(len(calls)):
            key = f"item-{prior}-{i}"
            expected_docs[key] = {"label": key.upper(), "normalized": key, "item": {"copy": key}}
    for call in calls:
        page = call("POST", "mapped/_search?preference=_only_local",
                    {"size": len(expected_docs), "track_total_hits": True})
        docs = {hit["_id"]: hit["_source"] for hit in page["hits"]["hits"]}
        if page["_shards"]["failed"] or page["hits"]["total"]["value"] != len(expected_docs) or docs != expected_docs:
            raise AssertionError(("mapped documents after transition", stage, docs))
    print("Verified mapped ingestion, filtered reranking and translated shard execution", stage, flush=True)
