#!/usr/bin/env python3
"""Fetches the pinned corpus slices of corpora.tsv into DIR/<workload>/<file>.

Each OpenSearch Benchmark corpus is streamed, decompressed and cut after its first `lines`
documents (the download stops there), then checked against the pinned SHA-256. A `lines` of 0
downloads the whole file (the Wikipedia parquet). Slices already present and matching are kept.

  python3 corpora.py DIR [WORKLOAD...]
"""

import hashlib
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
DECOMPRESS = {"bz2": ["bzip2", "-dc"], "gz": ["gzip", "-dc"], "zst": ["zstd", "-dc"]}


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def fetch(url, dst, lines):
    tmp = dst.with_suffix(dst.suffix + ".tmp")
    if lines == 0:
        subprocess.run(["curl", "-fsSL", "--retry", "4", "-o", str(tmp), url], check=True)
    else:
        ext = url.rsplit(".", 1)[1]
        curl = subprocess.Popen(["curl", "-fsSL", "--retry", "4", url], stdout=subprocess.PIPE)
        dec = subprocess.Popen(DECOMPRESS[ext], stdin=curl.stdout, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        n = 0
        with open(tmp, "wb") as f:
            for line in dec.stdout:
                f.write(line)
                n += 1
                if n >= lines:
                    break
        dec.kill()
        curl.kill()
        if n < lines:
            sys.exit(f"{url}: {n} lines, expected {lines}")
    tmp.rename(dst)


def main():
    out = Path(sys.argv[1])
    only = set(sys.argv[2:])
    for line in (HERE / "corpora.tsv").read_text().splitlines():
        if line.startswith("#") or not line.strip():
            continue
        workload, name, lines, digest, url = line.split("\t")
        if only and workload not in only:
            continue
        dst = out / workload / name
        dst.parent.mkdir(parents=True, exist_ok=True)
        if not (dst.exists() and sha256(dst) == digest):
            fetch(url, dst, int(lines))
        got = sha256(dst)
        if got != digest:
            sys.exit(f"{workload}/{name}: sha256 {got}, pinned {digest}")
        print(f"{workload}/{name}\tok", flush=True)


if __name__ == "__main__":
    main()
