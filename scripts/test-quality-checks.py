#!/usr/bin/env python3
"""Regression cases for CI reporting and the compact wildcard refusal matrix."""
from pathlib import Path
import runpy
import subprocess
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
REPORT = ROOT / "scripts/report-coverage.py"
summary = runpy.run_path(str(REPORT))["summary"]
matrix = runpy.run_path(str(ROOT / "opensearch-plugin/e2e/compact_wildcard_matrix.py"))
ROW = "a.rs 20 10 50% 2 0 100% 100 5 95.00% 0 0 -\n"
TOTAL = ROW.replace("a.rs", "TOTAL")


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
        self.assertIn("1 of 1", summary(ROW + TOTAL))
        self.assertIn("94.00%  a.rs", summary(ROW.replace("95.00%", "94.00%") + TOTAL))


if __name__ == "__main__":
    unittest.main()
