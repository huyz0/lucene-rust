# Types, scores and support

Start with the vectors your model produces. The input type determines which [engines](engines.md) can read them. Then choose how to score matches and whether to compress the vectors used to find candidates. IVF can keep a separate, more precise copy for the final ranking.

| Engine and method | Input | Search codes | Search control |
|---|---|---|---|
| [Lucene HNSW](lucene.md) | float, half_float, byte, binary | full or supported scalar encoding | ef_search |
| [Faiss HNSW](faiss-graph.md) | float | flat or [PQ (8 bits)](faiss-pq.md) | ef_search |
| [Faiss IVF](faiss-lists.md) | float | flat or [PQ (1–8 bits)](faiss-pq.md) | nprobes |
| [Extended HNSW](graph.md) | float | rabitq, erq2–8, PQ4 or [PQ (1–8 bits)](pq4.md#faiss-style-pq-on-the-extended-engine) | ef_search |
| [Disk HNSW](disk.md) | float | all fixed extended IVF codes, including [PQ (1–8 bits)](pq4.md#faiss-style-pq-on-the-extended-engine) | ef_search |
| [Extended IVF](ivf.md) | float | bbq, osq2/4/7, rabitq, erq2–8, PQ4, [PQ (1–8 bits)](pq4.md#faiss-style-pq-on-the-extended-engine) or auto | nprobes |

## Input and scores

The field mapper accepts dimensions from 1 to 16,000. Specify `data_type` on `knn_vector`. Float is the default. Byte coordinates are signed integers from −128 to 127. For binary input use a multiple of eight bits and supply one signed byte per eight bits. A dimension of 128 therefore takes 16 packed bytes.

| space_type | Input | Score, higher wins |
|---|---|---|
| `l2` (numeric default) | numeric | 1 / (1 + squared Euclidean distance) |
| `cosinesimil` | nonzero numeric vectors | (1 + cosine similarity) / 2 |
| `innerproduct` | numeric | 1 + dot product for nonnegative products, otherwise 1 / (1 − product) |
| `hamming` | binary only | 1 / (1 + number of differing bits) |

For cosine, changing length alone leaves the angle unchanged. Inner product rewards magnitude too. Recalibrate score thresholds after changing model or space. Approximate retrieval can miss a neighbour even when the scores of the returned hits are accurate.

## Resolution

Name the engine explicitly for repeatable deployments. With no engine on an accelerated index, the mapper first tries Faiss and falls back to Lucene for mappings Faiss cannot serve. An existing mapping keeps its engine. Verify with `GET /vector-lab/_mapping`. See [compatibility](../guides/stock-compatibility.md) before moving files.
