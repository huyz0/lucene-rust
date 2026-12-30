"""Compare committed search revisions on the same Java-written indexes."""
import argparse
import csv
from contextlib import ExitStack, contextmanager
import json
import math
import os
from pathlib import Path
import platform
import random
import re
import subprocess as sp
import sys
import time

import instructions
from build import build
from corpus import SOURCES
from indexes import index, java

MODES = {
    "boolean-scale": (100000, [2, 7, 8, 9, 16, 64, 256, 512, 1000], 8, 10),
    "quick": (10000, [2, 8, 64], 4, 5),
    "standard": (100000, [2, 4, 7, 8, 16, 64, 128], 8, 15),
    "comprehensive": (500000, [1, 2, 4, 7, 8, 16, 32, 64, 128, 256], 12, 25),
}


def cases(terms, widths, seed):
    """Use distinct terms in each clause list. Record actual df, not assumed density."""
    rng = random.Random(seed)
    for width in widths:
        if len(terms) < width:
            raise ValueError(f"Only {len(terms)} terms available for width {width}")
        # Pick the highest-frequency band whose frequencies differ by at most 2x.
        start = next((i for i in range(len(terms) - width + 1)
                      if terms[i][0] <= 2 * terms[i+width-1][0]), 0)
        pools = {
            "common": terms[start:start+width],
            "rare": rng.sample(terms[-max(width, len(terms)//4):], width),
            "mixed": [terms[0], *rng.sample(terms[1:], width-1)],
        }
        for kind, picked in pools.items():
            yield f"{kind}-{width}", picked


@contextmanager
def runner(command, path, env=None):
    with sp.Popen([*command, path], stdin=sp.PIPE, stdout=sp.PIPE, text=True, env=env) as p:
        try:
            yield p
        finally:
            p.stdin.close()
            if p.wait(timeout=30):
                raise RuntimeError(f"{command[0]} exited with {p.returncode}")


def request(p, repeats, top, limit, words):
    print(repeats, top, limit, *words, file=p.stdin, flush=True)
    line = p.stdout.readline()
    if not line:
        raise RuntimeError(f"Runner {p.args[0]} stopped without replying")
    answer, timings = line.split("\t")
    total, relation, *hits = answer.split()
    scores = [(int(doc), float(score)) for doc, score in (hit.split(":") for hit in hits)]
    ns = list(map(int, timings.split()))
    if len(ns) != repeats or min(ns) <= 0:
        raise ValueError("Invalid samples")
    return (int(total), relation, scores), ns


def verify(ref, answer, threshold, top):
    actual, relation, scores = answer
    total, exact, expected = ref
    if exact != "eq" or len(expected) != min(top, total):
        raise ValueError("Invalid Java exact reference")
    valid = (relation == "eq" and actual == total) or (
        threshold is not None and relation == "gte" and max(threshold, len(expected)) <= actual <= total)
    if not valid or len(scores) != len(expected):
        raise ValueError(f"Totals or top-k size differ: {ref} vs {answer}")
    for (i, x), (j, y) in zip(expected, scores):
        if i != j or not math.isclose(x, y, rel_tol=0, abs_tol=1e-5):
            raise ValueError(f"Ordered hits or scores differ: {ref} vs {answer}")


def usage(p):
    fields = Path(f"/proc/{p.pid}/stat").read_text().rsplit(")", 1)[1].split()
    ticks = int(fields[11]) + int(fields[12])
    status = Path(f"/proc/{p.pid}/status").read_text()
    return ticks / os.sysconf("SC_CLK_TCK"), int(re.search(r"VmHWM:\s+(\d+)", status)[1])


def replay(args, name, segment_count, commands, out, samples):
    path, sha, terms, pairs = index(args.cache, name, args.docs, segment_count, args.deletes, args.analyzer)
    shapes = dict(cases(terms, args.widths, args.seed)) if "boolean" in args.queries else {}
    if "term" in args.queries:
        shapes.update(dict(cases(terms, [1], args.seed)))
    if "phrase" in args.queries:
        if len(pairs) < 3:
            raise ValueError("Not enough adjacent terms to sample phrases")
        dfs = {word: df for df, word in terms}
        for kind, pos in [("common", 0), ("middle", len(pairs)//2), ("rare", -1)]:
            shapes[f"phrase-{kind}"] = [(dfs.get(w, 1), w) for w in pairs[pos][1].split()]
    if "head" in args.queries:
        for width in args.widths:
            if width > len(terms):
                raise ValueError("Not enough terms for unbalanced head")
            shapes[f"head-{width}"] = terms[:width]
    if "range" in args.queries:
        for width in (2, 5):
            shapes[f"range-{width}"] = terms[:width]
    for kind in ("prefix", "wildcard", "fuzzy"):
        if kind in args.queries:
            df, term = next((df, t) for df, t in terms if len(t) >= 5 and t.isalnum())
            pattern = {"prefix": term[:-2], "wildcard": term[:-2] + "?" + term[-1], "fuzzy": term}[kind]
            shapes[f"{kind}-head"] = [(df, pattern)]
    if "termphrase" in args.queries:
        # A frequent term next to a phrase: an exact total walks positions.
        if len(pairs) < 3:
            raise ValueError("Not enough adjacent terms to sample phrases")
        dfs = {word: df for df, word in terms}
        for kind, pos in [("common", 0), ("middle", len(pairs)//2), ("rare", -1)]:
            words = [(dfs.get(w, 1), w) for w in pairs[pos][1].split()]
            for occur in ("andphrase", "orphrase"):
                shapes[f"{occur}-{kind}"] = [terms[0], *words]
    if "termspan" in args.queries:
        # A term beside a span union of near pairs over frequent words (the
        # three most frequent skipped: near every document): the union's
        # positions are read per candidate.
        if len(terms) < 8:
            raise ValueError("Not enough terms for span unions")
        union = terms[3:6]
        near = lambda target: min(terms[6:], key=lambda t: abs(t[0] - target))
        for kind, head in [("frequent", terms[6]), ("middle", near(union[0][0] // 4)), ("rare", near(1000))]:
            for occur in ("andspan", "orspan"):
                shapes[f"{occur}-{kind}"] = [head, *union]
    if "orrange" in args.queries:
        # Terms beside a range, all optional: a count unions term postings
        # with the range's matches.
        shapes["orrange-common"] = terms[:1]
        shapes["orrange-rare"] = [terms[len(terms) // 2]]
    if "wide" in args.queries:
        # Expansions past the 16 terms Lucene rewrites to a disjunction, so the
        # constant-score union runs: a three-letter prefix and a wildcard on it.
        df, term = next((df, t) for df, t in terms if len(t) >= 5 and t[0].isalpha() and t.isalnum())
        shapes["prefix-wide"] = [(df, term[:3])]
        shapes["wildcard-wide"] = [(df, term[:2] + "?*")]
    label = f"{name}-s{segment_count}"
    print(f"{label}: {len(shapes)} term lists, {len(commands)} engines", flush=True)
    metadata = {"source": SOURCES[name], "corpus_sha256": sha, "index_key": path.parent.name,
                "frequencies_and_terms": shapes}
    (out / f"{label}.json").write_text(json.dumps(metadata, indent=2))
    refs = {}
    rng = random.Random(args.seed)
    with ExitStack() as stack:
        engines = {k: stack.enter_context(runner(cmd, path)) for k, (cmd, _) in commands.items()}
        counters = instructions.attach(stack, engines, args.instructions)
        counts = csv.writer(stack.enter_context((out / f"{label}-instructions.csv").open("w")))
        plan = []
        for key, selected in shapes.items():
            words = [w for _, w in selected]
            kind = key.split("-")[0]
            if kind in ("phrase", "range", "prefix", "wildcard", "fuzzy", "andphrase", "orphrase", "andspan", "orspan", "orrange"):
                words.insert(0, "@" + kind)
            for top in args.top:
                ref, _ = request(engines["java"], 1, top, 2147483647, words)
                refs[key, top] = ref
                for threshold in args.thresholds:
                    plan.append((key, top, threshold, words))
        initial = {}
        for rnd in range(-1, args.rounds):
            rng.shuffle(plan)
            if rnd == 0:
                initial = {k: usage(p)[0] for k, p in engines.items()}
            for pos, (key, top, threshold, words) in enumerate(plan):
                order = list(engines)
                shift = (rnd + pos) % len(order)
                order = order[shift:] + order[:shift]
                if rnd % 2:
                    order.reverse()
                for engine in order:
                    limit = commands[engine][1] if threshold is None else threshold
                    count = (max(args.warmup, args.repeats) if engine == "java" else 3) if rnd < 0 else args.repeats
                    measure = counters and rnd >= 0
                    if measure:
                        before = instructions.snapshot(counters[engine])
                    answer, ns = request(engines[engine], count, top, limit, words)
                    if measure:
                        value = instructions.per_search(before, instructions.snapshot(counters[engine]), count)
                        if value is None and args.instructions == "required":
                            raise RuntimeError(f"Unscheduled instruction counter for {label} {engine} {key}")
                        counts.writerow([key, top, "exact" if threshold is None else threshold, engine, rnd, value])
                    try:
                        verify(refs[key, top], answer, threshold, top)
                    except ValueError as e:
                        raise ValueError(f"{label} {engine} {key} top={top} limit={threshold}: {e}") from e
                    if rnd >= 0:
                        samples.writerow([label, key, top, "exact" if threshold is None else threshold,
                                          engine, rnd, answer[0], answer[1], *ns])
        return {k: {"cpu_seconds": round((u := usage(p))[0] - initial[k], 3), "peak_rss_kib": u[1]}
                for k, p in engines.items()}


def numbers(value):
    return list(map(int, value.split(",")))


def arguments():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--base", required=True, help="Git revision")
    p.add_argument("--candidate", action="append", required=True, help="repeat [label=]REV or REV+PATCH_COMMIT")
    p.add_argument("--mode", choices=MODES, default="standard")
    p.add_argument("--datasets", default=",".join(SOURCES))
    p.add_argument("--analyzer", choices=["standard", "english"], default="standard")
    p.add_argument("--instructions", choices=["auto", "required", "off"], default="auto")
    p.add_argument("--queries", help="comma-separated boolean,term,phrase,head,range,prefix,wildcard,fuzzy,wide,termphrase,termspan,orrange")
    p.add_argument("--docs", type=int)
    p.add_argument("--widths", type=numbers)
    p.add_argument("--top", type=numbers, default=[10])
    p.add_argument("--thresholds", default="exact,10000", help="exact or integer thresholds, comma separated")
    p.add_argument("--segments", type=numbers, default=[1])
    p.add_argument("--deletes", type=int, default=0, choices=range(0, 100), metavar="PERCENT")
    p.add_argument("--warmup", type=int, default=30, help="minimum JVM searches per cell before measurement")
    p.add_argument("--rounds", type=int)
    p.add_argument("--repeats", type=int)
    p.add_argument("--seed", type=int, default=959)
    p.add_argument("--cpu", type=int, help="pin measurement to this logical CPU")
    p.add_argument("--profile", action="store_true", help="sample regressions after timing")
    p.add_argument("--output", type=Path, default=Path("validation-" + time.strftime("%Y%m%d-%H%M%S")))
    args = p.parse_args()
    args.cache = Path(os.environ.get("VALIDATE_CACHE", "~/.cache/lucene-validate")).expanduser().resolve()
    args.datasets = args.datasets.split(",")
    if args.queries is None:
        args.queries = "boolean,term,head,phrase,range" if args.mode == "boolean-scale" else "boolean"
    args.queries = args.queries.split(",")
    if set(args.queries) - {"boolean", "term", "phrase", "range", "head", "prefix", "wildcard", "fuzzy", "wide", "termphrase", "termspan", "orrange"}:
        p.error("Unknown query family, see --help")
    args.thresholds = [None if x == "exact" else int(x) for x in args.thresholds.split(",")]
    for key, default in zip(("docs", "widths", "rounds", "repeats"), MODES[args.mode]):
        if getattr(args, key) is None:
            setattr(args, key, default)
    for group in (args.queries, args.datasets, args.widths, args.top, args.thresholds, args.segments):
        if not group or len(set(group)) != len(group):
            p.error("Lists must contain unique values")
    if set(args.datasets) - SOURCES.keys():
        p.error(f"Choose datasets from {list(SOURCES)}")
    if min(args.docs, args.warmup, args.repeats, *args.widths, *args.top, *args.segments) < 1 or args.rounds < 2:
        p.error("Positive sizes and at least two rounds required")
    if any(t is not None and not 0 <= t <= 2147483647 for t in args.thresholds):
        p.error("Invalid hit threshold")
    return args


def main():
    from report import report
    args = arguments()
    specs = {"base": args.base}
    for i, value in enumerate(args.candidate, 1):
        label, sep, rev = value.partition("=")
        if not sep:
            label, rev = f"candidate{i}", value
        if label in specs or label == "java" or not re.fullmatch("[a-zA-Z0-9_-]+", label):
            raise ValueError(f"Invalid or duplicate label {label}")
        specs[label] = rev
    out = args.output
    out.mkdir(parents=True, exist_ok=False)
    commands = {"java": (java(args.cache)[0], 2147483647)}
    manifest = {"arguments": vars(args), "platform": platform.platform(), "revisions": {},
                "java": sp.check_output(["java", "-version"], stderr=sp.STDOUT, text=True),
                "rust": sp.check_output(["rustc", "-vV"], text=True), "usage": {}}
    for label, spec in specs.items():
        binary, exact, commits = build(args.cache / "bin", spec)
        commands[label] = ([binary], exact)
        manifest["revisions"][label] = {"commits": commits, "exact": exact, "build": binary.parent.name}
    if args.cpu is not None:
        os.sched_setaffinity(0, {args.cpu})
    with (out / "samples.csv").open("w") as stream:
        samples = csv.writer(stream)
        for count in args.segments:
            for name in args.datasets:
                usage_stats = replay(args, name, count, commands, out, samples)
                manifest["usage"][f"{name}-s{count}"] = usage_stats
                stream.flush()
                (out / "manifest.json").write_text(json.dumps(manifest, indent=2, default=str))
    regressions = report(out)
    if args.profile:
        from hotspots import profile
        profile(out, commands, regressions, args.cache)
    print(out.resolve() / "report.md")


if __name__ == "__main__":
    main()
