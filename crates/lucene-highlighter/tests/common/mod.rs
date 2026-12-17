/// `AnalysisRows.esc` undone, to UTF-16 (a lone surrogate survives).
pub fn unesc16(s: &str) -> Vec<u16> {
    let mut out: Vec<u16> = Vec::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            let mut buf = [0u16; 2];
            out.extend_from_slice(c.encode_utf16(&mut buf));
            continue;
        }
        match it.next() {
            Some('u') => {
                let h: String = it.by_ref().take(4).collect();
                out.push(u16::from_str_radix(&h, 16).unwrap());
            }
            Some('t') => out.push(9),
            Some('n') => out.push(10),
            Some('r') => out.push(13),
            Some(o) => out.extend_from_slice(o.encode_utf16(&mut [0; 2])),
            None => out.push(u16::from(b'\\')),
        }
    }
    out
}

pub fn unesc(s: &str) -> String {
    String::from_utf16_lossy(&unesc16(s))
}

/// Keep enough context to reproduce a differing row. Debug formatting
/// keeps tabs and newlines in the values distinct from the row layout.
pub fn compare(bad: &mut Vec<String>, row: std::fmt::Arguments<'_>, want: &str, got: &str) {
    if got != want {
        bad.push(format!("{row}\n  want {want:?}\n  got  {got:?}"));
    }
}

pub fn assert_match(bad: &[String], checked: usize, limit: usize) {
    assert!(
        bad.is_empty(),
        "{} of {checked} differ:\n{}",
        bad.len(),
        bad[..bad.len().min(limit)].join("\n")
    );
}
