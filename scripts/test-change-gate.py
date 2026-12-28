"""Exercise the real change selector and shell dispatch in disposable Git repos."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
SKILL = ".agents/skills/example/SKILL.md"
VALID = """---
name: example
description: "WHAT: Example. USE WHEN: testing scripts/change-gate.py."
---
## Enforced by
Self-review.
"""


class ChangeGate(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        self.env["PATH"] = str(Path(sys.executable).parent) + os.pathsep + self.env["PATH"]
        self.cmd("git", "init", "-q")
        self.cmd("git", "config", "core.hooksPath", ".no-hooks")
        for file in ("change-gate.py", "change-gate.sh", "docker-test.sh"):
            self.write("scripts/" + file, (ROOT / "scripts" / file).read_text(encoding="utf-8"))
        self.write("AGENTS.md", "## Where to look\n| Example | `example` |\n")
        self.write(SKILL, VALID)
        self.write("docs/guide.md", "guide")
        self.write("Cargo.toml", '[workspace]\nmembers = ["crates/lucene-a", "crates/lucene-b"]')
        for name in ("a", "b"):
            self.write(f"crates/lucene-{name}/Cargo.toml", f'[package]\nname = "lucene-{name}"')
            self.write(f"crates/lucene-{name}/src/lib.rs", "")
        self.cmd("git", "add", ".")
        self.commit()
        self.cmd("git", "update-ref", "refs/remotes/origin/main", "HEAD")

    def commit(self):
        self.cmd("git", "-c", "user.name=Gate", "-c", "user.email=test@example.org",
                 "commit", "-qm", "test")

    def write(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(text.encode())

    def cmd(self, *args, fail=False):
        result = subprocess.run(args, cwd=self.root, env=self.env, capture_output=True, text=True)
        self.assertEqual(result.returncode != 0, fail, result.stderr + result.stdout)
        return result.stdout + result.stderr

    def plan(self, *args):
        return self.cmd(sys.executable, "scripts/change-gate.py", *args).strip()

    def test_skill_only_and_invalid_trigger(self):
        self.write(SKILL, VALID + "\n")
        self.assertIn("1 skills checked", self.cmd("bash", "scripts/docker-test.sh", "gate"))
        self.write(SKILL, VALID.replace("USE WHEN", "WHEN"))
        self.assertIn("missing trigger", self.cmd("bash", "scripts/docker-test.sh", "gate", fail=True))

    def test_broken_local_links(self):
        self.write("site/src/broken.mdx", "[missing](missing.md)")
        command = ("bash", "scripts/docker-test.sh", "gate")
        self.assertIn("missing missing.md", self.cmd(*command, fail=True))
        self.write("AGENTS.md", "## Where to look\n[example](missing.md)")
        self.assertIn("missing missing.md", self.cmd(
            sys.executable, "scripts/change-gate.py", "--skills", fail=True))

    def test_site_links_before_prepare(self):
        command = (sys.executable, "scripts/change-gate.py", "--docs")
        self.write("site/src/SUMMARY.md", "# Guides\n- [Guide](reference/guide.md)\n")
        self.write("site/src/sub/page.md", "[Guide](../reference/guide.md#intro)")
        self.cmd(*command)
        self.write("site/src/reference/guide.md", "stale")
        self.write("site/src/SUMMARY.md", "")
        self.assertIn("missing ../reference/guide.md", self.cmd(*command, fail=True))
        self.write("site/src/SUMMARY.md", "# [Guide](reference/guide.md)\n")
        self.assertIn("missing reference/guide.md", self.cmd(*command, fail=True))
        self.write("site/src/SUMMARY.md", "# Guides\n- [Missing](contributing/gates/gone.md)\n")
        self.assertIn("missing contributing/gates/gone.md", self.cmd(*command, fail=True))

    def test_docs_and_crate_commands(self):
        for check in ("parity", "settings-docs"):
            self.write(f"scripts/check-{check}.py", f'print("{check}")')
        self.write("scripts/docker-test.sh", 'echo "capped $*"\n')
        self.write("docs/guide.md", "changed")
        self.cmd("git", "add", "docs")
        command = ("bash", "scripts/change-gate.sh", "docker", "--staged")
        self.assertEqual(self.cmd(*command).strip(), "gate: docs\nparity\nsettings-docs")
        self.commit()
        self.write("crates/lucene-b/src/lib.rs", "b")
        self.cmd("git", "add", "crates")
        self.assertEqual(self.cmd(*command).strip().splitlines(), [
            "gate: crate:lucene-b",
            "capped cargo test --locked -p lucene-b --tests",
        ])
        self.write("crates/lucene-a/tests/it.rs", "a")
        self.write("crates/lucene-a/src/lib.rs", "a")
        self.cmd("git", "add", "crates")
        self.assertEqual(self.cmd(*command).strip().splitlines(), [
            "gate: crate:lucene-a crate:lucene-b",
            "capped cargo test --locked -p lucene-a -p lucene-b --tests",
        ])

    def test_staged_vs_branch_and_untracked(self):
        self.write("docs/guide.md", "changes")
        self.cmd("git", "add", "docs")
        self.commit()
        self.assertEqual(self.plan("--base", "HEAD^1"), "docs")
        self.write(SKILL, VALID + "changed\n")
        self.cmd("git", "add", SKILL)
        self.write("crates/lucene-a/tests/new case.rs", "new")
        self.assertEqual(self.plan("--staged"), "skills")
        self.assertEqual(self.plan(), "crate:lucene-a docs skills")
        self.write(SKILL, VALID)
        self.assertIn("unstaged", self.cmd(sys.executable, "scripts/change-gate.py", "--staged", fail=True))

    def test_compatibility_inputs_require_full_validation(self):
        self.write("Cargo.toml", '[workspace]\nmembers = ["crates/lucene-a", "crates/lucene-codecs"]')
        self.write("crates/lucene-codecs/Cargo.toml", '[package]\nname="lucene-codecs"')
        self.cmd("git", "add", ".")
        self.commit()
        for path in ("crates/lucene-codecs/src/per_field_postings.rs",
                     "crates/lucene-a/examples/write_fixture.rs",
                     "crates/lucene-a/Cargo.toml", "fixtures/src/VerifyIndex.java"):
            with self.subTest(path=path):
                self.write(path, "changed")
                self.cmd("git", "add", path)
                self.assertEqual(self.plan("--staged"), "full")
                self.commit()

    def test_tooling_scope(self):
        self.write("scripts/gate", "#!/usr/bin/env python3\n")
        self.assertEqual(self.plan(), "tooling")
        self.write("scripts/bench-compare.sh", "exit 0")
        self.write("docs/guide.md", "changed")
        self.write(SKILL, VALID + "\n")
        self.assertEqual(self.plan(), "docs skills tooling")
        self.cmd("git", "add", ".")
        self.assertEqual(self.plan("--staged"), "docs skills tooling")
        self.commit()
        self.assertEqual(self.plan("--base", "HEAD^1"), "docs skills tooling")
        for path in ("crates/lucene-a/src/lib.rs", "scripts/coverage.sh",
                     "scripts/docker-test.sh", "scripts/other-gate.py", "Cargo.lock"):
            with self.subTest(path=path):
                self.write(path, "changed")
                self.assertEqual(self.plan(), "full")
                if path.startswith("crates/"):
                    self.write(path, "")
                else:
                    (self.root / path).unlink()

    def test_gate_body_limited_to_new_test_registration(self):
        before = "python3 scripts/test-change-gate.py\nrun-coverage 95\n"
        self.write("scripts/gate.sh", before)
        self.cmd("git", "add", ".")
        self.commit()
        self.cmd("git", "update-ref", "refs/remotes/origin/main", "HEAD")
        added = before.replace("run-coverage", "python3 scripts/test-smart-gate.py\nrun-coverage")
        self.write("scripts/gate.sh", added)
        self.assertEqual(self.plan(), "tooling")
        self.write("scripts/gate.sh", added.replace("95", "90"))
        self.assertEqual(self.plan(), "full")
        self.write("scripts/gate.sh", before)
        self.write(".sdkmanrc", "java=21.0.13.1+2-tem\ngradle=8.14.3\n")
        self.assertEqual(self.plan(), "tooling")
        self.write(".sdkmanrc", "java=17\n")
        self.assertEqual(self.plan(), "full")

    def test_no_full_guard(self):
        self.write("scripts/gate.sh", "echo SHOULD_NOT_RUN; exit 99")
        self.write("Cargo.lock", "changed")
        self.env["SMART_GATE_NO_FULL"] = "1"
        result = self.cmd("bash", "scripts/change-gate.sh", "native", fail=True)
        self.assertIn("full gate required", result)
        self.assertNotIn("SHOULD_NOT_RUN", result)

    def test_renames_and_shared_changes(self):
        self.assertEqual(self.plan(), "full")
        self.cmd("git", "mv", "crates/lucene-a/src/lib.rs", "docs/new.md")
        self.assertEqual(self.plan(), "crate:lucene-a docs")
        self.write("crates/lucene-a/fuzz/target.rs", "fuzz")
        self.assertEqual(self.plan(), "full")
        (self.root / "crates/lucene-a/fuzz/target.rs").unlink()
        self.write("Cargo.lock", "changed")
        self.assertEqual(self.plan(), "full")


if __name__ == "__main__":
    unittest.main()
