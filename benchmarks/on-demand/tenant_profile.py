"""Post-timing CPU samples for matched cases in Java and both Rust binaries."""
from collections import Counter
import csv
import json
from pathlib import Path
import subprocess as sp

from hotspots import profile
from validate import request, runner


def java_samples(recording):
    raw = sp.check_output(["jfr", "print", "--json", "--events", "jdk.ExecutionSample", recording])
    counts = Counter()
    for event in json.loads(raw)["recording"]["events"]:
        sample = event["values"]
        if sample["sampledThread"]["javaName"] != "main" or not sample["stackTrace"]:
            continue
        frames = sample["stackTrace"]["frames"]
        if frames:
            m = frames[0]["method"]
            counts[m["type"]["name"].replace("/", ".") + "." + m["name"]] += 1
    if not counts:
        raise ValueError(f"No Java main-thread samples in {recording}")
    return counts


def profile_cases(out, commands, cache, top, targets=None):
    with (out / "queries.csv").open() as f:
        times = {(r["dataset"], r["case"], r["limit"]): float(r["p50_us"])
                 for r in csv.DictReader(f) if r["engine"] == "java"}
    targets = targets or [("pages", "topic-3", "exact"), ("pages", "visibility-10", "exact"),
               ("pages", "union-16", "exact"), ("pages", "universal-8", "exact"),
               ("pages", "dense-8", "10000"), ("postings", "mixed-3", "exact"),
               ("postings", "universal-8", "exact"),
               ("pages", "visibility-10", "10000"), ("pages", "visibility-50", "10000"),
               ("pages", "visibility-90", "10000"), ("postings", "intersection-0", "exact")]
    profile(out, commands, [], cache, [("adaptive", (data, case, top, limit))
                                      for data, case, limit in targets])
    results = json.loads((out / "profiles.json").read_text())
    for data, case, limit in targets:
        print("JFR", data, case, limit, flush=True)
        meta = json.loads((out / (data + ".json")).read_text())
        index = cache / "indexes" / meta["index_key"] / "index"
        words = [w for _, w in meta["frequencies_and_terms"][case]]
        threshold = commands["java"][1] if limit == "exact" else int(limit)
        recording = (out / f"{data}-{case}-{limit}.jfr").resolve()
        with runner(commands["java"][0], index) as p:
            request(p, 30, top, threshold, words)
            sp.run(["jcmd", str(p.pid), "JFR.start", "name=replay", "settings=profile"],
                   check=True, stdout=sp.DEVNULL)
            repeats = max(20, min(150000, int(3500000 / max(1, times[data, case, limit]))))
            request(p, repeats, top, threshold, words)
            sp.run(["jcmd", str(p.pid), "JFR.stop", "name=replay", f'filename="{recording}"'],
                   check=True, stdout=sp.DEVNULL)
        counts = java_samples(recording)
        results.append(dict(engine="java", case=[data, case, top, limit],
                            samples=counts.total(), functions=counts.most_common(12)))
        (out / "profiles.json").write_text(json.dumps(results, indent=2))
