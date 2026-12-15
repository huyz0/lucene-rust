"""Paired parser, framed response, loopback and allocation benchmarks."""
import argparse
from collections import defaultdict
import http.client
import json
import os
from pathlib import Path
import socket
import statistics
import struct
import subprocess
import tempfile
import time

SIZES = (10, 256, 4000)
STRINGS = {"short": "", "long": "x" * 240, "escaped": "a\\b\"\n" * 25, "unicode": "café東京" * 20}


def request(term, size):
    return json.dumps({"query": {"term": {"bucket": term}}, "size": size, "from": 0},
                      ensure_ascii=False, separators=(",", ":")).encode()


def fixtures(root):
    for kind, prefix in STRINGS.items():
        for i in range(8):
            term = prefix + str(i)
            (root / f"{kind}-{i}.json").write_bytes(request(term, 10))
            (root / f"{kind}-{i}.txt").write_bytes(term.encode())
    for k in SIZES:
        (root / f"wire-{k}.json").write_bytes(request("3", k))


def checked(body, k):
    page = json.loads(body)
    if len(page["hits"]) != k or page["total"] < k:
        raise ValueError(f"short response for {k}")
    for hit in page["hits"]:
        source = hit["_source"]
        if source["bucket"] != 3 or source["id"] != f"{hit['shard']}-{hit['doc']}":
            raise ValueError("stored field mismatch")
        hit["score"] = struct.pack(">f", hit["score"])
    return page


def peak(pid):
    if os.name == "nt":
        return int(subprocess.check_output(["powershell.exe", "-NoProfile", "-NonInteractive",
                   "-Command", f"(Get-Process -Id {pid}).PeakWorkingSet64"], text=True))
    for line in Path(f"/proc/{pid}/status").read_text().splitlines():
        if line.startswith("VmHWM:"):
            return int(line.split()[1]) * 1024
    raise RuntimeError("no working set counter")


def network(cmd, mode, reference, probe=False):
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        listener.listen(1)
        listener.settimeout(1)
        proc = subprocess.Popen([*cmd, "wire", mode, str(listener.getsockname()[1])],
                                stdout=subprocess.PIPE, text=True)
        try:
            results = []
            for k in SIZES:
                deadline = time.monotonic() + 120
                while True:
                    try:
                        conn, _ = listener.accept()
                        break
                    except TimeoutError:
                        if proc.poll() is not None or time.monotonic() > deadline:
                            raise RuntimeError(f"worker failed or timed out at {k}: {proc.returncode}")
                with conn:
                    conn.settimeout(60)
                    conn.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
                    for i in range(4 if probe else 19):
                        begin = time.perf_counter_ns()
                        conn.sendall(b"\2" if i == (3 if probe else 18) else b"\1")
                        with http.client.HTTPResponse(conn) as resp:
                            resp.begin()
                            if resp.status != 200 or resp.chunked != (mode != "buffered"):
                                raise ValueError("wrong framing")
                            lead = resp.read(1)
                            first_ns = time.perf_counter_ns() - begin
                            rest = resp.read()
                        elapsed = time.perf_counter_ns() - begin
                        body = lead + rest
                        if i == 0:
                            page = checked(body, k)
                            if reference.setdefault(k, page) != page:
                                raise ValueError(f"different response for {k} hits")
                            if not probe:
                                results.append(f"bytes {k} {len(body)}")
                            first = body
                        elif body != first:
                            raise ValueError("unstable response bytes")
                        if 3 <= i < 18 and not probe:
                            results.append(f"first {k} {first_ns}")
                            results.append(f"loop {k} {elapsed}")
                    if k == SIZES[-1] and not probe:
                        results.append(f"peak process {peak(proc.pid)}")
                    conn.sendall(b"\0")
            stdout, _ = proc.communicate(timeout=30)
            if proc.returncode:
                raise RuntimeError(stdout)
            return results + stdout.splitlines()
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()


def main():
    p = argparse.ArgumentParser()
    p.add_argument("lucene")
    p.add_argument("jackson")
    p.add_argument("--out", type=Path, required=True)
    subset = p.add_mutually_exclusive_group()
    subset.add_argument("--decode-only", action="store_true")
    subset.add_argument("--batched-only", action="store_true")
    subset.add_argument("--transport", action="store_true")
    args = p.parse_args()
    args.out.mkdir(parents=True, exist_ok=False)
    here = Path(__file__).resolve().parent
    suffix = ".exe" if os.name == "nt" else ""
    rust = Path("target/release") / ("coordinator-stream" + suffix)
    alloc = rust.with_name("coordinator-alloc" + suffix)
    jars = os.pathsep.join([args.lucene, args.jackson])
    data = defaultdict(list)
    reference = {}
    with tempfile.TemporaryDirectory(dir=args.out) as name:
        root = Path(name)
        fixtures(root)
        subprocess.run(["javac", "-encoding", "UTF-8", "-cp", jars, "-d", root,
                        *[here / f"{src}.java" for src in ("LocalSearch", "Extended", "Wire", "NetworkFrame")]], check=True)
        java = ["java", "-Xms256m", "-Xmx512m", "-XX:ActiveProcessorCount=2", "-Xbatch",
                "-XX:CompileThresholdScaling=0.25", "--add-modules", "jdk.incubator.vector",
                "-cp", str(root) + os.pathsep + jars]
        if not args.decode_only:
            subprocess.run([*java, "LocalSearch", root, "build"], check=True)
        commands = {"java": [*java, "Wire", root], "rust": [rust, root]}
        modes = ["decode"] if args.decode_only else ["decode", "buffered", "chunked", "batched"]
        if args.batched_only:
            modes = ["batched"]
        if args.transport:
            modes = ["batched", "vectored", "direct", "large", "adaptive", "adaptive32"]
        for round_id in (0, 1):
            for engine in list(commands)[::1 if not round_id else -1]:
                for mode in modes[::1 if not round_id else -1]:
                    print(round_id, engine, mode, flush=True)
                    cmd = commands[engine]
                    rows = (subprocess.check_output([*cmd, mode], text=True).splitlines()
                            if mode == "decode" else network(cmd, mode, reference))
                    if engine == "rust":
                        if mode == "decode":
                            rows += subprocess.check_output([alloc, root, "decode"], text=True).splitlines()
                        else:
                            rows += network([alloc, root], mode, reference, probe=True)
                    (args.out / f"{engine}-{mode}-{round_id}.txt").write_text("\n".join(rows) + "\n")
                    grouped = defaultdict(list)
                    for row in rows:
                        key, case, ns, *cap = row.split()
                        grouped[key, case].append(int(ns))
                        if cap:
                            grouped["capacity", case].append(int(cap[0]))
                    for (key, case), values in grouped.items():
                        expected = {"parse": 21, "loop": 15, "first": 15, "encode": 15}.get(key, 1)
                        if len(values) != expected:
                            raise ValueError((key, case, len(values)))
                        data[mode, case, engine, key].append(statistics.median(values))
    print("mode case engine parser_ns encode_us loop_us alloc_B capacity_B body_B search_B fetch_B first_body_us socket_alloc_B")
    for mode in modes:
        cases = list(STRINGS) + ["simd-" + s for s in STRINGS]
        if mode != "decode":
            for engine in commands:
                print("peak MiB", mode, engine, round(statistics.mean(data[mode, "process", engine, "peak"]) / 2**20, 2))
        for case in (cases if mode == "decode" else map(str, SIZES)):
            for engine in commands:
                if case.startswith("simd-") and engine == "java":
                    continue
                def metric(key, scale=1):
                    values = data[mode, case, engine, key]
                    if len(values) != 2:
                        raise ValueError((mode, case, engine, key))
                    return round(statistics.mean(values) / scale, 2)
                if mode == "decode":
                    print(mode, case, engine, metric("parse"), "-", "-", metric("memory"), "-", "-", "-", "-", "-", "-")
                else:
                    print(mode, case, engine, "-", metric("encode", 1000), metric("loop", 1000),
                          metric("memory"), metric("capacity"), metric("bytes"), metric("search"), metric("fetch"),
                          metric("first", 1000), metric("socket_alloc"))


if __name__ == "__main__":
    main()
