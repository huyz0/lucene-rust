"""Equal weight per query cell, with the same round paired across engines."""
import csv
import json
import math
import random
import statistics as stats
from collections import defaultdict

from report import paired, report
from tenant import cases


def summarize(out):
    meta = json.loads((out / "manifest.json").read_text())
    args = meta["arguments"]
    expected = {(name, case, args["top"], limit) for name in ("pages", "postings")
                for case in cases(name) for limit in ("exact", "10000")}
    report(out, expected)
    groups = defaultdict(list)
    times = defaultdict(dict)
    with (out / "samples.csv").open() as f:
        for data, case, top, limit, engine, rnd, total, relation, *samples in csv.reader(f):
            times[data, case, limit, engine][int(rnd)] = stats.median(map(int, samples))
    for data, case, _, limit in sorted(expected):
        key = data, case, limit
        groups[data, limit].append(key)
        if data == "pages" and case.split("-")[0] in (
                "topic", "department", "project", "template", "required", "visibility", "filter", "repeated"):
            groups["page vocabulary and filters", limit].append(key)
        if case != "universal-8":
            groups[data + " excluding universal-8", limit].append(key)
    lines = ["", "## Paired elapsed time by reference engine", "",
             "Negative values mean lower elapsed time. Each cell contributes equally. "
             "The intervals resample rounds for these fixed cases. Subsets overlap.", "",
             "| Workload | Limit | Cases | Main vs Java | Candidate vs Java | Candidate vs main |",
             "|---|---|---:|---:|---:|---:|"]
    rng = random.Random(args["seed"])
    for (label, limit), keys in sorted(groups.items()):
        values = []
        for a, b in (("base", "java"), ("adaptive", "java"), ("adaptive", "base")):
            logs = [stats.mean(math.log(times[*k, a][i] / times[*k, b][i]) for k in keys)
                    for i in range(args["rounds"])]
            point, lo, hi = paired(logs, rng)
            values.append(f"{point:+.1f}% [{lo:+.1f}, {hi:+.1f}]")
        lines.append(f"| {label} | {limit} | {len(keys)} | " + " | ".join(values) + " |")
    with (out / "report.md").open("a") as f:
        f.write("\n".join(lines) + "\n")
