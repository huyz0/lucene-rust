"""Regression tests for the algorithm inventory, including both real grammars."""
import argparse
import importlib.util
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

SPEC = importlib.util.spec_from_file_location("inventory", Path(__file__).with_name("check-algorithms.py"))
inv = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(inv)


class Inventory(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.binary = inv.build_parser()

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.java = "java/core/src/java/org/apache/lucene/search/A.java"
        self.rust = "crates/lucene-search/src/query.rs"
        self.files = {key: self.root / key for key in (self.java, self.rust)}
        for path in self.files.values():
            path.parent.mkdir(parents=True)
        self.files[self.java].write_text("""class A {
          int f() { return 2; }
          int f(int n) { return n > 0 && n < 2 ? 1 : 0; }
          Runnable task() { return new Runnable() { public void run() {} }; }
        }
        class B { private int freq, upTo, pos; void other() {} }
        @interface Marker { String reason(); }
        """)
        self.files[self.rust].write_text("""struct A;
        impl A { fn f() -> i32 { 2 } }
        enum Clause { One, Two(i32), Three { x: bool } }
        // fn fake() {}
        fn other() { let _ = || "fn hidden()"; println!(""); }
        """)
        self.doc = self.root / "docs"
        self.doc.mkdir()
        self.out = self.root / "out"
        self.out.mkdir()
        self.ledger = self.doc / "search.tsv"
        self.row = ["a", "example", "exact", self.java + "#A::f@2", self.rust + "#A::f",
                    "abcdef123", "java", "rust", "reason", "test"]
        self.write(self.row)
        self.enterContext(patch.object(inv, "ROUTE_ENUMS", {"query.rs#Clause"}))
        self.routes = self.doc / "routes.tsv"
        inv.write_tsv(self.routes, "route decisions",
                      [("query.rs#Clause::" + v, "a") for v in ("One", "Two", "Three")])
        self.enterContext(patch.object(inv, "DOC", self.doc))
        hints = self.doc.parent / "inventory"
        hints.mkdir()
        (hints / "lucene-core.tsv").write_text("search/B\tported\t" + self.rust + "\n")
        self.original_touched = inv.touched_source
        self.touched = self.enterContext(patch.object(inv, "touched_source", return_value=self.rust))

    def write(self, *rows):
        inv.write_tsv(self.ledger, " ".join(inv.FIELDS), rows)

    def scan(self, refresh=False, accept=False, strict=False, resolved=False):
        inv.scan(self.files, self.binary, self.out,
                 argparse.Namespace(refresh=refresh, accept_review=accept, strict=strict, require_resolved=resolved))

    def test_inventory(self):
        self.scan(True, True)
        self.scan()
        self.assertIn("core:search/B\t", (self.out / "classes.tsv").read_text())
        methods = (self.out / "methods.tsv").read_text()
        self.assertIn("A::task::run\tOPEN", methods)
        self.assertIn("A::f\ta\n", methods)
        self.assertIn("A::f\tOPEN", methods)
        self.assertNotIn("fake", methods)
        self.assertNotIn("hidden", methods)
        syntax = (self.out / "syntax.tsv").read_text()
        for kind in ("branch", "lambda", "macro"):
            self.assertIn("\t" + kind + "\t", syntax)
        self.assertIn("binary_expression", syntax)
        self.assertIn("Marker::reason\tOPEN", methods)
        for name in ("freq", "upTo", "pos"):
            self.assertIn("\tfield\tB::" + name + "\t", syntax)
        with self.assertRaisesRegex(ValueError, "without a reviewed decision"):
            self.scan(strict=True)

    def test_stale_anchor_requires_separate_review(self):
        self.scan(True, True)
        src = self.files[self.rust]
        src.write_text(src.read_text().replace("2", "3"))
        with self.assertRaisesRegex(ValueError, "anchors changed"):
            self.scan(refresh=True)

    def test_outside_anchor_and_new_module(self):
        self.scan(True, True)
        src = self.files[self.rust]
        original = src.read_text()
        src.write_text(original + "const LIMIT: usize = 42;")
        with self.assertRaisesRegex(ValueError, "source changes"):
            self.scan()
        src.write_text(original)
        extra = self.root / "new.rs"
        extra.write_text("fn new() {}")
        self.files["crates/new/src/new.rs"] = extra
        with self.assertRaisesRegex(ValueError, "crates/new"):
            self.scan()

    def test_missing_secondary_class(self):
        src = self.files[self.java]
        src.write_text(src.read_text().replace("class B", "class C"))
        with self.assertRaisesRegex(ValueError, "class hints"):
            self.scan(True, True)
        self.assertIn("core:search/B", (self.out / "class-gaps.tsv").read_text())

    def test_parser_error(self):
        self.files[self.rust].write_text("fn f() {")
        with self.assertRaisesRegex(ValueError, "parser errors"):
            self.scan(True, True)
        self.assertFalse((self.doc / "sources.tsv").exists())

    def test_route_changes_even_on_refresh(self):
        src = self.files[self.rust]
        original = src.read_text()
        for replacement, message in [("Four, One,", "unlinked routes"), ("", "stale routes")]:
            src.write_text(original.replace("One,", replacement))
            with self.assertRaisesRegex(ValueError, message):
                self.scan(True, True)
        src.write_text(original.replace("enum Clause", "enum Gone"))
        with self.assertRaisesRegex(ValueError, "missing route enums"):
            self.scan(True, True)
        src.write_text(original)
        java = self.files[self.java]
        java.write_text(java.read_text() + "class XQuery { void rewrite() {} void createWeight() {} }")
        with self.assertRaisesRegex(ValueError, "unlinked routes.*createWeight.*rewrite"):
            self.scan(True, True)

    def test_route_cannot_hide_direct_decision(self):
        path = "crates/lucene-search/src/query.rs"
        key = path + "#Q::search@17"
        with self.routes.open("a") as routes:
            routes.write(key + "\tb\n")
        variants = {"query.rs#Clause::" + x: 1 for x in ("One", "Two", "Three")}
        ledger = [{"id": "a", "status": "divergent"}, {"id": "b", "status": "exact"}]
        with self.assertRaisesRegex(ValueError, "omits anchored decisions.*a"):
            inv.check_routes(variants, [(path, 17, 19, "Q::search")], ledger,
                             {(path, 17, "Q::search"): ["a"]}, self.out)

    def test_new_dispatch_family(self):
        src = self.files[self.rust]
        src.write_text(src.read_text() + "\nenum FuturePlan { Fallback }")
        with self.assertRaisesRegex(ValueError, "unlinked routes.*FuturePlan"):
            self.scan(True, True)

    def test_vector_and_external_routes(self):
        self.assertTrue(inv.entry_point("crates/lucene-facet/src/r.rs", "Q::score_leaf"))
        self.assertTrue(inv.entry_point("crates/lucene-sparse/src/r.rs", "Q::score_leaf_filtered"))
        self.assertTrue(inv.entry_point("crates/lucene-faiss/src/search.rs", "I::range_search"))
        self.assertTrue(inv.entry_point("java/core/codecs/KnnVectorsReader.java", "Reader::search"))
        self.assertTrue(inv.entry_point("java/core/LeafReader.java", "LeafReader::searchNearestVectors"))
        key = "crates/lucene-ivf/src/reader.rs"
        self.files[key] = self.root / key
        self.files[key].parent.mkdir(parents=True)
        self.files[key].write_text("enum Route { New }")
        with self.assertRaisesRegex(ValueError, "unlinked routes.*Route::New"):
            self.scan(True, True)

    def test_resolution_and_extensions(self):
        self.row[2] = "unverified"
        self.write(self.row)
        with self.assertRaisesRegex(ValueError, "unverified comparisons"):
            self.scan(True, True, resolved=True)
        self.row[2] = "extension"
        self.write(self.row)
        self.scan(True, True, resolved=True)
        self.assertIn("extension", (self.out / "extensions.tsv").read_text())
        self.assertNotIn("extension", (self.out / "algorithm-gaps.tsv").read_text())

    def test_rust_entry_point(self):
        src = self.files[self.rust]
        src.write_text(src.read_text() + "\nfn search_new_api() {}")
        with self.assertRaisesRegex(ValueError, "unlinked routes.*search_new_api"):
            self.scan(True, True)
        self.assertTrue(inv.entry_point(self.rust, "IndexSearcher::count"))
        self.assertTrue(inv.entry_point(self.rust, "IndexSearcher<'a>::count"))
        self.assertTrue(inv.entry_point(self.java, "Weight::scorerSupplier"))
        self.assertTrue(inv.entry_point(self.java, "Supplier::bulkScorer"))
        self.assertTrue(inv.entry_point("java/core/TermQuery.java", "TermWeight::count"))
        self.assertFalse(inv.entry_point("java/core/codecs/X.java", "Writer::scorerSupplier"))
        self.assertFalse(inv.entry_point(self.rust, "Info::count"))
        self.assertFalse(inv.entry_point(inv.SEARCH + "tests.rs", "search_new_api"))

    def test_class_reason_required(self):
        inventory = self.doc.parent / "inventory" / "lucene-core.tsv"
        for entry in ["search/B\tnot-needed\t ", "search/B\tunknown\twhy"]:
            inventory.write_text(entry)
            with self.assertRaisesRegex(ValueError, "invalid class hint"):
                self.scan(True, True)
        inventory.write_text("search/B\tnot-supported\twhy\n" * 2)
        with self.assertRaisesRegex(ValueError, "duplicate class hint"):
            self.scan(True, True)

    def test_unlinked_findings(self):
        for status in sorted(inv.CATEGORIES):
            with self.subTest(status=status):
                extra = self.row.copy()
                extra[0], extra[2] = "orphan", status
                self.write(self.row, extra)
                with self.assertRaisesRegex(ValueError, "decisions without route links.*orphan"):
                    self.scan(True, True)

    def test_invalid_links(self):
        original = self.routes.read_text()
        for ids in ("", "a,a", "unknown"):
            self.routes.write_text(original.replace("One\ta", "One\t" + ids))
            with self.assertRaisesRegex(ValueError, "invalid route decisions"):
                self.scan(True, True)
        self.routes.write_text(original + "query.rs#Clause::One\ta\n")
        with self.assertRaisesRegex(ValueError, "duplicate route"):
            self.scan(True, True)

    def test_port_gaps_and_omission_signals(self):
        inventory = self.doc.parent / "inventory" / "lucene-core.tsv"
        inventory.write_text("search/B\tnot-supported\tno dictionary\n"
                             "search/A\tnot-needed\tshared implementation\n")
        self.row[2] = "missing"
        self.write(self.row)
        with self.files[self.rust].open("a") as src:
            src.write("// old comment: not ported\n")
        with patch.object(inv, "inventory_history", return_value={"search/B": "123456789"}):
            self.scan(True, True)
        gaps = (self.out / "port-gaps.tsv").read_text()
        self.assertIn("123456789\tno dictionary", gaps)
        self.assertIn("not-needed", gaps)
        self.assertIn("no-class-hint", gaps)
        self.assertIn("old comment", (self.out / "omission-signals.tsv").read_text())
        issues = (self.out / "algorithm-gaps.tsv").read_text()
        self.assertIn("a\texample\tmissing", issues)
        self.assertNotIn("old comment", issues)

    def test_history_before_rename(self):
        inv.file_history.cache_clear()
        self.original_touched.cache_clear()
        with patch.object(inv, "git", side_effect=["", "", "abc", "def\nabc"]):
            self.assertEqual(self.original_touched("abc", (self.rust,)), self.rust)
        inv.file_history.cache_clear()
        self.original_touched.cache_clear()

    def test_ledger(self):
        for i, value, message in [
            (2, "done", "invalid classification"),
            (3, self.java + "#A::f", "found 2"),
            (4, self.rust + "#gone", "found 0"),
            (4, self.java + "#B::other", "wrong language"),
            (5, "main", "invalid revision"),
            (8, " ", "malformed"),
        ]:
            with self.subTest(value=value):
                row = self.row.copy()
                row[i] = value
                self.write(row)
                with self.assertRaisesRegex(ValueError, message):
                    self.scan(True, True)
        self.write(self.row, self.row)
        with self.assertRaisesRegex(ValueError, "duplicate"):
            list(inv.rows(self.ledger))

    def test_every_revision(self):
        self.row[5] += ",111111111"
        self.write(self.row)
        self.touched.side_effect = [self.rust, ""]
        with self.assertRaisesRegex(ValueError, "111111111 did not touch"):
            self.scan(True, True)


if __name__ == "__main__":
    unittest.main()
