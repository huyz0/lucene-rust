# BBQ and optimized scalar codes

Imagine comparing two page embeddings using only one bit for each coordinate. You could mark each number as low or high, but where should the dividing line go? A threshold that works for one page may throw away most of the differences in another.

**Better Binary Quantization (BBQ)** is Elastic's [one-bit approach for Lucene and Elasticsearch](https://www.elastic.co/search-labs/blog/better-binary-quantization-lucene-elasticsearch). Elastic drew on [RaBitQ](rotation.md) and adapted the scoring for Lucene. This engine implements Lucene's [optimized scalar quantization](https://www.elastic.co/search-labs/blog/optimized-scalar-quantization-elasticsearch/) (OSQ). *Scalar* means that each coordinate gets its own label. BBQ is the one-bit member of that family. Wider codes keep the same idea and offer more choices per coordinate.

## Where the dividing line comes from

An inverted file (IVF) groups similar vectors into lists. The writer subtracts the list's centre, or **centroid**, so the code describes what makes each vector different. That difference is called a residual.

Suppose the first coordinate of the centroid is 0.70. Two pages with values 0.68 and 0.73 have residuals of −0.02 and +0.03. Encoding those differences gives the search a way to distinguish two values that originally looked similar.

The writer fits a low and a high endpoint to the residuals across each vector. With BBQ, each coordinate gets the bit for whichever endpoint is closer. The dividing line lies halfway between them and can vary from page to page. With more bits, the encoder places intermediate levels between the endpoints. An interval that is too narrow clips outliers. A very wide interval leaves little precision for typical values.

## What keeps the scores useful?

A bit alone cannot tell the scorer how far apart the endpoints were. The writer keeps the two endpoints, a correction for the distance or similarity calculation, and a sum of the encoded components. Together these cost 16 bytes per vector.

The query gets **four bits per coordinate** when the documents use one or two. One query is compared with many documents, so the extra precision helps every comparison without making the stored codes larger. The scorer combines an integer dot product with the correction terms. In extended IVF it prepares the query for each list it visits, using an initial interval based on the query's distribution to avoid repeating the document encoder's refinement work.

## When to use more bits

The [extended encoder](https://github.com/zeroio/lucene-rust/blob/main/crates/lucene-vector-quant/src/osq.rs) pads one-, two- and four-bit vectors to a multiple of 64 coordinates. Seven-bit values occupy a full byte each. For a 768-dimensional embedding, the correction terms add the same 16 bytes at every width.

| Code | Levels per coordinate | Query bits | Coordinate bytes | With corrections |
|---|---:|---:|---:|---:|
| `bbq` | 2 | 4 | 96 | 112 B |
| `osq2` | 4 | 4 | 192 | 208 B |
| `osq4` | 16 | 4 | 384 | 400 B |
| `osq7` | 128 | 7 | 768 | 784 B |

If BBQ needs a long shortlist, try `osq2` with the same lists and measure how many finalists you need to read. In the [GloVe-100 IVF run](../reference/benchmarks/ivf.md#glove-100), both searches visited 64 lists. BBQ recovered 93.7% of the exact top ten with 300 candidates reranked. OSQ2 recovered 95.1% with 100. The wider code used more scan memory but needed fewer reads in that comparison.

For a fixed profile, use these names with extended IVF or Disk HNSW. [IVF Auto](auto.md) evaluates BBQ and OSQ2 from this family. If memory rules out a wider code, [rotating before encoding](rotation.md) offers another way to spend the same one bit.
