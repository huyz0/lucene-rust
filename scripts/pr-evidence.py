#!/usr/bin/env python3
"""A pull request that changes engine code says how it compares with Java (the owner's rule).

The rule: follow Lucene's approach by default; use our own only where it is
measured better; a change must hold at scale and must not slow or break what
else its code reaches. Whether the evidence is good enough is a reviewer's
judgment. What a script can decide is that the evidence is there:

* The body has three sections, as `##` headings: `Java approach`, `Scale`
  and `Other areas`, each with text under it.
* `Java approach` says `follows`, `deviates` or `no Java counterpart`. When it
  says `deviates`, it carries a number: the measurement that makes ours better.
* Every numeric constant the diff adds to production code (`const NAME: <int
  or float> = ...` under `crates/*/src/`, tests excluded) is named in the body,
  so the sweep that brackets it (below, at, above) is written down.
* No table with a `Before` column leaves a cell of that column empty.
* A production file the diff adds x86 SIMD to (an `avx`/`sse`/`f16c`/`bmi`
  target feature, an `_mm*_` intrinsic, `is_x86_feature_detected!`) has an
  aarch64 path in the same file, and the body has a `## ARM` section that
  names NEON and says whether SVE/SVE2 helps (Apple M-series has NEON only;
  Graviton 3 has SVE, Graviton 4 and Google Axion SVE2). Emulation plus
  reasoning is acceptable evidence until real hardware runs it.
* A production line the diff adds with `cfg!(test)` (a value that differs
  between tests and production, so the production one is never tested) or
  `cfg!(debug_assertions)` (a check a release build skips) is explained in the
  body, which names `cfg!(test)` or `debug_assertions`.

It applies when the diff touches production Rust under `crates/*/src/` and the
title's type is not `docs`, `test`, `ci`, `build` or `chore`. A line
`Java-first: n/a (<reason>)` in the body skips the section checks; the
constant and table checks still run.

  pr-evidence.py --check BODY_FILE --title TITLE --diff DIFF_FILE
  pr-evidence.py --simd-inventory [ROOT]   x86 SIMD functions with no aarch64 twin
  pr-evidence.py --self-test
"""
import argparse
import re
import sys

SKIP_TYPES = {"docs", "test", "ci", "build", "chore"}
SECTIONS = {
    "java": re.compile(r"^#{2,4}\s*java\b.*$", re.I | re.M),
    "scale": re.compile(r"^#{2,4}\s*scale\b.*$", re.I | re.M),
    "other": re.compile(r"^#{2,4}\s*other areas?\b.*$", re.I | re.M),
    "arm": re.compile(r"^#{2,4}\s*arm\b.*$", re.I | re.M),
}
HEADING = re.compile(r"^#{1,4}\s", re.M)
STANCE = re.compile(r"\bfollows\b|\bdeviates?\b|\bno java counterpart\b", re.I)
DEVIATES = re.compile(r"\bdeviates?\b", re.I)
NUMBER = re.compile(r"\d")
WAIVER = re.compile(r"^\s*Java-first:\s*n/a\s*\(\s*\S.*\)\s*$", re.I | re.M)
CONST = re.compile(
    r"^\+\s*(?:pub(?:\([\w:]+\))?\s+)?const\s+([A-Z][A-Z0-9_]*)\s*:\s*(?:[ui](?:8|16|32|64|128|size)|f32|f64)\s*=")
FILE = re.compile(r"^\+\+\+ b/(.+)$")
X86_SIMD = re.compile(
    r'target_feature\(enable\s*=\s*"[^"]*\b(?:avx|sse|f16c|bmi|pclmul|vpclmul|gfni|popcnt)'
    r'|\b_mm(?:256|512)?_\w+\(|is_x86_feature_detected!')
ARM_SIMD = re.compile(r'\bneon\b|target_arch\s*=\s*"aarch64"|arch::aarch64|\bsve2?\b|is_aarch64_feature_detected!')
ROOT = None
BUILD_SPLIT = (("cfg!(test)", "cfg!(test)"), ("cfg!(debug_assertions)", "debug_assertions"))


def production(path):
    if not re.match(r"crates/[^/]+/src/.+\.rs$", path):
        return False
    return not re.search(r"(^|/)(tests?|benches)(/|\.rs$)|_tests?\.rs$", path)


def added_constants(diff):
    """Numeric constants and build-dependent switches added to production files, and whether one changed."""
    names, splits, touched, current = [], set(), False, None
    simd = set()
    for line in diff.splitlines():
        m = FILE.match(line)
        if m:
            current = m.group(1)
            touched = touched or production(current)
            continue
        if current and production(current):
            c = CONST.match(line)
            if c:
                names.append(c.group(1))
            if line.startswith("+") and not line.startswith("+++") and X86_SIMD.search(line):
                simd.add(current)
            if line.startswith("+") and not line.startswith("+++"):
                for needle, word in BUILD_SPLIT:
                    if needle in line:
                        splits.add(word)
    return names, sorted(splits), touched, sorted(simd)


def arm_in_file(path):
    """Whether the file, as checked out, has an aarch64 path. Unknown (not on disk) counts as yes."""
    import pathlib
    f = pathlib.Path(ROOT or ".") / path
    if not f.is_file():
        return True
    return bool(ARM_SIMD.search(f.read_text(encoding="utf-8", errors="replace")))


SUFFIX = re.compile(r"_(?:avx512\w*|avx2|avx|sse\d*|f16c|fma|vnni|bw|x86(?:_64)?|neon|aarch64|sve2?|dotprod)$")


def simd_inventory(root):
    """x86 SIMD functions whose base name has no aarch64 twin in the same file."""
    import pathlib
    out = []
    for f in sorted(pathlib.Path(root).glob("crates/*/src/**/*.rs")):
        rel = f.relative_to(root).as_posix()
        if not production(rel):
            continue
        text = f.read_text(encoding="utf-8", errors="replace")
        if not X86_SIMD.search(text):
            continue
        x86, arm = {}, set()
        lines = text.splitlines()
        for i, line in enumerate(lines):
            m = re.search(r'target_feature\(enable\s*=\s*"([^"]+)"', line)
            if not m:
                continue
            for nxt in lines[i + 1:i + 6]:
                fn = re.search(r"\bfn\s+(\w+)", nxt)
                if fn:
                    name = fn.group(1)
                    base = name
                    while SUFFIX.search(base):
                        base = SUFFIX.sub("", base)
                    if re.search(r"neon|sve|dotprod|i8mm|fp16", m.group(1)):
                        arm.add(base)
                    else:
                        x86.setdefault(base, (i + 1, m.group(1)))
                    break
        for base, (line, feats) in sorted(x86.items()):
            if base not in arm:
                out.append(f"{rel}:{line}\t{base}\t{feats}")
        if not x86 and not ARM_SIMD.search(text):
            out.append(f"{rel}\t(intrinsics without target_feature fns)\tno aarch64 path in file")
    return out


def section_text(body, key):
    m = SECTIONS[key].search(body)
    if not m:
        return None
    rest = body[m.end():]
    nxt = HEADING.search(rest)
    return (rest[:nxt.start()] if nxt else rest).strip()


def blank_before_cells(body):
    bad = []
    lines = body.splitlines()
    for i, line in enumerate(lines):
        cells = [c.strip() for c in line.strip().strip("|").split("|")] if line.strip().startswith("|") else []
        cols = [j for j, c in enumerate(cells) if re.fullmatch(r"(?i)\**before\**", c)]
        if not cols:
            continue
        for row in lines[i + 2:]:
            if not row.strip().startswith("|"):
                break
            vals = [c.strip() for c in row.strip().strip("|").split("|")]
            for j in cols:
                if j < len(vals) and not vals[j]:
                    bad.append(f"table row with an empty Before cell: {row.strip()}")
    return bad


def check(body, title, diff):
    problems = []
    kind = re.match(r"\s*(\w+)", title or "")
    names, splits, touched, simd = added_constants(diff)
    if not touched or (kind and kind.group(1).lower() in SKIP_TYPES):
        return problems
    if not WAIVER.search(body):
        for key, label in (("java", "Java approach"), ("scale", "Scale"), ("other", "Other areas")):
            text = section_text(body, key)
            if text is None:
                problems.append(f"missing a '## {label}' section")
            elif not text:
                problems.append(f"'## {label}' section is empty")
        java = section_text(body, "java")
        if java:
            if not STANCE.search(java):
                problems.append("'## Java approach' must say follows, deviates or no Java counterpart")
            elif DEVIATES.search(java) and not NUMBER.search(java):
                problems.append("'## Java approach' deviates but gives no measured number")
    for name in names:
        if not re.search(r"\b" + re.escape(name) + r"\b", body):
            problems.append(f"new constant {name} is not named in the body (say how it was bracketed)")
    for path in simd:
        if not arm_in_file(path):
            problems.append(f"{path} gains x86 SIMD but has no aarch64 path (NEON, SVE/SVE2 where it helps)")
    if simd:
        arm = section_text(body, "arm")
        if arm is None:
            problems.append("the diff adds x86 SIMD; add a '## ARM' section (NEON path, SVE/SVE2 or why not, how checked)")
        elif not re.search(r"(?i)\bneon\b", arm):
            problems.append("'## ARM' section must name the NEON path")
    for word in splits:
        if word not in body:
            problems.append(f"the diff adds {word} to production code; say in the body why the release build may differ")
    problems.extend(blank_before_cells(body))
    return problems


GOOD = """## What
Faster.

| Case | Before | After |
|---|---|---|
| a | 1 ms | 0.5 ms |

## Java approach
Deviates from `ConjunctionDISI`: windows beat leap-frog here, 1.4x on 1M docs.

## Scale
LEAD_RATIO swept at 2, 4, 8, 16, 32, 64 on 1 segment (1M, 10M) and 16 segments with 10% deletes.

## Other areas
Query-mix instruction counts: no query over 0.5%.
"""
SRC_DIFF = "+++ b/crates/lucene-search/src/weight_count.rs\n+const LEAD_RATIO: usize = 16;\n"


def self_test():
    cases = [
        ("complete body passes", GOOD, "perf(search): x", SRC_DIFF, 0),
        ("docs title skips", "", "docs: x", SRC_DIFF, 0),
        ("tests only skip", "", "perf: x", "+++ b/crates/lucene-search/tests/a.rs\n+const N: usize = 3;\n", 0),
        ("unit test file skips", "", "fix: x", "+++ b/crates/lucene-search/src/exec/tests.rs\n+x\n", 0),
        # PR 1039's body shape: numbers but no sections, constant never named.
        ("1039 shape fails", "## What\nThe walk now runs when at least 16x longer.\n\n## Numbers\n| a | b |\n|---|---|\n",
         "perf(search): fix", SRC_DIFF, 4),
        ("missing sections", "## What\nx\n", "fix(search): x", "+++ b/crates/lucene-search/src/a.rs\n+x\n", 3),
        ("empty section", GOOD.replace("Query-mix instruction counts: no query over 0.5%.", ""), "perf: x", SRC_DIFF, 1),
        ("no stance", GOOD.replace("Deviates from", "Compared with"), "perf: x", SRC_DIFF, 1),
        ("deviates without number", GOOD.replace(", 1.4x on 1M docs", ""), "perf: x", SRC_DIFF, 1),
        ("constant unnamed", GOOD.replace("LEAD_RATIO", "the ratio"), "perf: x", SRC_DIFF, 1),
        ("pub(crate) constant", GOOD, "perf: x",
         "+++ b/crates/lucene-search/src/a.rs\n+pub(crate) const SKEW: i64 = 32;\n", 1),
        # PR 1030's body shape: a Before column with blanks.
        ("blank Before cell", GOOD.replace("| a | 1 ms | 0.5 ms |", "| a | 1 ms | 0.5 ms |\n| b |  | 4,200 |"), "perf: x", SRC_DIFF, 1),
        ("cfg test constant", GOOD, "perf: x",
         "+++ b/crates/lucene-search/src/a.rs\n+const LEAD_RATIO: u64 = if cfg!(test) { 2 } else { 16 };\n", 1),
        ("debug-only check", GOOD, "perf: x",
         "+++ b/crates/lucene-index/src/a.rs\n+        if cfg!(debug_assertions) {\n", 1),
        ("debug-only explained", GOOD + "\ndebug_assertions: O(n) re-check, release keeps the O(1) one.\n", "perf: x",
         "+++ b/crates/lucene-index/src/a.rs\n+        if cfg!(debug_assertions) {\n", 0),
        ("x86 simd without ARM section", GOOD, "perf: x",
         "+++ b/crates/nope/src/a.rs\n+#[target_feature(enable = \"avx2\")]\n", 1),
        ("x86 simd with ARM section", GOOD + "\n## ARM\nNEON twin; SVE2 autovectorised, no gain at 128-bit.\n", "perf: x",
         "+++ b/crates/nope/src/a.rs\n+    let v = _mm256_loadu_si256(p);\n", 0),
        ("ARM section without NEON", GOOD + "\n## ARM\nLater.\n", "perf: x",
         "+++ b/crates/nope/src/a.rs\n+    if is_x86_feature_detected!(\"avx2\") {\n", 1),
        ("waiver skips sections", "Java-first: n/a (plumbing only)\nLEAD_RATIO\n", "refactor: x", SRC_DIFF, 0),
        ("waiver needs a reason", "Java-first: n/a ()\nLEAD_RATIO\n", "refactor: x", SRC_DIFF, 3),
    ]
    bad = []
    for name, body, title, diff, want in cases:
        got = check(body, title, diff)
        if len(got) != want:
            bad.append(f"{name}: want {want} problems, got {len(got)}: {got}")
    print("\n".join(bad) if bad else f"pr-evidence: self-test ok ({len(cases)} cases)")
    return 1 if bad else 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--check")
    ap.add_argument("--title", default="")
    ap.add_argument("--diff")
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--simd-inventory", nargs="?", const=".")
    a = ap.parse_args()
    if a.self_test:
        return self_test()
    if a.simd_inventory:
        rows = simd_inventory(a.simd_inventory)
        print("\n".join(rows) if rows else "pr-evidence: every x86 SIMD function has an aarch64 twin")
        return 0
    if not a.check or not a.diff:
        ap.error("--check BODY_FILE and --diff DIFF_FILE are required")
    with open(a.check, encoding="utf-8") as fh:
        body = fh.read()
    with open(a.diff, encoding="utf-8", errors="replace") as fh:
        diff = fh.read()
    problems = check(body, a.title, diff)
    for p in problems:
        print(f"pr-evidence: {p}")
    if problems:
        print("pr-evidence: see .agents/skills/port-workflow/SKILL.md, 'Changing existing code'")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
