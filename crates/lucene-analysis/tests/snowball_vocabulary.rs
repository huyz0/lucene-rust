//! Opt-in: every Snowball stemmer over the Snowball project's
//! own test vocabularies.
//!
//! `snowball-data` (github.com/snowballstem/snowball-data) holds, per
//! language, `voc.txt` and the stems the reference implementation gives
//! (`output.txt`). Lucene 10.5.0 pins no data commit (its `snowball.gradle`
//! pins only the compiler, `34f3612e`); this uses `f08c4d63`, the last data
//! commit before that compiler commit, where Lucene's 30 stemmers give
//! `output.txt` word for word (9.2 million Arabic words, 90,729 Greek, ...).
//! The vocabularies are not redistributed (Greek's and French's are partly
//! CC BY-SA, Arabic's GPL-3.0): `scripts/check-snowball-vocabulary.sh`
//! fetches them pinned by SHA-256 and runs this with `SNOWBALL_DATA` naming
//! the directory. The small regressions below run without it.

use lucene_analysis::snowball::SnowballStemmer;

#[test]
fn every_stemmer_reproduces_snowball_data() {
    let Ok(dir) = std::env::var("SNOWBALL_DATA") else {
        eprintln!("SNOWBALL_DATA is not set: skipped (scripts/check-snowball-vocabulary.sh)");
        return;
    };
    let mut total = 0usize;
    let mut failures = Vec::new();
    for name in SnowballStemmer::names() {
        let lang = name.to_lowercase();
        let read = |file: &str| {
            let path = format!("{dir}/{lang}/{file}");
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
        };
        let (voc, output) = (read("voc.txt"), read("output.txt"));
        match compare(name, &voc, &output) {
            Ok(count) => {
                eprintln!("{name}: {count} words");
                total += count;
            }
            Err(message) => failures.push(message),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
    assert!(total > 10_000_000, "{total} words");
}

/// Compare in lockstep. Two extra vectors of line slices for the Arabic
/// vocabulary alone would hold more than 18 million entries.
fn compare(name: &str, voc: &str, output: &str) -> Result<usize, String> {
    let mut stemmer = SnowballStemmer::for_name(name).expect("a shipped stemmer");
    let mut stems = output.lines();
    let mut count = 0;
    let mut wrong = 0;
    let mut first = Vec::new();
    for word in voc.lines() {
        let Some(want) = stems.next() else {
            return Err(format!(
                "{name}: output.txt ends after line {count}, before {word:?}"
            ));
        };
        count += 1;
        stemmer.set_current(word);
        stemmer.stem();
        let got = stemmer.current();
        if got != want {
            wrong += 1;
            if first.len() < 5 {
                first.push(format!(
                    "line {count}: {word} -> {got} (snowball-data: {want})"
                ));
            }
        }
    }
    if stems.next().is_some() {
        return Err(format!(
            "{name}: output.txt continues past vocabulary line {count}"
        ));
    }
    if wrong > 0 {
        return Err(format!(
            "{name}: {wrong} of {count} differ, first {first:?}"
        ));
    }
    Ok(count)
}

#[test]
fn vocabulary_rows_preserve_empty_words_and_the_last_unterminated_line() {
    assert_eq!(
        compare("English", "skies\r\n\r\nrunning", "sky\n\nrun\n"),
        Ok(3)
    );
    let error = compare("English", "skies\njumping\nrunning", "sky\njumping\nruns").unwrap_err();
    assert!(error.contains("2 of 3 differ"));
    assert!(error.contains("line 2: jumping -> jump"));
}

#[test]
fn vocabulary_and_stems_must_end_together() {
    let missing = compare("English", "skies\nrunning", "sky").unwrap_err();
    assert!(missing.contains("after line 1"));
    assert!(missing.contains("running"));
    let extra = compare("English", "skies", "sky\nrun").unwrap_err();
    assert!(extra.contains("continues past vocabulary line 1"));
}
