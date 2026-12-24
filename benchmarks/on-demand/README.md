# On-demand Lucene search validation

Measure a committed or staged Rust search change against another revision and Java Lucene using the same local indexes. No OpenSearch installation, Java plugin, HTTP service or cluster is involved. The optional workflow has only a manual GitHub Actions trigger. Normal PR, push and nightly workflows do not run this suite.

## Run

Use Linux or WSL with Git, a full checkout of the revisions, Python 3.11+, JDK 21+, the repository Rust toolchain, tar and a C toolchain. Profiling also needs glibc, cc and nm. Use trusted revisions because Cargo builds their code. Run these commands from the repository root.

```sh
python3 -m venv ~/.venvs/lucene-validate
source ~/.venvs/lucene-validate/bin/activate
python -m pip install zstandard==0.25.0
scripts/bench-validate.sh --base origin/main --candidate HEAD --mode quick
scripts/bench-validate.sh --base origin/main --candidate change=HEAD \
  --datasets big5,wiki,http_logs --queries boolean,term,phrase --profile
```

For the two search changes in December 2026, use the parent of #959 as the baseline. The third Rust build applies just the #961 squash diff to that same parent. The final build contains both. This avoids attributing #959 to #961.

```sh
scripts/bench-validate.sh --base 8d3b4de1 \
  --candidate p959=6c63b478 --candidate p961=8d3b4de1+0d36feb9 \
  --candidate both=0d36feb9 --cpu 2 --profile --output /tmp/search-validation
```

Choose a CPU allowed on your host or omit `--cpu`. Each additional candidate is a separate Rust build. A plus sign applies one additional single-parent commit's diff in the temporary source tree. Resolve conflicts outside the suite. No checkout changes are made. Use the special revision `INDEX` alone to benchmark the staged Git tree. Its manifest entry records a tree ID. Unstaged engine changes are excluded. The benchmark harness itself always comes from your working directory. For older or future revisions with a different search API or hit-limit conversion, update the driver and regression tests explicitly.

Use **Actions → On-demand Lucene comparison → Run workflow** after the workflow lands on the default branch. Supply distinct revisions, for example a parent SHA and a candidate SHA. Download the artifact for detailed results. Hosted runner timings are exploratory.

| Mode | Rows per corpus | OR widths | Measured batches × searches |
|---|---:|---|---:|
| quick | 10,000 | 2, 8, 64 | 4 × 5 |
| standard (default) | 100,000 | 2, 4, 7, 8, 16, 64, 128 | 8 × 15 |
| comprehensive | 500,000 | 1, 2, 4, 7, 8, 16, 32, 64, 128, 256 | 12 × 25 |

Override with `--docs`, `--widths`, `--rounds` and `--repeats`. The default is a merged index, no deletions, top 10 and both exact and 10,000-hit thresholds. For a stress run try `--segments 1,4 --deletes 10 --top 10,100 --thresholds exact,10000,0`. Segment counts specify flush targets. Check the logged leaf and live document counts. The default family is Boolean OR. Add term and phrase controls with `--queries boolean,term,phrase`. Top-k reporting uses the same tolerance for all families.

The first run downloads data, resolves the repo's Lucene core jar and builds Rust drivers. Local binaries, projected documents and immutable Java indexes are cached under `~/.cache/lucene-validate`. Set `VALIDATE_CACHE` to a separate directory to isolate a run. Use a fresh cache if changing compiler configuration or refreshing public input data. Projected content hashes in the manifest let you check that different runs used identical inputs. Do not redistribute cached source material without reviewing its license.

## What the cases represent

| Name | Projection |
|---|---|
| big5 | First messages from the OpenSearch Benchmark synthetic Big5 corpus |
| http_logs | Request strings from the first HTTP Logs file |
| nyc_taxis | Categories and coarse pickup and drop-off grid cells from NYC Taxis |
| wiki | Up to twenty 120-word passages per article from the first English Wikipedia multistream shard, retaining markup words |
| synthetic | 80 seeded draws per document from a uniform vocabulary of 5,000 tokens |

This is a search test over projected fields. It does not replay OpenSearch DSL, aggregation execution, stored-field fetch or secured requests. A prefix can contain repeated timestamps or topics. The Wikipedia latest dump can change. Increase the sample or repeat with another input before extrapolating to production.

Java indexes the text with StandardAnalyzer by default. Use `--analyzer english` to apply EnglishAnalyzer including its stop words and stemming. Both engines receive the same indexed terms. Phrase sampling excludes pairs with position gaps. These are generated queries, so the suite cannot estimate how often a production workload hits a plan.

For a local comparison of short and wide queries, run this after staging the candidate changes.

```sh
scripts/bench-validate.sh --base HEAD --candidate plan=INDEX --cpu 2 \
  --queries boolean,term,head,range,phrase,prefix,wildcard,fuzzy \
  --widths 2,3,4,5,7,8,9,16,64 --analyzer english --profile
```

- `head` takes the most frequent terms without a balance constraint. This includes universal terms when present.
- `range` requires a scored two- or five-term head disjunction and filters synthetic LongPoint day values (row number modulo 365) to days 90 through 119 inclusive.
- `prefix`, `wildcard` and `fuzzy` use the first eligible alphanumeric term of at least five characters. The prefix drops two characters, the wildcard replaces the penultimate character with `?`, and fuzzy permits one edit with up to 50 expansions. Recorded frequencies refer to the source term.

For each Boolean width, common queries take the highest-frequency contiguous band with at most a twofold difference in document frequency when possible. Rare queries sample the bottom quarter of eligible terms. Mixed queries include the highest-frequency term plus a seeded sample. Rarity is relative to each corpus. Terms occurring once and non-ASCII terms are excluded from the term lists. Phrase controls take frequent, middle and rare adjacent pairs seen in the first 500 documents. Per-index JSON contains every chosen term and its frequency. Document frequencies include unmerged deletions.

## Reading results

- Each runner opens its reader and norms outside the timed loop. The Rust driver calls the multi-segment scored Boolean search with split counting and the revision-specific exact-count sentinel. Java uses IndexSearcher and TopScoreDocCollectorManager. The Rust allocator is mimalloc. This measures hot query execution, excluding request parsing and index open.
- The harness shuffles cases and rotates engine order, after one warmup pass of at least 30 Java searches and three Rust searches per case. It checks the final result of every batch against an exact Java reference. Ordered IDs must match, scores use absolute tolerance 1e-5, exact counts must match, and bounded counts must be valid lower bounds or exact. A mismatch aborts the run.
- **report.md** gives equally weighted geometric changes in paired batch medians. Negative means less elapsed time. Bootstrap intervals resample whole rounds, conditional on these fixed queries. These are descriptive, without correction for multiple comparisons. Inspect slow cases even when the average improves.
- **queries.csv** gives individual engine p50, p95, p99, serial throughput and paired deltas. **samples.csv** is headerless with dataset, case, top-k, threshold, build, zero-based round, returned hit count, relation and individual query times in nanoseconds. **manifest.json** records flags, versions, revisions, exact thresholds, CPU seconds during measurement and peak process RSS including startup. Tail estimates are unstable on small runs.
- **profiles.json** with `--profile` compares each candidate's largest flagged slowdown to base, or its most expensive baseline case if none was flagged. A separate replay samples user CPU in the Rust executable with glibc profil. Symbol attribution is approximate and excludes shared libraries and kernel time. A second binary counts allocation and reallocation requests and requested bytes over ten searches after three warmups. Requested bytes are not retained heap. Neither diagnostic runs inside the timed benchmark.

Run offline checks with `python3 benchmarks/on-demand/test_validate.py`. For an end-to-end smoke check use `--mode quick --datasets synthetic --queries boolean,term,phrase --segments 4 --deletes 10`.
