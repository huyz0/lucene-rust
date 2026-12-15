#!/usr/bin/env python3
"""Measure authorized ADBC queries against a disposable Security-enabled node."""
import argparse
import concurrent.futures
import json
import math
import os
from pathlib import Path
import platform
import statistics
import subprocess
import sys
import threading
import time

import adbc_driver_flightsql
from adbc_driver_flightsql import dbapi
import pyarrow as pa

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "opensearch-plugin/e2e"))
from verify_arrow_flight import ROTATION, TABLES, cluster  # noqa: E402


def populate(call, table, rows):
    for start in range(0, rows, 1000):
        lines = []
        for n in range(start, min(start + 1000, rows)):
            lines.append(json.dumps({"index": {"_id": str(n)}}))
            lines.append(json.dumps({"team": "blue" if n % 2 == 0 else "red", "price": n,
                                     "label": f"label-{n % 128}", "private_value": str(n)}))
        result = call("POST", f"{table}/_bulk", ("\n".join(lines) + "\n").encode())
        if result["errors"]:
            raise RuntimeError(f"bulk load failed for {table}")
    call("POST", f"{table}/_refresh")
    call("POST", f"{table}/_flush")
    count = call("GET", f"{table}/_count", user="flight_reader")["count"]
    if count != (rows + 1) // 2:
        raise AssertionError((table, count, rows))


def workloads(table, rows):
    visible = range(0, rows, 2)
    # Cold admission, planning and prepare are part of the observed latency.
    yield "projection", f"SELECT price FROM {table} ORDER BY price", visible
    lower = 2 * (rows * 99 // 200)
    yield "selective", f"SELECT price FROM {table} WHERE price >= {lower} ORDER BY price", range(lower, rows, 2)
    yield "limit", f"SELECT price FROM {table} ORDER BY price LIMIT 100", visible[:100]
    yield "count", f"SELECT COUNT(*) AS n FROM {table}", [len(visible)]


def once(connection, sql, expected):
    with connection.cursor() as cursor:
        start = time.perf_counter_ns()
        cursor.execute(sql)
        first = None
        received = []
        with cursor.fetch_record_batch() as reader:
            for batch in reader:
                if first is None:
                    first = time.perf_counter_ns()
                received.append(batch)
        end = time.perf_counter_ns()
    if first is None:
        raise AssertionError("missing batch")
    result = pa.Table.from_batches(received)
    if result.num_columns != 1 or not result.column(0).combine_chunks().equals(expected):
        raise AssertionError(f"wrong schema or ordered values for {sql}")
    return {"first_ms": (first - start) / 1e6, "last_ms": (end - start) / 1e6,
            "rows": result.num_rows, "arrow_bytes": result.nbytes, "batches": len(received)}


def run_case(uri, options, sql, values, clients, reps, warmups):
    expected = pa.array(values, type=pa.int64())
    ready = threading.Barrier(clients, timeout=90)

    def worker():
        try:
            with dbapi.connect(uri, db_kwargs=options, autocommit=True) as connection:
                for _ in range(warmups):
                    once(connection, sql, expected)
                ready.wait()
                start = time.perf_counter_ns()
                samples = [once(connection, sql, expected) for _ in range(reps)]
                return start, time.perf_counter_ns(), samples
        except BaseException:
            ready.abort()
            raise

    with concurrent.futures.ThreadPoolExecutor(max_workers=clients) as pool:
        runs = list(pool.map(lambda _: worker(), range(clients)))
    elapsed = (max(run[1] for run in runs) - min(run[0] for run in runs)) / 1e9
    samples = [sample for _, _, group in runs for sample in group]
    times = sorted(s["last_ms"] for s in samples)
    return {"clients": clients, "first_ms_median": statistics.median(s["first_ms"] for s in samples),
            "last_ms_median": statistics.median(times), "last_ms_p95": times[math.ceil(len(times) * .95) - 1],
            "last_ms_p99": times[math.ceil(len(times) * .99) - 1],
            "rows_per_second": sum(s["rows"] for s in samples) / elapsed,
            "logical_MB_per_second": sum(s["arrow_bytes"] for s in samples) / elapsed / 1e6,
            "seconds_including_validation": elapsed, "samples": samples}


def indexing_impact(call, uri, options, table, rows, reps):
    """Compare identical red-team upserts with and without concurrent blue-team scans."""
    sql = f"SELECT price FROM {table} ORDER BY price"
    expected = pa.array(range(0, rows, 2), type=pa.int64())
    payload = []
    for n in range(1, min(rows, 1000), 2):
        payload.append(json.dumps({"index": {"_id": str(n)}}))
        payload.append(json.dumps({"team": "red", "price": n, "label": f"label-{n % 128}",
                                   "private_value": str(n)}))
    body = ("\n".join(payload) + "\n").encode()

    def write():
        start = time.perf_counter_ns()
        result = call("POST", f"{table}/_bulk?refresh=true", body)
        elapsed = time.perf_counter_ns() - start
        if result["errors"] or len(result["items"]) != len(payload) // 2:
            raise AssertionError("failed indexing batch")
        return elapsed / 1e6

    write()
    baseline, loaded, scans = [], [], []
    with dbapi.connect(uri, db_kwargs=options, autocommit=True) as connection:
        once(connection, sql, expected)
        with concurrent.futures.ThreadPoolExecutor(max_workers=1) as pool:
            for i in range(reps):
                if i % 2 == 0:
                    baseline.append(write())
                barrier = threading.Barrier(2, timeout=30)

                def scan():
                    barrier.wait()
                    return once(connection, sql, expected)

                future = pool.submit(scan)
                barrier.wait()
                loaded.append(write())
                scans.append(future.result())
                if i % 2:
                    baseline.append(write())
        once(connection, sql, expected)
    return {"table": table, "docs_per_bulk": len(payload) // 2, "idle_ms": baseline,
            "paired_ms": loaded, "scans": scans,
            "median_ratio": statistics.median(loaded) / statistics.median(baseline)}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--rows", type=int, default=100000)
    parser.add_argument("--clients", nargs="+", type=int, default=[1, 4])
    parser.add_argument("--reps", type=int, default=5)
    parser.add_argument("--warmups", type=int, default=2)
    parser.add_argument("--output", type=Path, default=ROOT / "target/flight-results.json")
    args = parser.parse_args()
    if not 200 <= args.rows <= 10000000 or min(args.clients) < 1 or args.reps < 1 or args.warmups < 0:
        parser.error("rows must be 200..10000000, clients and reps positive, warmups nonnegative")
    report = {"platform": platform.platform(), "cpus": os.cpu_count(), "python": platform.python_version(),
              "pyarrow": pa.__version__, "adbc": adbc_driver_flightsql.__version__,
              "commit": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
              "dirty": bool(subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT)),
              "rows": args.rows, "warmups": args.warmups, "repetitions": args.reps,
              "transport": "ADBC mTLS to OpenSearch secure-transport-grpc", "cases": [], "indexing": []}
    report["key_provider"] = "rotation_first uses a local CryptoKeyProviderPlugin with both TTLs zero"
    with cluster(benchmark_provider=True) as (call, uri, options):
        for table in (*TABLES, ROTATION[0]):
            populate(call, table, args.rows)
            for name, sql, values in workloads(table, args.rows):
                for clients in args.clients:
                    metrics = run_case(uri, options, sql, values, clients, args.reps, args.warmups)
                    report["cases"].append({"table": table, "workload": name, "sql": sql, **metrics})
                    print(f"{table:15} {name:12} {clients} clients {metrics['last_ms_median']:.2f} ms median", flush=True)
            impact = indexing_impact(call, uri, options, table, args.rows, args.reps)
            report["indexing"].append(impact)
            print(f"{table:15} bulk + refresh paired/idle median {impact['median_ratio']:.2f}x", flush=True)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
