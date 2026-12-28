# Filtered disjunctions under top-score collection

Java Lucene 10.6.1 inlines the optional terms of the only required disjunction in `BooleanQuery.rewrite`. It requires at least one optional match. With a filter, `BooleanScorerSupplier.filteredOptionalBulkScorer` can then use `MaxScoreBulkScorer` for top scores. It chooses between filling a bitset and advancing the filter and candidate iterators together.

The Rust planner recognizes a single required OR of plain terms plus one term filter, with no outer optional or prohibited clauses and an inner minimum of zero or one. It applies under default BM25 in top-score mode on leaves of at least 4096 documents. It keeps the filter as a separate, non-scoring requirement and uses actual leaf costs. Estimates never substitute for checking the filter or live documents. An exact search that counts separately can use the same planner during ranking.

- When the filter covers at most 1/32 of the leaf and every scoring list covers at least 1/8, iterate live filter hits and probe two to eight scoring terms directly. Keep the scorer tree for wider disjunctions or unavailable term postings. Keep WAND when the filter and every scoring list each cover at least 3/4.
- Otherwise use MaxScore with a bitset when the shortest list costs at least as much as the filter, or when more than four lists together cost at least as much. Also favor a bitset when every list covers at least 1/8 and the filter costs at most five times the shortest list.
- Use MaxScore with iterator advances for the remaining shapes. A leaf with only one surviving term keeps the ordinary scorer tree.

Within each filtered MaxScore bitset window, count the visible documents after intersecting with live documents. Up to 75% visibility, compact postings and frequencies before scoring to avoid wasted BM25 work and an unpredictable branch in the accumulation loop. Denser windows use contiguous scoring followed by the mask check.

The direct and bitset plans precompute BM25 scores by norm byte for default BM25 terms with dense byte norms, at least 4096 postings and a maximum frequency of one. Only document IDs need compaction for those terms. A scoring term with repeated occurrences retains its actual frequencies and normal scoring. At the codec level a constant PFor frequency block with no exceptions and a one-byte value fills the destination directly.

These are empirical choices. A local sweep used two to eight terms from the synthetic tenant corpus, including sparse, mixed, uniformly dense and template terms. At 1% visibility over three template terms, direct probes beat WAND and both beat window scoring. At most 2,500 visible documents can match on this index, below the 10,000 hit threshold for competitive pruning. At 10%, 50% and 90%, window scoring was faster. With three independently generated 90% terms and a 90% filter, WAND won again.

## Measurements

The manual suite compares Java Lucene with Rust on a single merged leaf. Visibility models filter selectivity. The measurements exclude authorization, transport and fetching. To run it after merging the replay, exact-count, frequency decoder and scorer changes, follow the [manual validation prerequisites](../../benchmarks/on-demand/README.md) and choose an available CPU.

```sh
scripts/bench-validate.sh tenant --base e5b40ada --candidate HEAD --cpu 2 --profile --output ../filtered-run
```

A focused run on Linux with JDK 25 used 250,000 pages, top 10 and a 10,000 hit threshold. Each query required a shuffled visibility term and at least one of `project`, `secur` and `review`. Two runs on CPU 2 each rotated four engines for three warmup rounds and 40 rounds of 30 timed searches. Batches checked the final result against exact Java hits and scores. Pooled p95 in milliseconds follows.

| Visible | Java 10.6.1 | Rust e5b40ada | Before unit scoring and frequency decoding | Combined changes |
|---|---:|---:|---:|---:|
| 1% | 0.674 | 0.315 | 0.111 | 0.101 |
| 10% | 0.796 | 1.211 | 0.497 | 0.444 |
| 50% | 1.459 | 2.933 | 0.434 | 0.393 |
| 90% | 1.429 | 3.892 | 0.537 | 0.525 |

The intermediate build already included the exact-count planner, direct probes and early masking. The last column includes the separate constant-frequency codec change. For terms with repeated occurrences at 1% visibility, p95 rose 6–9% against that intermediate build across two runs, with median times within 1%. Three eligible terms added three table allocations.

On a five-million-document leaf, forcing each strategy separately with three 90% terms favored direct probes at 1% and 10%, windows at 50% and WAND at 90%. Medium-density terms favored windows by 10%. The planner conservatively retains windows at 10% for both cases. At 1% direct probes also won on a ten-million-document leaf.

### Focused replay

The following compares the two published endpoints with Java. Set `CPU` and `SEED` as needed. The two runs above used query order seeds 9451 and 2154. The intermediate build used a local staged tree and is omitted here.

```bash
(
set -eu
source scripts/lib-lucene-jars.sh
JARS="${VALIDATE_CACHE:-$HOME/.cache/lucene-validate}/jars"
mkdir -p "$JARS"
export VALIDATE_CP
VALIDATE_CP=$(lucene_classpath lucene-core lucene-analysis-common)
export PYTHONPATH="$PWD/benchmarks/on-demand"
python3 -B - <<'PY'
import os, random
from collections import defaultdict
from contextlib import ExitStack
from pathlib import Path
from build import build
from indexes import java
from report import pct
from tenant import cases, prepare
from validate import request, runner, verify

cache = Path(os.environ.get("VALIDATE_CACHE", "~/.cache/lucene-validate")).expanduser().resolve()
commands = {"java": (java(cache)[0], 2147483647)}
for label, rev in [("base", "e5b40ada"), ("filtered", "HEAD")]:
    binary, exact, _ = build(cache / "bin", rev)
    commands[label] = ([binary], exact)
index, _, _ = prepare(cache, "pages", 250000, 959)
os.sched_setaffinity(0, {int(os.environ.get("CPU", "2"))})
rng = random.Random(int(os.environ.get("SEED", "9451")))
times = defaultdict(list)
queries = {k: v for k, v in cases("pages").items() if k.startswith("visibility-")}
with ExitStack() as stack:
    engines = {k: stack.enter_context(runner(commands[k][0], index))
               for k in ["java", "base", "filtered"]}
    plan = [(q, t) for q in queries for t in (None, 10000)]
    refs = {q: request(engines["java"], 1, 10, 2147483647, queries[q])[0] for q, t in plan}
    for r in range(-3, 40):
        rng.shuffle(plan)
        for j, (q, limit) in enumerate(plan):
            order = list(engines)
            k = (j + r) % len(order)
            order = order[k:] + order[:k]
            if (r // 4) % 2:
                order.reverse()
            for label in order:
                threshold = commands[label][1] if limit is None else limit
                answer, ns = request(engines[label], 30, 10, threshold, queries[q])
                verify(refs[q], answer, limit, 10)
                if r >= 0:
                    times[q, limit, label].extend(ns)
for key, values in times.items():
    print(*key, "p95 ms", pct(values, .95) / 1e6)
PY
)
```
