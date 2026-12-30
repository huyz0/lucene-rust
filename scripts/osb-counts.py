#!/usr/bin/env python3
"""Instruction counts of OpenSearch Benchmark operations replayed on the engine.

Each workload's capture (benchmarks/osb-replay/README.md) is replayed by
`osb-replay`: its index writes once into a fresh directory, outside Valgrind,
then each operation in its own process under Cachegrind, counting only the
second run of the operation's native calls (Cachegrind's start/stop client
requests; no start-up, reader opening or first-run loading). Indexing is
counted once per workload over its first --index-docs documents. Counts are
compared with benchmarks/baseline/counts/osb.tsv like scripts/perf-counts.py
does for the query mix: a move past the threshold either way fails.

  scripts/osb-counts.py --replay BIN --captures DIR [--update] [--out FILE]

Exit status: 0 within threshold, 1 a count moved past it (either way), 2 a run
failed or a replayed call returned another status than on the node. An
operation new to the baseline or missing from the run is listed, not failed.
"""

import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
IREFS = re.compile(r"I\s+refs:\s+([\d,]+)")
# One worker thread: Valgrind serialises threads, and the order in which
# several reach shared state changes the count (scripts/perf-counts.py).
ENV = dict(os.environ, RAYON_NUM_THREADS="1")
# Documents per index in the counted indexing run. Large documents (pmc
# articles, geoshape polygons) and vector graphs get fewer, so no workload's
# run takes more than about 2 billion instructions (~20 s under Cachegrind).
INDEX_DOCS = {"geoshape": 100, "pmc": 200, "terms_scale": 200, "vectorsearch": 500, "wiki": 200}
# Workloads whose searches also run over other layouts than the OSB one (one
# segment, no deletes): 8 segments, and 8 segments with every 10th document of
# each deleted, as a shard that has taken updates looks. Per-segment choices
# (counting strategies, skipping, caches) and deleted-doc handling only show
# there; a segment with deletes never takes the match-all shortcuts, so the
# terms workload runs both. Rows are `<workload>-<layout>/<operation>`.
SEGMENTS, DELETE_EVERY = 8, 10
LAYOUTS = {"big5": ["8seg-del"], "http_logs": ["8seg-del"], "nyc_taxis": ["8seg-del"],
           "terms_scale": ["8seg", "8seg-del"]}


def cachegrind(cmd):
    p = subprocess.run(["valgrind", "--tool=cachegrind", "--cache-sim=no", "--instr-at-start=no",
                        "--cachegrind-out-file=/dev/null", *cmd], capture_output=True, text=True, env=ENV)
    m = IREFS.search(p.stderr)
    if p.returncode != 0 or not m:
        tail = "\n".join([l for l in p.stderr.splitlines() if not l.startswith("==")][-5:])
        what = " ".join(c for c in cmd[1:] if not c.startswith("/"))
        raise RuntimeError(f"{what}: exit {p.returncode}\n{tail}")
    return int(m.group(1).replace(",", ""))


def read_tsv(path):
    out = {}
    if path.exists():
        for line in path.read_text().splitlines()[1:]:
            k, v = line.split("\t")
            out[k] = int(v)
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--replay", required=True, help="the osb-replay binary")
    ap.add_argument("--captures", required=True, help="directory of <workload>.bin captures")
    ap.add_argument("--work", help="where the replayed indices go (default: a temporary directory)")
    ap.add_argument("--baseline", default=str(ROOT / "benchmarks/baseline/counts/osb.tsv"))
    ap.add_argument("--threshold", type=float, default=0.03)
    # Counting starts and stops inside the replay (client requests), so process
    # start-up is not in the count and two runs agree exactly on almost every
    # operation; this only keeps operations of a few thousand instructions
    # (an empty result) from failing on a handful.
    ap.add_argument("--min-delta", type=int, default=20_000,
                    help="ignore moves smaller than this many instructions")
    ap.add_argument("--index-docs", type=int, default=2000,
                    help="documents per index in the counted indexing run")
    ap.add_argument("--only", help="only operations whose name contains this")
    ap.add_argument("--jobs", type=int, default=os.cpu_count() or 2)
    # The merge queue tests several pull requests together: each refreshed the
    # baseline for its own change, so the combination can count fewer
    # instructions than any committed baseline. There only a rise fails.
    ap.add_argument("--fewer-ok", action="store_true",
                    help="report counts that fell past the threshold without failing")
    ap.add_argument("--update", action="store_true")
    ap.add_argument("--out", help="also write this run's counts here")
    a = ap.parse_args()

    captures = sorted(Path(a.captures).glob("*.bin"))
    work = Path(a.work or tempfile.mkdtemp(prefix="osb-replay-"))
    rows = []
    try:
        for cap in captures:
            w = cap.stem
            idx = work / w
            shutil.rmtree(idx, ignore_errors=True)
            b = subprocess.run([a.replay, "build", str(cap), str(idx)], capture_output=True, text=True, env=ENV)
            if b.returncode != 0:
                print(f"osb-counts: building {w} failed\n{b.stderr[-2000:]}", file=sys.stderr)
                return 2
            seg = work / f"{w}.8seg"
            if w in LAYOUTS:
                shutil.rmtree(seg, ignore_errors=True)
                b = subprocess.run([a.replay, "build", str(cap), str(seg), "--segments", str(SEGMENTS)],
                                   capture_output=True, text=True, env=ENV)
                if b.returncode != 0:
                    print(f"osb-counts: building {w} in {SEGMENTS} segments failed\n{b.stderr[-2000:]}", file=sys.stderr)
                    return 2
            ops = subprocess.run([a.replay, "list", str(cap)], capture_output=True, text=True, check=True).stdout
            for line in ops.splitlines():
                name, calls = line.split("\t")
                if int(calls) == 0:
                    continue
                variants = [(name, [a.replay, "search", str(cap), str(idx), name])]
                for layout in LAYOUTS.get(w, []):
                    deletes = ["--delete-every", str(DELETE_EVERY)] if layout.endswith("-del") else []
                    variants.append((name.replace(f"{w}/", f"{w}-{layout}/", 1),
                                     [a.replay, "search", str(cap), str(seg), name, *deletes]))
                rows += [v for v in variants if not a.only or a.only in v[0]]
            if not a.only:
                shutil.rmtree(work / f"{w}.counted", ignore_errors=True)
                rows.append((f"{w}/index", [a.replay, "build", str(cap), str(work / f"{w}.counted"),
                                            "--docs", str(INDEX_DOCS.get(w, a.index_docs)), "--count"]))
        # The long indexing runs first, so the searches fill in around them.
        rows.sort(key=lambda r: not r[0].endswith("/index"))
        try:
            with ThreadPoolExecutor(a.jobs) as pool:
                futures = {name: pool.submit(cachegrind, cmd) for name, cmd in rows}
                got = {name: f.result() for name, f in futures.items()}
        except RuntimeError as e:
            print(f"osb-counts: {e}", file=sys.stderr)
            return 2
    finally:
        if not a.work:
            shutil.rmtree(work, ignore_errors=True)

    names = sorted(n for n, _ in rows)
    text = "id\tinstructions\n" + "".join(f"{k}\t{got[k]}\n" for k in names)
    if a.out:
        Path(a.out).write_text(text)
    base_path = Path(a.baseline)
    if a.update:
        base_path.parent.mkdir(parents=True, exist_ok=True)
        base_path.write_text(text)
        print(f"osb-counts: wrote {len(got)} counts to {base_path}")
        return 0
    base = read_tsv(base_path)
    if not base:
        print(f"osb-counts: no baseline at {base_path}; run with --update", file=sys.stderr)
        return 1
    # An operation joins or leaves the set when the node answers it with or
    # without native calls (one with none is not counted). That can change from
    # one capture to the next (http_logs/intra-cardinality-agg-with-total-hits
    # did), so it is reported, not failed: only a count that moved fails.
    bad, notes = [], []
    for k in names:
        if k not in base:
            notes.append(f"{k}\tnew operation, not in the baseline")
            continue
        r = got[k] / base[k] if base[k] else float("inf")
        if abs(r - 1) > a.threshold and abs(got[k] - base[k]) > a.min_delta:
            word = "MORE" if r > 1 else "fewer"
            line = f"{k}\t{r:.3f}x\t{word} instructions ({base[k]:,} -> {got[k]:,})"
            (notes if r < 1 and a.fewer_ok else bad).append(line)
    if not a.only:
        notes += [f"{k}\tin the baseline, not run (no native call this time)" for k in base if k not in got]
    print(f"osb-counts: {len(got)} counts, {len(bad)} outside {a.threshold:.0%} (and {a.min_delta:,} instructions)")
    for line in bad + notes:
        print(line)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
