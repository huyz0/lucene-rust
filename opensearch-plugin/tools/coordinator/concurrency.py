"""Closed-loop local search with immediate or deliberately stalled readers."""
import argparse
import concurrent.futures
import csv
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
import tempfile
import time

from wire import checked, fixtures, peak


def rss(worker):
    if os.name != "nt":
        for line in Path(f"/proc/{worker.pid}/status").read_text().splitlines():
            if line.startswith("VmRSS:"):
                return int(line.split()[1]) * 1024
        raise RuntimeError("no RSS")
    import ctypes as c
    # PROCESS_MEMORY_COUNTERS has two DWORDs followed by eight SIZE_Ts.
    class Counters(c.Structure):
        _fields_ = [("size", c.c_uint32), ("faults", c.c_uint32), ("values", c.c_size_t * 8)]
    values = Counters()
    values.size = c.sizeof(values)
    if not c.windll.psapi.GetProcessMemoryInfo(c.c_void_p(int(worker._handle)), c.byref(values), values.size):
        raise c.WinError()
    return values.values[1]


def percentile(values, p):
    return sorted(values)[math.ceil(p * len(values) / 100) - 1] / 1e6


def trial(root, rust, command, clients, pause, args, ref):
    load = subprocess.Popen([rust, root, "load", str(clients), str(pause), str(args.seconds),
                             str(args.minimum)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    worker = None
    pool = concurrent.futures.ThreadPoolExecutor(1)
    try:
        port = int(pool.submit(load.stdout.readline).result(timeout=15))
        worker = subprocess.Popen([*command, str(clients), str(port)], stdout=subprocess.PIPE, text=True)
        result = pool.submit(load.stdout.readline)
        samples = []
        start = time.monotonic()
        while not result.done():
            if worker.poll() is not None or time.monotonic() - start > 180:
                raise RuntimeError(f"worker exit {worker.returncode} or timeout")
            samples.append((time.monotonic() - start, rss(worker)))
            time.sleep(.1)
        elapsed, window, size = map(int, result.result().split())
        end = time.monotonic() - start
        high = peak(worker.pid)
        load.communicate("x", timeout=15)
        stdout, _ = worker.communicate(timeout=30)
        if load.returncode or worker.returncode:
            raise RuntimeError(f"exits {load.returncode}, {worker.returncode}")
        body = (root / "reference.json").read_bytes()
        page = checked(body, 4000)
        if ref.setdefault("page", page) != page:
            raise ValueError("search results changed")
        times = json.loads((root / "times.json").read_text())
        writes = [json.loads(line) for line in stdout.splitlines()]
        if len(times) != clients or sorted(map(len, times)) != sorted(map(len, writes)):
            raise ValueError("client and worker counts disagree")
        measured = [v for t, v in samples if end - elapsed / 1e9 <= t <= end]
        return dict(elapsed=elapsed, window=window, wire_bytes=size, body_bytes=len(body),
                    peak=high, rss=measured, times=times, writes=writes)
    finally:
        for child in (worker, load):
            if child is not None and child.poll() is None:
                child.kill()
                child.wait()
        pool.shutdown()


def summary(runs):
    times = [x for r in runs for group in r["times"] for x in group]
    writes = [x for r in runs for group in r["writes"] for x in group]
    mem = [x for r in runs for x in r["rss"]]
    return [len(times), round(len(times) * 1e9 / sum(r["elapsed"] for r in runs), 2),
            *[round(percentile(times, p), 2) for p in (50, 95, 99)],
            round(percentile(writes, 50), 2), round(percentile(writes, 99), 2),
            round(statistics.median(mem) / 2**20, 2),
            round(max(r["peak"] for r in runs) / 2**20, 2)]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("lucene")
    parser.add_argument("jackson")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--seconds", type=int, default=6)
    parser.add_argument("--minimum", type=int, default=160)
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--clients", nargs="+", type=int, default=[1, 8, 32, 64])
    args = parser.parse_args()
    if min(args.seconds, args.minimum, args.rounds, *args.clients) < 1 or max(args.clients) > 64:
        parser.error("positive settings required, up to 64 clients")
    args.out.mkdir(parents=True, exist_ok=False)
    here = Path(__file__).resolve().parent
    jars = os.pathsep.join([args.lucene, args.jackson])
    rust = Path("target/release") / ("coordinator-stream.exe" if os.name == "nt" else "coordinator-stream")
    ref, results = {}, {}
    columns = "engine clients pause_ms n rps p50_ms p95_ms p99_ms write_p50_ms write_p99_ms rss_MiB peak_MiB".split()
    with tempfile.TemporaryDirectory(dir=args.out) as name:
        root = Path(name)
        fixtures(root)
        sources = ["LocalSearch", "Extended", "Wire", "NetworkFrame", "ConcurrentWire"]
        subprocess.run(["javac", "-encoding", "UTF-8", "-cp", jars, "-d", root,
                        *[here / f"{s}.java" for s in sources]], check=True)
        java = ["java", "-Xms256m", "-Xmx512m", "-Xbatch", "-XX:CompileThresholdScaling=0.25",
                "--add-modules", "jdk.incubator.vector", "-cp", str(root) + os.pathsep + jars]
        subprocess.run([*java, "LocalSearch", root, "build"], check=True)
        engines = {"java": [*java, "ConcurrentWire", root], "rust": [rust, root, "concurrent"]}
        print("CPUs", os.cpu_count(), *columns, flush=True)
        for i in range(args.rounds):
            direction = 1 if i % 2 == 0 else -1
            for clients in args.clients[::direction]:
                for pause in [0, 50][::direction]:
                    for engine in list(engines)[::direction]:
                        item = trial(root, rust, engines[engine], clients, pause, args, ref)
                        key = (engine, clients, pause)
                        results.setdefault(key, []).append(item)
                        (args.out / f"{engine}-{clients}-{pause}-{i}.json").write_text(json.dumps(item))
                        print(i, *key, *summary([item]), flush=True)
    with (args.out / "summary.csv").open("w", newline="") as f:
        writer = csv.writer(f)
        writer.writerow(columns)
        for key, runs in results.items():
            row = [*key, *summary(runs)]
            writer.writerow(row)
            print(*row)


if __name__ == "__main__":
    main()
