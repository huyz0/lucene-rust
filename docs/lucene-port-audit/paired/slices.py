"""Rebuild slices.tsv from explicit Java/Rust references. Links carry no review credit.

IDs hash the exact area name, independent of ordering, prose edits and coverage.
Only unique path aliases and explicit declaration IDs link. A gap names the
unresolved reference and, for ambiguity, candidate count. Never infer a path
from another hit, file contents, line numbers, history or review dispositions.
"""
import csv
import hashlib
import re
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
FIELDS = ("slice", "area", "paths", "gaps")
GROUP = re.compile(r"([\w/-]+/)\{([^{}]+)\}")
REF = re.compile(r"(?<![\w./-])([A-Za-z_][\w./-]*)(?=\)?:)")
IDS = re.compile(r"\bM\d{5}(?:[-–]M?\d{1,5})?(?:,M?\d{5}(?:[-–]M?\d{1,5})?)*\b")


def rows(path):
    with path.open(encoding="utf-8", newline="") as stream:
        yield from csv.DictReader(stream, delimiter="\t", quoting=csv.QUOTE_NONE)


def aliases(path):
    """Component suffixes, plus ledger conventions such as index/index_writer."""
    stem = path.rsplit(".", 1)[0]
    parts = stem.split("/")
    for i in range(len(parts)):
        yield "/".join(parts[i:])
    if path.startswith("crates/lucene-") and parts[2] == "src":
        yield "/".join([parts[1][7:], *parts[3:]])
    if path.startswith("java/"):
        yield parts[1] + "/" + parts[-1]


def coverage_index(path):
    by_id = {}
    names = defaultdict(set)
    for row in rows(path):
        key, file = row["key"], row["path"]
        if key in by_id or "," in file:
            raise ValueError((key, file))
        by_id[key] = file
    for file in set(by_id.values()):
        language = "Java" if file.startswith("java/") else "Rust"
        for alias in aliases(file):
            names[language, alias].add(file)
    return by_id, names


def expand_ids(group):
    for token in group.replace("M", "").split(","):
        first, _, last = token.replace("–", "-").partition("-")
        end = int(first[:-len(last)] + last) if last else int(first)
        if end < int(first):
            raise ValueError(group)
        for number in range(int(first), end + 1):
            yield f"M{number:05d}"


def references(text, language):
    # In {file:1,3,other:4}, only the second comma starts another reference.
    def expand(match):
        return " ".join(match[1] + part for part in re.split(r",\s*(?=[A-Za-z_])", match[2]))

    text = GROUP.sub(expand, text)
    yield from REF.findall(text)
    for word in text.split():
        word = word.strip("(),;")
        if ":" in word or IDS.fullmatch(word):
            continue
        if language == "Java" and re.fullmatch(r"[A-Z]\w*[A-Z]\w*(?:\.\w+)?", word):
            yield word.split(".")[0]
        elif language == "Rust" and re.fullmatch(r"[a-z_][\w/-]*(?:\.rs)?", word) and word != "subset":
            yield word


def reconcile(row, by_id, names):
    paths, gaps = set(), set()
    # Both columns can cite method IDs from either language, including
    # shortened ranges such as M12342–50. Resolve them independently.
    for text in (row["Java"], row["Rust"]):
        include, _, exclude = text.partition(" except ")
        keys = {k for group in IDS.findall(include) for k in expand_ids(group)}
        for group in IDS.findall(exclude):
            keys.difference_update(expand_ids(group))
        for key in keys:
            if key in by_id:
                paths.add(by_id[key])
            else:
                gaps.add(f"missing:{key}")
    for language in ("Java", "Rust"):
        for ref in references(row[language], language):
            stem = re.sub(r"\.(java|rs)$", "", ref)
            matches = names.get((language, stem), ())
            if len(matches) == 1:
                paths.update(matches)
            elif matches:
                gaps.add(f"{language}:ambiguous:{ref}({len(matches)})")
            else:
                gaps.add(f"{language}:missing:{ref}")
    for language, prefix in (("Java", "java/"), ("Rust", "crates/")):
        if not any(p.startswith(prefix) for p in paths):
            gaps.add(f"{language}:unlinked")
    area = row["area"]
    sid = "s" + hashlib.sha256(area.encode()).hexdigest()[:12]
    return sid, area, ",".join(sorted(paths)), ";".join(sorted(gaps))


def main():
    index = coverage_index(HERE.parents[1] / "coverage.tsv")
    result = [reconcile(row, *index) for row in rows(HERE / "areas.tsv")]
    if not result or len({r[0] for r in result if r[1].strip()}) != len(result):
        raise ValueError("empty ledger, duplicate area or slice ID collision")
    with (HERE / "slices.tsv").open("w", encoding="utf-8", newline="") as output:
        writer = csv.writer(output, delimiter="\t", lineterminator="\n", quoting=csv.QUOTE_NONE)
        writer.writerow(FIELDS)
        writer.writerows(result)
    files = [p for r in result for p in r[2].split(",") if p]
    print(f"{len(result)} slices, {len(files)} links to {len(set(files))} paths, "
          f"{sum(bool(r[3]) for r in result)} slices with gaps. No review credit.")


if __name__ == "__main__":
    main()
