#!/usr/bin/env python3
"""Confluence-style corpus and query set for the full-text + vector bench (see README.md).

  python3 -I gen.py DIR [--files 2] [--spaces 100] [--restricted 0.01] [--instances 20]

Source: Cohere's `wikipedia-2023-11-embed-multilingual-v3` English parquet files (Wikipedia
passages with a 1024-dim unit embedding each), pinned to one dataset revision and SHA-256.
Every article becomes a page (its first passages are the body, its first passage's embedding
the page vector), its later passages become comments on that page, and runs of whole articles
become long attachments ("PDF" text, a few to dozens of pages). Pages hang in a tree per space;
1% of pages carry a view restriction that their descendants, comments and attachments inherit.
Every 100th passage is held out of the corpus and used as a query (its words and its vector).

Writes into DIR:
  docs.tsv     id type space page parent ancestors acl labels creator created updated title body
               (lists comma separated, empty = none; dates epoch millis)
  vec.f32      one little-endian float32[1024] per docs.tsv line, same order
  qvec.f32     the held-out query vectors
  shapes.json  the query instances, engine-neutral (run.py turns them into the engine drivers'
               line protocol and into OpenSearch requests)
  meta.json    counts, personas, source files and hashes
Same inputs give the same bytes.
"""
import argparse
import collections
import hashlib
import json
import os
import random
import re
import sys
import urllib.request

import numpy as np
import pyarrow.parquet as pq

REV = "ade45fb52bd549f5e8c065636fe4160a43c2af36"
URL = "https://huggingface.co/datasets/CohereLabs/wikipedia-2023-11-embed-multilingual-v3/resolve/" + REV + "/en/{:04d}.parquet"
SHA = {
    0: "2c6abfffa7dd336113251b3e6f3fe4ee16688ead7c67b99593cbadc5589e28b3",
    1: "1ce373d5730494429a64a0f788c62f71226ded2bc670aaf9399204e91e544c3b",
    2: "57ea548a95cc455997ee70ecdac98e19641e3c1db51cd45a4d52cc9017be87b8",
    3: "fe5a8e01a3dba351c000fa019340ee8162880c0927dda2fab59ce802d830ea48",
    4: "5240dfc163f58b540fa0647f064a2cdda02d9c981e9268ef4a3319fd9b042e73",
    5: "17f2357bbb91c068e5eaf15ade457ff6603c2cdbd757d21270912b48ad4d3062",
}
DIM = 1024
PAGE_PASSAGES = 6          # passages in a page body
MAX_COMMENTS = 8           # later passages that become comments
ATTACH_EVERY = 12          # about one article in this many starts an attachment run
DAY = 86_400_000
T0 = 1_420_070_400_000     # 2015-01-01
TOK = re.compile(r"[a-z]+")
STOP = set("""a an and are as at be been but by for from had has have he her his i in into is it its of on or
that the their there they this to was were which who will with not after also all other more most such than
then these some can one two first new may only over when where while would between during about under each those
many being made what them because both since through before until three four five years year time later known
used including became however several well called back three part""".split())


def fetch(path, i):
    if os.path.isfile(path) and sha256(path) == SHA[i]:
        return
    tmp = path + ".part"
    with urllib.request.urlopen(URL.format(i)) as r, open(tmp, "wb") as f:
        while True:
            b = r.read(1 << 20)
            if not b:
                break
            f.write(b)
    if sha256(tmp) != SHA[i]:
        sys.exit("checksum mismatch for " + URL.format(i))
    os.replace(tmp, path)


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for b in iter(lambda: f.read(1 << 22), b""):
            h.update(b)
    return h.hexdigest()


def clean(s):
    return s.replace("\t", " ").replace("\n", " ").replace("\r", " ")


def articles(paths):
    """(title, [(text, emb)]) per article, in file order."""
    for p in paths:
        t = pq.read_table(p, columns=["url", "title", "text", "emb"])
        urls, titles, texts = t.column("url").to_pylist(), t.column("title").to_pylist(), t.column("text").to_pylist()
        embs = t.column("emb").combine_chunks()
        flat = np.asarray(embs.values.to_numpy(zero_copy_only=False), dtype=np.float32).reshape(-1, DIM)
        start = 0
        for i in range(1, len(urls) + 1):
            if i == len(urls) or urls[i] != urls[start]:
                yield titles[start], [(texts[j], flat[j]) for j in range(start, i)]
                start = i


def unit(v):
    n = float(np.linalg.norm(v))
    return (v / n).astype(np.float32) if n > 0 else v.astype(np.float32)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("dir")
    ap.add_argument("--files", type=int, default=2, choices=sorted(SHA))
    ap.add_argument("--spaces", type=int, default=100)
    ap.add_argument("--restricted", type=float, default=0.01, help="share of pages with a view restriction")
    ap.add_argument("--groups", type=int, default=50)
    ap.add_argument("--instances", type=int, default=20, help="query instances per shape")
    a = ap.parse_args()
    os.makedirs(a.dir, exist_ok=True)
    cache = os.environ.get("CONF_CACHE", os.path.join(a.dir, "src"))
    os.makedirs(cache, exist_ok=True)
    paths = []
    for i in range(a.files):
        p = os.path.join(cache, "en-%04d.parquet" % i)
        fetch(p, i)
        paths.append(p)

    rnd = random.Random(42)
    space_w = [1 / (k + 1) ** 0.8 for k in range(a.spaces)]
    users = ["u%03d" % k for k in range(500)]
    user_w = [1 / (k + 1) ** 0.9 for k in range(len(users))]
    labels = ["lbl%03d" % k for k in range(200)]
    label_w = [1 / (k + 1) for k in range(len(labels))]

    # per space: list of page ids in creation order, their depth, ancestors, acl
    tree = {s: [] for s in range(a.spaces)}
    pinfo = {}           # page id -> (space, ancestors list, acl list, created)
    children = collections.Counter()
    descendants = collections.Counter()
    out = open(os.path.join(a.dir, "docs.tsv"), "w", encoding="utf-8")
    vec = open(os.path.join(a.dir, "vec.f32"), "wb")
    qv = []
    qtext = []
    df = collections.Counter()
    ndocs = collections.Counter()
    attach_run = []      # articles collected for the next attachment
    attach_target = 0
    held = 0

    def emit(doc_id, typ, space, page, parent, anc, acl, lbls, creator, created, updated, title, body, v):
        out.write("\t".join([doc_id, typ, "S%03d" % space, page, parent, ",".join(anc), ",".join(acl), ",".join(lbls),
                             creator, str(created), str(updated), clean(title), clean(body)]) + "\n")
        vec.write(unit(v).astype("<f4").tobytes())
        ndocs[typ] += 1

    last_page = None
    for title, ps in articles(paths):
        # hold out every 100th passage as a query
        kept = []
        for text, e in ps:
            held += 1
            if held % 100 == 0:
                qv.append(unit(e))
                qtext.append(text)
            else:
                kept.append((text, e))
        if not kept:
            continue
        if attach_target:
            attach_run.append((title, kept))
            if len(attach_run) >= attach_target:
                n = ndocs["attachment"]
                sp, anc, acl, pc = pinfo[last_page]
                body = " ".join(t for _, k in attach_run for t, _ in k)
                v = np.mean([e for _, k in attach_run for _, e in k[:8]], axis=0)
                created = pc + rnd.randrange(1, 400) * DAY
                emit("a%d" % n, "attachment", sp, last_page, "", anc + [last_page], acl, [], rnd.choices(users, user_w)[0],
                     created, created, "%s.pdf" % attach_run[0][0], body, v)
                attach_run, attach_target = [], 0
            continue
        if last_page is not None and rnd.randrange(ATTACH_EVERY) == 0:
            attach_target = rnd.choice([2, 3, 4, 6, 8, 12, 20])
            attach_run = [(title, kept)]
            continue

        n = len(pinfo)
        pid = "p%d" % n
        sp = rnd.choices(range(a.spaces), space_w)[0]
        pages = tree[sp]
        if not pages or rnd.random() < 0.1:
            parent, anc = "", []
        else:
            # mostly under a recent page: deep, uneven trees like real spaces
            par = pages[max(0, len(pages) - 1 - int(rnd.expovariate(1 / 30)))] if rnd.random() < 0.7 else rnd.choice(pages)
            parent, anc = par, pinfo[par][1] + [par]
            if len(anc) > 12:
                parent, anc = anc[-2], anc[:-1]
        acl = pinfo[parent][2] if parent else ["all"]
        if rnd.random() < a.restricted:
            acl = ["g%d" % rnd.randrange(a.groups)]
        created = T0 + rnd.randrange(0, 3650) * DAY + rnd.randrange(DAY)
        updated = created + int(rnd.expovariate(1 / 200)) * DAY
        lbls = sorted(set(rnd.choices(labels, label_w, k=rnd.randrange(0, 4))))
        body = " ".join(t for t, _ in kept[:PAGE_PASSAGES])
        emit(pid, "page", sp, pid, parent, anc, acl, lbls, rnd.choices(users, user_w)[0], created, updated, title, body, kept[0][1])
        for w in set(TOK.findall(body.lower())):
            df[w] += 1
        pinfo[pid] = (sp, anc, acl, created)
        pages.append(pid)
        if parent:
            children[parent] += 1
        for x in anc:
            descendants[x] += 1
        last_page = pid
        t = created
        for j, (text, e) in enumerate(kept[PAGE_PASSAGES:PAGE_PASSAGES + MAX_COMMENTS]):
            t += rnd.randrange(1, 30 * DAY)
            emit("c%d" % ndocs["comment"], "comment", sp, pid, "", anc + [pid], acl, [], rnd.choices(users, user_w)[0], t, t,
                 "", text, e)
    out.close()
    vec.close()
    np.asarray(qv, dtype="<f4").tofile(os.path.join(a.dir, "qvec.f32"))

    # personas: member sees 90% of spaces + 5 groups; guest 4 mid-sized spaces + 1 group; admin everything
    sp_all = ["S%03d" % s for s in range(a.spaces)]
    member_spaces = [s for i, s in enumerate(sp_all) if i % 10 != 3]
    guest_spaces = [sp_all[i] for i in (7, 19, 33, 61) if i < a.spaces]
    personas = {"member": {"spaces": member_spaces, "acl": ["all", "g1", "g7", "g12", "g20", "g33"]},
                "guest": {"spaces": guest_spaces, "acl": ["all", "g7"]}, "admin": None}
    shapes = make_shapes(a, rnd, qtext, df, len(pinfo), pinfo, children, descendants, personas)
    json.dump(shapes, open(os.path.join(a.dir, "shapes.json"), "w"), indent=0)
    restricted = sum(1 for p in pinfo.values() if p[2] != ["all"])
    meta = {"docs": dict(ndocs), "total": sum(ndocs.values()), "dim": DIM, "queries": len(qv),
            "pages_with_restricted_view": restricted, "personas": personas,
            "source": {"revision": REV, "files": {os.path.basename(p): SHA[i] for i, p in enumerate(paths)}},
            "args": vars(a)}
    json.dump(meta, open(os.path.join(a.dir, "meta.json"), "w"), indent=1)
    print(json.dumps({k: meta[k] for k in ("docs", "total", "queries", "pages_with_restricted_view")}))


def make_shapes(a, rnd, qtext, df, npages, pinfo, children, descendants, personas):
    """Query instances per shape. A text query is 2-3 words of a held-out passage whose page
    frequency is between 0.05% and 10% (what a person types), a phrase two adjacent such words."""
    lo, hi = max(3, npages // 2000), npages // 10
    ok = lambda w: w not in STOP and len(w) > 3 and lo <= df[w] <= hi
    words, phrases = [], []
    for t in qtext:
        ws = TOK.findall(t.lower())
        good = [w for w in dict.fromkeys(ws) if ok(w)]
        if len(good) >= 3:
            words.append(good[:rnd.choice([2, 3])])
        for x, y in zip(ws, ws[1:]):
            if ok(x) and ok(y):
                phrases.append([x, y])
                break
    title_words = sorted({w for w in df if ok(w) and len(w) >= 6})
    big = [p for p, c in descendants.most_common() if c >= 20]
    parents = [p for p, c in children.items() if c >= 3]
    commented = [p for p in pinfo]
    spaces = ["S%03d" % s for s in range(a.spaces)]
    n = a.instances
    pick = lambda xs: [xs[i] for i in rnd.sample(range(len(xs)), min(n, len(xs)))]
    qi = list(range(len(qtext)))
    S = []

    def add(name, group, items):
        S.append({"name": name, "group": group, "items": items})

    def text(ws):
        return {"text": ws}

    W = pick(words)
    add("search_member", "fts", [dict(text(w), persona="member") for w in W])
    add("search_guest", "fts", [dict(text(w), persona="guest") for w in W])
    add("search_admin", "fts", [dict(text(w), persona="admin") for w in W])
    add("phrase_member", "fts", [{"phrase": p, "persona": "member"} for p in pick(phrases)])
    add("search_in_space", "fts", [dict(text(w), persona="member", space=rnd.choice(spaces[:20])) for w in pick(words)])
    add("search_in_subtree", "fts", [dict(text(w), persona="member", ancestor=rnd.choice(big)) for w in pick(words)])
    add("search_attachments", "fts", [dict(text(w), persona="member", type="attachment") for w in pick(words)])
    add("count_member", "fts", [dict(text(w), persona="member", count=True) for w in pick(words)])
    add("title_prefix", "fts", [{"prefix": w[:4], "persona": "member"} for w in pick(title_words)])
    add("title_fuzzy", "fts", [{"fuzzy": w[:2] + w[3] + w[2] + w[4:], "persona": "member"} for w in pick(title_words)])
    add("facet_space", "fts", [dict(text(w), persona="member", agg="space") for w in pick(words)])
    add("facet_creator", "fts", [dict(text(w), persona="member", agg="creator") for w in pick(words)])
    add("comments_of_page", "nav", [{"page": p, "type": "comment", "sort": ["created", "asc"], "persona": "member"} for p in pick(commented)])
    add("children_of_page", "nav", [{"parent": p, "sort": ["title_kw", "asc"], "persona": "member"} for p in pick(parents)])
    add("recent_in_space", "nav", [{"space": s, "sort": ["updated", "desc"], "persona": "member"} for s in pick(spaces[:40])])
    add("recent_by_label", "nav", [{"label": "lbl%03d" % rnd.randrange(30), "sort": ["updated", "desc"], "persona": "member"} for _ in range(n)])
    Q = pick(qi)
    add("knn_admin", "vector", [{"knn": q, "persona": "admin"} for q in Q])
    add("knn_member", "vector", [{"knn": q, "persona": "member"} for q in Q])
    add("knn_guest", "vector", [{"knn": q, "persona": "guest"} for q in Q])
    add("knn_in_space", "vector", [{"knn": q, "persona": "member", "space": rnd.choice(spaces[:20])} for q in pick(qi)])
    add("knn_in_subtree", "vector", [{"knn": q, "persona": "member", "ancestor": rnd.choice(big)} for q in pick(qi)])
    add("knn_attachments", "vector", [{"knn": q, "persona": "member", "type": "attachment"} for q in pick(qi)])
    add("knn_pages", "vector", [{"knn": q, "persona": "member", "type": "page"} for q in pick(qi)])
    HQ = [i for i in qi if i < len(qtext)]
    hyb = []
    for q in rnd.sample(HQ, len(HQ)):
        ws = [w for w in dict.fromkeys(TOK.findall(qtext[q].lower())) if ok(w)]
        if len(ws) >= 2:
            hyb.append({"knn": q, "text": ws[:3], "persona": "member"})
        if len(hyb) == n:
            break
    add("hybrid_member", "hybrid", hyb)
    return S


if __name__ == "__main__":
    main()
