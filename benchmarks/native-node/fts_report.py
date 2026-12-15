"""fts_report.py OUT_DIR TAG...: serial and concurrent tables for the fts shape set. Files: fts-stock, fts-direct_on, fts2-stock (repeat), fts3-direct_off."""
import json, sys, glob, math, os
o = sys.argv[1]
def ser(f):
    return json.load(open(f)) if os.path.exists(f) else {}
def conc(f):
    r = {}
    if os.path.exists(f):
        for l in open(f):
            l = l.strip()
            if l.startswith("{"):
                d = json.loads(l); r[d["shape"]] = d
    return r
S = {"stock": ser(f"{o}/fts-stock-r1.json"), "stock2": ser(f"{o}/fts2-stock-r1.json"), "on": ser(f"{o}/fts-direct_on-r1.json"), "off": ser(f"{o}/fts3-direct_off-r1.json")}
C = {"stock": conc(f"{o}/fts-conc-stock-r1.jsonl"), "stock2": conc(f"{o}/fts2-conc-stock-r1.jsonl"), "on": conc(f"{o}/fts-conc-direct_on-r1.jsonl"), "off": conc(f"{o}/fts3-conc-direct_off-r1.jsonl")}
print("| shape | stock p50 | on p50 | off p50 | on/stock | stock p99 | on p99 | native q ms | repeat spread |")
print("|---|---|---|---|---|---|---|---|---|")
g = []
for k, a in S["stock"].items():
    b, c, d = S["on"].get(k), S["off"].get(k), S["stock2"].get(k)
    if not b: continue
    r = a["median_ms"] / b["median_ms"]; g.append(r)
    sp = abs(a["median_ms"] - d["median_ms"]) / a["median_ms"] if d else 0
    print(f"| {k} | {a['median_ms']:.2f} | {b['median_ms']:.2f} | {c['median_ms'] if c else float('nan'):.2f} | {r:.2f}x | {a['p99_ms']:.1f} | {b['p99_ms']:.1f} | {b.get('query_native_ms',0):.2f}+{b.get('fetch_native_ms',0):.2f} | {sp*100:.0f}% |")
print("geomean serial", round(math.exp(sum(map(math.log, g)) / len(g)), 3))
print()
print("| shape (8 clients) | stock qps | on qps | off qps | qps ratio on | stock cpu ms/q | on cpu | off cpu | cpu ratio on | stock p99 | on p99 |")
print("|---|---|---|---|---|---|---|---|---|---|---|")
for k, a in C["stock"].items():
    b, c = C["on"].get(k), C["off"].get(k)
    if not b: continue
    print(f"| {k} | {a['qps']:.0f} | {b['qps']:.0f} | {c['qps'] if c else float('nan'):.0f} | {b['qps']/a['qps']:.2f}x | {a['cpu_ms_per_req']:.2f} | {b['cpu_ms_per_req']:.2f} | {c['cpu_ms_per_req'] if c else float('nan'):.2f} | {a['cpu_ms_per_req']/b['cpu_ms_per_req']:.2f}x | {a['p99_ms']:.1f} | {b['p99_ms']:.1f} |")
