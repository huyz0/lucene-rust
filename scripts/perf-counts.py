#!/usr/bin/env python3
"""Instruction counts of the benchmark query mix, checked against a baseline.

Runs the release query runner under Cachegrind, one process per query, and
compares each query's retired instructions with
benchmarks/baseline/counts/<layout>.tsv. With one worker thread the
counts repeat to 0.2% whatever runs beside them, so a small threshold works
on any machine with the same Valgrind and toolchain, including a shared CI
runner. See
docs/benchmarks/perf-gate.md#instruction-counts.

  scripts/perf-counts.py --runner BIN --index benchmarks/.corpus/merged
  scripts/perf-counts.py ... --update      # rewrite the baseline

Exit status: 0 within threshold, 1 a query moved past it (either way, or
only up with --fewer-ok) or
is missing, 2 a run failed.
"""

import argparse
import os
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
IREFS = re.compile(r"I\s+refs:\s+([\d,]+)")
# One worker thread. With several, Valgrind's serialised scheduling decides
# when one segment's competitive score reaches another's, and a
# multi-segment top-k query (q57 segmented) moved 263M -> 443M instructions
# with the load beside it.
THREADS = "1"


def queries(path):
    rows = []
    for line in Path(path).read_text().splitlines():
        if line.strip() and not line.startswith("#"):
            rows.append((line.split("\t", 1)[0], line))
    return rows


def count(runner, index, qid, line, tmp):
    qfile = Path(tmp) / f"{qid}.tsv"
    qfile.write_text(line + "\n")
    env = dict(os.environ, RAYON_NUM_THREADS=THREADS)
    # Zero warmup and measurement: the runner does one warmup search and
    # its minimum five samples, so every count covers six searches.
    p = subprocess.run(
        ["valgrind", "--tool=cachegrind", "--cache-sim=no",
         "--cachegrind-out-file=/dev/null", runner, index, str(qfile), "0", "0"],
        capture_output=True, text=True, env=env)
    m = IREFS.search(p.stderr)
    if p.returncode != 0 or not m:
        tail = "\n".join(p.stderr.splitlines()[-5:])
        raise RuntimeError(f"{qid}: runner failed (exit {p.returncode})\n{tail}")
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
    ap.add_argument("--runner", required=True)
    ap.add_argument("--index", required=True)
    ap.add_argument("--queries", default=str(ROOT / "benchmarks/queries.tsv"))
    ap.add_argument("--baseline", help="default: benchmarks/baseline/counts/<index dir name>.tsv")
    ap.add_argument("--threshold", type=float, default=0.03)
    # The merge queue tests several pull requests together: each refreshed the
    # baseline for its own change, so the combination can count fewer
    # instructions than any committed baseline. There only a rise fails.
    ap.add_argument("--fewer-ok", action="store_true",
                    help="report counts that fell past the threshold without failing")
    # Process start-up differs by about 70-90k instructions between machines
    # (measured: this cloud box vs a hosted runner), which is 5% of the
    # smallest queries' counts.
    ap.add_argument("--min-delta", type=int, default=250_000,
                    help="ignore moves smaller than this many instructions")
    ap.add_argument("--jobs", type=int, default=os.cpu_count() or 2)
    ap.add_argument("--update", action="store_true")
    ap.add_argument("--out", help="also write this run's counts here")
    a = ap.parse_args()

    layout = Path(a.index).name
    base_path = Path(a.baseline) if a.baseline else ROOT / f"benchmarks/baseline/counts/{layout}.tsv"
    rows = queries(a.queries)
    with tempfile.TemporaryDirectory() as tmp, ThreadPoolExecutor(a.jobs) as pool:
        futures = {qid: pool.submit(count, a.runner, a.index, qid, line, tmp) for qid, line in rows}
        try:
            got = {qid: f.result() for qid, f in futures.items()}
        except RuntimeError as e:
            print(f"perf-counts: {e}", file=sys.stderr)
            return 2

    text = "id\tinstructions\n" + "".join(f"{k}\t{got[k]}\n" for k, _ in rows)
    if a.out:
        Path(a.out).write_text(text)
    if a.update:
        base_path.parent.mkdir(parents=True, exist_ok=True)
        base_path.write_text(text)
        print(f"perf-counts: wrote {len(got)} counts to {base_path.relative_to(ROOT)}")
        return 0

    base = read_tsv(base_path)
    if not base:
        print(f"perf-counts: no baseline at {base_path}; run with --update", file=sys.stderr)
        return 1
    bad, fewer = [], []
    for qid, _ in rows:
        if qid not in base:
            bad.append(f"{qid}\tnew query, not in the baseline")
            continue
        r = got[qid] / base[qid]
        if abs(r - 1) > a.threshold and abs(got[qid] - base[qid]) > a.min_delta:
            word = "MORE" if r > 1 else "fewer"
            line = f"{qid}\t{r:.3f}x\t{word} instructions ({base[qid]:,} -> {got[qid]:,})"
            if r < 1 and a.fewer_ok:
                fewer.append(line)
            else:
                bad.append(line)
    gone = sorted(set(base) - set(got))
    bad += [f"{q}\tin the baseline, not in the query mix" for q in gone]
    if bad:
        print(f"perf-counts {layout}: {len(bad)} of {len(rows)} queries moved more than "
              f"{a.threshold:.0%} or don't match the baseline:")
        print("\n".join(bad))
        print("If the change is intended, rerun with --update and commit "
              f"{base_path.relative_to(ROOT)} (Valgrind 3.22, the pinned toolchain).")
        return 1
    print(f"perf-counts {layout}: {len(rows)} queries within {a.threshold:.0%} of the baseline")
    if fewer:
        print(f"perf-counts {layout}: {len(fewer)} queries count fewer instructions than the baseline:")
        print("\n".join(fewer))
    return 0


if __name__ == "__main__":
    sys.exit(main())
