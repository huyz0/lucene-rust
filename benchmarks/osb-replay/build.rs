//! Links the replay against an already built `liblucene_ffi.so`:
//! `LUCENE_FFI_DIR` (default: the workspace's `target/release`).

fn main() {
    println!("cargo:rerun-if-env-changed=LUCENE_FFI_DIR");
    let dir = std::env::var("LUCENE_FFI_DIR").unwrap_or_else(|_| {
        let here = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        format!("{here}/../../target/release")
    });
    println!("cargo:rustc-link-search=native={dir}");
    println!("cargo:rustc-link-lib=dylib=lucene_ffi");
    println!("cargo:rustc-link-arg=-Wl,-rpath,{dir}");
}
