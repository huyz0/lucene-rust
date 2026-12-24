"""Linux-only diagnostics. Always run outside timed rounds."""
import bisect
from collections import Counter
import csv
import json
import os
from pathlib import Path
import subprocess as sp
import tempfile

from build import HERE


def symbols(binary, hist):
    addresses = []
    names = []
    for line in sp.check_output(["nm", "-nC", binary], text=True).splitlines():
        parts = line.split(maxsplit=2)
        if len(parts) == 3 and parts[1] in ("T", "t"):
            addresses.append(int(parts[0], 16))
            names.append(parts[2])
    counts = Counter()
    for row in hist.read_text().splitlines():
        address, count = row.split()
        index = bisect.bisect_right(addresses, int(address, 16)) - 1
        if index >= 0:
            counts[names[index]] += int(count)
    return counts


def profile(out, commands, regressions, cache, targets=None):
    with (out / "queries.csv").open() as f:
        rows = list(csv.DictReader(f))
    times = {(r["engine"], (r["dataset"], r["case"], int(r["top"]), r["limit"])): float(r["p50_us"])
             for r in rows}
    selected = {}
    for _, key, label in regressions:
        selected.setdefault(label, key)
    # Include a positive control even when no cell regressed.
    for label in commands:
        if label not in ("java", "base"):
            selected.setdefault(label, max((k for e, k in times if e == label), key=lambda k: times["base", k]))
    profiles = []
    with tempfile.TemporaryDirectory() as folder:
        lib = Path(folder) / "sample.so"
        hist = Path(folder) / "bins"
        sp.run(["cc", "-O2", "-shared", "-fPIC", HERE / "samples.c", "-o", lib], check=True)
        for label, key in (selected.items() if targets is None else targets):
            data, case, top, threshold = key
            meta = json.loads((out / (data + ".json")).read_text())
            path = cache / "indexes" / meta["index_key"] / "index"
            words = [w for _, w in meta["frequencies_and_terms"][case]]
            kind = case.split("-")[0]
            if kind in ("phrase", "range", "prefix", "wildcard", "fuzzy"):
                words.insert(0, "@" + kind)
            for engine in ["base", label]:
                (binary,), exact = commands[engine]
                limit = str(exact) if threshold == "exact" else threshold
                query = " ".join([str(top), limit, *words]) + "\n"
                repeats = max(20, min(150000, int(2000000 / max(1, times[engine, key]))))
                sp.run([binary, path], input=f"{repeats} " + query, text=True, stdout=sp.DEVNULL, check=True,
                       env=dict(os.environ, LD_PRELOAD=str(lib), VALIDATE_SAMPLES=str(hist)))
                counts = symbols(binary, hist)
                res = sp.run([binary.with_name("count"), path], input="3 " + query + "10 " + query,
                             stdout=sp.DEVNULL, stderr=sp.PIPE, text=True, check=True)
                n, allocs, size = map(int, res.stderr.splitlines()[-1].split())
                profiles.append(dict(comparison=label, engine=engine, case=key,
                                     allocations_per_search=allocs/n, bytes_requested_per_search=size/n,
                                     samples=counts.total(), functions=counts.most_common(12)))
    (out / "profiles.json").write_text(json.dumps(profiles, indent=2))
