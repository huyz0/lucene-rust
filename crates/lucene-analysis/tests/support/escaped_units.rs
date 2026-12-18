//! Decode the exact UTF-16 representation emitted by Java's AnalysisRows.esc.
//! A lone surrogate cannot round-trip through a Rust String.

pub fn unesc_units(s: &str) -> Vec<u16> {
    decode(s).unwrap_or_else(|| panic!("invalid AnalysisRows field: {s:?}"))
}

fn decode(s: &str) -> Option<Vec<u16>> {
    let mut out = Vec::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next()? {
                '\\' => out.push(u16::from(b'\\')),
                't' => out.push(9),
                'n' => out.push(10),
                'r' => out.push(13),
                'u' => {
                    let mut unit = 0u16;
                    for _ in 0..4 {
                        let digit = chars.next()?;
                        if digit.is_ascii_lowercase() {
                            return None;
                        }
                        unit = (unit << 4) | u16::try_from(digit.to_digit(16)?).ok()?;
                    }
                    // Java leaves valid surrogate pairs as literal text.
                    match unit {
                        0..=8 | 11..=12 | 14..=31 | 0xD800..=0xDBFF => (),
                        0xDC00..=0xDFFF if !matches!(out.last(), Some(0xD800..=0xDBFF)) => (),
                        _ => return None,
                    }
                    out.push(unit);
                }
                _ => return None,
            },
            '\0'..='\u{1f}' => return None,
            _ => out.extend_from_slice(c.encode_utf16(&mut [0; 2])),
        }
    }
    Some(out)
}

#[test]
fn rejects_truncated_or_noncanonical_java_fields() {
    for field in [
        "\\",
        r"\q",
        r"\u001",
        r"\u+001",
        r"\u00GG",
        r"\u001f",
        r"\u0041",
        r"\u000A",
        r"\uD83E\uDD8A",
        "a\tb",
    ] {
        assert_eq!(decode(field), None, "{field:?}");
    }
}
