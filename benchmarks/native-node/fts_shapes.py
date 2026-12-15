"""Shape set for wiki_bench.py (BENCH_EXT=fts_shapes): full-text search patterns on English Wikipedia articles.

Index `fts`: title, text (text), cat (keyword, 20 values), n (long), views (integer, skewed), ts (date, 10 years).
Patterns: term, match OR/AND/msm, phrase and slop, bool, multi_match, combined_fields, fuzzy, prefix/wildcard/regexp,
range + text, keyword filters, sorted, size 0 counts, track_total_hits, highlight, aggs under a text query, deep paging,
query_string, fetch sizes.

  python3 -I wiki_bench.py prep PARQUET /data/wiki N         (the plain wiki prep first)
  BENCH_EXT=fts_shapes python3 -I wiki_bench.py prep /data/wiki /data/fts
  then wiki-ab.sh with OUT_DIR=/data/fts BENCH_EXT=fts_shapes TAG=fts
"""
import datetime
import glob
import json
import os
import random
import re

INDEX = "fts"
SIZE = int(os.environ.get("SIZE", "10"))
NQ = int(os.environ.get("NQ", "60"))
TOK = re.compile(r"[a-z0-9]+")
MAPPING = {"properties": {"title": {"type": "text"}, "text": {"type": "text"}, "n": {"type": "long"}, "cat": {"type": "keyword"},
                          "views": {"type": "integer"}, "ts": {"type": "date"}}}
DAY0 = 16436


def _date(n):
    return (datetime.date(1970, 1, 1) + datetime.timedelta(days=DAY0 + (n * 7919) % 3650)).isoformat() + "T00:00:00Z"


def _typo(q, rnd):
    out = []
    for w in q.split():
        if len(w) > 4 and rnd.random() < 0.7:
            i = rnd.randrange(1, len(w) - 1)
            w = w[:i] + w[i + 1] + w[i] + w[i + 2:]
        out.append(w)
    return " ".join(out)


def prep(a):
    src, out = a[0], a[1]
    os.makedirs(out, exist_ok=True)
    rnd = random.Random(7)
    WQ = json.load(open(os.path.join(src, "queries.json")))
    batch, files = [], []

    def flush():
        p = os.path.join(out, "bulk-%05d.ndjson" % len(files))
        open(p, "w").write("\n".join(batch) + "\n")
        files.append(p)
        batch.clear()

    for f in sorted(glob.glob(os.path.join(src, "bulk-*.ndjson"))):
        L = open(f).read().split("\n")
        for i in range(1, len(L) - 1, 2):
            d = json.loads(L[i])
            n = d["n"]
            d["views"] = int(10 ** (1 + (n * 2654435761 % 1000) / 250.0))  # 10 .. 10^5, log-uniform
            d["ts"] = _date(n)
            batch.append('{"index":{"_id":"%d"}}' % n)
            batch.append(json.dumps(d, separators=(",", ":")))
            if len(batch) >= 1000:
                flush()
    if batch:
        flush()
    P = lambda k: WQ[k]
    mid, freq, rare = P("term mid"), P("term frequent"), P("term rare")
    mixed = P("match frequent+mid (OR)") + P("match 2 mid (OR)") + P("match 4 mixed (OR)")
    rnd.shuffle(mixed)
    mixed = mixed[:NQ * 2]
    frag = P("fragments 6 words (OR)")
    ph2, ph3, bi = P("phrase 2 words (real)"), P("phrase 3 words (real)"), P("phrase 2 words (frequent bigram)")
    tit = P("titles on text (OR)")
    Q = {}
    Q["floor: match_none size 0"] = ["x"] * NQ
    Q["term frequent"] = freq
    Q["term mid"] = mid
    Q["term rare"] = rare
    Q["match 2 mid (OR)"] = P("match 2 mid (OR)")
    Q["match frequent+mid (OR)"] = P("match frequent+mid (OR)")
    Q["match 4 mixed (OR)"] = P("match 4 mixed (OR)")
    Q["match frequent+mid (AND)"] = P("match frequent+mid (AND)")
    Q["match fragments 6 words (OR)"] = frag
    Q["match fragments 6 words (AND)"] = frag
    Q["match fragments msm 75%"] = frag
    Q["phrase 2 words"] = ph2
    Q["phrase 3 words"] = ph3
    Q["phrase frequent bigram"] = bi
    Q["phrase 3 words slop 2"] = ph3
    Q["bool must+should+must_not"] = P("bool must+should+must_not")
    Q["bool should x3 + filter cat"] = [json.dumps([m, m2]) for m, m2 in zip(mid, reversed(mid))]
    Q["multi_match best_fields title^3,text"] = mixed
    Q["multi_match cross_fields"] = mixed
    Q["multi_match most_fields"] = mixed
    Q["combined_fields title^3,text"] = mixed
    Q["fuzzy match AUTO (typos)"] = [_typo(q, rnd) for q in P("match 2 mid (OR)")]
    Q["fuzzy term AUTO"] = [_typo(w, rnd) for w in mid]
    Q["prefix (4 chars)"] = [w[:4] for w in mid]
    Q["wildcard trailing (pre*)"] = [w[:3] for w in mid]
    Q["wildcard leading (*suffix)"] = [w[-4:] for w in mid]
    Q["regexp (prefix.*suffix)"] = [w[:3] + ".*" + w[-2:] for w in mid]
    Q["title match_phrase_prefix"] = [(" ".join(TOK.findall(t.lower())[:2]))[:-1] or "ab" for t in tit]
    Q["text + range ts (1 year)"] = mixed
    Q["text + range views (>=10000)"] = mixed
    Q["text + filter cat term"] = mixed
    Q["text + filter cat terms (10 of 20)"] = mixed
    Q["text + 3 filters (cat, ts, views)"] = mixed
    Q["filters only (cat + ts range, sorted by ts)"] = [str(i) for i in range(NQ)]
    Q["text sorted by n desc"] = mixed
    Q["text sorted by ts desc, _score"] = mixed
    Q["text sorted by cat, n"] = mixed
    Q["match_all sorted by views desc"] = [str(i) for i in range(NQ)]
    Q["count size 0 (term)"] = freq
    Q["count size 0 (match OR 2 terms)"] = P("match 2 mid (OR)")
    Q["track_total_hits true (match OR, size 10)"] = mixed
    Q["track_total_hits true (fragments OR)"] = frag
    Q["match size 100"] = mixed
    Q["match size 10 + _source false"] = mixed
    Q["match size 10 + _source [title]"] = mixed
    Q["match size 10 + stored full _source"] = mixed
    Q["highlight unified (text, 3x150)"] = mixed
    Q["highlight unified (title+text)"] = tit
    Q["aggs terms cat under text (size 0)"] = mixed
    Q["aggs date_histogram year under text (size 0)"] = mixed
    Q["aggs stats views under text (size 0)"] = mixed
    Q["aggs terms cat + avg views under text"] = mixed
    Q["aggs filter text + terms cat (post-filter-like)"] = mixed
    Q["deep paging from 1000"] = freq
    Q["deep paging from 9000"] = freq
    Q["search_after sorted by n (page 50)"] = freq
    Q["query_string (a AND b OR \"phrase\")"] = [json.dumps([p, m.split()[0]]) for p, m in zip(ph2 * 3, mixed)]
    Q["simple_query_string"] = mixed
    Q["match_phrase + highlight"] = ph3
    json.dump(Q, open(os.path.join(out, "queries.json"), "w"), indent=1)
    print(f"{len(files)} bulk files, {len(Q)} shapes")


USER_CATS = ["c%d" % i for i in range(0, 20, 2)]


def body_for(name, q):
    b = {"size": SIZE}
    mm = lambda t: {"match": {"text": q}} if t == "m" else None
    if name.startswith("floor"):
        return {"size": 0, "query": {"match_none": {}}}
    if name.startswith("term "):
        b["query"] = {"match": {"text": q}}
    elif name.startswith("match fragments 6 words (AND)") or name.endswith("(AND)"):
        b["query"] = {"match": {"text": {"query": q, "operator": "and"}}}
    elif "msm 75%" in name:
        b["query"] = {"match": {"text": {"query": q, "minimum_should_match": "75%"}}}
    elif name.startswith("match "):
        b["query"] = {"match": {"text": q}}
    elif name == "phrase 3 words slop 2":
        b["query"] = {"match_phrase": {"text": {"query": q, "slop": 2}}}
    elif name.startswith("phrase "):
        b["query"] = {"match_phrase": {"text": q}}
    elif name.startswith("bool must+should"):
        x, y, z = json.loads(q)
        b["query"] = {"bool": {"must": {"match": {"text": x}}, "should": {"match": {"text": y}}, "must_not": {"match": {"text": z}}}}
    elif name.startswith("bool should x3"):
        x, y = json.loads(q)
        b["query"] = {"bool": {"should": [{"match": {"text": x}}, {"match": {"title": y}}, {"match": {"text": y}}], "minimum_should_match": 1,
                               "filter": {"term": {"cat": "c3"}}}}
    elif name.startswith("multi_match best"):
        b["query"] = {"multi_match": {"query": q, "fields": ["title^3", "text"]}}
    elif name.startswith("multi_match cross"):
        b["query"] = {"multi_match": {"query": q, "fields": ["title^3", "text"], "type": "cross_fields"}}
    elif name.startswith("multi_match most"):
        b["query"] = {"multi_match": {"query": q, "fields": ["title^3", "text"], "type": "most_fields"}}
    elif name.startswith("combined_fields"):
        b["query"] = {"combined_fields": {"query": q, "fields": ["title^3", "text"]}}
    elif name.startswith("fuzzy match"):
        b["query"] = {"match": {"text": {"query": q, "fuzziness": "AUTO"}}}
    elif name.startswith("fuzzy term"):
        b["query"] = {"fuzzy": {"text": {"value": q, "fuzziness": "AUTO"}}}
    elif name.startswith("prefix"):
        b["query"] = {"prefix": {"text": q}}
    elif name.startswith("wildcard trailing"):
        b["query"] = {"wildcard": {"text": q + "*"}}
    elif name.startswith("wildcard leading"):
        b["query"] = {"wildcard": {"text": "*" + q}}
    elif name.startswith("regexp"):
        b["query"] = {"regexp": {"text": q}}
    elif name.startswith("title match_phrase_prefix"):
        b["query"] = {"match_phrase_prefix": {"title": {"query": q, "max_expansions": 50}}}
    elif name.startswith("text + range ts"):
        b["query"] = {"bool": {"must": {"match": {"text": q}}, "filter": {"range": {"ts": {"gte": "2018-01-01", "lt": "2019-01-01"}}}}}
    elif name.startswith("text + range views"):
        b["query"] = {"bool": {"must": {"match": {"text": q}}, "filter": {"range": {"views": {"gte": 10000}}}}}
    elif name.startswith("text + filter cat term"):
        b["query"] = {"bool": {"must": {"match": {"text": q}}, "filter": {"term": {"cat": "c3"}}}}
    elif name.startswith("text + filter cat terms"):
        b["query"] = {"bool": {"must": {"match": {"text": q}}, "filter": {"terms": {"cat": USER_CATS}}}}
    elif name.startswith("text + 3 filters"):
        b["query"] = {"bool": {"must": {"match": {"text": q}}, "filter": [
            {"terms": {"cat": USER_CATS}}, {"range": {"ts": {"gte": "2016-01-01"}}}, {"range": {"views": {"lte": 50000}}}]}}
    elif name.startswith("filters only"):
        i = int(q)
        b["query"] = {"bool": {"filter": [{"term": {"cat": "c%d" % (i % 20)}}, {"range": {"ts": {"gte": "2017-01-01", "lt": "2020-01-01"}}}]}}
        b["sort"] = [{"ts": "desc"}]
    elif name.startswith("text sorted by n"):
        b["query"] = {"match": {"text": q}}
        b["sort"] = [{"n": "desc"}]
    elif name.startswith("text sorted by ts"):
        b["query"] = {"match": {"text": q}}
        b["sort"] = [{"ts": "desc"}, "_score"]
    elif name.startswith("text sorted by cat"):
        b["query"] = {"match": {"text": q}}
        b["sort"] = [{"cat": "asc"}, {"n": "asc"}]
    elif name.startswith("match_all sorted"):
        b["query"] = {"match_all": {}}
        b["sort"] = [{"views": "desc"}]
    elif name.startswith("count size 0"):
        b["size"] = 0
        b["track_total_hits"] = True
        b["query"] = {"match": {"text": q}}
    elif name.startswith("track_total_hits"):
        b["track_total_hits"] = True
        b["query"] = {"match": {"text": q}}
    elif name.startswith("match size 100"):
        b["size"] = 100
        b["query"] = {"match": {"text": q}}
    elif name.endswith("_source false"):
        b["_source"] = False
        b["query"] = {"match": {"text": q}}
    elif name.endswith("_source [title]"):
        b["_source"] = ["title"]
        b["query"] = {"match": {"text": q}}
    elif name.endswith("stored full _source"):
        b["query"] = {"match": {"text": q}}
    elif name.startswith("highlight unified (text"):
        b["query"] = {"match": {"text": q}}
        b["highlight"] = {"fields": {"text": {"fragment_size": 150, "number_of_fragments": 3}}}
        b["_source"] = ["title"]
    elif name.startswith("highlight unified (title"):
        b["query"] = {"multi_match": {"query": q, "fields": ["title", "text"]}}
        b["highlight"] = {"fields": {"text": {"fragment_size": 150, "number_of_fragments": 2}, "title": {"number_of_fragments": 0}}}
        b["_source"] = ["title"]
    elif name.startswith("aggs "):
        b["size"] = 0
        b["query"] = {"match": {"text": q}}
        if "terms cat under" in name:
            b["aggs"] = {"c": {"terms": {"field": "cat", "size": 20}}}
        elif "date_histogram" in name:
            b["aggs"] = {"h": {"date_histogram": {"field": "ts", "calendar_interval": "year"}}}
        elif "stats" in name:
            b["aggs"] = {"s": {"stats": {"field": "views"}}}
        elif "avg views" in name:
            b["aggs"] = {"c": {"terms": {"field": "cat", "size": 20}, "aggs": {"v": {"avg": {"field": "views"}}}}}
        else:
            b["query"] = {"match_all": {}}
            b["aggs"] = {"f": {"filter": {"match": {"text": q}}, "aggs": {"c": {"terms": {"field": "cat", "size": 20}}}}}
    elif name.startswith("deep paging from"):
        b["from"] = 1000 if "1000" in name else 9000
        b["query"] = {"match": {"text": q}}
    elif name.startswith("search_after"):
        b["query"] = {"match": {"text": q}}
        b["sort"] = [{"n": "desc"}]
        b["search_after"] = [150000 - 500]
    elif name.startswith("query_string"):
        p, t = json.loads(q)
        b["query"] = {"query_string": {"query": f'"{p}" AND {t}', "fields": ["title^3", "text"]}}
    elif name.startswith("simple_query_string"):
        b["query"] = {"simple_query_string": {"query": q.replace(" ", " + ", 1), "fields": ["title^3", "text"]}}
    elif name.startswith("match_phrase + highlight"):
        b["query"] = {"match_phrase": {"text": q}}
        b["highlight"] = {"fields": {"text": {"fragment_size": 150, "number_of_fragments": 3}}}
        b["_source"] = ["title"]
    else:
        raise KeyError(name)
    return b
