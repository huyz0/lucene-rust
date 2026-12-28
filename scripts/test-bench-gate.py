#!/usr/bin/env python3
"""Exercise the nightly join and retries without building or timing either runner."""
import contextlib
import io
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from bench_results import queries, runner_results

HERE = Path(__file__).resolve().parent
GATE = runpy.run_path(str(HERE / "bench-gate.py"))
RUNNER = "id\thits\ttopset\ttop1doc\ttop1score\tqps\tp99_us\n"
ROW = "a\t2\t3,4\t3\t1.0\t100\t20\n"
JOIN = "id\trust_qps\tjava_qps\tratio\trecall\n"
PASS = "a\t200\t100\t2\tok\n"


class GateTests(unittest.TestCase):
    def setUp(self):
        # Docker's /tmp is noexec. A skipped cargo stand-in launches a real
        # release build under the bind mount instead of the target volume.
        target = Path(os.environ.get("CARGO_TARGET_DIR", HERE.parent / "target")).resolve()
        target.mkdir(parents=True, exist_ok=True)
        work = tempfile.TemporaryDirectory(dir=target)
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.query = self.root / "queries"
        self.query.write_text("# test\na\tterm\tbody\tt0\n")
        self.path = self.root / "rows"
        self.baseline = self.root / "baseline"

    def test_manifest_and_runner_membership(self):
        for data in ("", "# empty\n", "a\tterm\na\tterm\n", "\tterm\n"):
            self.path.write_text(data)
            with self.assertRaises(ValueError):
                queries(self.path)
        for body in ("", ROW * 2, ROW.replace("a", "b"), ROW + ROW.replace("a", "b"),
                     ROW.replace("3,4", "3,3"), ROW.replace("3,4", "4,5"),
                     ROW.replace("3,4", "3"), ROW.replace("1.0", "NaN"),
                     ROW.replace("100", "nan"), ROW.replace("100", "0"),
                     ROW.replace("100", "inf"), ROW.replace("20", "-1")):
            with self.subTest(body=body), self.assertRaises(ValueError):
                self.path.write_text(RUNNER + body)
                runner_results(self.path, queries(self.query))

    def test_real_join(self):
        rust, java = self.root / "rust", self.root / "java"
        for r, j, verdict in [
            (ROW, ROW, "ok"), (ROW, ROW.replace("\t3\t", "\t4\t"), "tie"),
            (ROW, ROW.replace("3,4", "3,5"), "mismatch"),
            (ROW, ROW.replace("1.0", "1.1"), "mismatch"),
            ("", "", None), (ROW, ROW * 2, None), (ROW, ROW.replace("a", "b"), None),
            ("a\t0\t\t-1\t0\t2\t0\n", "a\t0\t\t-1\t0\t3\t0\n", "ok"),
        ]:
            with self.subTest(r=r, j=j):
                rust.write_text(RUNNER + r)
                java.write_text(RUNNER + j)
                proc = subprocess.run([sys.executable, "-B", HERE / "bench-join.py",
                                       rust, java, self.path, self.query],
                                      text=True, capture_output=True)
                if verdict is None:
                    self.assertNotEqual(proc.returncode, 0)
                else:
                    self.assertEqual(proc.returncode, 0, proc.stderr)
                    self.assertEqual(GATE["read_pass"](self.path, self.query)["a"]["recall"], verdict)

    def test_sorted_first_document_is_not_a_score_tie(self):
        rust, java = self.root / "rust", self.root / "java"
        rust.write_text(RUNNER + ROW)
        for kind in ("sorted", "dv_sort"):
            self.query.write_text(f"a\t{kind}\tbody\t(all)\tdoc\n")
            for score in ("NaN", "1.0"):
                with self.subTest(kind=kind, score=score):
                    java.write_text(RUNNER + ROW.replace("\t3\t", "\t4\t").replace("1.0", score))
                    subprocess.run([sys.executable, "-B", HERE / "bench-join.py",
                                    rust, java, self.path, self.query],
                                   check=True, capture_output=True)
                    result = GATE["read_pass"](self.path, self.query)
                    self.assertEqual(result["a"]["recall"], "mismatch")

    def test_sorted_unscored_placeholder(self):
        self.query.write_text("a\tsorted\tbody\t(all)\tdoc\n")
        self.path.write_text(RUNNER + ROW.replace("1.0", "NaN"))
        runner_results(self.path, queries(self.query), java=True)
        with self.assertRaises(ValueError):
            runner_results(self.path, queries(self.query))

    def test_compare_dispatch_and_missing_counters(self):
        # Run the real shell and join against tiny stand-ins. No build, corpus,
        # system perf permission or stable host load required.
        def tool(name, body):
            path = self.root / name
            path.write_text("#!/bin/bash\nset -eu\n" + body + "\n")
            path.chmod(0o755)
            return path

        (self.root / "lucene-core-10.6.1.jar").touch()
        (self.root / "lucene-analysis-common-10.6.1.jar").touch()
        tool("javac", "exit 0")
        tool("taskset", 'shift 2; exec "$@"')
        rows = "cat <<'ROWS'\n" + RUNNER + ROW + "ROWS"
        runner = tool("fresh-runner", rows)
        tool("java", rows)
        artifact = dict(reason="compiler-artifact", target={"name": "bench-runner"},
                        executable=str(runner))
        tool("cargo", "cat <<'DATA'\n" + json.dumps(artifact) + "\nDATA")
        env = dict(os.environ, PATH=f"{self.root}:{os.environ['PATH']}",
                   LUCENE_VERSION="10.6.1", BENCH_MAX_LOAD="100000", CARGO_TARGET_DIR="relative",
                   BENCH_RUNNER="", SMART_GATE_COUNTERS="")
        cmd = ["bash", "scripts/bench-compare.sh", "--queries", self.query,
               "--tsv", self.path, "--jars", self.root]

        def compare():
            return subprocess.run(cmd, cwd=HERE.parent, env=env, text=True, capture_output=True)

        result = compare()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(GATE["read_pass"](self.path, self.query)["a"]["recall"], "ok")
        tool("perf", "exit 0")
        env["SMART_GATE_COUNTERS"] = str(self.root)
        self.assertIn("missing hardware counters", compare().stderr)
        tool("perf", """test "$1" = stat
while [[ $1 != -o ]]; do shift; done
for event in cycles instructions branches branch-misses cache-misses; do
  echo "123;;$event"
done > "$2"
while [[ $1 != -- ]]; do shift; done
shift
exec "$@"
""")
        result = compare()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        for side in ("rust", "java"):
            self.assertTrue(any(p.stat().st_size for p in self.root.glob(side + ".*")))
        env["SMART_GATE_COUNTERS"] = ""
        tool("fresh-runner", "exit 17")
        self.assertEqual(compare().returncode, 17)

    def test_required_baseline(self):
        with self.assertRaises(FileNotFoundError):
            self.run_gate([], "--require-baseline")
        self.baseline.write_text("id\tratio\na\t3.0\n")
        self.assertEqual(self.run_gate([PASS], "--require-baseline", "--retries", "0"), 1)

    def test_invalid_join_and_baseline(self):
        for body in ("", PASS * 2, PASS.replace("a", "b"), PASS.replace("ok", "unknown"),
                     PASS.replace("200", "inf"), PASS.replace("\t2\t", "\t3\t"),
                     PASS.replace("\t2\t", "\tNaN\t")):
            with self.subTest(body=body), self.assertRaises(ValueError):
                self.path.write_text(JOIN + body)
                GATE["read_pass"](self.path, self.query)
        for data in ("b\t1\n", "a\t1\na\t1\n", "a\tNaN\n"):
            self.baseline.write_text("id\tratio\n" + data)
            with self.assertRaises(ValueError):
                self.run_gate([])

    def run_gate(self, passes, *args):
        def compare(cmd, **kwargs):
            path = Path(cmd[cmd.index("--tsv") + 1])
            path.write_text(JOIN + passes.pop(0))
            return subprocess.CompletedProcess(cmd, 0, stdout="")
        argv = ["gate", "--index", "merged", "--queries", str(self.query),
                "--baseline", str(self.baseline), *args]
        with patch.object(sys, "argv", argv), patch.object(subprocess, "run", compare), \
             patch.dict(os.environ, GITHUB_STEP_SUMMARY=""), contextlib.redirect_stdout(io.StringIO()):
            return GATE["main"]()

    def test_retries_require_exact_subset_and_keep_recall_failures(self):
        self.query.write_text("a\tterm\tbody\tt0\nb\tterm\tbody\tt1")
        first = PASS + "b\t50\t100\t0.5\tok\n"
        retry = PASS.replace("a", "b")
        self.assertEqual(self.run_gate([first, retry]), 0)
        self.assertEqual(self.run_gate([first, retry.replace("ok", "mismatch")]), 1)
        for bad in ("", PASS, retry + PASS):
            with self.assertRaises(ValueError):
                self.run_gate([first, bad])

    def test_parts_require_every_expected_query_and_keep_retries(self):
        self.query.write_text("a\tterm\tbody\tt0\nb\tterm\tbody\tt1\nc\tterm\tbody\tt2")
        args = ("--parts", "2")
        combine = (*args, "--combine", str(self.root))
        with contextlib.chdir(self.root):
            slow = "a\t50\t100\t0.5\tok\n"
            first = slow + PASS.replace("a", "c")
            self.assertEqual(self.run_gate([first, PASS], *args, "--part", "0"), 0)
            with self.assertRaises(FileNotFoundError):
                self.run_gate([], *combine)
            self.assertEqual(self.run_gate([PASS.replace("a", "b")], *args, "--part", "1"), 0)
            self.assertEqual(self.run_gate([], *combine, "--update-baseline"), 0)
            self.assertEqual(self.baseline.read_text().splitlines(),
                             ["id\tratio", "a\t2.0000", "b\t2.0000", "c\t2.0000"])
            self.assertEqual(self.run_gate([first, slow.replace("ok", "mismatch")],
                                           *args, "--part", "0"), 0)
            self.assertEqual(self.run_gate([], *combine), 1)
            self.assertEqual(self.run_gate([], *combine, "--negative-control", "3"), 1)
            Path("part-1.tsv").write_text(JOIN + PASS)
            with self.assertRaises(ValueError):
                self.run_gate([], *combine)

    def test_partition_bounds(self):
        for part, count in [(-1, 1), (1, 1), (0, 0), (0, 2)]:
            with self.assertRaises(ValueError):
                GATE["partition"]({"a": "line"}, part, count)

    def test_negative_control_requires_timing_failure(self):
        args = ("--negative-control", "5", "--retries", "0")
        self.assertEqual(self.run_gate([PASS.replace("ok", "mismatch")], *args), 1)
        self.assertEqual(self.run_gate(["a\t50\t100\t0.5\tok\n"], *args), 0)


if __name__ == "__main__":
    unittest.main()
