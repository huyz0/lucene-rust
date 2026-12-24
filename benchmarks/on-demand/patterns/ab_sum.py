import json, glob, sys, statistics as st, math, re
tag = sys.argv[1]
rows = []
for f in sorted(glob.glob(f"/tmp/ab/{tag}/*.json")):
    d = json.load(open(f)); name = f.split("/")[-1][:-5]
    if d["bad"]: print("MISMATCH", name, d["bad"][:3])
    for k, v in d["res"].items():
        j = st.median(v["java"]); r0 = st.median(v["r0"]); r1 = st.median(v["r1"])
        rows.append((name, k, j, r0, r1))
print("wins (r1 faster by >15%):")
for n, k, j, a, b in sorted(rows, key=lambda r: r[3] / r[4], reverse=True):
    if a / b > 1.15: print(f"  {n:18} {k:34} java {j/1e3:8.0f}  base {a/1e3:8.0f} ({j/a:.2f}x)  new {b/1e3:8.0f} ({j/b:.2f}x)  {a/b:.2f}")
print("slower (r1 slower by >10%):")
for n, k, j, a, b in sorted(rows, key=lambda r: r[3] / r[4]):
    if a / b < 0.9: print(f"  {n:18} {k:34} java {j/1e3:8.0f}  base {a/1e3:8.0f} ({j/a:.2f}x)  new {b/1e3:8.0f} ({j/b:.2f}x)  {a/b:.2f}")
g = math.exp(sum(math.log(a / b) for _, _, _, a, b in rows) / len(rows))
print("geomean base/new", round(g, 3), "n", len(rows))
print("remaining losses vs java (<0.9x):")
for n, k, j, a, b in sorted(rows, key=lambda r: r[2] / r[4]):
    if j / b < 0.9: print(f"  {n:18} {k:34} java {j/1e3:8.0f}  new {b/1e3:8.0f} ({j/b:.2f}x)")
