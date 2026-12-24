import json, glob, math, statistics as st, collections, sys
rows = []; bad = []
for f in sorted(glob.glob('/tmp/runs/pat/*.json')):
    name = f.split('/')[-1][:-5]; d = json.load(open(f))
    for b in d['bad']: bad.append((name, *b[:2]))
    for k, v in d['res'].items():
        j, r = st.median(v['java']) / 1e3, st.median(v['rust']) / 1e3
        rows.append((name, *k.split('|'), j, r, j / r))
pat = collections.defaultdict(list)
for n, k, l, j, r, x in rows: pat[(k, l, n.split('-')[1])].append(x)
print("pattern\tthr\tlayout\tgeomean java/rust\tmin\tcorpora")
for (k, l, lay), v in sorted(pat.items()):
    print(f"{k}\t{l}\t{lay}\t{math.exp(sum(map(math.log, v))/len(v)):.2f}\t{min(v):.2f}\t{len(v)}")
print("\nLOSSES (<0.95):")
for n, k, l, j, r, x in sorted(rows, key=lambda r: r[5]):
    if x < 0.95: print(f"{n}\t{k}\t{l}\tjava {j:.0f}us\trust {r:.0f}us\t{x:.2f}")
print("\nMISMATCHES:", bad)
allv = [x for *_, x in rows]; print("\nALL geomean", round(math.exp(sum(map(math.log, allv)) / len(allv)), 2), "n", len(allv))
