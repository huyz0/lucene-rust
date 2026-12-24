"""Offline checks for the manual tenant workloads."""
import csv
import json
from pathlib import Path
import tempfile
import unittest

from tenant import cases, expected_hits
from tenant_report import summarize


class TenantTests(unittest.TestCase):
    def test_counts(self):
        for overlap, union in [(0, 200000), (16, 160000), (30, 125000), (40, 100000)]:
            self.assertEqual(expected_hits(f"union-{overlap}", 250000), union)
            self.assertEqual(expected_hits(f"intersection-{overlap}", 250000), 200000 - union)
        self.assertEqual(expected_hits("df-1bp", 5000000), 500)
        self.assertEqual(expected_hits("df-9900bp", 5000000), 4950000)
        self.assertEqual(expected_hits("together-8", 250000), 225000)
        self.assertEqual(expected_hits("universal-8", 250000), 250000)

    def test_plans(self):
        pages = cases("pages")
        thin = cases("postings")
        self.assertEqual(len(thin), 28)
        self.assertEqual(len(pages), 44)
        self.assertEqual(len(set(map(tuple, pages.values()))), len(pages))
        self.assertEqual(thin["filter-wide"], ["@permit", "visible1", *thin["dense-8"]])
        self.assertEqual(thin["filter-thin"][1], "d10")
        self.assertEqual(pages["repeated-50"][2:], ["g1", "g10", "g100"])
        for name, words in thin.items():
            self.assertEqual(words, pages[name])
        for name, words in pages.items():
            if name.startswith("topic-"):
                self.assertEqual(len(words), int(name.split("-")[1]))
            if name.startswith("intersection-"):
                self.assertEqual(words, ["@and", *pages[name.replace("intersection", "union")]])

    def test_reference_ratios_and_missing_query(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            args = dict(rounds=2, repeats=1, top=10, seed=959)
            (out / "manifest.json").write_text(json.dumps(
                dict(arguments=args, revisions=dict(base={}, adaptive={}))))
            with (out / "samples.csv").open("w") as f:
                writer = csv.writer(f)
                for data in ("pages", "postings"):
                    for case in cases(data):
                        for limit in ("exact", "10000"):
                            for engine, time in (("java", 4000), ("base", 2000), ("adaptive", 1500)):
                                for rnd in range(2):
                                    writer.writerow([data, case, 10, limit, engine, rnd, 10, "eq", time])
            summarize(out)
            text = (out / "report.md").read_text()
            for limit in ("exact", "10000"):
                self.assertIn(f"| page vocabulary and filters | {limit} | 20 |", text)
            for value in ("-50.0%", "-62.5%", "-25.0%"):
                self.assertIn(value, text)
            p = out / "samples.csv"
            p.write_text("\n".join(p.read_text().splitlines()[12:]))
            with self.assertRaisesRegex(ValueError, "missing query cases"):
                summarize(out)


if __name__ == "__main__":
    unittest.main()
