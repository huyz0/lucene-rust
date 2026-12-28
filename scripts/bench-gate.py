#!/usr/bin/env python3
"""The on-demand performance gate: the benchmark query mix, both engines on
the same index, failing on

  * a recall mismatch (the engines disagree on hits: timings are meaningless),
  * a query slower than Lucene (Rust/Java qps ratio below 1.0), or
  * a query regressed from the recorded baseline ratio by more than --regress.

A ratio, not a qps number, is what is gated: both engines run in the same job
on the same machine, one after the other, so the runner's own speed cancels
out. A query that fails is measured again, both engines, up to --retries more
times, and fails the gate only if its best ratio still fails -- a single noisy
pass (runs move by about +-9% on a quiet machine) does not.

    scripts/bench-gate.py --index benchmarks/.corpus/merged \\
        --baseline benchmarks/baseline/local/merged.tsv [--history FILE] \\
        [--retries 2] [--regress 0.10] [--update-baseline] \\
        [--negative-control N] [--measure-ms MS] [--warmup-ms MS]

--negative-control N runs the Rust side N times per timed query (a known
N-fold regression, `BENCH_NEGATIVE_CONTROL` in the runner) and inverts the
exit status: 0 when the gate caught it, 1 when it passed a build it should
have failed. A gate nobody has seen fail is not trusted (AGENTS.md #10).

Exit 0 pass, 1 fail, 2 usage or harness error. Standard library only.
"""
import argparse
import csv
import datetime
import json
import os
import subprocess
import sys
import tempfile

from bench_results import load_tsv, positive, queries

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def compare(args, queries, env):
    """One bench-compare pass; its joined per-query rows."""
    with tempfile.TemporaryDirectory() as folder:
        out = os.path.join(folder, "results.tsv")
        cmd = [os.path.join(ROOT, "scripts", "bench-compare.sh"), "--index", args.index,
               "--queries", queries, "--tsv", out,
               "--warmup-ms", str(args.warmup_ms), "--measure-ms", str(args.measure_ms)]
        r = subprocess.run(cmd, env=env)
        if r.returncode != 0:
            print(f"bench-gate: bench-compare exited {r.returncode}", file=sys.stderr)
            sys.exit(2)
        return read_pass(out, queries)


def read_pass(path, query_file):
    return validate_pass(path, queries(query_file))


def validate_pass(path, expected):
    rows = load_tsv(path, expected)
    for key, row in rows.items():
        if row["recall"] not in ("ok", "tie", "mismatch"):
            raise ValueError(f"{key}: invalid recall verdict")
        if positive(row["ratio"]) != positive(row["rust_qps"]) / positive(row["java_qps"]):
            raise ValueError(f"{key}: inconsistent ratio")
    return rows


def verdict(qid, ratio, recall, baseline, regress):
    """Why `qid` fails, or None."""
    if recall == "mismatch":
        return "recall mismatch"
    if ratio < 1.0:
        return f"slower than Lucene ({ratio:.2f}x)"
    base = baseline.get(qid)
    if base is not None and ratio < base * (1.0 - regress):
        return f"regressed from {base:.2f}x to {ratio:.2f}x"
    return None


def partition(lines, part, count):
    if not 0 <= part < count <= len(lines):
        raise ValueError("invalid query partition")
    return dict(list(lines.items())[part::count])


def combine(folder, lines, count):
    rows = {}
    for part in range(count):
        path = os.path.join(folder, f"part-{part}.tsv")
        rows.update(validate_pass(path, partition(lines, part, count)))
    return {q: rows[q] for q in lines}


def main():
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("--index", required=True)
    p.add_argument("--queries", default=os.path.join(ROOT, "benchmarks", "queries.tsv"))
    p.add_argument("--baseline", required=True)
    p.add_argument("--require-baseline", action="store_true")
    p.add_argument("--history")
    p.add_argument("--retries", type=int, default=2)
    p.add_argument("--regress", type=float, default=0.10)
    p.add_argument("--update-baseline", action="store_true")
    p.add_argument("--negative-control", type=int, default=0)
    p.add_argument("--warmup-ms", type=int, default=2000)
    p.add_argument("--measure-ms", type=int, default=3000)
    p.add_argument("--parts", type=int, default=1)
    mode = p.add_mutually_exclusive_group()
    mode.add_argument("--part", type=int, help="measure a zero-based partition and save its TSV")
    mode.add_argument("--combine", help="gate the completed partition files in this directory")
    args = p.parse_args()

    if args.parts < 1 or (args.parts != 1 and args.part is None and not args.combine):
        p.error("specify a positive partition count and a partition mode")
    if args.part is not None and args.history:
        p.error("only the combined gate writes history")

    if args.warmup_ms < 0 or args.measure_ms <= 0:
        p.error("warmup must be nonnegative and measurement must be positive")
    if args.retries < 0 or not 0 <= args.regress < 1:
        p.error("invalid retry or regression setting")
    if args.negative_control > 1 and args.update_baseline:
        p.error("negative controls cannot update baselines")
    lines = queries(args.queries)
    env = dict(os.environ)
    if args.negative_control > 1:
        env["BENCH_NEGATIVE_CONTROL"] = str(args.negative_control)
    baseline = {}
    if args.require_baseline and args.update_baseline:
        p.error("cannot update a required reference baseline")
    if (args.require_baseline or os.path.exists(args.baseline)) and not args.update_baseline:
        baseline = {k: positive(v["ratio"]) for k, v in load_tsv(args.baseline, lines).items()}
    elif not args.update_baseline:
        # Ratios move with the CPU: a baseline is only meaningful on the
        # machine class that recorded it, so none means no regression rule.
        print(f"bench-gate: no baseline at {args.baseline}; only the "
              "slower-than-Lucene and recall rules apply")

    if args.combine is not None:
        rows = combine(args.combine, lines, args.parts)
    elif args.part is not None:
        lines = partition(lines, args.part, args.parts)
        with tempfile.TemporaryDirectory() as folder:
            subset = os.path.join(folder, "queries.tsv")
            with open(subset, "w") as f:
                f.writelines(lines.values())
            rows = compare(args, subset, env)
    else:
        rows = compare(args, args.queries, env)
    best = {k: float(v["ratio"]) for k, v in rows.items()}
    recall = {k: v["recall"] for k, v in rows.items()}

    # Re-measure what failed on timing alone; a recall mismatch is not noise.
    for attempt in range(0 if args.combine is not None else args.retries):
        again = [q for q in best
                 if recall[q] != "mismatch" and verdict(q, best[q], recall[q], baseline, args.regress)]
        if not again:
            break
        print(f"bench-gate: re-measuring {len(again)} (attempt {attempt + 2}): {', '.join(again)}")
        with tempfile.TemporaryDirectory() as folder:
            subset = os.path.join(folder, "retry.tsv")
            with open(subset, "w") as t:
                t.writelines(lines[q] for q in again)
            for q, r in compare(args, subset, env).items():
                if float(r["ratio"]) > best[q]:
                    rows[q] = r
                    best[q] = float(r["ratio"])
                if r["recall"] == "mismatch":
                    recall[q] = "mismatch"

    # Publish even failing measurements. Only the complete layout can pass
    # the gate, write history or establish a baseline.
    if args.part is not None:
        with open(f"part-{args.part}.tsv", "w", newline="") as f:
            writer = csv.DictWriter(f, fieldnames=["id", "rust_qps", "java_qps", "ratio", "recall"],
                                    delimiter="\t", lineterminator="\n")
            writer.writeheader()
            for q in lines:
                writer.writerow(dict(rows[q], recall=recall[q]))
        return 0

    failures = {q: v for q in best if (v := verdict(q, best[q], recall[q], baseline, args.regress))}

    variant = os.path.basename(os.path.normpath(args.index))
    ratios = sorted(best.values())
    median = ratios[len(ratios) // 2] if ratios else 0.0
    summary = [f"### Performance gate: `{variant}`", "",
               f"{len(best)} queries, median Rust/Lucene ratio {median:.2f}x, "
               f"minimum {min(ratios, default=0):.2f}x, "
               f">=1.5x on {sum(r >= 1.5 for r in ratios)}/{len(ratios)}", ""]
    if failures:
        summary.append("| query | why |")
        summary.append("|---|---|")
        summary += [f"| {q} | {why} |" for q, why in sorted(failures.items())]
    else:
        summary.append("No query is slower than Lucene or regressed from the baseline.")
    text = "\n".join(summary)
    print(text)
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as f:
            f.write(text + "\n\n")

    if args.history:
        commit = subprocess.run(["git", "-C", ROOT, "rev-parse", "HEAD"],
                                capture_output=True, text=True).stdout.strip()
        with open(args.history, "a") as f:
            f.write(json.dumps({
                "date": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
                "commit": commit, "variant": variant,
                "negative_control": args.negative_control,
                "ratios": best, "failures": failures}) + "\n")

    if args.update_baseline:
        if failures:
            print("bench-gate: not recording a baseline that fails the gate", file=sys.stderr)
            return 1
        os.makedirs(os.path.dirname(os.path.abspath(args.baseline)), exist_ok=True)
        with open(args.baseline, "w") as f:
            f.write("id\tratio\n")
            for q in rows:
                f.write(f"{q}\t{best[q]:.4f}\n")
        print(f"bench-gate: baseline written to {args.baseline}")

    if args.negative_control > 1:
        if "mismatch" in recall.values():
            print("bench-gate: recall mismatch invalidates negative control", file=sys.stderr)
            return 1
        if failures:
            print(f"bench-gate: negative control caught ({len(failures)} queries failed)")
            return 0
        print("bench-gate: NEGATIVE CONTROL PASSED THE GATE -- the gate cannot see a "
              f"{args.negative_control}x regression", file=sys.stderr)
        return 1
    return 1 if failures else 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (KeyError, ValueError, OSError) as error:
        print(f"bench-gate: {error}", file=sys.stderr)
        sys.exit(2)
