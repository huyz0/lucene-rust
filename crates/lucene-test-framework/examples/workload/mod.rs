//! Shared run isolation, failure reporting and Lucene verification.
use std::path::{Path, PathBuf};

use lucene_store::Directory;
use lucene_test_framework::util::test_util;

/// Only a directory we created exclusively belongs to this run. Existing
/// seed directories can contain a previous failure or another run's data.
fn create_run(parent: &Path, label: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(parent)?;
    for sequence in 0u64.. {
        let path = parent.join(format!("{label}-{}-{sequence}", std::process::id()));
        match std::fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

pub fn run_directory(parent: Option<&str>, label: &str) -> PathBuf {
    let parent = parent.map_or_else(std::env::temp_dir, PathBuf::from);
    create_run(&parent, label).unwrap_or_else(|err| {
        eprintln!("cannot create {label} run in {}: {err}", parent.display());
        std::process::exit(1);
    })
}

// lib-seed-shards.sh retains the last three lines of a failed run. Keep
// the reason, a shell-ready replay and the location of the evidence together.
pub fn failure_report(reason: &str, replay: &str, java_cp: Option<&str>, base: &Path) -> String {
    let quote = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
    let mut command = replay.to_owned();
    if let Some(cp) = java_cp {
        command.push_str(&format!(" --java-cp {}", quote(cp)));
    }
    if let Some(parent) = base
        .parent()
        .and_then(Path::to_str)
        .filter(|p| !p.is_empty())
    {
        command.push_str(&format!(" --dir {}", quote(parent)));
    }
    let reason = reason.split_whitespace().collect::<Vec<_>>().join(" ");
    format!(
        "{reason}\nreplay: {command}\nrun directory: {}",
        base.display()
    )
}

fn remove_empty_run(base: &Path) -> Result<(), String> {
    std::fs::remove_dir(base)
        .map_err(|err| format!("cannot remove run directory {}: {err}", base.display()))
}

pub fn finish(base: &Path) {
    // io_faults and random_index suppress the panic hook during a run.
    if let Err(message) = remove_empty_run(base) {
        eprintln!("{message}");
        std::process::exit(1);
    }
}

pub fn attempt<T>(run: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).unwrap_or_else(|panic| {
        let text = panic
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| panic.downcast_ref::<&str>().copied())
            .unwrap_or("non-string panic payload");
        Err(format!("panicked: {text}"))
    })
}

pub fn check(dir: &dyn Directory, path: &Path, java_cp: Option<&str>) -> Result<usize, String> {
    test_util::check_index(dir)?;
    let ours = lucene_index::segment_infos::read_latest(dir)
        .map_err(|e| e.to_string())?
        .segments
        .len();
    if let Some(cp) = java_cp {
        let out = std::process::Command::new("java")
            .args(["-cp", cp, "org.apache.lucene.index.CheckIndex"])
            .arg(path)
            .output()
            .map_err(|e| format!("java: {e}"))?;
        verify_report(
            ours,
            out.status.success(),
            &String::from_utf8_lossy(&out.stdout),
        )
        .map_err(|e| format!("{e}\n{}", String::from_utf8_lossy(&out.stderr)))?;
    }
    Ok(ours)
}

// A zero exit code does not establish that Java opened all segments.
fn verify_report(ours: usize, success: bool, text: &str) -> Result<(), String> {
    let theirs = text
        .split_whitespace()
        .find_map(|w| w.strip_prefix("numSegments="))
        .and_then(|n| n.parse::<usize>().ok());
    if success && text.contains("No problems were detected") && theirs == Some(ours) {
        return Ok(());
    }
    let lines: Vec<&str> = text.lines().collect();
    let from = lines
        .iter()
        .position(|l| l.contains("FAILED") || l.contains("ERROR"))
        .unwrap_or(lines.len().saturating_sub(15));
    let shown = &lines[from..lines.len().min(from + 20)];
    Err(format!(
        "Lucene CheckIndex failed (numSegments {theirs:?}, ours {ours}):\n{}",
        shown.join("\n")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_directories_preserve_the_parent_and_other_runs() {
        let parent = lucene_util::test_support::TempDir::new("workload");
        let evidence = parent.join("seed-2");
        std::fs::create_dir(&evidence).unwrap();
        std::fs::write(evidence.join("keep"), "original").unwrap();
        let first = create_run(parent.path(), "index").unwrap();
        let second = create_run(parent.path(), "index").unwrap();
        assert_ne!(first, second);
        assert_eq!(first.parent(), Some(parent.path()));
        std::fs::remove_dir(&first).unwrap();
        assert!(second.is_dir());
        assert_eq!(
            std::fs::read_to_string(evidence.join("keep")).unwrap(),
            "original"
        );
        assert!(create_run(&evidence.join("keep"), "index").is_err());
    }

    #[test]
    fn failed_cleanup_reports_the_path_and_preserves_evidence() {
        let parent = lucene_util::test_support::TempDir::new("cleanup");
        let base = create_run(parent.path(), "run").unwrap();
        let file = base.join("evidence");
        std::fs::write(&file, "keep").unwrap();
        let err = remove_empty_run(&base).unwrap_err();
        assert!(err.contains(&base.display().to_string()), "{err}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "keep");
        std::fs::remove_file(file).unwrap();
        remove_empty_run(&base).unwrap();
        assert!(!base.exists());
    }

    #[test]
    fn shard_tail_keeps_the_error_and_quoted_replay_options() {
        let report = failure_report(
            "seed 7: FAIL -- CheckIndex failed\nERROR field\r\n\n",
            "io_faults --seed 7 --ops 23",
            Some("a b/*:it's.jar"),
            Path::new("my runs/io-faults-1-0"),
        );
        assert_eq!(
            report.lines().collect::<Vec<_>>(),
            [
                "seed 7: FAIL -- CheckIndex failed ERROR field",
                r"replay: io_faults --seed 7 --ops 23 --java-cp 'a b/*:it'\''s.jar' --dir 'my runs'",
                "run directory: my runs/io-faults-1-0"
            ]
        );
        let report = failure_report("failed", "format_suites --seed 1", None, Path::new("run"));
        assert_eq!(
            report.lines().nth(1),
            Some("replay: format_suites --seed 1")
        );
    }

    #[test]
    fn caught_panics_keep_both_kinds_of_message() {
        assert_eq!(
            attempt::<()>(|| panic!("literal")),
            Err("panicked: literal".into())
        );
        assert_eq!(
            attempt::<()>(|| std::panic::panic_any(String::from("owned"))),
            Err("panicked: owned".into())
        );
        assert_eq!(
            attempt::<()>(|| std::panic::panic_any(7)),
            Err("panicked: non-string panic payload".into())
        );
    }

    #[test]
    fn java_must_confirm_every_segment() {
        let clean = "numSegments=2\nNo problems were detected";
        verify_report(2, true, clean).unwrap();
        assert!(verify_report(2, false, clean).is_err());
        assert!(verify_report(3, true, clean).is_err());
        assert!(verify_report(2, true, "No problems were detected").is_err());
        let failure = verify_report(2, true, "numSegments=2\nFAILED field check").unwrap_err();
        assert!(failure.contains("FAILED field check"));
    }
}
