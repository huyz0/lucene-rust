//! Differentially against Lucene 10.5.0: `fixtures/src/GenToolsBenchmark.java`
//! ran each line of `tools/benchmark/cases.tsv` through the `benchmark`
//! module's `QueryDriver` and `QualityQueriesFinder` over `index/`, a
//! Java-written two-segment index, and recorded what they printed and the
//! TREC submission `QueryDriver` wrote. The same lines through
//! [`lucene_tools::run`] must print the same bytes, write the same
//! submission -- the same hits, in the same order, with the same scores to
//! four places -- and end with the same exit code.
//!
//! The times the tools measure (`Search Seconds`, `DocName Seconds`) are
//! written `{s}` on both sides.

use std::path::{Path, PathBuf};

use lucene_util::test_support::TempDir;

fn data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/data/tools/benchmark")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// What a tool printed, with the directories written as names and each
/// measured time as `{s}`.
fn clean(s: &str, fixture: &str, tmp: &str) -> String {
    let s = s
        .replace('\\', "/")
        .replace(fixture, "{fixture}")
        .replace(tmp, "{tmp}");
    let mut out = String::with_capacity(s.len());
    for line in s.split_inclusive('\n') {
        let timed = ["Search Seconds: ", "DocName Seconds: "]
            .iter()
            .find_map(|label| line.trim_start().strip_prefix(label))
            .map(|tail| line.len() - tail.len());
        match timed {
            Some(end) if is_duration(&line[end..]) => {
                out.push_str(&line[..end]);
                out.push_str("{s}");
                if line.ends_with('\n') {
                    out.push('\n');
                }
            }
            _ => out.push_str(line),
        }
    }
    out
}

// QualityStats prints elapsed seconds with exactly three fractional digits.
fn is_duration(value: &str) -> bool {
    let Some((secs, millis)) = value.trim().split_once('.') else {
        return false;
    };
    !secs.is_empty()
        && secs.bytes().all(|c| c.is_ascii_digit())
        && millis.len() == 3
        && millis.bytes().all(|c| c.is_ascii_digit())
}

#[test]
fn timing_masks_preserve_scores_and_malformed_timings() {
    let log = "  Search Seconds:   0.001\n  Average Precision: 0.900\n  DocName Seconds: 12.000";
    assert_eq!(
        clean(log, "/fixtures", "/tmp"),
        "  Search Seconds: {s}\n  Average Precision: 0.900\n  DocName Seconds: {s}"
    );
    for line in [
        "query: Search Seconds: 0.100",
        "Search Seconds: NaN",
        "DocName Seconds: 0.123 extra",
        "Search Seconds: 0.00",
    ] {
        assert_eq!(clean(line, "/fixtures", "/tmp"), line);
    }
}

#[test]
fn quality_tools_print_what_lucene_prints() {
    let data = data();
    let fixture = data.to_str().unwrap().replace('\\', "/");
    let tmp = TempDir::new("tools-benchmark");
    let scratch = tmp.path().to_str().unwrap().replace('\\', "/");
    let mut ran = 0;
    let mut submissions = 0;
    for line in read(&data.join("cases.tsv")).lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let (id, tool) = (fields[0], fields[1]);
        let args: Vec<String> = fields[2..]
            .iter()
            .map(|a| a.replace("{fixture}", &fixture).replace("{tmp}", &scratch))
            .collect();
        let out_dir = data.join("out");
        let want_out = read(&out_dir.join(format!("{id}.out")));
        let mut want_err = read(&out_dir.join(format!("{id}.err")));
        let want_code = read(&out_dir.join(format!("{id}.code")));
        let want_code = want_code.strip_suffix('\n').unwrap_or(&want_code);
        let code_want: i32 = match want_code.parse() {
            Ok(c) => c,
            Err(_) => {
                want_err.push_str(&format!("Exception in thread \"main\" {want_code}\n"));
                1
            }
        };

        let mut all = vec![tool.to_string()];
        all.extend_from_slice(&args);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = lucene_tools::run(&all, &mut out, &mut err);
        let out = clean(&String::from_utf8(out).unwrap(), &fixture, &scratch);
        let err = clean(&String::from_utf8(err).unwrap(), &fixture, &scratch);
        assert_eq!(out, want_out, "{id} stdout");
        assert_eq!(err, want_err, "{id} stderr");
        assert_eq!(code, code_want, "{id} exit status");
        if tool == "QueryDriver" && (4..=5).contains(&args.len()) {
            // Even a failed parse must create the empty submission file.
            let got = read(Path::new(&args[2]));
            let want = read(&out_dir.join(format!("{id}.sub")));
            assert_eq!(got, want, "{id} submission");
            submissions += 1;
        }
        ran += 1;
    }
    assert_eq!(submissions, 7);
    assert_eq!(ran, 11, "every case ran");
}
