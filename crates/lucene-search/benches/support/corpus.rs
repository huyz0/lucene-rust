//! Cargo passes --bench for measurements. Permit a missing default only
//! when checking all targets in test mode, never for an explicit path.
use std::path::PathBuf;

pub fn corpus_dir() -> Option<PathBuf> {
    let explicit = std::env::var_os("LUCENE_BENCH_INDEX");
    let dir = explicit.as_ref().map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../benchmarks/.corpus/merged")
    });
    if explicit.is_none() && !std::env::args_os().any(|arg| arg == "--bench") && !dir.exists() {
        return None;
    }
    assert!(
        dir.join("segments_1").is_file(),
        "missing merged index at {} (run scripts/bench-corpus.sh)",
        dir.display()
    );
    Some(dir)
}
