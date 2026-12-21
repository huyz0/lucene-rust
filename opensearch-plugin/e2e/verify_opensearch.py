#!/usr/bin/env python3
"""End-to-end verification of the accelerated-search plugin inside a real OpenSearch node.

Driven by scripts/verify-opensearch.sh, which builds the plugin, bakes it into
the pinned OpenSearch image and starts a node. Standard library only.

Every query in the matrix runs twice through the REST API: once with the
plugin's per-index switch off (stock Lucene -- the reference) and once with it
on. The two responses must agree -- hit ids, scores to 1e-5, total hits,
max_score -- and the plugin's own stats must show the query ran where the
matrix says it runs: native for the supported shapes, fallback (with the
expected reason) for the rest. Then:

  * lifecycle: a force merge plus refresh must leave no native reader open
    beyond the live searchers, and no mapping of a deleted index file in the
    node's address space;
  * crash: SIGKILL the node, restart it, and require the same document count
    and native/Lucene agreement on the recovered shards.

Usage: verify_opensearch.py <base-url> <container-name> [--docs N] [--bench-out FILE]
"""
import argparse
import benchhttp as bh
import json
import math
import nodectl
import os
import random
import statistics
import subprocess
import sys
import time
import urllib.error
import urllib.request

from check_reflect_fallbacks import require_clean
import geo_matrix
import extended_matrix
import hex_id_matrix
import compact_wildcard_matrix

BASE = "http://localhost:9200"
FAILURES = []
CHECKS = [0]
# Keep failed reference names for the end-of-run summary.
UNVERIFIABLE = []
# Similarities the e2e index maps on `tuned.*`. OpenSearch 2.x has no `LegacyBM25` type, so
# verify_upgrade.py, whose indices 2.x creates, drops it.
SIMILARITIES = ("dfr", "ib", "lmd", "lmj", "dfi", "bool", "legacy")
# Scripted similarities: native, weighted, throwing, and one that streams.
SCRIPTED = ("scr", "scrw", "scrx", "scrs", "scrn")


def req(method, path, body=None, ndjson=False):
    """Keep-alive (benchhttp): phase_bench and the matrices time through this, and a connection per request costs more than a cheap search."""
    return bh.req(BASE, method, path, body, ndjson, 120)


def check(ok, what):
    CHECKS[0] += 1
    if not ok:
        FAILURES.append(what)
        print("FAIL:", what)


def stats():
    return req("GET", "/_plugins/accelerated/stats")


def set_native(index, on):
    req("PUT", f"/{index}/_settings", {"index.search.accelerated": on})


def set_shapes(index, mode):
    req("PUT", f"/{index}/_settings", {"index.search.accelerated_shapes": mode})


def set_exact_approximation(index, on):
    """`index.search.approximation.exact`; `None` restores the default (on)."""
    req("PUT", f"/{index}/_settings", {"index.search.approximation.exact": on})


WORDS = ("alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho "
         "sigma tau upsilon phi chi psi omega").split()


# Whether the nodes have config/hunspell/en_US: set by this script's own run.
HUNSPELL = False

EN = ("the quick brown fox foxes jumps jumped jumping over lazy dogs cats sleeping runners running ran "
      "houses housed housing unhappy while alphas").split()


def word(r):
    return WORDS[min(len(WORDS) - 1, int((r.random() ** 2.2) * len(WORDS)))]


def create(index, shards, index_sort=None):
    settings = {
        "number_of_shards": shards,
        "number_of_replicas": 0,
        "refresh_interval": -1,
        # Fields scored with other similarities: native, but for a scripted one.
        "similarity": {
            "tuned": {"type": "BM25", "k1": 2.0, "b": 0.5},
            "dfr": {"type": "DFR", "basic_model": "g", "after_effect": "l", "normalization": "h2", "normalization.h2.c": "3.0"},
            "ib": {"type": "IB", "distribution": "spl", "lambda": "ttf", "normalization": "z", "normalization.z.z": "0.3"},
            "lmd": {"type": "LMDirichlet", "mu": 1000},
            "lmj": {"type": "LMJelinekMercer", "lambda": 0.3},
            "dfi": {"type": "DFI", "independence_measure": "chisquared"},
            "bool": {"type": "boolean"},
            "legacy": {"type": "LegacyBM25", "k1": 1.5, "b": 0.6},
            "scr": {"type": "scripted", "script": {"source": "return query.boost * doc.freq;"}},
            "scrw": {"type": "scripted",
                     "weight_script": {"source": "return query.boost * Math.log((field.docCount + 1.0) / (term.docFreq + 1.0));"},
                     "script": {"source": "double tf = Math.sqrt(doc.freq); double norm = 1 / Math.sqrt(doc.length); return weight * tf * norm;"}},
            "scrs": {"type": "scripted", "script": {"source": "return [doc.freq, 1.0].stream().mapToDouble(x -> x).sum();"}},
            # Index creation validates every similarity at boost 2: these fail only below it.
            "scrx": {"type": "scripted", "script": {"source": "if (query.boost < 1.5 && doc.length > 3) { throw new IllegalStateException('length ' + doc.length); } return doc.freq;"}},
            "scrn": {"type": "scripted", "script": {"source": "return query.boost < 1.5 ? doc.freq - 1.5 : doc.freq;"}},
        },
    }
    settings["similarity"] = {k: v for k, v in settings["similarity"].items() if k in SIMILARITIES + ("tuned",) + SCRIPTED}
    # A hunspell analyzer over config/hunspell/en_US
    # (opensearch-plugin/e2e/hunspell), on the nodes verify-opensearch.sh mounts
    # it into; elsewhere (upgrade, rollback) `hun` is a plain text field.
    if HUNSPELL:
        settings["analysis"] = {
            "filter": {"en_stem": {"type": "hunspell", "locale": "en_US"}},
            "analyzer": {"hun": {"type": "custom", "tokenizer": "standard", "filter": ["lowercase", "en_stem"]}},
        }
    if index_sort:
        settings["sort.field"] = [f for f, _ in index_sort]
        settings["sort.order"] = [o for _, o in index_sort]
    req("PUT", f"/{index}", {
        "settings": settings,
        "mappings": {"properties": {
            "body": {"type": "text"},
            "hun": {"type": "text", "analyzer": "hun"} if HUNSPELL else {"type": "text"},
            "title": {"type": "text", "store": True},
            "tuned": {"type": "text", "similarity": "tuned", "fields": {
                k: {"type": "text", "similarity": k} for k in SIMILARITIES + SCRIPTED
            }},
            "tag": {"type": "keyword"},
            "mtag": {"type": "keyword"},
            "n": {"type": "long"},
            # Sort fields: ties, gaps, several values per document.
            "price": {"type": "double"},
            "qty": {"type": "integer"},
            "ts": {"type": "date"},
            "@timestamp": {"type": "date"},
            "ratio": {"type": "float"},
            "m": {"type": "long"},
            "md": {"type": "double"},
            "mi": {"type": "integer"},
            "sp": {"type": "long"},
            # Points of other widths than 8 bytes: points boxes and point sets.
            "addr": {"type": "ip"},
            "hf": {"type": "half_float"},
            "ul": {"type": "unsigned_long"},
            "wc": {"type": "wildcard"},
            # A field alias: a script's doc['qa'] reads qty's doc values.
            "qa": {"type": "alias", "path": "qty"},
        }},
    })


def load(index, docs, seed, deletes=True):
    """Indexes `docs` documents in batches with a refresh after each (many
    segments), then deletes and updates some (hard and soft deletes) unless
    `deletes` is false."""
    r = random.Random(seed)
    batch = max(1, docs // 8)
    for start in range(0, docs, batch):
        lines = []
        for i in range(start, min(docs, start + batch)):
            lines.append(json.dumps({"index": {"_index": index, "_id": str(i)}}))
            doc = {
                "body": " ".join(word(r) for _ in range(r.randint(1, 40))),
                "title": " ".join(word(r) for _ in range(r.randint(1, 5))),
                "hun": " ".join(r.choice(EN) for _ in range(r.randint(1, 12))),
                "tuned": " ".join(word(r) for _ in range(r.randint(1, 10))),
                "tag": word(r),
                "mtag": [word(r) + str(r.randint(0, 9)) for _ in range(r.randint(0, 3))],
                "n": i,
                "price": round(r.uniform(-50, 500), 2),
                "qty": r.randint(0, 40),
                "ts": 1_700_000_000_000 + r.randint(0, 10_000) * 60_000,
                "@timestamp": 1_700_000_000_000 + r.randint(0, 500) * 60_000,
                "ratio": r.random(),
                "m": [r.randint(0, 1000) for _ in range(r.randint(0, 3))],
                "md": [round(r.uniform(-50, 50), 3) for _ in range(r.randint(0, 4))],
                "mi": [r.randint(-100, 100) for _ in range(r.randint(0, 4))],
            }
            if r.random() < 0.7:
                doc["sp"] = r.randint(-100, 100)
            # From the id alone, so the random stream above is unchanged.
            doc["addr"] = f"10.0.{i % 7}.{(i * 13) % 256}"
            doc["hf"] = (i % 41) / 4
            doc["ul"] = 18_000_000_000_000_000_000 + i * 7
            doc["wc"] = f"w{(i * 31) % 97}"
            lines.append(json.dumps(doc))
        res = req("POST", "/_bulk", "\n".join(lines) + "\n", ndjson=True)
        check(not res["errors"], f"{index}: bulk batch at {start} has no errors")
        req("POST", f"/{index}/_refresh")
    if not deletes:
        return
    lines = []
    for i in r.sample(range(docs), docs // 40):
        lines.append(json.dumps({"delete": {"_index": index, "_id": str(i)}}))
    for i in r.sample(range(docs), docs // 60):
        lines.append(json.dumps({"index": {"_index": index, "_id": str(i)}}))
        lines.append(json.dumps({"body": "updated " + word(r), "title": "updated", "tuned": "x", "tag": "updated", "n": i, "qty": 3, "m": [5, 1]}))
    req("POST", "/_bulk", "\n".join(lines) + "\n", ndjson=True)
    req("POST", f"/{index}/_refresh")


# (name, request body, expected): "native" runs native in both routing modes
# (no encodable shape is routed to Lucene as slower, so `accelerated_shapes` fast
# and all agree); anything else is the fallback reason
# expected in both modes ("query_*" matches any query class).
def collector_rows():
    """Native query matches with the shard state held by OpenSearch collectors."""
    rows = []

    def add(name, agg, query=None, expect="collector"):
        body = {"size": 0, "aggs": {"a": agg}}
        if query is not None:
            body["query"] = query
        rows.append((name, body, expect))

    term = {"term": {"body": "alpha"}}
    child = {"tags": {"terms": {"field": "tag", "size": 5}}}
    add("adaptive dates", {"auto_date_histogram": {"field": "ts", "buckets": 15}})
    add("variable widths", {"variable_width_histogram": {"field": "price", "buckets": 8}})
    add("matrix stats", {"matrix_stats": {"fields": ["qty", "price"]}})
    add("sample", {"sampler": {"shard_size": 40}, "aggs": child}, term)
    add("diversified sample", {"diversified_sampler": {"shard_size": 40, "field": "tag"}, "aggs": child}, term)
    add("script keys", {"terms": {"script": {"source": "doc['tag'].value + '-' + (doc['n'].value % 3)"}}})
    add("stateful metric", {"scripted_metric": {
        "init_script": "state.s = 0L",
        "map_script": "state.s += doc['qty'].value",
        "combine_script": "return state.s",
        "reduce_script": "long t = 0; for (s in states) { t += s } return t",
    }}, term)
    add("empty sample", {"sampler": {"shard_size": 10}, "aggs": child}, {"term": {"body": "no-such-word"}})
    add("matrix with range", {"matrix_stats": {"fields": ["qty", "price"]}},
        {"range": {"qty": {"gt": 10}}}, "aggregations")
    return rows


def matrix():
    q = []
    add = lambda name, body, expect: q.append((name, body, expect))
    add("match one term", {"query": {"match": {"body": "alpha"}}}, "native")
    add("match rare term", {"query": {"match": {"body": "omega"}}}, "native")
    add("match two terms", {"query": {"match": {"body": "alpha kappa"}}}, "native")
    add("match four terms", {"query": {"match": {"body": "beta mu sigma omega"}}}, "native")
    add("match operator and", {"query": {"match": {"body": {"query": "alpha beta", "operator": "and"}}}}, "native")
    add("match minimum_should_match", {"query": {"match": {"body": {"query": "alpha beta gamma delta", "minimum_should_match": 2}}}}, "native")
    add("term keyword", {"query": {"term": {"tag": "gamma"}}}, "native")
    add("boosting term pair", {"query": {"boosting": {"positive": {"match": {"body": "alpha"}}, "negative": {"match": {"body": "beta"}}, "negative_boost": 0.2}}}, "native")
    add("boosting zero factor", {"query": {"boosting": {"positive": {"match": {"body": "alpha"}}, "negative": {"match": {"body": "beta"}}, "negative_boost": 0.0}}}, "query_FunctionScoreQuery")
    add("term missing", {"query": {"term": {"tag": "no-such-tag"}}}, "native")
    add("bool must+should", {"query": {"bool": {"must": [{"match": {"body": "alpha"}}], "should": [{"match": {"title": "beta"}}]}}}, "native")
    add("bool must_not", {"query": {"bool": {"must": [{"match": {"body": "beta"}}], "must_not": [{"term": {"tag": "alpha"}}]}}}, "native")
    add("bool filter", {"query": {"bool": {"must": [{"match": {"body": "gamma"}}], "filter": [{"term": {"tag": "alpha"}}]}}}, "native")
    add("bool filter only", {"query": {"bool": {"filter": [{"term": {"tag": "beta"}}]}}}, "native")
    add("bool nested", {"query": {"bool": {"should": [
        {"bool": {"must": [{"match": {"body": "alpha"}}, {"match": {"title": "gamma"}}]}},
        {"match": {"body": "omega"}}]}}}, "native")
    add("query_string OR", {"query": {"query_string": {"query": "body:(delta OR theta)"}}}, "native")
    # Query_string and simple_query_string shapes, term ranges among them.
    add("query_string keyword range", {"query": {"query_string": {"query": "tag:[beta TO kappa}"}}}, "native")
    add("query_string open text range", {"query": {"query_string": {"query": "body:{mu TO *] AND body:alpha"}}}, "native")
    add("query_string fuzzy prefix phrase", {"query": {"query_string": {"query": "body:alpah~ OR body:be* OR \"gamma delta\"~2", "default_field": "body"}}}, "native")
    add("query_string default fields", {"query": {"query_string": {"query": "alpha -tag:beta +(gamma OR title:delta)", "fields": ["body", "title"]}}}, "native")
    add("query_string regexp wildcard", {"query": {"query_string": {"query": "body:/g.mma/ OR tag:del?a"}}}, "native")
    add("range keyword", {"query": {"range": {"tag": {"gte": "delta", "lt": "omega"}}}}, "native")
    add("bool range keyword filter", {"query": {"bool": {"must": [{"match": {"body": "alpha"}}], "filter": [{"range": {"tag": {"gt": "gamma"}}}]}}}, "native")
    add("simple_query_string", {"query": {"simple_query_string": {"query": "alpha + (beta | gam*) -delta", "fields": ["body"]}}}, "native")
    add("simple_query_string fuzzy phrase", {"query": {"simple_query_string": {"query": "alpah~1 | \"beta gamma\"~1", "fields": ["body", "title"]}}}, "native")
    add("highlight plain", {"query": {"query_string": {"query": "body:(alpha OR be*)"}}, "highlight": {"type": "plain", "fields": {"body": {}}}}, "native")
    add("highlight unified title", {"query": {"match": {"title": "gamma"}}, "highlight": {"type": "unified", "fields": {"title": {"number_of_fragments": 0}}}}, "native")
    add("size 0 count", {"size": 0, "query": {"match": {"body": "alpha"}}}, "native")
    add("track_total_hits false", {"track_total_hits": False, "query": {"match": {"body": "beta"}}}, "native")
    add("track_total_hits true", {"track_total_hits": True, "query": {"match": {"body": "alpha beta"}}}, "native")
    add("track_total_hits 100", {"track_total_hits": 100, "query": {"match": {"body": "alpha"}}}, "native")
    add("from 20 size 15", {"from": 20, "size": 15, "query": {"match": {"body": "delta"}}}, "native")
    add("size 200", {"size": 200, "query": {"match": {"body": "zeta eta"}}}, "native")
    # Totals below the threshold, where the coordinator's clamp to track_total_hits cannot hide a
    # shard-level count difference.
    add("size 0 below threshold", {"size": 0, "track_total_hits": 1000000, "query": {"term": {"tag": "omega"}}}, "native")
    add("rare term, exact total", {"track_total_hits": 1000000, "query": {"match": {"body": "omega psi"}}}, "native")
    add("highlight (fetch phase)", {"query": {"match": {"body": "alpha"}}, "highlight": {"fields": {"body": {}}}}, "native")
    # Outside the matrix: each must fall back, for the stated reason.
    add("match_phrase", {"query": {"match_phrase": {"body": "alpha beta"}}}, "native")
    add("prefix keyword", {"query": {"prefix": {"tag": "ga"}}}, "native")
    add("prefix text", {"query": {"bool": {"must": [{"match": {"body": "alpha"}}], "filter": [{"prefix": {"body": "be"}}]}}}, "native")
    add("wildcard", {"query": {"wildcard": {"tag": "*ta"}}}, "native")
    add("regexp keyword", {"query": {"regexp": {"tag": "ga.*"}}}, "native")
    add("regexp text", {"query": {"regexp": {"body": "(al|ga)[a-z]+a"}}}, "native")
    add("regexp filter", {"query": {"bool": {"must": [{"match": {"body": "beta"}}], "filter": [{"regexp": {"tag": "(alpha|gamma)"}}]}}}, "native")
    add("regexp interval", {"query": {"regexp": {"body": "<1-20>"}}}, "native")
    add("exists sparse numeric", {"query": {"exists": {"field": "sp"}}}, "native")
    add("exists multi keyword", {"query": {"exists": {"field": "mtag"}}}, "either")
    add("exists text everywhere", {"query": {"exists": {"field": "body"}}}, "native")
    add("exists filter", {"query": {"bool": {"must": [{"match": {"body": "gamma"}}], "filter": [{"exists": {"field": "sp"}}]}}}, "native")
    add("exists must_not", {"query": {"bool": {"must": [{"match": {"body": "beta"}}], "must_not": [{"exists": {"field": "mtag"}}]}}}, "native")
    add("exists size 0", {"size": 0, "query": {"exists": {"field": "sp"}}}, "native")
    add("regexp case_insensitive", {"query": {"regexp": {"tag": {"value": "GA.*", "case_insensitive": True}}}}, "native")
    # Lucene's automaton, fuzzy, covering and distance-feature queries.
    add("wildcard escaped", {"query": {"wildcard": {"tag": "ga\\*ma*"}}}, "native")
    add("wildcard case_insensitive", {"query": {"wildcard": {"tag": {"value": "GA*", "case_insensitive": True}}}}, "native")
    add("fuzzy constant_score", {"query": {"fuzzy": {"body": {"value": "alpah", "rewrite": "constant_score"}}}}, "native")
    add("prefix constant_score_blended", {"query": {"prefix": {"body": {"value": "be", "rewrite": "constant_score_blended"}}}}, "native")
    add("terms_set field", {"query": {"terms_set": {"mtag": {"terms": ["alpha1", "beta2", "gamma3", "delta4"], "minimum_should_match_field": "qty"}}}}, "native")
    add("terms_set script", {"query": {"terms_set": {"mtag": {"terms": ["alpha1", "beta2"], "minimum_should_match_script": {"source": "1"}}}}}, "native")
    add("terms_set script num_terms", {"query": {"terms_set": {"mtag": {"terms": ["alpha1", "beta2", "gamma3", "delta4"],
        "minimum_should_match_script": {"source": "doc['qty'].size() == 0 ? 1 : Math.min(params.num_terms, doc['qty'].value % 3 + 1)"}}}}}, "native")
    add("terms_set script null minimum", {"query": {"terms_set": {"mtag": {"terms": ["alpha1", "beta2", "gamma3"],
        "minimum_should_match_script": {"source": "def m = null; if (doc['qty'].size() > 0 && doc['qty'].value <= 20) { m = 1; } return m;"}}}}}, "native")
    add("terms_set script stream", {"query": {"terms_set": {"mtag": {"terms": ["alpha1", "beta2"],
        "minimum_should_match_script": {"source": "doc['m'].stream().count() > 1 ? 2 : 1"}}}}}, "native")
    add("terms_set script options", {"query": {"terms_set": {"mtag": {"terms": ["alpha1", "beta2"],
        "minimum_should_match_script": {"source": "int s = 0; for (int i = 0; i < 3; i++) { s++; } return s - 2;", "options": {"max_loop_counter": "100"}}}}}}, "covering_options")
    # Two minimums over the same terms are two clauses: the rewrite keeps both.
    add("terms_set two scripts", {"query": {"bool": {"filter": [
        {"terms_set": {"mtag": {"terms": ["alpha1", "beta2"], "minimum_should_match_script": {"source": "1"}}}},
        {"terms_set": {"mtag": {"terms": ["alpha1", "beta2"], "minimum_should_match_script": {"source": "2"}}}}]}}}, "native")
    add("distance_feature date", {"query": {"bool": {"must": [{"match": {"body": "alpha"}}], "should": [{"distance_feature": {"field": "ts", "origin": 1_700_100_000_000, "pivot": "7d"}}]}}}, "native")
    add("distance_feature date alone", {"track_total_hits": True, "query": {"distance_feature": {"field": "ts", "origin": 1_700_100_000_000, "pivot": "1d"}}}, "native")
    add("terms keyword", {"query": {"terms": {"tag": ["alpha", "beta", "omega"]}}}, "native")
    add("bool must_not terms", {"query": {"bool": {"must": [{"match": {"body": "gamma"}}], "must_not": [{"terms": {"tag": ["beta", "delta"]}}]}}}, "native")
    add("match_phrase slop", {"query": {"match_phrase": {"body": {"query": "beta alpha", "slop": 2}}}}, "native")
    add("bool must + phrase", {"query": {"bool": {"must": [{"match": {"body": "gamma"}}], "should": [{"match_phrase": {"body": "alpha beta"}}]}}}, "native")
    add("bool must_not phrase", {"query": {"bool": {"must": [{"match": {"body": "beta"}}], "must_not": [{"match_phrase": {"body": "alpha gamma"}}]}}}, "native")
    add("range", {"query": {"range": {"n": {"gte": 10, "lte": 500}}}}, "approximate")
    add("range, exact total", {"track_total_hits": True, "query": {"range": {"n": {"gte": 10, "lte": 500}}}}, "native")
    add("bool must + range filter", {"query": {"bool": {"must": [{"match": {"body": "alpha"}}], "filter": [{"range": {"n": {"gte": 1000, "lt": 30000}}}]}}}, "native")
    add("bool must_not range", {"query": {"bool": {"must": [{"match": {"body": "beta"}}], "must_not": [{"range": {"n": {"lte": 5000}}}]}}}, "native")
    # Every numeric width and `ip`: points boxes (`range`, `term`) and point sets (`terms`).
    add("range integer, exact total", {"track_total_hits": True, "query": {"range": {"qty": {"gte": 5, "lt": 20}}}}, "native")
    add("bool must + integer range filter", {"query": {"bool": {"must": [{"match": {"body": "alpha"}}], "filter": [{"range": {"qty": {"gt": 30}}}]}}}, "native")
    add("term integer", {"query": {"term": {"qty": 7}}}, "native")
    add("bool must + term integer filter", {"query": {"bool": {"must": [{"match": {"body": "gamma"}}], "filter": [{"term": {"qty": 12}}]}}}, "native")
    add("terms integer", {"query": {"terms": {"qty": [1, 4, 9, 16]}}}, "native")
    add("terms multi-valued integer", {"query": {"bool": {"must": [{"match": {"body": "delta"}}], "filter": [{"terms": {"mi": [-3, 0, 42]}}]}}}, "native")
    add("terms long", {"query": {"terms": {"n": [3, 30, 300, 3000]}}}, "native")
    add("bool must_not terms long", {"query": {"bool": {"must": [{"match": {"body": "beta"}}], "must_not": [{"terms": {"n": list(range(0, 2000, 3))}}]}}}, "native")
    add("range float, exact total", {"track_total_hits": True, "query": {"range": {"ratio": {"gte": 0.25, "lte": 0.5}}}}, "native")
    add("range half_float, exact total", {"track_total_hits": True, "query": {"range": {"hf": {"gte": 2.5, "lt": 7}}}}, "native")
    add("range unsigned_long, exact total", {"track_total_hits": True, "query": {"range": {"ul": {"gte": 18_000_000_000_000_000_700}}}}, "native")
    add("IP ranges with overlap", {"size": 0, "aggs": {"ip": {"ip_range": {"field": "addr", "keyed": True, "ranges": [
        {"to": "10.0.3.0"}, {"mask": "10.0.2.0/24"}, {"from": "10.0.3.0"}]}}}}, "native")
    add("term ip", {"query": {"term": {"addr": "10.0.3.39"}}}, "native")
    add("term ip CIDR", {"query": {"bool": {"must": [{"match": {"body": "alpha"}}], "filter": [{"term": {"addr": "10.0.2.0/24"}}]}}}, "native")
    add("range ip, exact total", {"track_total_hits": True, "query": {"range": {"addr": {"gte": "10.0.1.0", "lt": "10.0.4.128"}}}}, "native")
    add("terms ip", {"query": {"terms": {"addr": ["10.0.0.0", "10.0.1.13", "10.0.6.200"]}}}, "native")
    add("prefix", {"query": {"prefix": {"tag": "al"}}}, "native")
    add("match_all", {"query": {"match_all": {}}}, "native")
    add("boosted match", {"query": {"match": {"body": {"query": "alpha", "boost": 2}}}}, "native")
    add("bool with boosted clause", {"query": {"bool": {"should": [{"match": {"body": {"query": "alpha", "boost": 3}}}, {"term": {"tag": "beta"}}]}}}, "native")
    add("constant_score", {"query": {"constant_score": {"filter": {"match": {"body": "gamma"}}, "boost": 1.5}}}, "native")
    add("multi_match", {"query": {"multi_match": {"query": "alpha", "fields": ["body", "title"]}}}, "native")
    add("dis_max", {"query": {"dis_max": {"tie_breaker": 0.3, "queries": [{"match": {"body": "alpha"}}, {"match": {"title": "gamma"}}]}}}, "native")
    # OpenSearch counts these without collecting (shortcutTotalHitCount): a
    # match-all always, a term when nothing is deleted (the "clean" index).
    # These rows prove the responses agree; they cannot prove the shortcut is
    # taken -- a response caps hits.total at track_total_hits either way, and
    # the matrix passed with the plugin's shortcut disabled.
    add("match_all size 0", {"size": 0, "query": {"match_all": {}}}, "native")
    add("term keyword size 0", {"size": 0, "query": {"term": {"tag": "beta"}}}, "native")
    add("constant_score match_all", {"query": {"constant_score": {"filter": {"match_all": {}}, "boost": 2}}}, "native")
    add("match_all + filter", {"query": {"bool": {"must": [{"match_all": {}}], "filter": [{"term": {"tag": "beta"}}]}}}, "native")
    add("bool msm with must", {"query": {"bool": {"must": [{"match": {"body": "alpha"}}], "should": [{"match": {"title": "beta"}}, {"match": {"title": "gamma"}}], "minimum_should_match": 1}}}, "native")
    add("custom similarity", {"query": {"match": {"tuned": "alpha"}}}, "native")
    for k in SIMILARITIES:
        add(f"similarity {k}", {"query": {"bool": {"should": [{"match": {f"tuned.{k}": "alpha beta"}}, {"match": {"body": "gamma"}}]}}}, "native")
    add("similarity dfr phrase", {"query": {"match_phrase": {"tuned.dfr": {"query": "alpha beta", "slop": 2}}}}, "native")
    # Scripted similarities run natively when the static check passes them.
    # (`classic` is native too, but OpenSearch refuses it in a mapping now, so
    # only the self-test reaches it.)
    add("similarity scripted", {"query": {"match": {"tuned.scr": "alpha"}}}, "native")
    add("similarity scripted weight", {"query": {"bool": {"should": [{"match": {"tuned.scrw": "alpha beta"}}, {"match": {"body": "gamma"}}]}}}, "native")
    add("similarity scripted phrase", {"query": {"match_phrase": {"tuned.scrw": "beta alpha"}}}, "native")
    add("similarity scripted stream", {"query": {"match": {"tuned.scrs": "alpha"}}}, "native")
    # Sorted searches: numeric keys of every type, missing values, several keys,
    # the score and _doc, search_after, and the ones that stay on Lucene.
    add("sort long desc", {"query": {"match": {"body": "alpha"}}, "sort": [{"n": "desc"}]}, "native")
    add("sort double asc", {"query": {"match": {"body": "beta"}}, "sort": [{"price": "asc"}]}, "native")
    add("sort integer desc, long asc", {"query": {"match_all": {}}, "sort": [{"qty": "desc"}, {"n": "asc"}]}, "native")
    add("sort date desc", {"query": {"bool": {"filter": [{"term": {"tag": "gamma"}}]}}, "sort": [{"ts": "desc"}]}, "native")
    add("sort float asc", {"query": {"match": {"body": "delta"}}, "sort": [{"ratio": {"order": "asc"}}]}, "native")
    add("sort multi-valued max", {"query": {"match_all": {}}, "sort": [{"m": {"order": "desc", "mode": "max"}}]}, "approximate")
    add("sort multi-valued min", {"query": {"match": {"body": "alpha"}}, "sort": [{"m": {"order": "asc", "mode": "min"}}]}, "native")
    add("sort sparse missing first", {"query": {"match": {"body": "gamma"}}, "sort": [{"sp": {"order": "asc", "missing": "_first"}}, {"n": "asc"}]}, "native")
    add("sort sparse missing last", {"query": {"match_all": {}}, "sort": [{"sp": {"order": "desc", "missing": "_last"}}]}, "native")
    add("sort sparse missing value", {"query": {"match_all": {}}, "sort": [{"sp": {"order": "asc", "missing": 7}}, {"n": "desc"}]}, "native")
    add("sort score then field", {"query": {"match": {"body": "alpha beta"}}, "sort": ["_score", {"qty": "asc"}]}, "native")
    add("sort field then score", {"query": {"match": {"body": "alpha beta"}}, "sort": [{"qty": "asc"}, "_score"]}, "native")
    # Prefixes of the isorted index's sort (qty asc, n desc): there, early termination.
    add("sort index prefix", {"query": {"match": {"body": "gamma"}}, "sort": [{"qty": "asc"}]}, "native")
    add("sort index whole", {"query": {"match": {"body": "alpha"}}, "sort": [{"qty": "asc"}, {"n": "desc"}]}, "native")
    add("sort index prefix no total", {"track_total_hits": False, "query": {"match_all": {}}, "sort": [{"qty": "asc"}, {"n": "desc"}]}, "native")
    add("sort index prefix small total", {"track_total_hits": 50, "query": {"match": {"body": "beta"}}, "sort": [{"qty": "asc"}]}, "native")
    add("sort index prefix after", {"query": {"match": {"body": "delta"}}, "sort": [{"qty": "asc"}, {"n": "desc"}], "search_after": [3, 500]}, "native")
    add("sort _doc", {"query": {"match": {"body": "alpha"}}, "sort": ["_doc"]}, "native")
    add("sort from 20 size 15", {"from": 20, "size": 15, "query": {"match": {"body": "beta"}}, "sort": [{"qty": "asc"}, {"n": "desc"}]}, "native")
    add("sort track_total_hits true", {"track_total_hits": True, "query": {"match_all": {}}, "sort": [{"price": "desc"}]}, "native")
    add("sort size 0", {"size": 0, "query": {"match": {"body": "alpha"}}, "sort": [{"n": "desc"}]}, "native")
    add("search_after", {"query": {"match_all": {}}, "sort": [{"qty": "asc"}, {"n": "asc"}], "search_after": [10, 500]}, "native")
    add("search_after desc", {"query": {"match": {"body": "alpha"}}, "sort": [{"price": "desc"}, {"n": "asc"}], "search_after": [250.0, 100]}, "native")
    # OpenSearch answers a top-level range, and a match_all sorted by one numeric field with no
    # `missing`, approximately (ApproximateScoreQuery): its ties follow BKD order, so these stay on
    # OpenSearch's own path.
    add("sort keyword", {"query": {"match": {"body": "alpha"}}, "sort": [{"tag": "asc"}]}, "native")
    add("sort keyword desc then n", {"query": {"match_all": {}}, "sort": [{"tag": "desc"}, {"n": "asc"}]}, "native")
    add("sort keyword missing first max", {"query": {"match": {"body": "beta"}}, "sort": [{"tag": {"order": "asc", "missing": "_first", "mode": "max"}}, "_score"]}, "native")
    add("sort keyword search_after", {"query": {"match_all": {}}, "sort": [{"tag": "asc"}, {"n": "asc"}], "search_after": ["gamma", 100]}, "native")
    # OpenSearch's comparators for the avg/sum/median modes (LongValuesComparatorSource and
    # the rest) skip with Lucene's NumericComparator, over the points of the single values.
    # When the points range is not selective, NumericComparator iterates the comparator's
    # doc values instead -- here MultiValueMode.select's wrapper, whose advance() throws
    # UnsupportedOperationException on a multi-valued segment (OpenSearch 3.8.0). The shard
    # fails, and the search answers HTTP 200 with the other shards' hits only. Skipping starts
    # once the collector reaches its hits threshold: 10,000 by default, which no shard of these
    # rows reaches with a bottom value high enough -- but the coordinator, once the shards that
    # answered so far count more than track_total_hits, sends each later shard
    # track_total_hits false (SearchQueryThenFetchAsyncAction.rewriteShardSearchRequest), a
    # threshold of one, and that shard throws. Whether a shard is sent its request after two
    # others answered is timing: "sort mode avg" on the three-shard index lost its third shard
    # so on one arm64 CI run (its two value-0 hits missing from the stock answer). An exact
    # total prevents that rewrite, so every row whose mode sort matches
    # more than 10,000 documents across two shards asks for one.
    # Reduced numeric sorts still need stock's collector in compatibility mode.
    # check_exact_approximation requires the native path with the default setting.
    add("sort mode avg", {"track_total_hits": True, "query": {"match": {"body": "alpha"}}, "sort": [{"m": {"order": "asc", "mode": "avg"}}]}, "approximate")
    # sum: OpenSearch's comparator skips with the points of the single values,
    # which a sum can pass -- its answer depends on where skipping starts, so it
    # runs natively only where Lucene's cannot skip: an exact total here, over
    # two terms (one term on a reader without deletions takes the shortcut
    # total, whose collector counts only to the page and may skip).
    # An exact total, or on more than one shard the stock answer is not one:
    # the coordinator sends each later shard the bottom sort value so far, and
    # the shard skips itself when its bounds cannot beat it -- bounds that
    # FieldSortBuilder.getMinMaxOrNull reads off the field's single points,
    # whatever the mode. A shard's largest sum is above its largest value, so a
    # shard holding the top sums is dropped depending on which shard answered
    # first (OpenSearch 3.8.0). An exact total turns that pruning off.
    add("sort mode sum", {"track_total_hits": True, "query": {"match": {"body": "beta omega"}}, "sort": [{"m": {"order": "desc", "mode": "sum"}}, "_doc"]}, "approximate")
    add("sort mode sum double", {"track_total_hits": True, "query": {"match": {"body": "gamma omega"}}, "sort": [{"md": {"order": "asc", "mode": "sum"}}, "_doc"]}, "approximate")
    # OpenSearch's own comparators (half_float, unsigned_long, the wildcard
    # field's non-pruning keyword sort): native without skipping, so where
    # Lucene's cannot skip either -- an exact total, or a small shard.
    add("sort half_float", {"track_total_hits": True, "query": {"match": {"body": "alpha omega"}}, "sort": [{"hf": "desc"}, {"n": "asc"}]}, "native")
    add("sort half_float avg missing", {"track_total_hits": True, "query": {"match": {"body": "beta omega"}}, "sort": [{"hf": {"order": "asc", "mode": "avg", "missing": 3.3}}, "_doc"]}, "approximate")
    add("sort half_float default total", {"query": {"match": {"body": "alpha"}}, "sort": [{"hf": "asc"}, {"n": "desc"}]}, "either")
    add("sort unsigned_long", {"track_total_hits": True, "query": {"match": {"body": "delta omega"}}, "sort": [{"ul": "desc"}]}, "native")
    add("sort unsigned_long search_after", {"track_total_hits": True, "query": {"match": {"body": "alpha omega"}}, "sort": [{"ul": "asc"}, {"n": "asc"}], "search_after": [18_000_000_000_000_000_700, 100], "size": 7}, "native")
    add("sort unsigned_long max track_scores", {"track_total_hits": True, "query": {"match": {"body": "gamma omega"}}, "sort": [{"ul": {"order": "asc", "mode": "max"}}], "track_scores": True}, "native")
    add("sort wildcard", {"track_total_hits": True, "query": {"match": {"body": "omega beta"}}, "sort": [{"wc": "asc"}, {"n": "asc"}]}, "native")
    add("sort wildcard desc", {"track_total_hits": True, "query": {"match": {"body": "kappa omega"}}, "sort": [{"wc": "desc"}, {"n": "asc"}]}, "native")
    add("sort mode median", {"query": {"match": {"body": "gamma"}}, "sort": [{"m": {"order": "asc", "mode": "median", "missing": "_first"}}]}, "approximate")
    add("sort mode avg double", {"track_total_hits": True, "query": {"match": {"body": "alpha"}}, "sort": [{"md": {"order": "desc", "mode": "avg"}}, "_doc"]}, "approximate")
    add("sort mode median double", {"track_total_hits": True, "query": {"match_all": {}}, "sort": [{"md": {"order": "asc", "mode": "median"}}, {"n": "asc"}]}, "approximate")
    add("sort mode avg int", {"query": {"match": {"body": "sigma omega"}}, "sort": [{"mi": {"order": "desc", "mode": "avg", "missing": 0}}, "_doc"]}, "approximate")
    add("sort mode median int", {"query": {"match": {"body": "tau omega"}}, "sort": [{"mi": {"order": "desc", "mode": "median"}}, "_doc"]}, "approximate")
    add("sort mode median int missing first", {"size": 25, "query": {"match_all": {}}, "sort": [{"mi": {"order": "asc", "mode": "median", "missing": "_first"}}]}, "approximate")
    add("sort track_scores", {"query": {"match": {"body": "alpha"}}, "sort": [{"n": "desc"}], "track_scores": True}, "native")
    add("sort keyword track_scores", {"query": {"match": {"body": "beta gamma"}}, "sort": [{"tag": "asc"}, "_doc"], "track_scores": True}, "native")
    # Metric aggregations: top level, numeric or date fields, no missing/script.
    add("agg min max size 0", {"size": 0, "query": {"match": {"body": "alpha"}}, "aggs": {"lo": {"min": {"field": "price"}}, "hi": {"max": {"field": "n"}}}}, "native")
    add("agg stats + hits", {"query": {"match": {"body": "beta"}}, "aggs": {"s": {"stats": {"field": "qty"}}}}, "native")
    add("agg sum avg multi-valued", {"size": 0, "query": {"match_all": {}}, "aggs": {"s": {"sum": {"field": "m"}}, "a": {"avg": {"field": "m"}}, "c": {"value_count": {"field": "m"}}}}, "native")
    add("agg no query min max", {"size": 0, "aggs": {"hi": {"max": {"field": "n"}}, "t": {"max": {"field": "ts"}}, "lo": {"min": {"field": "qty"}}}}, "native")
    add("agg no query min double (points)", {"size": 0, "aggs": {"lo": {"min": {"field": "price"}}, "lof": {"min": {"field": "ratio"}}}}, "native")
    add("agg explicit match_all min max", {"size": 0, "query": {"match_all": {}}, "aggs": {"lo": {"min": {"field": "price"}}, "hi": {"max": {"field": "ratio"}}}}, "native")
    # A time-series shard sorted by @timestamp ascending: OpenSearch visits segments last first.
    add("agg sort @timestamp asc", {"query": {"match": {"body": "alpha"}}, "sort": [{"@timestamp": "asc"}], "aggs": {"s": {"sum": {"field": "price"}}}}, "native")
    add("sort @timestamp asc terminate_after", {"query": {"match": {"body": "alpha"}}, "sort": [{"@timestamp": "asc"}], "terminate_after": 50}, "time_series_order")
    add("agg date min max", {"size": 0, "query": {"bool": {"filter": [{"term": {"tag": "gamma"}}]}}, "aggs": {"first": {"min": {"field": "ts"}}, "last": {"max": {"field": "ts"}}}}, "native")
    add("agg sparse, nothing matches", {"size": 0, "query": {"term": {"tag": "no-such-tag"}}, "aggs": {"s": {"stats": {"field": "sp"}}, "a": {"avg": {"field": "sp"}}}}, "native")
    add("agg float sum with sort", {"query": {"match": {"body": "gamma"}}, "sort": [{"n": "desc"}], "aggs": {"r": {"sum": {"field": "ratio"}}}}, "native")
    add("agg with meta", {"size": 0, "query": {"match": {"body": "delta"}}, "aggs": {"lo": {"min": {"field": "qty"}, "meta": {"k": "v"}}}}, "native")
    add("agg missing value", {"size": 0, "query": {"match": {"body": "alpha"}}, "aggs": {"s": {"sum": {"field": "sp", "missing": 1}}}}, "native")
    add("agg missing min match_all", {"size": 0, "aggs": {"lo": {"min": {"field": "sp", "missing": -1000}}, "hi": {"max": {"field": "m", "missing": 5000}}}}, "native")
    add("agg missing avg multi-valued double", {"size": 0, "query": {"match": {"body": "beta"}}, "aggs": {"a": {"avg": {"field": "md", "missing": 2.5}}}}, "native")
    add("agg missing stats under terms", {"size": 0, "aggs": {"t": {"terms": {"field": "tag", "size": 5}, "aggs": {"s": {"stats": {"field": "mi", "missing": 0}}}}}}, "native")
    add("agg missing histogram", {"size": 0, "aggs": {"h": {"histogram": {"field": "mi", "interval": 10, "missing": 0}}}}, "native")
    add("agg missing date_histogram", {"size": 0, "aggs": {"h": {"date_histogram": {"field": "ts", "calendar_interval": "day", "missing": "2023-11-15"}}}}, "native")
    add("agg missing range", {"size": 0, "query": {"match": {"body": "gamma"}}, "aggs": {"r": {"range": {"field": "m", "missing": 500, "ranges": [{"to": 100}, {"from": 100, "to": 600}, {"from": 600}]}}}}, "native")
    add("agg missing terms double", {"size": 0, "aggs": {"t": {"terms": {"field": "md", "size": 4, "missing": -1.25}}}}, "native")
    # Metrics over a Painless script alone, checked as other scripts are.
    def sc(source, **params):
        return {"script": {"source": source, "params": params}}
    add("agg script stats", {"size": 0, "query": {"match": {"body": "alpha"}},
                             "aggs": {"s": {"stats": sc("doc['qty'].size() == 0 ? 0 : doc['qty'].value * params.f", f=2)}}}, "native")
    add("agg script sum avg min", {"size": 0, "aggs": {"s": {"sum": sc("doc['n'].value % 7")}, "a": {"avg": sc("doc['ratio'].size() == 0 ? 1 : doc['ratio'].value")},
                                                       "lo": {"min": sc("doc['tag'].size() == 0 ? -1 : doc['tag'].value.length()")}}}, "native")
    add("agg script list values", {"size": 0, "aggs": {"s": {"sum": sc("def l = []; for (def v : doc['m']) { l.add(v * 2); } return l;")},
                                                       "hi": {"max": sc("def l = []; for (def v : doc['m']) { l.add(v * 2); } return l;")}}}, "native")
    add("agg script boolean", {"size": 0, "aggs": {"s": {"sum": sc("doc['qty'].size() > 0 && doc['qty'].value > 3")}}}, "native")
    add("agg script under terms", {"size": 0, "aggs": {"t": {"terms": {"field": "tag", "size": 5}, "aggs": {"m": {"max": sc("doc['n'].value * 3")}}}}}, "native")
    add("agg missing fraction on a long", {"size": 0, "aggs": {"t": {"terms": {"field": "m", "missing": 3.5}}}}, "aggregations")
    add("agg missing keyword terms", {"size": 0, "aggs": {"t": {"terms": {"field": "mtag", "missing": "none"}}}}, "native")
    add("agg missing keyword terms existing term", {"size": 0, "query": {"match": {"body": "beta"}}, "aggs": {"t": {"terms": {"field": "mtag", "size": 5, "missing": "alpha3"}}}}, "native")
    add("agg missing keyword terms key order", {"size": 0, "aggs": {"t": {"terms": {"field": "mtag", "size": 3, "order": {"_key": "asc"}, "missing": "a"}}}}, "native")
    add("agg missing keyword terms key desc", {"size": 0, "aggs": {"t": {"terms": {"field": "mtag", "size": 3, "order": {"_key": "desc"}, "missing": "zz"}}}}, "native")
    add("agg missing keyword terms count asc", {"size": 0, "query": {"match": {"body": "gamma"}}, "aggs": {"t": {"terms": {"field": "mtag", "size": 4, "order": {"_count": "asc"}, "missing": "beta5x"}}}}, "native")
    add("agg missing keyword terms with sub", {"size": 0, "aggs": {"t": {"terms": {"field": "mtag", "size": 4, "missing": "none"}, "aggs": {"s": {"stats": {"field": "n"}}}}}}, "native")
    add("agg missing keyword terms under histogram", {"size": 0, "aggs": {"h": {"histogram": {"field": "n", "interval": 5000}, "aggs": {"t": {"terms": {"field": "mtag", "size": 3, "missing": "none"}}}}}}, "native")
    add("agg missing keyword terms min_doc_count 0", {"size": 0, "query": {"term": {"tag": "alpha"}}, "aggs": {"t": {"terms": {"field": "mtag", "size": 6, "min_doc_count": 0, "order": {"_key": "asc"}, "missing": "alpha35"}}}}, "native")
    add("agg missing keyword cardinality", {"size": 0, "aggs": {"c": {"cardinality": {"field": "mtag", "missing": "none"}}}}, "aggregations")
    add("agg missing cardinality", {"size": 0, "aggs": {"c": {"cardinality": {"field": "sp", "missing": 0}}}}, "aggregations")
    add("agg global sub-aggregation", {"size": 0, "query": {"match": {"body": "epsilon"}}, "aggs": {"g": {"global": {}, "aggs": {"lo": {"min": {"field": "n"}}}}}}, "native")
    # Bucket aggregations and sub-aggregations: the native tree.
    add("agg histogram", {"size": 0, "query": {"match": {"body": "zeta"}}, "aggs": {"h": {"histogram": {"field": "price", "interval": 50}}}}, "native")
    add("agg histogram offset + min_doc_count 0", {"size": 0, "query": {"match": {"body": "eta"}}, "aggs": {"h": {"histogram": {"field": "qty", "interval": 7, "offset": 3, "min_doc_count": 0, "extended_bounds": {"min": -10, "max": 60}}}}}, "native")
    add("agg histogram multi-valued + stats", {"size": 0, "aggs": {"h": {"histogram": {"field": "md", "interval": 10}, "aggs": {"s": {"stats": {"field": "md"}}, "a": {"avg": {"field": "price"}}}}}}, "native")
    add("agg histogram hard_bounds keyed", {"size": 0, "query": {"match": {"body": "theta"}}, "aggs": {"h": {"histogram": {"field": "mi", "interval": 25, "hard_bounds": {"min": -50, "max": 50}, "keyed": True}}}}, "native")
    add("agg histogram float", {"size": 0, "aggs": {"h": {"histogram": {"field": "ratio", "interval": 0.1}, "aggs": {"m": {"max": {"field": "n"}}}}}}, "native")
    add("agg date_histogram calendar day", {"size": 0, "query": {"match": {"body": "iota"}}, "aggs": {"d": {"date_histogram": {"field": "ts", "calendar_interval": "day"}}}}, "native")
    add("agg date_histogram month + sum", {"size": 0, "aggs": {"d": {"date_histogram": {"field": "ts", "calendar_interval": "month"}, "aggs": {"s": {"sum": {"field": "price"}}}}}}, "native")
    add("agg date_histogram week, year, quarter", {"size": 0, "aggs": {"w": {"date_histogram": {"field": "ts", "calendar_interval": "week"}}, "y": {"date_histogram": {"field": "ts", "calendar_interval": "year"}}, "q": {"date_histogram": {"field": "ts", "calendar_interval": "quarter"}}}}, "native")
    add("agg date_histogram fixed + offset", {"size": 0, "query": {"match": {"body": "kappa"}}, "aggs": {"d": {"date_histogram": {"field": "ts", "fixed_interval": "90m", "offset": "+17m", "min_doc_count": 0}}}}, "native")
    add("agg date_histogram hour in +05:30", {"size": 0, "aggs": {"d": {"date_histogram": {"field": "@timestamp", "calendar_interval": "hour", "time_zone": "+05:30", "min_doc_count": 1}}}}, "native")
    add("agg date_histogram in a DST zone", {"size": 0, "aggs": {"d": {"date_histogram": {"field": "ts", "calendar_interval": "day", "time_zone": "Europe/Paris"}}}}, "native")
    add("agg date_histogram fixed in a DST zone", {"size": 0, "aggs": {"d": {"date_histogram": {"field": "ts", "fixed_interval": "6h", "time_zone": "America/New_York"}}}}, "native")
    add("agg rare keywords", {"size": 0, "query": {"range": {"n": {"lt": 10}}},
        "aggs": {"r": {"rare_terms": {"field": "tag", "max_doc_count": 2}}}}, "native")
    add("agg keyword pairs", {"size": 0, "aggs": {"pairs": {"multi_terms": {
        "terms": [{"field": "tag"}, {"field": "tag"}], "size": 3}}}}, "native")
    add("agg weighted average", {"size": 0, "aggs": {"w": {"weighted_avg": {"value": {"field": "price"}, "weight": {"field": "qty"}}}}}, "native")
    add("agg weighted missing fallback", {"size": 0, "aggs": {"w": {"weighted_avg": {"value": {"field": "price", "missing": 3}, "weight": {"field": "qty"}}}}}, "aggregations")
    add("agg range", {"size": 0, "query": {"match": {"body": "lambda"}}, "aggs": {"r": {"range": {"field": "price", "ranges": [{"to": 0}, {"from": 0, "to": 100}, {"from": 50, "to": 250}, {"from": 250}]}}}}, "native")
    add("agg range multi-valued keyed + avg", {"size": 0, "aggs": {"r": {"range": {"field": "mi", "keyed": True, "ranges": [{"key": "neg", "to": 0}, {"from": -20, "to": 20}, {"from": 0}]}, "aggs": {"a": {"avg": {"field": "mi"}}}}}}, "native")
    add("agg date_range", {"size": 0, "aggs": {"r": {"date_range": {"field": "ts", "ranges": [{"to": 1_700_100_000_000}, {"from": 1_700_100_000_000, "to": 1_700_300_000_000}, {"from": 1_700_300_000_000}]}}}}, "native")
    add("agg filter + sub", {"size": 0, "query": {"match": {"body": "mu"}}, "aggs": {"f": {"filter": {"term": {"tag": "beta"}}, "aggs": {"m": {"min": {"field": "price"}}}}}}, "native")
    add("agg filters + other", {"size": 0, "aggs": {"f": {"filters": {"other_bucket_key": "rest", "filters": {"a": {"match": {"body": "nu"}}, "b": {"range": {"n": {"gte": 1000, "lt": 9000}}}}}, "aggs": {"s": {"sum": {"field": "qty"}}}}}}, "native")
    add("agg filters anonymous", {"size": 0, "query": {"match": {"body": "xi"}}, "aggs": {"f": {"filters": {"filters": [{"term": {"tag": "alpha"}}, {"term": {"tag": "gamma"}}]}}}}, "native")
    add("agg terms + sub metrics", {"size": 0, "query": {"match": {"body": "omicron"}}, "aggs": {"t": {"terms": {"field": "tag", "size": 5}, "aggs": {"a": {"avg": {"field": "price"}}, "c": {"value_count": {"field": "m"}}}}}}, "native")
    add("agg histogram > terms", {"size": 0, "aggs": {"h": {"histogram": {"field": "qty", "interval": 10}, "aggs": {"t": {"terms": {"field": "mtag", "size": 3}}}}}}, "native")
    add("agg terms > date_histogram > max", {"size": 0, "query": {"match": {"body": "pi"}}, "aggs": {"t": {"terms": {"field": "tag", "size": 4}, "aggs": {"d": {"date_histogram": {"field": "ts", "calendar_interval": "week"}, "aggs": {"m": {"max": {"field": "price"}}}}}}}}, "native")
    add("agg cardinality", {"size": 0, "query": {"match": {"body": "rho"}}, "aggs": {"k": {"cardinality": {"field": "tag"}}, "km": {"cardinality": {"field": "mtag"}}, "kn": {"cardinality": {"field": "qty"}}, "kd": {"cardinality": {"field": "md"}}, "kf": {"cardinality": {"field": "ratio"}}}}, "native")
    add("agg cardinality under terms, low precision", {"size": 0, "aggs": {"t": {"terms": {"field": "tag", "size": 3}, "aggs": {"k": {"cardinality": {"field": "n", "precision_threshold": 10}}}}}}, "native")
    add("agg global + main", {"size": 3, "query": {"match": {"body": "sigma"}}, "aggs": {"all": {"global": {}, "aggs": {"t": {"terms": {"field": "tag", "size": 2}}}}, "s": {"sum": {"field": "qty"}}}}, "native")
    add("agg bucket tree with hits and a sort", {"query": {"match": {"body": "tau"}}, "sort": [{"n": "desc"}], "aggs": {"h": {"histogram": {"field": "qty", "interval": 5}, "aggs": {"s": {"sum": {"field": "ratio"}}}}}}, "native")
    add("agg bucket tree behind min_score", {"size": 0, "query": {"match": {"body": "upsilon"}}, "min_score": 0.8, "aggs": {"r": {"range": {"field": "qty", "ranges": [{"to": 10}, {"from": 10}]}, "aggs": {"k": {"cardinality": {"field": "tag"}}}}}}, "native")
    add("agg terms ordered by sub", {"size": 0, "aggs": {"t": {"terms": {"field": "tag", "order": {"a": "desc"}}, "aggs": {"a": {"avg": {"field": "price"}}}}}}, "native")
    add("agg terms ordered by avg asc trimmed", {"size": 0, "aggs": {"t": {"terms": {"field": "tag", "size": 2, "shard_size": 3, "order": {"a": "asc"}}, "aggs": {"a": {"avg": {"field": "price"}}}}}}, "native")
    add("agg terms ordered by unsupported sub", {"size": 0, "aggs": {"t": {"terms": {"field": "tag", "order": {"a": "desc"}}, "aggs": {"a": {"max": {"field": "price"}}}}}}, "aggregations")
    # terms on keyword fields: the default order, min_doc_count >= 1.
    add("aggregation", {"query": {"match": {"body": "alpha"}}, "aggs": {"tags": {"terms": {"field": "tag"}}}}, "native")
    add("agg terms size 0 match_all", {"size": 0, "aggs": {"tags": {"terms": {"field": "tag", "size": 5}}}}, "native")
    add("agg terms multi-valued", {"size": 0, "query": {"match": {"body": "beta"}}, "aggs": {"m": {"terms": {"field": "mtag", "size": 20}}}}, "native")
    add("agg terms shard_size", {"size": 0, "query": {"match": {"body": "gamma delta"}}, "aggs": {"t": {"terms": {"field": "mtag", "size": 3, "shard_size": 4}}}}, "native")
    add("agg terms + metrics + hits", {"size": 5, "query": {"match": {"body": "delta"}}, "aggs": {"t": {"terms": {"field": "tag", "size": 3}}, "p": {"avg": {"field": "price"}}}}, "native")
    add("agg terms with sort", {"query": {"match": {"body": "alpha"}}, "sort": [{"n": "desc"}], "aggs": {"t": {"terms": {"field": "tag"}}}}, "native")
    add("agg terms min_doc_count 3", {"size": 0, "query": {"match": {"body": "omega"}}, "aggs": {"t": {"terms": {"field": "mtag", "min_doc_count": 3}}}}, "native")
    add("agg terms order _key", {"size": 0, "aggs": {"t": {"terms": {"field": "tag", "order": {"_key": "asc"}}}}}, "native")
    add("agg terms order _key desc size 3", {"size": 0, "query": {"match": {"body": "gamma"}}, "aggs": {"t": {"terms": {"field": "tag", "size": 3, "order": {"_key": "desc"}}}}}, "native")
    add("agg terms order _count asc", {"size": 0, "query": {"match": {"body": "alpha"}}, "aggs": {"t": {"terms": {"field": "mtag", "size": 4, "order": {"_count": "asc"}}}}}, "native")
    add("agg terms order _count asc shard_size", {"size": 0, "aggs": {"t": {"terms": {"field": "tag", "size": 2, "shard_size": 3, "order": {"_count": "asc"}}, "aggs": {"s": {"sum": {"field": "qty"}}}}}}, "native")
    add("agg terms order _key under date_histogram", {"size": 0, "aggs": {"h": {"date_histogram": {"field": "ts", "calendar_interval": "day"}, "aggs": {"t": {"terms": {"field": "tag", "size": 2, "order": {"_key": "asc"}}}}}}}, "native")
    add("agg terms order _count asc then _key desc", {"size": 0, "aggs": {"t": {"terms": {"field": "tag", "order": [{"_count": "asc"}, {"_key": "desc"}]}}}}, "aggregations")
    add("agg terms min_doc_count 0", {"size": 0, "query": {"match": {"body": "omega"}}, "aggs": {"t": {"terms": {"field": "tag", "min_doc_count": 0}}}}, "native")
    add("agg terms min_doc_count 0 one document", {"size": 0, "query": {"term": {"n": 5}}, "aggs": {"t": {"terms": {"field": "mtag", "size": 5, "min_doc_count": 0, "order": {"_count": "asc"}}}}}, "native")
    add("agg terms min_doc_count 0 under histogram", {"size": 0, "query": {"range": {"n": {"lt": 40}}}, "aggs": {"h": {"histogram": {"field": "qty", "interval": 10}, "aggs": {"t": {"terms": {"field": "tag", "size": 3, "min_doc_count": 0}}}}}}, "native")
    add("agg terms min_doc_count 0 numeric", {"size": 0, "query": {"term": {"n": 5}}, "aggs": {"t": {"terms": {"field": "qty", "min_doc_count": 0}}}}, "aggregations")
    add("agg terms min_doc_count 0 with sub", {"size": 0, "query": {"term": {"n": 5}}, "aggs": {"t": {"terms": {"field": "tag", "min_doc_count": 0}, "aggs": {"a": {"avg": {"field": "qty"}}}}}}, "aggregations")
    # composite (CompositeAggregator), top level: keyword, numeric, histogram and date_histogram
    # sources, either order, missing buckets, after keys, sub-aggregations. A lead source read
    # through its points (match_all on mi) counts a document once per distinct value.
    add("agg composite keyword", {"size": 0, "aggs": {"c": {"composite": {"sources": [{"t": {"terms": {"field": "tag"}}}]}}}}, "native")
    add("agg composite two keywords", {"size": 0, "query": {"match": {"body": "beta"}}, "aggs": {"c": {"composite": {"size": 20, "sources": [{"t": {"terms": {"field": "tag"}}}, {"m": {"terms": {"field": "mtag", "order": "desc", "missing_bucket": True}}}]}}}}, "native")
    add("agg composite missing first", {"size": 0, "aggs": {"c": {"composite": {"size": 8, "sources": [{"m": {"terms": {"field": "mtag", "missing_bucket": True, "missing_order": "first"}}}]}}}}, "native")
    add("agg composite missing last desc", {"size": 0, "aggs": {"c": {"composite": {"size": 8, "sources": [{"m": {"terms": {"field": "mtag", "order": "desc", "missing_bucket": True, "missing_order": "last"}}}]}}}}, "native")
    # No more terms than `size`: the sorted read cannot stop early, so native runs it.
    add("agg composite keyword under size", {"size": 0, "aggs": {"c": {"composite": {"size": 40, "sources": [{"t": {"terms": {"field": "tag"}}}]}, "aggs": {"m": {"min": {"field": "n"}}}}}}, "native")
    add("agg composite after", {"size": 0, "aggs": {"c": {"composite": {"size": 4, "sources": [{"t": {"terms": {"field": "tag"}}}], "after": {"t": "gamma"}}}}}, "native")
    add("agg composite after absent term", {"size": 0, "aggs": {"c": {"composite": {"size": 4, "sources": [{"t": {"terms": {"field": "tag"}}}, {"m": {"terms": {"field": "mtag"}}}], "after": {"t": "gb", "m": "zz"}}}}}, "native")
    add("agg composite after missing", {"size": 0, "aggs": {"c": {"composite": {"size": 5, "sources": [{"m": {"terms": {"field": "mtag", "missing_bucket": True}}}], "after": {"m": None}}}}}, "native")
    add("agg composite long", {"size": 0, "query": {"match": {"body": "gamma"}}, "aggs": {"c": {"composite": {"size": 10, "sources": [{"n": {"terms": {"field": "n"}}}], "after": {"n": 100}}}}}, "either")
    add("agg composite multi-valued points lead", {"size": 0, "aggs": {"c": {"composite": {"size": 50, "sources": [{"i": {"terms": {"field": "mi"}}}]}}}}, "native")
    add("agg composite multi-valued doc values", {"size": 0, "query": {"match": {"body": "beta"}}, "aggs": {"c": {"composite": {"size": 30, "sources": [{"i": {"terms": {"field": "mi"}}}, {"t": {"terms": {"field": "tag"}}}]}}}}, "native")
    add("agg composite points lead with sub", {"size": 0, "aggs": {"c": {"composite": {"size": 15, "sources": [{"i": {"terms": {"field": "mi"}}}], "after": {"i": -20}}, "aggs": {"s": {"sum": {"field": "n"}}, "v": {"value_count": {"field": "m"}}}}}}, "native")
    add("agg composite desc lead", {"size": 0, "aggs": {"c": {"composite": {"size": 12, "sources": [{"i": {"terms": {"field": "mi", "order": "desc"}}}, {"m": {"terms": {"field": "m"}}}]}}}}, "native")
    add("agg composite date_histogram", {"size": 0, "aggs": {"c": {"composite": {"size": 10, "sources": [{"d": {"date_histogram": {"field": "ts", "calendar_interval": "day"}}}]}}}}, "slow_agg")
    add("agg composite date_histogram and terms", {"size": 0, "query": {"match": {"body": "delta"}}, "aggs": {"c": {"composite": {"size": 25, "sources": [{"d": {"date_histogram": {"field": "ts", "fixed_interval": "3h", "time_zone": "+05:30"}}}, {"t": {"terms": {"field": "tag"}}}], "after": {"d": 1700100000000, "t": "beta"}}, "aggs": {"x": {"max": {"field": "price"}}}}}}, "native")
    add("agg composite histogram", {"size": 0, "aggs": {"c": {"composite": {"size": 20, "sources": [{"h": {"histogram": {"field": "md", "interval": 10, "missing_bucket": True, "missing_order": "last"}}}]}}}}, "native")
    add("agg composite double desc", {"size": 0, "aggs": {"c": {"composite": {"size": 5, "sources": [{"p": {"terms": {"field": "price", "order": "desc"}}}]}}}}, "native")
    add("agg composite float", {"size": 0, "query": {"match": {"body": "eta"}}, "aggs": {"c": {"composite": {"size": 5, "sources": [{"r": {"terms": {"field": "ratio"}}}], "after": {"r": 0.5}}}}}, "native")
    add("agg composite range on lead", {"size": 0, "query": {"range": {"mi": {"gte": 0}}}, "aggs": {"c": {"composite": {"size": 10, "sources": [{"i": {"terms": {"field": "mi"}}}]}}}}, "either")
    add("agg composite exists on lead", {"size": 0, "query": {"exists": {"field": "mi"}}, "aggs": {"c": {"composite": {"size": 10, "sources": [{"i": {"histogram": {"field": "mi", "interval": 25}}}]}}}}, "either")
    # TopDocsCollectorContext.shortcutTotalHitCount answers an `exists` total from the points or
    # terms doc count on a reader without deletions; size 0 then reports terminated_early.
    add("exists total with agg", {"size": 0, "query": {"exists": {"field": "mi"}}, "aggs": {"m": {"max": {"field": "n"}}}}, "native")
    add("exists total exact", {"size": 3, "track_total_hits": True, "query": {"exists": {"field": "mtag"}}}, "either")
    add("agg composite with terms beside", {"size": 0, "aggs": {"c": {"composite": {"size": 3, "sources": [{"t": {"terms": {"field": "tag"}}}]}}, "k": {"terms": {"field": "mtag", "size": 3}}}}, "native")
    add("agg composite ip", {"size": 0, "aggs": {"c": {"composite": {"sources": [{"a": {"terms": {"field": "addr"}}}]}}}}, "aggregations")
    add("agg percentiles", {"size": 0, "aggs": {"p": {"percentiles": {"field": "price"}}}}, "native")
    add("agg percentiles long keyed false", {"size": 0, "query": {"match": {"body": "gamma"}}, "aggs": {"p": {"percentiles": {"field": "n", "percents": [1, 33.3, 50, 99.9], "keyed": False}}}}, "native")
    add("agg percentiles multi-valued compression", {"size": 0, "aggs": {"a": {"percentiles": {"field": "md", "tdigest": {"compression": 20}}}, "b": {"percentiles": {"field": "md", "tdigest": {"compression": 5}}}, "c": {"percentiles": {"field": "mi", "tdigest": {"compression": 500}}}}}, "native")
    add("agg percentiles missing", {"size": 0, "aggs": {"p": {"percentiles": {"field": "sp", "missing": 7, "percents": [10, 50, 90]}}}}, "native")
    add("agg percentiles float and date", {"size": 0, "query": {"match": {"body": "eta"}}, "aggs": {"r": {"percentiles": {"field": "ratio"}}, "t": {"percentiles": {"field": "ts", "percents": [25, 75]}}}}, "native")
    add("agg percentile_ranks", {"size": 0, "aggs": {"r": {"percentile_ranks": {"field": "price", "values": [-10, 0, 99.5, 250, 600]}}}}, "native")
    add("agg terms > percentiles", {"size": 0, "aggs": {"t": {"terms": {"field": "tag", "size": 5}, "aggs": {"p": {"percentiles": {"field": "qty", "percents": [50, 95]}}, "r": {"percentile_ranks": {"field": "m", "values": [100, 900]}}}}}}, "native")
    add("agg date_histogram > percentiles", {"size": 0, "query": {"match": {"body": "delta"}}, "aggs": {"h": {"date_histogram": {"field": "ts", "fixed_interval": "1d"}, "aggs": {"p": {"percentiles": {"field": "price"}}}}}}, "native")
    add("agg global and filter > percentiles", {"size": 0, "query": {"match": {"body": "omega"}}, "aggs": {"g": {"global": {}, "aggs": {"p": {"percentiles": {"field": "md"}}}}, "f": {"filter": {"term": {"tag": "alpha"}}, "aggs": {"p": {"percentiles": {"field": "md"}}}}}}, "native")
    add("agg percentiles empty", {"size": 0, "query": {"term": {"tag": "no-such-tag"}}, "aggs": {"p": {"percentiles": {"field": "price"}}}}, "either")
    add("agg top_hits", {"size": 0, "query": {"match": {"body": "alpha beta"}}, "aggs": {"h": {"top_hits": {"size": 5}}}}, "native")
    add("agg top_hits from and source", {"size": 0, "query": {"match": {"body": "gamma"}}, "aggs": {"h": {"top_hits": {"from": 2, "size": 4, "_source": {"includes": ["tag", "price"]}}}}}, "native")
    add("agg terms > top_hits", {"size": 0, "query": {"match": {"body": "delta eta"}}, "aggs": {"t": {"terms": {"field": "tag", "size": 5}, "aggs": {"h": {"top_hits": {"size": 3, "_source": False, "docvalue_fields": ["price"], "version": True, "seq_no_primary_term": True}}}}}}, "native")
    # Not under a match-all: OpenSearch's date_histogram filter rewrite then hands top_hits no
    # scorer on a single-segment shard (a NullPointerException in the stock engine).
    add("agg date_histogram > top_hits", {"size": 0, "query": {"match": {"body": "delta"}}, "aggs": {"d": {"date_histogram": {"field": "ts", "fixed_interval": "1d"}, "aggs": {"h": {"top_hits": {"size": 2, "stored_fields": ["_none_"]}}}}}}, "native")
    add("agg terms > top_hits match_all", {"size": 0, "aggs": {"t": {"terms": {"field": "tag", "size": 4}, "aggs": {"h": {"top_hits": {"size": 2}}}}}}, "native")
    add("agg top_hits min_score", {"size": 0, "min_score": 1.5, "query": {"match": {"body": "omega pi"}}, "aggs": {"h": {"top_hits": {"size": 3}}, "t": {"terms": {"field": "mtag", "size": 3}, "aggs": {"h": {"top_hits": {"size": 1}}}}}}, "native")
    add("agg global and filters > top_hits", {"size": 0, "query": {"bool": {"must": [{"match": {"body": "beta"}}], "filter": [{"range": {"n": {"gte": 3}}}]}}, "aggs": {"g": {"global": {}, "aggs": {"h": {"top_hits": {"size": 2}}}}, "f": {"filters": {"filters": {"a": {"term": {"tag": "alpha"}}, "b": {"term": {"tag": "gamma"}}}, "other_bucket": True}, "aggs": {"h": {"top_hits": {"size": 2, "explain": True}}}}}}, "native")
    add("agg top_hits with hits", {"size": 3, "query": {"match": {"body": "zeta"}}, "aggs": {"t": {"terms": {"field": "tag", "size": 2}, "aggs": {"h": {"top_hits": {"size": 2, "highlight": {"fields": {"body": {}}}}}}}}}, "native")
    add("agg top_hits empty", {"size": 0, "query": {"term": {"tag": "no-such-tag"}}, "aggs": {"h": {"top_hits": {"size": 2}}}}, "either")
    add("agg top_hits sorted", {"size": 0, "aggs": {"h": {"top_hits": {"size": 3, "sort": [{"price": "desc"}]}}}}, "native")
    add("agg terms > top_hits sorted tracking scores", {"size": 0, "query": {"match": {"body": "alpha delta"}}, "aggs": {"t": {"terms": {"field": "tag", "size": 4}, "aggs": {"h": {"top_hits": {"size": 3, "sort": [{"n": "desc"}, {"tag": "asc"}], "track_scores": True, "_source": ["n", "tag"]}}}}}}, "native")
    add("agg top_hits sorted by score then price", {"size": 0, "query": {"match": {"body": "beta gamma"}}, "aggs": {"h": {"top_hits": {"from": 1, "size": 4, "sort": ["_score", {"price": "asc"}], "track_scores": True}}}}, "native")
    add("agg top_hits sorted by keywords and dates", {"size": 0, "query": {"match": {"body": "eta"}}, "aggs": {"t": {"terms": {"field": "tag", "size": 3}, "aggs": {"desc": {"top_hits": {"size": 2, "sort": [{"mtag": "desc"}, {"ts": "asc"}]}}, "asc": {"top_hits": {"size": 2, "sort": [{"mtag": {"order": "asc", "missing": "_first"}}, "_doc"]}}}}}}, "native")
    add("agg top_hits sorted missing", {"size": 0, "query": {"match": {"body": "omega"}}, "aggs": {"h": {"top_hits": {"size": 5, "sort": [{"sp": {"order": "asc", "missing": "_first"}}, {"n": {"order": "desc", "missing": "_last"}}], "docvalue_fields": ["sp"]}}}}, "native")
    add("agg global and date_histogram > top_hits sorted", {"size": 0, "query": {"match": {"body": "zeta"}}, "aggs": {"g": {"global": {}, "aggs": {"h": {"top_hits": {"size": 2, "sort": [{"price": "desc"}, "_doc"]}}}}, "d": {"date_histogram": {"field": "ts", "fixed_interval": "1d"}, "aggs": {"h": {"top_hits": {"size": 1, "sort": [{"ts": "desc"}]}}}}}}, "native")
    add("agg top_hits sorted by mode avg", {"size": 0, "query": {"match": {"body": "pi"}}, "aggs": {"h": {"top_hits": {"size": 2, "sort": [{"n": {"order": "asc", "mode": "avg"}}]}}}}, "aggregations")
    add("agg significant_terms", {"size": 0, "query": {"match": {"body": "omega"}}, "aggs": {"s": {"significant_terms": {"field": "tag"}}}}, "native")
    add("agg significant_terms multi-valued", {"size": 0, "query": {"match": {"body": "pi rho"}}, "aggs": {"s": {"significant_terms": {"field": "mtag", "size": 5, "min_doc_count": 1}}}}, "native")
    add("agg significant_terms heuristics", {"size": 0, "query": {"match": {"body": "xi"}}, "aggs": {"a": {"significant_terms": {"field": "mtag", "chi_square": {}}}, "b": {"significant_terms": {"field": "mtag", "gnd": {}}}, "c": {"significant_terms": {"field": "mtag", "mutual_information": {"include_negatives": True}}}, "d": {"significant_terms": {"field": "tag", "percentage": {}}}}}, "native")
    add("agg significant_terms background_filter", {"size": 0, "query": {"match": {"body": "mu"}}, "aggs": {"s": {"significant_terms": {"field": "mtag", "background_filter": {"range": {"n": {"gte": 2}}}, "shard_min_doc_count": 2}}}}, "native")
    add("agg terms > significant_terms", {"size": 0, "query": {"match": {"body": "nu theta"}}, "aggs": {"t": {"terms": {"field": "tag", "size": 4}, "aggs": {"s": {"significant_terms": {"field": "mtag", "size": 3}}}}}}, "native")
    add("agg significant_terms include", {"size": 0, "query": {"match": {"body": "kappa"}}, "aggs": {"s": {"significant_terms": {"field": "mtag", "include": "[a-m].*", "exclude": "beta1"}}}}, "native")
    add("agg significant_terms match_all", {"size": 0, "aggs": {"s": {"significant_terms": {"field": "tag", "min_doc_count": 1}}}}, "native")
    add("agg significant_terms empty", {"size": 0, "query": {"term": {"tag": "no-such-tag"}}, "aggs": {"s": {"significant_terms": {"field": "tag"}}}}, "either")
    add("agg significant_terms with sub", {"size": 0, "query": {"match": {"body": "omega"}}, "aggs": {"s": {"significant_terms": {"field": "tag"}, "aggs": {"m": {"max": {"field": "n"}}, "t": {"terms": {"field": "mtag", "size": 2}}}}}}, "native")
    add("agg significant_terms > top_hits", {"size": 0, "query": {"match": {"body": "pi"}}, "aggs": {"s": {"significant_terms": {"field": "mtag", "size": 3}, "aggs": {"h": {"top_hits": {"size": 1, "_source": ["tag"]}}}}}}, "native")
    add("agg significant_terms numeric", {"size": 0, "query": {"match": {"body": "omega"}}, "aggs": {"s": {"significant_terms": {"field": "qty"}}, "m": {"significant_terms": {"field": "m", "min_doc_count": 1}}}}, "native")
    add("agg terms > significant_terms numeric", {"size": 0, "query": {"match": {"body": "eta theta"}}, "aggs": {"t": {"terms": {"field": "tag", "size": 3}, "aggs": {"s": {"significant_terms": {"field": "n", "min_doc_count": 1}, "aggs": {"a": {"avg": {"field": "price"}}}}}}}}, "native")
    add("agg significant_terms date", {"size": 0, "query": {"match": {"body": "iota"}}, "aggs": {"s": {"significant_terms": {"field": "ts", "min_doc_count": 1}}}}, "native")
    add("agg significant_terms map", {"size": 0, "query": {"match": {"body": "omega"}}, "aggs": {"s": {"significant_terms": {"field": "tag", "execution_hint": "map"}}, "m": {"significant_terms": {"field": "mtag", "execution_hint": "map", "min_doc_count": 1}, "aggs": {"x": {"max": {"field": "qty"}}}}}}, "native")
    # Stock OpenSearch refuses a keyword `missing` under global ordinals (a ClassCastException on
    # the MissingValues source), so only `execution_hint: map` takes one.
    add("agg significant_terms missing", {"size": 0, "query": {"match": {"body": "lambda"}}, "aggs": {"c": {"significant_terms": {"field": "sp", "missing": 4, "min_doc_count": 1}}, "d": {"significant_terms": {"field": "mtag", "missing": "aaa", "execution_hint": "map", "min_doc_count": 1}}, "e": {"significant_terms": {"field": "mtag", "missing": "alpha1", "execution_hint": "map", "min_doc_count": 1}}}}, "native")
    add("agg significant_terms map include", {"size": 0, "query": {"match": {"body": "omega"}}, "aggs": {"s": {"significant_terms": {"field": "mtag", "execution_hint": "map", "include": "a.*"}}}}, "aggregations")
    add("agg significant_terms numeric include", {"size": 0, "query": {"match": {"body": "omega"}}, "aggs": {"s": {"significant_terms": {"field": "qty", "include": [1, 2, 3]}}}}, "aggregations")
    # significant_text: `_source` read and analyzed natively (the field's index analyzer in Rust).
    add("agg significant_text", {"size": 0, "query": {"match": {"body": "omega"}}, "aggs": {"s": {"significant_text": {"field": "body"}}}}, "native")
    add("agg significant_text filter_duplicate_text", {"_sequential": True, "size": 0, "query": {"match": {"body": "pi rho"}}, "aggs": {"s": {"significant_text": {"field": "body", "filter_duplicate_text": True, "size": 5, "min_doc_count": 1}}}}, "native")
    add("agg significant_text hunspell", {"size": 0, "query": {"match": {"hun": "runners"}}, "aggs": {"s": {"significant_text": {"field": "hun", "min_doc_count": 1}}}}, "native")
    add("match hunspell stems", {"query": {"match": {"hun": "running houses"}}}, "native")
    add("agg significant_text source_fields", {"size": 0, "query": {"match": {"body": "xi"}}, "aggs": {"s": {"significant_text": {"field": "body", "source_fields": ["title", "body"], "min_doc_count": 1}}}}, "native")
    add("agg terms > significant_text dedup", {"_sequential": True, "size": 0, "query": {"match": {"body": "nu theta"}}, "aggs": {"t": {"terms": {"field": "tag", "size": 4}, "aggs": {"s": {"significant_text": {"field": "title", "filter_duplicate_text": True, "size": 3, "min_doc_count": 1}}}}}}, "native")
    add("agg filter > significant_text", {"size": 0, "query": {"match": {"body": "kappa"}}, "aggs": {"f": {"filter": {"range": {"n": {"gte": 1000}}}, "aggs": {"s": {"significant_text": {"field": "body", "size": 4}}}}}}, "native")
    add("agg significant_text match_all", {"size": 0, "aggs": {"s": {"significant_text": {"field": "title", "min_doc_count": 1, "chi_square": {}}}}}, "native")
    add("agg significant_text include", {"size": 0, "query": {"match": {"body": "omega"}}, "aggs": {"s": {"significant_text": {"field": "body", "include": "[a-m].*"}}}}, "native")
    add("agg significant_text exclude terms", {"size": 0, "query": {"match": {"body": "omega"}}, "aggs": {"s": {"significant_text": {"field": "body", "exclude": ["omega", "alpha"], "min_doc_count": 1}}}}, "native")
    add("agg terms > avg_bucket pipeline", {"size": 0, "query": {"match": {"body": "beta"}}, "aggs": {"t": {"terms": {"field": "tag", "size": 5}, "aggs": {"a": {"avg": {"field": "price"}}}}, "ab": {"avg_bucket": {"buckets_path": "t>a"}}, "mb": {"max_bucket": {"buckets_path": "t>_count"}}, "sb": {"stats_bucket": {"buckets_path": "t>a"}}}}, "native")
    add("agg date_histogram > derivative pipeline", {"size": 0, "aggs": {"d": {"date_histogram": {"field": "ts", "fixed_interval": "1d"}, "aggs": {"s": {"sum": {"field": "qty"}}, "dv": {"derivative": {"buckets_path": "s"}}, "cs": {"cumulative_sum": {"buckets_path": "s"}}, "bs": {"bucket_script": {"buckets_path": {"x": "s", "c": "_count"}, "script": "params.x / params.c"}}, "sel": {"bucket_selector": {"buckets_path": {"c": "_count"}, "script": "params.c > 10"}}, "mv": {"moving_fn": {"buckets_path": "s", "window": 3, "script": "MovingFunctions.unweightedAvg(values)"}}}}}}, "native")
    add("agg histogram > serial_diff and bucket_sort pipeline", {"size": 0, "query": {"match": {"body": "gamma"}}, "aggs": {"h": {"histogram": {"field": "price", "interval": 50}, "aggs": {"m": {"max": {"field": "qty"}}, "sd": {"serial_diff": {"buckets_path": "m", "lag": 2}}, "bs": {"bucket_sort": {"sort": [{"m": "desc"}], "size": 4}}}}, "pb": {"percentiles_bucket": {"buckets_path": "h>m"}}}}, "native")
    add("agg percentiles hdr", {"size": 0, "aggs": {"p": {"percentiles": {"field": "qty", "hdr": {"number_of_significant_value_digits": 3}}}}}, "native")
    add("agg percentiles hdr long, date, float and multi-valued", {"size": 0, "query": {"match": {"body": "gamma"}}, "aggs": {"a": {"percentiles": {"field": "n", "percents": [1, 50, 99.9], "keyed": False, "hdr": {"number_of_significant_value_digits": 1}}}, "b": {"percentiles": {"field": "ts", "hdr": {"number_of_significant_value_digits": 4}}}, "c": {"percentiles": {"field": "ratio", "hdr": {}}}, "d": {"percentiles": {"field": "m", "hdr": {"number_of_significant_value_digits": 2}}}}}, "native")
    add("agg percentile_ranks hdr and missing", {"size": 0, "aggs": {"r": {"percentile_ranks": {"field": "qty", "values": [0, 7, 39.5, 100], "hdr": {"number_of_significant_value_digits": 2}}}, "m": {"percentiles": {"field": "m", "missing": 3, "hdr": {}}}}}, "native")
    add("agg terms > hdr percentiles", {"size": 0, "query": {"match": {"body": "delta"}}, "aggs": {"t": {"terms": {"field": "tag", "size": 5}, "aggs": {"p": {"percentiles": {"field": "qty", "percents": [50, 95], "hdr": {}}}}}}}, "native")
    add("agg terms > hdr percentile_ranks", {"size": 0, "query": {"match": {"body": "delta"}}, "aggs": {"t": {"terms": {"field": "tag", "size": 5}, "aggs": {"r": {"percentile_ranks": {"field": "m", "values": [100, 900], "hdr": {}}}}}}}, "native")
    add("agg global > hdr percentiles", {"size": 0, "query": {"match": {"body": "delta"}}, "aggs": {"g": {"global": {}, "aggs": {"p": {"percentiles": {"field": "qty", "hdr": {"number_of_significant_value_digits": 3}}}}}}}, "native")
    add("agg terms include", {"size": 0, "aggs": {"t": {"terms": {"field": "tag", "include": "a.*"}}}}, "native")
    add("agg terms include regex", {"size": 0, "query": {"match": {"body": "beta"}}, "aggs": {"t": {"terms": {"field": "mtag", "size": 5, "include": "[a-g].*[0-4]"}}}}, "native")
    add("agg terms exclude regex", {"size": 0, "aggs": {"t": {"terms": {"field": "tag", "size": 6, "exclude": "(alpha|beta)"}}}}, "native")
    add("agg terms include and exclude regex", {"size": 0, "aggs": {"t": {"terms": {"field": "mtag", "size": 6, "include": "e.*", "exclude": ".*[13579]"}}}}, "native")
    add("agg terms include values", {"size": 0, "aggs": {"t": {"terms": {"field": "tag", "include": ["gamma", "pi", "no-such-tag"]}}}}, "native")
    add("agg terms exclude values", {"size": 0, "query": {"match": {"body": "gamma"}}, "aggs": {"t": {"terms": {"field": "mtag", "size": 5, "exclude": ["alpha1", "alpha2", "beta3"]}}}}, "native")
    add("agg terms include partition", {"size": 0, "aggs": {"t": {"terms": {"field": "mtag", "size": 50, "include": {"partition": 1, "num_partitions": 4}}}}}, "native")
    add("agg terms include key order min_doc_count 0", {"size": 0, "query": {"term": {"tag": "beta"}}, "aggs": {"t": {"terms": {"field": "mtag", "size": 8, "order": {"_key": "desc"}, "min_doc_count": 0, "include": "[d-k].*"}}}}, "native")
    add("agg terms include with sub", {"size": 0, "aggs": {"t": {"terms": {"field": "mtag", "size": 4, "include": ".*[2468]"}, "aggs": {"s": {"sum": {"field": "n"}}}}}}, "native")
    add("agg terms include under histogram", {"size": 0, "aggs": {"h": {"histogram": {"field": "n", "interval": 5000}, "aggs": {"t": {"terms": {"field": "tag", "size": 3, "exclude": ["alpha"]}}}}}}, "native")
    add("agg terms include missing", {"size": 0, "aggs": {"t": {"terms": {"field": "mtag", "size": 5, "missing": "none", "include": "n.*|a.*"}}}}, "native")
    add("agg terms exclude missing", {"size": 0, "aggs": {"t": {"terms": {"field": "mtag", "size": 5, "missing": "none", "exclude": ["none"]}}}}, "native")
    add("agg terms include execution_hint map", {"size": 0, "aggs": {"t": {"terms": {"field": "tag", "include": "a.*", "execution_hint": "map"}}}}, "aggregations")
    add("agg terms numeric include", {"size": 0, "aggs": {"t": {"terms": {"field": "sp", "include": [1, 2, 3]}}}}, "aggregations")
    # terms on numeric fields (LongTerms, DoubleTerms): the same order and thresholds.
    add("agg terms integer", {"size": 0, "aggs": {"t": {"terms": {"field": "qty"}}}}, "native")
    add("agg terms long, high cardinality", {"size": 0, "query": {"match": {"body": "alpha"}}, "aggs": {"t": {"terms": {"field": "n", "size": 7}}}}, "native")
    add("agg terms multi-valued integer + avg", {"size": 0, "aggs": {"t": {"terms": {"field": "mi", "size": 15}, "aggs": {"a": {"avg": {"field": "price"}}}}}}, "native")
    add("agg terms multi-valued long shard_size", {"size": 0, "query": {"match": {"body": "gamma delta"}}, "aggs": {"t": {"terms": {"field": "m", "size": 3, "shard_size": 5}}}}, "native")
    add("agg terms double", {"size": 0, "query": {"match": {"body": "beta"}}, "aggs": {"t": {"terms": {"field": "price", "size": 4}}}}, "native")
    add("agg terms multi-valued double", {"size": 0, "aggs": {"t": {"terms": {"field": "md", "size": 6}}}}, "native")
    add("agg terms float + min_doc_count 2", {"size": 0, "aggs": {"t": {"terms": {"field": "ratio", "min_doc_count": 2}}}}, "native")
    add("agg terms date", {"size": 0, "query": {"match": {"body": "eta"}}, "aggs": {"t": {"terms": {"field": "@timestamp", "size": 5}}}}, "native")
    add("agg terms integer + hits + sort", {"size": 5, "query": {"match": {"body": "delta"}}, "sort": [{"n": "asc"}], "aggs": {"t": {"terms": {"field": "qty", "size": 3}}}}, "native")
    add("agg date_histogram > terms integer", {"size": 0, "aggs": {"d": {"date_histogram": {"field": "ts", "calendar_interval": "week"}, "aggs": {"t": {"terms": {"field": "qty", "size": 2}}}}}}, "native")
    add("agg terms keyword > terms integer > max", {"size": 0, "query": {"match": {"body": "pi"}}, "aggs": {"t": {"terms": {"field": "tag", "size": 3}, "aggs": {"q": {"terms": {"field": "qty", "size": 2}, "aggs": {"m": {"max": {"field": "price"}}}}}}}}, "native")
    add("agg terms integer > cardinality", {"size": 0, "aggs": {"t": {"terms": {"field": "qty", "size": 4}, "aggs": {"k": {"cardinality": {"field": "tag"}}}}}}, "native")
    add("agg terms integer order _key", {"size": 0, "aggs": {"t": {"terms": {"field": "qty", "order": {"_key": "desc"}}}}}, "native")
    add("agg terms multi-valued long order _count asc", {"size": 0, "query": {"match": {"body": "delta"}}, "aggs": {"t": {"terms": {"field": "m", "size": 5, "order": {"_count": "asc"}}}}}, "native")
    add("agg terms double order _key asc size 4", {"size": 0, "aggs": {"t": {"terms": {"field": "price", "size": 4, "order": {"_key": "asc"}}}}}, "native")
    add("agg terms integer missing", {"size": 0, "aggs": {"t": {"terms": {"field": "sp", "missing": 0}}}}, "native")
    add("agg terms unsigned_long", {"size": 0, "aggs": {"t": {"terms": {"field": "ul", "size": 3}}}}, "aggregations")
    # post_filter: the hits are "query AND filter", scored by the query alone;
    # aggregations see every match of the query.
    add("post_filter", {"query": {"match": {"body": "alpha"}}, "post_filter": {"term": {"tag": "beta"}}}, "native")
    add("post_filter + aggs", {"query": {"match": {"body": "alpha"}}, "post_filter": {"term": {"tag": "beta"}}, "aggs": {"t": {"terms": {"field": "tag"}}, "p": {"sum": {"field": "price"}}}}, "native")
    # A range post_filter resolves to OpenSearch's approximation (at most track_total_hits
    # matches, in BKD order): not the range, so OpenSearch answers.
    add("post_filter size 0", {"size": 0, "query": {"match_all": {}}, "post_filter": {"range": {"n": {"gte": 100, "lt": 900}}}}, "approximate")
    add("post_filter size 0 term", {"size": 0, "query": {"match_all": {}}, "post_filter": {"term": {"tag": "beta"}}}, "native")
    add("post_filter sort", {"query": {"match": {"body": "gamma"}}, "sort": [{"n": "desc"}], "post_filter": {"bool": {"should": [{"term": {"tag": "alpha"}}, {"term": {"tag": "delta"}}]}}}, "native")
    add("post_filter bool query paged", {"from": 5, "size": 7, "query": {"bool": {"must": [{"match": {"body": "alpha"}}], "should": [{"match": {"title": "beta"}}]}}, "post_filter": {"range": {"sp": {"gte": 0}}}}, "approximate")
    add("post_filter bool query paged exists", {"from": 5, "size": 7, "query": {"bool": {"must": [{"match": {"body": "alpha"}}], "should": [{"match": {"title": "beta"}}]}}, "post_filter": {"exists": {"field": "sp"}}}, "native")
    add("post_filter no total", {"track_total_hits": False, "query": {"match": {"body": "beta delta"}}, "post_filter": {"term": {"tag": "gamma"}}}, "native")
    add("post_filter nothing", {"query": {"match": {"body": "alpha"}}, "post_filter": {"term": {"tag": "no-such-tag"}}}, "native")
    # min_score: by score natively, OpenSearch's MinimumScoreCollector around every collector
    # (aggregations too); behind a sort it stays on Lucene.
    add("min_score", {"query": {"match": {"body": "alpha"}}, "min_score": 0.3}, "native")
    add("min_score disjunction", {"query": {"match": {"body": "alpha beta gamma"}}, "min_score": 1.2}, "native")
    add("min_score + aggs", {"query": {"match": {"body": "beta delta"}}, "min_score": 0.8, "aggs": {"t": {"terms": {"field": "tag"}}, "s": {"stats": {"field": "qty"}}}}, "native")
    add("min_score size 0", {"size": 0, "query": {"match": {"body": "gamma"}}, "min_score": 0.5}, "native")
    add("min_score size 0 aggs", {"size": 0, "query": {"match": {"body": "alpha omega"}}, "min_score": 0.9, "aggs": {"m": {"terms": {"field": "mtag", "size": 5}}, "p": {"avg": {"field": "price"}}}}, "native")
    add("min_score + post_filter", {"query": {"match": {"body": "alpha beta"}}, "min_score": 0.6, "post_filter": {"term": {"tag": "gamma"}}}, "native")
    add("min_score nothing passes", {"query": {"match": {"body": "alpha"}}, "min_score": 1000}, "native")
    add("min_score everything passes", {"query": {"match_all": {}}, "min_score": 0}, "native")
    add("min_score no total", {"track_total_hits": False, "query": {"match": {"body": "delta"}}, "min_score": 0.4}, "native")
    add("min_score sort", {"query": {"match": {"body": "alpha"}}, "min_score": 0.3, "sort": [{"n": "desc"}]}, "native")
    add("min_score sort keyword + track_scores", {"query": {"match": {"body": "beta gamma"}}, "min_score": 0.9, "sort": [{"tag": "asc"}, {"n": "desc"}], "track_scores": True}, "native")
    add("min_score sort by score then n", {"query": {"match": {"body": "alpha delta"}}, "min_score": 0.7, "sort": ["_score", {"n": "asc"}], "size": 5}, "native")
    add("min_score sort _doc", {"query": {"match": {"body": "omega"}}, "min_score": 0.5, "sort": ["_doc"], "size": 7}, "native")
    add("min_score sort search_after", {"query": {"match": {"body": "alpha"}}, "min_score": 0.3, "sort": [{"n": "desc"}, {"qty": "asc"}], "search_after": [50, 3], "size": 6}, "native")
    add("min_score sort nothing passes", {"query": {"match": {"body": "alpha"}}, "min_score": 1000, "sort": [{"n": "desc"}], "track_scores": True}, "native")
    add("min_score sort + aggs", {"query": {"match": {"body": "gamma"}}, "min_score": 0.6, "sort": [{"price": "asc"}], "aggs": {"s": {"stats": {"field": "qty"}}}}, "native")
    # terminate_after: native where Lucene collects document by document (a scored search
    # over a query whose bulk scorer hands out no ranges, anything under a post_filter) and for
    # a size-0 count over a term or match-all; Lucene's otherwise.
    add("terminate_after", {"query": {"match": {"body": "alpha"}}, "terminate_after": 5}, "native")
    add("terminate_after disjunction", {"size": 3, "query": {"match": {"body": "alpha beta"}}, "terminate_after": 50}, "native")
    add("terminate_after size 0 term", {"size": 0, "query": {"term": {"tag": "beta"}}, "terminate_after": 10}, "native")
    add("terminate_after size 0 match_all", {"size": 0, "query": {"match_all": {}}, "terminate_after": 100}, "native")
    add("terminate_after size 0 no query", {"size": 0, "terminate_after": 3}, "native")
    add("terminate_after size 0 bool filter", {"size": 0, "query": {"bool": {"filter": [{"term": {"tag": "gamma"}}]}}, "terminate_after": 20}, "native")
    add("terminate_after size 0 no total", {"size": 0, "track_total_hits": False, "query": {"match": {"body": "beta gamma"}}, "terminate_after": 7}, "native")
    add("terminate_after sort track_scores", {"query": {"match": {"body": "gamma"}}, "sort": [{"n": "desc"}], "track_scores": True, "terminate_after": 40}, "native")
    add("terminate_after sort score then field", {"query": {"match": {"body": "delta"}}, "sort": ["_score", {"n": "asc"}], "terminate_after": 25}, "native")
    add("terminate_after post_filter", {"query": {"match_all": {}}, "post_filter": {"term": {"tag": "alpha"}}, "terminate_after": 7}, "native")
    add("terminate_after not reached", {"track_total_hits": True, "query": {"match": {"body": "omega"}}, "terminate_after": 100000}, "native")
    # Unscored: native over a term query, which the query cache never holds (a cached query's
    # bulk scorer hands out ranges, as Lucene's match-all does).
    add("terminate_after field sort", {"query": {"match": {"body": "alpha"}}, "sort": [{"n": "desc"}], "terminate_after": 5}, "native")
    add("terminate_after keyword sort", {"query": {"match": {"body": "gamma"}}, "sort": [{"tag": "asc"}, {"n": "asc"}], "terminate_after": 60, "size": 20}, "native")
    add("terminate_after field sort range", {"query": {"range": {"n": {"gte": 100}}}, "sort": [{"n": "desc"}], "terminate_after": 5}, "terminate_after")
    add("terminate_after match_all hits", {"query": {"match_all": {}}, "terminate_after": 5}, "terminate_after")
    add("terminate_after aggs", {"size": 0, "query": {"match": {"body": "alpha"}}, "terminate_after": 5, "aggs": {"t": {"terms": {"field": "tag"}}}}, "terminate_after")
    add("profile", {"query": {"match": {"body": "alpha"}}, "profile": True}, "native")
    # timeout: native, checked before and after the native search as ContextIndexSearcher
    # checks it before each segment; none of these reaches it.
    add("timeout", {"query": {"match": {"body": "alpha"}}, "timeout": "10s"}, "native")
    add("timeout sort aggs", {"query": {"match": {"body": "beta"}}, "timeout": "30s", "sort": [{"n": "asc"}], "aggs": {"t": {"terms": {"field": "tag"}}}}, "native")
    # collapse: CollapsingTopDocsCollector natively, on a keyword or numeric field, by score or
    # any native sort, paged, behind a post_filter or min_score, beside aggregations.
    add("collapse", {"query": {"match": {"body": "alpha"}}, "collapse": {"field": "tag"}}, "native")
    add("collapse numeric sorted", {"query": {"match": {"body": "beta gamma"}}, "collapse": {"field": "qty"}, "sort": [{"n": "desc"}]}, "native")
    add("collapse missing values track_scores", {"query": {"match": {"body": "beta"}}, "collapse": {"field": "sp"}, "sort": [{"price": "asc"}], "track_scores": True, "size": 30}, "native")
    add("collapse keyword sort two keys", {"query": {"match": {"body": "delta"}}, "collapse": {"field": "tag"}, "sort": [{"ts": "desc"}, "_score"], "size": 15}, "native")
    add("collapse paged", {"query": {"match": {"body": "alpha omega"}}, "collapse": {"field": "qty"}, "from": 5, "size": 10}, "native")
    add("collapse search_after keyword", {"query": {"match": {"body": "omega"}}, "collapse": {"field": "tag"}, "sort": [{"tag": "asc"}], "search_after": ["delta"], "size": 5}, "native")
    add("collapse search_after numeric desc", {"query": {"match": {"body": "gamma"}}, "collapse": {"field": "qty"}, "sort": [{"qty": "desc"}], "search_after": [20], "size": 8}, "native")
    add("collapse post_filter", {"query": {"match": {"body": "alpha"}}, "collapse": {"field": "qty"}, "post_filter": {"term": {"tag": "beta"}}}, "native")
    add("collapse min_score", {"query": {"match": {"body": "alpha beta"}}, "collapse": {"field": "tag"}, "min_score": 0.8}, "native")
    add("collapse + aggs", {"query": {"match": {"body": "gamma"}}, "collapse": {"field": "tag"}, "aggs": {"s": {"stats": {"field": "qty"}}}}, "native")
    add("collapse inner_hits", {"query": {"match": {"body": "alpha"}}, "collapse": {"field": "tag", "inner_hits": {"name": "top", "size": 2, "sort": [{"n": "asc"}]}}}, "either")
    add("collapse score ascending", {"query": {"match": {"body": "beta"}}, "collapse": {"field": "sp"}, "sort": [{"_score": "asc"}]}, "native")
    add("collapse double field", {"query": {"match": {"body": "delta"}}, "collapse": {"field": "price"}, "size": 12}, "native")
    add("collapse terminate_after", {"query": {"match": {"body": "alpha"}}, "collapse": {"field": "tag"}, "terminate_after": 50}, "native")
    add("collapse terminate_after not reached", {"track_total_hits": True, "query": {"match": {"body": "omega"}}, "collapse": {"field": "qty"}, "terminate_after": 100000}, "native")
    add("collapse terminate_after field sort", {"query": {"match": {"body": "beta"}}, "collapse": {"field": "qty"}, "sort": [{"n": "desc"}], "terminate_after": 300, "size": 6}, "native")
    add("collapse terminate_after track_scores", {"query": {"match": {"body": "gamma"}}, "collapse": {"field": "tag"}, "sort": [{"price": "asc"}], "track_scores": True, "terminate_after": 120}, "native")
    add("collapse terminate_after match_all", {"query": {"match_all": {}}, "collapse": {"field": "tag"}, "sort": [{"n": "asc"}], "terminate_after": 50}, "terminate_after")
    # Scored with statistics the native engine does not have: cross-shard (dfs) or blended
    # TermStates (cross_fields; tie_breaker 1 makes Lucene rewrite the dismax to a boolean).
    add("cross_fields", {"query": {"multi_match": {"query": "alpha", "type": "cross_fields", "fields": ["body", "title"], "tie_breaker": 1}}}, "native")
    add("cross_fields two terms", {"query": {"multi_match": {"query": "alpha gamma", "type": "cross_fields", "fields": ["body", "title"]}}}, "native")
    add("fuzzy", {"query": {"fuzzy": {"body": "alpah"}}}, "native")
    add("fuzzy keyword", {"query": {"fuzzy": {"tag": {"value": "gamna", "fuzziness": 2}}}}, "native")
    add("match fuzziness", {"query": {"match": {"body": {"query": "alpah betta", "fuzziness": "AUTO"}}}}, "native")
    add("fuzzy in bool", {"query": {"bool": {"must": [{"match": {"body": "gamma"}}], "should": [{"fuzzy": {"body": "delda"}}]}}}, "native")
    add("dfs_query_then_fetch", {"_params": "&search_type=dfs_query_then_fetch", "query": {"match": {"body": "alpha"}}}, "native")
    # rescore: OpenSearch's QueryRescorer natively, every score_mode, windows below and past the
    # hits asked for, chained rescorers, beside aggregations and a post_filter.
    add("rescore", {"query": {"match": {"body": "alpha"}}, "rescore": {"window_size": 20, "query": {"rescore_query": {"match": {"title": "beta"}}}}}, "native")
    add("rescore terminate_after", {"query": {"match": {"body": "alpha"}}, "terminate_after": 40, "rescore": {"window_size": 30, "query": {"rescore_query": {"match": {"title": "gamma"}}}}}, "native")
    add("rescore terminate_after disjunction", {"size": 5, "query": {"match": {"body": "beta delta"}}, "terminate_after": 200, "rescore": {"window_size": 100, "query": {"rescore_query": {"match": {"body": "omega"}}, "score_mode": "multiply"}}}, "native")
    add("rescore weights max", {"query": {"match": {"body": "alpha beta"}}, "rescore": {"window_size": 50, "query": {"rescore_query": {"match": {"body": "gamma"}}, "query_weight": 0.7, "rescore_query_weight": 1.3, "score_mode": "max"}}}, "native")
    add("rescore min", {"query": {"match": {"body": "delta"}}, "rescore": {"window_size": 5, "query": {"rescore_query": {"term": {"tag": "alpha"}}, "score_mode": "min"}}}, "native")
    add("rescore avg paged", {"from": 10, "size": 10, "query": {"match": {"body": "omega"}}, "rescore": {"window_size": 15, "query": {"rescore_query": {"match_phrase": {"body": "alpha beta"}}, "score_mode": "avg"}}}, "native")
    add("rescore multiply", {"query": {"match": {"body": "gamma"}}, "rescore": {"window_size": 100, "query": {"rescore_query": {"range": {"qty": {"gte": 10}}}, "score_mode": "multiply", "rescore_query_weight": 2}}}, "either")
    add("rescore multiply exact", {"query": {"match": {"body": "gamma"}}, "rescore": {"window_size": 100, "query": {"rescore_query": {"bool": {"must": [{"match": {"title": "alpha"}}], "filter": [{"range": {"qty": {"gte": 10}}}]}}, "score_mode": "multiply", "rescore_query_weight": 2}}}, "native")
    add("rescore chained", {"query": {"match": {"body": "alpha"}}, "rescore": [{"window_size": 30, "query": {"rescore_query": {"match": {"title": "gamma"}}}}, {"window_size": 8, "query": {"rescore_query": {"match": {"body": "delta"}}, "score_mode": "max", "query_weight": 0.5}}]}, "native")
    add("rescore + aggs post_filter", {"query": {"match": {"body": "beta"}}, "post_filter": {"term": {"tag": "gamma"}}, "aggs": {"t": {"terms": {"field": "tag"}}}, "rescore": {"window_size": 40, "query": {"rescore_query": {"match": {"title": "alpha"}}}}}, "native")
    add("rescore no matches", {"query": {"match": {"body": "alpha"}}, "rescore": {"window_size": 20, "query": {"rescore_query": {"term": {"tag": "no-such-tag"}}}}}, "native")
    return q


def failed_shards(resp):
    """A search response's shard failures. OpenSearch answers HTTP 200 with the
    other shards' hits when some fail (allow_partial_search_results), so a
    failed shard reads as hits that are missing, not as an error."""
    sh = resp.get("_shards") or {}
    if not sh.get("failed"):
        return []
    reasons = [f"shard {f.get('shard')}: {(f.get('reason') or {}).get('type')}: {(f.get('reason') or {}).get('reason')}"
               for f in sh.get("failures", [])]
    return reasons or [f"{sh['failed']} of {sh.get('total')} shards failed"]


def complete(resp):
    """`resp`, unless a shard failed: a partial answer is no reference."""
    failed = failed_shards(resp)
    if failed:
        raise RuntimeError(f"partial response: {'; '.join(failed)}")
    return resp


def shape(resp, body):
    """The part of a search response both engines must agree on."""
    hits = resp["hits"]
    total = hits.get("total")
    out = {
        "failed_shards": failed_shards(resp),
        "total": total,
        "max_score": hits.get("max_score"),
        "hits": [(h["_id"], h.get("_score"), h.get("sort")) for h in hits["hits"]],
    }
    if "aggregations" in resp:
        out["aggs"] = resp["aggregations"]
    out["terminated_early"] = resp.get("terminated_early")
    out["timed_out"] = resp.get("timed_out")
    if "highlight" in json.dumps(body):
        out["highlight"] = [h.get("highlight") for h in hits["hits"]]
    if "suggest" in body:
        out["suggest"] = resp.get("suggest")
    return out


def same(a, b):
    """Equal, with scores compared to 1e-5; hits whose scores tie may swap."""
    if a.get("timed_out") or b.get("timed_out"):
        return "timed out"
    if a.get("failed_shards") or b.get("failed_shards"):
        return f"failed shards: {a.get('failed_shards')} vs {b.get('failed_shards')}"
    if a["total"] != b["total"]:
        return f"total {a['total']} vs {b['total']}"
    for k in ("aggs", "highlight", "suggest", "terminated_early", "timed_out"):
        if a.get(k) != b.get(k):
            return f"{k} differ: {json.dumps(a.get(k), sort_keys=True)[:1500]} vs {json.dumps(b.get(k), sort_keys=True)[:1500]}"
    for page in (a, b):
        for score in [page["max_score"], *(h[1] for h in page["hits"])]:
            if score is not None and (type(score) not in (int, float) or not math.isfinite(score)):
                return f"invalid score {score}"
    ma, mb = a["max_score"], b["max_score"]
    if (ma is None) != (mb is None) or (ma is not None and abs(ma - mb) > 1e-5 * max(1, abs(mb))):
        return f"max_score {ma} vs {mb}"
    if len(a["hits"]) != len(b["hits"]):
        return f"{len(a['hits'])} hits vs {len(b['hits'])}"
    # Match each reference occurrence once. Equal scores do not override a secondary sort.
    remaining = {}
    for doc, score, sort in b["hits"]:
        remaining.setdefault(doc, []).append((score, sort))
    for i, (x, y) in enumerate(zip(a["hits"], b["hits"])):
        sx, sy = x[1], y[1]
        if x[2] != y[2] or (sx is None) != (sy is None) or (
                sx is not None and abs(sx - sy) > 1e-5 * max(1, abs(sy))):
            return f"hit {i}: {x} vs {y}"
        if sx is None and x[0] != y[0]:
            return f"hit {i}: {x} vs {y}"
        candidates = remaining.get(x[0], [])
        for j, (score, sort) in enumerate(candidates):
            if sort == x[2] and ((sx is None and score is None) or (
                    sx is not None and score is not None and abs(score - sx) <= 1e-5 * max(1, abs(score)))):
                candidates.pop(j)
                break
        else:
            return f"unmatched hit {i}: {x}"
    return None


def search_url(index, body):
    """`_search`, with a matrix row's `_params` (URL parameters) moved to the query string."""
    params = body.get("_params", "")
    if body.get("_sequential"):
        # One shard at a time as well: the shared hash races between shards too.
        params += "&max_concurrent_shard_requests=1"
    return f"/{index}/_search?request_cache=false{params}", {k: v for k, v in body.items() if k not in ("_params", "_sequential")}


def search(index, body):
    """A matrix row's `_search`. A `_sequential` row runs one shard at a time and with
    concurrent segment search off on the index: OpenSearch's own answer to it races between
    threads (DeDuplicatingTokenFilter hashes into one static MurmurHash3.Hash128 shared by every
    searching thread), so only a single-threaded search is a reference."""
    url, b = search_url(index, body)
    if not body.get("_sequential"):
        return req("POST", url, b)
    concurrency(index, "none")
    try:
        return req("POST", url, b)
    finally:
        concurrency(index, None)


def concurrency(index, mode):
    try:
        req("PUT", f"/{index}/_settings", {"index.search.concurrent_segment_search.mode": mode})
    except RuntimeError:
        # A 2.x node without the mode setting: concurrent search is off there by default.
        pass


def run_matrix(index, shards, label, shapes="fast", index_sorted=False, rows=None):
    """The whole matrix (or `rows`) against the Lucene reference, under one routing mode."""
    label = f"{label}/{shapes}"
    set_shapes(index, shapes)
    # OpenSearch's approximation is the reference here: rows that expect "approximate" stay on it.
    # check_exact_approximation covers the default, which answers them natively and exactly.
    set_exact_approximation(index, False)
    try:
        return run_matrix_rows(index, shards, label, shapes, index_sorted, rows)
    finally:
        set_exact_approximation(index, None)


def check_exact_approximation(index, shards, label):
    """With `index.search.approximation.exact` at its default, the rows OpenSearch would approximate run
    natively. Exact totals disable range approximation. The numeric rows use queries
    where stock agrees with exact sorting. compare_sort_modes.py covers cases where
    even an exact total leaves point skipping enabled."""
    # A post_filter's approximation is not the query's: those rows stay on OpenSearch either way.
    rows = [(n, b) for n, b, e in matrix() if e == "approximate" and "post_filter" not in b]
    check(rows, f"{label} {index}: no approximate rows")
    set_native(index, False)
    approx, exact = {}, {}
    for name, body in rows:
        approx[name] = shape(complete(search(index, body)), search_url(index, body)[1])
        exact[name] = shape(complete(search(index, {**body, "track_total_hits": True})), search_url(index, body)[1])
    set_native(index, True)
    for name, body in rows:
        before = stats()
        got = shape(search(index, body), search_url(index, body)[1])
        after = stats()
        ran_native = after["accelerated_queries"] - before["accelerated_queries"]
        check(ran_native == shards, f"{label} {index} [{name}]: exact approximation ran native on {ran_native} of {shards} shards; fallbacks {fallback_delta(before, after)}")
        check(got["total"] == approx[name]["total"], f"{label} {index} [{name}]: total {got['total']} vs OpenSearch's {approx[name]['total']}")
        # Only the hits: the exact request's total and early termination are its own.
        loose = {"total": None, "terminated_early": None}
        diff = same({**got, **loose}, {**exact[name], **loose})
        check(diff is None, f"{label} {index} [{name}]: exact approximation differs from the exact answer: {diff}")


# Some versions reject these requests before collecting any hits. Only
# these exact errors are usable references. Compare the candidate too.
_COMPILER_OPTIONS = "illegal compiler options [{max_loop_counter=100}] specified"
_WILDCARD_SORT = ("Can't load fielddata on [wc] because fielddata is unsupported on "
                  "fields of type [wildcard]. Use doc values instead.")
_REJECTIONS = {
    "terms_set script options": _COMPILER_OPTIONS,
    "intervals script filter options": _COMPILER_OPTIONS,
    "sort wildcard": _WILDCARD_SORT,
    "sort wildcard desc": _WILDCARD_SORT,
}


def matrix_reference(index, name, body, rejected):
    _, request = search_url(index, body)
    if name not in _REJECTIONS:
        return shape(complete(search(index, body)), request)
    status, resp = raw_search(index, body)
    if status == 200:
        return shape(complete(resp), request)
    err = resp.get("error", {})
    causes = err.get("root_cause", []) if isinstance(err, dict) else []
    # The intervals parser wraps the compiler exception in a field error.
    if (name == "intervals script filter options" and len(causes) == 1
            and causes[0].get("type") == "x_content_parse_exception"
            and causes[0].get("reason", "").endswith("[match] failed to parse field [filter]")):
        causes = [err.get("caused_by", {})]
    if (status != 400 or not causes or any(
            c.get("type") != "illegal_argument_exception" or c.get("reason") != _REJECTIONS[name]
            for c in causes)):
        raise RuntimeError(f"unexpected stock response {status}: {resp}")
    rejected[name] = (status, error_shape(resp))
    return None


def compare_rejection(index, name, body, label, expected):
    status, resp = raw_search(index, body)
    actual = (status, error_shape(resp))
    check(actual == expected, f"{label} {index} [{name}] expected {expected}, got {actual}")


def run_matrix_rows(index, shards, label, shapes, index_sorted, rows):
    queries = list(rows) if rows is not None else matrix()
    if not queries or len({name for name, _, _ in queries}) != len(queries):
        raise AssertionError(f"{label} {index}: empty or duplicate matrix rows")
    set_native(index, False)
    before = stats()
    reference, rejected = {}, {}
    for name, body, _ in queries:
        try:
            reference[name] = matrix_reference(index, name, body, rejected)
        except RuntimeError as e:
            check(False, f"{label} {index} [{name}] reference failed: {str(e)[:300]}")
            UNVERIFIABLE.append(f"{label} {index} [{name}]")
    after = stats()
    for key in ("accelerated_queries", "direct_searches"):
        check(before[key] == after[key], f"{label} {index} reference advanced {key}")
    set_native(index, True)
    native_total = 0
    for name, body, expect in queries:
        if name in rejected:
            compare_rejection(index, name, body, label, rejected[name])
            continue
        if name not in reference:
            continue
        if expect == "slow":
            expect = "native" if shapes == "all" else "slower_shape"
        if expect == "slow_agg":
            # An aggregation OpenSearch answers faster (an early-terminating sorted read, the
            # filter rewrite): native only under accelerated_shapes: all.
            expect = "native" if shapes == "all" else "aggregations"
        if expect == "aggregations":
            # A type or shape with no native node: the reason names the type (aggregation_<type>)
            # or the shape (aggregation_shape).
            expect = "aggregation*"
        if expect == "time_series_order" and index_sorted:
            # IndexShard enables the time-series segment order only on a shard without
            # an index sort; an index-sorted shard visits segments in order, as native does.
            expect = "native"
        before = stats()
        url, b = search_url(index, body)
        got = shape(search(index, body), b)
        after = stats()
        diff = same(got, reference[name])
        check(diff is None, f"{label} {index} [{name}]: native-enabled response differs from Lucene: {diff}")
        ran_native = after["accelerated_queries"] - before["accelerated_queries"]
        errors = after["accelerated_errors"] - before["accelerated_errors"]
        check(errors == 0, f"{label} {index} [{name}]: {errors} native errors")
        if expect == "collector":
            collected = after["opensearch_collector_queries"] - before["opensearch_collector_queries"]
            check(collected == shards, f"{label} {index} [{name}]: expected {shards} collector queries, got {collected}")
            expect = "native"
        if expect == "either":
            # The two engines' responses agree (checked above); where it ran is not pinned.
            print(f"  {label} {index} [{name}]: native on {ran_native} of {shards} shards, fallbacks {fallback_delta(before, after)}")
            native_total += ran_native
        elif expect == "native":
            check(ran_native == shards, f"{label} {index} [{name}]: ran native on {ran_native} of {shards} shards; fallbacks {fallback_delta(before, after)}")
            native_total += ran_native
        else:
            delta = fallback_delta(before, after)
            if expect == "fallback":
                matched = sum(delta.values())
            elif expect.endswith("*"):
                matched = sum(v for k, v in delta.items() if k.startswith(expect[:-1]))
            else:
                matched = delta.get(expect, 0)
            print(f"  {label} {index} [{name}]: fallback {delta}")
            check(ran_native == 0 and matched == shards,
                  f"{label} {index} [{name}]: expected fallback '{expect}' on {shards} shards, got native={ran_native} fallbacks={delta}")
    return native_total


SCROLLS = [
    ("scroll by score", {"size": 7, "query": {"match": {"body": "alpha beta"}}}),
    ("scroll by _doc", {"size": 50, "query": {"match_all": {}}, "sort": ["_doc"]}),
    ("scroll sorted", {"size": 9, "query": {"match": {"body": "gamma"}}, "sort": [{"n": "desc"}, {"tag": "asc"}]}),
    ("scroll score track_scores", {"size": 11, "query": {"bool": {"should": [{"match": {"body": "delta"}}, {"term": {"tag": "beta"}}]}}, "track_scores": True}),
    ("scroll + post_filter", {"size": 6, "query": {"match": {"body": "omega"}}, "post_filter": {"term": {"tag": "alpha"}}}),
]


def raw_search(index, body):
    """`_search` as (HTTP status, body), an error response included."""
    url, b = search_url(index, body)
    r = urllib.request.Request(BASE + url, data=json.dumps(b).encode(), method="POST",
                               headers={"content-type": "application/json"})
    try:
        with urllib.request.urlopen(r, timeout=120) as resp:
            return resp.status, json.load(resp)
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read().decode())


def error_shape(resp, suppressed=True):
    """A failed search's response with the parts that name a node or time dropped, and its
    shard failures in shard order; without `suppressed`, the other slices' exceptions a
    concurrent search adds to the first are dropped too."""
    drop = ("node", "took") if suppressed else ("node", "took", "suppressed")

    def norm(v):
        if isinstance(v, dict):
            return {k: norm(x) for k, x in v.items() if k not in drop}
        if isinstance(v, list):
            items = [norm(x) for x in v]
            if items and all(isinstance(x, dict) and "shard" in x for x in items):
                items.sort(key=lambda x: (x.get("index") or "", x["shard"]))
            return items
        return v
    out = norm(resp)
    if isinstance(out, dict) and "hits" in out:
        out = {"_shards": out.get("_shards"), "hits": shape(resp, {})}
    return out


def script_errors(index, shards):
    """Painless scripts that throw at run time (score, function_score and filter scripts): the native engine runs them (each passed the
    static check) and fails exactly as stock does -- the same status, exception type, reason,
    script_stack and position -- without re-running the search in Java (no fallback)."""
    rows = [
        ("unmapped field", "doc['nosuch'].value"),
        ("division by zero", "long z = doc['n'].value - doc['n'].value; return 1 / z;"),
        ("missing value", "doc['sp'].value + 1"),
        ("null receiver", "String s = params.missing; return s.length();"),
        ("negative score", "doc['qty'].value - 1000"),
        ("array index", "int[] a = new int[2]; return a[(int) doc['qty'].value + 2];"),
    ]
    queries = [(name, {"query": {"script_score": {"query": {"match": {"body": "alpha"}}, "script": {"source": source}}}})
               for name, source in rows]

    def fs(functions):
        return {"query": {"function_score": {"query": {"match": {"body": "alpha"}}, "functions": functions}}}

    # function_score: a script function's exception or negative score, and the query's own
    # errors around a script function (a missing field value, an invalid final score).
    queries += [
        ("function missing value", fs([{"script_score": {"script": {"source": "doc['sp'].value + 1"}}}])),
        ("function negative score", fs([{"script_score": {"script": {"source": "-1 - doc['n'].value"}}}])),
        ("function beside a missing value", fs([{"script_score": {"script": {"source": "2"}}},
                                                {"field_value_factor": {"field": "sp"}}])),
        ("function NaN score", {"query": {"function_score": {"query": {"match": {"body": "alpha"}}, "boost_mode": "replace",
                                                            "functions": [{"script_score": {"script": {"source": "Double.NaN"}}}]}}}),
    ]
    # A sort script's exception.
    queries += [
        ("sort missing value", {"query": {"match": {"body": "alpha"}},
                                "sort": [{"_script": {"type": "number", "script": {"source": "doc['sp'].value"}}}]}),
    ]
    # Aggregation scripts: the script's exception, and a value that is not a number.
    queries += [
        ("agg script missing value", {"size": 0, "aggs": {"s": {"sum": {"script": {"source": "doc['sp'].value"}}}}}),
        ("agg script string value", {"size": 0, "aggs": {"s": {"max": {"script": {"source": "doc['tag'].size() == 0 ? 1 : doc['tag'].value"}}}}}),
    ]
    # intervals: a script filter's exception.
    queries += [
        ("interval filter division by zero", {"query": {"intervals": {"body": {"match": {"query": "alpha beta",
                                              "filter": {"script": {"source": "1 / (interval.start - interval.start) > 0"}}}}}}}),
    ]
    # A scripted similarity's exception.
    queries += [
        ("similarity script throws", {"query": {"match": {"tuned.scrx": "alpha"}}}),
        ("similarity negative score", {"query": {"match": {"tuned.scrn": "alpha"}}}),
    ]
    # terms_set: a minimum_should_match_script's exception.
    queries += [
        ("terms_set minimum missing value", {"query": {"terms_set": {"mtag": {"terms": ["alpha1", "beta2"],
                                             "minimum_should_match_script": {"source": "doc['sp'].value"}}}}}),
    ]
    # script queries: a filter script's exception.
    queries += [
        ("filter missing value", {"query": {"bool": {"filter": [{"script": {"script": {"source": "doc['sp'].value > 1"}}}]}}}),
        ("filter unmapped field", {"query": {"bool": {"must": [{"match": {"body": "alpha"}}],
                                                      "filter": [{"script": {"script": {"source": "doc['nosuch'].value > 0"}}}]}}}),
    ]
    for name, body in queries:
        set_native(index, False)
        want = raw_search(index, body)
        set_native(index, True)
        before = stats()
        got = raw_search(index, body)
        after = stats()
        label = f"script errors {index} [{name}]"
        check(want[0] != 200 or failed_shards(want[1]), f"{label}: the stock engine fails ({want[0]})")
        check(got[0] == want[0], f"{label}: status {got[0]} vs stock {want[0]}")
        # A request with aggregations runs concurrently in stock (search.concurrent_segment_search
        # auto): each slice's first exception after the first is suppressed into it. The native
        # aggregation stops at the first.
        whole = not name.startswith("agg ")
        a, b = error_shape(got[1], whole), error_shape(want[1], whole)
        check(a == b, f"{label}: native error differs from stock: {json.dumps(a, sort_keys=True)[:1500]} vs {json.dumps(b, sort_keys=True)[:1500]}")
        delta = fallback_delta(before, after)
        check(not delta, f"{label}: no fallback (the script never re-runs in Java), got {delta}")
        check(after["accelerated_errors"] == before["accelerated_errors"], f"{label}: not counted as a native error")
        failed = after["script_errors"] - before["script_errors"]
        check(failed >= 1, f"{label}: {failed} script errors counted on {shards} shards")
        print(f"  {label}: status {got[0]}, {failed} script errors, no fallback")


def js_rows():
    """JavaScript scripts beside the same scripts in Painless, in each context the js engine
    serves: (name, js body, Painless body). The sources read alike in both languages."""
    rows = []

    def both(name, make, js, painless=None):
        rows.append((name, make({"lang": "js", "source": js}), make({"source": painless or js})))

    score = lambda s: {"query": {"script_score": {"query": {"match": {"body": "alpha"}}, "script": s}}}
    both("score double field", lambda s: score(dict(s, params={"w": 0.5})), "doc['price'].size() == 0 ? 1 : Math.abs(doc['price'].value) * params.w + 1")
    both("score reading _score", score, "_score * 2 + (doc['qty'].size() == 0 ? 0 : doc['qty'].value)")
    both("score keyword", score, "doc['tag'].size() > 0 && doc['tag'].value == 'gamma' ? 3 : 1")
    both("score body", score, "let t = 0; for (const v of doc['m']) { t += v; } return t + 1;",
         "long t = 0; for (def v : doc['m']) { t += v; } return t + 1;")
    both("score date millis", score, "doc['ts'].size() == 0 ? 1 : doc['ts'].value / 1e12",
         "doc['ts'].size() == 0 ? 1 : doc['ts'].value.toInstant().toEpochMilli() / 1e12")
    both("function_score script", lambda s: {"query": {"function_score": {"query": {"match": {"body": "beta"}},
         "functions": [{"script_score": {"script": s}}]}}}, "doc['n'].value % 5 + 0.5")
    both("filter script", lambda s: {"query": {"bool": {"must": [{"match": {"body": "alpha"}}], "filter": [{"script": {"script": s}}]}}},
         "doc['qty'].size() > 0 && doc['qty'].value > 3")
    both("filter script count", lambda s: {"size": 0, "track_total_hits": True, "query": {"bool": {"filter": [{"script": {"script": s}}]}}},
         "doc['n'].value % 3 == 1")
    both("sort script", lambda s: {"query": {"match": {"body": "gamma"}}, "sort": [{"_script": {"type": "number", "script": s, "order": "desc"}}]},
         "doc['n'].value * -1.0")
    both("agg script", lambda s: {"size": 0, "aggs": {"s": {"sum": {"script": s}}, "a": {"avg": {"script": s}}}}, "doc['n'].value % 7")
    both("agg script under terms", lambda s: {"size": 0, "aggs": {"t": {"terms": {"field": "tag", "size": 5}, "aggs": {"m": {"max": {"script": s}}}}}},
         "doc['n'].value * 3")
    both("terms_set script", lambda s: {"query": {"terms_set": {"mtag": {"terms": ["alpha1", "beta2", "gamma3", "delta4"],
         "minimum_should_match_script": s}}}}, "doc['qty'].size() == 0 ? 1 : Math.min(params.num_terms, doc['qty'].value % 3 + 1)")
    return rows


def run_js(index, shards):
    """`"lang": "js"` scripts (a node built with -Pjs and script.js.enabled): each
    runs natively and answers as the same script in Painless does; a failure is a
    ScriptException of lang js, never a run in Java."""
    set_native(index, True)
    for name, js, painless in js_rows():
        label = f"js {index} [{name}]"
        want = shape(complete(search(index, painless)), painless)
        before = stats()
        got = shape(complete(search(index, js)), js)
        after = stats()
        diff = same(got, want)
        check(diff is None, f"{label}: differs from Painless: {diff}")
        ran = after["accelerated_queries"] - before["accelerated_queries"]
        check(ran == shards, f"{label}: ran native on {ran} of {shards} shards; fallbacks {fallback_delta(before, after)}")
        check(after["accelerated_errors"] == before["accelerated_errors"], f"{label}: native errors")
    score = lambda src: {"query": {"script_score": {"query": {"match": {"body": "alpha"}}, "script": {"lang": "js", "source": src}}}}
    for name, body, want in [
        ("missing value", score("doc['sp'].value + 1"), "Error: A document doesn't have a value for a field!"),
        ("not a number", score("'x'"), "TypeError: a score script must return a number, not string"),
        ("time limit", score("while (true) {}"), "the js script ran past its time limit"),
        ("no globals", score("globalThis.x = 1; return 1"), "TypeError"),
        ("syntax", score("return ("), "SyntaxError"),
    ]:
        label = f"js errors {index} [{name}]"
        before = stats()
        status, resp = raw_search(index, body)
        after = stats()
        text = json.dumps(resp)
        check(status == 400 or failed_shards(resp), f"{label}: fails ({status})")
        check("script_exception" in text and want in text, f"{label}: a js script_exception with {want!r}: {text[:800]}")
        check(not fallback_delta(before, after), f"{label}: no fallback, got {fallback_delta(before, after)}")
    # With the native engine off the search runs in Java, where no js script runs: it fails
    # before any script does.
    set_native(index, False)
    status, resp = raw_search(index, score("1"))
    check(status >= 400 or failed_shards(resp), f"js {index} [in Java]: fails ({status})")
    check("run only in the accelerated engine" in json.dumps(resp), f"js {index} [in Java]: says why: {json.dumps(resp)[:500]}")
    set_native(index, True)
    print(f"  js {index}: {len(js_rows())} rows as Painless answers them, errors as js script_exceptions")


def js_off(index):
    """Without script.js.enabled a node has no js language."""
    status, resp = raw_search(index, {"query": {"script_score": {"query": {"match_all": {}}, "script": {"lang": "js", "source": "1"}}}})
    check(status == 400 and "script_lang not supported [js]" in json.dumps(resp), f"js off {index}: {status} {json.dumps(resp)[:300]}")


def scroll_pages(index, body, limit=40):
    """Every page of a scroll (at most `limit`), each as `shape` gives it."""
    resp = req("POST", f"/{index}/_search?scroll=1m", body)
    pages = [shape(resp, body)]
    sid = resp["_scroll_id"]
    while resp["hits"]["hits"] and len(pages) < limit:
        resp = req("POST", "/_search/scroll", {"scroll": "1m", "scroll_id": sid})
        sid = resp["_scroll_id"]
        pages.append(shape(resp, body))
    req("DELETE", "/_search/scroll", {"scroll_id": sid})
    return pages


def run_scroll(index, shards, label):
    """Scrolls to the end with the native engine off, then on: page for page the same, and every
    page's query phase native on every shard."""
    for name, body in SCROLLS:
        set_native(index, False)
        reference = scroll_pages(index, body)
        set_native(index, True)
        before = stats()
        got = scroll_pages(index, body)
        after = stats()
        check(len(got) == len(reference), f"{label} {index} [{name}]: {len(got)} pages vs {len(reference)}")
        for i, (g, r) in enumerate(zip(got, reference)):
            diff = same(g, r)
            check(diff is None, f"{label} {index} [{name}]: page {i} differs from Lucene: {diff}")
        ran_native = after["accelerated_queries"] - before["accelerated_queries"]
        check(ran_native == len(got) * shards,
              f"{label} {index} [{name}]: ran native {ran_native} times for {len(got)} pages on {shards} shards; fallbacks {fallback_delta(before, after)}")


def fallback_delta(before, after):
    out = {}
    for k, v in after["fallbacks"].items():
        d = v - before["fallbacks"].get(k, 0)
        if d:
            out[k] = d
    return out


def java_pid(container):
    """The node's JVM."""
    return str(nodectl.pid(container))


def deleted_index_mappings(container):
    """Mappings of index files that were deleted from disk but are still mapped."""
    pid = java_pid(container)
    maps = open(f"/proc/{pid}/maps").read()
    return [l for l in maps.splitlines() if "/indices/" in l and "(deleted)" in l]


def lifecycle(index, container):
    """Force-merge down to one segment, twice: the native readers over the
    old segments must close with their Java readers, and nothing may keep a
    merged-away file mapped.

    Two rounds because the native reader copies compound (.cfs) segments into
    memory rather than mapping them, and OpenSearch's small flushed segments
    are compound -- so a leak of the first round's readers is visible only to
    the open-reader count. The first merge produces a large non-compound
    segment, which the native reader does map; the second merge deletes it,
    and a leaked reader then shows as a mapping of a deleted file."""
    s0 = None
    for rnd in (1, 2):
        req("POST", f"/{index}/_search?request_cache=false", {"query": {"match": {"body": "alpha beta"}}})
        s0 = stats()
        check(s0["open_accelerated_readers"] >= 1, f"lifecycle {rnd}: a native reader is open before the merge")
        segs_before = len(req("GET", f"/_cat/segments/{index}?format=json"))
        req("POST", f"/{index}/_forcemerge?max_num_segments=1")
        req("POST", f"/{index}/_refresh")
        req("POST", f"/{index}/_search?request_cache=false", {"query": {"match": {"body": "alpha beta"}}})
        # Old searchers are released asynchronously once no search holds them.
        deadline = time.time() + 30
        leftover = None
        while time.time() < deadline:
            leftover = deleted_index_mappings(container)
            if not leftover and stats()["open_accelerated_readers"] <= s0["open_accelerated_readers"]:
                break
            time.sleep(1)
        segs_after = len(req("GET", f"/_cat/segments/{index}?format=json"))
        print(f"lifecycle {rnd}: {segs_before} segments -> {segs_after}; open native readers "
              f"{s0['open_accelerated_readers']} -> {stats()['open_accelerated_readers']}")
        check(segs_after == 1, f"lifecycle {rnd}: force merge left {segs_after} segments")
        check(not leftover, f"lifecycle {rnd}: deleted index files still mapped after the merge: {leftover[:3]}")
        check(stats()["open_accelerated_readers"] <= s0["open_accelerated_readers"],
              f"lifecycle {rnd}: native readers leaked: {stats()['open_accelerated_readers']}")
        if rnd == 1:
            # New segments on top of the merged one, for the second round.
            load_more(index, 2000)


def load_more(index, n):
    r = random.Random(7)
    lines = []
    for i in range(n):
        lines.append(json.dumps({"index": {"_index": index, "_id": f"more-{i}"}}))
        lines.append(json.dumps({"body": " ".join(word(r) for _ in range(r.randint(1, 40))),
                                 "title": word(r), "tuned": word(r), "tag": word(r), "n": 10_000_000 + i}))
    req("POST", "/_bulk", "\n".join(lines) + "\n", ndjson=True)
    req("POST", f"/{index}/_refresh")


def completion_rows():
    """Searches over an index with completion fields, each with the
    suggesters OpenSearch runs after the query phase (completion, term, phrase)
    and the highlighters of the fetch phase: answered natively, every
    suggestion and fragment equal to Lucene's."""
    q = []
    add = lambda name, body: q.append((name, body, "native"))
    match = {"match": {"body": "alpha"}}
    add("completion index match", {"query": match})
    add("completion index query_string range", {"query": {"query_string": {"query": "body:[beta TO gamma] OR title:word*"}}})
    add("completion suggester", {"query": match, "suggest": {"s": {"prefix": "wor", "completion": {"field": "suggest", "size": 7}}}})
    add("completion suggester fuzzy", {"query": match, "suggest": {"s": {"prefix": "wrod", "completion": {"field": "suggest", "fuzzy": {"fuzziness": 1}}}}})
    add("completion suggester regex dedup", {"query": match, "suggest": {"s": {"regex": "w[aeiou]r.d?1.*", "completion": {"field": "suggest", "skip_duplicates": True, "size": 10}}}})
    add("completion suggester contexts", {"query": match, "suggest": {"s": {"prefix": "it", "completion": {"field": "ctx", "contexts": {"kind": ["odd"]}}}}})
    add("completion suggester size 0", {"size": 0, "query": {"match_all": {}}, "suggest": {"s": {"prefix": "world", "completion": {"field": "suggest"}}}})
    add("term suggester", {"query": match, "suggest": {"t": {"text": "alpah betta", "term": {"field": "body", "suggest_mode": "always"}}}})
    add("phrase suggester", {"query": match, "suggest": {"p": {"text": "alpah betta gama", "phrase": {"field": "body", "size": 3, "highlight": {"pre_tag": "<b>", "post_tag": "</b>"}}}}})
    add("highlight fvh", {"query": {"match": {"title": "word3 alpha"}}, "highlight": {"type": "fvh", "fields": {"title": {}}}})
    add("highlight unified offsets", {"query": {"query_string": {"query": "title:(word1* OR beta)"}}, "highlight": {"type": "unified", "fields": {"title": {"number_of_fragments": 2, "fragment_size": 20}}}})
    add("highlight plain body", {"query": {"match_phrase": {"body": "alpha beta"}}, "highlight": {"type": "plain", "fields": {"body": {}}}})
    return q


def completion_index():
    """An index with completion fields (`Completion104`): read
    natively, while the
    suggesters themselves stay OpenSearch's (they cannot be replaced by a
    plugin) over Lucene's reader. Two segments and deletes; every row of
    `completion_rows` runs native and answers as Lucene does."""
    index = "completion"
    try:
        req("DELETE", f"/{index}")
    except RuntimeError:
        pass
    req("PUT", f"/{index}", {"settings": {"number_of_shards": 1, "number_of_replicas": 0},
                             "mappings": {"properties": {
                                 "body": {"type": "text"},
                                 "title": {"type": "text", "term_vector": "with_positions_offsets", "store": True},
                                 "suggest": {"type": "completion"},
                                 "ctx": {"type": "completion", "contexts": [{"name": "kind", "type": "category"}]}}}})
    r = random.Random(23)
    for start in (0, 120):
        lines = []
        for i in range(start, start + 120):
            lines.append(json.dumps({"index": {"_index": index, "_id": str(i)}}))
            lines.append(json.dumps({
                "body": " ".join(word(r) for _ in range(r.randint(2, 12))),
                "title": f"word{i} " + " ".join(word(r) for _ in range(r.randint(1, 6))),
                "suggest": {"input": [f"word{i}", f"world {i % 9}", f"wired {i % 4}"], "weight": 1 + i % 17},
                "ctx": {"input": f"item {i}", "contexts": {"kind": ["odd" if i % 2 else "even"]}}}))
        req("POST", "/_bulk", "\n".join(lines) + "\n", ndjson=True)
        req("POST", f"/{index}/_refresh")
    lines = [json.dumps({"delete": {"_index": index, "_id": str(i)}}) for i in range(0, 240, 11)]
    req("POST", "/_bulk?refresh=true", "\n".join(lines) + "\n", ndjson=True)
    before = stats()
    run_matrix(index, 1, "completion", rows=completion_rows())
    after = stats()
    delta = fallback_delta(before, after)
    check("postings_format" not in delta, f"completion index: no postings_format fallback, got {delta}")
    req("DELETE", f"/{index}")


def wait_up(timeout=180):
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            h = req("GET", "/_cluster/health?wait_for_status=yellow&timeout=5s")
            if h["status"] in ("yellow", "green") and h["initializing_shards"] == 0 and h["unassigned_shards"] == 0:
                return
        except Exception:
            pass
        time.sleep(2)
    raise RuntimeError("node did not come back")


def crash(container, indices):
    counts = {i: req("GET", f"/{i}/_count")["count"] for i in indices}
    # Unrefreshed, uncommitted writes in flight at the kill: recovery replays
    # them from the translog.
    lines = []
    for n in range(200):
        lines.append(json.dumps({"index": {"_index": indices[0], "_id": f"late-{n}"}}))
        lines.append(json.dumps({"body": "late arrival alpha", "title": "late", "tuned": "late", "tag": "late", "n": -n}))
    req("POST", "/_bulk", "\n".join(lines) + "\n", ndjson=True)
    counts[indices[0]] += 200
    require_clean(stats())
    nodectl.kill(container)
    time.sleep(2)
    nodectl.start(container, wait=False)
    wait_up()
    # Read before the counts below: a _count is a match_all, which runs natively.
    s = stats()
    check(s["accelerated_queries"] == 0, f"crash: stats reset with the process ({s['accelerated_queries']})")
    for i in indices:
        req("POST", f"/{i}/_refresh")
        got = req("GET", f"/{i}/_count")["count"]
        check(got == counts[i], f"crash: {i} has {got} docs after SIGKILL + restart, expected {counts[i]}")


def bench(index, out, rounds):
    """REST latency, native vs Lucene, same node, same index, same queries --
    every shape the engine answers natively (accelerated_shapes=all), so the
    routing policy's "slow" shapes are measured too."""
    set_shapes(index, "all")
    queries = [(n, b) for n, b, e in matrix() if e in ("native", "slow", "slow_agg") and "highlight" not in n]
    kinds = {n: e for n, _, e in matrix()}
    results = {}
    for mode in (False, True, False, True):
        set_native(index, mode)
        for name, body in queries:
            for _ in range(3):
                req("POST", f"/{index}/_search?request_cache=false", body)
            took = []
            wall = []
            for _ in range(rounds):
                t = time.perf_counter()
                r = req("POST", f"/{index}/_search?request_cache=false", body)
                wall.append((time.perf_counter() - t) * 1000)
                took.append(r["took"])
            results.setdefault(name, {}).setdefault("native" if mode else "lucene", []).extend(wall)
    set_native(index, True)
    set_shapes(index, "fast")
    docs = req("GET", f"/{index}/_count")["count"]
    segs = len(req("GET", f"/_cat/segments/{index}?format=json"))
    with open(out, "w") as f:
        json.dump({
            "index": {"docs": docs, "segments": segs, "rounds": rounds},
            "queries": {k: {"routing": kinds[k], **{m: statistics.median(v) for m, v in d.items()}} for k, d in results.items()},
        }, f, indent=1)
    print(f"bench: wrote {out}")


def set_fetch(index, on):
    req("PUT", f"/{index}/_settings", {"index.fetch.accelerated": on})


FETCH_ROWS = [
    ("fetch _source", {"size": 20, "query": {"match": {"body": "alpha"}}}),
    ("fetch _source by n", {"size": 15, "query": {"match_all": {}}, "sort": [{"n": "desc"}]}),
    ("fetch includes", {"size": 10, "query": {"match": {"body": "beta"}}, "_source": {"includes": ["tag", "n", "m"]}}),
    ("fetch excludes", {"size": 10, "query": {"match": {"body": "gamma"}}, "_source": {"excludes": ["body", "title"]}}),
    ("fetch no _source", {"size": 10, "query": {"match": {"body": "delta"}}, "_source": False}),
    ("fetch stored_fields", {"size": 10, "query": {"match": {"body": "omega"}}, "stored_fields": ["title", "_source"]}),
    ("fetch stored_fields only", {"size": 10, "query": {"match": {"body": "psi"}}, "stored_fields": ["title"]}),
    ("fetch docvalue_fields", {"size": 10, "query": {"match": {"body": "alpha beta"}}, "docvalue_fields": ["n", "tag", {"field": "ts", "format": "epoch_millis"}]}),
    ("fetch from 30", {"from": 30, "size": 25, "query": {"match": {"body": "alpha"}}}),
    ("fetch version seq_no", {"size": 10, "query": {"match": {"body": "zeta"}}, "version": True, "seq_no_primary_term": True}),
    ("fetch highlight", {"size": 5, "query": {"match": {"body": "theta"}}, "highlight": {"fields": {"body": {}}}}),
]


def fetched(resp):
    """Everything the fetch phase produced for each hit (not the timings)."""
    return [{k: v for k, v in h.items() if k != "_score"} for h in resp["hits"]["hits"]]


def fetch_counters():
    st = stats()
    return st["accelerated_fetches"], st["accelerated_sequential_fetches"], st["fetch_nanos"]["fallback_count"], st["accelerated_errors"]


def run_fetch(index, label):
    """The fetch phase and get API with native stored fields against Lucene's, whole hits compared.
    With the setting on, every stored-fields read of a search (and of a non-realtime get or mget)
    must be native: the native counter moves, Lucene's and the error counter do not."""
    ids = [h["_id"] for h in req("POST", f"/{index}/_search", {"size": 40, "query": {"match_all": {}}, "_source": False})["hits"]["hits"]]

    def compare(what, method, path, body, reads_stored, sequential=False):
        set_fetch(index, False)
        want = req(method, path, body)
        set_fetch(index, True)
        native, seq, lucene, errors = fetch_counters()
        got = req(method, path, body)
        native2, seq2, lucene2, errors2 = fetch_counters()
        if method == "POST" and path.endswith("_search?request_cache=false"):
            got, want = fetched(got), fetched(want)
        check(got == want, f"{label} {index} [{what}]: native fetch differs from Lucene's: {json.dumps(got)[:600]} vs {json.dumps(want)[:600]}")
        if reads_stored and want:
            check(native2 > native, f"{label} {index} [{what}]: no document fetched natively ({native} -> {native2})")
            check(lucene2 == lucene, f"{label} {index} [{what}]: {lucene2 - lucene} documents read by Lucene")
            check(errors2 == errors, f"{label} {index} [{what}]: {errors2 - errors} native errors")
        if sequential:
            check(seq2 > seq, f"{label} {index} [{what}]: the sequential reader served nothing natively")

    for name, body in FETCH_ROWS:
        reads_stored = body.get("_source", True) is not False or "stored_fields" in body
        compare(name, "POST", f"/{index}/_search?request_cache=false", body, reads_stored)
    # A run of adjacent hits in one segment -- the fetch phase's sequential reader -- on an index of
    # one segment with no deletions, where the first 30 hits by _doc are 30 adjacent documents.
    seq = "fetchseq"
    if index == "single":
        req("DELETE", f"/{seq}?ignore_unavailable=true")
        req("PUT", f"/{seq}", {"settings": {"number_of_shards": 1, "number_of_replicas": 0, "refresh_interval": -1}})
        lines = []
        for i in range(60):
            lines.append(json.dumps({"index": {"_index": seq, "_id": str(i)}}))
            lines.append(json.dumps({"body": f"doc {i}", "n": i}))
        req("POST", "/_bulk", "\n".join(lines) + "\n", ndjson=True)
        req("POST", f"/{seq}/_refresh")
        # The query phase opens the native reader the fetch then reads through.
        req("POST", f"/{seq}/_search", {"size": 0, "query": {"match_all": {}}})
        before = stats()["accelerated_sequential_fetches"]
        set_fetch(seq, False)
        # `version` keeps the request off direct search, which answers plain searches without the fetch phase.
        body = {"size": 30, "query": {"match_all": {}}, "sort": ["_doc"], "version": True}
        want = fetched(req("POST", f"/{seq}/_search?request_cache=false", body))
        set_fetch(seq, True)
        got = fetched(req("POST", f"/{seq}/_search?request_cache=false", body))
        check(got == want and len(got) == 30, f"{label} {seq}: native sequential fetch differs from Lucene's")
        check(stats()["accelerated_sequential_fetches"] >= before + 30, f"{label} {seq}: the sequential reader served nothing natively")
        req("DELETE", f"/{seq}")
    for doc_id in ids[:10]:
        # A realtime get may read through the engine's internal reader, which no search opened
        # natively: Lucene reads it, so only the output is compared.
        for params in ("", "?_source_includes=tag,n", "?stored_fields=title"):
            compare(f"get {doc_id}{params}", "GET", f"/{index}/_doc/{doc_id}{params}", None, False)
        compare(f"get {doc_id}?realtime=false", "GET", f"/{index}/_doc/{doc_id}?realtime=false", None, True)
    compare("mget", "POST", f"/{index}/_mget", {"ids": ids[10:30]}, False)
    compare("mget realtime=false", "POST", f"/{index}/_mget?realtime=false", {"ids": ids[10:30]}, True)


def bench_fetch(index, out, rounds):
    """REST latency of the fetch phase, native stored fields against Lucene's: the same searches
    (their query phase native both times) with index.fetch.accelerated toggled, interleaved,
    median wall time; and the get API the same way."""
    rows = [(n, b) for n, b in FETCH_ROWS if b.get("_source", True) is not False or "stored_fields" in b]
    rows.append(("fetch 100 _source", {"size": 100, "query": {"match": {"body": "alpha"}}}))
    ids = [h["_id"] for h in req("POST", f"/{index}/_search", {"size": 50, "query": {"match_all": {}}, "_source": False})["hits"]["hits"]]
    results = {}
    before = stats()["fetch_nanos"]
    for mode in (False, True, False, True):
        set_fetch(index, mode)
        for name, body in rows:
            for _ in range(3):
                req("POST", f"/{index}/_search?request_cache=false", body)
            wall = []
            for _ in range(rounds):
                t = time.perf_counter()
                req("POST", f"/{index}/_search?request_cache=false", body)
                wall.append((time.perf_counter() - t) * 1000)
            results.setdefault(name, {}).setdefault("native" if mode else "lucene", []).extend(wall)
        wall = []
        for _ in range(rounds):
            doc_id = ids[len(wall) % len(ids)]
            t = time.perf_counter()
            req("GET", f"/{index}/_doc/{doc_id}?realtime=false")
            wall.append((time.perf_counter() - t) * 1000)
        results.setdefault("get", {}).setdefault("native" if mode else "lucene", []).extend(wall)
    set_fetch(index, True)
    after = stats()["fetch_nanos"]
    # StoredFields.document per document, per path, from the plugin's own counters: the fetch's
    # shard-side cost without the REST round trip (warm-up requests included on both sides).
    per_doc = {}
    for path, key in (("native", "accelerated"), ("lucene", "fallback")):
        docs = after[f"{key}_count"] - before[f"{key}_count"]
        per_doc[path] = (after[key] - before[key]) / docs if docs else None
    try:
        with open(out) as f:
            data = json.load(f)
    except (OSError, ValueError):
        data = {}
    data["fetch"] = {k: {m: statistics.median(v) for m, v in d.items()} for k, d in results.items()}
    data["fetch"]["document_nanos"] = per_doc
    with open(out, "w") as f:
        json.dump(data, f, indent=1)


def create_nested(index, shards):
    req("PUT", f"/{index}", {
        "settings": {"number_of_shards": shards, "number_of_replicas": 0, "refresh_interval": -1},
        "mappings": {"properties": {
            "body": {"type": "text"},
            "tag": {"type": "keyword"},
            "n": {"type": "long"},
            "props": {"type": "nested", "properties": {
                "v": {"type": "long"},
                "w": {"type": "double"},
                "i": {"type": "integer"},
                "f": {"type": "float"},
                "k": {"type": "keyword"},
            }},
        }},
    })


def load_nested(index, docs, seed):
    """Root documents with zero to four nested `props` each (some with no
    value for a field), in batches with a refresh after each, then deletes
    and updates. Few enough documents, children included, that a default
    track_total_hits never lets Lucene's comparators skip."""
    r = random.Random(seed)
    batch = max(1, docs // 5)
    for start in range(0, docs, batch):
        lines = []
        for i in range(start, min(docs, start + batch)):
            props = []
            for _ in range(r.randint(0, 4)):
                p = {"k": word(r)}
                if r.random() < 0.85:
                    p["v"] = [r.randint(-60, 60) for _ in range(r.randint(1, 2))]
                if r.random() < 0.8:
                    p["w"] = round(r.uniform(-9, 9), 3)
                if r.random() < 0.8:
                    p["i"] = r.randint(-9, 9)
                if r.random() < 0.8:
                    p["f"] = round(r.uniform(-3, 3), 2)
                props.append(p)
            lines.append(json.dumps({"index": {"_index": index, "_id": str(i)}}))
            lines.append(json.dumps({"body": " ".join(word(r) for _ in range(r.randint(1, 12))), "tag": word(r), "n": i, "props": props}))
        res = req("POST", "/_bulk", "\n".join(lines) + "\n", ndjson=True)
        check(not res["errors"], f"{index}: nested bulk batch at {start} has no errors")
        req("POST", f"/{index}/_refresh")
    lines = []
    for i in r.sample(range(docs), docs // 30):
        lines.append(json.dumps({"delete": {"_index": index, "_id": str(i)}}))
    for i in r.sample(range(docs), docs // 50):
        lines.append(json.dumps({"index": {"_index": index, "_id": str(i)}}))
        lines.append(json.dumps({"body": "updated " + word(r), "tag": "updated", "n": i, "props": [{"v": [7], "w": 0.5}]}))
    req("POST", "/_bulk", "\n".join(lines) + "\n", ndjson=True)
    req("POST", f"/{index}/_refresh")


def nested_rows():
    """Sorts on nested fields: OpenSearch's XFieldComparatorSource.Nested."""
    rows = []

    def add(name, body, expect):
        rows.append((name, body, expect))

    def ns(field, order, mode, **extra):
        spec = {"order": order, "mode": mode, "nested": {"path": "props", **extra.pop("nested", {})}}
        spec.update(extra)
        return [{field: spec}, "_doc"]

    add("nested min asc", {"query": {"match": {"body": "alpha"}}, "sort": ns("props.v", "asc", "min")}, "native")
    add("nested max desc", {"query": {"match": {"body": "beta"}}, "sort": ns("props.v", "desc", "max")}, "native")
    add("nested sum missing first", {"query": {"match": {"body": "gamma"}}, "sort": ns("props.v", "asc", "sum", missing="_first")}, "native")
    add("nested avg desc", {"query": {"match": {"body": "delta"}}, "sort": ns("props.v", "desc", "avg")}, "native")
    add("nested double", {"query": {"match": {"body": "alpha beta"}}, "sort": ns("props.w", "asc", "min")}, "native")
    add("nested double sum", {"query": {"match": {"body": "epsilon"}}, "sort": ns("props.w", "desc", "sum")}, "native")
    add("nested double avg missing", {"query": {"match": {"body": "zeta"}}, "sort": ns("props.w", "asc", "avg", missing=100)}, "native")
    add("nested integer", {"query": {"match": {"body": "eta"}}, "sort": ns("props.i", "desc", "max")}, "native")
    add("nested integer avg", {"query": {"match": {"body": "theta"}}, "sort": ns("props.i", "asc", "avg")}, "native")
    add("nested float", {"query": {"match": {"body": "iota"}}, "sort": ns("props.f", "asc", "min")}, "native")
    add("nested float sum", {"query": {"match": {"body": "kappa"}}, "sort": ns("props.f", "desc", "sum")}, "native")
    add("nested filter", {"query": {"match": {"body": "lambda"}}, "sort": ns("props.v", "asc", "min", nested={"filter": {"range": {"props.v": {"gte": 0}}}})}, "native")
    add("nested keyword filter", {"query": {"match": {"body": "mu"}}, "sort": ns("props.w", "desc", "max", nested={"filter": {"term": {"props.k": "alpha"}}})}, "native")
    add("nested max_children", {"query": {"match": {"body": "nu"}}, "sort": ns("props.v", "asc", "min", nested={"max_children": 1})}, "native")
    add("nested match_all", {"sort": ns("props.v", "desc", "min")}, "native")
    add("nested then n", {"query": {"match": {"body": "xi"}}, "sort": [{"props.w": {"order": "asc", "nested": {"path": "props"}}}, {"n": "desc"}]}, "native")
    add("nested search_after", {"query": {"match": {"body": "alpha"}}, "sort": [{"props.v": {"order": "asc", "mode": "min", "nested": {"path": "props"}}}, {"n": "asc"}], "search_after": [0, 500]}, "native")
    add("nested with aggs", {"query": {"match": {"body": "omicron"}}, "sort": ns("props.v", "asc", "max"), "aggs": {"t": {"terms": {"field": "tag"}}}}, "native")
    # `nested` and `reverse_nested` aggregations: the block join over the same documents.
    add("agg nested > terms > avg", {"size": 0, "query": {"match": {"body": "alpha"}}, "aggs": {"p": {"nested": {"path": "props"}, "aggs": {"k": {"terms": {"field": "props.k", "size": 5}, "aggs": {"w": {"avg": {"field": "props.w"}}}}, "v": {"max": {"field": "props.v"}}}}}}, "native")
    add("agg terms > nested > stats", {"size": 0, "query": {"match": {"body": "beta gamma"}}, "aggs": {"t": {"terms": {"field": "tag", "size": 6}, "aggs": {"p": {"nested": {"path": "props"}, "aggs": {"i": {"stats": {"field": "props.i"}}, "v": {"value_count": {"field": "props.v"}}}}}}}}, "native")
    add("agg nested > reverse_nested", {"size": 0, "query": {"match": {"body": "delta"}}, "aggs": {"p": {"nested": {"path": "props"}, "aggs": {"k": {"terms": {"field": "props.k", "size": 4}, "aggs": {"r": {"reverse_nested": {}, "aggs": {"t": {"terms": {"field": "tag", "size": 3}}, "n": {"avg": {"field": "n"}}}}}}, "r": {"reverse_nested": {}}}}}}, "native")
    add("agg nested > filter, histogram and percentiles", {"size": 0, "aggs": {"p": {"nested": {"path": "props"}, "aggs": {"f": {"filter": {"term": {"props.k": "alpha"}}, "aggs": {"s": {"sum": {"field": "props.f"}}}}, "h": {"histogram": {"field": "props.v", "interval": 25}}, "q": {"percentiles": {"field": "props.w"}}, "c": {"cardinality": {"field": "props.k"}}}}}}, "native")
    add("agg global > nested and terms > nested", {"size": 0, "query": {"match": {"body": "epsilon"}}, "aggs": {"g": {"global": {}, "aggs": {"p": {"nested": {"path": "props"}, "aggs": {"v": {"min": {"field": "props.v"}}}}}}, "t": {"terms": {"field": "tag", "size": 2}, "aggs": {"p": {"nested": {"path": "props"}, "aggs": {"k": {"terms": {"field": "props.k"}}}}}}}}, "native")
    add("agg nested > top_hits", {"size": 0, "query": {"match": {"body": "zeta"}}, "aggs": {"p": {"nested": {"path": "props"}, "aggs": {"h": {"top_hits": {"size": 2}}}}}}, "aggregations")
    add("nested no total", {"query": {"match": {"body": "rho"}}, "track_total_hits": False, "sort": ns("props.v", "asc", "min")}, "native")
    return rows


def main():
    global BASE, HUNSPELL
    HUNSPELL = True
    ap = argparse.ArgumentParser()
    ap.add_argument("base")
    ap.add_argument("container")
    ap.add_argument("--docs", type=int, default=20000)
    ap.add_argument("--bench-out")
    ap.add_argument("--bench-rounds", type=int, default=30)
    a = ap.parse_args()
    BASE = a.base.rstrip("/")
    wait_up()
    for index in ("single", "multi"):
        try:
            req("DELETE", f"/{index}")
        except RuntimeError:
            pass
    create("single", 1)
    create("multi", 3)
    # Concurrent reduction owns post-collection when there are no leaves.
    # Incrementing in combine makes a second invocation observable.
    empty_metric = {"size": 0, "aggs": {"a": {"scripted_metric": {
        "init_script": "state.n = 0L",
        "map_script": "state.n += 1L",
        "combine_script": "state.n += 1L; return state.n",
        "reduce_script": "return states[0]",
    }}}}
    concurrency("single", "all")
    try:
        set_native("single", False)
        expected = search("single", empty_metric)
        set_native("single", True)
        actual = search("single", empty_metric)
        check(complete(actual) and complete(expected) and actual["aggregations"] == expected["aggregations"],
              "empty concurrent shard finalizes scripted metric once")
    finally:
        concurrency("single", None)
    load("single", a.docs, 1)
    load("multi", a.docs, 2)
    # No deletions, and more than 10,000 documents: every shortcut total applies.
    try:
        req("DELETE", "/clean")
    except RuntimeError:
        pass
    create("clean", 1)
    load("clean", max(a.docs, 12000), 3, deletes=False)
    native = 0
    for shapes in ("fast", "all"):
        native += run_matrix("single", 1, "initial", shapes) + run_matrix("multi", 3, "initial", shapes)
    native += run_matrix("clean", 1, "no deletions")
    native += run_matrix("multi", 3, "collector inputs", rows=collector_rows())
    for index, shards in (("single", 1), ("multi", 3), ("clean", 1)):
        check_exact_approximation(index, shards, "exact approximation")
    # An index sorted by qty then n: a search whose sort begins it ends each
    # segment at its first non-competitive document (TopFieldCollector).
    try:
        req("DELETE", "/isorted")
    except RuntimeError:
        pass
    create("isorted", 1, index_sort=[("qty", "asc"), ("n", "desc")])
    load("isorted", a.docs, 4)
    native += run_matrix("isorted", 1, "index sorted", index_sorted=True)
    # Nested documents: sorts on nested fields.
    for index, shards in (("nest", 1), ("nestm", 2)):
        try:
            req("DELETE", f"/{index}")
        except RuntimeError:
            pass
        create_nested(index, shards)
        load_nested(index, 1500, 5 + shards)
        native += run_matrix(index, shards, "nested", rows=nested_rows())
        # The nested query itself (ToParentBlockJoinQuery).
        native += run_matrix(index, shards, "nested query", rows=extended_matrix.nested_rows())
    # Spans, intervals, combined_fields, function_score, more_like_this.
    for index, shards in (("single", 1), ("multi", 3)):
        native += run_matrix(index, shards, "extended", rows=extended_matrix.rows())
    # The script shapes that are slower natively run native only under the index setting.
    for index, shards in (("single", 1), ("multi", 3)):
        req("PUT", f"/{index}/_settings", {"index.script.accelerated_extended": True})
        try:
            native += run_matrix(index, shards, "script extended", rows=extended_matrix.script_extended_rows())
        finally:
            req("PUT", f"/{index}/_settings", {"index.script.accelerated_extended": None})
    for index, shards in (("single", 1), ("multi", 3)):
        script_errors(index, shards)
    for index, shards in (("single", 1), ("multi", 3)):
        if os.environ.get("E2E_JS"):
            run_js(index, shards)
        else:
            js_off(index)
    # parent-join: has_child/has_parent run natively (see extended_matrix.join_rows).
    try:
        req("DELETE", "/pj")
    except RuntimeError:
        pass
    extended_matrix.create_join(req, "pj")
    extended_matrix.load_join(req, check, "pj", 400, 21)
    native += run_matrix("pj", 1, "parent-join", rows=extended_matrix.join_rows())
    # Geo_point and geo_shape queries (and _geo_distance sorts), on a
    # one-shard and a three-shard index; then the one-shard index merged into a
    # segment past 10,000 documents, where the native query cache holds geo sets.
    geo_matrix.create_shapes(req)
    geo_docs = max(12000, a.docs // 2)
    for index, shards in (("geo", 1), ("geom", 3)):
        try:
            req("DELETE", f"/{index}")
        except RuntimeError:
            pass
        req("PUT", f"/{index}", {"settings": {"number_of_shards": shards, "number_of_replicas": 0, "refresh_interval": -1},
                                 "mappings": geo_matrix.mapping()})
        geo_matrix.load(req, check, index, geo_docs, 11 + shards)
        for shapes in ("fast", "all"):
            native += run_matrix(index, shards, "geo", shapes, rows=geo_matrix.rows())
    req("POST", "/geo/_forcemerge?max_num_segments=1")
    req("POST", "/geo/_refresh")
    # The deprecated prefix-tree geo_shape mapping falls back, by name.
    geo_matrix.create_legacy(req)
    run_matrix("geo-legacy", 1, "geo legacy", rows=geo_matrix.legacy_rows())
    # Five rounds: a filter is cached on its fifth use (UsageTrackingQueryCachingPolicy).
    for _ in range(5):
        native += run_matrix("geo", 1, "geo merged", rows=geo_matrix.rows())
    # hex_id against keyword on the same values, under both engines and derived source.
    native += hex_id_matrix.run(req, check, stats)
    native += compact_wildcard_matrix.run(req, check, stats)
    print(f"matrix: {len(matrix())} request shapes x 4 indices, {len(geo_matrix.rows())} geo shapes x 2 indices; {native} shard queries ran native")
    # The fetch phase and get API with native stored fields.
    run_fetch("single", "fetch")
    run_fetch("multi", "fetch")
    run_scroll("single", 1, "scroll")
    run_scroll("multi", 3, "scroll")
    completion_index()
    lifecycle("single", a.container)
    run_matrix("single", 1, "after merge")
    run_matrix("single", 1, "after merge", "all")
    crash(a.container, ["single", "multi"])
    run_matrix("single", 1, "after crash")
    run_matrix("multi", 3, "after crash")
    run_fetch("single", "fetch after crash")
    if a.bench_out:
        bench("single", a.bench_out, a.bench_rounds)
        bench_fetch("single", a.bench_out, a.bench_rounds)
    print(f"verify_opensearch: {CHECKS[0]} checks, {len(FAILURES)} failures, {len(UNVERIFIABLE)} rows the stock engine failed")
    sys.exit(1 if FAILURES else 0)


if __name__ == "__main__":
    main()
