#!/usr/bin/env python3
"""Regression cases for CI reporting and the compact wildcard refusal matrix."""
from collections import defaultdict
from contextlib import redirect_stdout
import csv
import json
from tempfile import TemporaryDirectory
from io import StringIO
from pathlib import Path
import runpy
import subprocess
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "opensearch-plugin/e2e"))
REPORT = ROOT / "scripts/report-coverage.py"
summary = runpy.run_path(str(REPORT))["summary"]
matrix = runpy.run_path(str(ROOT / "opensearch-plugin/e2e/compact_wildcard_matrix.py"))
coverage = runpy.run_path(str(ROOT / "scripts/check-rust-coverage.py"))
ROW = "a.rs 20 10 50% 2 0 100% 100 5 95.00% 0 0 -\n"
TOTAL = ROW.replace("a.rs", "TOTAL")


class DirectChecks(unittest.TestCase):
    def test_zero_total_is_numeric(self):
        from direct_contract import valid_total
        for value in (0, 1):
            self.assertTrue(valid_total({"total": {"value": value, "relation": "gte"}}))
            self.assertFalse(valid_total({"total": {"value": bool(value), "relation": "gte"}}))
            self.assertFalse(valid_total({"total": bool(value)}))

    def test_pair_requires_both_routes(self):
        pair = runpy.run_path(str(ROOT / "opensearch-plugin/e2e/direct_contract.py"))["run_pair"]
        paths = []
        def request(method, path, body):
            paths.append(path)
        path = "/i/_search?preference=abc&request_cache=false"
        pair(request, iter([3, 4, 4]).__next__, path, {}, True)
        self.assertEqual(paths, [path, "/i/_search?request_cache=false&preference=_only_local"])
        for counts in ([3, 3, 3], [3, 4, 5], [3, 5, 5]):
            with self.subTest(counts=counts), self.assertRaises(AssertionError):
                pair(request, iter(counts).__next__, path, {}, True)

    def test_shard_dump_requires_complete_inventory_routes_and_results(self):
        tool = runpy.run_path(str(ROOT / "benchmarks/native-node/direct_shards_check.py"))
        ref = {"reader|" + name: {"hits": {}, "shards": {}, "direct": False}
               for name, _ in tool["shapes"]()}
        cand = {key: dict(value, direct=True) for key, value in ref.items()}
        first = next(iter(ref))
        with TemporaryDirectory() as tmp, redirect_stdout(StringIO()):
            a, b = Path(tmp) / "a", Path(tmp) / "b"
            def compare(left, right, users=()):
                a.write_text(json.dumps(left))
                b.write_text(json.dumps(right))
                return tool["compare"](a, b, users)
            self.assertEqual(compare(ref, cand), 0)
            self.assertEqual(compare(ref, ref, ["reader"]), 0)
            self.assertEqual(compare(ref, ref), 1)
            self.assertEqual(compare(cand, cand), 1)
            self.assertEqual(compare(ref, dict(cand, extra={})), 1)
            for field in ("shards", "hits"):
                self.assertEqual(compare(ref, {**cand, first: {**cand[first], field: {"changed": 1}}}), 1)
            with self.assertRaises(ValueError):
                compare(ref, cand, ["unknown"])
            with self.assertRaises(ValueError):
                compare({}, {})
            a.write_text('{"x":1,"x":2}')
            with self.assertRaises(ValueError):
                tool["load"](a)
            del cand[first]
            self.assertEqual(compare(ref, cand), 1)
            del ref[first]
            self.assertEqual(compare(ref, cand), 1)


class CrateLayers(unittest.TestCase):
    def test_production_edges_are_directional_including_renames_and_builds(self):
        from crate_layers import violations
        def check(source, dest, kind=None):
            edge = {"name": "lucene-" + dest, "rename": "alias", "kind": kind, "optional": True}
            return list(violations([{"name": "lucene-" + source, "dependencies": [edge]},
                                    {"name": "lucene-" + dest, "dependencies": []}]))
        self.assertFalse(check("engine", "search"))
        self.assertFalse(check("sql", "aggs"))
        self.assertTrue(check("aggs", "sql"))
        self.assertTrue(check("aggs", "facet"))
        self.assertTrue(check("search", "engine", "build"))
        self.assertTrue(check("ffi", "test-framework"))
        self.assertFalse(check("util", "test-framework", "dev"))
        self.assertTrue(check("new", "util"))


class QualityChecks(unittest.TestCase):
    def test_refusals_require_the_right_cause_and_status(self):
        for body, reason in matrix["REFUSALS"]:
            with self.subTest(body=body):
                matches = matrix["expected_refusal"]
                prefix = f"POST /{matrix['INDEX']}/_search: "
                self.assertTrue(matches(prefix + "400 " + reason, reason))
                self.assertFalse(matches(prefix + "503 " + reason, reason))
                self.assertFalse(matches(prefix + "400 unrelated failure", reason))

    def test_explicit_java_source_must_exist_and_match_the_pin(self):
        checker = ROOT / "scripts/check-java-refs.py"
        for path in (REPORT / "absent", ROOT / "scripts"):
            result = subprocess.run([sys.executable, checker, "--java", path], capture_output=True, text=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertNotIn("skipping", result.stdout)

    def test_missing_report(self):
        result = subprocess.run([sys.executable, REPORT, REPORT / "absent"], capture_output=True, text=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("unavailable", result.stdout)

    def test_partial_and_malformed_reports(self):
        for report in ("", TOTAL, ROW, ROW + "b.rs broken\n" + TOTAL, ROW.replace("95.00%", "?") + TOTAL):
            with self.subTest(report=report), self.assertRaises(ValueError):
                summary(report)

    def test_line_threshold(self):
        self.assertIn("95.00%  a.rs", summary(ROW + TOTAL))
        above = ROW.replace("100 5 95.00%", "20000 999 95.00%")
        self.assertIn("1 of 1", summary(above + TOTAL))
        below = ROW.replace("100 5 95.00%", "100 6 94.00%")
        self.assertIn("94.00%  a.rs", summary(below + TOTAL))


class PerFileCoverage(unittest.TestCase):
    def test_exact_cutoff_and_missing_files(self):
        tracked = {"a.rs", "b.rs", "c.rs"}
        counts = defaultdict(dict)
        # Just above 95% also rounds to 95.00% in the text report.
        counts["a.rs"] = {n: n <= 19001 for n in range(1, 20001)}
        counts["b.rs"] = {n: n <= 19 for n in range(1, 21)}
        self.assertEqual(coverage["evaluate"](tracked, counts),
                         (1, [(1, "b.rs", 19, 20)], ["c.rs"]))

    def test_csv_keeps_passed_and_unmeasured_files_distinct(self):
        stream = StringIO()
        coverage["write_csv"](stream, {"b.rs", "a.rs", "c.rs"},
                              {"a.rs": {1: True}, "b.rs": {5: False, 2: False, 4: True}})
        rows = list(csv.DictReader(stream.getvalue().splitlines()))
        self.assertEqual([r["status"] for r in rows], ["pass", "at_or_below", "unmeasured"])
        self.assertEqual(rows[1]["missed_lines"], "2 5")
        self.assertEqual(rows[1]["additional_hits_needed"], "2")
        self.assertEqual(rows[2]["coverage"], "")

    def test_llvm_summary_stays_separate_from_line_union(self):
        counts = defaultdict(dict)
        totals = {}
        trace = ["SF:a.rs", "DA:1,3", "LF:2", "LH:1", "end_of_record"]
        coverage["read_trace"](trace, ROOT, {"a.rs"}, counts, totals)
        stream = StringIO()
        coverage["write_csv"](stream, {"a.rs"}, counts, totals)
        row = next(csv.DictReader(stream.getvalue().splitlines()))
        self.assertEqual(row["coverage"], "100.0000%")
        self.assertEqual(row["first_trace_coverage"], "50.0000%")
        coverage["read_trace"](trace, ROOT, {"a.rs"}, counts, totals)
        self.assertIsNone(totals["a.rs"])

    def test_joined_traces_cannot_credit_the_previous_file(self):
        counts = defaultdict(dict)
        trace = ["SF:a.rs", "DA:1,0", "end_of_recordSF:b.rs", "DA:1,1", "end_of_record"]
        for totals in (None, {}):
            with self.assertRaisesRegex(ValueError, "invalid record terminator at line 3"):
                coverage["read_trace"](trace, ROOT, {"a.rs", "b.rs"}, counts, totals)
            self.assertEqual(counts, {"a.rs": {1: False}})

    def test_invalid_llvm_totals(self):
        for summary in [["LF:1"], ["LH:2", "LF:1"], ["LF:1", "LF:1"], ["LH:x"]]:
            with self.subTest(summary=summary), self.assertRaises(ValueError):
                coverage["read_trace"](["SF:a.rs", *summary, "end_of_record"],
                                       ROOT, {"a.rs"}, defaultdict(dict), {})

    def test_union_uses_source_lines_once(self):
        counts = defaultdict(dict)
        tracked = {"a.rs"}
        for path, hits in [("a.rs", (1, 0)), (ROOT / "a.rs", (0, 1))]:
            coverage["read_trace"]([f"SF:{path}", f"DA:1,{hits[0]}", f"DA:2,{hits[1]}", "end_of_record"],
                                   ROOT, tracked, counts)
        self.assertEqual(counts["a.rs"], {1: True, 2: True})
        self.assertEqual(coverage["evaluate"](tracked, counts), (1, [], []))

    def test_dependencies_and_empty_sources_cannot_supply_coverage(self):
        counts = defaultdict(dict)
        coverage["read_trace"](["SF:../a.rs", "DA:1,3", "end_of_record", "SF:a.rs", "end_of_record"],
                               ROOT, {"a.rs"}, counts)
        self.assertEqual(coverage["evaluate"]({"a.rs"}, counts), (0, [], ["a.rs"]))

    def test_invalid_and_truncated_records(self):
        for lines in [["DA:1,1"], ["SF:a.rs", "DA:1,1"], ["SF:a.rs", "SF:b.rs"],
                      ["SF:a.rs", "DA:0,1", "end_of_record"], ["SF:a.rs", "DA:2,-1", "end_of_record"]]:
            with self.subTest(lines=lines), self.assertRaises(ValueError):
                coverage["read_trace"](lines, ROOT, {"a.rs"}, defaultdict(dict))


if __name__ == "__main__":
    unittest.main()
