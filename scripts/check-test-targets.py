#!/usr/bin/env python3
"""Every integration-test file must be compiled into some test binary.

A crate with `autotests = false` in its Cargo.toml folds its `tests/*.rs`
files into one binary, `tests/integration.rs`, which names each file with
`#[path = "<file>.rs"] mod <file>;`. Cargo no longer discovers those files on
its own, so a new file that is not listed there, and is not its own
`[[test]]` target, would never be built or run. This check fails on such a
file, and on a listed file that no longer exists.

A file stays its own `[[test]]` target only when it needs its own process: a
`#[global_allocator]`, a reading of the whole process's RSS or peak memory,
or process-wide signal handlers.

Run from anywhere: `python3 scripts/check-test-targets.py`.
"""

import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TARGET_PATH = re.compile(r'^\s*path\s*=\s*"tests/([^"/]+)\.rs"', re.M)
MODULE_PATH = re.compile(r'^\s*#\[path\s*=\s*"([^"/]+)\.rs"\]', re.M)


def check_crate(crate_dir):
    """Returns the problems in one crate, as messages."""
    manifest = os.path.join(crate_dir, "Cargo.toml")
    tests = os.path.join(crate_dir, "tests")
    if not os.path.isfile(manifest) or not os.path.isdir(tests):
        return []
    with open(manifest, encoding="utf-8") as f:
        toml = f.read()
    if not re.search(r"^autotests\s*=\s*false", toml, re.M):
        return []
    name = os.path.relpath(crate_dir, ROOT)
    targets = set(TARGET_PATH.findall(toml))
    modules = set()
    problems = []
    combined = os.path.join(tests, "integration.rs")
    if os.path.isfile(combined):
        with open(combined, encoding="utf-8") as f:
            modules = set(MODULE_PATH.findall(f.read()))
    files = {f[:-3] for f in os.listdir(tests) if f.endswith(".rs")}
    for stem in sorted(files - targets - modules):
        problems.append(
            f"{name}/tests/{stem}.rs is in no test binary: add "
            f'`#[path = "{stem}.rs"] mod {stem};` to tests/integration.rs'
        )
    for stem in sorted((targets | modules) - files):
        problems.append(f"{name}: tests/{stem}.rs is listed but does not exist")
    for stem in sorted(targets & modules):
        problems.append(
            f"{name}/tests/{stem}.rs is both its own [[test]] and a module of "
            "tests/integration.rs, so it runs twice"
        )
    return problems


def main():
    crates = os.path.join(ROOT, "crates")
    problems = []
    for entry in sorted(os.listdir(crates)):
        problems.extend(check_crate(os.path.join(crates, entry)))
    for p in problems:
        print(p, file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
