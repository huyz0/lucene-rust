"""Exercise planning and failure paths without compiling or using a Docker daemon."""
import contextlib
import io
import json
import os
from pathlib import Path
import runpy
import sys
import tempfile
import unittest
from unittest.mock import patch

gate = runpy.run_path(str(Path(__file__).with_name("gate")))
root = gate["ROOT"]
state = gate["plan"].__globals__


def package(name, *deps):
    return dict(name=name, manifest_path=str(root / "crates" / name / "Cargo.toml"),
                dependencies=[{"name": d} for d in deps])


class SmartGate(unittest.TestCase):
    def test_reverse_dependencies_with_cycles(self):
        graph = [package("c", "b"), package("b", "a"), package("a", "b"), package("other")]
        files = {"crates/a/src/lib.rs"}
        self.assertEqual(gate["impact"](files, graph, False), ["a"])
        self.assertEqual(gate["impact"](files, graph, True), ["a", "b", "c"])
        for path in ["Cargo.lock", "crates/a/build.rs", "crates/a/Cargo.toml",
                     "crates/unknown/src/lib.rs", "scripts/gate.sh"]:
            self.assertIsNone(gate["impact"](files | {path}, graph, True))

    def test_real_workspace(self):
        files = {"crates/lucene-search/src/exec/cache.rs"}
        self.assertEqual(gate["plan"]("selected", files, None)[0], "full")
        if not gate["shutil"].which("cargo"):
            self.skipTest("no Cargo on planner host")
        mode, names = gate["plan"]("affected", files, None)
        self.assertEqual(mode, "affected")
        self.assertIn("lucene-search", names)
        self.assertIn("lucene-ffi", names)

    def test_conservative_plans(self):
        for files in (None, set(), {"scripts/coverage.sh"}):
            self.assertEqual(gate["plan"]("fast", files, None)[0], "full")
        with patch.dict(state, output=lambda *args: "{}"):
            self.assertEqual(gate["plan"]("affected", {"crates/a/src/main.rs"}, None)[0], "full")

    def test_no_full_stops_before_execution(self):
        with patch.object(sys, "argv", ["gate", "--no-full"]), \
             patch.dict(state["selector"], changes=lambda *_: {"Cargo.lock"}), \
             patch.dict(state, configure=lambda: None, execute=lambda _: self.fail("started")), \
             contextlib.redirect_stderr(io.StringIO()) as errors:
            with self.assertRaises(SystemExit) as failure:
                gate["main"]()
        self.assertEqual(failure.exception.code, 2)
        self.assertIn("full gate required", errors.getvalue())

    def test_host_only_modes(self):
        for mode in ("selected", "fast", "affected"):
            tier, checks = gate["plan"](mode, {"scripts/gate", "docs/guide.md"}, None)
            self.assertEqual((tier, checks), ("tooling", ["docs", "tooling"]))
        self.assertEqual(gate["plan"]("selected", {"scripts/gate", "Cargo.lock"}, None)[0], "full")

    def test_fallback_before_dispatch(self):
        choose = gate["backend"]
        self.assertEqual(choose("auto", [], False), "native")
        self.assertEqual(choose("auto", ["java"], False), "docker")
        self.assertEqual(choose("docker", [], False), "docker")
        with self.assertRaises(ValueError):
            choose("native", ["cc"], False)
        with self.assertRaises(ValueError):
            choose("auto", ["cc"], True)
        for tier in ("fast", "affected", "full", "perf"):
            wrapped = gate["commands"](tier, ["a"], "docker", [])
            self.assertTrue(all(cmd[0] == "scripts/docker-test.sh" for cmd in wrapped))
        self.assertEqual(gate["commands"]("full", [], "native", []), [["bash", "scripts/gate.sh"]])

    def test_integration_and_baseline(self):
        for backend in ["native", "docker"]:
            cmd = gate["commands"]("fast", ["a"], backend, [], integration=True)[0]
            self.assertIn("--tests", cmd)
            self.assertNotIn("--lib", cmd)
            self.assertIn("--require-baseline", gate["commands"]("perf", [], backend, [])[0])

    def test_lock_respects_other_runner(self):
        with tempfile.TemporaryDirectory() as tmp:
            lock = Path(tmp) / "lock"
            with patch.dict(os.environ, DOCKER_TEST_LOCK=str(lock)):
                with gate["native_lock"]():
                    with self.assertRaises(ValueError):
                        with gate["native_lock"]():
                            self.fail("concurrent job")
                    self.assertTrue((lock / "owner").exists())
                self.assertFalse(lock.exists())

    def test_failed_step_stops_without_retry(self):
        with tempfile.TemporaryDirectory() as tmp, patch.dict(state, REPORTS=Path(tmp)):
            commands = [[sys.executable, "-c", "raise SystemExit(17)"],
                        [sys.executable, "-c", "exit(0)"]]
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(gate["execute"](dict(tier="full", commands=commands, counters=False)), 17)
            record = json.loads(next(Path(tmp).glob("*/result.json")).read_text())
            self.assertEqual(record["status"], "failed")
            self.assertEqual([step["exit"] for step in record["steps"]], [17])

    def test_resume_rejects_changed_tree(self):
        with tempfile.TemporaryDirectory() as tmp, patch.dict(state, REPORTS=Path(tmp)):
            with contextlib.redirect_stdout(io.StringIO()):
                run = dict(tier="fast", commands=[[sys.executable, "-c", "pass"]], counters=False)
                self.assertEqual(gate["execute"](run), 0)
                self.assertEqual(run["status"], "feedback only")
                self.assertEqual(gate["latest"](True), 0)
                with patch.dict(state, snapshot=lambda: {"head": "different"}):
                    with self.assertRaises(ValueError):
                        gate["latest"](True)


if __name__ == "__main__":
    unittest.main()
