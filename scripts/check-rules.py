#!/usr/bin/env python3
"""Every standing rule names what enforces it, and that enforcer runs.

Rules written only as prose are skipped as soon as an agent forgets them. Two
inputs are checked:

* `scripts/rules.tsv`, one row per standing rule (the owner's decisions and
  AGENTS.md's invariants): `id`, `rule`, `source`, `enforcer`, `proof`.
  `enforcer` is one of
    - `script:<path>[ --only=<rule>]`: the file exists, something that runs
      automatically invokes it (`scripts/gate.sh`, `scripts/commit-check.py`,
      `.claude/settings.json`, `.github/workflows/*.yml`, `.githooks/*`), and
      an `--only=` rule name is registered in that script;
    - `lint:<name>`: the lint is set to `deny` or `forbid` in a `Cargo.toml`;
    - `judgment`: no check can decide it. `proof` then says why.
  For `script:` and `lint:` rows, `proof` says how the check was seen to fail.
* Every `.agents/skills/*/SKILL.md` "Enforced by" section: a backticked
  `scripts/...` path there must exist and run automatically, unless its bullet
  says the check is run by hand (`by hand`, `manual`, `Not in the gate`,
  `opt-in`).

Usage: scripts/check-rules.py [ROOT]
"""
import csv
import pathlib
import re
import sys

ROOT = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).resolve().parent.parent)
RUNNERS = ["scripts/gate.sh", "scripts/commit-check.py", ".claude/settings.json"]
RUNNER_GLOBS = [".github/workflows/*.yml", ".githooks/*", "scripts/change-gate.*"]
COLUMNS = ["id", "rule", "source", "enforcer", "proof"]
HAND = re.compile(r"(?i)by hand|manual|not in the gate|opt-in|on demand|install once")
SCRIPT_TOKEN = re.compile(r"`(?:python3 |bash )?(scripts/[\w./-]+)")


DOCSTRING = re.compile(r'"""[\s\S]*?"""')
COMMENT_LINE = re.compile(r"^\s*(#|//).*$", re.M)


def code_only(text):
    """A runner's text without comments and docstrings: naming a script in prose is not running it."""
    return COMMENT_LINE.sub("", DOCSTRING.sub("", text))


def runner_text():
    parts = []
    for rel in RUNNERS:
        p = ROOT / rel
        if p.is_file():
            parts.append(code_only(p.read_text(encoding="utf-8", errors="replace")))
    for glob in RUNNER_GLOBS:
        for p in sorted(ROOT.glob(glob)):
            if p.is_file():
                parts.append(code_only(p.read_text(encoding="utf-8", errors="replace")))
    return "\n".join(parts)


def runs(path, runners):
    name = pathlib.Path(path).name
    return re.search(r"(?<![\w-])" + re.escape(name) + r"(?![\w-])", runners) is not None


def check_rows(problems, runners):
    table = ROOT / "scripts/rules.tsv"
    if not table.is_file():
        problems.append("scripts/rules.tsv: missing")
        return 0
    with open(table, encoding="utf-8", newline="") as fh:
        rows = list(csv.reader(fh, delimiter="\t"))
    if not rows or rows[0] != COLUMNS:
        problems.append(f"scripts/rules.tsv:1: header must be {' '.join(COLUMNS)}")
        return 0
    seen = set()
    cargo = "\n".join(p.read_text(encoding="utf-8") for p in ROOT.glob("**/Cargo.toml") if "target" not in p.parts)
    for n, row in enumerate(rows[1:], 2):
        where = f"scripts/rules.tsv:{n}"
        if len(row) != len(COLUMNS) or not all(c.strip() for c in row):
            problems.append(f"{where}: needs {len(COLUMNS)} non-empty tab-separated fields")
            continue
        rid, _rule, _source, enforcer, _proof = row
        if rid in seen:
            problems.append(f"{where}: duplicate id {rid}")
        seen.add(rid)
        if enforcer == "judgment":
            continue
        kind, _, target = enforcer.partition(":")
        if kind == "script":
            path, _, only = target.partition(" --only=")
            if not (ROOT / path).is_file():
                problems.append(f"{where}: {rid}: enforcer {path} does not exist")
            elif not runs(path, runners):
                problems.append(f"{where}: {rid}: nothing runs {path} (add it to scripts/gate.sh or scripts/commit-check.py)")
            elif only and f'"{only}"' not in (ROOT / path).read_text(encoding="utf-8"):
                problems.append(f"{where}: {rid}: {path} registers no rule named {only}")
        elif kind == "lint":
            if not re.search(r"(?<![\w-])" + re.escape(target) + r'\s*=\s*(?:"(?:deny|forbid)"|\{[^}]*level\s*=\s*"(?:deny|forbid)")', cargo):
                problems.append(f"{where}: {rid}: lint {target} is not set to deny or forbid in any Cargo.toml")
        else:
            problems.append(f"{where}: {rid}: enforcer must be script:<path>, lint:<name> or judgment")
    return len(rows) - 1


def check_skills(problems, runners):
    claims = 0
    for skill in sorted(ROOT.glob(".agents/skills/*/SKILL.md")):
        lines = skill.read_text(encoding="utf-8").splitlines()
        inside = False
        bullet = []
        bullets = []
        for line in lines:
            if line.startswith("## "):
                inside = line.strip() == "## Enforced by"
                continue
            if not inside:
                continue
            if line.lstrip().startswith("- ") or not line.strip():
                if bullet:
                    bullets.append(" ".join(bullet))
                bullet = [line] if line.strip() else []
            else:
                bullet.append(line)
        if bullet:
            bullets.append(" ".join(bullet))
        rel = skill.relative_to(ROOT)
        for text in bullets:
            if HAND.search(text):
                continue
            for path in SCRIPT_TOKEN.findall(text):
                claims += 1
                if not (ROOT / path).exists():
                    problems.append(f"{rel}: Enforced by names {path}, which does not exist")
                elif not runs(path, runners):
                    problems.append(
                        f"{rel}: Enforced by names {path}, which nothing runs automatically; "
                        "wire it into scripts/gate.sh or say the check is run by hand"
                    )
    return claims


def main():
    problems = []
    runners = runner_text()
    rules = check_rows(problems, runners)
    claims = check_skills(problems, runners)
    if problems:
        print("\n".join(problems))
        print(f"check-rules: {len(problems)} problem(s)", file=sys.stderr)
        return 1
    print(f"check-rules: ok ({rules} rules, {claims} skill claims, each enforced or marked judgment)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
