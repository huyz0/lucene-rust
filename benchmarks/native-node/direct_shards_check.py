"""Direct search inside the search action (several shards, nodes, the security plugin): same answers as the search action.

  dump BASE OUT [USER ...]   run every shape (as each user, BENCHHTTP-style user:password, or none) on index `bench`
                             and record totals, ids, scores, sort values, sources and whether it was answered directly
  compare A.json B.json      differences between two dumps (a node with search.accelerated.direct.enabled false
                             against one with it on); exits non-zero on any

Load `bench` with bench_nodes.py (any shard count). `ADMIN=user:password` reads the plugin stats when the users
cannot. Compare on a quiet cluster. For a role that must fall back (field-level security or masking),
pass --fallback-user NAME to compare. Document-level filters alone allow direct execution."""
import argparse
import base64
import json
import os
import sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "opensearch-plugin", "e2e"))
import benchhttp as bh
import bench_nodes as bn
from direct_contract import valid_total

WANT = ["term, frequent", "term, rare", "match OR, 2 frequent", "match AND, frequent + mid", "match_phrase, 2 frequent",
        "multi_match", "bool match + range", "range on long", "term on keyword", "prefix on title",
        "match_all, sort by num", "match, sort by price", "count, track_total_hits"]


def shapes():
    s = [x for x in bn.shapes() if any(x[0].startswith(w) for w in WANT)]
    return s + [("match OR, size 100", {"size": 100, "query": {"match": {"body": "t1 t2"}}}),
                ("from 20 size 10, _source includes", {"from": 20, "size": 10, "_source": ["title", "num"], "query": {"match": {"body": "t3"}}}),
                ("sort num, search_after", {"query": {"match": {"body": "t4"}}, "sort": [{"num": "asc"}], "search_after": [500000]}),
                ("sort _score then num", {"query": {"match": {"body": "t5 t6"}}, "sort": ["_score", {"num": "desc"}]})]


def call(base, user, method, path, body=None):
    bh._AUTH = ("Authorization: Basic " + base64.b64encode(user.encode()).decode() + "\r\n") if user else ""
    return bh.Client(base).json(method, path, body)


def direct(base):
    stats = call(base, os.environ.get("ADMIN", ""), "GET", "/_plugins/accelerated/stats")
    return stats["direct_searches"]


def dump(base, out, users):
    res = {}
    for user in users or [""]:
        answered = 0
        for name, body in shapes():
            before = direct(base)
            r = call(base, user, "POST", "/bench/_search?request_cache=false", body)
            moved = direct(base) - before
            answered += moved
            key = f"{user.split(':')[0]}|{name}"
            if key in res:
                raise ValueError(f"duplicate scenario {key}")
            if moved not in (0, 1) or r["timed_out"] or r["_shards"]["failed"]:
                raise ValueError(f"inconclusive search for {key}")
            res[key] = {"direct": bool(moved), "hits": r["hits"], "shards": r["_shards"]}
        print(f"{user.split(':')[0] or '(no user)'}: {answered} of {len(shapes())} answered directly")
    with open(out, "w") as stream:
        json.dump(res, stream, indent=1)


def unique_fields(pairs):
    result = {}
    for name, value in pairs:
        if name in result:
            raise ValueError(f"duplicate key {name}")
        result[name] = value
    return result


def load(path):
    with open(path) as stream:
        data = json.load(stream, object_pairs_hook=unique_fields)
    if not isinstance(data, dict) or not data:
        raise ValueError(f"empty or invalid dump {path}")
    return data


def compare(a, b, fallback_users=()):
    reference, candidate = load(a), load(b)
    users = {name.partition("|")[0] for name in reference}
    if set(fallback_users) - users:
        raise ValueError("unknown fallback user")
    expected = {f"{user}|{name}" for user in users for name, _ in shapes()}
    bad = 0
    for key in sorted(expected | reference.keys() | candidate.keys()):
        if key not in expected or key not in reference or key not in candidate:
            print("INVENTORY", key)
        else:
            want, got = reference[key], candidate[key]
            direct_expected = key.partition("|")[0] not in fallback_users
            if want.get("direct") is not False or got.get("direct") is not direct_expected:
                print("ROUTE", key)
            elif not valid_total(want["hits"]) or not valid_total(got["hits"]):
                print("INVALID TOTAL", key)
            elif want["hits"] != got["hits"] or want["shards"] != got["shards"]:
                print("DIFF", key)
            else:
                continue
        bad += 1
    print(f"{bad} failures across {len(expected)} expected cases")
    return int(bad > 0)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    record = commands.add_parser("dump")
    record.add_argument("base")
    record.add_argument("out")
    record.add_argument("users", nargs="*")
    verify = commands.add_parser("compare")
    verify.add_argument("reference")
    verify.add_argument("candidate")
    verify.add_argument("--fallback-user", action="append", default=[])
    args = parser.parse_args()
    if args.command == "dump":
        dump(args.base, args.out, args.users)
    else:
        sys.exit(compare(args.reference, args.candidate, args.fallback_user))
