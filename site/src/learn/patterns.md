# Prefixes, wildcards and ranges

In the [sample index](indexing.md), which tenants have names starting with `ea` and requests in a given latency range? Try the query below, then change one boundary to see which documents qualify.

A prefix points to a contiguous run of terms in the dictionary. A wildcard without a fixed prefix may have to check much more of the dictionary, even when it returns very few hits.

```http
GET /manual-lab/_search
{"query":{"bool":{"filter":[{"prefix":{"tenant":"ea"}},{"range":{"latency":{"gte":20,"lt":40}}}]}}}
```

Only document 1 matches. Change `lt` to `lte` and document 3 joins. Compare `ea*` with `*st` on a realistic keyword dictionary. Record cardinality, matched terms where available, elapsed time and execution path. The lab's two tenant values cannot predict wildcard throughput.

For patterns, preserve escaping across JSON and the query language. Inspect rewrite settings before assuming equivalent scoring. For dates, pin a fixed time range when measuring cache reuse. See [substring measurements](../reference/benchmarks/substring-field.md) and [native query coverage](../reference/accelerated-queries.md).
