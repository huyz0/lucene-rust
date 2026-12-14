"""Trained templates as Faiss 1.16 hands them to the k-NN model store."""
from pathlib import Path

import faiss
import numpy as np

faiss.omp_set_num_threads(1)
x = np.random.default_rng(15).normal(size=(10000, 4)).astype("float32")
for name, factory in [("flat", "IVF4,Flat"), ("ivfpq", "IVF4,PQ2x4"), ("graph", "HNSW8,PQ2")]:
    model = faiss.index_factory(4, factory)
    model.train(x)
    path = Path(__file__).parent / "data" / "faiss" / ("model_" + name)
    faiss.write_index(model, str(path) + ".idx")
    model.add(np.array([[1, 2, 3, 4], [4, 2, 1, 3]], dtype="float32"))
    if name != "graph":
        faiss.write_index(model, str(path) + "_two.idx")
