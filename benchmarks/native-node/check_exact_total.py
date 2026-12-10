"""Exact totals and top hits of `track_total_hits: true` searches, compared between nodes.

  check_exact_total.py dump BASE OUT_DIR SHAPE FILE   run every query of a shape (text_bench.py prep's queries.json)
                                                      with track_total_hits true; write total + top-10 per line
  check_exact_total.py compare STOCK.jsonl A.jsonl B.jsonl...

`compare` requires the same `hits.total` (value and relation) in every file, and the same ids and scores
in A, B... which are builds of the plugin over the same index. STOCK is only compared on totals: a
separate bulk load gives other document ids and so another order among equal scores."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import text_bench as tb  # noqa: E402


def dump(base, out_dir, shape, path):
    queries = json.load(open(os.path.join(out_dir, "queries.json")))[shape]
    conn = tb.Conn(base)
    with open(path, "w") as fh:
        for q in queries:
            body = tb.body_for(shape, q)
            body["track_total_hits"] = True
            r, _ = conn.call("POST", "/txt/_search?request_cache=false", body)
            hits = r["hits"]
            fh.write(json.dumps({"q": q, "total": hits["total"], "top": [[h["_id"], h["_score"]] for h in hits["hits"]]}) + "\n")


def compare(paths):
    rows = [[json.loads(line) for line in open(p)] for p in paths]
    bad = 0
    for i, base in enumerate(rows[0]):
        for other in rows[1:]:
            if other[i]["total"] != base["total"]:
                bad += 1
                print("TOTAL MISMATCH", base["q"], base["total"], other[i]["total"])
        for other in rows[2:]:
            if other[i]["top"] != rows[1][i]["top"]:
                bad += 1
                print("TOP HITS MISMATCH", base["q"])
    print(f"{len(rows[0])} queries, {bad} mismatches")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    if sys.argv[1] == "dump":
        dump(*sys.argv[2:6])
    elif sys.argv[1] == "compare":
        compare(sys.argv[2:])
    else:
        sys.exit(__doc__)
