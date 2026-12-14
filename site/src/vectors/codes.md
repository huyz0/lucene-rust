# Quantization and reranking

A search for ten similar pages may compare thousands of embeddings. **Quantization** replaces the original numbers with a smaller set of possible values. The search can scan these short codes to find promising pages, then read more precise vectors for the finalists. That second step is **reranking**.

A smaller code lets more candidates fit in memory. If the approximate scores put a good page too far down the list, you may have to read more finalists to find it again. On a cold disk those extra reads can outweigh the saving. Choose a code by measuring how many of the true neighbours you recover (**recall**) and how long the whole query takes.

## Which code should I try first?

For a Faiss field, [choose a PQ group count and code width](faiss-pq.md) or use the default flat encoder.

For a new field that groups similar vectors into lists ([extended IVF](ivf.md)), try [automatic selection](#when-to-use-auto) if you can afford extra work while building the index. For a graph that follows links between neighbours (HNSW), or when you need the same representation in every segment, choose a fixed code.

| Family | How it represents a vector | When to try it |
|---|---|---|
| [Lucene scalar quantization](lucene.md#scalar-encoding) | Rounds each coordinate using a Lucene encoding | You need Lucene HNSW files that another compatible reader can open. |
| [BBQ](scalar.md) | One bit per coordinate plus score corrections | Start here for a small code with no codebook training. This is the default for extended IVF and Disk HNSW. |
| [Wider optimized scalar codes](scalar.md#when-to-use-more-bits) | Gives each coordinate 4, 16 or 128 levels | BBQ needs a long shortlist. Try `osq2` or `osq4` to see whether more precise scores save rerank reads. |
| [RaBitQ](rotation.md) | Rotates the vector before applying the one-bit encoder | A few large coordinates dominate. Compare with BBQ at the same code size on IVF or Disk HNSW. |
| [Extended RaBitQ](rotation.md#extended-rabitq) | Uses several bits to preserve the direction of the rotated vector | Start with `erq2` for extended HNSW. Try `erq3` or `erq4` if the walk misses close neighbours. |
| [PQ4](pq4.md) | Stores one four-bit label for a group of coordinates | Candidate codes dominate memory. Balanced and compact can average less than one bit per coordinate if you can train on representative data. |
| [Faiss-style PQ](pq4.md#faiss-style-pq-on-the-extended-engine) | Stores one label of 1 to 8 bits for each of `m` equal groups | You want stock's `encoder` syntax, to pick the group count your recall needs, or to match a Faiss configuration. Prefer `code_size` 4: at equal bytes it recalled within about 0.02 of 8 bits and searched 2.8 to 5 times faster on GloVe and fastText. |

## How much space does a code take?

For a 768-dimensional vector, the original 32-bit floats take 3,072 bytes. The following sizes include the per-vector corrections for the extended codes. They exclude shared tables, IDs, block padding, graph links and the vectors kept for reranking.

| Extended code | Bytes per candidate | Available methods |
|---|---:|---|
| `bbq` | 112 | IVF, Disk HNSW |
| `osq2`, `osq4`, `osq7` | 208, 400, 784 | IVF, Disk HNSW |
| `rabitq` | 112 | IVF, HNSW, Disk HNSW |
| `erq2` through `erq6` | 204, 300, 396, 492, 588 | IVF, HNSW, Disk HNSW |
| `erq7`, `erq8` | 780 each | IVF, HNSW, Disk HNSW |
| `pq4_quality`, `pq4`, `pq4_compact` | 96, 64, 48 | IVF, HNSW, Disk HNSW |
| `encoder` `pq` with `m` and `code_size` | m × code_size / 8, rounded up | IVF, HNSW, Disk HNSW |

Set `method.parameters.quantizer` on an `extended` field, or `encoder` `pq` in its place. Faiss methods default to flat vectors and take [their own PQ encoder](faiss-pq.md). The [mapping builder](builder.md) limits the options to those supported by your method. A Lucene field uses its own `encoder` or `compression_level` settings. The field's [input type](support.md) determines what your application sends in either case.

## When to use Auto

Set `"quantizer":"auto"` on extended IVF to let the writer compare codes on a sample of each segment. It considers BBQ, OSQ2, ERQ2 through ERQ4, the three PQ4 profiles and PQ4 with two coordinates per group. Each code's scan bytes are weighted by how fast it is scored, so a short code that is slow to score does not win on bytes alone. Faiss-style PQ with 8-bit labels is [not a candidate](auto.md#how-the-engine-compares-costs). Below 10,000 vectors in the field of that segment, it uses ERQ2 directly.

With `mode` omitted or set to `in_memory`, the memory policy favours low estimated scan and rerank cost. Add `"mode":"on_disk"` at field level if fetching scattered vectors is expensive. The writer can then favour a longer sequential scan to avoid random reads. [See how calibration works](auto.md) for the recall targets and fallback rules. [Live recall tuning](tuning.md) can adjust how much to search later while keeping the stored code.

## Rerank precision

On extended IVF, `method.parameters.rerank_encoding` accepts the following values. Here D is the number of coordinates in one vector.

| Value | Bytes | Reason to try it |
|---|---:|---|
| `float` | 4D | Baseline for isolating score error |
| `half_float` | 2D | Default, with better precision than bfloat16 in its finite range |
| `bfloat16` | 2D | Wider exponent range |
| `int8` | D + 8 | Quantizes the residual from the primary centroid and stores a header |

The writer can fall back to float for values outside half precision's range. Compare the same shortlist at two encodings to separate rerank error from retrieval error. Use the [payload calculator](capacity.md) and measure actual segment files after merge.

For a concrete budget, [estimate the space for PQ4 codes and reranking vectors](capacity.md) with your dimensions and replica count.
