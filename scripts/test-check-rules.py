#!/usr/bin/env python3
"""Tests for scripts/check-rules.py: each kind of unenforced rule fails, enforced and judgment rules pass."""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("check-rules.py")
HEADER = "id\trule\tsource\tenforcer\tproof\n"


class CheckRules(unittest.TestCase):
    def repo(self, rows, gate="python3 scripts/check-a.py\n", skill=None):
        root = Path(self.tmp.name)
        (root / "scripts").mkdir()
        (root / "scripts/check-a.py").write_text('RULES = [("one", f)]\n')
        (root / "scripts/check-b.py").write_text("")
        (root / "scripts/gate.sh").write_text(gate)
        (root / "Cargo.toml").write_text("[workspace.lints.clippy]\nundocumented_unsafe_blocks = \"deny\"\n")
        (root / "scripts/rules.tsv").write_text(HEADER + "".join("\t".join(r) + "\n" for r in rows))
        if skill is not None:
            (root / ".agents/skills/s").mkdir(parents=True)
            (root / ".agents/skills/s/SKILL.md").write_text("# s\n\n## Enforced by\n\n" + skill + "\n## Deep dive\n")
        return root

    def run_on(self, root):
        return subprocess.run([sys.executable, str(SCRIPT), str(root)], capture_output=True, text=True)

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()

    def tearDown(self):
        self.tmp.cleanup()

    def test_enforced_lint_and_judgment_rows_pass(self):
        root = self.repo([
            ("a", "r", "s", "script:scripts/check-a.py --only=one", "seen"),
            ("b", "r", "s", "lint:undocumented_unsafe_blocks", "seen"),
            ("c", "r", "s", "judgment", "needs review"),
        ], skill="- `python3 scripts/check-a.py` runs it.\n- Run by hand `scripts/check-b.py`.\n")
        out = self.run_on(root)
        self.assertEqual(out.returncode, 0, out.stdout + out.stderr)
        self.assertIn("3 rules, 1 skill claims", out.stdout)

    def test_missing_script_fails(self):
        out = self.run_on(self.repo([("a", "r", "s", "script:scripts/check-z.py", "seen")]))
        self.assertEqual(out.returncode, 1)
        self.assertIn("does not exist", out.stdout)

    def test_script_nothing_runs_fails(self):
        out = self.run_on(self.repo([("a", "r", "s", "script:scripts/check-b.py", "seen")]))
        self.assertEqual(out.returncode, 1)
        self.assertIn("nothing runs scripts/check-b.py", out.stdout)

    def test_script_named_only_in_a_comment_or_docstring_is_not_run(self):
        gate = '# scripts/check-b.py is run by hand\n"""check-b.py"""\npython3 scripts/check-a.py\n'
        out = self.run_on(self.repo([("a", "r", "s", "script:scripts/check-b.py", "seen")], gate=gate))
        self.assertEqual(out.returncode, 1)
        self.assertIn("nothing runs scripts/check-b.py", out.stdout)

    def test_lint_set_to_allow_fails(self):
        root = self.repo([("a", "r", "s", "lint:undocumented_unsafe_blocks", "seen")])
        (root / "Cargo.toml").write_text('[workspace.lints.clippy]\nundocumented_unsafe_blocks = "allow"\n')
        out = self.run_on(root)
        self.assertEqual(out.returncode, 1)
        self.assertIn("deny or forbid", out.stdout)

    def test_unregistered_only_rule_fails(self):
        out = self.run_on(self.repo([("a", "r", "s", "script:scripts/check-a.py --only=two", "seen")]))
        self.assertEqual(out.returncode, 1)
        self.assertIn("registers no rule named two", out.stdout)

    def test_unconfigured_lint_fails(self):
        out = self.run_on(self.repo([("a", "r", "s", "lint:missing_docs", "seen")]))
        self.assertEqual(out.returncode, 1)
        self.assertIn("deny or forbid", out.stdout)

    def test_empty_field_and_bad_kind_fail(self):
        out = self.run_on(self.repo([("a", "r", "s", "judgment", " "), ("b", "r", "s", "prose", "x")]))
        self.assertEqual(out.returncode, 1)
        self.assertIn("non-empty", out.stdout)
        self.assertIn("must be script", out.stdout)

    def test_skill_claim_nothing_runs_fails(self):
        out = self.run_on(self.repo([], skill="- `scripts/check-b.py` checks it.\n"))
        self.assertEqual(out.returncode, 1)
        self.assertIn("nothing runs automatically", out.stdout)

    def test_bad_header_fails(self):
        root = self.repo([])
        (root / "scripts/rules.tsv").write_text("id\trule\n")
        out = self.run_on(root)
        self.assertEqual(out.returncode, 1)
        self.assertIn("header", out.stdout)


if __name__ == "__main__":
    unittest.main()
