"""Compile the same isolated driver at each requested revision."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess as sp
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def git(*args):
    return sp.check_output(["git", *args], cwd=ROOT)


def resolve(spec):
    if spec == "INDEX":
        return [git("write-tree").decode().strip()]
    return [git("rev-parse", "--verify", "--end-of-options", ref + "^{commit}").decode().strip()
            for ref in spec.split("+")]


def exact_threshold(reader):
    # search_sorted already translated the sentinel before #961. Inspect only search.
    search = reader.split("pub fn search(", 1)[1].split("let searched:", 1)[0]
    if "let threshold = hits_threshold(count_limit);" in search:
        return 2**64 - 1
    if "let threshold = u64::try_from(count_limit).unwrap_or(0);" in search:
        return 2**63 - 1
    raise ValueError("Unrecognized engine count conversion, check reader_search::search")


def apply_patch(src, patch, paths):
    # The cache can be nested in a checkout. A parent repository makes git
    # apply silently skip paths outside the current repository-relative prefix.
    def state(path):
        if path.is_symlink():
            return ("link", os.readlink(path))
        if not path.is_file():
            return None
        with path.open("rb") as f:
            return path.stat().st_mode, hashlib.file_digest(f, "sha256").digest()

    if not paths:
        raise ValueError("Empty comparison commit")
    before = {path: state(src / path) for path in paths}
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    env["GIT_CEILING_DIRECTORIES"] = str(src.resolve().parent)
    sp.run(["git", "apply", "-"], input=patch, cwd=src, env=env, check=True)
    unchanged = [str(path) for path in paths if before[path] == state(src / path)]
    if unchanged:
        raise ValueError(f"Comparison patch did not change expected paths: {unchanged}")


def build(cache, spec):
    revisions = resolve(spec)
    drivers = [HERE / name for name in ("Replay.rs", "Time.rs", "Count.rs")]
    key = hashlib.sha256(b"".join(p.read_bytes() for p in drivers) + Path(__file__).read_bytes() +
                         repr(revisions).encode() + sp.check_output(["rustc", "-vV"], cwd=ROOT)
                         + repr([os.getenv(k) for k in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS")]).encode()).hexdigest()
    out = cache / key
    if not out.exists():
        cache.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=cache) as tmp:
            src = Path(tmp)
            with sp.Popen(["git", "archive", revisions[0]], cwd=ROOT, stdout=sp.PIPE) as archive:
                sp.run(["tar", "-xf", "-"], cwd=src, stdin=archive.stdout, check=True)
                if archive.wait():
                    raise RuntimeError("git archive failed")
            for rev in revisions[1:]:
                diff = ("--no-renames", "--no-ext-diff", rev + "^", rev)
                paths = git("diff", "--name-only", "-z", *diff).split(b"\0")
                apply_patch(src, git("diff", "--binary", *diff), [os.fsdecode(p) for p in paths if p])
            reader = (src / "crates/lucene-engine/src/reader_search.rs").read_text()
            # Match the engine's conversion of Java's Long.MAX_VALUE at this revision.
            limit = exact_threshold(reader)
            pkg = src / "validation"
            pkg.mkdir()
            shutil.copy(src / "Cargo.lock", pkg)
            for driver in drivers:
                shutil.copy(driver, pkg)
            (pkg / "Cargo.toml").write_text("""[workspace]
[package]
name = "validation"
version = "0.0.0"
edition = "2021"
[[bin]]
name = "validation"
path = "Time.rs"
[[bin]]
name = "count"
path = "Count.rs"
[dependencies]
lucene-search = { path = "../crates/lucene-search" }
lucene-store = { path = "../crates/lucene-store" }
mimalloc = { version = "0.1", default-features = false, features = ["local_dynamic_tls", "no_thp"] }
[profile.release]
debug = 1
""")
            sp.run(["cargo", "build", "--release"], check=True, cwd=pkg,
                   env=dict(os.environ, CARGO_TARGET_DIR=str(pkg / "target")))
            ready = src / "ready"
            ready.mkdir()
            shutil.copy(pkg / "target/release/validation", ready)
            shutil.copy(pkg / "target/release/count", ready)
            shutil.copy(pkg / "Cargo.lock", ready)
            (ready / "exact").write_text(str(limit))
            try:
                ready.rename(out)
            except OSError:
                if not out.is_dir():
                    raise
    return out / "validation", int((out / "exact").read_text()), revisions
