# Quantization and reranking

A vector can have three representations. The input field determines what the application sends. A short code helps find candidates. A rerank copy lets the scorer revisit promising candidates at another precision. The code alone rarely predicts the storage bill.

| Family | How to choose it | What to measure |
|---|---|---|
| [Lucene SQ](lucene.md) | `encoder` or `compression_level` | Compatibility, graph recall |
| [BBQ and OSQ](scalar.md) | `bbq`, `osq2`, `osq4`, `osq7` | Bytes scanned versus shortlist length |
| [Rotated codes](rotation.md) | `rabitq`, `erq2` through `erq8` | Rotation cost and error on your embeddings |
| [PQ4](pq4.md) | `pq4_quality`, `pq4`, `pq4_compact` | Training, table setup and rerank reads |
| [IVF auto](auto.md) | `auto` with optional field `mode` | Per-segment choice and build time |

## Rerank precision

On extended IVF, `method.parameters.rerank_encoding` accepts the following values. For dimension D the payload per vector is:

| Value | Bytes | Reason to try it |
|---|---:|---|
| `float` | 4D | Baseline for isolating score error |
| `half_float` | 2D | Default, with better precision than bfloat16 in its finite range |
| `bfloat16` | 2D | Wider exponent range |
| `int8` | D + 8 | Quantizes the residual from the primary centroid and stores a header |

The writer can fall back to float for values outside half precision's range. Compare the same shortlist at two encodings to separate rerank error from retrieval error. Use the [payload calculator](capacity.md) and measure actual segment files after merge.
