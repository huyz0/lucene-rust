"""Regenerate compact golden indexes and top hits with faiss-cpu 1.16.0."""
from pathlib import Path
import faiss
import numpy as np

faiss.omp_set_num_threads(1)
out = Path("fixtures/data/faiss")
rng = np.random.default_rng(1234)
rows = rng.standard_normal((10000, 6)).astype("float32")
query = np.arange(6, dtype="float32").reshape(1, 6) / 5
for name, factory, metric in [
    ("graph", "IDMap,HNSW8,PQ3x8", faiss.METRIC_L2),
    ("lists", "IVF4,PQ3x5", faiss.METRIC_L2),
    ("ip", "IVF4,PQ3x4", faiss.METRIC_INNER_PRODUCT),
]:
    index = faiss.index_factory(6, factory, metric)
    index.train(rows)
    index.add_with_ids(rows[:150], np.arange(150, dtype="int64") + 10)
    if name != "graph":
        index.nprobe = 4
    raw = faiss.serialize_index(index)
    scores, ids = faiss.deserialize_index(raw).search(query, 5)
    (out / f"pq_{name}.idx").write_bytes(raw.tobytes())
    (out / f"pq_{name}.txt").write_text("".join(
        f"{i} {score:.9g}\n" for i, score in zip(ids[0], scores[0])
    ), encoding="ascii")
