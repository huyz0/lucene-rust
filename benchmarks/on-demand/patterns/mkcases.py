import sys, subprocess
from pathlib import Path
exec(open('/tmp/scripts/patterns_run.py').read().split("def main(")[0])
name = sys.argv[1]; layout = sys.argv[2]
P, m = patterns(Path.home()/".cache/patterns/idx"/f"{name}-{layout}")
rows = []
for l in subprocess.run(["python3", "/tmp/scripts/pairs.py", name], capture_output=True, text=True).stdout.splitlines():
    k, q, mode = l.split("\t")
    for lim in ("exact", "10000"): rows.append((f"{k}|{lim}", q, mode, lim))
for k in ("match_all", "term_kw", "term_kw2", "conj_smallrange_smallterm", "conj_bigrange_bigterm", "disj_bigrange_smallterm", "qs_filtered", "kw_in_range", "range_ts_big", "range_sort_ts_asc", "sort_num_desc_match"):
    q, mode = P[k]
    for lim in ("exact", "10000"): rows.append((f"{k}|{lim}", q, mode, lim))
q, mode = P["conj_smallrange_smallterm"]
rows.append(("absent_term|exact", q.rsplit(":", 1)[0] + ":zzzznotaterm", mode, "exact"))
for r in rows: print("\t".join(r))
w = P["qs_filtered"][0].split()[0].split(":")[-1]
for lim in ("exact", "10000"): print("\t".join((f"fuzzy|{lim}", f"must:fuzzy:body:{w}", "score", lim)))
