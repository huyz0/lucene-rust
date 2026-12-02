"""Packaging for `lucene_arrow`: the Python module plus the native library it loads.

`pip install` of this directory builds `liblucene_ffi` with the `arrow-sql` feature (cargo and a
checkout of the repository are required) and bundles it into the wheel, so `import lucene_arrow`
needs no environment variables. To skip the build and bundle a library you already have, set
`LUCENE_ARROW_PREBUILT` to its path. There is no published wheel yet.
"""
import os
import shutil
import subprocess
import sys

from setuptools import Distribution, setup
from setuptools.command.bdist_wheel import bdist_wheel
from setuptools.command.build_py import build_py

HERE = os.path.dirname(os.path.abspath(__file__))
NAMES = {"win32": "lucene_ffi.dll", "darwin": "liblucene_ffi.dylib"}
LIB_NAME = NAMES.get(sys.platform, "liblucene_ffi.so")
FEATURES = "crypto,arrow-sql"


def workspace_root():
    d = HERE
    while True:
        manifest = os.path.join(d, "Cargo.toml")
        if os.path.isfile(manifest) and "[workspace]" in open(manifest, encoding="utf-8").read():
            return d
        parent = os.path.dirname(d)
        if parent == d:
            return None
        d = parent


def native_library():
    prebuilt = os.environ.get("LUCENE_ARROW_PREBUILT")
    if prebuilt:
        return prebuilt
    root = workspace_root()
    if root is None:
        sys.exit("lucene-arrow: this directory is not inside a checkout of the repository, so the native "
                 "library cannot be built. Install from a checkout, or set LUCENE_ARROW_PREBUILT to a "
                 "liblucene_ffi built with --features " + FEATURES + ".")
    subprocess.check_call(["cargo", "build", "--release", "-p", "lucene-ffi", "--no-default-features",
                           "--features", FEATURES], cwd=root)
    return os.path.join(os.environ.get("CARGO_TARGET_DIR", os.path.join(root, "target")), "release", LIB_NAME)


class BuildPy(build_py):
    def run(self):
        super().run()
        src = native_library()
        if not os.path.isfile(src):
            sys.exit("lucene-arrow: the native library was not found at " + src)
        dest = os.path.join(self.build_lib, "lucene_arrow_lib")
        os.makedirs(dest, exist_ok=True)
        shutil.copy2(src, os.path.join(dest, LIB_NAME))


class PlatformDistribution(Distribution):
    """Marks the wheel as platform-specific, so its files install into the platform library directory."""

    def has_ext_modules(self):
        return True


class Wheel(bdist_wheel):
    """A wheel that carries a platform library but no CPython extension: `py3-none-<platform>`."""

    def get_tag(self):
        _, _, plat = super().get_tag()
        return "py3", "none", plat


setup(
    py_modules=["lucene_arrow"],
    packages=["lucene_arrow_lib"],
    cmdclass={"build_py": BuildPy, "bdist_wheel": Wheel},
    distclass=PlatformDistribution,
)
