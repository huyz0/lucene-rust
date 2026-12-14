# Mapping builder

Generate a float `knn_vector` index body with explicit engine and method. Use the result with `PUT /my-new-index` on an accelerated node. This tool runs locally and sends no requests.

<form class="vector-tool">
<label>Engine and method <select name="engine"><option>extended/ivf</option><option>extended/hnsw</option><option>extended/disk_hnsw</option><option>lucene/hnsw</option><option>faiss/hnsw</option><option>faiss/ivf</option><option value="faiss/model_id">Faiss shared model</option></select></label>
<label hidden>Model ID <input disabled required name="modelId" value="pages-v1"></label>
<label>Dimensions <input required name="dim" type="number" min="1" max="16000" value="768"></label>
<label>Space <select name="space"><option>l2</option><option>cosinesimil</option><option>innerproduct</option></select></label>
<label>Candidate code <select name="code"><option>auto</option></select></label>
<label hidden>PQ groups <input disabled required name="groups" type="number" min="1" max="1024" value="96"></label>
<label hidden>Bits per group <input disabled required name="bits" type="number" min="1" max="8" value="8"></label>
<label>IVF auto mode <select name="policy"><option>in_memory</option><option>on_disk</option></select></label>
<label>Rerank encoding <select name="encoding"><option>half_float</option><option>float</option><option>bfloat16</option><option>int8</option></select></label>
<output aria-live="polite"></output>
</form>

Choose **Faiss shared model** after [training a model](faiss-models.md). Enter its ID to use its saved dimension, metric and method. The builder cannot check whether the model exists on your cluster.

For [Faiss PQ](faiss-pq.md), or [Faiss-style PQ on `extended`](pq4.md#faiss-style-pq-on-the-extended-engine), choose `pq` as the candidate code. The group count must divide the dimension evenly. The `faiss` engine's HNSW fixes the label width at eight bits. Its IVF and every `extended` method let you change it.

The preset keeps graph construction at 16 connections and a beam of 100. Faiss IVF starts with four lists. Extended IVF starts with 384 vectors per cluster. Changing methods resets the candidate code. Only automatic extended IVF takes a storage policy.

See the [static request](start.md) or [support matrix](support.md) for other input types. After creating the index inspect `GET /my-new-index/_mapping` and verify the engine, dimension and space before ingesting a large corpus.

Once you have a representative sample, [measure recall](tuning.md) against an exact search before committing to this mapping.
