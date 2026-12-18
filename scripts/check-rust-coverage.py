#!/usr/bin/env python3
"""Require >95% line coverage in each repository Rust file across LCOV traces."""
import argparse
from collections import defaultdict
import csv
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]


def tracked_files():
    files = subprocess.check_output(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", "*.rs"], cwd=ROOT)
    return {name.decode() for name in files.split(b"\0") if name}


def read_trace(lines, root, tracked, counts, totals=None):
    """Merge repeated builds by line number. A hit in any binary covers that line."""
    source = None
    for number, line in enumerate(lines, 1):
        line = line.rstrip("\r\n")
        # llvm-cov can omit the final newline. Concatenating such traces
        # would attribute the next file's hits to the previous source.
        if line.startswith("end_of_record") and line != "end_of_record":
            raise ValueError(f"invalid record terminator at line {number}")
        if line.startswith("SF:"):
            if source is not None:
                raise ValueError(f"unclosed source record at line {number}")
            summary = {}
            path = (root / line[3:]).resolve()
            source = path.relative_to(root).as_posix() if path.is_relative_to(root) else ""
        elif line.startswith("DA:"):
            if source is None:
                raise ValueError(f"line counts outside a source record at line {number}")
            if source not in tracked:
                continue
            lineno, hits = line[3:].split(",")[:2]
            if not lineno.isdecimal() or not hits.isdecimal() or int(lineno) == 0:
                raise ValueError(f"invalid line counts at line {number}")
            row = counts[source]
            n = int(lineno)
            row[n] = row.get(n, False) or int(hits) > 0
        elif totals is not None and source in tracked and line.startswith(("LF:", "LH:")):
            if not line[3:].isdecimal() or line[:2] in summary:
                raise ValueError(f"invalid coverage summary at line {number}")
            summary[line[:2]] = int(line[3:])
        elif line == "end_of_record":
            if totals is not None and source in tracked and summary:
                if len(summary) != 2 or summary["LH"] > summary["LF"]:
                    raise ValueError(f"inconsistent coverage summary for {source}")
                # Separate records for the same source cannot be added safely.
                totals[source] = None if source in totals else (summary["LH"], summary["LF"])
            source = None
    if source is not None:
        raise ValueError(f"truncated report at {source}")


def hits_needed(covered, total):
    # Compare before rounding. 19/20 fails, 19001/20000 passes.
    return max(0, (19 * total) // 20 + 1 - covered)


def evaluate(tracked, counts):
    if not tracked:
        raise ValueError("empty Rust inventory")
    passed = 0
    missing = []
    below = []
    for path in sorted(tracked):
        lines = counts.get(path)
        if not lines:
            missing.append(path)
            continue
        total = len(lines)
        covered = sum(lines.values())
        needed = hits_needed(covered, total)
        if not needed:
            passed += 1
        else:
            below.append((needed, path, covered, total))
    return passed, below, missing


def write_csv(stream, tracked, counts, totals=None):
    """Include passing files and every missed source line for follow-up runs."""
    writer = csv.writer(stream)
    writer.writerow(["file", "status", "covered", "lines", "coverage", "additional_hits_needed", "missed_lines",
                     "first_trace_lh", "first_trace_lf", "first_trace_coverage"])
    for path in sorted(tracked):
        lines = counts.get(path)
        hit, found = (totals or {}).get(path) or ("", "")
        original = [hit, found, f"{hit / found:.4%}" if found else ""]
        if not lines:
            writer.writerow([path, "unmeasured", "", "", "", "", "", *original])
            continue
        total = len(lines)
        covered = sum(lines.values())
        needed = hits_needed(covered, total)
        missed = " ".join(str(n) for n in sorted(lines) if not lines[n])
        writer.writerow([path, "at_or_below" if needed else "pass", covered, total, f"{covered / total:.4%}", needed, missed, *original])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("traces", nargs="+", type=Path, help="LCOV traces for this checkout")
    parser.add_argument("--csv", type=Path, help="write all files and missed lines to this CSV")
    args = parser.parse_args()
    tracked = tracked_files()
    counts = defaultdict(dict)
    totals = {}
    for index, trace in enumerate(args.traces):
        with trace.open() as stream:
            read_trace(stream, ROOT, tracked, counts, totals if index == 0 else None)
    passed, below, missing = evaluate(tracked, counts)
    if args.csv:
        with args.csv.open("w", newline="") as stream:
            write_csv(stream, tracked, counts, totals)
    print(f"Distinct source lines. Over 95%: {passed}/{len(tracked)}. At or below: {len(below)}. Unmeasured: {len(missing)}.")
    print("Coverage\tCovered/lines\tAdditional hits needed\tFile")
    for needed, path, covered, total in sorted(below, reverse=True):
        print(f"{covered / total:.4%}\t{covered}/{total}\t{needed}\t{path}")
    for path in missing:
        print(f"unmeasured\t-\t-\t{path}")
    return int(bool(below or missing))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(f"Cannot verify Rust coverage: {error}")
