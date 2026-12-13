# PQ4 codebooks and profiles

Take a 768-dimensional vector. Balanced PQ4 splits it into 128 groups of six numbers. For each position the writer learns 16 typical groups from sample vectors. This table of representatives is a **codebook**. The writer finds the closest entry for each group and stores its number, from 0 to 15.

Each number fits in four bits. Two fit in a byte, so the packed code takes 64 bytes per vector. The field shares its codebooks across all IVF clusters in the segment. Follow one group from encoding to scoring below.

![Balanced PQ4 indexing and query paths for 768 coordinates](../img/vector-pq.svg)

Wider groups shrink the code but leave the same 16 choices to describe more values. The size columns below use 768 dimensions. The recall measurements come from a separate 384-dimensional trial.

| Profile | Width | Groups at 768D | Packed bytes | 384D recall@10 in one trial |
|---|---:|---:|---:|---:|
| `pq4_quality` | 4 | 192 | 96 | 0.9680 |
| `pq4` | 6 | 128 | 64 | 0.9629 |
| `pq4_compact` | 8 | 96 | 48 | 0.9445 |

For an uneven dimension the last group is shorter. Bytes equal ceil(D / (2 × width)). Smaller groups give the encoder more independent choices. They require more lookups per candidate.

## A query through the scorer

For each group the query computes 16 squared distances for L2 or 16 dot products for the other numeric spaces. The scorer subtracts the row minima and maps the differences to bytes with a shared scale. An index of 5 selects entry 5 from that row. Summing the selected entries and applying the scale and offsets recovers an estimate. The block scorer uses SIMD lookup and accumulation where available.

Errors can enter at both representative selection and table rounding. A smaller code may need more reranking. The [original trial](https://github.com/huyz0/lucene-rust/blob/main/benchmarks/ivf/README.md) describes the dataset and timings. The [mapping builder](builder.md) exposes these profiles for all three extended methods. Faiss's model-backed `pq` encoder is a separate interface.
