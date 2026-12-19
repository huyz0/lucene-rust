"""Check semantic dump completeness independently of agreement between writers."""
from pathlib import Path
import re
import sys


def validate(path):
    meta = path.with_suffix(".meta").read_text().split()
    if len(meta) != 3 or not all(v.isdecimal() for v in meta):
        raise ValueError(f"{path}: expected segments, maxDoc and numDocs")
    segments, maximum, live = map(int, meta)
    if not segments <= maximum or live > maximum or (segments == 0 and maximum):
        raise ValueError(f"{path}: impossible segment or document counts")
    docs = set()
    expected = {f"term w{i}" for i in range(10)} | {f"term x{i}" for i in range(13)}
    expected.update(f"phrase w{i} w{j}" for i in range(10) for j in range(0, 10, 3))
    expected.update(f"phrase w{i} x{i}" for i in range(10))
    expected.add("range pt -20..150")
    for line in path.read_text().splitlines():
        if match := re.fullmatch(r"doc (\d+) ver \S+ score \S+ cat \S+ pt \[.*\]", line):
            doc = int(match[1])
            if doc in docs:
                raise ValueError(f"{path}: duplicate document {doc}")
            docs.add(doc)
        elif re.fullmatch(r"block \d+@\d+ \d+ ok", line):
            continue
        else:
            key, sep, ids = line.partition(" [")
            if not sep or key not in expected or not ids.endswith("]"):
                raise ValueError(f"{path}: invalid or repeated result {line!r}")
            expected.remove(key)
            if ids != "]":
                hits = list(map(int, ids[:-1].split(", ")))
                if hits != sorted(set(hits)) or not docs.issuperset(hits):
                    raise ValueError(f"{path}: invalid hit list {line!r}")
    if len(docs) != live or expected:
        raise ValueError(f"{path}: found {len(docs)}/{live} docs, missing {sorted(expected)}")


if __name__ == "__main__":
    for seed in range(int(sys.argv[2]), int(sys.argv[3])):
        for engine in ("java", "rust"):
            validate(Path(sys.argv[1]) / f"{seed}.{engine}.txt")
