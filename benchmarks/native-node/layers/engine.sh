set -eo pipefail
deps=repo/target/release/deps
rustc --edition=2021 -O -Ctarget-cpu=x86-64-v3 -L dependency=$deps --extern lucene_engine="$(ls $deps/liblucene_engine-*.rlib)" --extern lucene_store="$(ls $deps/liblucene_store-*.rlib)" --extern lucene_search="$(ls $deps/liblucene_search-*.rlib)" --extern mimalloc="$(ls $deps/libmimalloc-*.rlib)" engine.rs -o engine