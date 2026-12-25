# Types, scores and support

A `knn_vector` mapping makes three choices, and this page explains every value of each:

1. **Input type** (`data_type`): what one coordinate of your vector is, and so what your application sends.
2. **Space type** (`space_type`): how two vectors are compared, and how that comparison becomes the `_score` of a hit.
3. **Search code** (`quantizer` or `encoder`): an optional compressed copy of each vector that the search scans to find candidates before it scores the finalists exactly.

A complete mapping that makes all three choices:

```http
PUT /products
{
  "settings": { "index.knn": true, "index.engine.accelerated": true },
  "mappings": { "properties": { "emb": {
    "type": "knn_vector",
    "dimension": 768,
    "data_type": "float",
    "method": {
      "engine": "extended", "name": "ivf", "space_type": "cosinesimil",
      "parameters": { "quantizer": "osq2", "rerank_encoding": "half_float" }
    }
  } } }
}
```

`dimension` is the number of coordinates in every vector of the field, from 1 to 16,000. A document whose vector has a different length is rejected.

## Which engine accepts what

| Engine and method | Input types | Search codes | Search depth parameter |
|---|---|---|---|
| [Lucene HNSW](lucene.md) | `float`, `half_float`, `byte`, `binary` | none, or a [Lucene scalar encoding](lucene.md#scalar-encoding) (1, 2, 4 or 7 bits) | `ef_search` |
| [Faiss HNSW](faiss-graph.md) | `float` | `flat` or [`pq`](faiss-pq.md) with 8-bit labels | `ef_search` |
| [Faiss IVF](faiss-lists.md) | `float` | `flat` or [`pq`](faiss-pq.md) with 1 to 8-bit labels | `nprobes` |
| [Extended HNSW](graph.md) | `float` | `rabitq`, `erq2` to `erq8`, the PQ4 profiles, or `encoder` `pq` | `ef_search` |
| [Extended Disk HNSW](disk.md) | `float` | every extended code except `auto` | `ef_search` |
| [Extended IVF](ivf.md) | `float` | every extended code, including `auto` | `nprobes` |

`ef_search` is how many candidates a graph search keeps while it walks: higher finds more true neighbours and takes longer. `nprobes` is how many lists an IVF search opens: the same trade-off for lists. Both go in the query's `method_parameters`, for example `"method_parameters": {"ef_search": 200}`.

## Input types (`data_type`)

The input type is what each coordinate is stored as. It sets the size of the stored vector, the values a document may contain, and which engines can read the field. The default is `float`.

| `data_type` | One coordinate is | Stored size of a 768-dimension vector | Values a document may send | Engines | Choose it when |
|---|---|---:|---|---|---|
| `float` | a 32-bit floating-point number | 3,072 bytes | any finite number | all | Your model outputs ordinary floats. This is the only type the `faiss` and `extended` engines accept. |
| `half_float` | a 16-bit floating-point number (about 3 significant decimal digits) | 1,536 bytes | numbers between −65,504 and 65,504; a larger value rejects the document | `lucene` | You want half the vector storage of `float` and your values fit the range. Search scores are computed in 32-bit precision from the stored half floats. |
| `byte` | a signed 8-bit integer | 768 bytes | whole numbers from −128 to 127 | `lucene` | Your model already outputs 8-bit integer embeddings. The engine does not quantize floats for you with this type, and it takes no `encoder` or lossy `compression_level`. |
| `binary` | one bit | 96 bytes | signed bytes from −128 to 127, each packing 8 coordinates; send `dimension / 8` of them | `lucene` | Your model outputs bit vectors (for example binary hashes). `dimension` counts bits and must be a multiple of 8; `space_type` must be `hamming`. |

Examples of one document for each type, with `dimension` 8:

- `float` or `half_float`: `{"emb": [0.12, -0.5, 0.33, 0.9, 0.0, -0.07, 0.41, 0.2]}`
- `byte`: `{"emb": [12, -50, 33, 90, 0, -7, 41, 20]}`
- `binary`: `{"emb": [-91]}`, eight bits packed in one signed byte (−91 is `10100101` in two's complement)

## Space types (`space_type`)

The space type is the comparison between the query vector and a document vector. The engine turns that comparison into a score where a higher score is a better match, so results sort the same way for every space type. Without a `space_type`, a numeric field uses `l2` and a `binary` field uses `hamming`.

| `space_type` | What it measures | Score of a hit | Input types | Choose it when |
|---|---|---|---|---|
| `l2` | Squared Euclidean distance *d²*: the sum of squared differences of the coordinates. Length and direction both count. | 1 / (1 + *d²*) | `float`, `half_float`, `byte` | The model was trained with Euclidean distance, or you do not know. |
| `cosinesimil` | Cosine of the angle between the vectors. Length is ignored, so `[1, 1]` and `[3, 3]` match perfectly. | (1 + cos) / 2, from 0 to 1 | `float`, `half_float`, `byte`; an all-zero vector is rejected | The model's documentation says cosine similarity, which is common for sentence embeddings. |
| `innerproduct` | Dot product: the sum of products of the coordinates. Longer vectors score higher. | 1 + dot when dot ≥ 0, otherwise 1 / (1 − dot) | `float`, `half_float`, `byte` | The model was trained for dot product, or the vectors are already normalised to length 1 (then it ranks like cosine and costs less). |
| `hamming` | Number of bits that differ. | 1 / (1 + differing bits) | `binary` only, and `binary` takes only this | Bit vectors. |

A worked example with query `[1, 0]` and document `[0.6, 0.8]`:

- `l2`: *d²* = (1 − 0.6)² + (0 − 0.8)² = 0.8, score 1 / 1.8 = 0.556.
- `cosinesimil`: both vectors have length 1, cos = 0.6, score (1 + 0.6) / 2 = 0.8.
- `innerproduct`: dot = 0.6, score 1.6.

`l1`, `linf` and `hammingbit` are refused. The `faiss` engine serves `l2`, `cosinesimil` and `innerproduct`.

Scores from different space types or models are not comparable: re-check any `min_score` or radial `max_distance` threshold after changing either. Approximate search can miss a true neighbour even though every score it returns is exact.

## Search codes

A search code is a compressed copy of each vector. The search scans the codes, which are small and fast to compare, to find a shortlist of candidates, and then scores the shortlist with a more precise copy (**reranking**). A smaller code fits more vectors in memory but ranks candidates less accurately, so it may need a longer shortlist to reach the same recall. [Quantization and reranking](codes.md) explains how to choose; this table says what each value is.

Bytes are for one 768-dimension vector, including per-vector corrections, excluding graph links and the reranking copy.

| Value | What it is | Bits per coordinate | Bytes | Methods |
|---|---|---:|---:|---|
| `bbq` | Better Binary Quantization: one bit per coordinate (above or below a fitted midpoint), plus 16 bytes of corrections that keep scores usable. No training. [Details](scalar.md) | 1 | 112 | extended IVF, Disk HNSW (default for both) |
| `osq2`, `osq4`, `osq7` | Optimized scalar quantization: each coordinate rounded to one of 4, 16 or 128 levels between two fitted endpoints. More levels rank better and take more space. [Details](scalar.md#when-to-use-more-bits) | 2, 4, 7 (stored in 8) | 208, 400, 784 | extended IVF, Disk HNSW |
| `rabitq` | RaBitQ: the vector is rotated by a fixed random rotation first, which spreads large coordinates over many, then encoded like `bbq`. Helps when a few coordinates dominate. [Details](rotation.md) | 1 | 112 | all extended methods |
| `erq2` to `erq8` | Extended RaBitQ: rotated like `rabitq`, then each coordinate gets 2 to 8 bits, with the scale chosen to keep the vector's direction. `erq2` is the extended HNSW default. [Details](rotation.md#extended-rabitq) | 2 to 8 | 204 to 780 | all extended methods |
| `pq4_quality`, `pq4`, `pq4_compact` | PQ4 product quantization: coordinates are split into groups of 4, 6 or 8, and each group is replaced by a 4-bit label pointing to one of 16 trained centre points. Smallest codes; needs per-segment training. [Details](pq4.md) | 1, 0.67, 0.5 | 96, 64, 48 | all extended methods |
| `encoder` `pq` with `m`, `code_size` | Faiss-style product quantization: the vector is split into `m` equal groups and each group gets a label of `code_size` bits (1 to 8). `m` must divide `dimension`. [Details](pq4.md#faiss-style-pq-on-the-extended-engine) | `m` × `code_size` / `dimension` | `m` × `code_size` / 8 | all extended methods, `faiss` |
| `auto` | Extended IVF compares candidate codes on a sample of each segment and keeps the cheapest that meets its recall goal. Segments can end up with different codes. [Details](auto.md) | varies | varies | extended IVF only |

Set one with `"parameters": {"quantizer": "erq2"}`, or a product code with `"parameters": {"encoder": {"name": "pq", "parameters": {"m": 96, "code_size": 4}}}`. A field sets one or the other, never both.

The `lucene` engine uses its own scalar encodings instead, set with `"encoder": {"name": "sq", "parameters": {"bits": 4}}` or `compression_level` (`4x` = 7 bits, `8x` = 4, `16x` = 2, `32x` = 1; `1x` and `2x` keep full vectors). See [Lucene HNSW](lucene.md#scalar-encoding).

## Reranking copy (`rerank_encoding`)

Extended IVF keeps a second copy of every vector to score the shortlist. `rerank_encoding` sets its precision. D is `dimension`.

| Value | What it stores | Bytes per vector | Choose it when |
|---|---|---:|---|
| `float` | the original 32-bit floats | 4D | You want to rule out reranking error while testing. |
| `half_float` (default) | 16-bit floats, more precise than `bfloat16` within ±65,504 | 2D | Normal use: it measured no recall loss against `float`. |
| `bfloat16` | 16-bit floats with the range of 32-bit floats and less precision | 2D | Values exceed ±65,504. |
| `int8` | each coordinate's difference from its list centre as an 8-bit integer, plus an 8-byte header | D + 8 | Disk for the reranking copy matters more than the last bit of recall. |

## Mode and compression level

Two field-level options from stock k-NN are accepted where they make sense:

- `mode`: `in_memory` or `on_disk`. On the `lucene` engine, `on_disk` with no `compression_level` means 1-bit codes with full vectors read from disk for rescoring, as in stock. On extended IVF it is accepted only with `quantizer: auto`, where `on_disk` makes the code choice favour fewer random reads. The `faiss` engine and the other extended methods refuse it.
- `compression_level`: `1x`, `2x`, `4x`, `8x`, `16x`, `32x`, how many times smaller the searched copy is than 32-bit floats. Only the `lucene` engine accepts it (see above).

## When no engine is named

With no `engine` on an index with `index.engine.accelerated: true`, the mapping gets `faiss`, as stock does, unless `faiss` cannot serve it (a `byte`, `binary` or `half_float` field, `mode`, `compression_level`, or a space type or encoder it lacks); then it gets `lucene`. A stored mapping keeps the engine it got. Check with `GET /products/_mapping`, which shows the resolved engine. Name the engine explicitly when the files must be readable by a particular reader; see [compatibility](../guides/stock-compatibility.md).
