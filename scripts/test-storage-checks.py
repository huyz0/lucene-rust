"""Regression tests for false positives in the compatibility scripts."""
import os
from pathlib import Path
import runpy
import subprocess
import tempfile
import unittest

SCRIPTS = Path(__file__).resolve().parent
validate = runpy.run_path(str(SCRIPTS / "check-op-stream.py"))["validate"]


class StorageChecks(unittest.TestCase):
    def setUp(self):
        # Docker mounts /tmp noexec. A skipped stand-in would invoke real
        # cargo or javac via PATH, so use the executable build directory.
        target = Path(os.environ.get("CARGO_TARGET_DIR", SCRIPTS.parent / "target")).resolve()
        target.mkdir(parents=True, exist_ok=True)
        work = tempfile.TemporaryDirectory(dir=target)
        self.addCleanup(work.cleanup)
        self.work = Path(work.name)

    def test_selector_requires_a_case(self):
        for args in ([], [""], ["VerifyMissing"], ["VerifyFilterCodecs", "--only", "VerifyMissing"]):
            with self.subTest(args=args):
                result = subprocess.run(
                    ["bash", SCRIPTS / "verify-write-path.sh", "--only", *args],
                    cwd=SCRIPTS, capture_output=True,
                )
                self.assertEqual(result.returncode, 2, result.stderr)

    def test_named_test_is_required_even_when_cargo_succeeds(self):
        # Exercise the actual selector and shell pipeline with stand-in tools.
        script = self.work / "verify-write-path.sh"
        script.write_bytes((SCRIPTS / script.name).read_bytes())
        (self.work / "lib-lucene-jars.sh").write_text(
            "LUCENE_VERSION=test\nlucene_classpath() { :; }\nthirdparty_classpath() { :; }\n"
        )
        for name in ("java", "javac", "cargo"):
            tool = self.work / name
            tool.write_text(
                '#!/bin/bash\nif [[ "$1" = test ]]; then echo "$LOG"; exit "$RC"; fi\n'
            )
            tool.chmod(0o755)
            self.assertTrue(os.access(tool, os.X_OK), f"stand-in is not executable: {tool}")
        passed = "test filter_codecs_write_path::java_written_segments ... ok"
        for log, rc, expected in (
            (passed, 0, 0), (passed, 1, 1), (passed + "\nskipped", 0, 1),
            ("test result: ok. 0 passed", 0, 1), ("test renamed ... ok", 0, 1),
            ("test filter_codecs_write_path::java_written_segments ... ignored", 0, 1),
        ):
            with self.subTest(log=log, rc=rc):
                result = subprocess.run(
                    ["bash", script, "--only", "VerifyFilterCodecs"], cwd=SCRIPTS,
                    env=dict(os.environ, PATH=f"{self.work}:{os.environ['PATH']}", LOG=log, RC=str(rc)),
                    capture_output=True,
                )
                self.assertEqual(result.returncode, expected, (result.stdout, result.stderr))

        replica_tests = (
            "test replicator_nrt_fixtures::a_rust_replica_copies_a_point_a_java_primary_published ... ok\n"
            "test replicator_nrt::replicas_follow_the_primary_point_by_point ... ok\n"
            "verified replica plain\nverified replica rust"
        )
        for suffix, expected in (("", 1), ("\nverified replica merged", 0)):
            with self.subTest(suffix=suffix):
                result = subprocess.run(
                    ["bash", script, "--only", "VerifyReplica"], cwd=SCRIPTS,
                    env=dict(os.environ, PATH=f"{self.work}:{os.environ['PATH']}", LOG=replica_tests + suffix, RC="0"),
                    capture_output=True,
                )
                self.assertEqual(result.returncode, expected, (result.stdout, result.stderr))

    def test_semantic_dump(self):
        path = self.work / "0.java.txt"
        queries = [f"term w{i} []" for i in range(10)] + [f"term x{i} []" for i in range(13)]
        queries += [f"phrase w{i} w{j} []" for i in range(10) for j in (0, 3, 6, 9)]
        queries += [f"phrase w{i} x{i} []" for i in range(10)] + ["range pt -20..150 []"]
        doc = "doc 1 ver 1 score 0 cat a pt [1]"
        path.with_suffix(".meta").write_text("0 0 0")
        path.write_text("\n".join(queries))
        validate(path)
        for meta, lines in (
            ("0 0 0", []), ("0 0 0", queries[:-1]), ("1 1 1", queries),
            ("1 2 2", [doc, doc, *queries]), ("1 1", queries), ("1 0 0", queries),
            ("0 0 0", [*queries[:-1], "range pt -20..150 [1]"]),
        ):
            with self.subTest(meta=meta), self.assertRaises(ValueError):
                path.with_suffix(".meta").write_text(meta)
                path.write_text("\n".join(lines))
                validate(path)


class DockerCacheChecks(unittest.TestCase):
    def test_evict_only_detached_managed_targets(self):
        cache = runpy.run_path(str(SCRIPTS / "docker-cache.py"))
        def volume(i, size, links="0", label=cache["LABEL"]):
            return dict(Name=f"lucene-rust-target-{i:012x}", Size=size, Links=links, Labels=label)
        active = volume(1, "3GB")
        rows = [active, volume(2, "500MB"), volume(3, "4GB", "1"),
                volume(4, "5GB", label=""), volume(5, "1.5GB"),
                dict(volume(6, "100GB"), Name="lucene-rust-corpus")]
        total, unused = cache["candidates"](rows, active["Name"], 13 * 10**9)
        self.assertEqual(total, 14 * 10**9)
        self.assertEqual([name for _, name in unused], [rows[4]["Name"], rows[1]["Name"]])
        self.assertFalse(cache["candidates"](rows, active["Name"], total)[1])

    def test_cargo_build_layout(self):
        base = Path(os.environ.get("CARGO_TARGET_DIR", SCRIPTS.parent / "target")).resolve()
        base.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=base) as root:
            target = Path(root)
            # Force pressure on tiny fixtures without allocating gigabytes.
            mock = target / "du"
            mock.write_text("#!/bin/sh\necho 2097152\n")
            mock.chmod(0o755)
            package = target / "debug/build/example"
            for name in ["a" * 16, "b" * 16, "c" * 16, "unrelated"]:
                out = package / name / "out"
                out.mkdir(parents=True)
                if not name.startswith("c"):
                    os.utime(out, (1, 1))
            coverage = target / "llvm-cov-target"
            coverage.mkdir()
            env = dict(os.environ, PATH=f"{target}:{os.environ['PATH']}",
                       CARGO_TARGET_DIR=root, TARGET_MAX_GB="1", PREFLIGHT="1")
            subprocess.run(["bash", SCRIPTS / "preflight.sh", "after-coverage"],
                           env=env, check=True)
            self.assertFalse((package / ("a" * 16)).exists())
            self.assertTrue((package / ("c" * 16)).exists())
            self.assertTrue((package / "unrelated").exists())
            self.assertFalse(coverage.exists())


if __name__ == "__main__":
    unittest.main()
