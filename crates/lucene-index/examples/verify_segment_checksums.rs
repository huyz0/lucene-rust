//! Standalone, fast checksum-only verifier CLI: a thin wrapper
//! around [`lucene_index::checksum_verify::verify_directory`], the lighter,
//! cheaper sibling of `check_index.rs`'s much deeper `CheckIndex`-equivalent
//! -- see that module's doc comment for exactly how the two differ in
//! scope (this tool only recomputes each file's CRC-32 footer checksum; it
//! does no structural cross-checks at all).
//!
//! Opens the directory given as the first CLI argument, finds its latest
//! commit, and checksum-verifies every file every segment declares.
//! Prints one pass/fail line per file plus an overall summary, and exits
//! with status 0 for a clean commit, 1 for file failures, or 2 when the
//! latest commit cannot be read.
//!
//! Run: `cargo run -p lucene-index --example verify_segment_checksums -- <dir>`
// Test-support code opts out of the arithmetic gate at the file boundary:
// the gate exists for values read off disk in production decode paths, not
// for a fixture builder's own index arithmetic. See
// `docs/arithmetic-gate.md`.
#![allow(clippy::arithmetic_side_effects)]

use lucene_index::checksum_verify::verify_directory;
use lucene_store::FsDirectory;
use std::io::{self, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let dir_arg = std::env::args()
        .nth(1)
        .expect("usage: verify_segment_checksums <directory>");
    verify(&dir_arg, &mut io::stdout().lock(), &mut io::stderr().lock())
        .expect("write checksum report")
}

fn verify(dir_arg: &str, out: &mut dyn Write, err: &mut dyn Write) -> io::Result<ExitCode> {
    let dir = FsDirectory::open(dir_arg);

    let report = match verify_directory(&dir) {
        Ok(report) => report,
        Err(e) => {
            writeln!(err, "error: could not read latest commit in {dir_arg}: {e}")?;
            return Ok(ExitCode::from(2));
        }
    };

    for file in &report.files {
        let status = if file.passed { "PASS" } else { "FAIL" };
        writeln!(
            out,
            "[{status}] {} ({}): {}",
            file.file_name, file.segment_name, file.message
        )?;
    }

    let total = report.total();
    let failed = report.failed_count();
    writeln!(out, "---")?;
    writeln!(out, "checked {total} file(s), {failed} failed")?;
    Ok(if failed > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use lucene_util::test_support::TempDir;
    use std::fs;
    use std::path::Path;

    fn run(dir: &Path) -> (ExitCode, String, String) {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = verify(dir.to_str().unwrap(), &mut out, &mut err).unwrap();
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn an_unreadable_commit_has_no_partial_file_report() {
        let dir = TempDir::new("checksum-no-commit");
        let (code, out, err) = run(dir.path());
        assert_eq!(code, ExitCode::from(2));
        assert!(out.is_empty());
        assert!(err.starts_with(&format!(
            "error: could not read latest commit in {}:",
            dir.path().display()
        )));
    }

    #[test]
    fn corrupt_and_missing_files_are_reported_together() {
        let dir = TempDir::new("checksum-damaged");
        let source =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/data/merge_metadata");
        for entry in fs::read_dir(source).unwrap() {
            let entry = entry.unwrap();
            fs::write(dir.join(entry.file_name()), fs::read(entry.path()).unwrap()).unwrap();
        }
        let (code, out, err) = run(dir.path());
        assert_eq!(code, ExitCode::SUCCESS);
        assert!(err.is_empty());
        assert!(out.ends_with("---\nchecked 16 file(s), 0 failed\n"));
        let path = dir.join("_0.fdt");
        let mut payload = fs::read(&path).unwrap();
        payload[0] ^= 1;
        fs::write(path, payload).unwrap();
        fs::remove_file(dir.join("_1.fdx")).unwrap();

        let (code, out, err) = run(dir.path());
        assert_eq!(code, ExitCode::FAILURE);
        assert!(err.is_empty());
        assert!(out.contains("[FAIL] _0.fdt (_0):"));
        assert!(out.contains("[FAIL] _1.fdx (_1):"));
        assert!(out.contains("[PASS] _2.fdt (_2): ok"));
        assert!(out.ends_with("---\nchecked 16 file(s), 2 failed\n"));
    }
}
