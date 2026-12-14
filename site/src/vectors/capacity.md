# Storage calculator

How much disk space will a smaller [PQ4 profile](pq4.md) or [Faiss-style PQ code](pq4.md#faiss-style-pq-on-the-extended-engine) save if you keep the same vectors for reranking? This calculator estimates both parts of an extended IVF index. Enter the total vector count across primary shards. Each replica adds another copy of both parts.

<form class="vector-tool">
<label>Vectors <input required name="rows" type="number" min="1" max="1000000000" value="1000000"></label>
<label>Dimensions <input required name="dim" type="number" min="1" max="16000" value="768"></label>
<label>Profile <select name="profile"><option>pq4</option><option>pq4_quality</option><option>pq4_compact</option><option value="pq">encoder pq</option></select></label>
<label>m <input required name="groups" type="number" min="1" max="1024" value="192"></label>
<label>code_size <input required name="bits" type="number" min="1" max="8" value="4"></label>
<label>Rerank encoding <select name="encoding"><option>half_float</option><option>float</option><option>bfloat16</option><option>int8</option></select></label>
<label>Replicas <input required name="replicas" type="number" min="0" max="20" value="0"></label>
<output aria-live="polite"></output>
</form>

## Estimate a deployment

With `encoder pq`, a code takes `m × code_size / 8` bytes, rounded up, and `m` must divide the dimension. A million 768D vectors with balanced PQ4 need 64 MB of codes and 1,536 MB of half-float rerank data before overhead. Together that is about 1.49 GiB. The input baseline is shown separately for comparison. The application may also retain vectors in source.

Allow for codebooks, padding, centroids, posting metadata, document IDs, other fields, replicas and temporary merge files. A cache budget controls residency separately. For `auto`, measure each segment because a different family can win. Compare index store bytes at the same refresh and merge state using `GET /my-index/_stats/store,segments`. Measure peak bytes during a merge before sizing free space.

Use these estimates in the [node memory and disk budget](../learn/memory.md) alongside the rest of the index.
