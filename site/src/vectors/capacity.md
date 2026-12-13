# Storage calculator

Estimate two payloads for **extended IVF with explicit PQ4**. Enter the total number of vectors across primary shards. The replica count multiplies each payload by one plus the number of replicas.

<form class="vector-tool">
<label>Vectors <input required name="rows" type="number" min="1" max="1000000000" value="1000000"></label>
<label>Dimensions <input required name="dim" type="number" min="1" max="16000" value="768"></label>
<label>Profile <select name="profile"><option>pq4</option><option>pq4_quality</option><option>pq4_compact</option></select></label>
<label>Rerank encoding <select name="encoding"><option>half_float</option><option>float</option><option>bfloat16</option><option>int8</option></select></label>
<label>Replicas <input required name="replicas" type="number" min="0" max="20" value="0"></label>
<output aria-live="polite"></output>
</form>

## Estimate a deployment

A million 768D vectors with balanced PQ4 need 64 MB of codes and 1,536 MB of half-float rerank data before overhead. Together that is about 1.49 GiB. The input baseline is shown separately for comparison. The application may also retain vectors in source.

Allow for codebooks, padding, centroids, posting metadata, document IDs, other fields, replicas and temporary merge files. A cache budget controls residency separately. For `auto`, measure each segment because a different family can win. Compare index store bytes at the same refresh and merge state using `GET /my-index/_stats/store,segments`. Measure peak bytes during a merge before sizing free space.
