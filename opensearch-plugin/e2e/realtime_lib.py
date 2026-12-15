import base64, http.client, json, re, time

class Api:
    def __init__(self, host="127.0.0.1", port=9200, user=None, pw=None, timeout=120):
        self.host, self.port, self.timeout = host, port, timeout
        self.h = {"Content-Type": "application/json"}
        if user:
            self.h["Authorization"] = "Basic " + base64.b64encode(f"{user}:{pw}".encode()).decode()
        self.c = None

    def call(self, method, path, body=None, ndjson=False):
        if body is not None and not isinstance(body, (bytes, str)):
            body = json.dumps(body)
        if isinstance(body, str):
            body = body.encode()
        h = dict(self.h)
        if ndjson:
            h["Content-Type"] = "application/x-ndjson"
        for attempt in (0, 1):
            if self.c is None:
                self.c = http.client.HTTPConnection(self.host, self.port, timeout=self.timeout)
            try:
                self.c.request(method, path, body, h)
                r = self.c.getresponse()
                data = r.read()
                break
            except (ConnectionError, http.client.HTTPException, OSError):
                self.c.close(); self.c = None
                if attempt: raise
        try:
            doc = json.loads(data) if data else None
        except ValueError:
            doc = data.decode(errors="replace")
        return r.status, doc

    def ok(self, method, path, body=None, ndjson=False):
        s, d = self.call(method, path, body, ndjson)
        if s >= 300:
            raise RuntimeError(f"{method} {path}: {s} {str(d)[:400]}")
        return d

def bulk(api, index, docs, refresh="false"):
    lines = []
    for id_, d in docs:
        lines.append(json.dumps({"index": {"_id": str(id_)}})); lines.append(json.dumps(d))
    r = api.ok("POST", f"/{index}/_bulk?refresh={refresh}", "\n".join(lines) + "\n", ndjson=True)
    if r["errors"]:
        raise RuntimeError(str(r)[:500])
    return r
