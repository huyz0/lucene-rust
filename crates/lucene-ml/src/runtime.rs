//! The process's ONNX Runtime: the shared library, loaded once, and one
//! environment whose intra-op thread pool every model session shares.
//!
//! One pool, not a pool per model: a node with several deployed models would
//! otherwise run several pools of `cores` threads each against the same
//! cores. The pool's threads spin between an inference's operators, as ONNX
//! Runtime's do by default (and stock ml-commons' through DJL): on a
//! MiniLM-sized model that halves a query's latency (1.47 vs 2.97 ms on four
//! cores) for about 11% more CPU, and an idle pool sleeps.

use std::path::Path;
use std::sync::{Mutex, OnceLock};

use ort::environment::{Environment, GlobalThreadPoolOptions};

use crate::{MlError, Result};

static ENVIRONMENT: OnceLock<Environment> = OnceLock::new();
static INIT: Mutex<()> = Mutex::new(());

fn runtime_error(e: impl std::fmt::Display) -> MlError {
    MlError::Runtime(e.to_string())
}

/// Loads the ONNX Runtime library at `library` and builds the environment,
/// with `threads` intra-op threads (0: the runtime's default, one per
/// physical core). Later calls return without effect: the first library and
/// pool stay for the life of the process.
pub fn init(library: &Path, threads: usize) -> Result<()> {
    let _serial = INIT.lock().unwrap_or_else(|p| p.into_inner());
    if ENVIRONMENT.get().is_some() {
        return Ok(());
    }
    if !library.is_file() {
        return Err(MlError::Runtime(format!(
            "no ONNX Runtime library at {}",
            library.display()
        )));
    }
    // `init_from` must come first: building the pool options calls into the
    // runtime, which would otherwise load it from the default path.
    let builder = ort::init_from(library).map_err(runtime_error)?;
    let mut pool = GlobalThreadPoolOptions::default();
    if threads > 0 {
        pool = pool.with_intra_threads(threads).map_err(runtime_error)?;
    }
    let environment = builder
        .with_name("lucene-rust-ml")
        .with_telemetry(false)
        .with_global_thread_pool(pool)
        .build()
        .map_err(runtime_error)?;
    // Only this function sets it, under `INIT`, after the check above.
    let _ = ENVIRONMENT.set(environment);
    Ok(())
}

/// Whether [`init`] has loaded the runtime.
pub fn is_loaded() -> bool {
    ENVIRONMENT.get().is_some()
}

/// The environment [`init`] built.
pub(crate) fn environment() -> Result<&'static Environment> {
    ENVIRONMENT
        .get()
        .ok_or_else(|| MlError::Runtime("the ONNX Runtime library is not loaded".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_library_reports_the_requested_path() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml/missing.so");
        assert!(matches!(init(&path, 0), Err(MlError::Runtime(message))
            if message == format!("no ONNX Runtime library at {}", path.display())));
        assert!(!is_loaded());
    }

    #[test]
    fn a_loader_failure_does_not_publish_an_environment() {
        // A regular file reaches the dynamic loader but cannot be a library.
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        assert!(path.is_file());
        assert!(matches!(init(&path, 1), Err(MlError::Runtime(message))
            if message.contains("Cargo.toml") && !message.starts_with("no ONNX Runtime library")));
        assert!(!is_loaded());
        assert!(matches!(environment(), Err(MlError::Runtime(message))
            if message.contains("not loaded")));
    }
}
