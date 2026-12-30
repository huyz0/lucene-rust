# On-demand performance checks

For a local or Actions replay against Java and a Rust baseline, use the
[on-demand comparison](../../benchmarks/on-demand/README.md). The
`boolean-scale` mode exercises short and wide disjunctions. The separate
**On-demand query mix** workflow keeps the fixed corpus and QPS gate.
`.github/workflows/nightly-perf.yml` runs the query mix
(`benchmarks/queries.tsv`) on both corpora (`merged`, `segmented`, 1M
documents from `scripts/bench-corpus.sh`) when dispatched through
`scripts/bench-gate.py`, which wraps `scripts/bench-compare.sh`.

Run suites sequentially on a quiet machine. Finish builds, indexing,
tests and gates before taking measurements. For single-threaded comparisons
use the same pinned CPU, warm each query and threshold, and alternate the
engine order. Prefer retired instructions for work comparisons. Repeat
noisy rows and suspected regressions separately before drawing conclusions.

## What fails the build

| Check | Rule |
|---|---|
| recall | the engines disagree on a query's hit count or top-hit set, or their top scores differ by more than 1e-5 |
| slower than Lucene | a query's Rust/Lucene qps ratio is below 1.0 |
| regression | a query's ratio fell more than 10% below the baseline recorded on the same machine class (`benchmarks/baseline/ci/<corpus>.tsv` for the hosted job, `benchmarks/baseline/local/` for the development machine) |

The gate compares ratios, not qps. Both engines run in the same job on the
same machine, so the runner's own speed cancels out. A query that fails on
timing is measured again, both engines, up to twice more, and fails only if
its best ratio still fails. Runs of the same build move by about ±9% per
query, and a single noisy pass must not fail a run.

Every run appends its ratios to `perf-history-<corpus>.jsonl`. The file is
carried from run to run in the Actions cache, failed runs included, and
uploaded as the run's artifact. A slide shows up there as a trend before it
crosses a threshold.

### Why this bar and not M1's 1.5×

M1's bar is "≥1.5× on at least 80% of queries, none slower". It is not met on
the current build (numbers below). Gating on it would fail every run, and a
gate that is always red is ignored. The gate instead holds what the build does
meet and must keep: nothing slower than Lucene, and nothing slower than it was.
The 1.5×/80% target stays recorded as not met.

## Hosted measurements

The hosted release build uses `--no-default-features --bin bench-runner`
and omits debug symbols. The default `ffi-tools` feature still provides the
four binaries that need the plugin library. The query runner keeps the same
release optimizations and avoids compiling the plugin and SQL engine.

The workflow builds one release runner and measures four interleaved groups of
queries per layout. Each group runs Rust and Java on the same host with the
same warmup, measurement time and timing retries as the local gate. A worker
uploads its best paired rows as `result-<layout>-<part>`. A recall mismatch
on any attempt stays a failure even if another attempt was faster.

The final job for each layout checks the exact query IDs in every group and
recomputes the verdicts before writing history or a baseline. Missing groups
fail that layout. If a runner disappears, inspect the surviving group
artifacts and rerun failed jobs to recover the missing measurements.
The local command still runs the full mix in a single process per engine.

## Result validation

The hosted job sets `BENCH_EXPECT_LAYOUT`. The Java reader checks for one
leaf on the merged index and more than one on the segmented index. A small
unmerged corpus can contain just one segment. Check the generated manifest
before using such a corpus for comparisons across segments.

Each runner must report every requested ID exactly once. Retries must
cover exactly the requested subset. The gate rejects empty runs, unknown
recall verdicts, invalid rates, inconsistent hit sets and changes to an
existing baseline's ID set. After an intentional query mix change, review
a fresh run with `--update-baseline`. With no baseline file, the recall
and minimum ratio rules still apply. A negative control succeeds only
on a timing failure with matching recall.

The runners compare the returned hit count, document ID set and top
score. Field sorts may have no score. They must agree on the first
document as well as the returned ID set.
This check cannot detect a change in the order or scores of lower hits.

### Sorted exclusion query q76

The bounded collector counts the original Boolean query through the
no-score cache. A slice's range limits which hits can enter the queue, so
it must stay out of the cache key used for the total. Fast whole-leaf
counts still avoid building a scorer.

A local warm-cache check used Lucene 10.6.1, JDK 21, the release micro
runner and the default seed from `scripts/bench-corpus.sh --docs 1000000`.
For q76 alone, four process pairs alternated which engine ran first, with
1.5 seconds of warmup and 2 seconds of measurement per process. All pairs
matched on ordered IDs, sort values and the thresholded total.

| Layout | Rust median | Java median |
| --- | ---: | ---: |
| One leaf | 13.8 µs | 190.4 µs |
| Six leaves | 38.6 µs | 421.2 µs |

The host was shared with other builds. These measurements use the micro
runner's top 10. The hosted mix collects 50 hits and needs its own hosted
baseline. To exercise q76 with the other sorted cases, run
`scripts/bench-micro.sh --bench sort_pruning --index benchmarks/.corpus/merged`
and repeat with the segmented index.

## Paired microbenchmarks

Every `scripts/bench-micro.sh` family lists its expected rows in
[`cases.tsv`](../../benchmarks/micro/cases.tsv). Keep the declarations
in sync with both runners. A corpus lacking one of a family's cases
cannot produce a complete report. Rows marked `digest` must return the
same check in both engines across all repetitions. The work count of
each timing must be positive, though the engines can finish different
numbers of iterations. Unchecked timings establish no result equality.

The harness alternates which engine runs first. A tilde marks ratios
inside that case's own spread or lacking repetitions. The displayed
median spread summarizes the run. It cannot establish statistical
significance or detect shared errors in the workload.

## Baseline

`benchmarks/baseline/local/{merged,segmented}.tsv`, recorded with
`bench-gate.py --update-baseline` on the machine in
[`environment.md`](environment.md) (2 pinned cores; M6 build):

| corpus | queries | median ratio | minimum | ≥1.5× | slower than Lucene | recall mismatches |
|---|---|---|---|---|---|---|
| merged | 87 | 1.95× | 1.06× | 65 (75%) | 0 | 0 |
| segmented | 87 | 2.00× | 1.07× | 64 (74%) | 0 | 0 |

**M1's bar (≥1.5× on 80%) is not met**: 75% and 74%. Before this work it was
52% and 55%, with 14 queries slower than Lucene. Getting every query to at
least 1.0× took these changes:
- regexp/terms unions walk bit-set blocks a word at a time, in windows sized
  to what is still needed (`regexp t1[0-9]` 0.39× → 1.7×);
- fuzzy expansion is cheaper: sort keys worked out once, a queue lookup by
  binary search, and no `memcmp` per visited term;
- `TermScorer` scores a batch of documents at once (a term beside phrases);
- phrase positions are read in bulk;
- the blended rewrite's bit set is built from a top-16 selection with blocks
  ORed in;
- a cached filter is tested inline;
- a specialised scorer handles a cached required set plus one optional term
  (`+terms ?term` 1.0× → 2.4×).

Where the remaining quarter goes -- per-block costs in term and boolean
top-k, position decoding in phrases, term expansion in regexps -- is measured
stays the place to look when a query drops under 1.0.

The first two gate runs on the new build each failed one query, q68 and then
q64, both at 0.92–1.00× after three passes. Those were the last two fixes.

## M6 close-out measurements (2026-10-01/02)

The M1 bar after the October optimisation round: impact bounds folded
straight off the encoded bytes, the BKD walk copying dimensions as words, one
reused postings cursor per wide multi-term clause and a first-delta skip of
rare terms past the cutoff, MaxScore's first filter folded into the batch
copy, and phrase candidates bounded without a divide. Nothing is slower than
Lucene and there are no recall mismatches in any run below.

| where | corpus | ≥1.5× | median |
|---|---|---|---|
| development VM, `bench-compare.sh`, a573c67 | merged | **79/87 (91%)** | 2.24x |
| development VM, `bench-compare.sh`, a573c67 | segmented | **71/87 (82%)** | 2.30x |
| nightly job #3 (hosted runner), a573c67 | merged | 69/87 (79%) | 2.57x |
| nightly job #3 (hosted runner), a573c67 | segmented | 64/87 (74%) | 2.11x |
| nightly job #4 (hosted runner), f581c7a | merged | 69/87 (79%) | 2.07x |
| nightly job #4 (hosted runner), f581c7a | segmented | 58/87 (67%) | 2.17x |
| nightly job #5 (hosted runner), 32f39f5 | merged | **72/87 (83%)** | 2.47x |
| nightly job #5 (hosted runner), 32f39f5 | segmented | **72/87 (83%)** | 2.22x |
| nightly job #6 (hosted runner), 049b651 | merged | **71/87 (82%)** | 2.57x |
| nightly job #6 (hosted runner), 049b651 | segmented | **75/87 (86%)** | 2.74x |

**M6's criterion -- the bar met on the hosted job -- is met by run #5**
([run](https://github.com/zeroio/lucene-rust/actions/runs/36948975124)), on
both corpora, with nothing slower than Lucene (merged minimum 1.00x, q76) and
no recall mismatch. The margin is thin, which is why the gate stays on
"not slower, not regressed" rather than on 1.5x. Before run #5 the
hosted runner reads lower than the development VM, and it is noisy: between
runs #3 and #4 the same queries moved 15-25% (q05 1.55x then 1.22x), with
Lucene's own qps moving as much. The misses on the runner are the core
AND/OR shapes (q04, q08, q09, q11, q12, q14, q15), the sorted queries
(q74-q80), the phrase-bearing boolean expressions (q47, q49, q56-q60) and
q69, q71, q89 -- most between 1.3x and 1.5x. Passing reliably there needs a
margin over 1.5x on that band, not just a pass on a quiet machine; runs #5 and #6 pass back to
back (merged 83% then 82%, segmented 83% then 86%; merged q76 at 1.00x and
q80 at 1.07-1.11x are the thinnest), but that is not yet that margin.

## Negative control

`bench-gate.py --negative-control 2` on `merged` runs every Rust query twice
per timed iteration, a known 2× regression. The gate failed it: 47 queries
were below 1.0× on the first pass and 45 still were after two re-measures,
each still below 1.0× (q01 at 0.95×, q89 at 0.80×). The script therefore exited 0 ("negative
control caught").

The queries that passed anyway were those more than 2× faster than Lucene. A
2× slowdown leaves them above 1.0×, and with no baseline recorded yet only the
"slower than Lucene" rule applied. A second run against the local baseline,
restricted to the 38 queries it records above 2.2×, showed the regression rule
catching them. All 38 failed: 33 as regressed (q31 from 169.7× to 86.8×, q22
from 2.20× to 1.05×) and 5 as slower than Lucene.

Re-run it by hand with the workflow's `negative_control` input, and whenever
the gate script changes.

## What it cannot catch

- A regression smaller than 10% on a query, or a slow drift of a few percent
  per run. The history shows those; the gate does not fail on them.
- A slowdown both engines share. Both run on the same machine and corpus,
  so a slower machine, or a change that slows both, leaves the ratio unchanged.
- A query shape outside `benchmarks/queries.tsv`. The REST-level shapes are
  measured separately.
- A regression on a machine class with no baseline. Ratios vary with the CPU,
  so the development machine's baselines (`benchmarks/baseline/local/`) do
  not gate the hosted runner. Until a runner-recorded baseline is committed
  to `benchmarks/baseline/ci/`, the hosted job applies only the
  slower-than-Lucene and recall rules. To record one, run the workflow with
  `update_baseline` and commit the artifact's `benchmarks/baseline/ci/*.tsv`.
  Do the same after a runner change.

## Instruction counts

The `query mix instruction counts` CI job (`scripts/perf-counts.py`) gates
pull requests on work, not time. It runs the release runner under Cachegrind,
one process per query of `benchmarks/queries.tsv`, on both corpora. It fails
when a query's instruction count moves more than 3% either way from
`benchmarks/baseline/counts/<layout>.tsv`. GitHub's hosted runners expose no
hardware counters, and their wall time moves too much for a per-PR gate.

| Measure, same build twice, 87 queries on 1M docs | Median move | Largest move |
|---|---:|---:|
| Cachegrind instructions, one worker thread | 0.0% | 0.2% |
| Wall time (0.3 s warmup, 0.7 s measured) | 2% | 75% (p90 22%) |

A run takes about 1m45 per layout on 4 cores (3m15 for both on a hosted
runner). `RAYON_NUM_THREADS` is 1: with more threads, Valgrind's serialised
scheduling decides when one segment's competitive score reaches another, and
q57 on the segmented corpus moved from 263M to 443M instructions with the
load beside it. Moves under 250,000 instructions are ignored. Process start-up
costs 70-90k more or fewer instructions from one machine to another, which
is 5% of the smallest counts. Valgrind exposes no AVX-512, so the counts
measure the AVX2 paths.

An intended change updates the baseline in the same PR. Rerun the script with
`--update` (Valgrind 3.22, the pinned toolchain), or commit the job's
`perf-counts` artifact. A drop past 3% also fails, so the baseline keeps up
with improvements.

Planted slowdowns on main `88c87b08` (1M merged):

| Change | Queries flagged |
|---|---|
| An extra scalar pass over every decoded postings block | 60 of 87, up to 1.9x |
| Term block-max skipping off | 2 (q62 1.7x, q67 2.1x) |
| MaxScore OR pruning off, exact Boolean count shortcut off | none. No query in the mix reaches them. The lucene-search work budgets catch both |

What it cannot catch:

- Cache misses, memory stalls, IO and thread contention. Cachegrind counts
  instructions only. The timed gate above and its history cover those.
- One-time work counts the same as per-search work. Each count covers one
  warmup search and five measured ones. q62 and q67 doubled when term
  block-max was off, yet their steady-state wall time didn't move.
- Shapes outside the mix: aggregations, k-NN, exact counts, geo, nested.
  The OSB job below covers those.

## OpenSearch Benchmark operations

The `OSB operation instruction counts` CI job does the same for 308 search
operations of 14 OSB workloads (big5, http_logs, nyc_taxis, pmc, noaa,
geonames, nested, clickbench, geo*, percolator, vectorsearch, and Wikipedia
shapes, and a terms-by-cardinality workload of our own) plus one indexing count per workload,
on the library alone; big5, http_logs, nyc_taxis and the terms workload also run at 8 segments
with 10% of documents deleted. A plugin
node built from the PR records the native calls it makes for each operation
(`ACCELERATED_CAPTURE`), and `osb-replay` repeats them under Cachegrind with
no JVM. Moves past 3% (and 20,000 instructions) from
`benchmarks/baseline/counts/osb.tsv` fail. Two captures of the same build
agree within 1.4%. A terms aggregation `docFreq` shortcut turned off and a
k-NN beam four times wider each flagged 6 operations. How it works, what is
left out (43 operations OpenSearch answers in Java, the JVM side, wall time,
scale): [`benchmarks/osb-replay/README.md`](../../benchmarks/osb-replay/README.md).

## Exact term disjunctions

For a mixed OR, the largest posting list can dominate the document count
while hundreds of small lists dominate the cost of setting up scorers.
Splitting an exact search into MaxScore ranking and a separate count then
reopens those lists. Lucene's exhaustive Boolean scorer gets both results
in one pass.

In Lucene 10.6.1, `TopScoreDocCollector.scoreMode` selects `COMPLETE`
for exact totals. For a plain OR, `BooleanScorerSupplier.optionalBulkScorer`
then chooses `BooleanScorer`. The Rust comparison used the existing exhaustive
scoring path with split counting disabled for wide term ORs. The split
introduced to skip scoring long lists can lose its advantage when the heap
takes longer to fill. In a Geonames sweep, always scoring in one pass also
used more instructions on small heaps, so the planner estimates when splitting pays.

For an unlimited hit threshold, default similarity and at least eight
present plain terms, start with one pass. The planner uses reader-wide
document frequencies already gathered for scoring. Let M be the mean
postings per present list rounded up. Absent terms do not affect M.
The balanced-list rule and known-total shortcut still apply.

| Average postings M | When to split an unbalanced OR requiring a count |
|---|---|
| Up to one block (256) | Keep one pass |
| Over one block, and either M ≤ 512 or one list dominates | Split if 4 × top K < M for dense or unknown coverage, or 8 × top K < M for sparse coverage |
| Over two blocks without a dominant list | Split if top K < M |

A list dominates when the other lists together have at most 1/32 of its
postings. A high mean in this case can hide the cost of reopening many
short lists. Reuse the short-list heap rule. A small heap can still make
skipping profitable. The decision uses physical posting counts only for
planning. The collector still checks live documents and computes the exact
total. The known-total shortcut requires a reader without deletes.

Here sparse means that the most frequent term covers at most 1/16 of all
documents, using known segment sizes without deletes. That leaves fewer
postings to skip per window. When a size is unknown or a leaf has deletes,
the planner uses the dense estimate. These are empirical estimates.
The short-list cutoff allows for the cost
of opening many small lists twice. Exercise both sides with
`cargo test -p lucene-search --lib mixed_or_split_boundaries`. The
`mixed_term_or` tests count actual second passes and compare the hits with
exhaustive scoring.

To reproduce the mixed lists, use the [manual replay](../../benchmarks/on-demand/README.md)
with `--mode boolean-scale --datasets geonames --widths 2,7,8,9,16,64,256,512,1000
--seed 959 --top 10 --thresholds exact --instructions required
--rounds 9 --repeats 9 --warmup 65`. Set
`--docs 100000` or `--docs 1000000`. For the deleted index add
`--segments 4 --deletes 10` at 100,000 documents. Keep the whole width list
because the sampler advances its random state at each width.

Geonames mixed 1,000-term OR, exact top 10, seed 959. Median retired user
instructions per search on the replay thread, in millions (nine rounds).
All three runs matched Java's ordered hits, scores and exact total.

| Documents | Segments | Rust `681dbc9c4` | Single pass | Java 10.6.1 |
|---|---:|---:|---:|---:|
| 100k | 1 | 40.26 | 21.02 | 31.08 |
| 1M | 1 | 71.49 | 23.82 | 35.99 |
| 100k, 10% deletes | 4 | 75.51 | 41.95 | 64.60 |

For the larger heaps, use the same Geonames setup with
`--widths 31,65,127,193,383,769,1024 --top 1,100,1000 --seed 171 --queries boolean,head --warmup 60`.
The same nine-round comparison for mixed lists gave these results in
millions of instructions per exact search.

| Documents | Terms | Top K | Rust `681dbc9c4` | Single pass | Java 10.6.1 |
|---|---:|---:|---:|---:|---:|
| 100k | 31 | 1,000 | 7.78 | 4.73 | 6.77 |
| 100k | 65 | 1,000 | 9.27 | 5.04 | 7.49 |
| 1M | 31 | 1,000 | 9.02 | 3.48 | 8.21 |
| 1M | 65 | 100 | 9.21 | 3.05 | 8.05 |
| 1M | 65 | 1,000 | 17.69 | 4.38 | 9.50 |

### Dominant term replay

Use the same manual replay with `--widths 8,17,29,37,53,64,81,112,200
--top 5,25,75,125,250,500,1500 --thresholds exact --queries boolean,head
--seed 67443 --rounds 7 --repeats 5 --warmup 40 --instructions required`.
The previous 14 mixed-list gaps used Geonames at 1M documents, Geonames
at 100k with four segments and 10% deletes, and Eventdata at 100k with
one segment and 10% deletes.

For these queries Lucene uses a single scored pass even with deletes.
Compare with `3a473bd00`, which required top K to reach the mean for
lists averaging more than two blocks. Test the boundary with
`cargo test -p lucene-search --lib mixed_or_with_one_dominant_list`.
The `mixed_term_or` work budget also checks a term covering every physical
document under a live-document mask.

## Filtered terms and expansions

Trace Java's `BooleanScorerSupplier.filteredOptionalBulkScorer` and
`TopScoreDocCollector` before changing the range plan. Exact totals use
one COMPLETE pass. TOP_SCORES can skip noncompetitive blocks. For terms
under a point filter, compare the work of scanning a mask word per 64
documents with the sum of posting lengths. Test sparse lists separately
and cross the point where a competitive score first becomes available.

A wide filtered disjunction can have many short lists. Stop requesting
batches from a list when its cursor reaches the window end. The
`uncached_expansions` test budgets at most one request per short list
per window and checks that a lone sparse or thresholded term skips
construction of a separate counting query.

For phrases and fuzzy rewrites, check `PhraseQuery`, `FuzzyTermsEnum` and
`TermStates` for term-state reuse across leaves. For prefix and wildcard
queries, compare the small disjunction and blended paths in
`AbstractMultiTermQueryConstantScoreWrapper`. An exact constant-score
collector can count remaining ties in bulk once its heap is full.

Run the deterministic budgets with `cargo test -p lucene-search --lib
uncached_expansions`, `cargo test -p lucene-search --lib
phrase_and_fuzzy_scorers` and `cargo test -p lucene-codecs --lib
masked_block`. Reproduce the comparison with the candidate staged:

```sh
python3 benchmarks/on-demand/validate.py --mode boolean-scale \
  --base d6a4659ac --candidate fix=INDEX --instructions required \
  --queries phrase,range,prefix,wildcard,fuzzy --datasets geonames,eventdata \
  --docs 100000 --top 1,10,1000 --thresholds exact,10000,0 --output /tmp/filtered
```

Repeat on Geonames at 1M documents, with four segments and 10% deletes at
100k, and on synthetic data at 10k. Include Boolean and single-term controls.
