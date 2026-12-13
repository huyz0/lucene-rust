# Postings, phrases and BM25

A term dictionary maps a term to its postings. A conjunction can advance the other iterators towards the next document in a selective list. A phrase first needs documents containing all required terms, then checks their positions. “River blue” has the same two terms as “blue river” but reverses their order.

## Explain a ranking

Under BM25 a term that appears in fewer documents generally contributes more. Repeating it within a document helps with diminishing returns. Field length relative to the average affects that contribution. In the lab, river occurs in all titles and blue in only two. Compare scores using a scored query without the latency sort.

```http
GET /manual-lab/_explain/1
{"query":{"match":{"title":"blue river"}}}
```

Repeat for document 2. Look for the contribution for blue in the first explanation. Explanations are diagnostic requests and can use a different execution path. Time the ordinary query separately.

Place tenancy and permission constraints in filter context when they should restrict eligibility without contributing to score. When comparing implementations, use the same shard layout, term statistics, similarity, boosts and tie policy.
