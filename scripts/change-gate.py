"""Select local and PR gates. Only known paths may narrow the full gate."""
import argparse
import json
import re
import subprocess
import sys
from functools import lru_cache
from pathlib import Path
from urllib.parse import unquote


def git(*args):
    return subprocess.check_output(["git", *args])


def paths(*args):
    return {p.decode("utf-8", "surrogateescape") for p in git(*args).split(b"\0") if p}


def changes(staged, base):
    diff = ("diff", "--no-renames", "--name-only", "-z")
    if staged:
        files = paths(*diff, "--cached")
        if files & paths(*diff):
            sys.exit("gate: staged paths also have unstaged edits. Separate them before testing.")
        return files
    if base:
        return paths(*diff, base, "HEAD")
    try:
        branch = git("merge-base", "HEAD", "origin/main").decode().strip()
    except subprocess.CalledProcessError:
        return None
    return (paths(*diff, branch, "HEAD") | paths(*diff, "--cached")
            | paths(*diff) | paths("ls-files", "-z", "--others", "--exclude-standard"))


# Explicit test harnesses only. Shared build inputs and the coverage runner
# must never qualify just because they live under scripts/.
TOOLING = {
    "scripts/gate", "scripts/test-smart-gate.py", "scripts/change-gate.py",
    "scripts/change-gate.sh", "scripts/test-change-gate.py",
    "scripts/bench-compare.sh", "scripts/bench-gate.py", "scripts/test-bench-gate.py",
}


def registration_only(base, staged):
    """Allow the additional smart-gate test, preserving every existing byte."""
    try:
        ref = base or ("HEAD" if staged else git("merge-base", "HEAD", "origin/main").decode().strip())
        old = git("show", ref + ":scripts/gate.sh")
        anchor = b"python3 scripts/test-change-gate.py\n"
        extra = b"python3 scripts/test-smart-gate.py\n"
        new = Path("scripts/gate.sh").read_bytes()
        return (old.count(anchor) == 1 and extra not in old
                and new == old.replace(anchor, anchor + extra))
    except (OSError, subprocess.CalledProcessError):
        return False


def select(files, *, base=None, staged=False):
    if not files:
        return ["full"]
    gates = set()
    for path in files:
        if path in TOOLING or path in {"scripts/gate.sh", ".sdkmanrc"}:
            source = Path(path)
            if not source.is_file() or source.is_symlink():
                return ["full"]
            if path == "scripts/gate.sh" and not registration_only(base, staged):
                return ["full"]
            if path == ".sdkmanrc" and source.read_bytes() != b"java=21.0.13.1+2-tem\ngradle=8.14.3\n":
                return ["full"]
            gates.add("tooling")
        elif path == "AGENTS.md" or re.fullmatch(r"\.agents/skills/[\w-]+/SKILL\.md", path):
            gates.add("skills")
        elif re.fullmatch(r"docs/inventory/lucene-([a-z0-9-]+)\.tsv", path):
            gates.add("inventory:" + Path(path).stem.removeprefix("lucene-"))
        elif path.endswith((".md", ".mdx")) and (
            path.startswith(("docs/", "site/src/")) or "/" not in path
            or Path(path).name == "README.md"
        ):
            gates.add("docs")
        elif match := re.fullmatch(r"crates/(lucene-[a-z0-9-]+)/(?!fuzz/).+", path):
            name = match[1]
            manifest = Path("crates", name, "Cargo.toml")
            if not manifest.is_file() or f'"crates/{name}"' not in workspace_members():
                return ["full"]
            # Package tests alone omit downstream readers and the Java
            # write-path oracle. Every example can be a verifier input.
            if (name in {"lucene-store", "lucene-store-crypto", "lucene-codecs",
                         "lucene-index", "lucene-search", "lucene-replicator",
                         "lucene-test-framework"}
                    or path.endswith("/Cargo.toml") or "/examples/" in path
                    or path.endswith("/standard_tokenizer_corpus.rs")):
                return ["full"]
            gates.add("crate:" + name)
        else:
            return ["full"]
    if "tooling" in gates and gates - {"docs", "skills", "tooling"}:
        return ["full"]
    return sorted(gates)


@lru_cache(maxsize=1)
def workspace_members():
    # Only explicit workspace members qualify. Excluded crates have their own CI.
    manifest = Path("Cargo.toml").read_text(encoding="utf-8")
    members = re.search(r"(?ms)^members\s*=\s*\[(.*?)\]", manifest)
    return members[1] if members else ""


def link_exists(path, target):
    dest = path.parent / unquote(target)
    # site/prepare.js copies only pages selected by the handbook sidebar.
    # Check the source even when a stale generated file is still present.
    site = Path("site/src")
    if path.is_relative_to(site):
        try:
            relative = dest.resolve().relative_to(site.resolve()).as_posix()
        except ValueError:
            return dest.exists()
        match = re.fullmatch(r"(?:reference|contributing/gates)/(.+\.md)", relative)
        if match:
            summary = site / "SUMMARY.md"
            if not summary.is_file() or not (Path("docs") / match[1]).is_file():
                return False
            entry = re.compile(r" *- \[.+\]\(" + re.escape(relative) + r"\)")
            return any(entry.fullmatch(line)
                       for line in summary.read_text(encoding="utf-8").splitlines())
    return dest.exists()


def markdown(path):
    text = path.read_text(encoding="utf-8")
    fence = None
    for number, line in enumerate(text.splitlines(), 1):
        marker = line.lstrip()[:3]
        if fence:
            if marker == fence:
                fence = None
            continue
        if marker in ("~~~", "```"):
            fence = marker
            continue
        if line.startswith(("<<<<<<< ", ">>>>>>> ")):
            sys.exit(f"{path}:{number}: unresolved conflict")
        line = re.sub(r"`[^`]*`", "", line)
        for target in re.findall(r"\]\(([^)#?\s]+)(?:[?#][^)]*)?\)", line):
            if target.startswith("/") or re.match(r"^[\w+.-]+:", target):
                continue
            if not link_exists(path, target):
                sys.exit(f"{path}:{number}: missing {target}")
    return text


def skills():
    root = Path(".agents/skills")
    names = set()
    for path in sorted(root.glob("*/SKILL.md")):
        name = path.parent.name
        names.add(name)
        text = markdown(path)
        lines = text.splitlines()
        if (not 5 <= len(lines) < 100 or lines[:2] != ["---", f"name: {name}"]
                or not lines[2].startswith("description: ") or lines[3] != "---"):
            sys.exit(f"{path}: expected name, description and fewer than 100 lines")
        try:
            description = json.loads(lines[2].split(": ", 1)[1])
        except ValueError:
            sys.exit(f"{path}: expected a double-quoted description")
        if (not isinstance(description, str)
                or not re.fullmatch(r"WHAT: .+\. USE WHEN: .+", description)
                or "## Enforced by" not in lines):
            sys.exit(f"{path}: missing trigger or enforcement section")
    router = markdown(Path("AGENTS.md"))
    if not names or "## Where to look" not in router:
        sys.exit("gate: missing skills or AGENTS.md router")
    table = router.split("## Where to look", 1)[1].split("\n## ", 1)[0]
    if not any(row.startswith("|") for row in table.splitlines()):
        sys.exit("AGENTS.md: missing skill table")
    for row in table.splitlines():
        if row.startswith("|"):
            for name in re.findall(r"`([a-z][a-z0-9-]*)`", row.split("|")[-2]):
                if name not in names:
                    sys.exit(f"AGENTS.md: unknown skill {name}")
    print(f"gate: {len(names)} skills checked")


def main():
    parser = argparse.ArgumentParser()
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--staged", action="store_true")
    mode.add_argument("--base")
    mode.add_argument("--skills", action="store_true")
    parser.add_argument("--docs", action="store_true")
    args = parser.parse_args()
    if args.docs:
        files = changes(args.staged, args.base)
        if files is None:
            sys.exit("gate: cannot determine changed documentation")
        for name in sorted(files):
            path = Path(name)
            if path.suffix in (".md", ".mdx") and path.is_file():
                markdown(path)
        return
    if args.skills:
        skills()
        return
    print(" ".join(select(changes(args.staged, args.base), base=args.base, staged=args.staged)))


if __name__ == "__main__":
    main()
