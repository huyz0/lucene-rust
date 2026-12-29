#!/usr/bin/env python3
"""Fails when a user-facing name says "rust".

Users see the plugin's setting keys, REST paths, environment variables and
messages, all of which are string literals in the plugin's main Java sources
and resources. Those names say *accelerated*, *standard* or *fallback*, and the
k-NN engine is `extended`. A string literal holding `rust` as its own word or
name part (`lucene_rust.store`, `RUST_`, `rust-engine`) fails. Package and class
names (`org.lucenerust`) are not user-facing and are not string words.

Usage: scripts/check-user-names.py [ROOT]
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).resolve().parent.parent)
SOURCES = [ROOT / "opensearch-plugin/src/main/java", ROOT / "opensearch-plugin/src/main/resources"]
LITERAL = re.compile(r'"((?:[^"\\\n]|\\.)*)"')
WORD = re.compile(r"(?i)(?<![a-z])rust(?![a-z])")
# Literals that are stored bytes, not names a user sees. Changing one breaks
# data already written with it.
EXEMPT = {
    # AES-GCM additional data of wrapped local keys: part of the key file format.
    "lucene-rust local key wrap v1:",
}


def main():
    hits = []
    for top in SOURCES:
        if not top.is_dir():
            continue
        for path in sorted(top.rglob("*")):
            if not path.is_file() or path.suffix not in {".java", ".properties", ".yml", ".yaml", ".json"}:
                continue
            text = path.read_text(encoding="utf-8", errors="replace")
            for n, line in enumerate(text.splitlines(), 1):
                strings = LITERAL.findall(line) if path.suffix == ".java" else [line]
                if any(WORD.search(s) and s not in EXEMPT for s in strings):
                    hits.append(f"{path.relative_to(ROOT)}:{n}: {line.strip()}")
    if hits:
        print("\n".join(hits))
        print(
            f"check-user-names: {len(hits)} user-facing string(s) say rust; "
            "use accelerated/standard/fallback (AGENTS.md, no tech words in user-facing names)",
            file=sys.stderr,
        )
        return 1
    print("check-user-names: ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
