"""Build the two-checkout experiment without modifying either workspace manifest."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess

here = Path(__file__).resolve().parent
root = here.parents[2]
parser = argparse.ArgumentParser()
parser.add_argument("serverless", type=Path)
parser.add_argument("--allocations", action="store_true")
args = parser.parse_args()
build = root / "target" / "coordinator-stream"
build.mkdir(parents=True, exist_ok=True)
deps = {f"lucene-{name}": root / "crates" / f"lucene-{name}" for name in ("codecs", "search", "store", "analysis", "aggs")}
deps["oss-rest"] = args.serverless.resolve() / "crates" / "rest"
for path in deps.values():
    if not (path / "Cargo.toml").is_file():
        raise SystemExit(f"missing crate at {path}")
# Private upstream APIs stay private in the user's checkout. Expose only the
# reader and the response constructor in the throwaway benchmark dependency.
upstream = deps["oss-rest"].parent
bridge = build / "edge"
src = bridge / "src"
shutil.copytree(deps["oss-rest"] / "src", src, dirs_exist_ok=True)
fmt = upstream / "format" / "src"
shutil.copyfile(fmt / "error.rs", src / "format_error.rs")
(src / "borrowing").mkdir(exist_ok=True)
shutil.copyfile(fmt / "json" / "strings.rs", src / "borrowing" / "strings.rs")
(src / "borrowing.rs").write_text((fmt / "json.rs").read_text(encoding="utf8").replace(
    "pub(crate) ", "pub "), encoding="utf8")
(src / "vector").mkdir(exist_ok=True)
shutil.copyfile(fmt / "json" / "strings.rs", src / "vector" / "strings.rs")
shutil.copyfile(here / "scan.rs", src / "vector" / "scan.rs")
reader = (src / "borrowing.rs").read_text(encoding="utf8")
anchor = "Token::Str(self.string()?)"
if reader.count(anchor) != 1:
    raise SystemExit("serverless JSON reader changed, check the SIMD adapter")
(src / "vector.rs").write_text(reader.replace(anchor, "Token::Str(self.value_string()?)")
                              + "\nmod scan;\n", encoding="utf8")
with (src / "lib.rs").open("a", encoding="utf8") as file:
    file.write("\npub mod borrowing;\npub mod vector;\nmod format_error;\n")
with (src / "error.rs").open("a", encoding="utf8") as file:
    file.write("\npub use crate::format_error::FormatError;\n")
response = src / "response.rs"
response.write_text(response.read_text(encoding="utf8").replace("pub(crate) fn new(", "pub fn new(", 1), encoding="utf8")
(bridge / "Cargo.toml").write_text(f"""[package]
name = "oss-rest"
version = "0.1.0"
edition = "2024"
[dependencies]
memchr = "=2.8.3"
simdutf8 = "=0.1.5"
oss-mem = {{ path = {json.dumps((upstream / "mem").as_posix())} }}
""")
deps["oss-rest"] = bridge
manifest = build / "Cargo.toml"
manifest.write_text(f"""[workspace]
[package]
name = "coordinator-stream"
version = "0.0.0"
edition = "2021"
publish = false

[[bin]]
name = "coordinator-stream"
path = {json.dumps((here / "local_search.rs").as_posix())}

[features]
allocations = ["dep:allocation-counter"]

[dependencies]
allocation-counter = {{ version = "=0.8.1", optional = true }}
socket2 = "=0.6.5"
itoa = "=1.0.19"
ryu = "=1.0.23"
""" + "".join(f'{name} = {{ path = {json.dumps(path.as_posix())} }}\n' for name, path in deps.items()))
shutil.copyfile(root / "Cargo.lock", build / "Cargo.lock")
flags = ["--manifest-path", manifest, "--target-dir", root / "target", "--release", "--jobs", "2"]
if args.allocations:
    subprocess.run(["cargo", "build", *flags, "--features", "allocations"], cwd=root, check=True)
    binary = root / "target/release/coordinator-stream"
    if not binary.exists():
        binary = binary.with_suffix(".exe")
    shutil.copyfile(binary, binary.with_name("coordinator-alloc" + binary.suffix))
for task in ("build", "test", "clippy"):
    extra = [] if task == "build" else ["--locked"]
    if task == "clippy":
        extra += ["--no-deps", "--", "-D", "warnings"]
    subprocess.run(["cargo", task, *flags, *extra], cwd=root, check=True)
