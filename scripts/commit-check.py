#!/usr/bin/env python3
"""Fast script checks before a commit, as a Claude Code PreToolUse hook.

`.githooks/pre-commit` runs the selected gate but only where someone ran
`scripts/setup-hooks.sh`, which agent sessions on fresh clones never do. This
hook runs on every `git commit` an agent issues, and only the checks that take
a few seconds in total, so a commit never waits on a build:

    rules, user names, file size, wire constants, arithmetic allows,
    Java size, test targets, settings docs, fallbacks, and dev notes on the
    staged files.

As a hook it reads the tool call from stdin and exits 2 with the failures on
stderr, which blocks the call and shows them to the agent. Any command that is
not a `git commit`, and `git commit --no-verify` (or `-n`), pass through
untouched.

The checks read the working tree, not the index, and the hook runs before the
command: in `git add f && git commit`, the dev-notes check sees what was staged
before `f`. The full gate and CI check the commit itself.

    python3 scripts/commit-check.py            # run the checks now
    python3 scripts/commit-check.py --hook     # PreToolUse hook (stdin JSON)
"""
import json
import re
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SEGMENT = re.compile(r"&&|\|\||[;|&\n]")
COMMIT = re.compile(r"(?:^|[;&|(]\s*|\s)git\s+(?:-[cC]\s+\S+\s+)*commit(?![\w-])")
CHECKS = [
    ["scripts/check-rules.py"],
    ["scripts/check-user-names.py"],
    ["scripts/check-file-size.py"],
    ["scripts/check-wire-constants.py"],
    ["scripts/check-arith-allows.py"],
    ["scripts/check-java-size.py"],
    ["scripts/check-test-targets.py"],
    ["scripts/check-settings-docs.py"],
    ["scripts/check-fallbacks.py"],
]


def staged():
    out = subprocess.run(
        ["git", "diff", "--cached", "--name-only", "-z"], cwd=ROOT, capture_output=True, check=False
    ).stdout
    return [p.decode("utf-8", "surrogateescape") for p in out.split(b"\0") if p]


def run(cmd):
    proc = subprocess.run([sys.executable, *cmd], cwd=ROOT, capture_output=True, text=True, check=False)
    return cmd, proc.returncode, (proc.stdout + proc.stderr).strip()


def check():
    started = time.monotonic()
    checks = list(CHECKS)
    files = staged()
    if files:
        checks.append(["scripts/check-dev-notes.py", *files])
    with ThreadPoolExecutor(max_workers=len(checks)) as pool:
        results = list(pool.map(run, checks))
    failed = [(cmd, out) for cmd, code, out in results if code != 0]
    took = time.monotonic() - started
    for cmd, out in failed:
        lines = out.splitlines()
        shown = "\n".join(lines[:20]) + (f"\n... {len(lines) - 20} more lines" if len(lines) > 20 else "")
        print(f"commit-check: {cmd[0]} failed\n{shown}", file=sys.stderr)
    if failed:
        print(
            f"commit-check: {len(failed)} of {len(checks)} fast checks failed in {took:.1f}s. "
            "Fix them, or commit with --no-verify and say why in the PR.",
            file=sys.stderr,
        )
        return 1
    print(f"commit-check: {len(checks)} fast checks passed in {took:.1f}s")
    return 0


def main():
    if "--hook" not in sys.argv:
        return check()
    try:
        command = json.load(sys.stdin).get("tool_input", {}).get("command", "")
    except (ValueError, AttributeError):
        return 0
    commits = [seg for seg in SEGMENT.split(command) if COMMIT.search(" " + seg)]
    if not commits or all(re.search(r"(?:^|\s)(?:--no-verify|-n)(?=\s|$)", seg) for seg in commits):
        return 0
    return 2 if check() else 0


if __name__ == "__main__":
    sys.exit(main())
