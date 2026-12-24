"""Typed rows (ts, num, kw, kw2, body) from OpenSearch Benchmark corpora."""
import bz2, io, json, sys, urllib.request, datetime, math
from pathlib import Path
OSB = "https://dbyiw3u3rf9yr.cloudfront.net/corpora/"
SRC = {"big5": "big5/documents-100.json.zst", "http_logs": "http_logs/documents-181998.json.zst",
       "nyc_taxis": "nyc_taxis/documents.json.zst", "pmc": "pmc/documents.json.bz2", "so": "so/posts.json.bz2",
       "nested": "nested/documents.json.bz2", "geonames": "geonames/documents-2.json.bz2",
       "eventdata": "eventdata/eventdata.json.bz2", "noaa": "noaa/documents.json.bz2"}

def ms(s):
    s = s.replace("Z", "+00:00").replace(" ", "T")
    d = datetime.datetime.fromisoformat(s)
    if d.tzinfo is None: d = d.replace(tzinfo=datetime.timezone.utc)
    return int(d.timestamp() * 1000)

def clean(s): return " ".join(str(s).replace("\t", " ").split()) or "_"

def row(name, d):
    if name == "big5":
        return ms(d["@timestamp"]), d["metrics"]["size"], d["host"]["name"], d["cloud"]["region"], d["message"]
    if name == "http_logs":
        return d["@timestamp"] * 1000, d.get("size", 0), d["clientip"], str(d["status"]), d["request"]
    if name == "nyc_taxis":
        x, y = d.get("pickup_location") or (0, 0)
        return ms(d["pickup_datetime"]), round(d["total_amount"] * 100), f"g{math.floor(100*x)}_{math.floor(100*y)}", d.get("payment_type", "0"), f"v{d.get('vendor_id')} r{d.get('rate_code_id')} p{d.get('passenger_count')}"
    if name == "pmc":
        return ms(d["timestamp"]), len(d.get("body", "")), d["journal"], d["date"][:4], " ".join(d.get("body", "").split()[:1500])
    if name == "so":
        return ms(d["creationDate"]), int(d.get("questionId") or 0), d.get("user", "_"), d["type"], d.get("title", "") + " " + d.get("body", "")
    if name == "nested":
        return ms(d["creationDate"]), len(d.get("answers", [])), d.get("user", "_"), (d.get("tag") or ["_"])[0], d["title"] + " " + " ".join(d.get("tag", []))
    if name == "geonames":
        return d["geonameid"], d.get("population", 0), d["country_code"] or "_", d["feature_class"] or "_", d["name"] + " " + d.get("alternatenames", "").replace(",", " ")
    if name == "eventdata":
        return ms(d["@timestamp"]), d.get("bytes", 0), d["clientip"], str(d["response"]), d["message"]
    if name == "noaa":
        st = d["station"]
        return ms(d["date"]), round(d.get("TMAX", 0) * 10), st["id"], st.get("state_code") or st.get("country_code") or "_", f"{st.get('name','')} {st.get('state','')}"

def main(name, count, out):
    req = urllib.request.Request(OSB + SRC[name], headers={"User-Agent": "bench"})
    raw = urllib.request.urlopen(req, timeout=120)
    if SRC[name].endswith(".bz2"): stream = io.BufferedReader(bz2.BZ2File(raw))
    else:
        import zstandard
        stream = io.BufferedReader(zstandard.ZstdDecompressor().stream_reader(raw))
    n = 0
    with open(out, "w") as f:
        for line in stream:
            d = json.loads(line)
            try: r = row(name, d)
            except (KeyError, TypeError, ValueError): continue
            f.write("\t".join([str(int(r[0])), str(int(r[1])), clean(r[2]), clean(r[3]), clean(r[4])]) + "\n")
            n += 1
            if n == count: break
    print(name, n)

main(sys.argv[1], int(sys.argv[2]), sys.argv[3])
