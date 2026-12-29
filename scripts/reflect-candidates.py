#!/usr/bin/env python3
"""List what could become a check, from the repo's own record.

The reflect skill runs this at the end of a unit of work. It prints, in a few
lines each:

* fix commits that share a conventional-commit scope (two or more in the
  window): the same kind of defect fixed twice is a class to encode;
* reverted commits;
* files touched by three or more fix commits;
* rules in scripts/rules.tsv still marked `judgment`.

It decides nothing: the agent picks which candidate becomes a check.

    python3 scripts/reflect-candidates.py [--since 30.days] [--max 10]
"""
import argparse
import collections
import csv
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FIX = re.compile(r"^fix(?:\(([^)]+)\))?!?:\s*(.*)")
REVERT = re.compile(r"^(?:Revert|revert)\b")


def log(since):
    out = subprocess.run(
        ["git", "log", f"--since={since}", "--no-merges", "--name-only", "--format=\x1e%h\x1f%s"],
        cwd=ROOT, capture_output=True, text=True, check=False,
    ).stdout
    for chunk in out.split("\x1e")[1:]:
        head, _, files = chunk.partition("\n")
        sha, _, subject = head.partition("\x1f")
        yield sha, subject, [f for f in files.splitlines() if f]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--since", default="30.days")
    ap.add_argument("--max", type=int, default=10)
    args = ap.parse_args()

    scopes = collections.defaultdict(list)
    files = collections.Counter()
    reverts = []
    commits = 0
    for sha, subject, paths in log(args.since):
        commits += 1
        if REVERT.match(subject):
            reverts.append(f"{sha} {subject}")
        m = FIX.match(subject)
        if m:
            scopes[m.group(1) or "(none)"].append(f"{sha} {m.group(2)}")
            files.update(paths)

    print(f"reflect-candidates: {commits} commits since {args.since}")
    repeated = sorted(((s, c) for s, c in scopes.items() if len(c) >= 2), key=lambda x: -len(x[1]))
    print(f"\nfix scopes seen twice or more ({len(repeated)}):")
    for scope, items in repeated[: args.max]:
        print(f"  {scope}: {len(items)} fixes, e.g. {items[0]}")
    print(f"\nreverts ({len(reverts)}):")
    for r in reverts[: args.max]:
        print(f"  {r}")
    hot = [(f, n) for f, n in files.most_common() if n >= 3]
    print(f"\nfiles in three or more fixes ({len(hot)}):")
    for f, n in hot[: args.max]:
        print(f"  {n} {f}")
    table = ROOT / "scripts/rules.tsv"
    judged = []
    if table.is_file():
        with open(table, encoding="utf-8", newline="") as fh:
            judged = [r for r in csv.DictReader(fh, delimiter="\t") if r["enforcer"] == "judgment"]
    print(f"\nrules still marked judgment ({len(judged)}):")
    for r in judged[: args.max]:
        print(f"  {r['id']}: {r['proof']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
