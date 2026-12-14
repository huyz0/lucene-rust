"""Compare the ML Commons template registries across stock, replacement and rollback."""


def check(n, stage, reference):
    base = "/_plugins/_ml/"
    searches = base+"agentic_search_templates"
    contexts = base+"context_management"
    flag = "plugins.ml_commons.agentic_search_template_enabled"
    observed = []
    trial = "trial-"+str(stage)
    search_id = "new-search-"+str(stage)

    def request(method, path, body=None, expected=200):
        status, result = n.call(method, path, body)
        if status != expected:
            raise AssertionError((method, path, status, result))
        if status >= 400:
            observed.append((status, result["error"]["reason"].replace(trial, "trial").replace(search_id, "new-search")))
        else:
            normalized = {k: v for k, v in result.items() if k not in
                          ("_seq_no", "_primary_term", "_shards", "created_time", "last_updated_time", "last_modified")}
            for key in ("_id", "name", "context_management_name", "template_id"):
                if normalized.get(key) in (trial, search_id):
                    normalized[key] = normalized[key].rsplit("-", 1)[0]
            observed.append(normalized)
        return result

    n.ok("PUT", "/_cluster/settings", {"persistent": {flag: False}})
    request("GET", searches, expected=500)
    n.ok("PUT", "/_cluster/settings", {"persistent": {flag: True}})
    if stage == 0:
        props = {"title": {"type": "text", "fields": {"keyword": {"type": "keyword"}}}, "rating": {"type": "integer"}}
        n.ok("PUT", "/template-products", {"mappings": {"properties": props}})
        source = '{"query":{"match":{"title":"{{query}}"}},"sort":[{"{{sort_by}}":"{{order}}"}]}'
        n.ok("PUT", "/_scripts/products", {"script": {"lang": "mustache", "source": source}})
        for suffix in ("0", "1"):
            n.ok("PUT", "/_scripts/new-search-"+suffix, {"script": {"lang": "mustache", "source": source}})
    if stage:
        for path in (contexts+"/saved", searches+"/products"):
            if n.ok("GET", path).get("description") != "version "+str(stage-1):
                raise AssertionError(("template did not survive restart", path))
            n.ok("PUT", path, {"description": "version "+str(stage)})
    if stage == 2:
        for path in (contexts+"/saved", searches+"/products"):
            n.ok("DELETE", path)
            request("GET", path, expected=404)
        return
    for path in (contexts, searches):
        request("GET", path+"?from=-1", expected=400)
        request("GET", path+"?size=1001", expected=400)
        request("GET", path+"/missing", expected=404)
        request("DELETE", path+"/missing", expected=404)
    hook = {"type": "ToolsOutputTruncateManager", "config": {"max_output_length": 24}}
    context = {"name": "ignored", "description": "version 0", "hooks": {"POST_TOOL": [hook]}}
    register = {"template_id": "products", "index": "template-products", "description": "version 0"}
    if stage == 0:
        n.ok("POST", contexts+"/saved", context)
        n.ok("POST", searches, register)
    request("POST", contexts+"/BAD", context, 400)
    request("POST", contexts+"/invalid", {}, 400)
    request("POST", contexts+"/invalid", {"hooks": {"POST_TOOL": [{}]}}, 400)
    request("POST", contexts+"/"+trial, context)
    request("POST", contexts+"/"+trial, context, 400)
    request("GET", contexts+"/"+trial)
    request("PUT", contexts+"/"+trial, {"description": "revised"})
    request("GET", contexts+"/"+trial)
    request("POST", searches, {}, 400)
    request("POST", searches, dict(register, template_id="no-script"), 400)
    request("POST", searches, dict(register, index="absent"), 400)
    request("POST", searches, register, 409)
    request("POST", searches, dict(register, param_schema={"unknown": {"type": "string"}}), 400)
    request("POST", searches, dict(register, param_schema={"query": {"type": "boolean", "enum": [1]}}), 400)
    request("POST", searches, {"template_id": search_id, "index": "template-products"})
    search = searches+"/"+search_id
    request("GET", search)
    request("PUT", search, {"param_schema": {"unknown": {"type": "string"}}}, 400)
    request("PUT", search, {"index_binding": "ignored", "param_schema": {"order": {"enum": ["asc"]}}})
    request("GET", search)
    for path in (contexts, searches):
        page = n.ok("GET", path+"?from=1&size=1")
        observed.append((page["total"], len(page["templates"])))
    request("DELETE", contexts+"/"+trial)
    request("DELETE", search)
    supplied = {"query": {"type": "string"}, "sort_by": {"type": "string"}, "order": {"type": "string"}}
    request("POST", searches, dict(register, template_id=search_id, param_schema=supplied))
    request("GET", search)
    request("DELETE", search)
    if stage == 0:
        reference.extend(observed)
    else:
        differences = [(i, a, b) for i, (a, b) in enumerate(zip(reference, observed)) if a != b]
        if differences or len(reference) != len(observed):
            raise AssertionError(("template parity", differences, len(reference), len(observed)))
    print("template checks", stage, len(observed), flush=True)
