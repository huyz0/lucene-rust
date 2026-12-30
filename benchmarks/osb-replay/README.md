# OpenSearch Benchmark operations, counted on the library

The search operations of the OpenSearch Benchmark workloads, plus their indexing, replayed on
`liblucene_ffi` alone and counted in instructions under Cachegrind. The `OSB operation instruction
counts` CI job runs it on every pull request that touches the crates, the plugin or this
directory, and fails when a count moves more than 3% from `benchmarks/baseline/counts/osb.tsv`.

Nothing but that baseline is committed. Each run makes its own captures:

1. `corpora.py` fetches the pinned corpus slices of `corpora.tsv` (the head of each OSB corpus,
   cut and checked by SHA-256; the Wikipedia parquet at a pinned Hugging Face revision).
2. `capture-all.sh` starts a plugin node (`benchmarks/native-node/native-node.sh`) per workload
   with `ACCELERATED_CAPTURE=<file>`: the library then appends every native call it serves to
   that file, with its arguments, outputs and status. `capture.py` creates the workload's
   indices (1 shard, `index.engine.accelerated: true`), bulks the slice with fixed ids,
   force-merges, and sends each search operation once, rendered from the workload at the pinned
   commit (`opensearch-benchmark` 2.5.0 renders the templates and runs the param sources).
   `terms_scale.py` loads 200,000 seeded documents with keyword fields of 100 to 100,000
   values and sends a terms aggregation on each. `vectors.py` does the same for `vectorsearch` on seeded random vectors (Faiss and Lucene
   HNSW, Lucene scalar quantisation, filtered, nested, radial), `wiki.py` for the 25 query shapes
   of `benchmarks/native-node/wiki_bench.py` on 20,000 Wikipedia articles.
3. `osb-replay build` rebuilds each captured index from the captured writer calls, and
   `osb-replay search` repeats one operation's calls on it, the second time between Cachegrind
   client requests. `scripts/osb-counts.py` runs all of them, one process each, and compares.
4. big5, http_logs, nyc_taxis and terms_scale also run over other layouts: built in 8 segments
   (`build --segments 8`: a commit after each eighth of the documents) and read with every 10th
   document of each segment deleted (`search --delete-every 10`, the deletes passed as the
   JVM's live docs). Rows `<workload>-8seg-del/<operation>`, and `terms_scale-8seg/` without
   deletes: a segment with deletes never takes the match-all shortcuts. Fetches are skipped
   there (they name doc ids of the node's layout).

`osb-replay time CAPTURE DIR OPERATION [--reps N]` prints an operation's wall time, and
`check -v` a digest of each aggregation's result, for comparing two builds of the library.

The replay links the built library, so the counts are those of the release build the plugin
ships. Writing a capture costs nothing when `ACCELERATED_CAPTURE` is unset (one load of a
`OnceLock`).

```
python3 benchmarks/osb-replay/corpora.py ~/osb-corpora
OSB_PYTHON=... WIKI_PYTHON=... benchmarks/osb-replay/capture-all.sh target/release/liblucene_ffi.so ~/osb-corpora ~/osb-captures
LUCENE_FFI_DIR=$PWD/target/release cargo build --release --manifest-path benchmarks/osb-replay/Cargo.toml
python3 scripts/osb-counts.py --captures ~/osb-captures --work ~/osb-work      # --update rewrites the baseline
osb-replay check CAPTURE DIR      # every call of every operation returns what it returned on the node
```

`OSB_PYTHON` needs `opensearch-benchmark==2.5.0`, `WIKI_PYTHON` needs `pyarrow` (the two clash
on numpy, so two environments).

## Reproducible captures

Two captures of the same build count within 1.4% of each other (316 counts; one op over 1%).
That needed:

- `max_concurrent_shard_requests=1`: http_logs has 7 indices, and a sorted search hands later
  shards the bottom value of earlier ones, so concurrent shard requests made the timestamp sorts
  move 2-10x between captures.
- `PYTHONHASHSEED=0` for `wiki_bench`'s term ranking (`Counter.most_common` ties follow set
  order) and one bulk client, so the Wikipedia documents land in the same order.
- Operations run in file-name order of the workload's `operations/*.json` (OSB itself keeps the
  directory's listing order, which differs between machines). The order matters: the fetch phase
  reads natively only through a reader an earlier search already opened, so an operation answered
  in Java (`http_logs/intra-cardinality-agg-with-total-hits`) makes native fetch calls only after
  another operation searched the same index.
- Query and aggregation segment caches off in the replay, the index force-merged to one segment,
  and only the second run of an operation counted.

## What it covers and what it cannot catch

479 counts: 309 operations of 15 workloads, 155 of them again in another layout, and one
indexing count per workload (the first 2,000 captured documents; fewer for the heavy ones).
Planted slowdowns on `efc776b5`:

| Change | Operations flagged |
|---|---|
| Terms aggregation `docFreq` shortcut off | 6: big5 and noaa keyword terms 6.8-10.7x; clickbench URL terms and noaa high-cardinality terms 0.32x (faster without the shortcut) |
| k-NN beam (`candidates`) x4 | 6 of 10 vector operations, 0.93-1.96x |
| Terms `docFreq` shortcut limited to fields with few terms per document (an improvement) | 4 of 6 `terms_scale-8seg` operations, 0.12-0.22x; the 1-segment layout missed it |

Not covered:

- Operations OpenSearch answers without the library. 43 of 345: the 20 clickbench SQL-like `dsl`
  queries that fall back, http_logs `cardinality` and `multi_terms`, `auto_date_histogram`,
  composite `date_histogram`, `intervals`, and noaa `top_metrics` (which fails on stock
  OpenSearch too). `elb_logs` is PPL only and is left out.
- The JVM side: query parsing, the plugin's encoding, fetch phase Java, REST. Only the native
  calls are replayed.
- Time: cache misses, IO, contention and multi-threaded search (the replay runs with
  `RAYON_NUM_THREADS=1`). The nightly wall-time run covers those.
- Scale: the slices are 50,000 documents or fewer (terms_scale 200,000), at most 8 segments.
  big5's head covers about an hour of timestamps, so many of its range and date operations match
  few documents.
- Faiss scalar quantisation: the plugin refuses `encoder: sq` on the `faiss` engine (stock
  accepts it), so `vectorsearch` uses Lucene's.
