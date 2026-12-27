#!/usr/bin/env python3
"""Inventory both source trees, reconcile class hints and validate reviewed decisions."""
import argparse
import collections
import csv
import functools
import hashlib
import os
from pathlib import Path
import re
import subprocess as sp
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
DOC = ROOT / "docs/algorithms"
PIN = "e9bf7d4ff571ccd9271c8c7d24943418f5c2ad52"
CATEGORIES = {"exact", "extension", "equivalent", "optimized", "unverified", "inferior", "missing", "divergent"}
FIELDS = "id area status java rust commits java_rule rust_rule rationale validation".split()


def git(root, *args):
    return sp.check_output(["git", "-C", str(root), *args], text=True).strip()


def digest(data):
    return hashlib.sha256(data).hexdigest()


def sources(java):
    # Discover from the filesystem, independently of the hand-maintained class lists.
    for path in sorted((java / "lucene").rglob("*.java")):
        relative = path.relative_to(java / "lucene").as_posix()
        if re.match(r".+?/src/(?:java\d*|generated)/", relative):
            yield "java/" + relative, path
    for path in sorted(ROOT.glob("crates/*/src/**/*.rs")):
        yield path.relative_to(ROOT).as_posix(), path


def hints():
    details = {}
    by_class = {}
    reverse = collections.defaultdict(set)
    for path in sorted((DOC.parent / "inventory").glob("lucene-*.tsv")):
        module = path.stem.removeprefix("lucene-")
        for line in path.read_text().splitlines():
            if not line or line.startswith("#"):
                continue
            name, status, detail = line.split("\t", 2)
            key = module + ":" + name
            if key in by_class:
                raise ValueError(f"duplicate class hint: {key}")
            if status not in {"ported", "not-supported", "not-needed"} or not detail.strip():
                raise ValueError(f"invalid class hint or missing rationale: {key}")
            target = detail.partition(" -- ")[0].split("::")[0]
            if not target.startswith("crates/"):
                target = ""
            details[key] = (path, detail)
            by_class[key] = (status, target)
            if target:
                reverse[target].add(key)
    return by_class, reverse, details


@functools.lru_cache(None)
def inventory_history(path):
    # Attribute the reason itself, which can change independently of the port.
    # Use the working tree so uncommitted edits don't inherit old line numbers.
    result = {}
    if not path.is_relative_to(ROOT) or not git(ROOT, "ls-files", "--", str(path.relative_to(ROOT))):
        return result
    lines = git(ROOT, "blame", "--line-porcelain", "--", str(path.relative_to(ROOT)))
    revision = ""
    for line in lines.splitlines():
        if re.match(r"^[a-f0-9]{40} ", line):
            revision = line[:40] if line[:40].strip("0") else "UNCOMMITTED"
        elif line.startswith("\t"):
            result[line[1:].split("\t", 1)[0]] = revision
    return result


# Hints only. A Java API can require an exception and a historical comment
# can outlive a later port. Never manufacture a missing decision from text.
SIGNAL = re.compile(
    r"\b(?:not (?:yet )?(?:ported|implemented|supported)|unported|"
    r"deliberately omit\w*|unsupportedoperation\w*|FieldExistsUnsupported)\b"
    r"|\b(?:todo|unimplemented)!\s*\(|\bError::Unsupported\b",
    re.I,
)


def omission_signals(files, out):
    with (out / "omission-signals.tsv").open("w", newline="") as stream:
        writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
        writer.writerow(["path", "line", "evidence"])
        for key, path in sorted(files.items()):
            if key.startswith("crates/"):
                for line, text in enumerate(path.read_text().splitlines(), 1):
                    if SIGNAL.search(text):
                        writer.writerow([key, line, text.strip().replace("\t", " ")])


def port_gaps(classes, by_class, details, ledger, out):
    gaps = []
    for key, path, line in sorted(classes):
        status = by_class.get(key, ("no-class-hint", ""))[0]
        if status == "ported":
            continue
        if key in details:
            inventory, reason = details[key]
            revision = inventory_history(inventory).get(key.split(":", 1)[1], "UNKNOWN")
            source = inventory.name
        else:
            reason = "No inventory entry. Port status and rationale unknown."
            revision = source = "-"
        gaps.append((key, status, path, line, source, revision, reason))
    write_tsv(out / "port-gaps.tsv", "class status java line inventory reason_commit reason", gaps)
    write_tsv(out / "extensions.tsv", " ".join(FIELDS),
              ([row[k] for k in FIELDS] for row in ledger if row["status"] == "extension"))
    issues = [row for row in ledger if row["status"] in {"missing", "divergent", "unverified", "inferior"}]
    write_tsv(out / "algorithm-gaps.tsv", " ".join(FIELDS),
              ([row[k] for k in FIELDS] for row in issues))
    counts = collections.Counter(row[1] for row in gaps)
    print(f"See {out}/port-gaps.tsv for reasons and revisions, algorithm-gaps.tsv for decisions, omission-signals.tsv for leads.")
    print("Class inventory:", dict(counts), f"algorithm_followups={len(issues)}")
    for key, status, _, _, _, rev, reason in gaps:
        if status == "not-supported":
            print(f"{key} [{rev[:9]}] {reason}")
    for row in issues:
        if row["status"] == "missing":
            print(f"Missing {row['id']}: {row['rust_rule']} {row['rationale']}")


def java_key(path):
    module, file = path[5:].split("/src/", 1)
    return module.replace("/", "-") + ":" + file.split("/", 1)[1].removeprefix(
        "org/apache/lucene/").removesuffix(".java")


def index(files, binary):
    paths = {str(path): key for key, path in files.items()}
    if any("\n" in p or "\t" in p for p in paths):
        raise ValueError("source path contains a tab or newline")
    # Streaming via a temporary input file avoids pipe deadlocks on large trees.
    with tempfile.TemporaryFile("w+") as listing:
        listing.writelines(p + "\n" for p in paths)
        listing.seek(0)
        with sp.Popen([binary], stdin=listing, stdout=sp.PIPE, text=True) as proc:
            for line in proc.stdout:
                tag, *args = line.rstrip("\n").split("\t")
                if tag == "file":
                    path, errors = args
                    key = paths[path]
                    yield key, tag, errors, 0, 0, 0, 0
                else:
                    symbol, *numbers = args
                    yield key, tag, symbol, *map(int, numbers)
            if proc.wait():
                raise ValueError("source parser failed")


def rows(path):
    with path.open(newline="") as f:
        reader = csv.DictReader(f, delimiter="\t", quoting=csv.QUOTE_NONE)
        if reader.fieldnames != FIELDS:
            raise ValueError(f"{path}: unexpected columns, expected {FIELDS}")
        seen = set()
        for n, row in enumerate(reader, 2):
            if None in row or not all(v and v.strip() for v in row.values()):
                raise ValueError(f"{path}:{n}: malformed or empty cell")
            if row["id"] in seen or row["status"] not in CATEGORIES:
                raise ValueError(f"{path}:{n}: duplicate id or invalid classification")
            seen.add(row["id"])
            yield row
        if not seen:
            raise ValueError("empty review ledger")


@functools.lru_cache(None)
def touched_source(rev, paths):
    git(ROOT, "merge-base", "--is-ancestor", rev, "HEAD")
    direct = git(ROOT, "diff-tree", "--root", "--no-commit-id", "--name-only", "-r", rev, "--", *paths)
    if direct:
        return direct
    # Earlier ports lived in lucene-search before per-module crate splits.
    full = git(ROOT, "rev-parse", rev)
    return next((p for p in paths if full in file_history(p)), "")


@functools.lru_cache(None)
def file_history(path):
    return set(git(ROOT, "log", "--follow", "--format=%H", "--", path).splitlines())


def history(row, paths):
    for rev in row["commits"].split(","):
        if not re.fullmatch("[0-9a-f]{9,40}", rev):
            raise ValueError(f"{row['id']}: invalid revision {rev}")
        if not touched_source(rev, tuple(sorted(paths))):
            raise ValueError(f"{row['id']}: {rev} did not touch a cited Rust source")


def resolve(ref, symbols):
    path, sep, name = ref.partition("#")
    if not sep or not name:
        raise ValueError(f"expected file#symbol, got {ref}")
    name, _, line = name.partition("@")
    matches = [item for item in symbols.get((path, name), []) if not line or str(item[0]) == line]
    if len(matches) != 1:
        raise ValueError(f"{ref}: found {len(matches)} declarations, require one (use @line for overloads)")
    return path, matches[0]


def review(ledger, symbols, check_history):
    reviewed = collections.defaultdict(list)
    for row in ledger:
        paths = set()
        for language, prefix in (("java", "java/"), ("rust", "crates/")):
            for ref in row[language].split(";"):
                if not ref.startswith(prefix):
                    raise ValueError(f"{row['id']}: wrong language for {ref}")
                path, (line, end, symbol) = resolve(ref, symbols)
                reviewed[path, line, symbol].append(row["id"])
                if language == "rust":
                    paths.add(path)
        if check_history:
            history(row, paths)
    return reviewed


def write_tsv(path, header, records):
    with path.open("w", newline="") as f:
        writer = csv.writer(f, delimiter="\t", lineterminator="\n")
        writer.writerow(header.split())
        writer.writerows(records)


SEARCH = "crates/lucene-search/src/"
# Keep the expected families independent of the ledger. Removing every row
# for one family must still fail, even during a snapshot refresh.
ROUTE_ENUMS = frozenset("""
collector.rs#ScoreMode
collector.rs#TotalHitsRelation
directory_reader.rs#ExistsDocs
doc_value_query.rs#FieldExistsSource
doc_value_query.rs#IndexOrDocValuesPlan
document/dense_bulk.rs#Step
document/distance_feature.rs#Candidates
document/distance_feature.rs#Values
document/doc_values_queries.rs#NumericColumn
document/doc_values_queries.rs#OrdsColumn
document/doc_values_queries.rs#RangeSource
document/feature.rs#FeatureFunction
document/geo/distance_feature.rs#Candidates
document/geo/doc_values.rs#DvState
document/geo/mod.rs#QueryRelation
document/geo/point_queries.rs#Walk
drill_sideways_scorer.rs#Strategy
exec/asserting.rs#State
exec/build.rs#Child
exec/build.rs#PhraseForm
exec/build.rs#TermForm
exec/bulk.rs#Bulk
exec/cache.rs#CacheResult
exec/cache.rs#CachedSet
exec/cache.rs#SortColumn
exec/disjunction.rs#Combine
exec/extended.rs#BulkRewrite
exec/extended.rs#Norms
exec/extended.rs#Supplier
exec/extended/fusion.rs#Rewritten
exec/mod.rs#Mode
exec/profile.rs#Kind
exec/query_join.rs#GlobalAccept
exec/query_join.rs#OrdinalMatch
exec/ranges.rs#BlockMatch
exec/ranges.rs#Column
exec/ranges.rs#RangeDocs
exec/ranges.rs#Values
exec/ranges.rs#doc_values_rewrite
exec/sort_prefix.rs#Bound
exec/sort_prefix.rs#Column
exec/span.rs#Compiled
exec/span.rs#LeafPositions
exec/spans.rs#ScorerSpans
extended_query.rs#BlendedRewrite
extended_query.rs#ExtendedQuery
extended_query.rs#MultiTermSource
extended_query.rs#RewriteMethod
extended_query.rs#SubstringKind
function/valuesource/vectors.rs#Kind
function/valuesource/vectors.rs#VectorsOf
intervals/mod.rs#IntervalFilterKind
intervals/mod.rs#IntervalScoreFunction
intervals/mod.rs#IntervalsSource
intervals/mod.rs#MultiTermPattern
join/query.rs#ScoreMode
join/query_time.rs#NumericType
knn_search.rs#KnnLeafKind
knn_search.rs#KnnTarget
ordinal_map.rs#SegmentSource
query.rs#Clause
query.rs#SpanQuery
rescorer.rs#QueryRescoreMode
similarities.rs#AfterEffect
similarities.rs#AxiomaticVariant
similarities.rs#BasicModel
similarities.rs#CollectionModel
similarities.rs#Distribution
similarities.rs#Independence
similarities.rs#Lambda
similarities.rs#Normalization
spans/mod.rs#BoxSpans
spans/mod.rs#SpanNode
spans/payloads.rs#MatchOperation
spans/payloads.rs#PayloadDecoder
spans/payloads.rs#PayloadFunction
spans/payloads.rs#PayloadType
terminate.rs#LeafCount
top_docs.rs#TieBreaker
top_field.rs#Iter
top_field.rs#LeafKey
top_field.rs#Selector
top_field.rs#SortType
top_field/collapse.rs#CollapseKind
top_field/collapse.rs#CollapseValue
top_field/collapse.rs#Key
top_field/collapse.rs#Selector
top_field/newest_n.rs#CellKind
top_field/newest_n.rs#Source
values_source.rs#ScoreFunction
vector_query.rs#AcceptOrds
vector_query.rs#Diversify
vector_query.rs#FilteredWalk
vector_query.rs#GraphReader
vector_query.rs#LeafGraph
vector_query.rs#Target
weight_count.rs#count_boolean
weight_count.rs#dense_boolean
""".split())


# Every new search or vector family needs a route unless explicitly excluded.
NON_ROUTES = {
    "derived_source.rs#Content": "source reconstruction",
    "directory_reader.rs#Error": "error reporting",
    "exec/tests.rs#Node": "test fixture",
    "exec/tests.rs#asserting_dyn_collector_preserves_all_optional_collector_hooks": "test fixture",
    "lib.rs#Error": "error reporting",
    "reference_manager.rs#ManagedSource": "reader lifecycle",
    "simpletext_transcode.rs#Column": "index transcoding",
    "test_support.rs#BrokenKind": "test fixture",
    "test_support.rs#TestKind": "test fixture",
    "top_field.rs#SortError": "error reporting",
    "crates/lucene-codecs/src/vectors.rs#MergeSourceValues": "merge input",
    "crates/lucene-ivf/src/merge.rs#MergeClustering": "merge policy",
    "crates/lucene-sparse/src/writer.rs#SparseBuilder": "index construction",
}
VECTOR_CRATES = ("crates/lucene-ivf/", "crates/lucene-disk-hnsw/", "crates/lucene-sparse/",
                 "crates/lucene-faiss/", "crates/lucene-vector-quant/")


def vector_source(path):
    if path.startswith(VECTOR_CRATES):
        return True
    if not path.startswith("crates/lucene-codecs/src/"):
        return False
    return ("term_vector" not in path and
            any(part in path for part in ("vector", "hnsw", "buffer_lists")))


def exclusion(key):
    family = key.split("::", 1)[0]
    if family.startswith("query_parser.rs#"):
        return "query syntax before execution"
    if family.startswith("crates/") and family.endswith("#Error"):
        return "vector error reporting"
    return NON_ROUTES.get(family)


def entry_point(path, symbol):
    if path.startswith("java/"):
        if symbol.endswith(("::createWeight", "Query::rewrite")):
            return True
        if not path.startswith("java/benchmark-jmh/"):
            if symbol.endswith(("::searchNearestVectors", "::rescore", "::searchAfter")):
                return True
            if symbol.endswith(("::search", "::searchLeaf")) and (
                "VectorReader" in symbol or "KnnVectorsReader" in symbol or
                Path(path).stem in {"IndexSearcher", "DrillSideways", "FacetsCollectorManager",
                                    "GroupingSearch", "MemoryIndex", "QueryIndex", "ReadonlyQueryIndex",
                                    "WritableQueryIndex", "AssertingIndexSearcher", "ScorerIndexSearcher",
                                    "ShardSearchingTestBase", "SortingCodecReader"}
            ):
                return True
            if any(part in Path(path).stem for part in ("Vector", "Knn", "Hnsw")) and symbol.endswith(
                ("::search", "::searchLevel", "::approximateSearch", "::exactSearch", "::searchLeaf")
            ):
                return True
        # The codecs also have vector writer suppliers with the same name.
        if path.startswith("java/benchmark-jmh/") or "/codecs/" in path:
            return False
        if symbol.endswith(("::bulkScorer", "::scorerSupplier")):
            return True
        return symbol.endswith("::count") and path.endswith(
            ("Query.java", "Weight.java", "/IndexSearcher.java", "/LRUQueryCache.java")
        )
    if path == "crates/lucene-grouping/src/search.rs":
        return symbol.split("::")[-1] in {"search", "search_blocks"}
    # The search crate also contains an ordered-set binary search and test
    # fixtures. Keep the actual test-framework scorer wrappers in scope.
    file = Path(path).stem
    if file in ("tests", "tree_set") or file.endswith("_tests") or "/tests/" in path:
        return False
    name = symbol.split("::")[-1]
    if path.startswith(("crates/lucene-facet/", "crates/lucene-test-framework/src/search/",
                        "crates/lucene-engine/src/reader_search.", "crates/lucene-engine/src/knn.")):
        if name.startswith("search_") or name in {"search", "rescore_hits", "count_segment", "count_terminates_blobs"}:
            return True
    if path.startswith(("crates/lucene-misc/", "crates/lucene-sandbox/", "crates/lucene-suggest/",
                        "crates/lucene-expressions/", "crates/lucene-queryparser/")):
        if name in {"search", "create_weight", "rescore", "top_docs"}:
            return True
    if path == "crates/lucene-monitor/src/index.rs" and name in {"select", "select_debug", "match_batch"}:
        return True
    if name in {"score_leaf", "score_leaf_filtered"}:
        return True
    if vector_source(path) and (name.startswith("search_") or name in {"search", "range_search", "scan", "rerank"}):
        return True
    if not path.startswith(SEARCH):
        return False
    return (
        name.startswith("search_")
        or name in {"segment_matches", "segment_match_read", "segment_matches_scoring", "bulk_scorer", "search", "rescore", "rewrite", "top_docs"}
        or symbol in {"nearest", "WindowedDisjunction::new"}
        or (name == "count" and symbol.split("<", 1)[0].split("::", 1)[0] == "IndexSearcher")
    )


def check_routes(variants, methods, ledger, reviewed, out):
    families = {key.split("::", 1)[0] for key in variants}
    missing = ROUTE_ENUMS - families
    if missing:
        raise ValueError(f"missing route enums: {sorted(missing)}")
    expected = {}
    other = []
    for key, line in variants.items():
        if not exclusion(key):
            expected[key] = line
        else:
            other.append((key, line, exclusion(key)))
    write_tsv(out / "other-enums.tsv", "variant line reason", sorted(other))
    variant_count = len(expected)
    for path, line, _, symbol in methods:
        if entry_point(path, symbol):
            key = f"{path}#{symbol}@{line}"
            if key in expected:
                raise ValueError(f"ambiguous route: {key}")
            expected[key] = line

    status = {row["id"]: row["status"] for row in ledger}
    links = {}
    with (DOC / "routes.tsv").open() as src:
        if src.readline().rstrip("\n") != "route\tdecisions":
            raise ValueError("unexpected route header")
        for raw in src:
            key, ids = raw.rstrip("\n").split("\t")
            if key in links:
                raise ValueError(f"duplicate route: {key}")
            decisions = ids.split(",")
            if len(set(decisions)) != len(decisions) or not set(decisions) <= status.keys():
                raise ValueError(f"invalid route decisions: {key} -> {ids}")
            links[key] = decisions
    write_tsv(out / "routes.tsv", "route line decisions classifications",
              ((key, line, ",".join(links.get(key, [])) or "OPEN",
                ",".join(status[d] for d in links.get(key, [])))
               for key, line in sorted(expected.items())))
    if expected.keys() != links.keys():
        raise ValueError(f"unlinked routes: {sorted(expected.keys() - links.keys())}, "
                         f"stale routes: {sorted(links.keys() - expected.keys())}")
    # A global route link cannot substitute for a decision on the very
    # method cited as its evidence. Keep indirect dispatch links as well.
    for (path, line, symbol), ids in reviewed.items():
        key = f"{path}#{symbol}@{line}"
        if key in links:
            omitted = set(ids) - set(links[key])
            if omitted:
                raise ValueError(f"route {key} omits anchored decisions: {sorted(omitted)}")
    linked = {decision for decisions in links.values() for decision in decisions}
    uncovered = status.keys() - linked
    if uncovered:
        raise ValueError(f"decisions without route links: {sorted(uncovered)}")
    java = sum(key.startswith("java/") for key in expected)
    rust = len(expected) - java - variant_count
    print(f"routes={len(expected)} java_methods={java} rust_methods={rust} "
          f"rust_variants={len(expected) - java - rust} other_enum_variants={len(other)}")


def module(path):
    if path.startswith("java/"):
        return "java/" + path[5:].split("/src/", 1)[0]
    return path.split("/src/", 1)[0]


def snapshot(files):
    # Compact per-module drift guard. Include relative paths and bytes, so
    # additions, removals, renames and changes outside method bodies count.
    modules = collections.defaultdict(list)
    for name, path in sorted(files.items()):
        modules[module(name)].append(name + "\t" + digest(path.read_bytes()) + "\n")
    return {name: f"{len(lines)}\t{digest(''.join(lines).encode())}" for name, lines in modules.items()}


def compare_snapshot(expected, current):
    return sorted(k for k in current.keys() | expected.keys() if current.get(k) != expected.get(k))


def scan(files, binary, out, args):
    by_class, reverse, details = hints()
    symbols = collections.defaultdict(list)
    stats = collections.defaultdict(collections.Counter)
    errors = []
    spans = {}
    methods = []
    syntax = collections.defaultdict(hashlib.sha256)
    classes = []
    variants = {}
    # Do not hold a body, its syntax tree, or every branch in memory.
    with (out / "syntax.tsv").open("w", newline="") as report:
        writer = csv.writer(report, delimiter="\t", lineterminator="\n")
        writer.writerow(["path", "line", "end", "kind", "owner_and_name", "start_byte", "end_byte"])
        for path, tag, name, line, end, start, stop in index(files, binary):
            stats[path][tag] += 1
            syntax[module(path)].update(f"{path}\t{tag}\t{name}\t{line}\t{end}\t{start}\t{stop}\n".encode())
            if tag == "file":
                if name == "true":
                    errors.append(path)
                continue
            writer.writerow([path, line, end, tag, name, start, stop])
            if tag == "variant" and (path.startswith(SEARCH) or vector_source(path)):
                key = path.removeprefix(SEARCH) + "#" + name
                if key in variants:
                    raise ValueError(f"duplicate variant: {key}")
                variants[key] = line
            if tag == "method":
                methods.append((path, line, end, name))
            if tag == "type" and path.startswith("java/") and "::" not in name:
                key = java_key(path).removesuffix(Path(path).stem) + name
                classes.append((key, path, line))
            if tag in ("method", "field", "type"):
                symbols[path, name].append((line, end, name))
                spans[path, line, name] = (start, stop)
    if set(files) != set(stats) or any(v["file"] != 1 for v in stats.values()):
        raise ValueError("parser omitted or duplicated input files")
    write_tsv(out / "parse-errors.tsv", "path", [(p,) for p in errors])
    snapshot_now = {k: v + "\t" + syntax[k].hexdigest() for k, v in snapshot(files).items()}
    write_tsv(out / "files.tsv", "path types methods branches lambdas macros filename_hint candidate",
              ((p, c["type"], c["method"], c["branch"], c["lambda"], c["macro"],
                *(by_class.get(java_key(p), ("no-class-hint", "")) if p.startswith("java/")
                  else ("reverse", ";".join(sorted(reverse[p])))))
               for p, c in stats.items()))
    present = {key for key, _, _ in classes}
    write_tsv(out / "classes.tsv", "class path line status candidate",
              ((key, p, line, *by_class.get(key, ("no-class-hint", "")))
               for key, p, line in sorted(classes)))
    write_tsv(out / "class-gaps.tsv", "class status candidate",
              ((key, *by_class[key]) for key in sorted(by_class.keys() - present)))
    if errors:
        raise ValueError(f"{len(errors)} files with parser errors, inspect {out}/parse-errors.tsv and syntax.tsv")
    if by_class.keys() - present:
        raise ValueError(f"class hints without a declaration, inspect {out}/class-gaps.tsv")
    ledger = list(rows(DOC / "search.tsv"))
    if args.require_resolved:
        pending = [r["id"] for r in ledger if r["status"] == "unverified"]
        if pending:
            raise ValueError(f"unverified comparisons: {pending}")
    reviewed = review(ledger, symbols, True)
    omission_signals(files, out)
    port_gaps(classes, by_class, details, ledger, out)
    check_routes(variants, methods, ledger, reviewed, out)
    entries = ["anchor\tsha256\tdecisions\n"]
    for (path, line, name), ids in sorted(reviewed.items()):
        start, stop = spans[path, line, name]
        entries.append(f"{path}#{name}@{line}\t{digest(files[path].read_bytes()[start:stop])}\t{','.join(ids)}\n")
    fingerprints = "".join(entries)
    (out / "anchors.tsv").write_text(fingerprints)
    write_tsv(out / "methods.tsv", "path line end symbol decisions",
              ((p, line, end, name, ",".join(reviewed.get((p, line, name), [])) or "OPEN")
               for p, line, end, name in methods))
    totals = collections.defaultdict(collections.Counter)
    for p, c in stats.items():
        totals[module(p)].update(c)
    for p, line, _, name in methods:
        totals[module(p)]["anchored" if (p, line, name) in reviewed else "open"] += 1
    cols = "file type method branch lambda macro anchored open".split()
    write_tsv(out / "summary.tsv", "module " + " ".join(cols),
              ((key, *(c[k] for k in cols)) for key, c in sorted(totals.items())))
    counts = sum(totals.values(), collections.Counter())
    print(" ".join(f"{k}={counts[k]}" for k in cols), f"decisions={len(ledger)}")
    print("Anchors describe individual decisions, never whole-method parity.")
    write_tsv(out / "sources.tsv", "module files source_sha256 syntax_sha256",
              ((k, *v.split("\t")) for k, v in sorted(snapshot_now.items())))
    pin = DOC / "sources.tsv"
    anchors = DOC / "anchors.tsv"
    if args.accept_review:
        anchors.write_text(fingerprints)
    if anchors.read_text() != fingerprints:
        raise ValueError("reviewed anchors changed, inspect the diff against " + str(out / "anchors.tsv"))
    if args.refresh:
        pin.write_bytes((out / "sources.tsv").read_bytes())
    expected = dict(line.split("\t", 1) for line in pin.read_text().splitlines()[1:])
    drift = compare_snapshot(expected, snapshot_now)
    if drift:
        raise ValueError("source changes require review: " + ", ".join(drift))
    if args.strict and (counts["open"] or any(row["status"] in ("unverified", "missing", "divergent") for row in ledger)):
        raise ValueError(f"{counts['open']} methods without a reviewed decision (strict also rejects unverified, divergent or missing rows), see {out}/methods.tsv")


def main():
    arg = argparse.ArgumentParser(description=__doc__)
    arg.add_argument("--java", type=Path, default=Path(os.environ.get("LUCENE_JAVA_SRC", ROOT / "target/lucene-10.6.1")))
    arg.add_argument("--out", type=Path, default=ROOT / "target/algorithm-inventory")
    arg.add_argument("--require-resolved", action="store_true", help="reject unverified ledger comparisons")
    arg.add_argument("--strict", action="store_true", help="fail on any unresolved method")
    arg.add_argument("--refresh", action="store_true", help="update the source snapshot, never the review ledger")
    arg.add_argument("--accept-review", action="store_true", help="record manually reviewed anchor fingerprints")
    args = arg.parse_args()
    java = args.java.resolve()
    if git(java, "rev-parse", "HEAD") != PIN:
        raise ValueError(f"expected Lucene 10.6.1 at {PIN}")
    if git(java, "status", "--porcelain", "--", "lucene"):
        raise ValueError("Java checkout is modified")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    if out == DOC.resolve():
        raise ValueError("report directory must differ from the reviewed snapshots")
    files = dict(sources(java))
    scan(files, build_parser(), out, args)


def build_parser():
    manifest = ROOT / "scripts/algorithm-inventory/Cargo.toml"
    dest = manifest.parent / "target"
    sp.run(["cargo", "build", "--release", "--locked", "--manifest-path", manifest,
            "--target-dir", dest], check=True)
    binary = dest / "release/algorithm-inventory"
    if sys.platform == "win32":
        binary = binary.with_suffix(".exe")
    return binary


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, sp.CalledProcessError) as exc:
        sys.exit(f"check-algorithms: {exc}")
