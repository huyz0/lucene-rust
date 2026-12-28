#!/usr/bin/env python3
"""Shrink noisy command output for agent sessions without losing what decides the next step.

Two ways in:

    scripts/digest.py cargo test -p lucene-util     run a command, keep its full output in a
                                                    log file, print a digest, exit with its code
    scripts/digest.py --hook                        Claude Code PostToolUse hook for Bash: when a
                                                    cargo command succeeded and printed more than
                                                    DIGEST_MIN_BYTES, replace what the agent reads
                                                    with the digest and the log path

The digest is deterministic and line-based. It drops progress lines (Compiling, Checking, ...)
and passing test lines, folds the per-binary `test result:` lines into one total, keeps every
error diagnostic, every failing test's output and every panic in full, and lists each distinct
warning with its location. Lines it does not recognise are kept; past 40 of them it keeps the
first and last 20 and points at the log. Output it does not know how to shrink is left alone.

Set DIGEST=0 in the command (`DIGEST=0 cargo test ...`) to read the raw output.
"""
import hashlib
import json
import os
import re
import shlex
import subprocess
import sys
import tempfile
from pathlib import Path

MIN_BYTES = int(os.environ.get("DIGEST_MIN_BYTES", "2048"))
MAX_WARNINGS = 20
MAX_OTHER = 40

CARGO_SUBCOMMANDS = {"build", "check", "test", "clippy", "nextest", "bench", "doc", "run", "llvm-cov"}

PROGRESS = re.compile(
    r"^\s*(Compiling|Checking|Downloading|Downloaded|Updating|Locking|Adding|Fresh|Running|"
    r"Doc-tests|Blocking|Packaging|Documenting|Installing|Building|Unpacking|Removed|Removing)\b"
)
FINISHED = re.compile(r"^\s*Finished\b")
TEST_OK = re.compile(r"^test .* \.\.\. (ok|ignored)(, .*)?$")
TEST_FAILED = re.compile(r"^test .* \.\.\. FAILED$")
RUNNING_N = re.compile(r"^running \d+ tests?$")
RESULT = re.compile(
    r"^test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out"
)
DIAG_START = re.compile(r"^(error|warning)(\[[A-Za-z0-9_]+\])?: ")
WARNING_TOTAL = re.compile(r"^warning: .* generated \d+ warnings?( \(.*\))?$")
LOCATION = re.compile(r"^\s*--> ")
STDOUT_HEADER = re.compile(r"^---- .* (stdout|stderr) ----$")


def is_cargo(command):
    """True when some simple command in `command` runs a cargo subcommand the digest knows."""
    try:
        words = shlex.split(command, posix=True)
    except ValueError:
        return False
    for i, word in enumerate(words):
        if os.path.basename(word) == "cargo":
            rest = [w for w in words[i + 1:] if not w.startswith("+")]
            rest = [w for w in rest if not w.startswith("-")]
            if rest and rest[0] in CARGO_SUBCOMMANDS:
                return True
    return False


def wants_raw(command):
    return re.search(r"(^|[\s;&|(])DIGEST=0(\s|$)", command) is not None


def digest_cargo(text):
    """Return the digest of cargo output as a string."""
    lines = text.splitlines()
    kept = []
    other = []
    warnings = {}
    totals = [0, 0, 0, 0]  # passed, failed, ignored, binaries
    failed_names = []
    i = 0
    n = len(lines)

    def block(start):
        """Lines of the diagnostic starting at `start`, up to a blank line or the next message."""
        j = start + 1
        while j < n and lines[j].strip() and not DIAG_START.match(lines[j]) and not PROGRESS.match(lines[j]):
            j += 1
        return lines[start:j], j

    while i < n:
        line = lines[i]
        if not line.strip() or PROGRESS.match(line) or TEST_OK.match(line) or RUNNING_N.match(line):
            i += 1
            continue
        if WARNING_TOTAL.match(line) or line.startswith("For more information about this error"):
            i += 1
            continue
        m = RESULT.match(line)
        if m:
            totals[0] += int(m.group(2))
            totals[1] += int(m.group(3))
            totals[2] += int(m.group(4))
            totals[3] += 1
            i += 1
            continue
        if TEST_FAILED.match(line):
            failed_names.append(line)
            i += 1
            continue
        if DIAG_START.match(line):
            body, i = block(i)
            if line.startswith("error"):
                kept.extend(body + [""])
            else:
                loc = next((b.strip() for b in body[1:] if LOCATION.match(b)), "")
                key = (line, loc)
                warnings[key] = warnings.get(key, 0) + 1
            continue
        if STDOUT_HEADER.match(line):
            j = i + 1
            while j < n and not STDOUT_HEADER.match(lines[j]) and lines[j] != "failures:":
                j += 1
            kept.extend(l for l in lines[i:j] if l.strip())
            kept.append("")
            i = j
            continue
        if line == "failures:":
            # Second "failures:" section: the bare list of names. Already captured as FAILED lines.
            j = i + 1
            while j < n and lines[j].startswith("    "):
                j += 1
            i = j
            continue
        if FINISHED.match(line):
            other.append(line.strip())
            i += 1
            continue
        other.append(line)
        i += 1

    out = []
    if warnings:
        out.append(f"{sum(warnings.values())} warnings ({len(warnings)} distinct):")
        for (head, loc), count in list(warnings.items())[:MAX_WARNINGS]:
            suffix = f" (x{count})" if count > 1 else ""
            out.append(f"  {head}{suffix}" + (f"  {loc}" if loc else ""))
        if len(warnings) > MAX_WARNINGS:
            out.append(f"  ... {len(warnings) - MAX_WARNINGS} more distinct warnings in the log")
    out.extend(kept)
    out.extend(failed_names)
    if len(other) > MAX_OTHER:
        half = MAX_OTHER // 2
        out.extend(other[:half])
        out.append(f"... {len(other) - MAX_OTHER} other lines in the log ...")
        out.extend(other[-half:])
    else:
        out.extend(other)
    if totals[3]:
        out.append(
            f"tests: {totals[0]} passed, {totals[1]} failed, {totals[2]} ignored "
            f"({totals[3]} test binaries)"
        )
    while out and not out[-1].strip():
        out.pop()
    return "\n".join(out)


def save_log(text, key):
    base = Path(os.environ.get("DIGEST_LOG_DIR") or Path(tempfile.gettempdir()) / "agent-digest")
    base.mkdir(parents=True, exist_ok=True)
    name = hashlib.sha256(key.encode("utf-8", "surrogateescape")).hexdigest()[:12]
    path = base / f"{name}.log"
    path.write_text(text, encoding="utf-8", errors="surrogateescape")
    return path


def footer(text, path):
    return f"[digest of {len(text.splitlines())} lines, {len(text)} bytes; full output: {path}]"


def run(argv):
    proc = subprocess.run(argv, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    text = proc.stdout.decode("utf-8", "surrogateescape")
    path = save_log(text, " ".join(argv) + str(os.getpid()))
    print(digest_cargo(text) if is_cargo(shlex.join(argv)) else text.rstrip("\n"))
    print(f"exit {proc.returncode}")
    print(footer(text, path))
    return proc.returncode


def hook(stdin):
    try:
        event = json.load(stdin)
    except ValueError:
        return 0
    if event.get("tool_name") != "Bash":
        return 0
    command = (event.get("tool_input") or {}).get("command", "")
    response = event.get("tool_response")
    if not isinstance(response, dict) or response.get("isImage") or response.get("interrupted"):
        return 0
    if wants_raw(command) or not is_cargo(command):
        return 0
    stdout = response.get("stdout") or ""
    stderr = response.get("stderr") or ""
    text = stdout + ("\n" + stderr if stderr else "")
    if len(text) < MIN_BYTES:
        return 0
    short = digest_cargo(text)
    path = save_log(text, event.get("tool_use_id") or command)
    short = (short + "\n" if short else "") + footer(text, path)
    if len(short) >= len(text):
        return 0
    json.dump(
        {
            "hookSpecificOutput": {
                "hookEventName": "PostToolUse",
                "updatedToolOutput": {
                    "stdout": short,
                    "stderr": "",
                    "interrupted": False,
                    "isImage": False,
                },
            }
        },
        sys.stdout,
    )
    return 0


def main(argv):
    if argv[:1] == ["--hook"]:
        return hook(sys.stdin)
    if not argv or argv[0] in {"-h", "--help"}:
        print(__doc__)
        return 0 if argv else 2
    return run(argv)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
