#!/usr/bin/env python3
"""Random text through every analyzer chain, against real Lucene.

The analysis fixture tests (`crates/lucene-analysis/tests/`) hold some two
hundred chains to the tokens Lucene makes of the lines in `fixtures/corpus/`.
This runs the same generators and the same tests over lines made up from a
seed: words of those corpora cut, joined and altered, and characters of every
kind the tokenizers tell apart.

Usage: scripts/analysis-fuzz.py [--seed N] [--lines N] [--jars DIR] [--keep DIR]

Each chain that differs is reported with its first differing row; the row's
second cell is the line's number in the corpus, which --keep saves. Exits 1
when any chain differs. `docs/mechanical-gates.md` says what it covers.
"""
import argparse
import json
import os
import random
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# Generator, its corpus, the test binary and the test that reads its chains.
SUITES = [
    ("GenAnalysisCommon", "analysis-common.txt", "analysis_common_fixtures",
     "chains_match_lucene_token_for_token"),
    ("GenAnalysisLanguages", "analysis-lang.txt", "analysis_lang_fixtures",
     "language_analyzers_match_lucene_token_for_token"),
    ("GenAnalysisClassic", "analysis-classic.txt", "analysis_classic_fixtures",
     "classic_and_wikipedia_chains_match_lucene"),
    ("GenAnalysisCompound", "analysis-compound.txt", "analysis_compound_fixtures",
     "decompounders_match_lucene_token_for_token"),
    ("GenAnalysisSynonym", "analysis-synonym.txt", "analysis_synonym_fixtures",
     "synonym_chains_match_lucene_token_for_token"),
]
# First and last code point of the blocks random characters come from.
BLOCKS = [
    (0x20, 0x7E), (0xA0, 0x17F), (0x300, 0x36F), (0x370, 0x3FF), (0x400, 0x4FF),
    (0x531, 0x586), (0x5D0, 0x5EA), (0x621, 0x65F), (0x6A9, 0x6D3), (0x900, 0x96F),
    (0x980, 0x9B9), (0xB85, 0xBCD), (0xC05, 0xC4D), (0xE01, 0xE4E), (0x1E00, 0x1EFF),
    (0x1F00, 0x1FBC), (0x2000, 0x206F), (0x20A0, 0x20BF), (0x3041, 0x30FF), (0x4E00, 0x4EFF),
    (0xAC00, 0xACFF), (0xFB00, 0xFB06), (0xFF01, 0xFF9F), (0x1F600, 0x1F64F), (0x10400, 0x1044F),
]
GLUE = [" ", " ", " ", " ", "", "-", "_", ".", ",", "'", "’", "/", "@", ":", "\t", "  ", "|", "&",
        "\u200d", "\u00ad", "\u3000", "+", "#"]
MARKUP = ["<b>", "</b>", "&amp;", "&eacute;", "&#233;", "&#x1F600;", "<br/>", "<!-- x -->", "<a href='u'>",
          "&nosuch;", "<", "'''", "[[", "]]", "{{", "}}", "==", "http://a.example/b?c=1#d",
          "me@example.org", "10.6.1", "1,234.5", "3.14e-5", "U.S.A.", "O'Neil's", "l'été", "AT&T"]


def lines(rnd, count, words):
    def scalar():
        first, last = rnd.choice(BLOCKS)
        return chr(rnd.randint(first, last))

    def word():
        kind = rnd.random()
        if kind < 0.15:
            return rnd.choice(MARKUP)
        if kind < 0.3:
            return "".join(scalar() for _ in range(rnd.randint(1, 6)))
        w = rnd.choice(words)
        for _ in range(rnd.choice((0, 0, 1, 2))):
            at = rnd.randrange(len(w) + 1)
            w = rnd.choice((w[:at], w[at:], w[:at] + scalar() + w[at:], w.upper(), w.capitalize(),
                            w + w[:at], w[:at] + rnd.choice(words)[:5])) or "a"
        return w

    made = []
    for _ in range(count):
        # Short lines, so that a line that differs is close to the smallest that does.
        line = "".join(word() + rnd.choice(GLUE) for _ in range(rnd.choice((1, 1, 2, 3, 5, 9))))
        if rnd.random() < 0.004:  # past the tokenizers' buffers
            line = line[:20] * rnd.randint(20, 220)
        made.append(re.sub(r"[\n\r]", " ", line))
    return made


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--lines", type=int, default=1000)
    p.add_argument("--jars", default=str(ROOT / "fixtures/.jars"))
    p.add_argument("--keep")
    args = p.parse_args()

    work = Path(args.keep or tempfile.mkdtemp(prefix="analysis-fuzz-")).resolve()
    corpus, data, classes = work / "corpus", work / "data", work / "classes"
    for made in (corpus, data, classes):
        shutil.rmtree(made, ignore_errors=True)
    data.mkdir(parents=True)
    classes.mkdir()
    shutil.copytree(ROOT / "fixtures/corpus", corpus)
    words = sorted({w for _, name, _, _ in SUITES
                    for w in (corpus / name).read_text(encoding="utf-8").split()})
    for n, (_, name, _, _) in enumerate(SUITES):
        text = lines(random.Random(f"{args.seed}/{n}"), args.lines, words)
        (corpus / name).write_text("\n".join(text) + "\n", encoding="utf-8", newline="")

    cp = subprocess.run(
        ["bash", "-c", "set -euo pipefail; source scripts/lib-lucene-jars.sh; "
         "lucene_classpath lucene-core lucene-analysis-common"],
        cwd=ROOT, env={**os.environ, "JARS": args.jars}, check=True,
        stdout=subprocess.PIPE, text=True).stdout.strip()
    subprocess.run(
        ["javac", "-nowarn", "-cp", cp, "-sourcepath", "fixtures/src", "-d", str(classes),
         *(f"fixtures/src/{s[0]}.java" for s in SUITES)],
        cwd=ROOT, check=True, stderr=subprocess.DEVNULL)
    built = subprocess.run(
        ["cargo", "test", "--quiet", "--no-run", "--message-format=json", "-p", "lucene-analysis",
         *(a for s in SUITES for a in ("--test", s[2]))],
        cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True).stdout
    tests = {}
    for message in map(json.loads, filter(None, built.splitlines())):
        if message.get("executable"):
            tests[message["target"]["name"]] = message["executable"]

    def run(suite):
        generator, _, binary, test = suite
        subprocess.run(
            ["java", "-cp", f"{classes}:{cp}", generator, str(data)], cwd=ROOT, check=True,
            env={**os.environ, "FIXTURES_CORPUS": str(corpus)}, stderr=subprocess.DEVNULL)
        done = subprocess.run(
            [tests[binary], "--exact", test], cwd=ROOT / "crates/lucene-analysis",
            env={**os.environ, "ANALYSIS_FIXTURES": str(work)},
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        if done.returncode == 0 and "1 passed" not in done.stdout:
            raise SystemExit(f"analysis-fuzz: {binary} has no test {test}")
        return suite, done

    failed = 0
    with ThreadPoolExecutor(os.cpu_count()) as pool:
        for (generator, _, _, _), done in pool.map(run, SUITES):
            if done.returncode:
                failed += 1
                print(f"{generator}:\n{done.stdout}")
    print(f"analysis-fuzz: seed {args.seed}, {args.lines} lines, "
          f"{failed} of {len(SUITES)} suites differ from Lucene")
    if not args.keep:
        shutil.rmtree(work)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
