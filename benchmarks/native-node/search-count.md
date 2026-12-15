# Generic count on a plain term

The [previous run](search-followup.md) found a small deficit against Java at 32 workers. Its generic count workload sends a pre-encoded plain term through `NativeSearch.search`, with zero requested hits, a count limit of 10,000 and 8,192 matches. This is distinct from calling the specialized term helper. The results apply to this query shape. The experiment does not measure Boolean queries, range queries or distributed HTTP requests.

## Change

The previous engine already used document frequency for a reader without deletion masks, but first constructed an owned query. It copied the field and term into a string and byte vector, then dispatched the query through rewriting and join resolution. The candidate borrows the field and raw term bytes for the duration of the call. It validates the same lengths, field encoding and trailing bytes as the owned decoder before resolving the reader. It stores no borrowed data across calls.

Only a plain term without prefixes, with zero requested hits and a positive count limit, qualifies. A live-doc mask still requires the existing live count. A total equal to the limit remains exact. Scoring, DFS, similarity tables, minimum scores, other query types and disabled counts use normal request decoding. The JVM request scope, breaker registration and FFI signature are unchanged.

## Count-only benchmark

[Raw paired results](search-count.csv) from the same Linux sbx with 6 CPUs, 12 GiB RAM, JDK 25, 512 MiB fixed heap, Rust 1.97.1 and release libraries built with crypto and mimalloc. The libraries are opt16 (previous, SHA-256 prefix c4108f676b70) and opt17 (borrowed, f321ccd368c3). Both run identical Java classes against the same one-segment, 16,384-document index. The Lucene query cache is disabled.

Each row reports the median of six fresh JVM medians in alternating build order. Each process warms up four rounds and measures seven. A count round performs 65,536 operations across all workers. Wall ns/op is elapsed time divided by operations, so lower is better and multithreaded values represent inverse aggregate throughput. Java is the Lucene control in the candidate JVM. The raw data includes the Java control in both builds. Wins compare the candidate with Java in each candidate JVM.

| Workers | Previous ns/op | Borrowed ns/op | Java ns/op | Reduction vs previous | Reduction vs Java | Wins vs Java |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 1051.55 | 660.9 | 994.6 | 37.1% | 33.6% | 6/6 |
| 8 | 366.3 | 271.75 | 368.55 | 25.8% | 26.3% | 6/6 |
| 32 | 384.25 | 275.6 | 352.25 | 28.3% | 21.8% | 6/6 |
| 64 | 404.75 | 316.05 | 396 | 21.9% | 20.2% | 6/6 |

With the scope excluded, one-worker count fell from 309.15 to 186.9 ns/op. At 32 workers it fell from 155.25 to 134.65 ns/op. These are separate loops and cannot be subtracted from scoped timings to attribute individual costs. Scoped worker-thread JVM allocation held at about 136 B/op for both native builds versus 4,776 for Java. These counters exclude native allocations, peak memory and background work. The benchmark has no active circuit breaker.

## Original mixed benchmark

The [mixed benchmark](search-count-mixed.csv) ran the previous harness with its original 32,768 count operations per round, alongside scope, prefetch, fetch and specialized term tests. It used the same six alternating pairs and the same index. Generic count beat both the previous build and Java in all six pairs at each worker count.

| Workers | Case | Previous ns/op | Borrowed build ns/op |
|---:|---|---:|---:|
| 1 | scope | 431.25 | 463.15 |
| 1 | java_count | 1162.15 | 1087.55 |
| 1 | native_count | 1105.75 | 627.05 |
| 1 | native_term_df | 604.25 | 635.4 |
| 1 | prefetch100 | 247.1 | 212.65 |
| 1 | java_fetch100 | 601270.2 | 605599.45 |
| 1 | native_fetch100 | 82513.3 | 82681.35 |
| 32 | scope | 201 | 202.5 |
| 32 | java_count | 374.35 | 365.5 |
| 32 | native_count | 406.7 | 306.05 |
| 32 | native_term_df | 302.1 | 312.35 |
| 32 | prefetch100 | 211.85 | 178.3 |
| 32 | java_fetch100 | 153817.95 | 162160.35 |
| 32 | native_fetch100 | 28271.55 | 29531.05 |

Other paths did not improve uniformly. The specialized term helper rose by 5.2% at one worker and 3.4% at 32. Fetch of 100 documents rose by 4.5% at 32 workers, while its Java control rose by 5.4%. These paths do not use the new borrowed count decoder. Their timings remain a release concern and the measurements do not establish a cause.

## Reproduction

With the plugin prerequisites installed, use the same dedicated index path in both runs.

```sh
gradle -p opensearch-plugin searchHotBench -PsearchCountsOnly=true -PhotIndex="$PWD/target/search-hot-index"
gradle -p opensearch-plugin searchHotBench -PhotIndex="$PWD/target/search-hot-index"
```

The recorded comparisons ran the compiled harness directly using the distribution classpath and `-Daccelerated.library.path` for each library. The count-only switch on the JVM is `-Dsearch.countsOnly=true`. These tests do not establish an end-to-end release decision.
