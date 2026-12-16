#!/usr/bin/env bash
# Run in /tmp/hot, with repo pointing at a clean disposable checkout of the follow-up.
set -euo pipefail
test "$PWD" = /tmp/hot
hot=$PWD
layer=benchmarks/native-node/layers/cloud/plugin
rev=3f1023cb151d5b08a0be7c291e9215b0cb81fc7d
src=$(mktemp -d "$PWD/plugin.XXXXXXXX")
git -C repo archive "$rev" opensearch-plugin/src/main | tar -x -C "$src"
(
 cd repo
 # Build the plugin library first. Use the pinned sources for the control.
 cargo build --locked --release -j 3 -p lucene-ffi --no-default-features --features crypto,mimalloc
 cp target/release/liblucene_ffi.so "$hot/lazy.so"
 files=(crates/lucene-engine/src/fetch.rs crates/lucene-ffi/src/jvm_fetch.rs crates/lucene-ffi/src/jvm_fetch/tests.rs)
 git diff --exit-code HEAD -- crates
 git diff --exit-code "$rev" -- crates "${files[@]/#/:(exclude)}"
 git diff "$rev" -- "${files[@]}" > "$src/native.patch"
 git apply -R "$src/native.patch"
 trap 'git apply "$src/native.patch"' EXIT
 cargo build --locked --release -j 3 -p lucene-ffi --no-default-features --features crypto,mimalloc
 cp target/release/liblucene_ffi.so "$hot/original.so"
)
nm -D "$hot/lazy.so" | grep ' T ffi_jvm_reader_lazy_documents$'
if nm -D "$hot/original.so" | grep ' T ffi_jvm_reader_lazy_documents$'; then
    echo "unexpected lazy symbol in prior library" >&2
    exit 1
fi
export PATH="$PWD/jdk/bin:$PATH"
unset JAVA_TOOL_OPTIONS
compile_plugin() {
    local classes="$src/$1" main="$2/opensearch-plugin/src/main"
    mkdir "$classes"
    find "$main/java" -name '*.java' >"$src/files"
    javac -J-Xmx768m -proc:none -Xlint:all,-processing,-serial,-path -Werror \
        -cp "lib/*:modules/lang-painless/*:repo/target/opensearch-dist/3.9.0/compile-only/*:shared/*" -d "$classes" @"$src/files"
    cp -a "$main/resources/." "$classes/"
    echo fips=false >"$classes/accelerated-search-build.properties"
    jar cf "$1.jar" -C "$classes" .
}
compile_plugin before "$src"
for arm in selected encoding; do
    (cd "$src" && git apply "$OLDPWD/repo/$layer/$arm.patch")
    compile_plugin "$arm" "$src"
    (cd "$src" && git apply -R "$OLDPWD/repo/$layer/$arm.patch")
done
(cd "$src" && git apply --include='opensearch-plugin/*' "$OLDPWD/repo/$layer/experiment.patch")
compile_plugin plugin "$src"
compile_plugin final repo
