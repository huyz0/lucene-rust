"""Mirror disposable test fixtures to an independent stock OpenSearch node."""
import os
import bench_nodes as bn


def stock(method, path, body=None, **kwargs):
    base = os.environ["STOCK_BASE"].rstrip("/")
    if base == bn.BASE.rstrip("/"):
        raise ValueError("STOCK_BASE must be an independent stock node")
    if method == "PUT" and isinstance(body, dict) and "settings" in body:
        settings = dict(body["settings"])
        for key in ("index.engine.accelerated", "index.search.accelerated"):
            settings.pop(key, None)
        body = {**body, "settings": settings}
    return bn.bh.req(base, method, path, body, **kwargs)


def fixture(method, path, body=None, **kwargs):
    # Try both deletions even when a previous run left only one fixture behind.
    try:
        stock(method, path, body, **kwargs)
    except RuntimeError as error:
        if method != "DELETE" or "index_not_found_exception" not in str(error):
            raise
    return bn.req(method, path, body, **kwargs)


def accelerated():
    return bn.req("GET", "/_plugins/accelerated/stats")["accelerated_queries"]
