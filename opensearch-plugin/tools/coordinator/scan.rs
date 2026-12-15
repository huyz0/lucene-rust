//! Vectorized delimiter and UTF-8 checks for longer, unescaped values.
use super::Reader;
use crate::error::FormatError;
use std::borrow::Cow;

impl<'a> Reader<'a> {
    pub(super) fn value_string(&mut self) -> Result<Cow<'a, str>, FormatError> {
        let rest = &self.bytes[self.at..];
        if rest.len() >= 32 {
            if let Some(end) = memchr::memchr2(b'"', b'\\', rest) {
                let raw = &rest[..end];
                if rest[end] == b'"' && raw.iter().copied().min().unwrap_or(255) >= 32 {
                    self.at += end + 1;
                    return simdutf8::basic::from_utf8(raw)
                        .map(Cow::Borrowed)
                        .map_err(|_| self.corrupt("a string is not UTF-8"));
                }
            }
        }
        self.string()
    }
}
