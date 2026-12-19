#!/usr/bin/env python3
"""Compare Rust and Java rows against the requested queries before publishing ratios."""
import sys

from bench_results import positive, queries, runner_results

ids = queries(sys.argv[4])
rust = runner_results(sys.argv[1], ids)
java = runner_results(sys.argv[2], ids, java=True)

# --- recall cross-check first -------------------------------------------------
mismatch, tie_only = [], []
for i in ids:
    r, j = rust[i], java[i]
    if r["hits"] != j["hits"]:
        mismatch.append((i, "hits", r["hits"], j["hits"]))
    elif r["topset"] != j["topset"]:
        mismatch.append((i, "topset", r["topset"][:48], j["topset"][:48]))
    elif j["top1score"] is not None and abs(float(r["top1score"]) - float(j["top1score"])) > 1e-5:
        mismatch.append((i, "top1score", r["top1score"], j["top1score"]))
    elif r["top1doc"] != j["top1doc"]:
        if ids[i].split("\t")[1] in ("sorted", "dv_sort"):
            mismatch.append((i, "top1doc", r["top1doc"], j["top1doc"]))
        else:
            tie_only.append(i)

print(f"{'query':<6} {'rust qps':>11} {'java qps':>11} {'ratio':>7}  {'rust p99':>9} {'java p99':>9}  recall")
print("-" * 76)
ratios = []
bad = {m[0] for m in mismatch}
for i in ids:
    r, j = rust[i], java[i]
    rq, jq = float(r["qps"]), float(j["qps"])
    ratio = positive(rq / jq)
    ratios.append((i, ratio))
    ok = "MISMATCH" if i in bad else ("tie" if i in tie_only else "ok")
    print(f"{i:<6} {rq:>11,.1f} {jq:>11,.1f} {ratio:>6.2f}x  {r['p99_us']:>9} {j['p99_us']:>9}  {ok}")

print()
if tie_only:
    print(f"note: {len(tie_only)} queries agree on hit set and top score but order ties "
          f"differently ({', '.join(tie_only)}) -- not a recall defect.")
if mismatch:
    print(f"RECALL MISMATCH on {len(mismatch)} of {len(ids)} queries -- their timings are NOT comparable:")
    for m in mismatch[:12]:
        print(f"  {m[0]}: {m[1]}\n    rust={m[2]}\n    java={m[3]}")
    print()

if sys.argv[3]:
    with open(sys.argv[3], "w") as f:
        f.write("id\trust_qps\tjava_qps\tratio\trecall\n")
        for i, ratio in ratios:
            ok = "mismatch" if i in bad else ("tie" if i in tie_only else "ok")
            f.write(f"{i}\t{rust[i]['qps']}\t{java[i]['qps']}\t{ratio}\t{ok}\n")

wins = [i for i, r in ratios if r >= 1.5]
losses = [i for i, r in ratios if r < 1.0]
pct = 100.0 * len(wins) / len(ratios) if ratios else 0
print(f"M1 gate:")
print(f"  >=1.5x on {len(wins)}/{len(ratios)} queries ({pct:.0f}%)   [criterion: >=80%]")
print(f"  slower than Java on {len(losses)} queries: {', '.join(losses) or 'none'}   [criterion: none]")
print(f"  recall mismatches: {len(mismatch)}   [criterion: 0]")
passed = pct >= 80 and not losses and not mismatch
print(f"  => {'PASS' if passed else 'FAIL'}")
