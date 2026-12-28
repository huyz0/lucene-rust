"""A/B Rust binaries vs Java on a set of pattern lines. usage: ab.py idxname casesfile out.json bin1 bin2 ...
casesfile lines: key<TAB>clauses<TAB>mode<TAB>limit(exact|10000)"""
import sys, subprocess as sp, json, random, statistics as st
from pathlib import Path
exec(open('/tmp/scripts/patterns_run.py').read().split("def main(")[0])
name, cases, out = sys.argv[1:4]; bins = sys.argv[4:]
idx = Path.home() / ".cache/patterns/idx" / name / "index"
C = [l.rstrip("\n").split("\t") for l in open(cases) if l.strip() and not l.startswith("#")]
jp = sp.Popen(JAVA + [str(idx)], stdin=sp.PIPE, stdout=sp.PIPE, stderr=sp.DEVNULL, text=True)
rps = [sp.Popen([b, str(idx)], stdin=sp.PIPE, stdout=sp.PIPE, text=True) for b in bins]
def ask(p, line):
    p.stdin.write(line + "\n"); p.stdin.flush(); return norm(p.stdout.readline())
REPS = int(os.environ.get("REPS", "10")); ROUNDS = int(os.environ.get("ROUNDS", "5"))
res = {}; bad = []
for r in range(-1, ROUNDS):
    order = C[:]; random.Random(r).shuffle(order)
    for key, q, mode, lim in order:
        lj = f"{40 if r < 0 else REPS} 10 {EXACT_J if lim == 'exact' else lim} {q} | {mode}"
        a, tj = ask(jp, lj)
        d = res.setdefault(key, {"java": [], **{f"r{i}": [] for i in range(len(bins))}})
        if r >= 0: d["java"].append(st.median(tj))
        for i, p in enumerate(rps):
            lr = f"{3 if r < 0 else REPS} 10 {EXACT_R if lim == 'exact' else lim} {q} | {mode}"
            b, tr = ask(p, lr)
            if r < 0 and not same(a, b, lim == "exact"): bad.append((key, i, str(a)[:200], str(b)[:200]))
            if r >= 0: d[f"r{i}"].append(st.median(tr))
json.dump({"bad": bad, "res": res}, open(out, "w"))
print(name, "mismatches", bad[:5])
for k, d in res.items():
    j = st.median(d["java"]); rs = [st.median(d[f"r{i}"]) for i in range(len(bins))]
    print(f"{name}\t{k}\tjava {j/1e3:.0f}\t" + "\t".join(f"r{i} {x/1e3:.0f} ({j/x:.2f}x)" for i, x in enumerate(rs)) + (f"\tr1/r0 {rs[0]/rs[1]:.2f}" if len(rs) > 1 else ""))
