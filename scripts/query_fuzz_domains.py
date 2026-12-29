"""What scripts/query-fuzz.py makes up besides text and numbers: geo points and shapes, blocks of
children, facets and groups -- a document's cells, and the queries, sorts and modes over them.

The two engines' readers: fixtures/src/Fuzz{Geo,Joins,Facets,Grouping}.java and
crates/lucene-search-integration/examples/query_fuzz.
"""

import math
import re
import struct

RELATIONS = ("INTERSECTS", "INTERSECTS", "WITHIN", "DISJOINT", "CONTAINS")
SCORE_MODES = ("None", "Avg", "Max", "Total", "Min")


def ring(points):
    return ";".join(f"{a} {b}" for a, b in points)


class Geo:
    """Points and geometries around a few places, so that they meet."""

    def __init__(self, r):
        self.r = r
        places = [(0.0, 0.0), (89.5, 10.0), (-89.9, 0.0), (10.0, 179.9), (-20.0, -179.95),
                  (48.1, 11.5), (37.7, -122.4)]
        self.places = r.sample(places, r.randint(1, 4))

    def near(self, spread=None):
        r = self.r
        lat, lon = r.choice(self.places)
        spread = spread or 10 ** r.uniform(-3, 1.3)
        lat = min(90.0, max(-90.0, lat + r.gauss(0, spread)))
        lon = (lon + r.gauss(0, spread) + 180) % 360 - 180
        return (float(round(lat)), float(round(lon))) if r.random() < 0.1 else (lat, lon)

    def flat(self):
        """An x and a y."""
        a, b = self.near()
        return float(f"{a:.6g}"), float(f"{b:.6g}")

    def cells(self):
        r, out = self.r, []
        for _ in range(r.choice((0, 1, 1, 1, 2))):
            out.append("ll={},{}".format(*self.near()))
        for _ in range(r.choice((0, 1, 1, 2))):
            out.append("xy={},{}".format(*self.flat()))
        if r.random() < 0.8:
            out.append("g3={},{}".format(*self.near()))
        if r.random() < 0.7:
            out.append("shape=" + self.geometry("PLG", False))
        if r.random() < 0.7:
            out.append("xs=" + self.geometry("PLG", True))
        return out

    def star(self, flat, hole=True):
        r = self.r
        lat, lon = self.flat() if flat else self.near()
        reach = 10 ** r.uniform(-2.5, 1.3)
        n = r.randint(3, 12)
        low = r.choice((0.4, 1.0))

        def corners(size):
            out = []
            for k in range(n):
                t = 2 * math.pi * (k + r.uniform(0, 0.5)) / n
                d = size * r.uniform(low, 1)
                a, b = lat + d * math.sin(t), lon + d * math.cos(t)
                if not flat:
                    a, b = min(90.0, max(-90.0, a)), min(180.0, max(-180.0, b))
                out.append((float(f"{a:.7g}"), float(f"{b:.7g}")))
            return ring([*out, out[0]])

        rings = [corners(reach)]
        if hole and r.random() < 0.2:
            rings.append(corners(reach * 0.1))
        return "G:" + "|".join(rings)

    def box(self, flat):
        """Its low and high latitudes, then longitudes (or its x, then y)."""
        r = self.r
        lat, lon = self.flat() if flat else self.near()
        h, w = 10 ** r.uniform(-2.5, 1.8), 10 ** r.uniform(-2.5, 2)
        if flat:
            return [f"{v:.6g}" for v in (lat - h, lat + h, lon - w, lon + w)]
        if r.random() < 0.05:
            return ["-90.0", "90.0", "-180.0", "180.0"]
        west, east = ((x + 180) % 360 - 180 for x in (lon - w, lon + w))
        return [str(v) for v in (max(-90.0, lat - h), min(90.0, lat + h), west, east)]

    def reach(self, flat):
        r = self.r
        if r.random() < 0.05:
            return "0.0" if not flat else "0.001"
        return f"{10 ** (r.uniform(-2, 2) if flat else r.uniform(0, 7.2)):.6g}"

    def geometry(self, kinds, flat):
        r = self.r
        kind = r.choice(kinds)
        point = self.flat if flat else self.near
        if kind == "P":
            spec = "P:{},{}".format(*point())
        elif kind == "L":
            a, b = point()
            step = 10 ** r.uniform(-2, 1)
            line = [(a, b)]
            for _ in range(r.randint(1, 5)):
                a, b = a + r.gauss(0, step), b + r.gauss(0, step)
                if not flat:
                    a, b = min(90.0, max(-90.0, a)), min(180.0, max(-180.0, b))
                line.append((float(f"{a:.7g}"), float(f"{b:.7g}")))
            spec = "L:" + ring(line)
        elif kind == "G":
            spec = self.star(flat)
        elif kind == "C":
            spec = "C:{},{},{}".format(*point(), self.reach(flat))
        else:
            spec = "R:" + ",".join(self.box(flat))
        return spec.replace(" ", "_")

    def geometries(self, kinds, flat):
        n = self.r.choice((1, 1, 1, 2, 3))
        return "_+_".join(self.geometry(kinds, flat) for _ in range(n))

    def path(self):
        """A path's latitudes, its longitudes and its width."""
        r = self.r
        points = [self.near(10 ** r.uniform(-1, 1)) for _ in range(r.randint(1, 4))]
        return [";".join(str(p[k]) for p in points) for k in (0, 1)] + [self.reach(False)]

    def query(self):
        r = self.r
        op = r.choice((
            "box", "dvbox", "dist", "dvdist", "poly", "dvpoly", "geom", "dvgeom", "feature", "feature",
            "xygeom", "xydvgeom", "xybox", "xydvbox", "xydist", "xydvdist", "sgeom", "sgeom", "sdvgeom",
            "sbox", "sdvbox", "sxygeom", "sxydvgeom", "sxybox", "sxydvbox", "g3dist", "g3box", "g3poly",
            "g3lpoly", "g3path"))
        flat, rel = "xy" in op, r.choice(RELATIONS)
        if op == "feature":
            args = [r.choice((1.0, 2.5)), *self.near(), f"{10 ** r.uniform(1, 6.5):.6g}"]
        elif op == "g3path":
            args = self.path()
        elif op.endswith("poly"):
            stars = r.choice((1, 1, 2))
            args = ["_+_".join(self.star(False).replace(" ", "_") for _ in range(stars))]
        elif op.endswith("dist"):
            args = [*(self.flat() if flat else self.near()), self.reach(flat)]
        elif op.endswith("box"):
            args = self.box(flat)
            args = [rel, *args] if op[0] == "s" else args
        elif op[0] == "x":
            args = [self.geometries("PLGCR", True)]
        else:
            args = [rel, self.geometries("PLGCR", flat)]
        return "~".join(map(str, (op, *args)))

    def sort(self):
        r = self.r
        op = r.choice(("dist", "dist", "xydist", "g3dist", "g3path", "g3odist", "g3obox"))
        if op == "g3path":
            args = self.path()
        elif op == "g3obox":
            args = self.box(False)
        elif op == "xydist":
            args = self.flat()
        else:
            args = self.near() + ((self.reach(False),) if op[0] == "g" else ())
        return "geo:" + "~".join(map(str, (op, *args)))


# --- facets -------------------------------------------------------------------------------


def label(index):
    return index.r.choice(index.words[:20])


def facet_cells(index):
    r, out = index.r, []
    for cell, prefix in (("fc", ""), ("fs", "S")):
        for _ in range(r.choice((0, 1, 1, 2))):
            depth = r.choice((1, 2, 2, 3))
            out.append(f"{cell}={prefix}A/" + "/".join(label(index) for _ in range(depth)))
        if r.random() < 0.7:
            out.append(f"{cell}={prefix}B/{label(index)}")
        for _ in range(r.choice((0, 1, 3))):
            out.append(f"{cell}={prefix}M/{label(index)}")
    for _ in range(r.choice((0, 1, 2))):
        out.append(f"fia=IA:{label(index)}:{r.randint(-3, 9)}")
    for _ in range(r.choice((0, 1, 2))):
        out.append(f"ffa=FA:{label(index)}:{r.choice((0.25, 0.5, 1.5, 3.0, -1.0))}")
    return out


def long_range(index, field):
    draw = index.number if field in ("num", "mnum") else lambda: index.r.randint(-5, 50)
    lo, hi = sorted((draw(), draw()))
    return f"{lo}:{hi}:{index.r.choice((1, 1, 0))}:{index.r.choice((1, 1, 0))}"


def double_range(index):
    r = index.r
    lo, hi = sorted(r.choice((r.uniform(-9, 9), float(r.randint(-3, 3)), 0.0)) for _ in range(2))
    lo, hi = r.choice(((lo, hi), (lo, hi), ("-Infinity", hi), (lo, "Infinity")))
    return f"{lo}:{hi}:{r.choice((1, 1, 0))}:{r.choice((1, 1, 0))}"


def steps(index, prefix):
    r, out = index.r, []
    for _ in range(r.choice((1, 1, 2, 2, 3))):
        dim = r.choice("ABM")
        depth = r.choice((1, 1, 2)) if dim == "A" else 1
        out.append(f"{prefix}{dim}/" + "/".join(label(index) for _ in range(depth)))
    return ";".join(out)


def facet_mode(index):
    r = index.r
    kinds = ["long", "str", "lrange", "lrange", "drange", "sorted"]
    if index.facets:
        kinds += ["taxo", "iassoc", "fassoc", "tscore", "ss", "css", "sideways", "sideways",
                  "sideways", "sideways", "sidesort"]
    kind = r.choice(kinds)
    if kind in ("iassoc", "fassoc", "tscore"):
        return f"facet {kind} {r.choice(('sum', 'max'))}"
    if kind == "long":
        return f"facet long {r.choice(('num', 'mnum', 'sk', 'i'))}"
    if kind == "str":
        return f"facet str {r.choice(('kw', 'tag'))}"
    if kind in ("lrange", "drange"):
        field = r.choice(("num", "mnum", "sk", "i")) if kind == "lrange" else "dd"
        n = r.choice((1, 2, 3, 6))
        ranges = [long_range(index, field) if kind == "lrange" else double_range(index) for _ in range(n)]
        fast = f" | {index.leaf().text()}" if r.random() < 0.3 else ""
        return f"facet {kind} {field} {';'.join(ranges)}{fast}"
    n = r.choice((1, 3, 10, 1000))
    if kind == "sorted":
        return f"facet sorted {r.randint(0, 1)} {n} {index.sort_spec()}"
    over = r.choice(("taxo", "state"))
    path = steps(index, "" if over == "taxo" else "S")
    if kind == "sidesort":
        return f"facet sidesort {over} {r.randint(0, 1)} {n} {index.sort_spec()} {path}"
    if kind == "sideways":
        return f"facet sideways {over} {r.choice(('seq', 'conc', 'atonce'))} {n} {path}"
    return f"facet {kind}"


# --- groups -------------------------------------------------------------------------------


def group_mode(index):
    r = index.r
    kind = r.choice(("gs", "gs", "mgr", "facet", *(("block",) if index.blocks else ())))
    if kind == "facet":
        many = r.randint(0, 1)
        p = {"group": r.choice(("kw", "g2")), "field": "tag" if many else r.choice(("kw", "g2")),
             "mv": many, "prefix": r.choice(("-", "-", index.word()[:1])), "size": r.randint(1, 10),
             "min": r.randint(0, 2), "bycount": r.randint(0, 1), "offset": r.randint(0, 2),
             "limit": r.randint(1, 8)}
        return f"group facet {spec(p)}"

    def order():
        return r.choice(("REL", "REL", "IDX", *(index.sort_spec() for _ in range(5))))

    p = {"gs": order(), "ws": order(), "go": r.randint(0, 2), "gl": r.randint(1, 6),
         "gdo": r.randint(0, 2), "gdl": r.randint(1, 4)}
    if kind == "block":
        return f"group block {spec(p | {'sliced': r.randint(0, 1)})}"
    # Lucene reads a score range's groups only where the search keeps scores.
    by_score = kind == "gs" and p["gs"] == "REL" and r.random() < 0.2
    p["sel"] = "dscore:0.0:0.25:2.0" if by_score else selector(index)
    p["ign"] = int(r.random() < 0.25)
    if kind == "mgr":
        more = {"ms": r.randint(0, 1), "smm": r.choice(("None", "Total", "Avg")), "sliced": r.randint(0, 1)}
        return f"group mgr {spec(p | more)}"
    # Replayed without scores, a cache hands a range selector no scorer to read by.
    scored = 1 if not p["sel"].startswith("term") else r.randint(0, 1)
    cache = "none" if by_score else r.choice(("none", "none", f"docs:{r.choice((5, 100000))}:{scored}", "mb:4.0:1"))
    more = {"ms": 1 if by_score else r.randint(0, 1), "ag": r.randint(0, 1), "ah": r.randint(0, 1), "cache": cache}
    return f"group gs {spec(p | more)}"


def spec(p):
    return ";".join(f"{k}={v}" for k, v in p.items())


def selector(index):
    r = index.r
    kind = r.choice(("term", "term", "long", "double"))
    if kind == "term":
        return f"term:{r.choice(('kw', 'g2'))}"
    if kind == "long":
        width = max(1, index.spread // r.choice((3, 10)))
        low = r.choice((0, -index.spread // 4))
        return f"long:num:{low}:{width}:{low + width * r.randint(2, 5)}"
    width = r.choice((0.5, 1.0, 3.0))
    low = r.choice((-3.0, 0.0, -0.5))
    return f"double:dd:{low}:{width}:{low + width * r.randint(2, 5)}"


# --- joins --------------------------------------------------------------------------------


def join_sort(index):
    r = index.r
    field, kind = r.choice((("num", "long"), ("mnum", "long"), ("i", "int"), ("kw", "string"), ("tag", "string")))

    def missing():
        return r.choice(("null", "first", "last") if kind == "string" else ("null", "null", "7", "-3"))

    orders = "~".join(r.choice(("asc", "desc")) for _ in range(2))
    return f"join:{field}~{kind}~{orders}~{missing()}~{missing()}"


def join_query(index, node, inner):
    """A join of the two sides `inner` makes up; a block's are kept to their kind."""
    r = index.r

    def side(kind):
        q = node("BQ", (0,), groups=[[inner()], [node("T", ("kind", kind))], [], []])
        q.side = True
        return q

    mode = r.choice(SCORE_MODES)
    if index.blocks and r.random() < 0.75:
        op = r.choice(("TP", "TP", "TP", "TC", "TC", "PC", "PCS"))
        if op == "TP":
            return node("TP", (mode,), groups=[[side("child")]])
        if op == "TC":
            return node("TC", groups=[[side("parent")]])
        if op == "PC":
            return node("PC", (r.randrange(index.docs),), groups=[[side("child")]])
        return node("PCS", (r.randint(1, 4),), groups=[[side("parent")], [side("child")]])
    op = r.choice(("JT", "JT", "JN", "JN", "JG"))
    if op == "JT":
        many = r.choice(("tag", "kw")), r.choice(("tag", "kw"))
        return node("JT", (many[0], int(many[0] == "tag"), many[1], mode), groups=[[inner()]])
    if op == "JN":
        kind = r.choice(("long", "long", "int"))
        one = r.choice(("num", "mnum")) if kind == "long" else "i"
        to = r.choice(("num", "mnum")) if kind == "long" else "i"
        return node("JN", (one, int(one != "num"), to, kind, mode), groups=[[inner()]])
    low, high = r.choice(((0, 2147483647), (0, 2147483647), (2, 2147483647), (1, 2)))
    return node("JG", (mode, low, high), groups=[[inner()], [inner()]])


# --- comparing and cutting down -----------------------------------------------------------

OPAQUE = ("facet", "group", "nearest")


def group_values(text):
    """A group's sort values, all as longs: this port has a custom key's no other way."""
    def sortable(m):
        bits = int(m[1], 16)
        return f"l:{(bits ^ (2**63 - 1)) - 2**64 if bits >> 63 else bits}"
    return re.sub(r"\bd:([0-9a-f]+)", sortable, re.sub(r"\bi:(?=-?\d)", "l:", text))


def close_doubles(a, b, sort):
    """Whether two geo3d distances of `sort`, their bits as longs, agree: the sines the JVM's own code
    gives differ from Java's in the last bit. The distance to a small shape's edge magnifies that: moving
    the centre of a circle of 2 m by one bit moves it by 7 mm, 100 km away."""
    a, b = (struct.unpack(">d", struct.pack(">q", int(v)))[0] for v in (a, b))
    return math.isclose(a, b, rel_tol=1e-9, abs_tol=0.1 if "geo:g3o" in sort else 0)


def without_total(text):
    """A range count's answer without its dim's own value: over a segment where the fast match has a scorer
    but no hit, Lucene still adds every hit of the search to it."""
    return re.sub(r"(\S+\|\|)i\d+\|", r"\1*|", text)


def compare(java, rust, close, mode):
    """None, `rounding` when only numbers' last digits differ, or `answer`. `close` compares two
    scores' bits."""
    java, rust = group_values(java), group_values(rust)
    if " | " in mode:
        java, rust = without_total(java), without_total(rust)
    if java == rust:
        return None
    a, b = (re.split(r"([ ,;:|=(){}#/\[\]]+)", s) for s in (java, rust))
    if len(a) != len(b):
        return "answer"
    for x, y in zip(a, b):
        if x != y and not ("geo:g3" in mode and re.fullmatch(r"-?\d{15,} -?\d{15,}", f"{x} {y}") and close_doubles(x, y, mode)):
            x, y = (re.fullmatch(r"f?([0-9a-f]{7,8})", v) for v in (x, y))
            if not x or not y or not close(x[1], y[1]):
                return "answer"
    return "rounding"


PLAIN = {"gs": "REL", "ws": "REL", "go": "0", "gdo": "0", "gdl": "1", "gl": "1", "ms": "0", "ag": "0",
         "ah": "0", "ign": "0", "cache": "none", "sel": "term:kw", "prefix": "-", "sliced": "0", "min": "0",
         "offset": "0", "smm": "None"}


def simpler_modes(mode):
    mode, _, fast = mode.partition(" | ")
    m = mode.split(" ")
    if fast:
        yield mode
    tail = f" | {fast}" if fast else ""
    if m[0] == "group":
        parts = m[2].split(";")
        for i, part in enumerate(parts):
            k, v = part.split("=")
            tries = [PLAIN[k]] if k in PLAIN and v != PLAIN[k] else []
            if k in ("gs", "ws"):
                tries += v.split(",") if "," in v else []
            for t in tries:
                yield f"group {m[1]} {';'.join([*parts[:i], f'{k}={t}', *parts[i + 1:]])}"
    elif m[0] == "facet" and len(m) > 3:
        for i in range(3, len(m)):
            for sep in (";", ","):
                items = m[i].split(sep)
                for k in range(len(items)) if len(items) > 1 else ():
                    yield " ".join([*m[:i], sep.join(items[:k] + items[k + 1:]), *m[i + 1:]]) + tail
