"""Offline checks for the optional harness. Run directly with Python 3.11+."""
import csv
import json
from pathlib import Path
import subprocess as sp
import tempfile
import unittest

from build import apply_patch, exact_threshold
from contextlib import ExitStack
from unittest.mock import patch

from instructions import attach, per_search
from report import compare_work, report
from validate import cases, verify


class ValidationTests(unittest.TestCase):
    def test_pinned_download_is_checked(self):
        import io
        import corpus
        with tempfile.TemporaryDirectory() as tmp, patch.dict(corpus.PINNED, {"wikipedia": "0" * 64}), \
                patch.object(corpus.urllib.request, "urlopen", return_value=io.BytesIO(b"not the file")):
            with self.assertRaises(ValueError):
                corpus.fetch_pinned(Path(tmp), "wikipedia")
            self.assertEqual(list(Path(tmp).iterdir()), [])

    def test_unsorted_count_path(self):
        prefix = "pub fn search_sorted() {i64::MAX => u64::MAX}\npub fn search("
        self.assertEqual(exact_threshold(prefix + "let threshold = hits_threshold(count_limit);"), 2**64 - 1)
        old = "let threshold = u64::try_from(count_limit).unwrap_or(0);"
        self.assertEqual(exact_threshold(prefix + old), 2**63 - 1)
        with self.assertRaises(ValueError):
            exact_threshold(prefix + "other")

    def test_cache_in_checkout_cannot_silently_skip_patches(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            sp.run(["git", "init", "-q", root], check=True)
            src = root / "cache" / "archive"
            src.mkdir(parents=True)
            (root / "item").write_text("unchanged\n")
            (src / "item").write_text("old\n")
            patch = b"--- a/item\n+++ b/item\n@@ -1 +1 @@\n-old\n+new\n"
            apply_patch(src, patch, ["item"])
            self.assertEqual((src / "item").read_text(), "new\n")
            self.assertEqual((root / "item").read_text(), "unchanged\n")
            (src / "item").write_text("old\n")
            with self.assertRaisesRegex(ValueError, "missing"):
                apply_patch(src, patch, ["item", "missing"])
            with self.assertRaisesRegex(ValueError, "Empty"):
                apply_patch(src, b"", [])

    def test_shapes(self):
        terms = [(10000, "max")] + [(100 - i, str(i)) for i in range(100)]
        plan = dict(cases(terms, [7, 8], 12))
        self.assertEqual(plan, dict(cases(terms, [7, 8], 12)))
        self.assertEqual(plan["common-8"], terms[1:9])
        self.assertEqual(plan["mixed-8"][0][1], "max")
        self.assertEqual(len(set(plan["rare-7"])), 7)
        with self.assertRaises(ValueError):
            list(cases(terms, [102], 1))

    def test_bounds_and_parity(self):
        hits = [(2, 1.5), (3, 1.4)]
        ref = (30, "eq", hits)
        verify(ref, (11, "gte", hits), 10, 2)
        verify(ref, ref, None, 2)
        with self.assertRaises(ValueError):
            verify(ref, (0, "gte", hits), 0, 2)
        for bad in [(9, "gte", hits), (31, "gte", hits), (29, "eq", hits),
                    (30, "eq", hits[::-1]), (30, "eq", hits[:1]), (30, "eq", [(2, 1.6), hits[1]])]:
            with self.assertRaises(ValueError):
                verify(ref, bad, 10, 2)
        with self.assertRaises(ValueError):
            verify(ref, (30, "gte", hits), None, 2)

    def test_counters_unavailable(self):
        with ExitStack() as stack, patch("instructions.subprocess.run", side_effect=PermissionError) as cc:
            self.assertEqual(attach(stack, {}, "off"), {})
            cc.assert_not_called()
            self.assertEqual(attach(stack, {}, "auto"), {})
            with self.assertRaises(PermissionError):
                attach(stack, {}, "required")

    def test_instruction_measurements(self):
        self.assertEqual(per_search((10, 1, 1), (110, 101, 101), 5), 20)
        self.assertIsNone(per_search((10, 1, 1), (110, 101, 90), 5))
        self.assertIsNone(per_search((0, 0, 0), (0, 0, 0), 1))

    def test_paired_noise_and_fallback(self):
        key = ("tiny", "rare-9", 10, "exact")
        builds = ["java", "base", "new"]
        grouped = {(*key, engine): [[10], [10], [10]] for engine in builds}
        grouped[(*key, "new")] = [[5], [10], [20]]
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)
            def summary():
                lines = compare_work(path, [key], builds, grouped, range(3))
                with (path / "comparison.csv").open() as f:
                    base, java = csv.DictReader(f)
                return " ".join(lines), base, java
            message, base, java = summary()
            self.assertIn("Rerun 2", message)
            self.assertEqual(base["status"], "rerun")
            self.assertEqual(java["instruction_ratio"], "")
            with (path / "tiny-instructions.csv").open("w") as f:
                for engine, values in [("base", [100]*3), ("new", [125]*3), ("java", [10, 100, 1000])]:
                    for rnd, value in enumerate(values):
                        csv.writer(f).writerow([*key[1:], engine, rnd, value])
            message, base, java = summary()
            self.assertIn("Rerun 1", message)
            self.assertIn("+25.0% instructions", message)
            self.assertEqual(base["status"], "instructions")
            self.assertEqual(float(base["instruction_ratio"]), 1.25)
            self.assertEqual(java["status"], "rerun")

    def test_report_and_missing_cells(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)
            args = dict(datasets=["tiny"], segments=[1], top=[10], thresholds=[None],
                        queries=["boolean", "head", "range", "prefix", "wildcard", "fuzzy"], widths=[2], rounds=3, repeats=1, seed=1)
            (path / "manifest.json").write_text(json.dumps(dict(arguments=args, revisions=dict(base={}, new={}))))
            pair = [[30, "a"], [20, "b"]]
            (path / "tiny-s1.json").write_text(json.dumps(
                {"frequencies_and_terms": {"common-2": pair, "head-2": pair}}))
            rows = [["tiny-s1", case, 10, "exact", engine, rnd, 10, "eq", ns]
                    for case in ["common-2", "mixed-2", "rare-2", "head-2", "range-2", "range-5",
                                 "prefix-head", "wildcard-head", "fuzzy-head"] for rnd in range(3)
                    for engine, ns in [("java", 5000), ("base", 1000), ("new", 2000)]]
            for data in [rows[:-1], rows + [rows[0]], rows[:-9], rows]:
                with (path / "samples.csv").open("w") as file:
                    csv.writer(file).writerows(data)
                if data == rows:
                    self.assertEqual(len(report(path)), 9)
                    self.assertIn("head-2 repeats common-2", (path / "report.md").read_text())
                else:
                    with self.assertRaises(ValueError):
                        report(path)


if __name__ == "__main__":
    unittest.main()
