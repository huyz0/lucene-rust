# On-demand Lucene search validation

Measure a committed or staged Rust search change against another revision and Java Lucene using the same local indexes. No OpenSearch installation, Java plugin, HTTP service or cluster is involved. The optional workflow has only a manual GitHub Actions trigger. Normal PR, push and nightly workflows do not run this suite.

## Unit test work budgets

The normal Rust suite checks instrumented work without starting a JVM or
depending on a clock. Run `cargo test -p lucene-search --lib boolean_rewrite_work`
for the distinct-term budget, or `cargo test -p lucene-search --lib work_budget`
for the counter tests. Run `cargo test -p lucene-search --lib mixed_term_or`
to check separate counting passes across heap sizes and segment layouts.
The companion `mixed_or_cost` test checks the boundary with absent terms.

To add a budget, declare a counter in the module that
does the work and increment it at the operation being measured.

```rust
#[cfg(test)]
crate::work_budget::counter!(DECODED_BLOCKS);

// At the decode site
#[cfg(test)]
DECODED_BLOCKS.add(1);

// Inside a unit test
let hits = DECODED_BLOCKS.check(1..=max_blocks, || search(&query));
assert_eq!(hits, expected);
```

A positive lower bound detects a missing probe. Measure on the calling thread,
or check each worker separately. Nested scopes include their children's work.
Keep both the declaration and increments under `cfg(test)`. Pin a budget that
fails on the original defect and test around dispatch boundaries. The Boolean
example counts one candidate comparison or map entry operation per probe.
It covers scoring MUST and SHOULD term grouping, including boosted terms.
Other clause types retain a scan because their equality can involve floats.

## Run

Use Linux or WSL with Git, a full checkout of the revisions, Python 3.11+, JDK 21+, the repository Rust toolchain, tar and a C toolchain. Profiling also needs glibc, cc and nm. Use trusted revisions because Cargo builds their code. Run these commands from the repository root.

```sh
python3 -m venv ~/.venvs/lucene-validate
source ~/.venvs/lucene-validate/bin/activate
python -m pip install zstandard==0.25.0 pyarrow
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
| boolean-scale | 100,000 | 2, 7, 8, 9, 16, 64, 256, 512, 1000 | 8 × 10 |
| quick | 10,000 | 2, 8, 64 | 4 × 5 |
| standard (default) | 100,000 | 2, 4, 7, 8, 16, 64, 128 | 8 × 15 |
| comprehensive | 500,000 | 1, 2, 4, 7, 8, 16, 32, 64, 128, 256 | 12 × 25 |

Override with `--docs`, `--widths`, `--rounds` and `--repeats`. The default is a merged index, no deletions, top 10 and both exact and 10,000-hit thresholds. For a stress run try `--segments 1,4 --deletes 10 --top 10,100 --thresholds exact,10000,0`. Segment counts specify flush targets. Check the logged leaf and live document counts. The default family is Boolean OR. Add term and phrase controls with `--queries boolean,term,phrase`. Top-k reporting uses the same tolerance for all families.

The first run downloads data, resolves the repo's Lucene core jar and builds Rust drivers. Local binaries, projected documents and immutable Java indexes are cached under `~/.cache/lucene-validate`. Set `VALIDATE_CACHE` to a separate directory to isolate a run. Use a fresh cache if changing compiler configuration or refreshing public input data. Projected content hashes in the manifest let you check that different runs used identical inputs. Do not redistribute cached source material without reviewing its license.

## Boolean scaling and noisy machines

Choose `boolean-scale` in **Actions → On-demand Lucene comparison** or run
this locally after staging the Rust change. This preset adds single terms,
highest-frequency lists, phrases and filtered ranges as controls. Use
`--queries` to override the preset. The selected projection must have at
least 1,000 eligible terms. Both comparison workflows are manual.

```sh
scripts/bench-validate.sh --base HEAD --candidate change=INDEX \
  --mode boolean-scale --datasets geonames,eventdata --cpu 2
```

`--instructions auto` tries Linux perf counters and falls back to timing with
a warning if the host denies access. Choose `required` to fail when counters
are unavailable or a sample ran for less than 99% of its enabled time.
Choose `off` for timing only. Pin a CPU in the allowed set, especially on
hybrid CPUs. Hosted runners may restrict hardware counters.

In `comparison.csv` a ratio below one means the candidate used less time or
fewer instructions than the named reference. Each row compares paired rounds
by their median ratio. Instruction counts cover retired user instructions on
the request thread across a batch divided by the search count. They include
query parsing, construction and reply formatting once per batch. They exclude
JIT workers, GC workers and parallel search workers. Use a single leaf for
CPU comparisons and keep repeats equal. A change in instructions alone does
not establish a latency change.

Rows marked `rerun` have over 5% relative median absolute deviation in the
instruction ratio, or in the time ratio if instruction data are incomplete.
Check `time_mad_pct` independently before interpreting latency. Repeat with
the same width list, dataset and seed on an idle CPU, for example with
`--warmup 400 --rounds 20 --repeats 30`. Warmup sets a minimum number of Java
searches per cell. The report highlights stable increases in instructions
above 5% against the Rust baseline. These are investigation thresholds.
Timing samples and per-round instruction counts remain in the artifact.

## What the cases represent

| Name | Projection |
|---|---|
| geonames | Place names and alternate names |
| eventdata | Event messages |
| big5 | First messages from the OpenSearch Benchmark synthetic Big5 corpus |
| http_logs | Request strings from the first HTTP Logs file |
| nyc_taxis | Categories and coarse pickup and drop-off grid cells from NYC Taxis |
| wikipedia | Whole articles (4.5 KB on average, 156,289 in the file) from `wikimedia/wikipedia` 20231101.en, first parquet file, pinned by revision and SHA-256; needs `pyarrow` |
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

## Synthetic tenant and large postings

Run this mode locally on Linux with the same prerequisites. The manual workflow and ordinary CI do not invoke the tenant mode. No corpus download or OpenSearch installation is needed. Pick an allowed CPU. The first invocation builds two independent Git snapshots and caches two Java Lucene indexes. The Java and Rust drivers always come from the working tree. Use trusted revisions only.

```sh
scripts/bench-validate.sh tenant --base origin/main --candidate INDEX \
  --cpu 2 --output ../tenant-run --profile
```

Use a branch or commit in place of `INDEX` for a committed candidate. Use `--docs 10000 --postings 10000 --rounds 2 --repeats 2` for a smoke run. Change `--seed` for an independent draw. Run the offline tests with `python3 benchmarks/on-demand/test_tenant.py` and `python3 benchmarks/on-demand/test_validate.py`.

### Data model

- The page index has 250,000 documents by default. The generator assigns exactly 20%, 45%, 25%, 7% and 3% to five word-count bands of [100,500), [500,1500), [1500,3000), [3000,10000) and [10000,30000). The last two model extracted attachment text. These are assumptions. No file parser or customer documents are involved.
- A page has a template, a team and a project. The remaining words come from stop words, shared and tenant-wide vocabularies, department and project pools and document-specific ticket IDs. Ranks follow a discretized log-uniform draw to approximate Zipf frequencies. The synthetic tokens model vocabulary reuse, without reproducing natural sentence structure. Java EnglishAnalyzer removes stop words and stems the text. Both drivers receive analyzed query terms.
- The second index contains five million short documents by default. Its only content is the same controlled postings used in the page index. Documents carry frequencies, positions and norms. Both indexes are force-merged into a single segment without deletions.
- Controls add about 23 tokens to each document on average in the same body field, affecting norms. Density probes use nested prefixes of a shuffled document permutation, from one to 10,000 basis points. Both sides of each pair cover 40% of documents. Intersections cover exactly 0%, 16%, 30% and 40%, yielding unions of 80%, 64%, 50% and 40%. The 16% overlap matches the expected intersection under independence.
- Eight-way ORs compare independently drawn 5% or 90% lists, eight identical 90% lists and one universal term plus seven dense lists. Visibility cases apply a separate shuffled 1%, 10%, 50% or 90% term filter to a three-term OR. These measure filter selectivity only. They do not exercise authorization or tenant routing.

### Reading the comparison

To measure selective scoring on larger leaves, repeat the tenant run with `--postings 1000000`, `5000000` and `10000000` and separate output directories. The `filter-medium`, `filter-dense` and `filter-wide` queries require 1% visibility and three or eight scoring terms. The `filter-thin` query uses a 0.1% filter. The page-only `repeated-1` and `repeated-50` queries exercise variable term frequencies.

The default run tests 44 page queries and 28 large-postings queries, each at top 10 with exact and 10,000 hit thresholds. It checks the last result in every batch against an exact Java reference, including ordered IDs, absolute score tolerance 1e-5 and total-hit relation. Known counts also have independent arithmetic checks. Each case has eight measured rounds of thirteen searches per engine after warmup. Each search is timed inside the driver. Indexing, query object construction, IPC and profiling are excluded.

The report compares both Rust builds with stock Java and shows the candidate against main with and without the universal-term case. The percentage changes use paired round medians. Check individual p95 values in queries.csv and repeat suspicious tails. These fixed synthetic cases have equal weight. They cannot predict production request frequency, shard fan-out or latency at 100 million documents.

With `--profile`, eleven matched workloads run again outside the timing loop. Rust profiles use the existing CPU sampler and allocation counter. Java Flight Recorder starts after warmup via jcmd. The report in profiles.json counts the top frames from Java main-thread execution samples and the raw recordings are saved for local inspection. Sampling rates and attribution differ across runtimes. Compare hot functions within each engine. The profiles do not count individual block skips, norm reads or decoded postings. Raw JFR files can contain local paths and environment information. Share only reviewed summaries.

Two interpretation details matter for the synthetic cases. The three-term `required` AND is an empty-intersection control because the template containing `design` cannot also contain `review`. The controlled two-term ANDs include positive intersections. Density probes and overlap pairs share a shuffled permutation and contribute to the same field length. Changing the overlap can therefore also change the distribution of BM25 norms among matching documents, especially on the thin index. Compare these as joint effects of overlap and scoring inputs.
