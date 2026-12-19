"""Validate both JUnitCore runs before comparing their known failures."""
from pathlib import Path
import re
import sys


def parse(text, status):
    lines = text.rstrip().splitlines()
    summary = lines[-1] if lines else ""
    ok = re.fullmatch(r"OK \((\d+) tests?\)", summary)
    failed = re.fullmatch(r"Tests run: (\d+),\s+Failures: (\d+)", summary)
    if not (ok or failed):
        raise ValueError(f"incomplete JUnit report ending in {summary!r}")
    count = int((ok or failed)[1])
    failures = int(failed[2]) if failed else 0
    names = re.findall(r"^(\d+)\) (.+)$", text, flags=re.MULTILINE)
    if (count == 0 or status != int(bool(failures)) or bool(failed) != bool(failures)
            or [int(i) for i, _ in names] != list(range(1, failures + 1))):
        raise ValueError(f"inconsistent JUnit report: {summary} exit={status} failures={len(names)}")
    return count, [name for _, name in names]


def compare(root):
    counts = {}
    for side in ("rust", "stock"):
        folder = root / side
        count, names = parse((folder / "out.txt").read_text(), int((folder / "status").read_text()))
        counts[side] = count
        (folder / "failures.txt").write_text("".join(name + "\n" for name in sorted(names)))
        print(f"yaml ({side}) ran {count} tests with {len(names)} failures")
    if counts["rust"] != counts["stock"]:
        raise ValueError(f"different YAML test counts: {counts}")


if __name__ == "__main__":
    compare(Path(sys.argv[1]))
