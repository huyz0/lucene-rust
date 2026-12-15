"""Linux isolated-process trials. See secure-count.md for classpath and builds."""
import csv
import os
from pathlib import Path
import shlex
import subprocess
import tempfile


def run(mode, library, workers, percent):
    cmd = ["java", *shlex.split(os.environ["JAVA_OPTS"]), "-Dsearch.iterations=512"]
    if library:
        cmd.append(f"-Daccelerated.library.path={Path(library).resolve()}")
    cmd.extend(["-cp", os.environ["CP"], "org.lucenerust.opensearch.SecureCountBench",
                mode, "secure-data", str(workers), str(percent), "plugins/opensearch-security"])
    with tempfile.TemporaryFile(mode="w+t") as out, subprocess.Popen(cmd, stdout=out) as proc:
        _, status, usage = os.wait4(proc.pid, 0)
        proc.returncode = os.waitstatus_to_exitcode(status)
        out.seek(0)
        data = list(csv.reader(out))
        routes = {r[1]: r[2] for r in data if len(r) == 3 and r[0] == "route"}
        rows = [row for row in data if len(row) == (5 if mode == "alloc" else 4)]
        if proc.returncode or len(rows) != 6 or usage.ru_maxrss <= 0:
            raise RuntimeError((cmd, proc.returncode, rows, usage))
        return rows, usage.ru_maxrss, routes


def main():
    engines = [("before", "opt20.so"), ("after", "opt21.so"), ("java", None)]
    with open("secure-count.csv", "w", newline="") as times, open(
            "secure-memory.csv", "w", newline="") as memory:
        timing = csv.writer(times, lineterminator="\n")
        alloc = csv.writer(memory, lineterminator="\n")
        timing.writerow(["percent", "round", "engine", "query", "workers", "ns_per_op",
                         "worker_jvm_bytes_per_op", "suite_peak_rss_kib", "route", "measured_calls", "java_fallbacks"])
        alloc.writerow(["percent", "engine", "query", "workers", "native_calls_per_op",
                        "native_bytes_per_op", "max_worker_increment_bytes"])
        for percent, workers in [(10, 1), (1, 1), (50, 1), (90, 1), (10, 8), (10, 32), (10, 64)]:
            for index in range(3):
                for name, library in engines[index:] + engines[:index]:
                    rows, peak, routes = run("native" if library else "java", library, workers, percent)
                    for row in rows:
                        route = routes[row[0]]
                        calls = 7 * 512
                        timing.writerow([percent, index + 1, name, *row, peak, route, calls,
                                         calls if library and route == "java" else 0])
                    times.flush()
                    print(percent, workers, index + 1, name, peak, flush=True)
            for name, library in engines[:2]:
                rows, _, _ = run("alloc", library.replace("opt", "alloc"), workers, percent)
                for row in rows:
                    alloc.writerow([percent, name, *row])
                memory.flush()


if __name__ == "__main__":
    main()
