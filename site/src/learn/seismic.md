# Seismic and clustered postings

A sparse query can contain only a few tokens and still match a large part of the collection. In a library of engineering manuals, “wind” might lead to millions of pages. Can we find the turbine manuals without scoring every page in that list?

[Bruch, Nardini, Rulli and Venturini introduced Seismic in 2024](https://arxiv.org/abs/2404.18812). It groups similar documents inside each token's posting list and uses a short description of each group to decide where to search. This plugin implements the OpenSearch neural-search variant for the `lucene` sparse engine.

## What the writer builds

An ordinary [sparse posting](sparse.md#what-makes-a-vector-sparse) leads from a token to a document. The writer also needs the reverse lookup, from one document to all its weighted tokens. That second structure is the **forward index**.

When a segment reaches the clustering threshold, the [writer](https://github.com/huyz0/lucene-rust/blob/main/crates/lucene-sparse/src/writer.rs) uses both directions.

1. For each token, keep the strongest postings up to the `n_postings` limit. A document excluded from one list may still be found through another token.
2. Choose representative documents from the retained list. Assign documents to groups by comparing their sparse vectors with the representatives. The `cluster_ratio` setting controls how many groups to form. Lists with fewer than ten retained entries stay together and bypass summary pruning.
3. For each group, take the largest weight seen for each token. Keep the heaviest entries until they cover the target share of total weight. A `summary_prune_ratio` of 0.4 refers to weight, so a few strong tokens can fill the summary.

The segment stores clustered postings in `.sit` and `.sip` and the forward index in binary doc values. Compared with [dense IVF](../vectors/ivf.md), the groups have a different scope. IVF divides a field into lists around vector centres. Seismic divides each token's list separately, so a page can participate in several lists.

## Which clusters can the search skip?

The search starts with the highest-weight query tokens. The `top_n` setting limits which lists it opens. The scorer still uses the full quantized query when it checks a document. For example, with `top_n: 1` in the [wind example](sparse.md#calculate-one-score), only “wind” opens a list. Page A can still earn points for “turbine”, but the turbine-only page C loses its route into the results.

The search keeps a queue of ten strong scores to decide how aggressively to skip clusters. Once it fills, the cutoff is the lowest score in that queue divided by `heap_factor`. This queue is separate from `k`, the number of results requested from the scorer.

![With a cutoff of 60, the search visits the cluster scoring 82 and skips the cluster scoring 40.](../img/flow-seismic.svg)

The scores in this example are illustrative. At a fixed queue minimum of 60, raising `heap_factor` from 1 to 2 lowers the cutoff to 30. Both clusters now qualify. The summary omits some tokens, so even a low summary score can hide a useful page. This is one place where Seismic trades recall for speed.

## How the accelerated path saves work

The [scorer](https://github.com/huyz0/lucene-rust/blob/main/crates/lucene-sparse/src/search.rs) reads summaries directly from the postings and decodes document IDs only for clusters it visits. A bit per document tracks which pages it has already scored. If A appears under both query tokens, the scorer reads its forward vector once.

Those vectors can be far apart in memory. While scoring one document, the engine requests the location of the vector eight entries ahead and the vector data four entries ahead. This overlaps memory reads with scoring. Query and document weights are quantized, so their dot product can differ from ordinary sparse scores.

In the [synthetic single-segment benchmark](../reference/benchmarks/seismic.md), about 70% of clusters were skipped. Across five runs on 200,000 documents, mean query latency fell from 331–362 µs to 204–243 µs with identical result digests. At 10,000 documents the data fit in cache and the change made little difference. The comparison checks the optimisation against the earlier Seismic implementation. It does not measure recall against exhaustive sparse retrieval.

## Check that the index is using Seismic

Use the [sparse mapping and query](../guides/neural-and-sparse.md#sparse-retrieval-and-seismic) with `index.sparse` enabled at creation. The default `approximate_threshold` is **1,000,000 documents per segment**. Five segments of 250,000 documents each still use ordinary sparse retrieval. The benchmark above deliberately built a clustered segment.

```http
GET /passages/_segments
```

Check the sizes of searchable segments before and after merges. Size tells you whether a segment is eligible. You also need clustered postings for the field and a query with `method_parameters`. An index can serve the same request through different paths on different segments.

For a first comparison, index the same weights in an ordinary `rank_features` field and the Seismic `sparse_vector` field. Keep filters, document IDs and query weights fixed. Compare top-ten overlap, latency and memory for both common and rare tokens.

- Increase `top_n` if a weaker query token is the only route to relevant pages.
- Increase `heap_factor` if too many promising groups are skipped. The defaults are 10 for `top_n`, 10 for `k` and 1.0 for `heap_factor`.
- If both changes fall short, test a rebuild with more postings per token or a larger summary. Measure the extra index size and merge work.
