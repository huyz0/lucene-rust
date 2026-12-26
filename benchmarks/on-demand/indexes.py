import hashlib
import os
from pathlib import Path
import subprocess as sp
import tempfile

from build import HERE
from corpus import prepare


def java(cache):
    cp = os.environ["VALIDATE_CP"]
    digest = hashlib.sha256((HERE / "Replay.java").read_bytes())
    for jar in cp.split(os.pathsep):
        digest.update(Path(jar).read_bytes())
    key = digest.hexdigest()
    # Keep cached bytecode usable across every supported JDK.
    classes = cache / "classes" / "release-21" / key
    if not (classes / "Replay.class").exists():
        classes.mkdir(parents=True, exist_ok=True)
        sp.run(["javac", "--release", "21", "-cp", cp, "-d", classes, HERE / "Replay.java"], check=True)
    # Keep VM diagnostics (including shared PerfData warnings) off the line protocol.
    return (["java", "-Xlog:all=off:stdout", "-Xlog:all=warning:stderr",
             "-Xms256m", "-Xmx2g", "--add-modules", "jdk.incubator.vector",
             "--enable-native-access=ALL-UNNAMED", "-cp", str(classes) + os.pathsep + cp, "Replay"], key)


def index(cache, name, count, segments, deletes, analyzer):
    body, sha = prepare(cache / "data", name, count)
    cmd, key = java(cache)
    parent = cache / "indexes"
    parent.mkdir(exist_ok=True)
    target = parent / f"{sha}-{key}-{analyzer}-{segments}-{deletes}"
    if not target.exists():
        with tempfile.TemporaryDirectory(dir=parent) as tmp:
            path = Path(tmp)
            flush = (count + segments - 1) // segments if segments > 1 else 0
            with (path / "terms").open("wb") as output:
                sp.run([*cmd, path / "index", body, str(flush), str(deletes), analyzer], stdout=output, check=True)
            path.rename(target)
    terms = []
    pairs = []
    with (target / "terms").open() as f:
        for row in f:
            df, word = row.rstrip("\n").split("\t")
            if " " in word:
                pairs.append((int(df), word))
            elif int(df) >= 2 and word.isascii() and not any(c.isspace() for c in word):
                terms.append((int(df), word))
    return target / "index", sha, sorted(terms, reverse=True), sorted(pairs, reverse=True)
