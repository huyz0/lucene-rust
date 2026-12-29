#!/usr/bin/env python3
"""Tests for scripts/digest.py: what the digest keeps, what it drops, and when the hook stays out."""
import importlib.util
import io
import json
import os
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path

spec = importlib.util.spec_from_file_location("digest", Path(__file__).with_name("digest.py"))
digest = importlib.util.module_from_spec(spec)
spec.loader.exec_module(digest)

PASSING = "\n".join(
    ["   Compiling lucene-util v0.1.0 (/w/crates/lucene-util)",
     "    Finished `test` profile [unoptimized + debuginfo] target(s) in 3.10s",
     "     Running unittests src/lib.rs (target/debug/deps/lucene_util-1)", "", "running 300 tests"]
    + [f"test m::t{i} ... ok" for i in range(300)]
    + ["", "test result: ok. 300 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.5s", "",
       "     Running tests/integration.rs (target/debug/deps/integration-2)", "", "running 2 tests",
       "test a ... ok", "test b ... ok", "",
       "test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.1s", ""]
)

FAILING = "\n".join(
    ["running 3 tests", "test m::good ... ok", "test m::bad ... FAILED", "test m::other ... ok", "",
     "failures:", "", "---- m::bad stdout ----",
     "thread 'm::bad' panicked at crates/x/src/lib.rs:9:5:",
     "assertion `left == right` failed: lengths", "  left: 3", " right: 4", "",
     "failures:", "    m::bad", "",
     "test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.0s", "",
     "error: test failed, to rerun pass `-p x --lib`"]
)

COMPILE_ERROR = "\n".join(
    ["    Checking x v0.1.0 (/w/crates/x)",
     "warning: unused variable: `a`", "  --> crates/x/src/lib.rs:3:9", "   |", "3  |     let a = 1;",
     "   |         ^ help: prefix it with an underscore: `_a`", "",
     "warning: unused variable: `a`", "  --> crates/x/src/lib.rs:3:9", "",
     "error[E0308]: mismatched types", "  --> crates/x/src/lib.rs:7:26", "   |",
     "7  | pub fn broken() -> u32 { \"x\" }", "   |                          ^^^ expected `u32`, found `&str`", "",
     "For more information about this error, try `rustc --explain E0308`.",
     "warning: `x` (lib) generated 2 warnings",
     "error: could not compile `x` (lib) due to 1 previous error; 2 warnings emitted"]
)


class Digest(unittest.TestCase):
    def test_passing_run_folds_to_totals(self):
        out = digest.digest_cargo(PASSING)
        self.assertIn("tests: 302 passed, 0 failed, 1 ignored (2 test binaries)", out)
        self.assertNotIn("... ok", out)
        self.assertNotIn("Compiling", out)
        self.assertLess(len(out), len(PASSING) // 20)

    def test_failure_keeps_name_panic_and_assertion(self):
        out = digest.digest_cargo(FAILING)
        for needle in ["test m::bad ... FAILED", "panicked at crates/x/src/lib.rs:9:5", "left: 3", "right: 4",
                       "error: test failed", "tests: 2 passed, 1 failed"]:
            self.assertIn(needle, out)
        self.assertNotIn("m::good", out)

    def test_errors_in_full_warnings_deduplicated_with_location(self):
        out = digest.digest_cargo(COMPILE_ERROR)
        self.assertIn("expected `u32`, found `&str`", out)
        self.assertIn("error: could not compile", out)
        self.assertIn("2 warnings (1 distinct):", out)
        self.assertIn("warning: unused variable: `a` (x2)  --> crates/x/src/lib.rs:3:9", out)
        self.assertNotIn("prefix it with an underscore", out)

    def test_unknown_lines_kept_then_capped(self):
        text = "\n".join(f"bench line {i}" for i in range(100))
        out = digest.digest_cargo(text)
        self.assertIn("bench line 0", out)
        self.assertIn("bench line 99", out)
        self.assertIn("60 other lines in the log", out)
        self.assertEqual(digest.digest_cargo("custom output"), "custom output")

    def test_command_detection(self):
        for cmd in ["cargo test -p x", "cd crates && cargo +nightly clippy --all", "scripts/docker-test.sh cargo test",
                    "RUST_LOG=1 cargo -q build 2>&1 | tail -5"]:
            self.assertTrue(digest.is_cargo(cmd), cmd)
        for cmd in ["git log", "cargo fmt --check", "cargo metadata", "'unterminated"]:
            self.assertFalse(digest.is_cargo(cmd), cmd)
        self.assertTrue(digest.wants_raw("DIGEST=0 cargo test"))
        self.assertFalse(digest.wants_raw("cargo test"))


class Hook(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        os.environ["DIGEST_LOG_DIR"] = self.tmp.name

    def tearDown(self):
        self.tmp.cleanup()

    def run_hook(self, command, response):
        event = {"tool_name": "Bash", "tool_use_id": "toolu_1", "tool_input": {"command": command},
                 "tool_response": response}
        buf = io.StringIO()
        with redirect_stdout(buf):
            self.assertEqual(digest.hook(io.StringIO(json.dumps(event))), 0)
        return buf.getvalue()

    def response(self, stdout):
        return {"stdout": stdout, "stderr": "", "interrupted": False, "isImage": False}

    def test_replaces_large_cargo_output_and_saves_the_log(self):
        result = json.loads(self.run_hook("cargo test -p x", self.response(PASSING)))
        new = result["hookSpecificOutput"]["updatedToolOutput"]
        self.assertEqual(set(new), {"stdout", "stderr", "interrupted", "isImage"})
        self.assertIn("tests: 302 passed", new["stdout"])
        log = Path(new["stdout"].rsplit("full output: ", 1)[1].rstrip("]"))
        self.assertEqual(log.read_text(), PASSING)

    def test_leaves_alone(self):
        self.assertEqual(self.run_hook("git log", self.response(PASSING)), "")
        self.assertEqual(self.run_hook("DIGEST=0 cargo test", self.response(PASSING)), "")
        self.assertEqual(self.run_hook("cargo test", self.response("short")), "")
        self.assertEqual(self.run_hook("cargo test", "Exit code 101\n" + FAILING), "")
        interrupted = dict(self.response(PASSING), interrupted=True)
        self.assertEqual(self.run_hook("cargo test", interrupted), "")


if __name__ == "__main__":
    unittest.main()
