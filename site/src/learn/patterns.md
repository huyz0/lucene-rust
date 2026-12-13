# Prefixes, wildcards and ranges

A prefix can seek into a term dictionary and enumerate a contiguous run. A wildcard with no fixed prefix can inspect much more of the dictionary. Cost depends on both terms visited and postings consumed. A pattern with very few hits can still be expensive.

```http
GET /manual-lab/_search
{"query":{"bool":{"filter":[{"prefix":{"tenant":"ea"}},{"range":{"latency":{"gte":20,"lt":40}}}]}}}
```

Only document 1 matches. Change `lt` to `lte` and document 3 joins. Compare `ea*` with `*st` on a realistic keyword dictionary. Record cardinality, matched terms where available, elapsed time and execution path. The lab's two tenant values cannot predict wildcard throughput.

For patterns, preserve escaping across JSON and the query language. Inspect rewrite settings before assuming equivalent scoring. For dates, pin a fixed time range when measuring cache reuse. See [substring measurements](../reference/benchmarks/substring-field.md) and [native query coverage](../reference/accelerated-queries.md).
