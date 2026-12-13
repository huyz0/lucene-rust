#!/usr/bin/env python3
"""Train on one distribution and open the same model IDs on the other, in both directions."""
from pathlib import Path
import runpy
import secrets
import tempfile

ml = runpy.run_path(str(Path(__file__).with_name("bench-neural-plugin.py")))["cn"].ml
algorithms = ("kmeans", "linear_regression", "logistic_regression", "ad_libsvm", "fit_rcf", "batch_rcf", "rcf_summarize")
base = "/_plugins/_ml/"


def frame(algo, training):
    regression = algo.endswith("regression")
    names = ["x"] if regression and not training else ["x", "y"]
    types = ["DOUBLE", "STRING" if algo == "logistic_regression" else "DOUBLE"]
    columns = [{"name": name, "column_type": kind} for name, kind in zip(names, types)]
    rows = []
    for x in (1., 2., 3., 8., 9., 10.):
        values = [x, ("small" if x < 5 else "large") if types[1] == "STRING" else x * 2]
        rows.append({"values": [{"column_type": meta["column_type"], "value": value} for meta, value in zip(columns, values)]})
    body = {"input_data": {"column_metas": columns, "rows": rows}}
    if training and regression:
        body["parameters"] = {"target": "y"}
    return body


def predict(n, algo, mid):
    result = n.ok("POST", f"{base}_predict/{algo}/{mid}", frame(algo, False))
    rows = result["prediction_result"]["rows"]
    if len(rows) != 6 or result["status"] != "COMPLETED":
        raise AssertionError((algo, result))
    return result


def train(n, algo):
    body = frame(algo, True)
    if algo in ("kmeans", "fit_rcf", "batch_rcf", "rcf_summarize"):
        combined = n.ok("POST", base + "_train_predict/" + algo, body)
        if combined["status"] != "COMPLETED" or len(combined["prediction_result"]["rows"]) != 6:
            raise AssertionError(combined)
    mid = n.ok("POST", base + "_train/" + algo, body)["model_id"]
    model = n.ok("GET", base + "models/" + mid)
    if model["algorithm"] != algo.upper() or model["model_state"] != "TRAINED" or "model_content" in model:
        raise AssertionError((algo, list(model)))
    return algo, mid, predict(n, algo, mid)


def from_index(n):
    index = "features-" + secrets.token_hex(4)
    n.ok("PUT", "/" + index, {"settings": {"number_of_shards": 1, "number_of_replicas": 0}})
    for i in range(6):
        status, _ = n.call("PUT", f"/{index}/_doc/{i}", {"x": i + 1., "y": i + 2.})
        if status != 201:
            raise AssertionError(status)
    n.ok("POST", f"/{index}/_refresh")
    task = n.ok("POST", base + "_train/kmeans?async=true", {
        "input_index": [index], "input_query": {"size": 6, "_source": ["x", "y"]}, "parameters": {"centroids": 2}})
    done = n.task(task["task_id"])
    if done["state"] != "COMPLETED" or done["task_type"] != "TRAINING":
        raise AssertionError(done)
    mid = done["model_id"]
    return "kmeans", mid, predict(n, "kmeans", mid)


def main():
    name = "training-" + secrets.token_hex(6)
    port = 19255
    n = ml.Node(f"http://localhost:{port}")
    expected = []
    with tempfile.TemporaryDirectory(dir=ml.nodectl.NODE_HOME) as data:
        for stage, variant in enumerate(("stock", "plugin", "stock")):
            try:
                ml.nodectl.run(name, variant, port, transport=port+100, data=data, heap="1g", wait=False)
                ml.wait(n)
                n.ok("PUT", "/_cluster/settings", ml.SETTINGS)
                for algo, mid, values in expected:
                    if predict(n, algo, mid) != values:
                        raise AssertionError((stage, algo, "prediction changed after restart"))
                print(variant, "reopened", len(expected), "models", flush=True)
                if stage == 2:
                    continue
                for algo in algorithms:
                    current = train(n, algo)
                    if stage == 1 and algo in ("linear_regression", "logistic_regression", "ad_libsvm", "batch_rcf", "fit_rcf"):
                        sample = next(saved for key, _, saved in expected if key == algo)
                        if current[2] != sample:
                            raise AssertionError((algo, "training output differs from stock", current[2], sample))
                    expected.append(current)
                    print(variant, "trained", algo, flush=True)
                expected.append(from_index(n))
            finally:
                ml.nodectl.rm(name, keep_data=True)


if __name__ == "__main__":
    main()
