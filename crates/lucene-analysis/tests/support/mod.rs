//! The analysis harness's chain builders and row writer, shared by the
//! fixture tests of the generators written after `GenAnalysisCommon`
//! (`fixtures/src/AnalysisRows.java` is the Java twin). Rows are
//! `GenAnalysisCommon`'s; see `analysis_common_fixtures.rs` for the format
//! and the lone-surrogate normalisation.
#![allow(dead_code)]

use std::collections::BTreeSet;

use lucene_analysis::attributes::AttributeSource;
use lucene_analysis::reader::CharReader;
use lucene_analysis::{
    AnalysisError, Analyzer, AnalyzerDefinition, TokenStream, TokenStreamComponents,
};

pub type Sink = Result<TokenStreamComponents, AnalysisError>;
type ReaderWrap = Box<dyn Fn(Box<dyn CharReader>) -> Box<dyn CharReader> + Send + Sync>;

struct Chain {
    components: Box<dyn Fn() -> Sink + Send + Sync>,
    char_filters: Option<ReaderWrap>,
}

impl AnalyzerDefinition for Chain {
    fn create_components(&self, _field: &str) -> Sink {
        (self.components)()
    }

    fn init_reader(&self, _field: &str, reader: Box<dyn CharReader>) -> Box<dyn CharReader> {
        match &self.char_filters {
            Some(wrap) => wrap(reader),
            None => reader,
        }
    }
}

/// `AnalysisRows.chain(tokenizer, filters)`.
pub fn chain(f: impl Fn() -> Sink + Send + Sync + 'static) -> Analyzer {
    Analyzer::new(Chain {
        components: Box::new(f),
        char_filters: None,
    })
}

/// [`chain`] with an `initReader` char filter.
pub fn chain_cf(
    cf: impl Fn(Box<dyn CharReader>) -> Box<dyn CharReader> + Send + Sync + 'static,
    f: impl Fn() -> Sink + Send + Sync + 'static,
) -> Analyzer {
    Analyzer::new(Chain {
        components: Box::new(f),
        char_filters: Some(Box::new(cf)),
    })
}

pub fn comps(sink: impl TokenStream + 'static) -> Sink {
    Ok(TokenStreamComponents::new(sink))
}

/// `fixtures/`, or the directory `ANALYSIS_FIXTURES` names: one laid out the
/// same whose corpora are random and whose `data/` real Lucene wrote over them
/// (`scripts/analysis-fuzz.py`).
pub fn fixtures() -> String {
    std::env::var("ANALYSIS_FIXTURES")
        .unwrap_or_else(|_| format!("{}/../../fixtures", env!("CARGO_MANIFEST_DIR")))
}

pub fn data_dir(name: &str) -> String {
    format!("{}/data/{name}/", fixtures())
}

/// `AnalysisRows.corpus`: a corpus file's lines, split on '\n' only.
pub fn corpus(name: &str) -> Vec<String> {
    let path = format!("{}/corpus/{name}", fixtures());
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    if lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

/// A generated corpus under `fixtures/data/<dir>/` (`stress.txt`,
/// `hostile.txt`): its lines, split on '\n' only, the last one terminated.
pub fn data_lines(dir: &str, file: &str) -> Vec<String> {
    let path = data_dir(dir) + file;
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    assert_eq!(lines.pop().as_deref(), Some(""), "{path}: unterminated");
    lines
}

/// FNV-1a, 64 bits, over UTF-8 (`HostileText.fnv1a`).
pub fn fnv1a(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// `sweep.tsv` of `fixtures/data/<dir>/` (`HostileText.digests`'s
/// `config line rows fnv1a64` rows), grouped by configuration in file
/// order.
pub fn sweep_digests(dir: &str) -> Vec<(String, Vec<String>)> {
    let text = std::fs::read_to_string(data_dir(dir) + "sweep.tsv").unwrap();
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for row in text.lines() {
        let config = row.split('\t').next().unwrap();
        if groups.last().is_none_or(|g| g.0 != config) {
            groups.push((config.to_string(), Vec::new()));
        }
        groups.last_mut().unwrap().1.push(row.to_string());
    }
    groups
}

/// One configuration's rows over `lines` (`T`/`E`/`X` rows numbered by
/// line, a `K` row of attribute keys ignored), summarised per line as
/// `HostileText.digests` does and checked against `expected`. A mismatch
/// names the line, its text and the port's rows for it.
pub fn check_digests(config: &str, rows: &[String], lines: &[String], expected: &[String]) {
    let mut by_line: Vec<Vec<&str>> = vec![Vec::new(); lines.len()];
    for row in rows.iter().filter(|r| !r.starts_with("K\t")) {
        let ln: usize = row
            .split('\t')
            .nth(1)
            .and_then(|f| f.parse().ok())
            .unwrap_or_else(|| panic!("{config}: no line number in {row:?}"));
        by_line[ln].push(row);
    }
    assert_eq!(expected.len(), lines.len(), "{config}: digest count");
    for (ln, (rows, want)) in by_line.iter().zip(expected).enumerate() {
        let joined = rows.join("\n");
        let got = format!("{config}\t{ln}\t{}\t{:016x}", rows.len(), fnv1a(&joined));
        assert_eq!(
            &got, want,
            "{config}: line {ln} {:?}; the port's rows:\n{joined}",
            lines[ln]
        );
    }
}

/// `AnalysisRows.esc`.
pub fn esc(s: &str) -> String {
    let mut b = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => b.push_str("\\\\"),
            '\t' => b.push_str("\\t"),
            '\n' => b.push_str("\\n"),
            '\r' => b.push_str("\\r"),
            c if (c as u32) < 0x20 => b.push_str(&format!("\\u{:04X}", c as u32)),
            c => b.push(c),
        }
    }
    b
}

/// The inverse of [`esc`].
pub fn unesc(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('u') => {
                let h: String = it.by_ref().take(4).collect();
                out.push(char::from_u32(u32::from_str_radix(&h, 16).unwrap()).unwrap());
            }
            Some(o) => out.push(o),
            None => out.push('\\'),
        }
    }
    out
}

pub fn hex(b: Option<&[u8]>) -> String {
    match b {
        None => "-".to_string(),
        Some(b) => b.iter().map(|x| format!("{x:02x}")).collect(),
    }
}

/// Java's exception class for an [`AnalysisError`].
pub fn exception_name(e: &AnalysisError) -> &'static str {
    match e {
        AnalysisError::IllegalArgument(m) if m.starts_with("NumberFormatException") => {
            "NumberFormatException"
        }
        AnalysisError::IllegalArgument(_) => "IllegalArgumentException",
        AnalysisError::IllegalState(m) if m.starts_with("NullPointerException") => {
            "NullPointerException"
        }
        AnalysisError::IllegalState(m) if m.starts_with("RuntimeException") => "RuntimeException",
        AnalysisError::IllegalState(_) => "IllegalStateException",
        AnalysisError::AlreadyClosed(_) => "AlreadyClosedException",
        AnalysisError::Io(_) => "IOException",
        AnalysisError::UnsupportedOperation(_) => "UnsupportedOperationException",
    }
}

pub fn token_row(ln: usize, a: &AttributeSource) -> String {
    let term = match a.bytes_term() {
        Some(bytes) => format!("#{}", hex(Some(bytes))),
        None => esc(a.term()),
    };
    format!(
        "T\t{ln}\t{term}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        a.start_offset(),
        a.end_offset(),
        a.position_increment(),
        a.position_length(),
        esc(a.token_type()),
        a.flags(),
        hex(a.payload()),
        u8::from(a.is_keyword()),
        a.term_frequency()
    )
}

/// `AnalysisRows.rows` for one line.
pub fn analyze_line(a: &Analyzer, ln: usize, line: &str, out: &mut Vec<String>) {
    let mut ts = match a.token_stream("f", line) {
        Ok(ts) => ts,
        Err(e) => {
            out.push(format!("X\t{ln}\t{}", exception_name(&e)));
            return;
        }
    };
    let run = |ts: &mut dyn TokenStream, out: &mut Vec<String>| -> Result<(), AnalysisError> {
        ts.reset()?;
        while ts.increment_token()? {
            out.push(token_row(ln, ts.attributes()));
        }
        ts.end()?;
        let e = ts.attributes();
        out.push(format!(
            "E\t{ln}\t{}\t{}\t{}",
            e.start_offset(),
            e.end_offset(),
            e.position_increment()
        ));
        Ok(())
    };
    if let Err(e) = run(&mut ts, out) {
        out.push(format!("X\t{ln}\t{}", exception_name(&e)));
    }
    let _ = ts.close();
}

/// Expected rows with Java's lone-surrogate escapes read as U+FFFD.
pub fn normalise_expected(row: &str) -> String {
    let mut out = String::with_capacity(row.len());
    let mut rest = row;
    while let Some(i) = rest.find("\\u") {
        let (head, tail) = rest.split_at(i);
        out.push_str(head);
        let escaped_backslash = head.chars().rev().take_while(|&c| c == '\\').count() % 2 == 1;
        let code = tail.get(2..6).and_then(|h| u32::from_str_radix(h, 16).ok());
        match code {
            Some(c) if !escaped_backslash && (0xD800..=0xDFFF).contains(&c) => {
                out.push('\u{FFFD}');
                rest = &tail[6..];
            }
            _ => {
                out.push_str(&tail[..2]);
                rest = &tail[2..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// A `.rows` fixture of many configurations: each row is `prefix<TAB>row`,
/// the prefix `prefix_fields` tab-separated fields naming the
/// configuration. The rows grouped by prefix, in file order, normalised.
pub fn prefixed_rows(dir: &str, file: &str, prefix_fields: usize) -> Vec<(String, Vec<String>)> {
    let text = std::fs::read_to_string(data_dir(dir) + file).unwrap();
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for line in text.lines() {
        let cut = line
            .match_indices('\t')
            .nth(prefix_fields - 1)
            .map(|(i, _)| i)
            .unwrap_or_else(|| panic!("{file}: no prefix in {line:?}"));
        let (prefix, row) = (&line[..cut], &line[cut + 1..]);
        if groups.last().is_none_or(|g| g.0 != prefix) {
            groups.push((prefix.to_string(), Vec::new()));
        }
        groups.last_mut().unwrap().1.push(normalise_expected(row));
    }
    groups
}

/// `analyzer` over `lines`, row for row against `expected`.
pub fn check_rows(what: &str, analyzer: &Analyzer, lines: &[String], expected: &[String]) {
    let mut actual = Vec::new();
    for (ln, line) in lines.iter().enumerate() {
        analyze_line(analyzer, ln, line, &mut actual);
    }
    for (i, (e, a)) in expected.iter().zip(&actual).enumerate() {
        assert_eq!(a, e, "{what}: row {i} differs");
    }
    assert_eq!(actual.len(), expected.len(), "{what}: row count");
}

/// The `.tsv` chain fixtures of `fixtures/data/<dir>`.
pub fn fixture_names(dir: &str) -> BTreeSet<String> {
    std::fs::read_dir(data_dir(dir))
        .unwrap_or_else(|e| panic!("fixtures/data/{dir}: {e}"))
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter_map(|f| f.strip_suffix(".tsv").map(str::to_string))
        .collect()
}

/// Runs every chain fixture of `fixtures/data/<dir>` named by `names` over
/// the corpus through `build`'s analyzer, row for row. Every name must build.
/// Returns how many chains were checked.
pub fn check_chains(
    dir: &str,
    corpus_name: &str,
    names: &BTreeSet<String>,
    build: impl Fn(&str) -> Option<Analyzer>,
) -> usize {
    check_chains_over(dir, &corpus(corpus_name), names, build)
}

/// [`check_chains`] over explicit lines.
pub fn check_chains_over(
    dir: &str,
    lines: &[String],
    names: &BTreeSet<String>,
    build: impl Fn(&str) -> Option<Analyzer>,
) -> usize {
    let mut checked = 0;
    let mut wrong = String::new();
    for name in names {
        let analyzer = build(name).unwrap_or_else(|| panic!("{dir}/{name}: no Rust chain"));
        let expected_text =
            std::fs::read_to_string(format!("{}{name}.tsv", data_dir(dir))).unwrap();
        let expected: Vec<String> = expected_text.lines().map(normalise_expected).collect();
        let mut actual = Vec::new();
        for (ln, line) in lines.iter().enumerate() {
            analyze_line(&analyzer, ln, line, &mut actual);
        }
        wrong += &first_difference(&format!("{dir}/{name}"), &expected, &actual);
        checked += 1;
    }
    assert!(wrong.is_empty(), "{wrong}");
    checked
}

/// One line naming the first row in which a chain differs from Lucene, empty
/// when none does.
pub fn first_difference(chain: &str, expected: &[String], actual: &[String]) -> String {
    let i = expected
        .iter()
        .zip(actual)
        .take_while(|(e, a)| e == a)
        .count();
    match (expected.get(i), actual.get(i)) {
        (None, None) => String::new(),
        (e, a) => format!("\n{chain}: row {i}: Lucene {e:?}, this port {a:?}"),
    }
}

/// The WordNet graph with stop-word holes from GenAnalysisSynonym.
pub fn stop_graph(map: std::sync::Arc<lucene_analysis::synonym::SynonymMap>) -> Analyzer {
    use lucene_analysis::synonym::SynonymGraphFilter;
    use lucene_analysis::{
        CharArraySet, LowerCaseFilter, StandardTokenizer, StopFilter, ENGLISH_STOP_WORDS,
    };
    use std::sync::Arc;

    let stops = Arc::new(CharArraySet::from_words(ENGLISH_STOP_WORDS, false));
    chain(move || {
        comps(SynonymGraphFilter::new(
            StopFilter::new(
                LowerCaseFilter::new(StandardTokenizer::new()),
                Arc::clone(&stops),
            ),
            Arc::clone(&map),
            false,
        ))
    })
}

/// GenAnalysisSynonym with one extra line appended to analysis-synonym.txt.
/// The emoji and Deseret capital letter both span two UTF-16 code units.
/// Trailing stop words also change the position increment at end().
pub fn stop_graph_cases() -> (Vec<String>, Vec<String>) {
    let mut lines = corpus("analysis-synonym.txt");
    assert_eq!(lines.len(), 26);
    lines.push("😀 the couch and 𐐀 and the".into());
    let mut expected: Vec<_> =
        include_str!("../../../../fixtures/data/analysis_synonym/std_stop_graph_expand.tsv")
            .lines()
            .map(normalise_expected)
            .collect();
    expected.extend(
        [
            "T\t26\t😀\t0\t2\t1\t1\t<EMOJI>\t0\t-\t0\t1",
            "T\t26\tsofa\t7\t12\t1\t1\tSYNONYM\t0\t-\t0\t1",
            "T\t26\tlounge\t7\t12\t0\t1\tSYNONYM\t0\t-\t0\t1",
            "T\t26\tcouch\t7\t12\t0\t1\t<ALPHANUM>\t0\t-\t0\t1",
            "T\t26\t𐐨\t17\t19\t2\t1\t<ALPHANUM>\t0\t-\t0\t1",
            "E\t26\t27\t27\t2",
        ]
        .map(String::from),
    );
    (lines, expected)
}
