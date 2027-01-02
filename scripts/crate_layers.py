"""Production crate edges. Cargo resolves aliases and workspace inheritance for us."""
import json
import subprocess

# Ordered bottom to top. Peer features may share lower layers but cannot reach each other.
LAYERS = (
    "util zstd script-js",
    "store analysis spatial3d vector-quant ml",
    "codecs store-crypto spatial4j faiss ivf painless",
    "disk-hnsw",
    "index",
    "analysis-icu analysis-kuromoji analysis-morfologik analysis-nori analysis-opennlp "
    "analysis-phonetic analysis-smartcn analysis-stempel",
    "search",
    "aggs classification expressions facet grouping highlighter misc monitor mvcc pattern-text "
    "queryparser replicator sandbox sparse spatial-extras sql suggest tensor",
    "engine security tools test-framework search-integration",
    "ffi api-contract",
)
LEVEL = {"lucene-" + name: level for level, group in enumerate(LAYERS) for name in group.split()}

# Existing feature compositions. Keep these directional and specific.
COMPOSITIONS = {
    ("lucene-classification", "lucene-grouping"),
    ("lucene-monitor", "lucene-queryparser"),
    ("lucene-sandbox", "lucene-facet"),
    ("lucene-sql", "lucene-aggs"),
}


def violations(packages):
    members = {package["name"] for package in packages}
    for name in sorted(members - LEVEL.keys()):
        yield f"{name}: assign the new workspace crate a layer in scripts/crate_layers.py"
    for package in packages:
        name = package["name"]
        for edge in package["dependencies"]:
            dependency = edge["name"]
            if edge["kind"] == "dev" or dependency not in members:
                continue
            if name not in LEVEL or dependency not in LEVEL:
                continue
            if dependency == "lucene-test-framework" or (
                LEVEL[name] <= LEVEL[dependency] and (name, dependency) not in COMPOSITIONS
            ):
                yield f"{name} -> {dependency}: {edge['kind'] or 'normal'} dependency crosses crate layers"


def check(root):
    result = subprocess.check_output(
        ["cargo", "metadata", "--format-version=1", "--no-deps", "--offline"], cwd=root
    )
    return violations(json.loads(result)["packages"])
