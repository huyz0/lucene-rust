"""Shared validation for the query benchmark, its retries and its baseline."""
import csv
import math


def positive(value):
    number = float(value)
    if not math.isfinite(number) or number <= 0:
        raise ValueError(f"expected a finite positive number, got {value!r}")
    return number


def unique(path, pairs):
    rows = {}
    for key, value in pairs:
        if not key or key.strip() != key or key in rows:
            raise ValueError(f"{path}: invalid or duplicate query ID {key!r}")
        rows[key] = value
    if not rows:
        raise ValueError(f"{path}: no queries")
    return rows


def queries(path):
    with open(path) as f:
        rows = unique(path, ((line.split("\t", 1)[0], line.rstrip("\n") + "\n")
                             for line in f if line.strip() and not line.startswith("#")))
    for key, line in rows.items():
        if len(line.split("\t")) < 3:
            raise ValueError(f"{path}: malformed query {key}")
    return rows


def load_tsv(path, expected):
    with open(path) as f:
        reader = csv.DictReader(f, delimiter="\t")
        if not reader.fieldnames or len(set(reader.fieldnames)) != len(reader.fieldnames):
            raise ValueError(f"{path}: missing or duplicate column names")
        rows = unique(path, ((row["id"], row) for row in reader))
    if rows.keys() != expected.keys():
        raise ValueError(f"{path}: missing {sorted(expected.keys() - rows.keys())}, "
                         f"unexpected {sorted(rows.keys() - expected.keys())}")
    for key, row in rows.items():
        if None in row or None in row.values():
            raise ValueError(f"{path}: malformed row {key}")
    return rows


def runner_results(path, requested, *, java=False):
    rows = load_tsv(path, requested)
    for key, row in rows.items():
        positive(row["qps"])
        # A sub-microsecond sample can round down to zero.
        if any(int(row[p]) < 0 for p in ("p50_us", "p95_us", "p99_us") if p in row):
            raise ValueError(f"{path}: negative latency for {key}")
        hits = int(row["hits"])
        docs = [int(v) for v in row["topset"].split(",")] if row["topset"] else []
        first = int(row["top1doc"])
        if (len(docs) != hits or len(set(docs)) != hits or any(d < 0 for d in docs)
                or not (first in docs if hits else first == -1)):
            raise ValueError(f"{path}: inconsistent hits for {key}")
        # Lucene leaves unscored field-sort scores as NaN. Those rows
        # compare IDs only, never the Rust runner's placeholder score.
        score = float(row["top1score"])
        if java and math.isnan(score) and requested[key].split("\t")[1] in ("sorted", "dv_sort"):
            row["top1score"] = None
        elif not math.isfinite(score):
            raise ValueError(f"{path}: invalid top score for {key}")
    return rows
