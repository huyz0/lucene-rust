#!/usr/bin/env python3
"""Exercise the report's rejection paths using complete paired output files."""
import pathlib
import re
import runpy
import subprocess
import sys
import tempfile
import unittest


REPORT = pathlib.Path(__file__).with_name("bench-micro-report.py")
VALID = "case\tns\tops\nprobe\t12.5\t100\n#check\tprobe\tabcd\t100\n"


class ReportTests(unittest.TestCase):
    def run_report(self, replacements=None, required=True, bench=None, units_in_check=False):
        with tempfile.TemporaryDirectory() as work:
            root = pathlib.Path(work)
            for engine in ("rust", "java"):
                for rep in (1, 2):
                    name = f"{engine}.{rep}.tsv"
                    (root / name).write_text((replacements or {}).get(name, VALID))
            args = [sys.executable, str(REPORT), str(root), "2"]
            if units_in_check:
                args.append("--units-in-check")
            if bench:
                args += ["--bench", bench]
            if required:
                args += ["--require-check", "probe"]
            return subprocess.run(args, capture_output=True, text=True, check=False)

    def test_valid_pair(self):
        result = self.run_report()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("1 cases", result.stdout)

    def test_legacy_unchecked_pair(self):
        unchecked = "probe\t12.5\t100\n"
        replacements = {f"{engine}.{rep}.tsv": unchecked
                        for engine in ("rust", "java") for rep in (1, 2)}
        self.assertEqual(self.run_report(replacements, required=False).returncode, 0)
        result = self.run_report(replacements)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("missing result checks", result.stderr)

    def test_bad_repetitions_are_rejected(self):
        for label, value, message in [
            ("duplicate timing", VALID + "probe\t15\t100\n", "duplicate case"),
            ("duplicate check", VALID + "#check\tprobe\tabcd\t100\n", "duplicate result check"),
            ("missing check", "probe\t12.5\t100\n", "missing result checks"),
            ("changed digest", VALID.replace("abcd", "ffff"), "RESULT MISMATCH"),
            ("changed units", VALID.replace("abcd\t100", "abcd\t99"), "RESULT MISMATCH"),
            ("malformed check", VALID.replace("#check\tprobe", "#check probe"), "malformed result check"),
            ("empty check", VALID.replace("abcd", ""), "empty result check"),
            ("missing timing", "#check\tprobe\tabcd\t100\n", "timing cases differ"),
            ("extra timing", VALID + "other\t1\t100\n", "timing cases differ"),
            ("nonnumeric", VALID.replace("12.5", "bad"), "invalid numeric value"),
            ("no units", VALID.replace("12.5\t100", "12.5"), "positive operations"),
            ("zero units", VALID.replace("12.5\t100", "12.5\t0"), "positive operations"),
            ("fractional units", VALID.replace("12.5\t100", "12.5\t1.5"), "positive operations"),
            ("zero", VALID.replace("12.5", "0"), "finite positive value"),
            ("negative", VALID.replace("12.5", "-1"), "finite positive value"),
            ("nan", VALID.replace("12.5", "NaN"), "finite positive value"),
            ("infinite", VALID.replace("12.5", "inf"), "finite positive value"),
        ]:
            with self.subTest(label=label):
                result = self.run_report({"java.2.tsv": value})
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(message, result.stderr)

    def test_checks_observed_once_are_required_everywhere(self):
        result = self.run_report({"rust.2.tsv": "probe\t12.5\t100\n"}, required=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("missing result checks", result.stderr)

    def test_bulk_scorer_counts_work_in_check(self):
        for units in ("100", "0", "bad"):
            body = f"probe\t12.5\n#check\tprobe\tabcd\t{units}\n"
            rows = {f"{engine}.{rep}.tsv": body
                    for engine in ("rust", "java") for rep in (1, 2)}
            result = self.run_report(rows, units_in_check=True)
            self.assertEqual(result.returncode == 0, units == "100", result.stderr)

    def test_manifest_covers_shell_selectors(self):
        script = REPORT.with_name("bench-micro.sh").read_text()
        selectors = re.findall(r"^  ([a-z0-9_|]+)\)$", script, re.MULTILINE)
        manifest = runpy.run_path(str(REPORT))["manifest"]()
        self.assertEqual(set(manifest), {key for group in selectors for key in group.split("|")})

    def test_declared_cases_cannot_disappear_from_both_runners(self):
        for body, message in [
            ("cx_st_si_read\t3\t10\n", "missing ['cx_st_si_write']"),
            ("cx_st_si_read\t3\t10\ncx_st_si_write\t4\t2\n", "missing result checks"),
        ]:
            replacements = {f"{engine}.{rep}.tsv": body
                            for engine in ("rust", "java") for rep in (1, 2)}
            result = self.run_report(replacements, required=False, bench="stsi")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(message, result.stderr)

    def test_check_must_be_stable_across_pairs(self):
        changed = {f"{engine}.2.tsv": VALID.replace("abcd", "1234")
                   for engine in ("rust", "java")}
        result = self.run_report(changed)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("changed across repetitions", result.stderr)

    def test_case_specific_noise(self):
        replacements = {}
        for engine, times in (("rust", [1, 19]), ("java", [12, 12])):
            for rep, time in enumerate(times, 1):
                replacements[f"{engine}.{rep}.tsv"] = (
                    VALID + f"steady\t1\t10\nhot\t{time}\t100\nrun_bytes\t1\t5\n")
        result = self.run_report(replacements)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertRegex(result.stdout, r"hot +10.000 +12.000 +1.20~")
        self.assertIn("4 cases", result.stdout)

    def test_zero_memory_is_valid(self):
        rows = VALID + "retained_bytes\t0\t1\n"
        replacements = {f"{engine}.{rep}.tsv": rows
                        for engine in ("rust", "java") for rep in (1, 2)}
        result = self.run_report(replacements)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("retained_bytes", result.stdout)
        self.assertIn("1 cases   median 1.00x   mean 1.00x", result.stdout)
        self.assertIn("noise floor 1.00x", result.stdout)
        self.assertNotIn("inf", result.stdout)

    def test_memory_only_report(self):
        replacements = {f"{engine}.{rep}.tsv": "retained_bytes\t0\t1\n"
                        for engine in ("rust", "java") for rep in (1, 2)}
        result = self.run_report(replacements, required=False)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("0 timing cases", result.stdout)
        self.assertNotIn("noise floor", result.stdout)


if __name__ == "__main__":
    unittest.main()
