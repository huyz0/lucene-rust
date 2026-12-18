//! Differentially against Lucene 10.5.0: `fixtures/src/GenToolsLuke.java`
//! ran each line of `tools/luke/cases.tsv` through Luke's own models
//! (`OverviewImpl`, `DocumentsImpl`, `CommitsImpl`, `SearchImpl`,
//! `AnalysisImpl`, `IndexToolsImpl`) and recorded what they returned. The
//! same lines through `lucene-tools Luke` must print the same bytes.
//!
//! The index (`index/`) is Java's: three commits kept by `NoDeletionPolicy`,
//! a deletion in the last, and a field of each kind Luke reports on. The
//! lines that change an index (`optimize`, `delete`, `add`, `create`) work
//! on copies in one scratch directory, in order, and the lines after them
//! read what the Rust writer wrote -- so those compare the Rust writer's
//! merges, deletes and commits with Java's, through what Luke reports.
//! All but one number: `SegmentInfos.version`, which Java's writer bumps on
//! each `SegmentInfos.changed()` -- calls the Rust writer does not make one
//! for one, so it counts fewer (15 against 17 after the force merge). It is
//! masked on the indexes the Rust writer wrote. And after `delete`, one
//! generation: the deletes leave enough of the index deleted for
//! `TieredMergePolicy` to merge, which Java's writer does after publishing
//! the deletes' commit and commits again on `close` (`segments_5`), while
//! the Rust writer's one commit already carries the merge (`segments_4`).
//! The segments, documents and user data are compared as they are.

use std::path::{Path, PathBuf};

use lucene_util::test_support::TempDir;

fn data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/data/tools/luke")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The cases reading an index the Rust writer changed.
const WRITTEN_BY_RUST: [&str; 5] = ["optimize-", "expunge-", "delete-", "add-", "create-"];

/// `version: N` as `version: {v}`, `format: ...` as `format: {f}` (the
/// Rust writer's default index format is the one Lucene 10.5 opens, the Java
/// fixtures' is 10.6's), and for the `delete` cases the commit's
/// generation: `commit: segments_N (generation=N, segs=S)` as
/// `commit: {c} segs=S)`.
fn mask_version(id: &str, text: &str) -> String {
    let mut output = String::new();
    for line in text.split_inclusive('\n') {
        let value = line.strip_suffix('\n').unwrap_or(line);
        if value
            .strip_prefix("version: ")
            .is_some_and(|v| v.parse::<u64>().is_ok())
        {
            output.push_str("version: {v}");
        } else if matches!(
            value,
            "format: Lucene 10.6 or later" | "format: Lucene 8.6 or later"
        ) {
            output.push_str("format: {f}");
        } else if let Some(segs) = value
            .strip_prefix("commit: segments_4 (generation=4, segs=")
            .or_else(|| value.strip_prefix("commit: segments_5 (generation=5, segs="))
            .filter(|_| id.starts_with("delete-"))
        {
            output.push_str("commit: {c} segs=");
            output.push_str(segs);
        } else {
            output.push_str(value);
        }
        if line.ends_with('\n') {
            output.push('\n');
        }
    }
    output
}

#[test]
fn only_the_known_delete_commit_difference_is_ignored() {
    let mask = |text| mask_version("delete-overview", text);
    let java = "commit: segments_5 (generation=5, segs=1)\n";
    let rust = "commit: segments_4 (generation=4, segs=1)\n";
    assert_eq!(mask(java), mask(rust));
    assert_eq!(mask_version("add-overview", rust), rust);
    assert_ne!(
        mask(java),
        mask("commit: segments_4 (generation=4, segs=2)\n")
    );
    assert_ne!(
        mask(java),
        mask("commit: segments_4 (generation=5, segs=1)\n")
    );
    assert_ne!(mask(java), mask(java.trim_end()));
    let invalid = "version: unknown\nformat: Lucene 10.6 or later (UNSUPPORTED)\n";
    assert_eq!(mask(invalid), invalid);
}

#[test]
fn every_case_prints_what_lukes_models_returned() {
    let data = data();
    let tmp = TempDir::new("tools-luke");
    let fixture = data.to_string_lossy().into_owned();
    let scratch = tmp.path().to_string_lossy().into_owned();
    let cases = read(&data.join("cases.tsv"));
    let mut count = 0usize;
    for line in cases.lines().filter(|l| !l.is_empty()) {
        let mut cols = line.split('\t');
        let id = cols.next().unwrap();
        let mut args = vec!["Luke".to_string()];
        args.extend(cols.map(|c| c.replace("{fixture}", &fixture).replace("{tmp}", &scratch)));
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = lucene_tools::run(&args, &mut out, &mut err);
        let out = String::from_utf8(out).unwrap();
        let err = String::from_utf8(err).unwrap();
        let mut printed = out
            .replace(&fixture, "{fixture}")
            .replace(&scratch, "{tmp}")
            .replace('\\', "/");
        let mut expected = read(&data.join("out").join(format!("{id}.out")));
        if WRITTEN_BY_RUST.iter().any(|p| id.starts_with(p)) {
            printed = mask_version(id, &printed);
            expected = mask_version(id, &expected);
        }
        let failed = expected.contains("\nerror: ") || expected.starts_with("error: ");
        assert_eq!(printed, expected, "{id} stdout");
        assert!(err.is_empty(), "{id} stderr: {err}");
        assert_eq!(code != 0, failed, "{id} exit status {code}");
        count += 1;
    }
    assert_eq!(count, 73, "every case ran");
}
