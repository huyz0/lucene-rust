"""Linux isolated-process trials. See sparse-count.md for classpath and builds."""
import csv
import os
from pathlib import Path
import shlex
import subprocess
import tempfile


def run(mode, library, workers):
    cmd = ["java", *shlex.split(os.environ["JAVA_OPTS"]), "-Dsearch.iterations=512"]
    if library:
        cmd.append(f"-Daccelerated.library.path={Path(library).resolve()}")
    cmd.extend(["-cp", os.environ["CP"], "org.lucenerust.opensearch.SparseCountBench",
                mode, "sparse-data", str(workers)])
    with tempfile.TemporaryFile(mode="w+t") as out, subprocess.Popen(cmd, stdout=out) as proc:
        _, status, usage = os.wait4(proc.pid, 0)
        proc.returncode = os.waitstatus_to_exitcode(status)
        out.seek(0)
        rows = [row for row in csv.reader(out) if len(row) == (5 if mode == "alloc" else 4)]
        if proc.returncode or len(rows) != 6 or usage.ru_maxrss <= 0:
            raise RuntimeError((cmd, proc.returncode, rows, usage))
        return rows, usage.ru_maxrss


def main():
    engines = [("before", "opt19.so"), ("after", "opt20.so"), ("java", None)]
    with open("sparse-count.csv", "w", newline="") as times, open(
            "sparse-memory.csv", "w", newline="") as memory:
        timing = csv.writer(times, lineterminator="\n")
        alloc = csv.writer(memory, lineterminator="\n")
        timing.writerow(["round", "engine", "query", "workers", "ns_per_op",
                         "worker_jvm_bytes_per_op", "suite_peak_rss_kib"])
        alloc.writerow(["engine", "query", "workers", "native_calls_per_op",
                        "native_bytes_per_op", "max_worker_increment_bytes"])
        for workers in (1, 8, 32, 64):
            for index in range(3):
                for name, library in engines[index:] + engines[:index]:
                    rows, peak = run("native" if library else "java", library, workers)
                    for row in rows:
                        timing.writerow([index + 1, name, *row, peak])
                    times.flush()
                    print(workers, index + 1, name, peak, flush=True)
            for name, library in engines[:2]:
                rows, _ = run("alloc", library.replace("opt", "alloc"), workers)
                for row in rows:
                    alloc.writerow([name, *row])
                memory.flush()


if __name__ == "__main__":
    main()
