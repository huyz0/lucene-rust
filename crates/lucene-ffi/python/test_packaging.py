"""The package builds a wheel that carries the native library, and an installed copy finds it.

The test bundles a stand-in file for the library (`LUCENE_ARROW_PREBUILT`), so it does not run cargo
and does not load the library: it checks the wheel's contents and tag, and that `import lucene_arrow`
in a fresh virtual environment resolves `library_path()` to the bundled file without any environment
variable. It needs `setuptools>=70.1`, `pyarrow` and `pip>=22.3` in the interpreter that runs it, and no network.

    python3 -m unittest -v test_packaging

Building the real library is `pip install .` from this directory, or
`cargo build --release -p lucene-ffi --no-default-features --features crypto,arrow-sql`.
"""
import glob
import os
import shutil
import subprocess
import sys
import sysconfig
import tempfile
import unittest
import venv
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
LIB_NAME = {"win32": "lucene_ffi.dll", "darwin": "liblucene_ffi.dylib"}.get(sys.platform, "liblucene_ffi.so")


class PackagingTest(unittest.TestCase):
    def test_wheel_bundles_library_and_installed_module_finds_it(self):
        with tempfile.TemporaryDirectory() as tmp:
            src = os.path.join(tmp, "src")
            shutil.copytree(HERE, src, ignore=shutil.ignore_patterns("build", "*.egg-info", "__pycache__", "test_*"))
            stand_in = os.path.join(tmp, LIB_NAME)
            with open(stand_in, "wb") as f:
                f.write(b"not a real library")
            env = dict(os.environ, LUCENE_ARROW_PREBUILT=stand_in)
            env.pop("LUCENE_ARROW_LIB", None)

            wheels = os.path.join(tmp, "wheels")
            subprocess.run([sys.executable, "-m", "pip", "wheel", "--no-deps", "--no-build-isolation",
                            "-w", wheels, src], check=True, env=env, capture_output=True, text=True)
            (wheel,) = glob.glob(os.path.join(wheels, "lucene_arrow-*.whl"))
            self.assertRegex(os.path.basename(wheel), r"-py3-none-(?!any)")
            with zipfile.ZipFile(wheel) as z:
                names = z.namelist()
            self.assertIn("lucene_arrow.py", names)
            self.assertIn("lucene_arrow_lib/" + LIB_NAME, names)

            env_dir = os.path.join(tmp, "venv")
            venv.EnvBuilder(with_pip=False).create(env_dir)
            python = os.path.join(env_dir, "Scripts" if sys.platform == "win32" else "bin", "python")
            subprocess.run([sys.executable, "-m", "pip", "--python", python, "install", "--no-deps",
                            "--no-index", wheel], check=True, capture_output=True, text=True)
            # The fresh environment gets pyarrow from the running interpreter's packages; the wheel
            # itself is only found if it was installed into the fresh environment.
            child = {k: v for k, v in os.environ.items() if k != "LUCENE_ARROW_LIB"}
            child["PYTHONPATH"] = sysconfig.get_paths()["purelib"]
            out = subprocess.run([python, "-c", "import lucene_arrow as la; print(la.library_path())"],
                                 check=True, capture_output=True, text=True, cwd=tmp, env=child)
            found = out.stdout.strip()
            self.assertTrue(os.path.isfile(found), found)
            self.assertIn(os.path.join("lucene_arrow_lib", LIB_NAME), found)
            self.assertTrue(os.path.realpath(found).startswith(os.path.realpath(env_dir)), found)


if __name__ == "__main__":
    unittest.main()
