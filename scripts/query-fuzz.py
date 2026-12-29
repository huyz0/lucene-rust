#!/usr/bin/env python3
"""Random queries over random indexes, answered by Lucene and by this port.

Each seed makes up an index (text with holes and stacked tokens, keywords, numbers,
points, doc values, several values a document, deletions, one to five segments, perhaps
an index sort, blocks of children, geo points and shapes, facets) and queries over it. Lucene writes the index and answers
(fixtures/src/QueryFuzz.java); this port answers the same searches over the same bytes
through every path that serves them (crates/lucene-search-integration/examples/query_fuzz).
Hits, scores, totals, sort values, facets, groups and errors are compared, neither side with a query cache.

A difference is cut down to a small query over few documents, and differences that cut
down to the same shape are reported once.

Usage: scripts/query-fuzz.py [--seeds A..B] [--queries N] [--minutes M] [--jobs J]
           [--out FILE.tsv] [--skip REGEX] [--no-shrink] [--strict]
       scripts/query-fuzz.py --replay CASE-DIR

--minutes stops starting seeds after M minutes, so a run can be bounded by time.
A failing case is kept as CASE-DIR/docs.tsv and CASE-DIR/case.json for --replay.

A difference scripts/query-fuzz-known.tsv lists is reported without failing the run, unless
--strict asks it to. A fix takes its line out.
"""

import argparse
import copy
import json
import os
import random
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

import query_fuzz_domains as domains

ROOT = Path(__file__).resolve().parent.parent
KNOWN = ROOT / "scripts/query-fuzz-known.tsv"
STACKED = re.compile(r"[= ](\S+)(?: \S+@0)* \1@0(?!\S)")
MULTI_PHRASE = re.compile(r"\bMP \S+ \d+ \d+((?: \d+(?: [a-z]\S*)+ \d+)+)")
JAVA_SOURCES = [
    "QueryFuzz", "GenExtendedQueries", "GenSpans", "GenIntervals", "GenSortedSearch",
    "GenMixedBooleanScoring", "FuzzGeo", "FuzzJoins", "FuzzFacets", "FuzzGrouping", "GeoCorpus",
    "GenGeoShapes", "VerifyGeoPoints", "VerifyGeoShapes", "ShapeAccess", "GenDrillDown",
    "GenValueFacets", "GenGrouping",
]
JARS = ["core", "queries", "analysis-common", "facet", "grouping", "join", "spatial3d"]
# The queries whose text gives the size of each group.
COUNTED = ("BQ", "DM", "IA", "KQ", "VQ", "FR")
EXACT = 2147483647


# --- queries ------------------------------------------------------------------------------


class Node:
    """A query: `op`, its leading arguments, a counted list of items (each a list of
    tokens) and child queries, grouped (a boolean's four occurs)."""

    # Whether this is one side of a block join: its query and, required, its kind of document.
    side = False

    def __init__(self, op, args=(), items=None, groups=()):
        self.op, self.args, self.items = op, [str(a) for a in args], items
        self.groups = [list(g) for g in groups]

    def text(self):
        out = [self.op, *self.args]
        if self.items is not None:
            out.append(str(len(self.items)))
            for item in self.items:
                out += [str(t) for t in item]
        if self.op in COUNTED:
            out += [str(len(g)) for g in self.groups]
        for g in self.groups:
            out += [k.text() for k in g]
        return " ".join(out)

    def ops(self):
        found = {self.op}
        for g in self.groups:
            for k in g:
                found |= k.ops()
        return found

    def shape(self):
        """The query without its terms and numbers: what differences are grouped by."""
        head = self.op
        if self.op in ("SP", "IV"):
            head += ":" + re.sub(r"[^(),]*(?=[,)]|$)", "_", self.args[-1])
        elif self.op in ("PF", "W", "RE", "R", "A"):
            head += ":" + self.args[-1].split(":")[0]
        elif self.op == "GQ":
            head += ":" + self.args[0].split("~")[0]
        elif self.op in ("TP", "JT", "JN", "JG"):
            head += ":" + ("None" if "None" in self.args else "scored")
        if not self.groups:
            return head
        groups = ["+".join(sorted({k.shape() for k in g})) for g in self.groups]
        return f"{head}({'|'.join(groups)})"

    def smaller(self):
        """Queries one step simpler than this one."""
        if self.side:
            # A join over documents of the wrong kind has no defined answer.
            yield copy.deepcopy(self.groups[1][0])
            for s in self.groups[0][0].smaller():
                n = copy.deepcopy(self)
                n.groups[0][0] = s
                yield n
            return
        for g in self.groups:
            yield from (copy.deepcopy(k) for k in g)
        least = 1 if self.op in ("DM", "IA") else 0
        if self.op in COUNTED:
            for gi, g in enumerate(self.groups):
                for ki in range(len(g)):
                    if len(g) > least:
                        n = copy.deepcopy(self)
                        del n.groups[gi][ki]
                        yield n
        if self.op == "BQ" and self.args[0] != "0":
            for msm in {0, int(self.args[0]) - 1}:
                n = copy.deepcopy(self)
                n.args[0] = str(msm)
                yield n
        if self.items is not None and len(self.items) > 1:
            for i in range(len(self.items)):
                n = copy.deepcopy(self)
                del n.items[i]
                yield n
        if self.op in ("SP", "IV"):
            for spec in smaller_specs(self.args[-1]):
                n = copy.deepcopy(self)
                n.args[-1] = spec
                yield n
        for gi, g in enumerate(self.groups):
            for ki, k in enumerate(g):
                for s in k.smaller():
                    n = copy.deepcopy(self)
                    n.groups[gi][ki] = s
                    yield n


def spec_args(spec):
    if "(" not in spec:
        return spec, []
    name, rest = spec.split("(", 1)
    out, depth, start = [], 0, 0
    rest = rest[:-1]
    for i, c in enumerate(rest):
        depth += (c == "(") - (c == ")")
        if c == "," and depth == 0:
            out.append(rest[start:i])
            start = i + 1
    out.append(rest[start:])
    return name, out


# Where a span or interval spec's sub-specs start, and how many it needs.
SPEC_KIDS = {
    "near": (2, 1), "or": (0, 1), "first": (1, None), "range": (2, None), "not": (0, None),
    "containing": (0, None), "within": (0, None), "phrase": (0, 1), "ordered": (0, 1),
    "unordered": (0, 1), "maxgaps": (1, None), "maxwidth": (1, None), "extend": (0, None),
    "notcontaining": (0, None), "containedby": (0, None), "notcontainedby": (0, None),
    "overlapping": (0, None), "nonoverlapping": (0, None), "before": (0, None),
    "after": (0, None), "atleast": (1, None), "uno": (0, None), "ornr": (0, 1),
}


def smaller_specs(spec):
    name, args = spec_args(spec)
    if name not in SPEC_KIDS:
        return
    first, least = SPEC_KIDS[name]
    kids = [i for i in range(first, len(args)) if not re.fullmatch(r"-?\d+", args[i])]
    for i in kids:
        yield args[i]
    if least is not None and len(kids) > least:
        for i in kids:
            yield f"{name}({','.join(a for j, a in enumerate(args) if j != i)})"
    for i in kids:
        for s in smaller_specs(args[i]):
            yield f"{name}({','.join(s if j == i else a for j, a in enumerate(args))})"


# --- the generator ------------------------------------------------------------------------


class Index:
    """A made-up index and the terms and numbers its queries draw on."""

    def __init__(self, r):
        self.r = r
        kind = r.choices(("tiny", "small", "medium", "large"), (45, 35, 17, 3))[0]
        docs = {
            "tiny": lambda: r.randint(1, 30), "small": lambda: r.randint(30, 400),
            "medium": lambda: r.randint(1000, 6000), "large": lambda: r.randint(15000, 30000),
        }[kind]()
        self.vocab = r.choice((3, 6, 12, 40, 200))
        self.stacked, self.holes = r.choice((0, 0, 0.1)), r.choice((0, 0, 0.1))
        self.length = r.choice((4, 12, 40))
        self.spread = r.choice((3, 20, 1000, 10**6))
        alphabet = r.choice(("ab", "abc", "ab\u00e9", "a\u20ac\U0001f600b"))
        self.words = sorted(
            {"".join(r.choice(alphabet) for _ in range(r.randint(1, 6)))
             for _ in range(r.choice((3, 12, 60, 300)))})
        self.dims = r.choice((0, 2, 8, 33))
        self.metric = r.choice(("EUCLIDEAN", "DOT_PRODUCT", "COSINE", "MAXIMUM_INNER_PRODUCT"))
        self.lines = []
        if r.random() < 0.15:
            order = r.choice(("asc", "desc"))
            key = r.choice(("mnum:long", "tag:string"))
            self.lines.append(f"O\t{key}:min:{order}:{r.choice(('first', 'last'))}")
        self.geo = domains.Geo(r) if r.random() < 0.3 else None
        self.facets = r.random() < 0.4
        # An index sort would take a block apart.
        self.blocks = not self.lines and r.random() < 0.35
        cuts = set(r.sample(range(1, docs), min(docs - 1, r.randint(0, 4)))) if docs > 1 else ()
        ids = 0
        for d in range(docs):
            if d in cuts:
                self.lines.append("S")
            for _ in range(r.choice((0, 1, 2, 5)) if self.blocks else 0):
                self.lines.append("C\t" + self.document(ids, "child"))
                ids += 1
            self.lines.append("D\t" + self.document(ids, "parent" if self.blocks else None))
            ids += 1
        docs = ids
        self.dead = []
        if r.random() < 0.6:
            share = r.choice((0.02, 0.1, 0.5))
            self.dead = [str(d) for d in range(docs) if r.random() < share]
        if self.dead:
            self.lines += ["S", "X\t" + ",".join(self.dead)]
        self.docs = docs

    def term(self):
        if self.r.random() < 0.03:
            return "zz"
        x = self.r.random()
        return f"t{int(self.vocab * x * x * x)}"

    def word(self):
        return self.r.choice(self.words) if self.r.random() < 0.95 else "zz"

    def number(self):
        x = self.r.random()
        if x < 0.02:
            return self.r.choice((0, -(2**63), 2**63 - 1))
        return self.r.randint(-self.spread // 4, self.spread)

    def tokens(self, n):
        out = []
        for i in range(n):
            t, x = self.term(), self.r.random()
            if i and x < self.stacked:
                t += "@0"
            elif x > 1 - self.holes:
                t += f"@{self.r.randint(2, 4)}"
            out.append(t)
        return " ".join(out)

    def document(self, d, kind):
        r = self.r
        cells = [f"id={d}"]
        if kind:
            cells.append(f"kind={kind}")
        if r.random() < 0.95:
            cells.append("body=" + self.tokens(r.randint(1, self.length)))
        if r.random() < 0.7:
            cells.append("title=" + self.tokens(r.randint(1, 4)))
        if r.random() < 0.5:
            cells.append("freq=" + self.tokens(r.randint(1, 8)).replace("@0", ""))
        if r.random() < 0.8:
            cells.append("kw=" + r.choice(self.words))
        for w in r.sample(self.words, min(len(self.words), r.randint(0, 3))):
            cells.append("tag=" + w)
        if r.random() < 0.85:
            cells.append(f"num={self.number()}")
        for _ in range(r.randint(0, 3)):
            cells.append(f"mnum={self.number()}")
        if r.random() < 0.9:
            cells.append(f"i={r.randint(-5, 50)}")
        if r.random() < 0.9:
            cells.append(f"d={r.choice((0.0, -0.0, r.uniform(-9, 9), float(r.randint(-3, 3))))}")
        if r.random() < 0.9:
            cells.append(f"sk={d // 7 + r.randint(0, 5)}")
        if r.random() < 0.7:
            cells.append(f"p2={r.randint(-20, 20)},{r.randint(-20, 20)}")
        for f in ("vec", "bvec") if self.dims else ():
            if r.random() < 0.9:
                cells.append(f"{f}={self.metric}:{self.vector(f)}")
        if r.random() < 0.8:
            cells.append(f"g2={r.choice(self.words[:9])}")
        if r.random() < 0.8:
            cells.append(f"dd={r.choice((0.0, -0.0, r.uniform(-9, 9), float(r.randint(-3, 3))))}")
        if self.geo:
            cells += self.geo.cells()
        if self.facets:
            cells += domains.facet_cells(self)
        return "\t".join(cells)

    def vector(self, field):
        if field == "bvec":
            v = [self.r.randint(-40, 40) for _ in range(self.dims)]
            return ",".join(map(str, v if any(v) else [1] * self.dims))
        v = [self.r.uniform(-1, 1) for _ in range(self.dims)]
        if self.metric == "DOT_PRODUCT":
            length = sum(x * x for x in v) ** 0.5
            v = [x / length for x in v]
        return ",".join(f"{x:.7g}" for x in v)

    def vectors(self):
        r = self.r
        f = r.choice(("vec", "bvec"))
        filters = [self.leaf()] if r.random() < 0.4 else []
        # A graph search over more documents than it visits finds what it finds:
        # `exact` mode judges it by its recall.
        if self.docs <= 200 and r.random() < 0.7:
            return Node("KQ", (f, r.choice((1, 5, 10, 100)), self.vector(f)), groups=[filters])
        near = r.choice((0.001, 0.05, 0.3, 0.5, 0.7))
        return Node("VQ", (f, near, self.vector(f)), groups=[filters])

    # Queries

    def text_field(self):
        return self.r.choice(("body", "body", "title"))

    def any_term(self):
        f = self.r.choice(("body", "body", "body", "title", "freq", "kw", "tag"))
        return f, self.word() if f in ("kw", "tag") else self.term()

    def bounds(self):
        a, b = sorted((self.number(), self.number()))
        return a, b

    def pattern(self, field, regexp=False):
        w = self.word() if field in ("kw", "tag") else self.term()
        x, i = self.r.random(), self.r.randint(0, len(w) - 1)
        one, many = (".", ".*") if regexp else ("?", "*")
        if x < 0.3:
            return w[:i] + many
        if x < 0.5:
            return w[:i] + one + w[i + 1:]
        if x < 0.65:
            return many + w[i:]
        if x < 0.8:
            return w[:i] + many + w[i + 1:]
        if regexp:
            return self.r.choice((f"({w}|{self.word()})", f"{w[:i]}[a-t]{w[i + 1:]}*", f"{w}?", f"({w})+"))
        # Any mix, a run of wildcards included.
        return "".join(self.r.choice((c, c, "?", "*", "*?", "??")) for c in w)

    def rewrite(self, field):
        choices = ["cs", "csb", "sb", "csbool", "tts:2", "tts:5", "ttb:3", "ttbf:3"]
        if field in ("kw", "tag"):
            choices += ["dv", "dv"]
        return self.r.choice(choices)

    def positions(self, n):
        p, out = self.r.choice((0, 0, 0, 1)), []
        for _ in range(n):
            out.append(p)
            p += self.r.choice((1, 1, 1, 1, 0, 2, 3))
        return out

    def leaf(self):
        r = self.r
        if self.dims and r.random() < 0.06:
            return self.vectors()
        if self.geo and r.random() < 0.3:
            return Node("GQ", (self.geo.query(),))
        if r.random() < 0.04:
            fast = [self.leaf()] if r.random() < 0.4 else []
            if r.random() < 0.5:
                return Node("FR", ("double", "dd", domains.double_range(self)), groups=[fast])
            return Node("FR", ("long", "num", domains.long_range(self, "num")), groups=[fast])
        kind = r.choices(
            ("T", "PP", "MP", "S", "CF", "FX", "multi", "R", "TS", "points", "dv", "EX", "ALL",
             "NONE", "SP", "IV", "BT"),
            (30, 10, 4, 5, 3, 6, 12, 3, 4, 10, 4, 2, 2, 1, 7, 7, 2))[0]
        if kind == "T":
            return Node("T", self.any_term())
        if kind == "PP":
            n = r.choice((1, 2, 2, 2, 3, 3, 4))
            return Node("PP", (self.text_field(), r.choice((0, 0, 0, 1, 2, 5))),
                        [[self.term(), p] for p in self.positions(n)])
        if kind == "MP":
            items = []
            for p in self.positions(r.randint(1, 3)):
                alts = [self.term() for _ in range(r.randint(1, 3))]
                items.append([len(alts), *alts, p])
            return Node("MP", (self.text_field(), r.choice((0, 0, 1, 3))), items)
        if kind == "S":
            terms = {self.term() for _ in range(r.randint(1, 4))}
            return Node("S", (self.text_field(),),
                        [[t, r.choice((1, 1, 0.5, 0.25))] for t in sorted(terms)])
        if kind == "CF":
            fields = r.choice((("body",), ("body", "title"), ("title", "body")))
            return Node("CF", (self.term(),), [[f, r.choice((1, 1, 2, 3.5))] for f in fields])
        if kind == "FX":
            f = r.choice(("body", "kw", "tag"))
            w = self.word() if f != "body" else self.term()
            return Node("FX", (f, w, r.choice((0, 1, 1, 2, 2)), r.choice((0, 0, 1, 2)),
                               r.choice((1, 2, 5, 50, 50)), r.choice((0, 1, 1))))
        if kind == "multi":
            f = r.choice(("body", "kw", "tag"))
            op = r.choice(("PFC", "WC", "REC", "PF", "W", "RE", "A"))
            if op in ("PFC", "PF"):
                p = (self.word() if f != "body" else self.term())[: r.randint(1, 3)]
            else:
                p = self.pattern(f, op in ("REC", "RE", "A"))
            return Node(op, (f, p) if op.endswith("C") else (f, p, self.rewrite(f)))
        if kind == "R":
            f = r.choice(("body", "kw", "tag"))
            lo, hi = sorted(self.word() if f != "body" else self.term() for _ in range(2))
            lo, hi = r.choice(((lo, hi), (lo, hi), ("-", hi), (lo, "-")))
            return Node("R", (f, lo, hi, r.randint(0, 1), r.randint(0, 1), self.rewrite(f)))
        if kind == "TS":
            f = r.choice(("kw", "tag", "body", "id"))
            draw = {"id": lambda: str(r.randrange(self.docs)), "body": self.term}.get(f, self.word)
            return Node("TS", (f,), [[draw()] for _ in range(r.choice((1, 2, 5, 30)))])
        if kind == "points":
            f = r.choice(("num", "num", "mnum"))
            op = r.choice(("LP", "LP", "LR", "LSN", "I1R", "P2R", "IODV"))
            if op in ("LP", "LR"):
                return Node(op, (f, *self.bounds()))
            if op == "LSN":
                return Node(op, (f,), [[self.number()] for _ in range(r.randint(1, 6))])
            if op == "I1R":
                return Node(op, ("i", *sorted((r.randint(-6, 51), r.randint(-6, 51)))))
            if op == "P2R":
                x, y = (sorted((r.randint(-21, 21), r.randint(-21, 21))) for _ in range(2))
                return Node(op, ("p2", x[0], y[0], x[1], y[1]))
            b = self.bounds()
            return Node(op, groups=[[Node("LR", (f, *b)), Node("NR", (f, *b))]])
        if kind == "dv":
            f = r.choice(("num", "mnum", "sk"))
            if f == "sk":
                return Node("NR", (f, *sorted(r.randint(0, self.docs // 7 + 5) for _ in range(2))))
            return Node("NR", (f, *self.bounds()))
        if kind == "EX":
            return Node("EX", (r.choice(("body", "title", "kw", "tag", "num", "mnum", "sk", "d")),))
        if kind in ("ALL", "NONE"):
            return Node(kind)
        if kind == "SP":
            return Node("SP", (self.span(2),))
        if kind == "IV":
            return Node("IV", (self.text_field(), self.interval(2)))
        return Node("BT", (r.choice(("bool", "dismax:0.1")),),
                    [[self.text_field(), self.term(), r.choice((1, 2))] for _ in range(r.randint(1, 3))])

    def span(self, depth):
        r = self.r
        if depth == 0 or r.random() < 0.25:
            return self.term()
        def kid():
            return self.span(depth - 1)
        op = r.choice(("near", "near", "near", "or", "first", "not", "containing", "within", "prefix"))
        if op == "near":
            kids = ",".join(kid() for _ in range(r.randint(2, 3)))
            return f"near({r.choice((0, 1, 2, 5))},{r.choice(('true', 'false'))},{kids})"
        if op == "or":
            return f"or({','.join(kid() for _ in range(r.randint(1, 3)))})"
        if op == "first":
            return f"first({r.randint(1, 5)},{kid()})"
        if op == "not":
            return f"not({kid()},{kid()},{r.randint(0, 1)},{r.randint(0, 1)})"
        if op == "prefix":
            return f"prefix(body,{self.term()[:2]})"
        return f"{op}({kid()},{kid()})"

    def interval(self, depth):
        r = self.r
        if depth == 0 or r.random() < 0.2:
            return self.term()
        def kid():
            return self.interval(depth - 1)
        op = r.choice(("ordered", "ordered", "unordered", "unordered", "phrase", "or", "maxgaps",
                       "maxwidth", "containing", "notcontaining", "containedby", "notcontainedby",
                       "overlapping", "nonoverlapping", "before", "after", "atleast", "extend", "uno"))
        if op in ("ordered", "unordered", "phrase", "or"):
            return f"{op}({','.join(kid() for _ in range(r.randint(2, 3)))})"
        if op in ("maxgaps", "maxwidth"):
            return f"{op}({r.randint(0, 6)},{kid()})"
        if op == "atleast":
            return f"atleast(2,{kid()},{kid()},{kid()})"
        if op == "extend":
            return f"extend({kid()},{r.randint(0, 2)},{r.randint(0, 2)})"
        return f"{op}({kid()},{kid()})"

    def query(self, depth):
        r = self.r
        if depth == 0 or r.random() < 0.25:
            return self.leaf()
        if r.random() < (0.3 if self.blocks else 0.06):
            return domains.join_query(self, Node, lambda: self.query(depth - 1))
        op = r.choices(("BQ", "DM", "CS", "X"), (75, 9, 6, 10))[0]
        if op == "CS":
            return Node("CS", groups=[[self.query(depth - 1)]])
        if op == "X":
            return Node("X", (r.choice((0.5, 2, 3.7, 0)),), groups=[[self.query(depth - 1)]])
        if op == "DM":
            kids = [self.query(depth - 1) for _ in range(r.randint(1, 3))]
            return Node("DM", (r.choice((0, 0.3, 1)),), groups=[kids])
        shape = r.choice(((0, 0, 3, 0), (2, 0, 0, 0), (1, 1, 0, 0), (1, 0, 2, 0), (0, 1, 2, 0),
                          (0, 0, 2, 1), (1, 0, 0, 1), (0, 0, 5, 0), (1, 1, 1, 1), (0, 1, 0, 0), None))
        n = shape or [r.randint(0, 2), r.randint(0, 2), r.randint(0, 4), r.randint(0, 2)]
        groups = [[self.query(depth - 1) if r.random() < 0.35 else self.leaf() for _ in range(k)]
                  for k in n]
        msm = r.choice((0, 0, 0, 1, 2, 3))
        return Node("BQ", (msm if n[2] else 0,), groups=groups)

    def sort_spec(self):
        r = self.r
        keys = []
        for _ in range(r.choice((1, 1, 2, 3))):
            if self.geo and r.random() < 0.3:
                keys.append(self.geo.sort())
                continue
            if self.blocks and r.random() < 0.3:
                keys.append(domains.join_sort(self))
                continue
            f, t = r.choice((("num", "long"), ("mnum", "long"), ("i", "int"), ("d", "double"),
                             ("sk", "long"), ("kw", "string"), ("tag", "string"), ("score", ""),
                             ("score!", ""), ("doc", "")))
            if not t:
                keys.append(f)
                continue
            keys.append(f"{f}:{t}:{r.choice(('min', 'max'))}:{r.choice(('asc', 'desc'))}:"
                        f"{r.choice(('first', 'last'))}")
        return ",".join(keys)

    def modes(self):
        r = self.r
        def size():
            return f"{r.choice((1, 3, 10, 100))} {r.choice((1, 10, 100, 1000, EXACT))}"
        out = ["count", "top " + size()]
        if r.random() < 0.3:
            out.append("page " + size())
        if r.random() < 0.5:
            out.append(f"sort {self.sort_spec()} {size()} {r.choice(('first', 'after', 'values'))}")
        if self.dims and r.random() < 0.3:
            f = r.choice(("vec", "bvec"))
            out.append(f"exact {f} {r.choice((1, 10, 50))} {self.vector(f)}")
        if r.random() < (0.8 if self.facets else 0.15):
            out.append(domains.facet_mode(self))
        if r.random() < 0.3:
            out.append(domains.group_mode(self))
        if self.geo and r.random() < 0.1:
            out.append("nearest {} {} {}".format(*self.geo.near(), r.choice((1, 5, 100))))
        return out


# --- the two engines ----------------------------------------------------------------------


class Engine:
    def __init__(self, command, limit=15):
        self.command, self.process = command, None
        self.limit, self.hung = limit, False

    def ask(self, *cells):
        if self.process is None:
            self.process = subprocess.Popen(
                self.command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                stderr=subprocess.DEVNULL, text=True, encoding="utf-8")
        begun = time.monotonic()
        watchdog = threading.Timer(self.limit, self.process.kill)
        watchdog.start()
        try:
            self.process.stdin.write("\t".join(cells) + "\n")
            self.process.stdin.flush()
            line = self.process.stdout.readline()
        except BrokenPipeError:
            line = ""
        watchdog.cancel()
        self.hung = not line and time.monotonic() - begun >= self.limit
        if not line:
            self.close()
            return None
        return line.rstrip("\n")

    def close(self):
        if self.process:
            self.process.kill()
            self.process.wait()
            self.process = None


class Pair:
    """Lucene and this port over one index."""

    def __init__(self, tools, work):
        self.java, self.rust, self.work = Engine(tools[0], 120), Engine(tools[1]), work
        self.sim = "bm25"
        self.hits = {"want": 0, "lucene": 0, "ours": 0}
        work.mkdir(parents=True, exist_ok=True)

    def load(self, lines, sim):
        docs = self.work / "docs.tsv"
        docs.write_text("\n".join(lines) + "\n", encoding="utf-8")
        self.sim = sim
        self.rust.close()  # its mapped files are about to be replaced
        built = self.java.ask("build", str(docs), str(self.work / "index"))
        if built != "ok":
            raise RuntimeError(f"Lucene did not build the index: {built}")
        return self.open()

    def open(self):
        java = self.java.ask("open", str(self.work / "index"), self.sim)
        rust = self.rust.ask("open", str(self.work / "index"), self.sim)
        if java is None or not java.startswith("ok") or java != rust:
            raise RuntimeError(f"opened differently: Lucene {java}, this port {rust}")
        return java

    def differences(self, query, mode, only=None):
        """{path: (kind, Lucene's answer, ours)} for each path that differs."""
        text = query.text()
        java = self.java.ask("run", mode, text)
        if java is None:
            raise RuntimeError(f"Lucene's side died on {mode} {text}")
        rust = self.rust.ask("run", mode, text)
        if rust is None:
            hung = self.rust.hung
            self.rust.ask("open", str(self.work / "index"), self.sim)
            if hung:
                return {"process": ("hang", java, f"no answer in {self.rust.limit} s")}
            return {"process": ("crash", java, "the process died")}
        exact = None
        out = {}
        for cell in filter(None, rust.split("\t")):
            path, got = cell.split("=", 1)
            if only and path != only:
                continue
            if path == "recall" and "!" not in java[0] + got[0]:
                self.recall(query, mode, java, got)
                continue
            if exact is None and mode.split(" ")[0] not in domains.OPAQUE and " gte" in java + got and java[0] != "!":
                exact = {int(self.java.ask("run", "count", text).split()[0])}
                if "TP " in text:
                    # Scored, a block join finds other documents where some are deleted.
                    exact.add(int(self.java.ask("run", f"top 1 {EXACT}", text).split()[0]))
            kind = compare(java, got, mode, exact)
            if kind and path in ("exhaustive", "concurrent"):
                # With no total to count these skip from the start, as Lucene does at a threshold of 0.
                skipping = " ".join([*mode.split(" ")[:2], "0"])
                kind = compare(self.java.ask("run", skipping, text), got, mode, exact)
            if kind:
                out[path] = (kind, java, got)
        return out

    def recall(self, query, mode, exact, ours):
        """Counts the exact hits each engine's graph search finds."""
        _, field, n, target = mode.split(" ")
        filters = [] if query.text() == "ALL" else [query]
        graph = Node("KQ", (field, n, target), groups=[filters])
        lucene = self.java.ask("run", f"top {n} {EXACT}", graph.text())
        want, theirs, ours = (
            {h.split(":")[0] for h in hits.split(" ")[2:]} for hits in (exact, lucene, ours))
        for name, got in (("want", want), ("lucene", want & theirs), ("ours", want & ours)):
            self.hits[name] += len(got)

    def close(self):
        self.java.close()
        self.rust.close()


def close_enough(a, b):
    return abs(a - b) <= 2e-5 * max(abs(a), abs(b), 1e-3)


def close_bits(a, b):
    """Whether two scores' bits, in hex, are the same give or take rounding."""
    return close_enough(*(struct.unpack(">f", bytes.fromhex(x.zfill(8)))[0] for x in (a, b)))


def same_keys(a, b, keys):
    """Whether two sorted hits' values agree, the scores among them give or take rounding."""
    def one(key, x, y):
        if x == y:
            return True
        if key.startswith("geo:g3"):
            return domains.close_doubles(x, y, key)
        if key not in ("score", "score!"):
            return False
        return close_enough(*(struct.unpack(">f", struct.pack(">I", int(v) & 0xFFFFFFFF))[0] for v in (x, y)))
    return all(map(one, ["doc", *keys.split(",")], a.split(":"), b.split(":")))


def compare(java, rust, mode, exact):
    """None, or what differs: `rounding` when only the scores' last digits do."""
    if java[0] == "!" or rust[0] == "!":
        if java[0] == rust[0]:
            return None
        return "error" if rust[0] == "!" else "no-error"
    if mode.split(" ")[0] in domains.OPAQUE:
        return domains.compare(java, rust, close_bits, mode)
    jt, jr, *jh = java.split(" ")
    rt, rr, *rh = rust.split(" ")
    m = mode.split(" ")
    if rt != "-" and (jt, jr) != (rt, rr):
        if jr == "eq" and rr == "eq":
            return "total"
        if m[0] == "count":
            return "total"
        limit = int(m[3] if m[0] == "sort" else m[2])
        # Past the threshold each engine stops counting where its blocks end.
        if rr == "eq" and int(rt) not in exact:
            return "total"
        if rr == "gte" and not limit < int(rt) <= max(exact):
            return "total"
    if jh == rh:
        return None
    if m[0] == "sort":
        if [h.split(":")[0] for h in jh] != [h.split(":")[0] for h in rh]:
            return "hits"
        return "rounding" if all(same_keys(a, b, m[1]) for a, b in zip(jh, rh)) else "values"
    if len(jh) != len(rh):
        return "hits"
    js, rs = (
        [(int(d), struct.unpack(">f", bytes.fromhex(b.zfill(8)))[0])
         for d, b in (h.split(":") for h in hits)] for hits in (jh, rh))
    if not all(close_enough(a[1], b[1]) for a, b in zip(js, rs)):
        return "hits" if [d for d, _ in js] != [d for d, _ in rs] else "scores"
    # The same scores give or take rounding: documents may swap only within a tie.
    ours, last = dict(rs), js[-1][1]
    if all(close_enough(s, ours.get(d, last)) for d, s in js):
        return "rounding"
    return "hits"


# --- cutting a difference down ------------------------------------------------------------


class Shrinker:
    def __init__(self, pair, path, kind, seconds):
        self.pair, self.path, self.kind = pair, path, kind
        self.deadline = time.monotonic() + seconds

    def fails(self, query, mode):
        try:
            found = self.pair.differences(query, mode, self.path)
        except (RuntimeError, ValueError):
            return False
        return found.get(self.path, (None,))[0] == self.kind

    def late(self):
        return time.monotonic() > self.deadline

    def query(self, query, mode):
        again = True
        while again and not self.late():
            again = False
            for q in query.smaller():
                if self.fails(q, mode):
                    query, again = q, True
                    break
                if self.late():
                    break
        return query

    def loads(self, lines, query, mode):
        if not any(line[0] in "CD" for line in lines):
            return False
        try:
            self.pair.load(lines, self.pair.sim)
        except RuntimeError:
            return False
        return self.fails(query, mode)

    def documents(self, lines, query, mode):
        size = max(1, len(lines) // 2)
        while not self.late():
            at, cut = 0, False
            while at < len(lines) and not self.late():
                rest = lines[:at] + lines[at + size:]
                if self.loads(rest, query, mode):
                    lines, cut = rest, True
                else:
                    at += size
            if size == 1 and not cut:
                break
            size = max(1, size // 2)
        if len(lines) <= 12:
            for i, line in enumerate(lines):
                cells = line.split("\t")
                k = 2
                while cells[0] in "CD" and k < len(cells) and not self.late():
                    fewer = cells[:k] + cells[k + 1:]
                    trial = lines[:i] + ["\t".join(fewer)] + lines[i + 1:]
                    if self.loads(trial, query, mode):
                        cells, lines = fewer, trial
                    else:
                        k += 1
        self.pair.load(lines, self.pair.sim)
        return lines

    def run(self, lines, query, mode):
        query = self.query(query, mode)
        again = True
        while again and not self.late():
            again = False
            for simpler in simpler_modes(mode):
                if simpler != mode and self.fails(query, simpler):
                    mode, again = simpler, True
                    break
        lines = self.documents(lines, query, mode)
        return lines, self.query(query, mode), mode


def simpler_modes(mode):
    m = mode.split(" ")
    if m[0] in domains.OPAQUE:
        yield from domains.simpler_modes(mode)
    if m[0] == "sort":
        keys = m[1].split(",")
        for page in dict.fromkeys(("first", m[4])):
            for k in keys if len(keys) > 1 else ():
                yield f"sort {k} {m[2]} {m[3]} {page}"
            if page != m[4]:
                yield f"sort {m[1]} {m[2]} {m[3]} {page}"
    if m[0] == "top":
        yield f"top 10 {EXACT}"


# --- the run ------------------------------------------------------------------------------


def build_tools(work, jars):
    classes = work / "classes"
    classes.mkdir()
    script = (
        'set -euo pipefail; source scripts/lib-lucene-jars.sh; '
        'lucene_classpath ' + ' '.join(f'lucene-{j}' for j in JARS))
    cp = subprocess.run(
        ["bash", "-c", script], cwd=ROOT, env={**os.environ, "JARS": str(jars)},
        check=True, stdout=subprocess.PIPE, text=True).stdout.strip()
    subprocess.run(
        ["javac", "-nowarn", "-cp", cp, "-d", str(classes),
         *(f"fixtures/src/{n}.java" for n in JAVA_SOURCES)],
        cwd=ROOT, check=True, stderr=subprocess.DEVNULL)
    subprocess.run(
        ["cargo", "build", "--quiet", "--release", "-p", "lucene-search-integration", "--example", "query_fuzz"],
        cwd=ROOT, check=True)
    target = json.loads(subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps"],
        cwd=ROOT, check=True, stdout=subprocess.PIPE).stdout)["target_directory"]
    java = ["java", "-Xmx1g", "-XX:+UseSerialGC", "-Dlucene.useScalarFMA=true",
            "-Dlucene.useVectorFMA=true", "-cp", f"{classes}:{cp}", "QueryFuzz"]
    return java, [f"{target}/release/examples/query_fuzz"]


def known_differences():
    """(name, pattern) of each line of the known list: a case is matched cut down, as `kind mode: query`,
    with ` [deleted]` after it where documents are deleted, ` [stacked]` where `stacked` says so."""
    out = []
    for line in KNOWN.read_text(encoding="utf-8").splitlines():
        if line and not line.startswith("#"):
            name, pattern, _ = line.split("\t")
            out.append((name, re.compile(pattern)))
    return out


def stacked(query, lines):
    """Whether a document has a term twice at one position, or two alternatives of a multi-phrase's slot."""
    if any(STACKED.search(line) for line in lines):
        return True
    slots = [set(alternatives.split()) for phrase in MULTI_PHRASE.findall(query)
             for alternatives in re.findall(r"\d+((?: [a-z]\S*)+)", phrase)]
    if not slots:
        return False
    for line in lines:
        for cell in line.split("\t"):
            here = []
            for token in cell.partition("=")[2].split(" "):
                term, _, step = token.partition("@")
                here = here + [term] if step == "0" else [term]
                if any(sum(t in slot for t in here) > 1 for slot in slots):
                    return True
    return False


def settled(tools, work, case, lines):
    """Whether Lucene gives one answer, asked again and again and in fresh processes.

    Some of its choices follow an identity hash. `BooleanClause`'s is its `Occur`'s, so the
    statistics a merged fuzzy term scores by can change from process to process; a sloppy phrase
    whose positions share an offset can change from one search to the next.
    """
    work.mkdir(parents=True, exist_ok=True)
    docs, index = work / "docs.tsv", work / "index"
    docs.write_text("\n".join(lines) + "\n", encoding="utf-8")
    answers = set()
    for _ in range(6):
        java = Engine(tools[0], 120)
        java.ask("build", str(docs), str(index))
        java.ask("open", str(index), case["similarity"])
        answers |= {java.ask("run", case["mode"], case["query"]) for _ in range(20)}
        java.close()
        if len(answers) > 1:
            return False
    return True


class Run:
    def __init__(self, args, tools, work):
        self.args, self.tools, self.work = args, tools, work
        first, end = (int(x) for x in args.seeds.split(".."))
        self.seeds = iter(range(first, end))
        self.stop = time.monotonic() + args.minutes * 60 if args.minutes else None
        self.skip = re.compile(args.skip) if args.skip else None
        self.known = known_differences()
        self.lock = threading.Lock()
        self.searches = self.answers = self.rounding = self.uncut = self.done = 0
        self.recall = {"want": 0, "lucene": 0, "ours": 0}
        self.tried = {}
        self.found = {}
        self.broken = []

    def next_seed(self):
        with self.lock:
            if self.stop and time.monotonic() > self.stop:
                return None
            return next(self.seeds, None)

    def worker(self, n):
        pair = Pair(self.tools, self.work / f"w{n}")
        try:
            while (seed := self.next_seed()) is not None:
                self.seed(pair, seed)
        except Exception as e:  # noqa: BLE001 -- reported, and fails the run
            with self.lock:
                self.broken.append(f"{type(e).__name__}: {e}")
        finally:
            pair.close()
            with self.lock:
                for k, v in pair.hits.items():
                    self.recall[k] += v

    def seed(self, pair, seed):
        r = random.Random(seed)
        index = Index(r)
        sim = r.choices(("bm25", "classic", "dfr"), (90, 5, 5))[0]
        pair.load(index.lines, sim)
        failures = []
        for _ in range(self.args.queries):
            if self.stop and time.monotonic() > self.stop:
                break
            query = index.query(r.choice((1, 1, 2, 3)))
            if self.skip and self.skip.search(query.text()):
                continue
            for mode in index.modes():
                diff = pair.differences(query, mode)
                with self.lock:
                    self.searches += 1
                    self.rounding += any(d[0] == "rounding" for d in diff.values())
                diff = {p: d for p, d in diff.items() if d[0] != "rounding"}
                if diff:
                    failures.append((query, mode, diff))
        for query, mode, diff in failures:
            self.record(pair, seed, sim, index.lines, query, mode, diff)
        with self.lock:
            self.done += 1

    def why_known(self, kind, mode, query, lines):
        deleted = any(line.startswith("X\t") for line in lines)
        text = f"{kind} {mode}: {query}{' [deleted]' * deleted}{' [stacked]' * stacked(query, lines)}"
        return next((name for name, pattern in self.known if pattern.search(text)), None)

    def record(self, pair, seed, sim, lines, query, mode, diff):
        # One path stands for the others that differ the same way.
        path, (kind, *_) = next(iter(diff.items()))
        coarse = (kind, mode.split(" ")[0], ",".join(sorted(diff)), " ".join(sorted(query.ops())))
        with self.lock:
            self.tried[coarse] = self.tried.get(coarse, 0) + 1
            if self.tried[coarse] > 2:
                return
        if not self.args.no_shrink:
            seconds = 6.0
            if self.stop:
                # A run bounded by time gives what is left over to cutting down.
                seconds = min(seconds, self.stop + 20 - time.monotonic())
                if seconds <= 0:
                    if not self.why_known(kind, mode, query.text(), lines):
                        with self.lock:
                            self.uncut += 1
                    return
            pair.load(lines, sim)
            pair.rust.limit = 1
            lines, query, mode = Shrinker(pair, path, kind, seconds if kind != "hang" else 4 * seconds).run(
                lines, query, mode)
            pair.rust.limit = 15
            diff = {p: d for p, d in pair.differences(query, mode).items() if d[0] != "rounding"}
        if not diff:
            return
        kind, java, rust = diff.get(path) or next(iter(diff.values()))
        key = (kind, " ".join(mode.split(" ")[: 2 if mode.split(" ")[0] in domains.OPAQUE else 1]), query.shape())
        case = {
            "kind": kind, "seed": seed, "similarity": sim, "mode": mode, "query": query.text(),
            "paths": sorted(diff), "lucene": java, "ours": rust, "shape": query.shape(),
            "documents": sum(line[0] in "CD" for line in lines), "count": 1,
        }
        with self.lock:
            old = self.found.get(key)
            if old:
                case["count"] = old[0]["count"] + 1
            if not old or len(lines) < len(old[1]):
                self.found[key] = (case, lines)
            else:
                old[0]["count"] += 1

    def report(self):
        cases, unsettled, new = [], 0, 0
        for case, lines in sorted(self.found.values(), key=lambda c: (-c[0]["count"], c[0]["query"])):
            case["known"] = self.why_known(case["kind"], case["mode"], case["query"], lines)
            if not case["known"] and not settled(self.tools, self.work / "settle", case, lines):
                unsettled += 1
                continue
            new += not case["known"]
            cases.append((case, lines))
        kept = Path(self.args.cases)
        if cases:
            shutil.rmtree(kept, ignore_errors=True)
        for n, (case, lines) in enumerate(cases, 1):
            d = kept / f"{n:03d}"
            d.mkdir(parents=True)
            (d / "docs.tsv").write_text("\n".join(lines) + "\n", encoding="utf-8")
            (d / "case.json").write_text(json.dumps(case, indent=1, ensure_ascii=False) + "\n",
                                         encoding="utf-8")
            if case["known"] and not self.args.strict:
                continue
            print(f"{d}: {case['known'] or 'new'}: {case['kind']} on {','.join(case['paths'])} (seed {case['seed']}, "
                  f"{case['documents']} documents, {case['count']}x)")
            print(f"    {case['mode']}: {case['query']}")
            print(f"    Lucene {case['lucene'][:160]}\n    ours   {case['ours'][:160]}")
        if self.args.out:
            keys = ("known", "kind", "count", "seed", "similarity", "mode", "query", "paths", "documents",
                    "lucene", "ours", "shape")
            rows = ["\t".join(keys)] + [
                "\t".join(",".join(c[k]) if k == "paths" else str(c[k])[:400] for k in keys)
                for c, _ in cases]
            Path(self.args.out).write_text("\n".join(rows) + "\n", encoding="utf-8")
        for b in self.broken:
            print(f"query-fuzz: a worker stopped: {b}")
        print(f"query-fuzz: {self.done} indexes, {self.searches} searches, "
              f"{new} new and {len(cases) - new} known differences, {self.rounding} searches "
              f"with scores equal only up to rounding, {unsettled} Lucene does not settle")
        if self.uncut:
            print(f"query-fuzz: {self.uncut} more differences not cut down for lack of time")
        lost = False
        if want := self.recall["want"]:
            theirs, ours = self.recall["lucene"] / want, self.recall["ours"] / want
            lost = ours < theirs - 0.01
            print(f"query-fuzz: graph search recall over {want} nearest vectors: Lucene "
                  f"{theirs:.4f}, this port {ours:.4f}{' -- LOWER' if lost else ''}")
        failed = cases if self.args.strict else new
        return 1 if failed or lost or self.uncut or self.broken or not self.searches else 0


def parse_node(tokens):
    """The query a text spells, as far as replaying needs: opaque."""
    node = Node(tokens)
    node.text = lambda: tokens
    return node


def replay(tools, work, case_dir):
    case = json.loads((case_dir / "case.json").read_text(encoding="utf-8"))
    lines = (case_dir / "docs.tsv").read_text(encoding="utf-8").rstrip("\n").split("\n")
    pair = Pair(tools, work / "replay")
    pair.load(lines, case["similarity"])
    diff = pair.differences(parse_node(case["query"]), case["mode"])
    pair.close()
    print(f"{case['mode']}: {case['query']}")
    for path, (kind, java, rust) in diff.items():
        print(f"{path}: {kind}\n    Lucene {java}\n    ours   {rust}")
    if not diff:
        print("the engines agree")
    return 1 if diff else 0


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--seeds", default="0..200")
    p.add_argument("--queries", type=int, default=60, help="queries an index")
    p.add_argument("--minutes", type=float, default=0)
    p.add_argument("--jobs", type=int, default=max(1, (os.cpu_count() or 2) // 2))
    p.add_argument("--jars", default=str(ROOT / "fixtures/.jars"))
    p.add_argument("--out", help="write the differences as a TSV")
    p.add_argument("--cases", default=str(Path(tempfile.gettempdir()) / "query-fuzz-cases"),
                   help="where failing cases are kept")
    p.add_argument("--no-shrink", action="store_true")
    p.add_argument("--skip", help="a regular expression: pass over the queries it finds itself in")
    p.add_argument("--strict", action="store_true", help="fail on known differences too")
    p.add_argument("--replay", type=Path)
    args = p.parse_args()
    work = Path(tempfile.mkdtemp(prefix="query-fuzz-"))
    try:
        tools = build_tools(work, args.jars)
        if args.replay:
            return replay(tools, work, args.replay)
        run = Run(args, tools, work)
        threads = [threading.Thread(target=run.worker, args=(n,)) for n in range(args.jobs)]
        for t in threads:
            t.start()
        for t in threads:
            t.join()
        return run.report()
    finally:
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
