#![cfg(test)]
#![allow(clippy::arithmetic_side_effects)]

use lucene_store::index_output::FsIndexOutput;
use lucene_store::{ByteBuffersDirectory, Directory};

use super::super::*;
use super::*;

const ID: [u8; ID_LENGTH] = [7; ID_LENGTH];

/// The five shapes a merge writes, large enough to spill many times.
struct Columns {
    docs: Vec<i32>,
    /// One value a document, several bits wide.
    numbers: Vec<i64>,
    /// Values whose width differs by block.
    blocks: Vec<i64>,
    binary: BinaryColumn,
    counts: Vec<u32>,
    ords: Vec<i64>,
    dict: Vec<Vec<u8>>,
}

const MAX_DOC: i32 = 60_000;

fn columns() -> Columns {
    let docs: Vec<i32> = (0..MAX_DOC).filter(|d| d % 3 != 1).collect();
    let mut binary = BinaryColumn::default();
    for &d in &docs {
        let value = vec![(d % 251) as u8; (d % 23) as usize];
        binary.docs.push(d);
        binary.lengths.push(value.len() as u32);
        binary.bytes.extend_from_slice(&value);
    }
    let dict: Vec<Vec<u8>> = (0..5_000)
        .map(|t| format!("a common prefix of {t:06}").into_bytes())
        .collect();
    let ords = (0..docs.len() as i64).map(|k| k * 7 % 5_000).collect();
    Columns {
        numbers: (0..docs.len() as i64)
            .map(|k| k * 77_777 % 1_000_003)
            .collect(),
        blocks: (0..docs.len() as i64)
            .map(|k| {
                if k < 20_000 {
                    k * 7_919 % 1_000_003
                } else {
                    k % 5
                }
            })
            .collect(),
        counts: vec![1; docs.len()],
        docs,
        binary,
        ords,
        dict,
    }
}

fn write(
    c: &Columns,
    format: Lucene90DocValuesFormat,
    merged: bool,
    out: Option<FsIndexOutput>,
) -> (DocValuesFiles, Option<FsIndexOutput>) {
    let mut w = FieldsWriter::new(&[1, 4], MAX_DOC, &ID, "x", format);
    if let Some(out) = out {
        w.stream_data_to(out);
    }
    w.write_field(&DenseField::NumericColumn(1, &c.docs, &c.numbers))
        .unwrap();
    w.write_field(&DenseField::NumericColumn(2, &c.docs, &c.blocks))
        .unwrap();
    let mut sorted = SortedOrdsColumn {
        docs: c.docs.clone(),
        ords: c.ords.clone(),
        dict: Vec::new(),
    };
    let mut set = SortedSetOrdsColumn {
        docs: c.docs.clone(),
        counts: c.counts.clone(),
        ords: c.ords.clone(),
        dict: Vec::new(),
    };
    if merged {
        if w.streams_binary() {
            w.write_binary_with(3, |values| {
                let mut at = 0;
                for (&doc, &len) in c.binary.docs.iter().zip(&c.binary.lengths) {
                    values.add(doc, &c.binary.bytes[at..at + len as usize]);
                    at += len as usize;
                }
                Ok::<_, WriteError>(())
            })
            .unwrap();
        } else {
            w.write_field(&DenseField::BinaryColumn(3, &c.binary))
                .unwrap();
        }
        for field in [
            DenseField::SortedOrds(4, &sorted),
            DenseField::SortedSetOrds(5, &set),
        ] {
            w.write_ords_with(&field, c.dict.len(), |terms| {
                c.dict.iter().for_each(|t| terms.add(t));
                Ok::<_, WriteError>(())
            })
            .unwrap();
        }
    } else {
        w.write_field(&DenseField::BinaryColumn(3, &c.binary))
            .unwrap();
        sorted.dict.clone_from(&c.dict);
        set.dict.clone_from(&c.dict);
        w.write_field(&DenseField::SortedOrds(4, &sorted)).unwrap();
        w.write_field(&DenseField::SortedSetOrds(5, &set)).unwrap();
    }
    w.finish_streamed().unwrap()
}

/// Read as they come or held as columns, streamed to a file or not: the same
/// bytes, in every format.
#[test]
fn a_streamed_merge_writes_the_same_bytes() {
    let dir = ByteBuffersDirectory::new();
    let columns = columns();
    let plain = Lucene90DocValuesFormat::default();
    for (k, format) in [
        plain,
        plain.with_disi_file(true),
        Lucene90DocValuesFormat::rust_adaptive(),
        Lucene90DocValuesFormat::rust_substring(7),
    ]
    .into_iter()
    .enumerate()
    {
        let (whole, none) = write(&columns, format, false, None);
        assert!(none.is_none());
        let (read_as_they_come, _) = write(&columns, format, true, None);
        assert_eq!(whole.dvd, read_as_they_come.dvd, "{format:?}");

        let name = format!("{k}.dvd");
        let out = dir.create_output(&name).unwrap();
        let (streamed, out) = write(&columns, format, true, Some(out));
        out.expect("the output comes back").close().unwrap();
        assert!(streamed.dvd.is_empty());
        let file = dir.open(&name).unwrap();
        assert!(whole.dvd.len() > 4 * (1 << 16), "too small to spill");
        assert_eq!(whole.dvd[..], file[..], "{format:?}");
        assert_eq!(whole.dvm, streamed.dvm, "{format:?}");
        assert_eq!(whole.dvs, streamed.dvs, "{format:?}");
        assert_eq!(whole.dvp, streamed.dvp, "{format:?}");
    }
}

/// The columns' rules hold for values that come one at a time.
#[test]
fn values_out_of_order_and_repeated_fields_are_refused() {
    let format = Lucene90DocValuesFormat::default();
    let mut w = FieldsWriter::new(&[2], 10, &ID, "", format);
    let refused = w.write_binary_with(1, |values| {
        values.add(3, b"a");
        values.add(3, b"b");
        Ok::<_, WriteError>(())
    });
    assert!(matches!(refused, Err(WriteError::DocIdsNotAscending(3))));

    let mut w = FieldsWriter::new(&[2], 10, &ID, "", format);
    let one = |values: &mut BinaryValuesWriter<'_>| {
        values.add(3, b"a");
        Ok::<_, WriteError>(())
    };
    w.write_binary_with(1, one).unwrap();
    assert!(matches!(
        w.write_binary_with(1, one),
        Err(WriteError::DuplicateFieldNumber(1))
    ));
    assert!(matches!(
        w.write_binary_with(2, one),
        Err(WriteError::SkipIndexOnBinary(2))
    ));
    let mut w = FieldsWriter::new(&[], 2, &ID, "", format);
    assert!(matches!(
        w.write_field(&DenseField::NumericColumn(1, &[0, 2], &[5, 6])),
        Err(WriteError::DocIdOutOfRange(2, 2))
    ));
}

/// A merged dictionary that lists fewer or more terms than it announced is
/// an error in every build, not a segment that reads past its dictionary.
#[test]
fn a_dictionary_of_the_wrong_size_is_refused() {
    let c = columns();
    let sorted = SortedOrdsColumn {
        docs: c.docs.clone(),
        ords: c.ords.clone(),
        dict: Vec::new(),
    };
    let field = DenseField::SortedOrds(4, &sorted);
    for (announced, added) in [
        (c.dict.len() + 1, c.dict.len()),
        (c.dict.len() - 1, c.dict.len()),
    ] {
        let mut w = FieldsWriter::new(&[], MAX_DOC, &ID, "x", Lucene90DocValuesFormat::default());
        let err = w
            .write_ords_with(&field, announced, |terms| {
                c.dict.iter().take(added).for_each(|t| terms.add(t));
                Ok::<_, WriteError>(())
            })
            .unwrap_err();
        assert!(
            matches!(err, WriteError::TermsDictSize { announced: a, added: n } if a == announced && n == added),
            "{err}"
        );
    }
}
