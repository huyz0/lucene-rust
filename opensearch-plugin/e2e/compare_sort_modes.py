"""Compare sort modes with stock 3.9.0 on two dedicated single-node clusters.

Pass stock and accelerated URLs, in that order. Stock's point pruning can
skip hits or fail a shard. Its doc-values-only control supplies the exact
ordering, while the indexed control supplies the compatibility response.
"""
import json
import sys
import uuid

import verify_engine as api


def populate(index):
    for segment in range(3):
        lines = []
        for i in range(segment * 10, segment * 10 + 10):
            doc = {"seq": i}
            if i % 5:
                doc.update(grp=str(i % 6) if i % 4 else "", ng=i % 7)
            if i % 6:
                doc.update(kw=["z", "", "aa", "é", "☃", ["aa", "ÿ"]][i % 6],
                           val=[i - 10, 2 - i, i % 3][:1 + i % 3],
                           big=[2**53 + i, 2**53 + i + 1], num=[i / 3, -i / 5])
            lines.extend((json.dumps({"index": {"_id": str(i)}}), json.dumps(doc)))
        result = api.must("POST", index + "/_bulk?refresh=true", "\n".join(lines) + "\n", ndjson=True)
        if result["errors"]:
            raise AssertionError(result)
    api.must("DELETE", index + "/_doc/9?refresh=true")


def page(index, body):
    status, result = api.req("POST", index + "/_search?request_cache=false", body)
    if status == 500:
        causes = result["error"]["root_cause"]
        if len(causes) == 1 and causes[0]["type"] == "unsupported_operation_exception":
            return ("error", status, causes[0])
    if status != 200 or result["_shards"]["failed"]:
        raise AssertionError((body, status, result))
    return [(h["_id"], h["sort"], h.get("fields")) for h in result["hits"]["hits"]]


def pages(index, field, mode, order, missing, collapse):
    key = {field: {"order": order, "mode": mode, "missing": missing}}
    body = {"size": 7, "sort": [key, {"seq": "asc"}], "_source": False}
    if collapse:
        body["collapse"] = {"field": collapse}
    first = page(index, body)
    if collapse or isinstance(first, tuple):
        return [first]
    return [first, page(index, dict(body, search_after=first[-1][1]))]


def exercise(url, accelerated, exact):
    api.BASE = url
    index = "/sort-modes-" + uuid.uuid4().hex
    settings = {"number_of_shards": 1, "number_of_replicas": 0, "refresh_interval": "-1"}
    if accelerated:
        settings["index.engine.accelerated"] = True
        if not exact:
            settings["index.search.approximation.exact"] = False
    fields = dict(seq="long", grp="keyword", ng="long", kw="keyword", val="long", big="long", num="double")
    properties = {k: {"type": v} for k, v in fields.items()}
    if exact and not accelerated:
        for field in ("val", "big", "num"):
            properties[field]["index"] = False
    api.must("PUT", index, {"settings": settings, "mappings": {"properties": properties}})
    rows = {}
    try:
        populate(index)
        for stage in ("refresh", "merge"):
            if stage == "merge":
                api.must("POST", index + "/_forcemerge?max_num_segments=1")
                api.must("POST", index + "/_refresh")
            for field in ("kw", "val", "big", "num"):
                modes = ("min", "max") if field == "kw" else ("min", "max", "avg", "median", "sum")
                for mode in modes:
                    for order in ("asc", "desc"):
                        for missing in ("_first", "_last"):
                            for collapse in (None, "grp", "ng"):
                                args = (field, mode, order, missing, collapse)
                                rows[(stage,) + args] = pages(index, *args)
        return rows
    finally:
        api.must("DELETE", index)


if __name__ == "__main__":
    for exact in (False, True):
        stock = exercise(sys.argv[1], False, exact)
        plugin = exercise(sys.argv[2], True, exact)
        errors = sum(isinstance(page_result, tuple) for row in stock.values() for page_result in row)
        if exact and errors:
            raise AssertionError("The doc-values-only reference failed")
        diff = [key for key in stock if stock[key] != plugin[key]]
        if diff:
            k = diff[0]
            raise AssertionError((exact, len(diff), k, stock[k], plugin[k]))
        print(f"exact={exact} matched {len(stock)} cases including {errors} stock errors")
