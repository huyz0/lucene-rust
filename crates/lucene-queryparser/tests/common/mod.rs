/// `AnalysisRows.esc` undone.
pub fn decode(s: &str, replacement: Option<char>) -> String {
    let mut out = String::with_capacity(s.len());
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
                out.push(
                    char::from_u32(u32::from_str_radix(&h, 16).unwrap())
                        .or(replacement)
                        .expect("invalid Unicode scalar in fixture"),
                );
            }
            Some(o) => out.push(o),
            None => out.push('\\'),
        }
    }
    out
}

/// Report the input with both values so a mismatch can be replayed in isolation.
pub fn compare<T: PartialEq + std::fmt::Debug>(
    bad: &mut Vec<String>,
    row: std::fmt::Arguments<'_>,
    want: &T,
    got: &T,
) {
    if got != want {
        bad.push(format!("{row}\n  want {want:?}\n  got  {got:?}"));
    }
}

#[track_caller]
pub fn assert_match(bad: &[String], checked: usize, limit: usize) {
    assert!(
        bad.is_empty(),
        "{} of {checked} rows differ:\n{}",
        bad.len(),
        bad.iter()
            .take(limit)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join("\n")
    );
}
