"""Manual multi-engine replay for page and thin-postings indexes."""
import argparse
import csv
from contextlib import ExitStack
import hashlib
import json
import os
from pathlib import Path
import random
import subprocess as sp
import tempfile

from build import HERE, build
from indexes import java
from validate import request, runner, verify, usage


def prepare(cache, name, count, seed):
    cmd, key = java(cache)
    source = HERE / "Tenant.java"
    digest = hashlib.sha256(source.read_bytes() + key.encode()).hexdigest()
    target = cache / "indexes" / f"tenant-{name}-{count}-{seed}-{digest}"
    target.parent.mkdir(parents=True, exist_ok=True)
    if not target.exists():
        with tempfile.TemporaryDirectory(dir=target.parent) as tmp:
            path = Path(tmp)
            with (path / "stats").open("w") as stats:
                sp.run([*cmd[:-1], source, path / "index", str(count), name, str(seed)],
                       stdout=stats, check=True)
            path.rename(target)
    stats = {}
    df = {}
    for line in (target / "stats").read_text().splitlines():
        kind, value = line.split(" ", 1)
        if kind == "df":
            word, freq = value.split()
            df[word] = int(freq)
        else:
            stats[kind] = json.loads(value)
    if stats["docs"] != count or stats["segments"] != 1:
        raise ValueError("Wrong index size or segment count")
    return target / "index", stats, df


def cases(name):
    queries = {}
    for bp in (1, 10, 100, 500, 1000, 2000, 5000, 7500, 9000, 9900, 10000):
        queries[f"df-{bp}bp"] = [f"d{bp}"]
    for overlap in (0, 16, 30, 40):
        pair = ["left0", f"right{overlap}"]
        queries[f"union-{overlap}"] = pair
        queries[f"intersection-{overlap}"] = ["@and", *pair]
    for family in ("dense", "sparse", "together"):
        queries[family + "-8"] = [f"{family}{i}" for i in range(8)]
    queries["universal-8"] = ["d10000", *queries["dense-8"][1:]]
    queries["filter-medium"] = ["@permit", "visible1", "left0", "d2000", "right16"]
    queries["filter-dense"] = ["@permit", "visible1", "dense0", "dense1", "dense2"]
    queries["filter-wide"] = ["@permit", "visible1", *queries["dense-8"]]
    queries["filter-thin"] = ["@permit", "d10", "left0", "d2000", "right16"]
    queries["mixed-3"] = ["d9000", "sparse0", "d10"]
    if name == "pages":
        for width in (2, 3, 4, 5, 8, 12):
            queries[f"topic-{width}"] = ["project", "secur", "review", "risk", "design", "plan",
                                         "team", "incid", "respons", "statu", "action", "item"][:width]
        queries.update({
            "department": ["engin", "project0", "p0x1"],
            "template": ["@phrase", "secur", "review"],
            "required": ["@and", "project", "design", "review"],
            "project-rare": ["project0", "p0x1", "dept0x1", "g400"],
        })
        for pct in (1, 10, 50, 90):
            queries[f"visibility-{pct}"] = ["@permit", f"visible{pct}", "project", "secur", "review"]
        for pct in (1, 50):
            queries[f"repeated-{pct}"] = ["@permit", f"visible{pct}", "g1", "g10", "g100"]
    return queries


def expected_hits(case, n):
    if case.startswith("df-"):
        return n * int(case[3:-2]) // 10000
    if case.startswith(("union-", "intersection-")):
        overlap = int(case.split("-")[1])
        return n * (80 - overlap if case.startswith("union-") else overlap) // 100
    if case in ("together-8", "universal-8"):
        return n * (90 if case == "together-8" else 100) // 100
    return None


def replay(args, commands, name, index, stats, df, writer):
    queries = cases(name)
    metadata = dict(index_key=index.parent.name, stats=stats, frequencies_and_terms={})
    n = stats["docs"]
    for case, words in queries.items():
        metadata["frequencies_and_terms"][case] = [
            (None if w.startswith("@") else df[w], w) for w in words]
    (args.output / f"{name}.json").write_text(json.dumps(metadata, indent=2))
    rng = random.Random(args.seed)
    with ExitStack() as stack:
        engines = {k: stack.enter_context(runner(cmd, index)) for k, (cmd, _) in commands.items()}
        refs = {}
        for case, words in queries.items():
            answer, _ = request(engines["java"], 1, args.top, 2147483647, words)
            expected = expected_hits(case, n)
            if expected is not None and answer[0] != expected:
                raise ValueError(f"{name} {case} expected {expected} hits, got {answer[0]}")
            refs[case] = answer
        plan = [(case, limit) for case in queries for limit in (None, 10000)]
        for rnd in range(-1, args.rounds):
            print(name, "warmup" if rnd == -1 else f"round {rnd + 1}", flush=True)
            if rnd == 0:
                start = {k: usage(p)[0] for k, p in engines.items()}
            rng.shuffle(plan)
            for pos, (case, limit) in enumerate(plan):
                order = list(commands)
                offset = (rnd + pos) % len(order)
                order = order[offset:] + order[:offset]
                if rnd % 2:
                    order.reverse()
                for label in order:
                    threshold = commands[label][1] if limit is None else limit
                    count = args.repeats if rnd >= 0 else (20 if label == "java" else 3)
                    answer, ns = request(engines[label], count, args.top, threshold, queries[case])
                    try:
                        verify(refs[case], answer, limit, args.top)
                    except ValueError as e:
                        raise ValueError(f"{name} {case} {label} limit={limit}: {e}") from e
                    if rnd >= 0:
                        writer.writerow([name, case, args.top, "exact" if limit is None else limit,
                                         label, rnd, answer[0], answer[1], *ns])
        return {k: dict(cpu_seconds=round(usage(p)[0]-start[k], 3), peak_rss_kib=usage(p)[1])
                for k, p in engines.items()}


def main():
    from tenant_report import summarize
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--base", required=True)
    p.add_argument("--candidate", required=True)
    p.add_argument("--output", required=True, type=Path)
    p.add_argument("--docs", type=int, default=250000)
    p.add_argument("--postings", type=int, default=5000000)
    p.add_argument("--seed", type=int, default=959)
    p.add_argument("--rounds", type=int, default=8)
    p.add_argument("--repeats", type=int, default=13)
    p.add_argument("--top", type=int, default=10)
    p.add_argument("--cpu", type=int)
    p.add_argument("--profile", action="store_true")
    args = p.parse_args()
    for size in (args.docs, args.postings):
        if size < 10000 or size % 10000 or size > 10000000:
            p.error("Use multiples of 10,000 from 10,000 to 10,000,000")
    if args.rounds < 2 or min(args.repeats, args.top) < 1:
        p.error("Use at least two rounds and positive repeats and top")
    cache = Path(os.environ.get("VALIDATE_CACHE", "~/.cache/lucene-validate")).expanduser().resolve()
    args.output.mkdir(parents=True, exist_ok=False)
    commands = {"java": (java(cache)[0], 2147483647)}
    manifest = dict(arguments=vars(args), revisions={}, usage={}, cache=str(cache),
                    java=sp.check_output(["java", "-version"], stderr=sp.STDOUT, text=True),
                    rust=sp.check_output(["rustc", "-vV"], text=True))
    for label, spec in (("base", args.base), ("adaptive", args.candidate)):
        binary, limit, revisions = build(cache / "bin", spec)
        commands[label] = ([binary], limit)
        manifest["revisions"][label] = dict(objects=revisions, build=binary.parent.name, exact=limit)
    indexes = {name: prepare(cache, name, n, args.seed)
               for name, n in (("pages", args.docs), ("postings", args.postings))}
    if args.cpu is not None:
        os.sched_setaffinity(0, {args.cpu})
    with (args.output / "samples.csv").open("w") as stream:
        for name, index in indexes.items():
            manifest["usage"][name] = replay(args, commands, name, *index, csv.writer(stream))
            stream.flush()
            (args.output / "manifest.json").write_text(json.dumps(manifest, default=str, indent=2))
    summarize(args.output)
    if args.profile:
        from tenant_profile import profile_cases
        profile_cases(args.output, commands, cache, args.top)
    print(args.output.resolve() / "report.md")


if __name__ == "__main__":
    main()
