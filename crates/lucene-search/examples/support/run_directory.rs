//! Scratch space for writer workloads. The caller owns the parent, even
//! when it did not exist before the run. Never adopt an existing child.

use std::path::{Path, PathBuf};

pub(super) fn create(parent: &Path, label: &str) -> std::io::Result<PathBuf> {
    // The label is a filename prefix, never another path.
    if label.contains(std::path::is_separator) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "run label contains a path separator",
        ));
    }
    std::fs::create_dir_all(parent)?;
    let mut sequence = 0u64;
    loop {
        let path = parent.join(format!("{label}-{}-{sequence}", std::process::id()));
        match std::fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => sequence += 1,
            Err(e) => return Err(e),
        }
    }
}

#[test]
fn a_second_run_does_not_adopt_or_clear_an_existing_directory() {
    let tmp = lucene_util::test_support::TempDir::new("run-directory");
    let parent = tmp.join("work with spaces");
    let first = create(&parent, "index").unwrap();
    std::fs::write(first.join("keep"), b"prior run").unwrap();
    let second = create(&parent, "index").unwrap();
    assert_ne!(first, second);
    assert_eq!(second.parent(), Some(parent.as_path()));
    assert_eq!(std::fs::read(first.join("keep")).unwrap(), b"prior run");
    assert!(create(&first.join("keep"), "index").is_err());
}

#[test]
fn labels_cannot_redirect_a_run_outside_its_parent() {
    let tmp = lucene_util::test_support::TempDir::new("run-label");
    let parent = tmp.join("work");
    assert_eq!(
        create(&parent, "../other").unwrap_err().kind(),
        std::io::ErrorKind::InvalidInput
    );
    assert!(!parent.exists());
}
