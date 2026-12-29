#!/usr/bin/env python3
"""Tests for scripts/commit-check.py: which commands it intercepts and that a failing check blocks the commit."""
import importlib.util
import io
import json
import sys
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest import mock

spec = importlib.util.spec_from_file_location("commit_check", Path(__file__).with_name("commit-check.py"))
cc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cc)

FAIL = [["-c", "import sys; print('bad line'); sys.exit(1)"]]
PASS = [["-c", "pass"]]


def hook(command, checks):
    stdin = io.StringIO(json.dumps({"tool_name": "Bash", "tool_input": {"command": command}}))
    err = io.StringIO()
    with mock.patch.object(cc, "CHECKS", checks), mock.patch.object(cc, "staged", lambda: []), \
            mock.patch.object(sys, "argv", ["commit-check.py", "--hook"]), mock.patch.object(sys, "stdin", stdin), \
            redirect_stdout(io.StringIO()), redirect_stderr(err):
        return cc.main(), err.getvalue()


class CommitCheck(unittest.TestCase):
    def test_commit_is_intercepted(self):
        for command in ["git commit -m x", "cd a && git commit -am x", "git -C repo commit -m x",
                        "git add f; git commit -q -m 'x'"]:
            self.assertTrue(cc.COMMIT.search(command), command)

    def test_other_commands_are_not(self):
        for command in ["git status", "git log --grep commit", "echo commit", "git commit-tree abc",
                        "cargo test -q"]:
            code, _ = hook(command, FAIL)
            self.assertEqual(code, 0, command)

    def test_failing_check_blocks_with_its_output(self):
        code, err = hook("git commit -m x", FAIL)
        self.assertEqual(code, 2)
        self.assertIn("bad line", err)
        self.assertIn("1 of 1 fast checks failed", err)

    def test_no_verify_passes_through(self):
        self.assertEqual(hook("git commit --no-verify -m x", FAIL)[0], 0)
        self.assertEqual(hook("git commit -n -m x", FAIL)[0], 0)

    def test_no_verify_on_another_command_does_not_skip(self):
        self.assertEqual(hook("git push --no-verify; git commit -m x", FAIL)[0], 2)

    def test_passing_checks_allow_the_commit(self):
        self.assertEqual(hook("git commit -m x", PASS)[0], 0)

    def test_unparsable_input_is_left_alone(self):
        with mock.patch.object(sys, "argv", ["commit-check.py", "--hook"]), \
                mock.patch.object(sys, "stdin", io.StringIO("not json")):
            self.assertEqual(cc.main(), 0)


if __name__ == "__main__":
    unittest.main()
