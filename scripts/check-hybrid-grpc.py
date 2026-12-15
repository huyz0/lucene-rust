#!/usr/bin/env python3
"""Exercise hybrid protobuf conversion on two disposable OpenSearch 3.9 nodes."""
import json
from pathlib import Path
import subprocess
import sys
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "opensearch-plugin/e2e"))
import nodectl  # noqa: E402


def check(variant, port, classes):
    name = "hybrid-grpc-" + variant
    grpc = port + 100

    def put(path, body):
        request = urllib.request.Request(f"http://127.0.0.1:{port}/" + path, method="PUT",
                                         data=json.dumps(body).encode(), headers={"Content-Type": "application/json"})
        with urllib.request.urlopen(request, timeout=30) as response:
            return json.load(response)

    try:
        nodectl.run(name, variant, port, transport=port + 200, heap="1g",
                    settings=["aux.transport.types=transport-grpc", f"aux.transport.transport-grpc.port={grpc}",
                              "grpc.host=127.0.0.1"])
        put("grpc-hybrid", {"settings": {"number_of_shards": 1, "number_of_replicas": 0}})
        for i, (text, city) in enumerate([("rain", "perth"), ("sun", "sydney")], 1):
            put(f"grpc-hybrid/_doc/{i}?refresh=true", {"body": text, "city": city})
        put("_search/pipeline/grpc-normalize", {"phase_results_processors": [{"normalization-processor": {
            "normalization": {"technique": "min_max"},
            "combination": {"technique": "arithmetic_mean", "parameters": {"weights": [0.75, 0.25]}}}}]})
        put("grpc-hybrid/_settings", {"index.search.default_pipeline": "grpc-normalize"})
        return subprocess.check_output([str(classes / "jdk/bin/java"), "-cp",
                                        f"{classes}/modules/transport-grpc/*:{classes}/lib/*",
                                        str(ROOT / "opensearch-plugin/tools/HybridGrpcCheck.java"), str(grpc)],
                                       text=True, timeout=180)
    finally:
        nodectl.rm(name)


if __name__ == "__main__":
    dist = Path(nodectl.pristine())
    expected = check("stock", 19273, dist)
    print("stock", expected, flush=True)
    actual = check("plugin", 19274, dist)
    print("accelerated", actual, flush=True)
    if actual != expected:
        raise AssertionError((expected, actual))
