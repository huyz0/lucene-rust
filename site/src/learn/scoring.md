# Postings, phrases and BM25

Why does “River crossing” appear when a search accepts either word in “blue river”, but disappear when you require the phrase? Use the [sample documents](indexing.md) to see how the engine finds matches and how BM25 ranks them.

For each word, the term dictionary points to a list of documents containing it, called its **postings**. When both words are required, the engine can use the shorter list to skip ahead in the other. A phrase query also checks positions, so “river blue” fails the test even though both words occur.

## Explain a ranking

Under BM25 a term that appears in fewer documents generally contributes more. Repeating it within a document helps with diminishing returns. Field length relative to the average affects that contribution. In the lab, river occurs in all titles and blue in only two. Compare scores using a scored query without the latency sort.

```http
GET /manual-lab/_explain/1
{"query":{"match":{"title":"blue river"}}}
```

Repeat for document 2. Look for the contribution for blue in the first explanation. Explanations are diagnostic requests and can use a different execution path. Time the ordinary query separately.

Place tenancy and permission constraints in filter context when they should restrict eligibility without contributing to score. When comparing implementations, use the same shard layout, term statistics, similarity, boosts and tie policy.

When you know only the beginning of a term, [try a prefix query](patterns.md). To compare word matches with matches by meaning, [combine lexical and semantic results](hybrid.md).
