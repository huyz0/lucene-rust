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
    if algo == "fit_rcf":
        names[1], types[1] = "timestamp", "LONG"
    columns = [{"name": name, "column_type": kind} for name, kind in zip(names, types)]
    rows = []
    series = (1., 2., 3., 8., 9., 10.)
    if algo == "logistic_regression" and not training:
        # Sample around the learned decision boundary, including near-zero values.
        series = [i / 16 for i in range(-32, 161)]
    if algo in ("fit_rcf", "batch_rcf"):
        series = [float(i % 9) for i in range(95)] + [1000.]
    for i, x in enumerate(series):
        values = [x, ("small" if x < 5 else "large") if types[1] == "STRING" else x * 2]
        if algo == "fit_rcf":
            values[1] = 1700000000000 + (i + (0 if training else 96)) * 1000
        rows.append({"values": [{"column_type": meta["column_type"], "value": value} for meta, value in zip(columns, values)]})
    body = {"input_data": {"column_metas": columns, "rows": rows}}
    if training and regression:
        body["parameters"] = {"target": "y"}
    return body


def predict(n, algo, mid):
    result = n.ok("POST", f"{base}_predict/{algo}/{mid}", frame(algo, False))
    rows = result["prediction_result"]["rows"]
    if len(rows) != len(frame(algo, False)["input_data"]["rows"]) or result["status"] != "COMPLETED":
        raise AssertionError((algo, result))
    if algo in ("fit_rcf", "batch_rcf"):
        index = next(i for i, col in enumerate(result["prediction_result"]["column_metas"]) if col["name"] == "score")
        if not any(row["values"][index]["value"] > 0 for row in rows):
            raise AssertionError((algo, "no positive scores"))
    return result


def train(n, algo, parameters=None):
    body = frame(algo, True)
    if parameters:
        body.setdefault("parameters", {}).update(parameters)
    if algo in ("kmeans", "fit_rcf", "batch_rcf", "rcf_summarize"):
        combined = n.ok("POST", base + "_train_predict/" + algo, body)
        if combined["status"] != "COMPLETED" or len(combined["prediction_result"]["rows"]) != len(body["input_data"]["rows"]):
            raise AssertionError(combined)
    mid = n.ok("POST", base + "_train/" + algo, body)["model_id"]
    model = n.ok("GET", base + "models/" + mid)
    if model["algorithm"] != algo.upper() or model["model_state"] != "TRAINED" or "model_content" in model:
        raise AssertionError((algo, list(model)))
    return algo, mid, predict(n, algo, mid)


def from_index(n, worker=None):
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
    if worker is not None and done["worker_node"] != [worker]:
        raise AssertionError(("unexpected training worker", done))
    mid = done["model_id"]
    return "kmeans", mid, predict(n, "kmeans", mid)


def distributed(variants=("plugin", "plugin")):
    """Force both coordinators to train and predict through the other node."""
    prefix = "train-" + secrets.token_hex(5)
    names = [prefix + "-a", prefix + "-b"]
    nodes = [ml.Node(f"http://localhost:{19263+i}") for i in range(2)]
    settings = ["cluster.name=" + prefix, "discovery.seed_hosts=127.0.0.1:19363,127.0.0.1:19364",
                "cluster.initial_cluster_manager_nodes=" + ",".join(names)]
    try:
        for i, name in enumerate(names):
            ml.nodectl.run(name, variants[i], 19263+i, transport=19363+i, heap="1g", settings=settings, wait=False)
        for n in nodes:
            ml.wait(n)
            if n.ok("GET", "/_cluster/health?wait_for_nodes=2&timeout=60s")["number_of_nodes"] != 2:
                raise AssertionError("training cluster did not form")
        ids = {v["name"]: k for k, v in nodes[0].ok("GET", "/_nodes")["nodes"].items()}
        saved = []
        configured = {}
        differences = []
        for_seed = {"epochs": 1, "seed": 4294967303}
        cases = {"ad_libsvm": {"kernel": "POLY", "gamma": 0.01, "nu": 0.3, "degree": 2,
                              "coeff": 1.5, "cost": 0.25, "epsilon": 0.001},
                 "linear_regression": for_seed, "logistic_regression": for_seed}
        for i, n in enumerate(nodes):
            cluster = dict(ml.SETTINGS["persistent"])
            cluster["plugins.ml_commons.exclude_nodes._name"] = names[i]
            n.ok("PUT", "/_cluster/settings", {"persistent": cluster})
            for algo in algorithms:
                saved.append(train(n, algo))
            for algo, params in cases.items():
                item = train(n, algo, params)
                saved.append(item)
                rows = item[2]["prediction_result"]["rows"]
                if rows != configured.setdefault(algo, rows):
                    differences.append(algo)
                    print(algo, "first difference", next((a, b) for a, b in zip(configured[algo], rows) if a != b), flush=True)
            alternate = train(n, "logistic_regression", {"epochs": 1, "seed": 42})
            if alternate[2]["prediction_result"]["rows"] == configured["logistic_regression"]:
                raise AssertionError("the logistic regression fixture did not distinguish the seeds")
            saved.append(from_index(n, ids[names[1-i]]))
            for algo, mid, result in saved:
                if predict(nodes[1-i], algo, mid) != result or predict(n, algo, mid) != result:
                    raise AssertionError((algo, "prediction differs across coordinators"))
            print(names[i], "remote training and prediction checked", len(saved), flush=True)
        if differences:
            raise AssertionError(("configured worker predictions differ", differences))
        batch = runpy.run_path(str(Path(__file__).with_name("check-ml-batch.py")))
        if variants == ("plugin", "plugin"):
            batch["distributed"](nodes)
        else:
            batch["mixed"](nodes, variants)
    finally:
        for name in names:
            ml.nodectl.rm(name)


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
                    if stage == 1 and algo in ("linear_regression", "logistic_regression", "ad_libsvm"):
                        sample = next(saved for key, _, saved in expected if key == algo)
                        if current[2] != sample:
                            raise AssertionError((algo, "training output differs from stock", current[2], sample))
                    if stage == 1 and algo == "kmeans":
                        for action in ("_deploy", "_undeploy"):
                            status, _ = n.call("POST", f"{base}models/{current[1]}/{action}", {})
                            if status != 400 or predict(n, algo, current[1]) != current[2]:
                                raise AssertionError((action, status, "unexpected lifecycle change"))
                    expected.append(current)
                    print(variant, "trained", algo, flush=True)
                expected.append(from_index(n))
            finally:
                ml.nodectl.rm(name, keep_data=True)


if __name__ == "__main__":
    main()
    distributed()
    distributed(("stock", "plugin"))
