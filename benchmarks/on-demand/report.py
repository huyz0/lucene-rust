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
        if "termphrase" in families:
            cases.update(f"{o}-{k}" for o in ("andphrase", "orphrase") for k in ("common", "middle", "rare"))
        if "termspan" in families:
            cases.update(f"{o}-{k}" for o in ("andspan", "orspan") for k in ("frequent", "middle", "rare"))
        if "orrange" in families:
            cases.update(["orrange-common", "orrange-rare"])
        if "wide" in families:
            cases.update(["prefix-wide", "wildcard-wide"])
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
    lines.extend(["", "## Largest wall-time increases", ""])
    for delta, key, label in sorted(regressions, reverse=True)[:12]:
        dispersion = relative_mad(paired_times(grouped, key, label, "base", rounds))
        note = f" (noisy, {100*dispersion:.1f}% dispersion)" if dispersion > .05 else ""
        lines.append(f"- {label} +{delta:.1f}% on {key[0]}, {key[1]}, top {key[2]}, threshold {key[3]}{note}")
    if not regressions:
        lines.append("No cases crossed the regression threshold.")
    lines.extend(["", "See queries.csv for Java and Rust p50, p95, p99 and throughput. "
                  "Tail percentiles with fewer than 100 measurements are only indicative. "
                  "The manifest records build revisions, process CPU seconds and high-water RSS. "
                  + ("NYC Taxis uses categorical and grid tokens. Wikipedia uses passages. "
                     if "datasets" in args else "The synthetic controls share the body field. ")
                  + "The timings cover Lucene search only.", ""])
    if "instructions" in args:
        lines[3:3] = compare_work(out, keys, builds, grouped, rounds) + ["", "## Wall time"]
    (out / "report.md").write_text("\n".join(lines))
    return sorted(regressions, reverse=True)


def paired_times(grouped, key, candidate, reference, rounds):
    a, b = grouped[(*key, candidate)], grouped[(*key, reference)]
    return [stats.median(a[i]) / stats.median(b[i]) for i in rounds]


def relative_mad(values):
    middle = stats.median(values)
    return stats.median(abs(v - middle) for v in values) / middle


def compare_work(out, keys, builds, grouped, rounds):
    """Use paired rounds. Report unstable measurements instead of silently filtering them."""
    counts = defaultdict(dict)
    for data in {key[0] for key in keys}:
        path = out / f"{data}-instructions.csv"
        if path.exists():
            with path.open() as stream:
                for case, top, limit, engine, rnd, value in csv.reader(stream):
                    if value:
                        counts[data, case, int(top), limit, engine][int(rnd)] = float(value)
    rerun, slower, missing = [], [], 0
    stable = defaultdict(list)
    with (out / "comparison.csv").open("w") as stream:
        writer = csv.writer(stream)
        writer.writerow(["dataset", "case", "top", "limit", "candidate", "reference",
                         "time_ratio", "time_mad_pct", "candidate_insns", "reference_insns",
                         "instruction_ratio", "instruction_mad_pct", "status"])
        for key in keys:
            for candidate in builds[2:]:
                for reference in ("base", "java"):
                    a, b = ((*key, name) for name in (candidate, reference))
                    times = paired_times(grouped, key, candidate, reference, rounds)
                    noise = relative_mad(times)
                    metrics = [""] * 4
                    status = "timing only"
                    if all(i in counts[a] and i in counts[b] for i in rounds):
                        ratios = [counts[a][i] / counts[b][i] for i in rounds]
                        ratio, spread = stats.median(ratios), relative_mad(ratios)
                        metrics = [round(stats.median(counts[k].values())) for k in (a, b)]
                        metrics.extend([round(ratio, 5), round(100 * spread, 2)])
                        status = "instructions" if spread <= .05 else "rerun"
                        if status == "instructions":
                            stable[key[0], candidate, reference].append(ratio)
                            if reference == "base" and ratio > 1.05:
                                slower.append((ratio, candidate, key))
                    else:
                        missing += 1
                        if noise > .05:
                            status = "rerun"
                    if status == "rerun":
                        rerun.append((candidate, reference, key))
                    writer.writerow([*key, candidate, reference, round(stats.median(times), 5),
                                     round(100 * noise, 2), *metrics, status])
    lines = ["", "## Work and measurement noise", "",
             "comparison.csv reports candidate/reference, lower is better. Retired user instructions "
             "include the replay thread's protocol work per batch and exclude worker threads. "
             "Timing covers search. Noise is the relative median absolute deviation of paired ratios.",
             "", f"{missing} comparisons lack complete instruction counts. "
             f"{len(slower)} stable comparisons used over 5% more instructions than Rust base."]
    if stable:
        lines.extend(["", "| Dataset | Candidate | Reference | Stable cells | Instruction change (geomean) |",
                      "|---|---|---|---:|---:|"])
        for (data, label, ref), ratios in sorted(stable.items()):
            change = 100 * (stats.geometric_mean(ratios) - 1)
            lines.append(f"| {data} | {label} | {ref} | {len(ratios)} | {change:+.2f}% |")
        lines.append("")
    for ratio, label, key in sorted(slower, reverse=True)[:10]:
        lines.append(f"- {label} +{100*(ratio-1):.1f}% instructions on {key}")
    if rerun:
        warning = (f"Rerun {len(rerun)} noisy comparisons on an idle CPU with more rounds. "
                   "See comparison.csv rows marked rerun (>5% dispersion).")
        print(warning)
        lines.extend(["", warning])
    return lines
