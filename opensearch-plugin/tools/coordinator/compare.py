"""Run the JSON-to-JSON comparison on one shared set of Lucene shards."""
import argparse
import json
import os
from pathlib import Path
import statistics
import struct
import subprocess
import tempfile

SHARDS = (1, 2, 8, 32, 64)
SIZES = (10, 100)
PHASES = ("stream", "full", "reduce", "parse")


def check(root):
    checked = 0
    for n in SHARDS:
        for k in SIZES:
            for term in range(9):
                for offset in (0, 7):
                    case = f"{n}-{k}-{term}-{offset}"
                    pages = []
                    for engine in ("java", "rust"):
                        page = json.loads((root / f"{engine}-{case}.json").read_bytes())
                        hits = page["hits"]
                        if len(hits) != (0 if term == 8 else k) or (term == 8 and page["total"] != 0):
                            raise ValueError(f"wrong hit count {engine} {case}")
                        for hit in hits:
                            # Compare binary32 scores even when shortest decimal spelling differs.
                            hit["score"] = struct.pack(">f", hit["score"])
                            source = hit["_source"]
                            if source["id"] != f"{hit['shard']}-{hit['doc']}" or source["bucket"] != term:
                                raise ValueError(f"wrong stored source {engine} {case}")
                        pages.append(page)
                    if pages[0] != pages[1]:
                        raise ValueError(f"Java/Rust response mismatch {case}: {pages[0]} vs {pages[1]}")
                    checked += 1
    print(f"{checked} matching pages", flush=True)


def run(command, path, engine):
    with path.open("w") as stream:
        subprocess.run(command, check=True, stdout=stream)
    phases = PHASES + (("tokenizer", "chunked") if engine == "rust" else ())
    times = {(phase, n, k): [] for phase in phases for n in SHARDS for k in SIZES}
    for line in path.read_text().splitlines():
        phase, n, k, elapsed = line.split()
        times[phase, int(n), int(k)].append(int(elapsed))
    if any(len(samples) != 21 or min(samples) <= 0 for samples in times.values()):
        raise ValueError(f"incomplete timings in {path}")
    return times


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("jar", type=Path)
    parser.add_argument("jackson", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--extended", action="store_true")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryDirectory(dir=args.out) as tmp:
        root = Path(tmp)
        java_src = Path(__file__).with_name("LocalSearch.java")
        for k in SIZES:
            for term in range(9):
                for offset in (0, 7):
                    body = {"query": {"term": {"bucket": str(term)}}, "size": k, "from": offset}
                    (root / f"request-{k}-{term}-{offset}.json").write_bytes(
                        json.dumps(body, separators=(",", ":")).encode())
        jars = os.pathsep.join(map(str, (args.jar, args.jackson)))
        subprocess.run(["javac", "-encoding", "UTF-8", "-cp", jars, "-d", root, java_src, java_src.with_name("Extended.java")], check=True)
        java = ["java", "-Xms512m", "-Xmx512m", "-XX:ActiveProcessorCount=2",
                "-Xbatch", "-XX:CompileThresholdScaling=0.25", "--add-modules", "jdk.incubator.vector",
                "-cp", str(root) + os.pathsep + jars, "LocalSearch", root]
        commands = {"java": java, "rust": [args.binary.resolve(), root]}
        if args.extended:
            from extended import benchmark
            return benchmark(root, commands, args.out)
        subprocess.run([*java, "build"], check=True)
        samples = {"java": [], "rust": []}
        for i, order in enumerate([("java", "rust"), ("rust", "java")]):
            for engine in order:
                print(f"round {i + 1}: {engine}", flush=True)
                for old in root.glob(engine + "-*.json"):
                    old.unlink()
                samples[engine].append(run(commands[engine], args.out / f"{engine}-{i}.txt", engine))
            check(root)
        for engine, phase in [("java", "parse"), ("rust", "tokenizer"), ("rust", "chunked"), ("rust", "parse")]:
            medians = [statistics.median(batch) for times in samples[engine]
                       for key, batch in times.items() if key[0] == phase]
            print(engine, phase, statistics.median(medians), "ns per request")
        for phase in PHASES:
            print(phase, "shards k  Java_us  Rust_us  Java/Rust   round_ratios")
            for _, n, k in (key for key in samples["java"][0] if key[0] == phase):
                j, r = [[statistics.median(t[phase, n, k]) for t in rounds] for rounds in samples.values()]
                jm, rm = statistics.mean(j), statistics.mean(r)
                print(f"{n:>6} {k:>3} {jm/1000:8.2f} {rm/1000:8.2f} {jm/rm:7.2f}x"
                      f"   {j[0]/r[0]:.2f}x {j[1]/r[1]:.2f}x")


if __name__ == "__main__":
    main()
