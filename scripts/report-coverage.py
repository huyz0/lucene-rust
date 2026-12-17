#!/usr/bin/env python3
"""Summarize llvm-cov line coverage without treating a missing report as a pass."""
from pathlib import Path
import re
import sys


def summary(report):
    files = 0
    below = []
    complete = False
    for row in report.splitlines():
        fields = row.split()
        if not fields or not (fields[0].endswith(".rs") or fields[0] == "TOTAL"):
            continue
        # Column 4 is region coverage. Column 10 counts lines.
        if (complete or len(fields) < 10 or not fields[7].isdigit() or not fields[8].isdigit()
                or not re.fullmatch(r"\d+(?:\.\d+)?%", fields[9])):
            raise ValueError(f"invalid coverage row: {row}")
        percent = float(fields[9][:-1])
        if percent > 100 or int(fields[8]) > int(fields[7]):
            raise ValueError(f"invalid coverage row: {row}")
        if fields[0] == "TOTAL":
            complete = True
            continue
        files += 1
        if 20 * int(fields[8]) >= int(fields[7]):
            below.append(f"{fields[9]}  {fields[0]}")
    if not files or not complete:
        raise ValueError("missing Rust file rows or TOTAL")
    if below:
        return "### Files at or below 95% line coverage\n```\n" + "\n".join(below) + "\n```"
    return f"Reported Rust files above 95% line coverage: {files} of {files}."


if __name__ == "__main__":
    try:
        print(summary(Path(sys.argv[1]).read_text()))
    except (OSError, ValueError) as error:
        print(f"Per-file coverage unavailable. {error}")
        sys.exit(1)
