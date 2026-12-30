# Confluence-style full-text and vector bench

A wiki workload: pages in per-space trees, comments on pages, long attachments, and a permission filter on
every search. Full-text, navigation, k-NN and hybrid searches over the same documents. Two halves on the
same corpus and the same query instances:

- **engine**: Java Lucene 10.6.1 against our engine, both reading one Java-written index (`Confluence.java`,
  `rust/main.rs`, driven by `run.py`). Results are checked against Java, k-NN recall@10 against an exact search.
- **opensearch**: stock OpenSearch 3.9.0 against the plugin, as REST requests (`os_bench.py`, `os-ab.sh`,
  nodes as plain processes through `../native-node/native-node.sh`). Indexing time, node CPU and store size
  are recorded too.

```
benchmarks/confluence/bench.sh engine
BUILDS="main=/p/liblucene_ffi.so" benchmarks/confluence/bench.sh opensearch
```

## Corpus (`gen.py`)

English Wikipedia passages with their 1024-dimension unit embeddings (Cohere
`wikipedia-2023-11-embed-multilingual-v3`, one pinned dataset revision, every file SHA-256 checked). `FILES=4`
(default) gives about 90k documents:

| Type | Count (FILES=4) | Text | Vector |
|---|---:|---|---|
| page | 34k | the article title; the first 6 passages as the body | first passage |
| comment | 53k | one later passage of the article each, at most 8 per page | its passage |
| attachment | 3k | 2-20 whole articles concatenated (a PDF's extracted text, up to ~100 pages) | mean of its first chunks |

- Each page lands in one of 100 spaces (Zipf sizes) under a parent page, mostly a recent one, so trees are deep
  and uneven (depth up to 12). `ancestors` holds every ancestor page id; comments and attachments carry their page's.
- 1% of pages get a view restriction (`acl` = one of 50 groups). Children, comments and attachments inherit it,
  so about 4% of pages end up restricted. Everything else has `acl: all`.
- Personas: `member` (90 of 100 spaces, 5 groups), `guest` (4 spaces, 1 group), `admin` (no filter). A persona's
  filter is two `terms` filters, spaces and acl, as a wiki adds to every search.
- Every 100th passage is held out: its words make the text queries (2-3 words with a page frequency between 0.05%
  and 10%), its vector the k-NN queries. 20 instances per shape.

## Shapes

| Group | Shapes |
|---|---|
| fts | multi_match (best_fields over title and body) as member, guest and admin; phrase; in one space; under a page (subtree); attachments only; exact count; title prefix; fuzzy title; terms facet on space and on creator |
| nav | comments of a page by date; children of a page by title; recent in a space; recent by label (20 sorted hits) |
| vector | k-NN as admin, member and guest; in a space; under a page; attachments only; pages only (k=10, 100 candidates, filter as the k-NN filter) |
| hybrid | text and k-NN together (engine: summed in one bool; OpenSearch: `hybrid` query, min_max + arithmetic mean) |

The OpenSearch requests also fetch a few source fields and a 150-character body highlight for the search shapes,
as a search UI does; the engine half times the query only.

## Knobs

`FILES` (1-6), `DATA` (cache, default `~/.cache/confluence-bench`; the corpus, jars, indexes and bulk files are
built once), `LAYOUTS` (`"1 8:10"` adds 8 segments with 10% deleted), `ROUNDS`, `REPS`, `SHAPES` (substrings), and
`os-ab.sh`'s `ROUNDS_AB`, `NODE_CPUS`, `DRIVER_CPU`, `HEAP`. A 4-core box runs the engine half in about 5 minutes
after the index is built (2 minutes); the OpenSearch half needs `native_setup` once (see `../native-node/README.md`).
