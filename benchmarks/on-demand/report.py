"""Summarize equal-weight query cells, keeping build rounds paired."""
from collections import defaultdict
import csv
import json
import math
from pathlib import Path
import random
import statistics as stats


def pct(seq, level):
    return sorted(seq)[math.ceil(len(seq) * level) - 1]


def paired(values, rng):
    # Each observation is the log ratio of medians in one round.
    draws = sorted(sum(rng.choices(values, k=len(values))) / len(values) for _ in range(1000))
    return tuple(100 * math.expm1(x) for x in (stats.mean(values), draws[24], draws[974]))


def report(out, expected=None):
    meta = json.loads((out / "manifest.json").read_text())
    args = meta["arguments"]
    builds = ["java", *meta["revisions"]]
    grouped = defaultdict(dict)
    with (out / "samples.csv").open() as f:
        for data, case, top, limit, engine, rnd, total, relation, *raw in csv.reader(f):
            cell = grouped[data, case, int(top), limit, engine]
            if engine not in builds or int(rnd) in cell or len(raw) != args["repeats"]:
                raise ValueError("Unexpected engine, duplicate round or incomplete samples")
            cell[int(rnd)] = [int(v)/1000 for v in raw]
    keys = sorted({key[:-1] for key in grouped})
    families = args.get("queries", ["boolean"])
    if expected is None:
        widths = set(args["widths"]) if "boolean" in families else set()
        if "term" in families:
            widths.add(1)
        cases = {f"{kind}-{width}" for width in widths for kind in ("common", "rare", "mixed")}
        if "phrase" in families:
            cases.update(["phrase-common", "phrase-middle", "phrase-rare"])
        if "head" in families:
            cases.update(f"head-{width}" for width in args["widths"])
        if "range" in families:
            cases.update(["range-2", "range-5"])
        cases.update(f"{kind}-head" for kind in ("prefix", "wildcard", "fuzzy") if kind in families)
        expected = {(f"{name}-s{n}", case, top, "exact" if limit is None else str(limit))
                    for name in args["datasets"] for n in args["segments"] for case in cases for top in args["top"] for limit in args["thresholds"]}
    if set(keys) != expected:
        raise ValueError("Unexpected or missing query cases")
    rounds = range(args["rounds"])
    rng = random.Random(args["seed"])
    totals = defaultdict(list)
    regressions = []
    with (out / "queries.csv").open("w") as file:
        writer = csv.writer(file)
        writer.writerow(["dataset", "case", "top", "limit", "engine", "p50_us", "p95_us", "p99_us",
                         "qps", "change_pct", "lo95", "hi95"])
        for key in keys:
            for label in builds:
                samples = grouped[(*key, label)]
                if set(samples) != set(rounds):
                    raise ValueError(f"Missing rounds for {key} {label}")
                times = [v for row in samples.values() for v in row]
                logs = [math.log(stats.median(samples[i]) / stats.median(grouped[(*key, "base")][i])) for i in rounds]
                delta, low, high = paired(logs, rng)
                writer.writerow([*key, label, *[round(x, 3) for x in (stats.median(times), pct(times, .95),
                                 pct(times, .99), 1e6/stats.mean(times), delta, low, high)]])
                if label in ("base", "java"):
                    continue
                totals[key[0], label].append((key, logs, delta, low, high))
                if low > 0 and delta > 10:
                    regressions.append((delta, key, label))
    lines = ["# Lucene search validation", "", f"{len(keys)} cases per engine, {len(rounds)} paired rounds, "
             f"{args['repeats']} measured searches per batch. All checked batches passed Java parity.",
             "", "Change in search time relative to base. Negative is faster. Each query case gets equal weight. "
             "Intervals resample paired rounds and describe this run only. Counts use >10% slower or faster "
             "with a 95% interval excluding zero. These are exploratory flags without multiple-testing adjustment.",
             "", "| Corpus | Build | Change (95% interval) | Exact | Bounded | Faster | Slower |",
             "|---|---|---:|---:|---:|---:|---:|"]
    for (name, label), items in sorted(totals.items()):
        def aggregate(group):
            if not group:
                return "—"
            point, lo, hi = paired([stats.mean(row[1][i] for row in group) for i in rounds], rng)
            return f"{point:+.1f}% [{lo:+.1f}, {hi:+.1f}]"
        faster = sum(d < -10 and hi < 0 for _, _, d, _, hi in items)
        slower = sum(d > 10 and lo > 0 for _, _, d, lo, _ in items)
        lines.append(f"| {name} | {label} | {aggregate(items)} | "
                     f"{aggregate([r for r in items if r[0][3]=='exact'])} | "
                     f"{aggregate([r for r in items if r[0][3]!='exact'])} | {faster} | {slower} |")
    if "head" in families and ("boolean" in families or "term" in families):
        duplicates = []
        for data in sorted({key[0] for key in keys}):
            shapes = json.loads((out / f"{data}.json").read_text())["frequencies_and_terms"]
            seen = {}
            for name, picked in shapes.items():
                if name.split("-")[0] in {"head", "common", "rare", "mixed"}:
                    words = tuple(word for _, word in picked)
                    if words in seen:
                        duplicates.append(f"- {data} {name} repeats {seen[words]}")
                    seen.setdefault(words, name)
        if duplicates:
            lines.extend(["", "## Identical term lists", "",
                          "Each label contributes separately to the aggregate.", "", *duplicates])
    lines.extend(["", "## Largest slowdowns", ""])
    for delta, key, label in sorted(regressions, reverse=True)[:12]:
        lines.append(f"- {label} +{delta:.1f}% on {key[0]}, {key[1]}, top {key[2]}, threshold {key[3]}")
    if not regressions:
        lines.append("No cases crossed the regression threshold.")
    lines.extend(["", "See queries.csv for Java and Rust p50, p95, p99 and throughput. "
                  "Tail percentiles with fewer than 100 measurements are only indicative. "
                  "The manifest records build revisions, process CPU seconds and high-water RSS. "
                  + ("NYC Taxis uses categorical and grid tokens. Wikipedia uses passages. "
                     if "datasets" in args else "The synthetic controls share the body field. ")
                  + "The timings cover Lucene search only.", ""])
    (out / "report.md").write_text("\n".join(lines))
    return sorted(regressions, reverse=True)
