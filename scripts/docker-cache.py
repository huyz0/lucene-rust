"""Bound regenerable Cargo target volumes while docker-test holds its lock."""
import json
import os
import re
import subprocess
import sys

TARGET = re.compile(r"lucene-rust-target-[a-f0-9]{12}")
LABEL = "lucene-rust.cache=target"


def parse_size(value):
    # Docker's system df uses decimal units and rounds the displayed size.
    number, unit = re.fullmatch(r"([0-9.]+)\s*([kKMGT]?)B", value).groups()
    return int(float(number) * 1000 ** ["", "K", "M", "G", "T"].index(unit.upper()))


def candidates(volumes, active, limit):
    """Count all checkout targets but reclaim only detached, labelled caches."""
    total = 0
    unused = []
    for v in volumes:
        name = v["Name"]
        if not TARGET.fullmatch(name):
            continue
        size = parse_size(v["Size"])
        total += size
        if name != active and str(v["Links"]) == "0" and LABEL in (v.get("Labels") or "").split(","):
            unused.append((size, name))
    return total, sorted(unused, reverse=True) if total > limit else []


def trim(active):
    if not TARGET.fullmatch(active):
        raise ValueError("invalid active target")
    limit = int(os.environ.get("DOCKER_TARGETS_MAX_GB", "200")) * 2**30
    if limit <= 0:
        raise ValueError("DOCKER_TARGETS_MAX_GB must be positive")
    raw = subprocess.check_output(
        ["docker", "system", "df", "-v", "--format", "{{json .Volumes}}"], timeout=30
    )
    total, unused = candidates(json.loads(raw), active, limit)
    for size, name in unused:
        if total <= limit:
            break
        # Never force removal. Docker refuses a volume attached since the scan.
        if subprocess.run(["docker", "volume", "rm", name], timeout=30).returncode == 0:
            print(f"docker-test: reclaimed {size / 2**30:.1f} GiB from {name}", file=sys.stderr)
            total -= size
    if total > limit:
        print("docker-test: protected targets exceed the worktree budget", file=sys.stderr)


if __name__ == "__main__":
    trim(sys.argv[1])
