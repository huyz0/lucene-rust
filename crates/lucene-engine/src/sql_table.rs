//! Decode the plugin's mapping and construct SQL analyzers without reader handles.

use crate::status::{set_last_error, Status};
use lucene_analysis::TokenStream;
use lucene_sql::TableSpec;

/// The layout version of the table blob.
const TABLE_VERSION: u32 = 1;

/// Column kinds in the table blob.
const KEY: u8 = 0;
const LONG: u8 = 1;
const KEYWORD: u8 = 2;
const TEXT: u8 = 3;
const VECTOR: u8 = 4;

struct Cursor<'a> {
    bytes: &'a [u8],
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Status> {
        if n > self.bytes.len() {
            set_last_error("the table blob ends early");
            return Err(Status::Decode);
        }
        let (head, tail) = self.bytes.split_at(n);
        self.bytes = tail;
        Ok(head)
    }

    fn u8(&mut self) -> Result<u8, Status> {
        Ok(self.take(1)?[0])
    }

    fn u32(&mut self) -> Result<u32, Status> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn blob(&mut self) -> Result<&'a [u8], Status> {
        let n = self.u32()? as usize;
        self.take(n)
    }

    fn string(&mut self) -> Result<&'a str, Status> {
        std::str::from_utf8(self.blob()?).map_err(|_| {
            set_last_error("the table blob holds a name that is not UTF-8");
            Status::InvalidUtf8
        })
    }
}

/// The table a blob describes.
///
/// | field | layout |
/// |---|---|
/// | version | `u32`, version 1 |
/// | name | `u32` length, UTF-8 |
/// | columns | `u32` count, then per column: kind `u8` (key 0, long 1, keyword 2, text 3, vector 4), name (`u32` length, UTF-8), argument `u32` (a vector's dimensions), analyzer (`u32` length, an analysis spec; empty except for text) |
///
/// # Errors
/// Returns a status and records the diagnostic for malformed mappings or analyzer specs.
pub fn decode_table(blob: &[u8]) -> Result<TableSpec, Status> {
    let mut c = Cursor { bytes: blob };
    let version = c.u32()?;
    if version != TABLE_VERSION {
        set_last_error(format!(
            "table blob version {version}, expected {TABLE_VERSION}"
        ));
        return Err(Status::InvalidArgument);
    }
    let mut spec = TableSpec::new(c.string()?);
    for _ in 0..c.u32()? {
        let kind = c.u8()?;
        let name = c.string()?;
        let arg = c.u32()?;
        let analyzer = c.blob()?;
        spec = match kind {
            KEY => spec.key(name),
            LONG => spec.long(name),
            KEYWORD => spec.keyword(name),
            TEXT => spec.text_with(name, analyzer_of(name, analyzer)?),
            VECTOR => spec.vector(name, arg as usize),
            other => {
                set_last_error(format!("column `{name}` has kind {other}"));
                return Err(Status::InvalidArgument);
            }
        };
    }
    if !c.bytes.is_empty() {
        set_last_error("the table blob has trailing bytes");
        return Err(Status::Decode);
    }
    Ok(spec)
}

/// `spec`'s analyzer as the SQL layer takes one: the terms it makes of a text.
fn analyzer_of(field: &str, spec: &[u8]) -> Result<lucene_sql::spec::Analyzer, Status> {
    let built = crate::analysis::analyzer(spec)?;
    let field = field.to_string();
    Ok(lucene_sql::spec::Analyzer::new(move |text| {
        let mut terms = Vec::new();
        let Ok(mut stream) = built.analyzer().token_stream(&field, text) else {
            return terms;
        };
        if stream.reset().is_err() {
            return terms;
        }
        while stream.increment_token().unwrap_or(false) {
            terms.push(String::from_utf8_lossy(stream.attributes().term_bytes()).into_owned());
        }
        let _ = stream.end();
        let _ = stream.close();
        terms
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(bytes: &mut Vec<u8>, value: &[u8]) {
        bytes.extend(u32::try_from(value.len()).unwrap().to_le_bytes());
        bytes.extend(value);
    }

    fn mapping() -> Vec<u8> {
        let analyzer =
            crate::analysis::test_support::spec(&[], ("standard", &[]), &[("lowercase", &[])], &[]);
        let mut blob = 1_u32.to_le_bytes().to_vec();
        field(&mut blob, b"books");
        blob.extend(5_u32.to_le_bytes());
        for (kind, name) in ["id", "price", "isbn", "title", "embedding"]
            .iter()
            .enumerate()
        {
            blob.push(u8::try_from(kind).unwrap());
            field(&mut blob, name.as_bytes());
            blob.extend(if kind == 4 { 8_u32 } else { 0 }.to_le_bytes());
            field(&mut blob, if kind == 3 { &analyzer } else { &[] });
        }
        blob
    }

    #[test]
    fn mapping_builds_field_specific_analysis_without_a_reader() {
        let spec = decode_table(&mapping()).unwrap();
        assert_eq!(spec.name(), "books");
        spec.validate().unwrap();
        assert_eq!(spec.columns().len(), 5);
        assert_eq!(
            spec.columns()[4].kind,
            lucene_sql::spec::ColumnKind::Vector { dim: 8 }
        );
        assert_eq!(
            spec.text_analyzer("title").terms("One, TWO!"),
            ["one", "two"]
        );
    }

    #[test]
    fn incomplete_or_unknown_wire_data_has_distinct_status_codes() {
        let mut bytes = mapping();
        for end in 0..bytes.len() {
            assert_eq!(
                decode_table(&bytes[..end]).err(),
                Some(Status::Decode),
                "end {end}"
            );
        }
        bytes.push(0);
        assert_eq!(decode_table(&bytes).err(), Some(Status::Decode));
        bytes[17] = 255;
        assert_eq!(decode_table(&bytes).err(), Some(Status::InvalidArgument));
        assert!(crate::status::last_error().contains("kind 255"));
        bytes[8] = 255;
        assert_eq!(decode_table(&bytes).err(), Some(Status::InvalidUtf8));
        bytes[0] = 2;
        assert_eq!(decode_table(&bytes).err(), Some(Status::InvalidArgument));
        assert!(crate::status::last_error().contains("version 2"));
    }
}
